// SPDX-License-Identifier: GPL-3.0-only
//! Brand theme (assets/brand/BRAND.md): petrol #0E2A2B, lemon #E6FF5C, warm white #FFF6E5.

use egui::Color32;

pub const PETROL: Color32 = Color32::from_rgb(0x0E, 0x2A, 0x2B);
pub const LEMON: Color32 = Color32::from_rgb(0xE6, 0xFF, 0x5C);
pub const WARM_WHITE: Color32 = Color32::from_rgb(0xFF, 0xF6, 0xE5);

/// Darker and lighter steps of the petrol, for panel depth.
const PETROL_DEEP: Color32 = Color32::from_rgb(0x09, 0x1C, 0x1D);
const PETROL_RAISED: Color32 = Color32::from_rgb(0x15, 0x3A, 0x3B);
const PETROL_HOVER: Color32 = Color32::from_rgb(0x1E, 0x4A, 0x4B);

pub fn apply(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = PETROL;
    v.window_fill = PETROL;
    v.extreme_bg_color = PETROL_DEEP;
    v.faint_bg_color = PETROL_RAISED;
    v.override_text_color = Some(WARM_WHITE);
    v.hyperlink_color = LEMON;
    v.selection.bg_fill = LEMON.gamma_multiply(0.35);
    v.selection.stroke.color = LEMON;
    v.widgets.noninteractive.bg_fill = PETROL;
    v.widgets.noninteractive.bg_stroke.color = PETROL_HOVER;
    v.widgets.inactive.bg_fill = PETROL_RAISED;
    v.widgets.inactive.weak_bg_fill = PETROL_RAISED;
    v.widgets.hovered.bg_fill = PETROL_HOVER;
    v.widgets.hovered.weak_bg_fill = PETROL_HOVER;
    v.widgets.active.bg_fill = PETROL_HOVER;
    v.widgets.active.bg_stroke.color = LEMON;
    ctx.set_visuals_of(egui::Theme::Dark, v);
    ctx.set_theme(egui::Theme::Dark);
}

pub fn dock_style(ctx: &egui::Context) -> egui_dock::Style {
    let mut s = egui_dock::Style::from_egui(&ctx.global_style());
    s.main_surface_border_stroke.color = PETROL_DEEP;
    s.separator.color_idle = PETROL_DEEP;
    s.separator.color_hovered = LEMON.gamma_multiply(0.6);
    s.separator.color_dragged = LEMON;
    s.tab_bar.bg_fill = PETROL_DEEP;
    s.tab.active.bg_fill = PETROL;
    s.tab.active.text_color = WARM_WHITE;
    s.tab.focused.bg_fill = PETROL;
    s.tab.focused.text_color = LEMON;
    s.tab.inactive.bg_fill = PETROL_DEEP;
    s.tab.inactive.text_color = WARM_WHITE.gamma_multiply(0.6);
    s.tab.tab_body.bg_fill = PETROL;
    s
}
