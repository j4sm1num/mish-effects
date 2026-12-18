// SPDX-License-Identifier: GPL-3.0-only
//! Small controls built on the theme palette and the icon set, so every panel shares the
//! same row height, hover, selection and disabled looks.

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
    ui.ctx()
        .data(|d| d.get_temp::<Palette>(egui::Id::unique(PALETTE)))
        .unwrap_or_else(|| crate::theme::Theme::Graphite.palette())
}

pub const PALETTE: &str = "mish-palette";

/// A square button showing an icon; it gets a background only under the pointer.
pub fn icon_button(ui: &mut Ui, icon: Icon, tooltip: &str, enabled: bool) -> Response {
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
        let detail_w = if self.detail.is_empty() {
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

/// Keyboard focus: a thin accent outline, the same on every control.
fn focus_ring(ui: &Ui, rect: Rect) {
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(4),
        Stroke::new(1.0, LEMON),
        egui::StrokeKind::Inside,
    );
}
