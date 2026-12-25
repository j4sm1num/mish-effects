// SPDX-License-Identifier: GPL-3.0-only
//! The Effects & Presets panel: all effects by category and the user's presets, with a
//! search. They are put on the selected layers with a double click or Enter, or dragged onto
//! a layer.

use super::{ALL, What};
use crate::i18n::{Lang, tr, tr_in, trf};
use crate::icons::{self, Icon};
use crate::panels::Request;
use crate::widgets::{self, Lead, Row};
use egui::{Sense, Ui, Vec2};
use mish_project::preset::{Preset, Presets};
use std::collections::HashSet;

/// The name of the presets' section; the others are called by their category.
const PRESETS: &str = "effects-presets";

/// What the panel remembers, and the presets there are.
#[derive(Default)]
pub struct State {
    /// None in tests and screenshots: then there is nowhere to keep presets.
    pub folder: Option<Presets>,
    pub presets: Vec<Preset>,
    /// Files that are no presets this program can read.
    pub broken: usize,
    pub search: String,
    pub chosen: Option<What>,
    closed: HashSet<&'static str>,
    /// The search gets the focus on the next draw.
    pub find: bool,
}

impl State {
    pub fn new(folder: Option<Presets>) -> State {
        let mut st = State {
            folder,
            ..State::default()
        };
        st.reload();
        st
    }

    /// Read the presets again, after a change or for those that were copied into the folder.
    pub fn reload(&mut self) {
        if let Some(f) = &self.folder {
            (self.presets, self.broken) = f.read();
        }
        if let Some(What::Preset(_)) = self.chosen {
            self.chosen = None;
        }
    }

    pub fn name(&self, what: What) -> &str {
        match what {
            What::Effect(kind) => super::find(kind).map_or(kind, |n| tr(n.key)),
            What::Preset(i) => self.presets.get(i).map_or("", |p| &p.name),
        }
    }

    /// The sections with what the search leaves in them. Effects are found by their English
    /// names too: lessons use those.
    fn found(&self) -> Vec<(&'static str, Vec<What>)> {
        let q = self.search.trim().to_lowercase();
        let hit = |name: &str| name.to_lowercase().contains(&q);
        let presets = (0..self.presets.len()).filter(|i| hit(&self.presets[*i].name));
        let mut out = vec![(PRESETS, presets.map(What::Preset).collect::<Vec<_>>())];
        for n in ALL.iter() {
            if out.last().is_none_or(|(key, _)| *key != n.category) {
                out.push((n.category, Vec::new()));
            }
            let names = [tr(n.key), tr_in(Lang::En, n.key), tr(n.category)];
            if let Some((_, all)) = out.last_mut()
                && names.into_iter().any(hit)
            {
                all.push(What::Effect(n.of.id));
            }
        }
        out.retain(|(_, all)| !all.is_empty());
        out
    }
}

/// `ready`: there are selected layers that can have effects.
pub fn show(ui: &mut Ui, st: &mut State, ready: bool, out: &mut Vec<Request>) {
    search(ui, st, ready, out);
    let sections = st.found();
    // What there is to say is at the bottom, where it does not move the rows.
    let mut area = ui.available_rect_before_wrap();
    let line = area.split_top_bottom_at_y(area.bottom() - widgets::ROW).1;
    area.max.y = line.top();
    if sections.is_empty() {
        let mut above = ui.new_child(egui::UiBuilder::new().max_rect(area));
        widgets::empty(&mut above, Icon::Search, tr("project-nothing-found"), "");
    }
    egui::ScrollArea::vertical()
        .max_height(area.height())
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (key, all) in sections {
                section(ui, st, key, &all, ready, out);
            }
            crate::focus::follow(ui);
        });
    let p = widgets::palette(ui);
    let text = if !ready {
        Some((tr("effects-pick-layer").to_owned(), p.text_dim))
    } else if st.broken > 0 {
        let n = [("n", (st.broken as i64).into())];
        Some((trf("effects-broken-presets", &n), p.warn))
    } else {
        None
    };
    if let Some((text, color)) = text {
        let mut below =
            ui.new_child(egui::UiBuilder::new().max_rect(line.shrink2([8.0, 0.0].into())));
        below.centered_and_justified(|ui| {
            widgets::label(ui, &text, 11.0, color);
        });
    }
}

