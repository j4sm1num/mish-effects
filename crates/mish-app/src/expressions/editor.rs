// SPDX-License-Identifier: GPL-3.0-only
//! The panel where the expression of a property is written: colours for what is what, names
//! to choose from while typing, what it gives or what is wrong and on which line.
//!
//! What is typed is a draft. It is tried out in the background, and becomes the expression
//! of the property with Ctrl+Enter, with the button, or when something else is clicked.

use super::whip::{self, Whip};
use super::{Draft, Place, Shown, now};
use crate::i18n::{tr, trf};
use crate::icons::{self, Icon};
use crate::theme::Palette;
use crate::timeline::Edit;
use crate::widgets;
use egui::text::{CCursor, CCursorRange, LayoutJob, TextFormat};
use egui::{
    Align2, Color32, Context, CornerRadius, FontId, Key, Modifiers, Rect, Sense, Ui, Vec2, pos2,
};
use mish_core::{Command, Expression, Project};
use mish_expr::complete::{Choices, complete};
use mish_expr::words::{self, Look};

/// Entries of the list that are seen at once.
const LIST: usize = 8;
/// How high one of them is.
const LINE: f32 = 20.0;

/// Names to choose from at the cursor.
#[derive(Clone, Debug)]
struct List {
    choices: Choices,
    at: usize,
    /// The one that the list was last scrolled to.
    seen: usize,
}

/// What a key that was meant for the list or the draft does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Todo {
    Take,
    Apply,
    Cancel,
    Suggest,
}

#[derive(Default)]
pub struct Editor {
    place: Option<Place>,
    draft: String,
    /// The expression that the draft began with.
    base: String,
    /// Go into the text with the next draw.
    focus: bool,
    /// Where the cursor is, in letters.
    cursor: usize,
    /// To be written there with the next draw.
    insert: Option<String>,
    list: Option<List>,
    todo: Vec<Todo>,
    typing: bool,
    /// The property that was selected last: selecting another one brings it here.
    followed: Option<Place>,
}

fn text_id() -> egui::Id {
    egui::Id::unique("expression-text")
}

fn written(place: &Place, p: &Project) -> Option<Expression> {
    place.of(p)?.expression.as_deref().cloned()
}

/// The byte where letter `n` begins.
fn byte(s: &str, n: usize) -> usize {
    s.char_indices().nth(n).map_or(s.len(), |c| c.0)
}

impl Editor {
    pub fn place(&self) -> Option<&Place> {
        self.place.as_ref()
    }

    #[cfg(test)]
    pub fn text(&self) -> &str {
        &self.draft
    }

    fn changed(&self) -> bool {
        self.draft != self.base
    }

    /// What is being written, if it is not the property's expression yet.
    pub fn draft(&self, p: &Project) -> Option<Draft> {
        let place = self.place.clone().filter(|o| o.of(p).is_some())?;
        let text = self.draft.clone();
        (self.changed() && !text.trim().is_empty()).then_some(Draft { place, text })
    }

    /// Show the expression of this property. The caller has put away the draft of another.
    pub fn open(&mut self, place: Place, p: &Project, focus: bool) {
        if self.place.as_ref() != Some(&place) {
            self.draft = written(&place, p).map_or(String::new(), |e| e.text);
            self.base = self.draft.clone();
            self.cursor = self.draft.chars().count();
            self.list = None;
            self.place = Some(place);
        }
        self.focus = focus;
    }

    /// The selected property is shown as well, unless something is being written.
    pub fn follow(&mut self, selected: Option<Place>, p: &Project) {
        if selected == self.followed {
            return;
        }
        self.followed = selected.clone();
        if let Some(place) = selected
            && !self.changed()
        {
            self.open(place, p, false);
        }
    }

