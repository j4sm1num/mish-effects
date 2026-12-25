// SPDX-License-Identifier: GPL-3.0-only
//! Small controls built on the theme palette and the icon set, so every panel shares the
//! same row height, hover, selection and disabled looks.

use crate::actions::Chord;
use crate::icons::{self, Icon};
use crate::theme::{Palette, SEMIBOLD};
use egui::{
    Color32, CornerRadius, FontFamily, FontId, Galley, Rect, Response, Sense, Stroke, Ui, Vec2,
    pos2,
};
use std::borrow::Cow;

/// Height of list rows and toolbar buttons: six steps of the 4 px grid.
pub const ROW: f32 = 24.0;
const ICON: f32 = 16.0;

/// The palette of the current theme, set by `theme::apply`.
pub fn palette(ui: &Ui) -> Palette {
    palette_of(ui.ctx())
}

pub fn palette_of(ctx: &egui::Context) -> Palette {
    ctx.data(|d| d.get_temp::<Palette>(egui::Id::unique(PALETTE)))
        .unwrap_or_else(|| crate::theme::Theme::Graphite.palette())
}

pub const PALETTE: &str = "mish-palette";

/// A square button showing an icon; it gets a background only under the pointer.
/// An icon button whose tooltip is drawn by `tip` (text with a shortcut, for example).
pub fn icon_button_with(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    enabled: bool,
    tip: impl FnOnce(&mut Ui),
) -> Response {
    let p = palette(ui);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(ROW + 4.0), sense);
    if ui.is_rect_visible(rect) {
        let bg = if !enabled {
            Color32::TRANSPARENT
        } else if resp.is_pointer_button_down_on() {
            p.pressed
        } else if resp.hovered() {
            p.hover
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, CornerRadius::same(4), bg);
        let tint = if enabled { p.text } else { p.text_faint };
        icons::paint(
            ui,
            icon,
            Rect::from_center_size(rect.center(), Vec2::splat(ICON)),
            tint,
        );
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    resp.on_hover_ui(tip)
}

/// A 20 px icon button for rows in lists and dialogs.
pub fn icon_button_small(ui: &mut Ui, icon: Icon, tooltip: &str) -> Response {
    icon_button_lit(ui, icon, false, tooltip)
}

/// The same in the accent colour if it is `lit`: behind it something is not as usual.
pub fn icon_button_lit(ui: &mut Ui, icon: Icon, lit: bool, tooltip: &str) -> Response {
    let p = palette(ui);
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let bg = if resp.is_pointer_button_down_on() {
            p.pressed
        } else if resp.hovered() {
            p.hover
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, CornerRadius::same(4), bg);
        let tint = if lit {
            p.accent
        } else if resp.hovered() {
            p.text
        } else {
            p.text_dim
        };
        icons::paint(
            ui,
            icon,
            Rect::from_center_size(rect.center(), Vec2::splat(12.0)),
            tint,
        );
    }
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tooltip));
    resp.on_hover_text(tooltip)
}

/// An icon button that stays pressed while `on`, its icon in the accent colour.
pub fn toggle(ui: &mut Ui, icon: Icon, on: bool, tooltip: &str) -> Response {
    let p = palette(ui);
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(ROW + 4.0), Sense::click());
    if ui.is_rect_visible(rect) {
        let bg = if resp.is_pointer_button_down_on() {
            p.pressed
        } else if on {
            p.raised
        } else if resp.hovered() {
            p.hover
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, CornerRadius::same(4), bg);
        let tint = if on {
            p.accent
        } else if resp.hovered() {
            p.text
        } else {
            p.text_dim
        };
        icons::paint(
            ui,
            icon,
            Rect::from_center_size(rect.center(), Vec2::splat(ICON)),
            tint,
        );
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, true, on, tooltip));
    resp.on_hover_text(tooltip)
}