/// The search field. While typing, the arrows go through what is found and Enter applies it.
fn search(ui: &mut Ui, st: &mut State, ready: bool, out: &mut Vec<Request>) {
    let p = widgets::palette(ui);
    let inner = egui::Margin::symmetric(8, 4);
    egui::Frame::new().inner_margin(inner).show(ui, |ui| {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
            icons::paint(ui, Icon::Search, r.shrink(1.0), p.text_dim);
            let hint = tr("effects-search");
            let width = (ui.available_width() - 28.0).max(40.0);
            let shown = widgets::hint(ui, hint, width);
            let field = egui::TextEdit::singleline(&mut st.search)
                .hint_text(shown)
                .desired_width(width);
            let r = ui.add(field);
            crate::focus::name(&r, hint);
            if std::mem::take(&mut st.find) {
                r.request_focus();
            }
            let all: Vec<What> = st.found().into_iter().flat_map(|(_, a)| a).collect();
            if r.changed() {
                st.chosen = all.first().copied().filter(|_| !st.search.is_empty());
            }
            let key = |k| ui.input(|i| i.key_pressed(k));
            if r.has_focus() {
                let at = st.chosen.and_then(|c| all.iter().position(|w| *w == c));
                let to = match at {
                    _ if key(egui::Key::ArrowDown) => Some(at.map_or(0, |i| i + 1)),
                    Some(i) if key(egui::Key::ArrowUp) => Some(i.saturating_sub(1)),
                    _ => None,
                };
                if let Some(to) = to.filter(|_| !all.is_empty()) {
                    st.chosen = Some(all[to.min(all.len() - 1)]);
                }
            }
            if r.lost_focus() && key(egui::Key::Escape) {
                st.search.clear();
            }
            if r.lost_focus()
                && key(egui::Key::Enter)
                && ready
                && let Some(what) = st.chosen.filter(|c| all.contains(c))
            {
                out.push(Request::Effect(what, None));
            }
            if !st.search.is_empty()
                && widgets::icon_button_small(ui, Icon::Close, tr("project-search-clear")).clicked()
            {
                st.search.clear();
            }
        });
    });
}

fn section(
    ui: &mut Ui,
    st: &mut State,
    key: &'static str,
    all: &[What],
    ready: bool,
    out: &mut Vec<Request>,
) {
    // A search looks into what is closed.
    let searching = !st.search.trim().is_empty();
    let open = searching || !st.closed.contains(key);
    let lead = if open { Icon::FolderOpen } else { Icon::Folder };
    let head = Row {
        depth: 0,
        fold: Some(open),
        lead: Lead::Icon(lead),
        name: tr(key),
        detail: "",
        selected: false,
        open: false,
        alternate: false,
    };
    let head = head.show(ui);
    if head.clicked() && !searching && !st.closed.remove(key) {
        st.closed.insert(key);
    }
    if !open {
        return;
    }
    for what in all {
        let what = *what;
        let icon = match what {
            What::Effect(_) => Icon::Effect,
            What::Preset(_) => Icon::Preset,
        };
        let row = Row {
            depth: 1,
            fold: None,
            lead: Lead::Icon(icon),
            name: st.name(what),
            detail: "",
            selected: st.chosen == Some(what),
            open: false,
            alternate: false,
        };
        let r = row.show(ui).interact(Sense::DRAG);
        // The keyboard has no second click: what has the focus is what is meant.
        let pressed = r.clicked() && r.interact_pointer_pos().is_none();
        if r.clicked() || r.secondary_clicked() {
            st.chosen = Some(what);
        }
        if (r.double_clicked() || pressed) && ready {
            out.push(Request::Effect(what, None));
        }
        if r.drag_started_by(egui::PointerButton::Primary) {
            st.chosen = Some(what);
            egui::DragAndDrop::set_payload(ui.ctx(), what);
        }
        r.context_menu(|ui| {
            widgets::menu_frame(ui, 220.0);
            if widgets::menu_item(ui, tr("effects-apply"), None, ready).clicked() {
                out.push(Request::Effect(what, None));
                ui.close();
            }
            if let What::Preset(i) = what {
                // One step more: a file that is deleted does not come back with Undo.
                ui.menu_button(tr("effects-delete-preset"), |ui| {
                    if ui.button(tr("effects-delete-for-good")).clicked() {
                        out.push(Request::DeletePreset(i));
                        ui.close();
                    }
                });
            }
        });
    }
}