    /// The draft becomes the expression; none at all removes it.
    pub fn commit(&mut self, p: &Project) -> Option<Edit> {
        let place = self.place.clone().filter(|_| self.changed())?;
        self.base = self.draft.clone();
        self.list = None;
        place.of(p)?;
        let old = written(&place, p);
        let text = self.draft.clone();
        let new = (!text.trim().is_empty()).then(|| Expression {
            text,
            enabled: old.as_ref().is_none_or(|e| e.enabled),
        });
        if new.is_none() {
            self.draft.clear();
            self.base.clear();
        }
        (new != old).then(|| set(&place, new))
    }

    /// Back to the expression the property has.
    fn cancel(&mut self) {
        self.draft = self.base.clone();
        self.list = None;
    }

    /// Before the shortcuts of the window: the keys that mean something else while an
    /// expression is written.
    pub fn keys(&mut self, ctx: &Context) {
        self.typing = ctx.memory(|m| m.has_focus(text_id()));
        if !self.typing {
            self.list = None;
            return;
        }
        ctx.input_mut(|i| {
            if i.consume_key(Modifiers::COMMAND, Key::Enter) {
                self.todo.push(Todo::Apply);
            }
            if i.consume_key(Modifiers::CTRL, Key::Space) {
                self.todo.push(Todo::Suggest);
            }
            if let Some(l) = &mut self.list {
                let n = l.choices.all.len();
                if i.consume_key(Modifiers::NONE, Key::ArrowDown) {
                    l.at = (l.at + 1) % n;
                }
                if i.consume_key(Modifiers::NONE, Key::ArrowUp) {
                    l.at = (l.at + n - 1) % n;
                }
                let enter = i.consume_key(Modifiers::NONE, Key::Enter);
                if enter || i.consume_key(Modifiers::NONE, Key::Tab) {
                    self.todo.push(Todo::Take);
                }
            }
            if i.consume_key(Modifiers::NONE, Key::Escape) && self.list.take().is_none() {
                self.todo.push(Todo::Cancel);
            }
        });
    }

    /// Write `text` where the cursor is, with the next draw.
    pub fn insert(&mut self, text: String) {
        self.insert = Some(text);
        self.focus = true;
    }

    /// Puts `text` in the place of the letters from byte `from` to the cursor.
    fn replace(&mut self, from: usize, text: &str) {
        let to = byte(&self.draft, self.cursor);
        self.draft.replace_range(from.min(to)..to, text);
        let before = self.draft[..from.min(to)].chars().count();
        self.cursor = before + text.chars().count();
    }

    fn suggest(&mut self, p: &Project) {
        let place = self.place.as_ref();
        let choices = place.and_then(|o| {
            let host = mish_render::plan::host();
            complete(p, host, o.at, &self.draft, byte(&self.draft, self.cursor))
        });
        self.list = choices.map(|choices| List {
            choices,
            at: 0,
            seen: 0,
        });
    }