/// A 20 px [`toggle`] for tool bars.
pub fn toggle_small(ui: &mut Ui, icon: Icon, on: bool, enabled: bool, tooltip: &str) -> Response {
    let p = palette(ui);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(20.0), sense);
    if ui.is_rect_visible(rect) {
        let bg = if enabled && resp.is_pointer_button_down_on() {
            p.pressed
        } else if on {
            p.raised
        } else if enabled && resp.hovered() {
            p.hover
        } else {
            Color32::TRANSPARENT
        };
        ui.painter().rect_filled(rect, CornerRadius::same(4), bg);
        let tint = if !enabled {
            p.text_faint
        } else if on {
            p.accent
        } else if resp.hovered() {
            p.text
        } else {
            p.text_dim
        };
        icons::paint(
            ui,
            icon,
            Rect::from_center_size(rect.center(), Vec2::splat(12.0)),
            tint,
        );
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, on, tooltip));
    resp.on_hover_text(tooltip)
}

/// Mark all the text of a field, so that typing replaces it.
pub fn select_all(ui: &Ui, field: egui::Id, text: &str) {
    use egui::text::{CCursor, CCursorRange};
    if let Some(mut s) = egui::TextEdit::load_state(ui.ctx(), field) {
        let end = CCursor::new(text.chars().count());
        s.cursor
            .set_char_range(Some(CCursorRange::two(CCursor::new(0), end)));
        s.store(ui.ctx(), field);
    }
}

/// What leads a list row.
#[derive(Clone, Copy, Debug)]
pub enum Lead {
    Icon(Icon),
    /// A colour chip, for solids.
    Swatch(Color32),
}

/// A full-width list row: optional chevron, lead icon, name, and dim details on the right.
#[derive(Debug)]
pub struct Row<'a> {
    pub depth: usize,
    /// `Some(open)` for rows that fold (folders).
    pub fold: Option<bool>,
    pub lead: Lead,
    pub name: &'a str,
    pub detail: &'a str,
    pub selected: bool,
    /// What the row stands for is open in another panel.
    pub open: bool,
    pub alternate: bool,
}

impl Row<'_> {
    /// Where the name starts, from the left of the row.
    pub fn name_at(depth: usize) -> f32 {
        8.0 + depth as f32 * 16.0 + 16.0 + ICON + 8.0
    }

    pub fn show(self, ui: &mut Ui) -> Response {
        let p = palette(ui);
        let width = ui.available_width();
        let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, ROW), Sense::click());
        let (name, selected) = (self.name.to_owned(), self.selected);
        resp.widget_info(|| {
            egui::WidgetInfo::selected(egui::Role::ListItem, true, selected, &name)
        });
        if !ui.is_rect_visible(rect) {
            return resp;
        }
        let painter = ui.painter();
        let bg = if self.selected {
            p.selected
        } else if resp.hovered() {
            p.hover
        } else if self.alternate {
            p.row_alt
        } else {
            Color32::TRANSPARENT
        };
        painter.rect_filled(rect, CornerRadius::ZERO, bg);
        if self.open {
            let bar = Rect::from_min_size(rect.min, Vec2::new(2.0, rect.height()));
            painter.rect_filled(bar, CornerRadius::ZERO, p.accent);
        }
        let mut x = rect.left() + 8.0 + self.depth as f32 * 16.0;
        let cy = rect.center().y;
        if let Some(open) = self.fold {
            let icon = if open {
                Icon::ChevronDown
            } else {
                Icon::ChevronRight
            };
            icons::paint(
                ui,
                icon,
                Rect::from_center_size(egui::pos2(x + 6.0, cy), Vec2::splat(12.0)),
                p.text_dim,
            );
        }
        x += 16.0;
        let lead_rect = Rect::from_min_size(egui::pos2(x, cy - ICON / 2.0), Vec2::splat(ICON));
        match self.lead {
            Lead::Icon(icon) => icons::paint(ui, icon, lead_rect, p.text_dim),
            Lead::Swatch(c) => {
                let r = lead_rect.shrink(2.5);
                painter.rect_filled(r, CornerRadius::same(2), c);
                painter.rect_stroke(
                    r,
                    CornerRadius::same(2),
                    Stroke::new(1.0, Color32::from_white_alpha(40)),
                    egui::StrokeKind::Inside,
                );
            }
        }
        x += ICON + 8.0;
        // The name keeps at least this much room; details give way first.
        const NAME_MIN: f32 = 120.0;
        let detail_size = if self.detail.is_empty() {
            0.0
        } else {
            painter
                .layout_no_wrap(self.detail.to_owned(), FontId::monospace(11.0), p.text_dim)
                .size()
                .x
        };
        let show_detail =
            detail_size > 0.0 && rect.right() - 8.0 - detail_size - 16.0 - x >= NAME_MIN;
        let detail_w = if !show_detail {
            0.0
        } else {
            let g =
                painter.layout_no_wrap(self.detail.to_owned(), FontId::monospace(11.0), p.text_dim);
            let w = g.size().x;
            painter.galley(
                egui::pos2(rect.right() - 8.0 - w, cy - g.size().y / 2.0),
                g,
                p.text_dim,
            );
            w + 16.0
        };
        let name_rect = Rect::from_min_max(
            egui::pos2(x, rect.top()),
            egui::pos2(rect.right() - 8.0 - detail_w, rect.bottom()),
        );
        let font = if self.open {
            FontId::new(13.0, FontFamily::Name(SEMIBOLD.into()))
        } else {
            FontId::proportional(13.0)
        };
        if text_in(ui, name_rect, self.name, font, p.text) {
            resp.on_hover_text(self.name)
        } else {
            resp
        }
    }
}

