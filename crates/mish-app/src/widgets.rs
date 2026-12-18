// SPDX-License-Identifier: GPL-3.0-only
//! Small controls built on the theme palette and the icon set, so every panel shares the
//! same row height, hover, selection and disabled looks.

use crate::actions::Chord;
use crate::icons::{self, Icon};
use crate::theme::{LEMON, Palette, SEMIBOLD};
use egui::{
    Align2, Color32, CornerRadius, FontFamily, FontId, Rect, Response, Sense, Stroke, Ui, Vec2,
};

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
        if resp.has_focus() {
            focus_ring(ui, rect);
        }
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
        if resp.has_focus() {
            focus_ring(ui, rect);
        }
        let tint = if resp.hovered() { p.text } else { p.text_dim };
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
        if resp.has_focus() {
            focus_ring(ui, rect);
        }
        let tint = if on {
            crate::theme::LEMON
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
        if resp.has_focus() {
            focus_ring(ui, rect);
        }
        let tint = if !enabled {
            p.text_faint
        } else if on {
            crate::theme::LEMON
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

/// A layer switch: the `on` icon in full text colour, the `off` icon faint.
pub fn switch(ui: &mut Ui, on_icon: Icon, off_icon: Icon, on: bool, tooltip: &str) -> Response {
    let p = palette(ui);
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(ROW), Sense::click());
    if ui.is_rect_visible(rect) {
        if resp.hovered() {
            ui.painter()
                .rect_filled(rect.shrink(2.0), CornerRadius::same(4), p.hover);
        }
        if resp.has_focus() {
            focus_ring(ui, rect.shrink(2.0));
        }
        let (icon, tint) = if on {
            (on_icon, p.text)
        } else {
            (off_icon, p.text_faint)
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
    pub alternate: bool,
}

impl Row<'_> {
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
            p.selection()
        } else if resp.hovered() {
            p.hover
        } else if self.alternate {
            p.row_alt
        } else {
            Color32::TRANSPARENT
        };
        painter.rect_filled(rect, CornerRadius::ZERO, bg);
        if self.selected {
            let bar = Rect::from_min_size(rect.min, Vec2::new(2.0, rect.height()));
            painter.rect_filled(bar, CornerRadius::ZERO, LEMON);
        }
        if resp.has_focus() {
            focus_ring(ui, rect.shrink(1.0));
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
        let font = if self.selected {
            FontId::new(13.0, FontFamily::Name(SEMIBOLD.into()))
        } else {
            FontId::proportional(13.0)
        };
        painter.with_clip_rect(name_rect).text(
            egui::pos2(x, cy),
            Align2::LEFT_CENTER,
            self.name,
            font,
            p.text,
        );
        resp
    }
}

/// A centred placeholder for a panel with nothing to show: what is missing and what to do.
pub fn empty(ui: &mut Ui, icon: Icon, title: &str, hint: &str) {
    let p = palette(ui);
    let rect = ui.available_rect_before_wrap();
    ui.allocate_rect(rect, Sense::hover());
    let c = rect.center();
    icons::paint(
        ui,
        icon,
        Rect::from_center_size(c - Vec2::new(0.0, 22.0), Vec2::splat(28.0)),
        p.text_faint,
    );
    let painter = ui.painter();
    painter.text(
        c + Vec2::new(0.0, 8.0),
        Align2::CENTER_CENTER,
        title,
        FontId::proportional(13.0),
        p.text_dim,
    );
    if !hint.is_empty() {
        painter.text(
            c + Vec2::new(0.0, 28.0),
            Align2::CENTER_CENTER,
            hint,
            FontId::proportional(11.0),
            p.text_faint,
        );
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
        v.push(KeyPart::Text(c.key.symbol_or_name().to_owned()));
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
        if resp.has_focus() {
            focus_ring(ui, rect);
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

/// Keyboard focus: a thin accent outline, the same on every control.
fn focus_ring(ui: &Ui, rect: Rect) {
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0, LEMON),
        egui::StrokeKind::Inside,
    );
}