    /// The whole panel.
    pub fn show(&mut self, ui: &mut Ui, p: &Project, edits: &mut Vec<Edit>) {
        let place = self.place.clone();
        let Some((place, title)) = place.and_then(|o| Some((o.clone(), o.title(p)?))) else {
            self.place = None;
            self.draft.clear();
            self.base.clear();
            let (what, hint) = (tr("expression-none"), tr("expression-none-hint"));
            widgets::empty(ui, Icon::Expression, what, hint);
            return;
        };
        let now_written = written(&place, p);
        let text = now_written.as_ref().map_or("", |e| e.text.as_str());
        if text != self.base {
            // Undone, linked or removed elsewhere. What is being written stays.
            if !self.changed() {
                self.draft = text.to_owned();
                self.cursor = self.cursor.min(self.draft.chars().count());
            }
            self.base = text.to_owned();
        }
        let locked = p
            .comp(place.at.comp)
            .and_then(|c| c.layers.get(&place.at.layer))
            .is_none_or(|l| l.switches.lock);
        let area = ui.available_rect_before_wrap();
        let inner = egui::Margin::symmetric(8, 6);
        egui::Frame::new().inner_margin(inner).show(ui, |ui| {
            let dim = widgets::palette(ui).text_dim;
            let title = egui::RichText::new(title).size(12.0).color(dim);
            ui.add(egui::Label::new(title).truncate());
            ui.add_enabled_ui(!locked, |ui| {
                self.toolbar(ui, &place, now_written.as_ref(), edits);
            });
            let shown = self.shown(ui.ctx(), &place);
            // Room for a mistake that takes three lines, whether there is one or not: the text
            // would jump while it is typed.
            let foot = 12.0 + 3.0 * line_height(ui);
            let foot = foot.min(ui.available_height() / 2.0);
            let height = (ui.available_height() - foot).max(40.0);
            let size = Vec2::new(ui.available_width(), height);
            ui.allocate_ui(size, |ui| {
                ui.set_min_size(size);
                ui.add_enabled_ui(!locked, |ui| self.write(ui, p, shown.as_ref()));
            });
            self.foot(ui, &place, shown.as_ref());
        });
        // A click elsewhere means that it is done; a link being dragged goes on.
        let (pressed, q) = ui.input(|i| (i.pointer.any_pressed(), i.pointer.interact_pos()));
        let popup = egui::Popup::is_any_open(ui.ctx()) || self.list.is_some();
        let away = pressed && q.is_some_and(|q| !area.contains(q)) && !popup;
        let typing = ui.memory(|m| m.has_focus(text_id()));
        let left = self.typing && !typing && !ui.input(|i| i.pointer.any_down()) && !self.focus;
        if self.todo.contains(&Todo::Apply) || away || left {
            edits.extend(self.commit(p));
        }
        self.todo.clear();
        self.typing = typing;
    }

    /// What the draft or the expression gives, as far as it is known.
    fn shown(&self, ctx: &Context, place: &Place) -> Option<Shown> {
        let seen = now(ctx)?.seen.clone()?;
        if !self.changed() {
            return seen.all.get(place).cloned();
        }
        let (of, shown) = seen.draft.as_ref()?;
        (of.place == *place && of.text == self.draft).then(|| shown.clone())
    }