/// The name of something in the room there is for it. One that is too long, as in some
/// languages, ends with "…", and the pointer over it shows it whole. True if it was cut.
pub fn name_in(ui: &Ui, room: Rect, id: egui::Id, name: &str, size: f32, color: Color32) -> bool {
    let cut = text_in(ui, room, name, FontId::proportional(size), color);
    if cut {
        ui.interact(room, id, Sense::hover()).on_hover_text(name);
    }
    cut
}

/// A text as it goes into `width` points, if it is one that egui would cut at the wrong end;
/// see [`crate::i18n::cut_short`]. All others egui cuts by itself.
pub fn shortened<'a>(ui: &Ui, text: &'a str, font: &FontId, width: f32) -> Cow<'a, str> {
    let wide = |t: &str| {
        let line = ui
            .painter()
            .layout_no_wrap(t.to_owned(), font.clone(), Color32::WHITE);
        line.size().x
    };
    let short = crate::i18n::cut_short(text, |t| wide(t) <= width);
    short.map_or(Cow::Borrowed(text), Cow::Owned)
}

/// What an empty text field of `width` points says it is for.
pub fn hint<'a>(ui: &Ui, text: &'a str, width: f32) -> Cow<'a, str> {
    // The field keeps the text off its edges, like a button.
    let ends = 2.0 * ui.spacing().button_padding.x + 2.0;
    shortened(ui, text, &FontId::proportional(13.0), width - ends)
}

/// What is chosen in a list of `width` points, beside its arrow.
pub fn chosen<'a>(ui: &Ui, text: &'a str, width: f32) -> Cow<'a, str> {
    let space = ui.spacing();
    let rest = 2.0 * space.button_padding.x + space.icon_width + space.icon_spacing;
    shortened(ui, text, &FontId::proportional(13.0), width - rest)
}

/// One line as a label that ends with "…" if there is no room for all of it; then the pointer
/// over it shows it whole.
pub fn label(ui: &mut Ui, text: &str, size: f32, color: Color32) -> Response {
    let short = shortened(ui, text, &FontId::proportional(size), ui.available_width());
    let cut = matches!(short, Cow::Owned(_));
    let line = egui::RichText::new(short).size(size).color(color);
    let r = ui.add(egui::Label::new(line).truncate());
    if !cut {
        return r;
    }
    r.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, text));
    r.on_hover_text(text)
}