/// The name of what is dragged, next to the pointer.
pub fn drag_label(ctx: &egui::Context, st: &State) {
    let Some(what) = egui::DragAndDrop::payload::<What>(ctx) else {
        return;
    };
    let Some(at) = ctx.input(|i| i.pointer.interact_pos()) else {
        return;
    };
    ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
    let p = widgets::palette_of(ctx);
    let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("effect_drag"));
    let painter = ctx.layer_painter(layer);
    let font = egui::FontId::proportional(12.0);
    let text = painter.layout_no_wrap(st.name(*what).to_owned(), font, p.text);
    let size = text.size() + Vec2::new(16.0, 8.0);
    let r = egui::Rect::from_min_size(at + Vec2::new(12.0, 10.0), size);
    painter.rect_filled(r, egui::CornerRadius::same(4), p.raised);
    painter.galley(r.min + Vec2::new(8.0, 4.0), text, p.text);
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable as _};

    #[test]
    fn rows_are_applied_with_a_double_click() {
        let mut h = Harness::builder()
            // As fast as a screen, for double clicks.
            .with_step_dt(1.0 / 60.0)
            .build_ui_state(
                |ui, (st, ready, out): &mut (State, bool, Vec<Request>)| show(ui, st, *ready, out),
                (State::default(), false, Vec::new()),
            );
        for (ready, clicks, wanted) in [(false, 2, 0), (true, 1, 0), (true, 2, 1)] {
            h.state_mut().1 = ready;
            let row = h.get_by_role_and_label(egui::Role::ListItem, tr("effect-tint"));
            let at = row.rect().center();
            for _ in 0..clicks {
                h.hover_at(at);
                h.drag_at(at);
                h.drop_at(at);
            }
            // Longer than a double click.
            h.run_steps(40);
            assert_eq!(h.state().2.len(), wanted, "{ready} {clicks}");
        }
        assert_eq!(h.state().2, [Request::Effect(What::Effect("tint"), None)]);
        // A closed section has no rows, except in a search.
        let head = h.get_by_label(tr("effects-category-color"));
        head.click();
        h.run_steps(3);
        assert!(h.query_by_label(tr("effect-tint")).is_none());
        h.state_mut().0.search = "tint".into();
        h.run_steps(3);
        assert!(h.query_by_label(tr("effect-tint")).is_some());
    }

    #[test]
    fn a_search_finds_names_in_both_languages_and_categories() {
        let mut st = State::default();
        let found =
            |st: &State| -> Vec<What> { st.found().into_iter().flat_map(|(_, a)| a).collect() };
        let all = found(&st);
        assert_eq!(all.len(), ALL.len());
        for q in [
            "TINT",
            " tint ",
            tr("effect-tint"),
            tr("effects-category-color"),
        ] {
            st.search = q.into();
            assert!(found(&st).contains(&What::Effect("tint")), "{q}");
        }
        st.search = "no such thing".into();
        assert!(found(&st).is_empty());
        st.presets = vec![Preset {
            name: "Such a thing".into(),
            effects: Vec::new(),
        }];
        st.search = "SUCH".into();
        assert_eq!(st.found(), [(PRESETS, vec![What::Preset(0)])]);
        assert_eq!(st.name(What::Preset(0)), "Such a thing");
    }
}