    fn toolbar(
        &mut self,
        ui: &mut Ui,
        place: &Place,
        now: Option<&Expression>,
        edits: &mut Vec<Edit>,
    ) {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            let on = now.is_some_and(|e| e.enabled);
            let icon = if on || now.is_none() {
                Icon::Eye
            } else {
                Icon::EyeOff
            };
            let has = now.is_some();
            let r = widgets::toggle_small(ui, icon, on, has, tr("expression-on"));
            if let Some(e) = now.filter(|_| r.clicked()) {
                let new = Expression {
                    enabled: !e.enabled,
                    ..e.clone()
                };
                edits.push(set(place, Some(new)));
            }
            let (r, link) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::drag());
            let p = widgets::palette(ui);
            let tint = if link.hovered() || link.dragged() {
                p.text
            } else {
                p.text_dim
            };
            icons::paint(ui, Icon::Link, r.shrink(2.0), tint);
            let label = tr("expression-link");
            link.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, label));
            if link.drag_started_by(egui::PointerButton::Primary) {
                whip::start(
                    ui.ctx(),
                    Whip {
                        from: place.clone(),
                        into_editor: true,
                        start: r.center(),
                    },
                );
            }
            link.on_hover_text(label);
            let add = widgets::icon_button_small(ui, Icon::Plus, tr("expression-insert"));
            egui::Popup::menu(&add).show(|ui| {
                if let Some(text) = insert_menu(ui) {
                    self.insert(text);
                }
            });
            let room = ui.available_width() - if has { 24.0 } else { 0.0 };
            let words = decide_width(ui) <= room;
            // Next to the signs for a draft it would be taken for the one that gives it up.
            if has && (words || !self.changed()) {
                let r = widgets::icon_button_small(ui, Icon::Close, tr("expression-remove"));
                if r.clicked() {
                    self.draft.clear();
                    self.base.clear();
                    self.cursor = 0;
                    edits.push(set(place, None));
                }
            }
            if self.changed() {
                let [apply, cancel] = decide(ui, words);
                if apply {
                    self.todo.push(Todo::Apply);
                }
                if cancel {
                    self.cancel();
                }
            }
        });
    }

    fn write(&mut self, ui: &mut Ui, project: &Project, shown: Option<&Shown>) {
        let p = widgets::palette(ui);
        let ctx = ui.ctx().clone();
        let todo = std::mem::take(&mut self.todo);
        let mut moved = false;
        for t in &todo {
            match t {
                Todo::Take => {
                    if let Some(l) = self.list.take() {
                        self.replace(l.choices.from, &l.choices.all[l.at].text);
                        moved = true;
                    }
                }
                Todo::Cancel => {
                    self.cancel();
                    ctx.memory_mut(|m| m.surrender_focus(text_id()));
                }
                Todo::Suggest => self.suggest(project),
                Todo::Apply => {}
            }
        }
        if let Some(text) = self.insert.take() {
            self.replace(byte(&self.draft, self.cursor), &text);
            moved = true;
        }
        // The window does it when the panel is drawn.
        self.todo
            .extend(todo.into_iter().filter(|t| *t == Todo::Apply));
        if moved || std::mem::take(&mut self.focus) {
            ctx.memory_mut(|m| m.request_focus(text_id()));
            put_cursor(&ctx, self.cursor);
        }
        let place = shown.and_then(|s| s.problem.as_ref()?.place);
        let area = ui.max_rect();
        ui.painter()
            .rect_filled(area, CornerRadius::same(3), p.raised);
        let lines = self.draft.split('\n').count();
        let digits = lines.to_string().len().max(2) as f32;
        let gutter = digits * 7.5 + 14.0;
        let mut layouter = |ui: &Ui, text: &dyn egui::TextBuffer, width: f32| {
            let mut job = layout(text.as_str(), &p);
            job.wrap.max_width = width;
            ui.fonts_mut(|f| f.layout_job(job))
        };
        let scroll = egui::ScrollArea::vertical()
            .id_salt("expression-scroll")
            .auto_shrink([false, false]);
        let output = scroll.show(ui, |ui| {
            // Behind the text, which is laid out after it.
            let behind = ui.painter().add(egui::Shape::Noop);
            let margin = egui::Margin {
                left: gutter as i8,
                right: 6,
                top: 4,
                bottom: 4,
            };
            let field = egui::TextEdit::multiline(&mut self.draft)
                .id(text_id())
                .font(FontId::monospace(13.0))
                .hint_text(tr("expression-hint"))
                .frame(egui::Frame::NONE.inner_margin(margin))
                .desired_width(f32::INFINITY)
                .min_size(Vec2::new(0.0, area.height()))
                .layouter(&mut layouter);
            let out = field.show(ui);
            // The numbers of the lines; that with the mistake stands out.
            let (mut n, mut first) = (1, true);
            for row in &out.galley.rows {
                let r = row.rect().translate(out.galley_pos.to_vec2());
                let wrong = place.is_some_and(|(line, _)| line == n);
                if wrong {
                    let r = Rect::from_x_y_ranges(area.x_range(), r.y_range());
                    let tint = p.error.gamma_multiply(0.18);
                    let mark = egui::Shape::rect_filled(r, CornerRadius::ZERO, tint);
                    if first {
                        ui.painter().set(behind, mark);
                    } else {
                        ui.painter().add(mark);
                    }
                }
                if first {
                    ui.painter().text(
                        pos2(out.galley_pos.x - 8.0, r.center().y),
                        Align2::RIGHT_CENTER,
                        n.to_string(),
                        FontId::monospace(11.0),
                        if wrong { p.error } else { p.text_faint },
                    );
                }
                first = row.ends_with_newline;
                n += usize::from(first);
            }
            // The place itself is underlined.
            if let Some((line, column)) = place {
                let start = line_start(&self.draft, line);
                let at = CCursor::new(start + column.saturating_sub(1));
                let r = out.galley.pos_from_cursor(at);
                let q = r.left_bottom() + out.galley_pos.to_vec2();
                let end = pos2(q.x + 8.0, q.y);
                ui.painter()
                    .line_segment([q, end], egui::Stroke::new(1.5, p.error));
            }
            out
        });
        let out = output.inner;
        // Escape closes the list or gives the draft up, and Tab takes a name from the list.
        if ctx.memory(|m| m.has_focus(text_id())) {
            let filter = egui::EventFilter {
                tab: self.list.is_some() || out.response.changed(),
                horizontal_arrows: true,
                vertical_arrows: true,
                escape: true,
            };
            ctx.memory_mut(|m| m.set_focus_lock_filter(text_id(), filter));
        }
        crate::focus::name(&out.response, tr("panel-expression"));
        if let Some(range) = out.cursor_range {
            self.cursor = range.primary.index.0;
        }
        if out.response.changed() {
            self.suggest(project);
        } else if ui.input(|i| {
            let keys = [Key::ArrowLeft, Key::ArrowRight, Key::Home, Key::End];
            i.pointer.any_pressed() || keys.iter().any(|k| i.key_pressed(*k))
        }) && !self.list_has_pointer(&ctx)
        {
            self.list = None;
        }
        let q = out.galley.pos_from_cursor(CCursor::new(self.cursor));
        self.list_ui(&ctx, q.translate(out.galley_pos.to_vec2()));
    }

    fn list_has_pointer(&self, ctx: &Context) -> bool {
        let r = ctx.memory(|m| m.area_rect(list_id()));
        let q = ctx.input(|i| i.pointer.interact_pos());
        r.zip(q).is_some_and(|(r, q)| r.contains(q))
    }

    /// The names to choose from, under the cursor.
    fn list_ui(&mut self, ctx: &Context, cursor: Rect) {
        let Some(l) = &mut self.list else {
            return;
        };
        let p = widgets::palette_of(ctx);
        let font = FontId::monospace(12.0);
        let names = l
            .choices
            .all
            .iter()
            .map(|c| match c.name.strip_suffix('(') {
                Some(n) => format!("{n}()"),
                None => c.name.clone(),
            });
        let names: Vec<String> = names.collect();
        let moved = std::mem::replace(&mut l.seen, l.at) != l.at;
        let at = l.at;
        let mut taken = None;
        let list = |ui: &mut Ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            // As wide as the longest name, within reason.
            let wide = |n: &String| {
                let n = ui.painter().layout_no_wrap(n.clone(), font.clone(), p.text);
                n.size().x + 12.0
            };
            let width = names.iter().map(wide).fold(220.0, f32::max).min(340.0);
            for (i, name) in names.iter().enumerate() {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(width, LINE), Sense::click());
                if i == at || resp.hovered() {
                    let bg = if i == at { p.selected } else { p.hover };
                    ui.painter().rect_filled(r, CornerRadius::same(2), bg);
                }
                if i == at && moved {
                    ui.scroll_to_rect(r, None);
                }
                let room = r.shrink2(Vec2::new(6.0, 0.0));
                let cut = widgets::text_in(ui, room, name, font.clone(), p.text);
                resp.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::ListBoxOption, true, i == at, name)
                });
                if resp.clicked() {
                    taken = Some(i);
                }
                if cut {
                    resp.on_hover_text(name);
                }
            }
        };
        let area = egui::Area::new(list_id())
            .order(egui::Order::Foreground)
            .fixed_pos(cursor.left_bottom() + Vec2::new(-4.0, 2.0))
            .constrain(true)
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style())
                    .inner_margin(egui::Margin::same(2))
                    .show(ui, |ui| {
                        let most = LIST as f32 * LINE;
                        crate::dialogs::scrolled(ui).max_height(most).show(ui, list);
                    });
            });
        // A click on the bar is none elsewhere: the text keeps the focus, and the list stays.
        let clicked = ctx.input(|i| i.pointer.any_click());
        if clicked && area.response.contains_pointer() {
            ctx.memory_mut(|m| m.request_focus(text_id()));
        }
        if let (Some(i), Some(l)) = (taken, self.list.take_if(|_| taken.is_some())) {
            self.replace(l.choices.from, &l.choices.all[i].text);
            self.focus = true;
            ctx.request_repaint();
        }
    }

    /// Under the text: the value, or what is wrong and where. A click on that goes there.
    fn foot(&mut self, ui: &mut Ui, place: &Place, shown: Option<&Shown>) {
        let p = widgets::palette(ui);
        ui.add_space(4.0);
        let line = |ui: &mut Ui, text: String, color: Color32| {
            let text = egui::RichText::new(text).size(12.0).color(color);
            ui.add(egui::Label::new(text).truncate())
        };
        if let Some(wrong) = shown.and_then(|s| s.problem.as_ref()) {
            let text = match wrong.place {
                Some((n, column)) => trf(
                    "expression-wrong-at",
                    &[
                        ("line", (n as i64).into()),
                        ("column", (column as i64).into()),
                        ("why", wrong.message.as_str().into()),
                    ],
                ),
                None => wrong.message.clone(),
            };
            // As many lines as there is room for: the reason is at the end.
            let font = FontId::proportional(12.0);
            let mut job = LayoutJob::simple(text, font, p.error, ui.available_width());
            let rows = ui.available_height() / line_height(ui);
            job.wrap.max_rows = (rows as usize).max(1);
            let r = ui.add(egui::Label::new(job)).on_hover_text(&wrong.message);
            if let Some((n, column)) = wrong.place
                && r.interact(Sense::click())
                    .on_hover_cursor(egui::CursorIcon::PointingHand)
                    .clicked()
            {
                self.cursor = line_start(&self.draft, n) + column.saturating_sub(1);
                self.focus = true;
            }
            return;
        }
        let value = shown.and_then(|s| s.value.as_ref());
        if let Some(v) = value {
            let text = told(v);
            line(
                ui,
                trf("expression-gives", &[("value", text.into())]),
                p.text_dim,
            );
        } else if !self.changed() {
            let off = now(ui.ctx())
                .and_then(|n| written(place, &n.project))
                .is_some_and(|e| !e.enabled);
            if off {
                line(ui, tr("expression-is-off").to_owned(), p.text_dim);
            }
        }
    }
}