/// One line of text in the room there is for it, with "…" at its end if it is too long. True
/// if it was cut: the caller then shows it whole under the pointer.
pub fn text_in(ui: &Ui, room: Rect, text: &str, font: FontId, color: Color32) -> bool {
    let short = shortened(ui, text, &font, room.width());
    let turned = matches!(short, Cow::Owned(_));
    let mut job = egui::text::LayoutJob::simple_singleline(short.into_owned(), font, color);
    job.wrap = egui::text::TextWrapping::truncate_at_width(room.width().max(0.0));
    let text = ui.painter().layout_job(job);
    let cut = text.elided || turned;
    let at = pos2(room.left(), room.center().y - text.size().y / 2.0);
    ui.painter().galley(at, text, color);
    cut
}

/// A hint in the middle of `room`: smaller and in several lines if one is too long for it.
pub fn note_in(ui: &Ui, room: Rect, text: &str) {
    let color = palette(ui).text_faint;
    let lay = |size: f32| centred(ui, text, size, color, room.width());
    let mut lines = lay(13.0);
    if lines.rows.len() > 1 {
        lines = lay(11.0);
    }
    let at = pos2(room.center().x, room.center().y - lines.size().y / 2.0);
    ui.painter().with_clip_rect(room).galley(at, lines, color);
}

/// Text in the middle, in as many lines as it needs.
fn centred(ui: &Ui, text: &str, size: f32, color: Color32, width: f32) -> std::sync::Arc<Galley> {
    let font = FontId::proportional(size);
    let mut job = egui::text::LayoutJob::simple(text.to_owned(), font, color, width);
    job.halign = egui::Align::Center;
    ui.painter().layout_job(job)
}

/// A centred placeholder for a panel with nothing to show: what is missing and what to do.
pub fn empty(ui: &mut Ui, icon: Icon, title: &str, hint: &str) {
    const PICTURE: f32 = 28.0;
    let p = palette(ui);
    let rect = ui.available_rect_before_wrap();
    ui.allocate_rect(rect, Sense::hover());
    let width = (rect.width() - 24.0).max(40.0);
    let title = centred(ui, title, 13.0, p.text_dim, width);
    let hint = (!hint.is_empty()).then(|| centred(ui, hint, 11.0, p.text_faint, width));
    let text = title.size().y + hint.as_ref().map_or(0.0, |h| h.size().y + 4.0);
    // In a low panel the words matter more than the picture.
    let picture = PICTURE + 8.0;
    let all = text + picture;
    let shown = all <= rect.height();
    let mut at = rect.center() - Vec2::new(0.0, if shown { all } else { text } / 2.0);
    if shown {
        let place = pos2(at.x, at.y + PICTURE / 2.0);
        let place = Rect::from_center_size(place, Vec2::splat(PICTURE));
        icons::paint(ui, icon, place, p.text_faint);
        at.y += picture;
    }
    let below = at + Vec2::new(0.0, title.size().y + 4.0);
    ui.painter().galley(at, title, p.text_dim);
    if let Some(hint) = hint {
        ui.painter().galley(below, hint, p.text_faint);
    }
}

/// How a shortcut is drawn: macOS key symbols as icons, words elsewhere.
enum KeyPart {
    Icon(Icon),
    Text(String),
}

fn key_parts(c: Chord) -> Vec<KeyPart> {
    if cfg!(target_os = "macos") {
        let mut v = Vec::new();
        for (on, icon) in [
            (c.alt, Icon::KeyOption),
            (c.shift, Icon::KeyShift),
            (c.primary, Icon::KeyCmd),
        ] {
            if on {
                v.push(KeyPart::Icon(icon));
            }
        }
        v.push(KeyPart::Text(crate::actions::key_name(c.key).to_owned()));
        v
    } else {
        vec![KeyPart::Text(c.text())]
    }
}