/// Of a line under the text.
fn line_height(ui: &Ui) -> f32 {
    ui.fonts_mut(|f| f.row_height(&FontId::proportional(12.0)))
}

fn list_id() -> egui::Id {
    egui::Id::unique("expression-list")
}

fn set(place: &Place, expression: Option<Expression>) -> Edit {
    let command = Command::SetExpression {
        at: place.at,
        path: place.path.clone(),
        expression,
    };
    (command, None)
}

fn put_cursor(ctx: &Context, at: usize) {
    let mut state = egui::TextEdit::load_state(ctx, text_id()).unwrap_or_default();
    let at = CCursorRange::one(CCursor::new(at));
    state.cursor.set_char_range(Some(at));
    state.store(ctx, text_id());
}

/// The letters before line `n`, which counts from 1.
fn line_start(text: &str, n: usize) -> usize {
    let lines = text.split('\n').take(n.saturating_sub(1));
    lines.map(|l| l.chars().count() + 1).sum()
}

/// A value in a line.
fn told(v: &mish_core::Value) -> String {
    use mish_core::Value;
    let number = |x: &f64| {
        let s = format!("{x:.3}");
        let s = s.trim_end_matches('0').trim_end_matches('.');
        if s == "-0" { "0" } else { s }.to_owned()
    };
    match v {
        Value::Text(t) => t.lines().next().unwrap_or_default().to_owned(),
        Value::Enum(i) => (i + 1).to_string(),
        Value::Path(p) => trf(
            "prop-path-vertices",
            &[("n", (p.vertices.len() as i64).into())],
        ),
        v => v
            .components()
            .iter()
            .map(number)
            .collect::<Vec<_>>()
            .join(", "),
    }
}

/// The text with its colours.
fn layout(text: &str, p: &Palette) -> LayoutJob {
    let mut job = LayoutJob::default();
    let own = |look| {
        let dark = |a: [u8; 3], b: [u8; 3]| {
            let [r, g, b] = if p.light { b } else { a };
            Color32::from_rgb(r, g, b)
        };
        match look {
            Look::Plain => p.text,
            Look::Comment => p.text_dim,
            Look::Known => p.accent,
            Look::Keyword => dark([0xC5, 0xA3, 0xE6], [0x74, 0x3A, 0xA0]),
            Look::Number => dark([0xE8, 0xB0, 0x84], [0x96, 0x46, 0x0E]),
            Look::Text => dark([0x9F, 0xCF, 0x90], [0x2C, 0x6A, 0x2A]),
        }
    };
    let mut put = |part: &str, look| {
        let format = TextFormat::simple(FontId::monospace(13.0), own(look));
        job.append(part, 0.0, format);
    };
    let mut end = 0;
    for (r, look) in words::looks(text) {
        end = r.end;
        put(&text[r], look);
    }
    put(&text[end..], Look::Plain);
    job
}

/// What is done with a draft: it counts, or it is given up.
const DECIDE: [(&str, Icon); 2] = [
    ("expression-apply", Icon::Check),
    ("button-cancel", Icon::Undo),
];