const KEY_ICON: f32 = 11.0;
const KEY_GAP: f32 = 1.0;

/// Width of a shortcut drawn by [`paint_shortcut`].
pub fn shortcut_width(ui: &Ui, c: Chord) -> f32 {
    key_parts(c)
        .iter()
        .map(|p| match p {
            KeyPart::Icon(_) => KEY_ICON + KEY_GAP,
            KeyPart::Text(t) => {
                ui.painter()
                    .layout_no_wrap(t.clone(), FontId::monospace(12.0), Color32::WHITE)
                    .size()
                    .x
            }
        })
        .sum()
}

/// Draw a shortcut with its left edge at `left` (vertically centred on it).
pub fn paint_shortcut(ui: &Ui, left: egui::Pos2, c: Chord, color: Color32) {
    let mut x = left.x;
    for part in key_parts(c) {
        match part {
            KeyPart::Icon(icon) => {
                let r = Rect::from_min_size(
                    egui::pos2(x, left.y - KEY_ICON / 2.0),
                    Vec2::splat(KEY_ICON),
                );
                icons::paint(ui, icon, r, color);
                x += KEY_ICON + KEY_GAP;
            }
            KeyPart::Text(t) => {
                let g = ui
                    .painter()
                    .layout_no_wrap(t, FontId::monospace(12.0), color);
                let w = g.size().x;
                ui.painter()
                    .galley(egui::pos2(x, left.y - g.size().y / 2.0), g, color);
                x += w;
            }
        }
    }
}

/// A shortcut as an inline widget, for tooltips.
pub fn shortcut(ui: &mut Ui, c: Chord, color: Color32) -> Response {
    let (rect, resp) =
        ui.allocate_exact_size(Vec2::new(shortcut_width(ui, c), 16.0), Sense::hover());
    paint_shortcut(ui, rect.left_center(), c, color);
    resp
}

/// First thing in a menu of [`menu_item`]s, which fill the width there is: no wider than
/// this, and with submenus lined up with them.
pub fn menu_frame(ui: &mut Ui, width: f32) {
    ui.set_max_width(width);
    ui.spacing_mut().button_padding.x = 8.0;
}

/// A menu entry: text on the left, its shortcut on the right.
pub fn menu_item(ui: &mut Ui, text: &str, keys: Option<Chord>, enabled: bool) -> Response {
    let p = palette(ui);
    let font = FontId::proportional(13.0);
    let galley = ui.painter().layout_no_wrap(text.to_owned(), font, p.text);
    let keys_w = keys.map_or(0.0, |c| shortcut_width(ui, c) + 32.0);
    let width = (galley.size().x + keys_w + 16.0)
        .max(ui.available_width())
        .max(200.0);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, ROW), sense);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::MenuItem, enabled, text));
    if ui.is_rect_visible(rect) {
        if enabled && resp.hovered() {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(4), p.hover);
        }
        let (text_c, keys_c) = if enabled {
            (p.text, p.text_dim)
        } else {
            (p.text_faint, p.text_faint)
        };
        ui.painter().galley(
            egui::pos2(rect.left() + 8.0, rect.center().y - galley.size().y / 2.0),
            galley,
            text_c,
        );
        if let Some(c) = keys {
            let w = shortcut_width(ui, c);
            paint_shortcut(
                ui,
                egui::pos2(rect.right() - 8.0 - w, rect.center().y),
                c,
                keys_c,
            );
        }
    }
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_that_does_not_fit_is_cut() {
        let ctx = egui::Context::default();
        let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
            let cut = |name: &str, width: f32| {
                let room = Rect::from_min_size(pos2(10.0, 10.0), Vec2::new(width, ROW));
                name_in(ui, room, egui::Id::unique(name), name, 12.0, Color32::WHITE)
            };
            assert!(!cut("Gamma", 100.0));
            assert!(cut("Medios tonos: Verde", 40.0));
            assert!(cut("no room at all", -5.0));
        });
        out.textures_delta.clear();
    }
}