/// How wide the buttons for a draft are with words on them.
fn decide_width(ui: &Ui) -> f32 {
    let space = ui.spacing();
    let around = 2.0 * space.button_padding.x + space.item_spacing.x;
    let font = FontId::proportional(12.0);
    let wide = |(key, _): (&str, Icon)| {
        let text = tr(key).to_owned();
        let text = ui
            .painter()
            .layout_no_wrap(text, font.clone(), Color32::WHITE);
        text.size().x + around
    };
    DECIDE.map(wide).iter().sum()
}

/// The buttons for a draft, with `words` or with signs, and which was clicked.
fn decide(ui: &mut Ui, words: bool) -> [bool; 2] {
    DECIDE.map(|(key, icon)| {
        let r = if words {
            ui.button(egui::RichText::new(tr(key)).size(12.0))
        } else {
            widgets::icon_button_small(ui, icon, tr(key))
        };
        r.clicked()
    })
}

/// What can be written, by what it belongs to.
fn insert_menu(ui: &mut Ui) -> Option<String> {
    let globals: Vec<&str> = words::GLOBAL.to_vec();
    let groups: [(&str, &str, &[&str]); 5] = [
        ("expression-menu-property", "", words::PROPERTY),
        ("expression-menu-layer", "thisLayer.", words::LAYER),
        ("expression-menu-transform", "transform.", words::TRANSFORM),
        ("expression-menu-comp", "thisComp.", words::COMP),
        ("expression-menu-functions", "", &globals),
    ];
    let mut chosen = None;
    for (key, before, all) in groups {
        ui.menu_button(tr(key), |ui| {
            egui::ScrollArea::vertical()
                .max_height(320.0)
                .show(ui, |ui| {
                    ui.set_min_width(200.0);
                    for w in all {
                        let name = match w.strip_suffix('(') {
                            Some(n) => format!("{n}()"),
                            None => (*w).to_owned(),
                        };
                        let text = egui::RichText::new(name).font(FontId::monospace(12.0));
                        if ui.button(text).clicked() {
                            chosen = Some(format!("{before}{w}"));
                            ui.close();
                        }
                    }
                });
        });
    }
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_colours_leave_the_text_as_it_is() {
        let p = crate::theme::Theme::Graphite.palette();
        for text in ["", "wiggle(2, 30) // so\n\"я\" ", "'open\n1"] {
            assert_eq!(layout(text, &p).text, text);
        }
    }

    #[test]
    fn letters_and_lines_are_counted_from_the_start() {
        let text = "я = 1;\nb\n\nc";
        assert_eq!([1, 2, 3, 4].map(|n| line_start(text, n)), [0, 7, 9, 10]);
        assert_eq!(&text[byte(text, 7)..], "b\n\nc");
        assert_eq!(byte(text, 99), text.len());
    }
}
