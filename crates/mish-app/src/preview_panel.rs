// SPDX-License-Identifier: GPL-3.0-only
//! The Preview panel: transport, and how compositions play and are drawn while working.

use crate::actions::Action;
use crate::i18n::{tr, trf};
use crate::icons::Icon;
use crate::properties::{row, section};
use crate::settings::{PlayRange, Preview};
use crate::widgets;
use crate::widgets::Marks as _;
use egui::{Rect, Response, Ui, Vec2};

/// First, previous, play or stop, next and last frame, side by side in `rect`.
pub fn transport(ui: &mut Ui, rect: Rect, playing: bool) -> Option<Action> {
    let play = if playing { Icon::Stop } else { Icon::Play };
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect)
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.spacing_mut().item_spacing.x = 0.0;
    let mut out = None;
    for (icon, action) in [
        (Icon::ToStart, Action::FirstFrame),
        (Icon::StepBack, Action::PrevFrame),
        (play, Action::Play),
        (Icon::StepForward, Action::NextFrame),
        (Icon::ToEnd, Action::LastFrame),
    ] {
        if widgets::icon_button_small(&mut child, icon, tr(action.label_key())).clicked() {
            out = Some(action);
        }
    }
    out
}

/// Width of [`transport`].
pub const TRANSPORT: f32 = 120.0;

pub fn resolution_name(downsample: u32) -> String {
    match downsample {
        0 => tr("preview-res-auto").to_owned(),
        1 => tr("viewer-res-full").to_owned(),
        d => trf("viewer-res-part", &[("d", i64::from(d).into())]),
    }
}

/// A list to choose from beside its caption, or under it in a narrow panel.
fn list(ui: &mut Ui, key: &str, now: &str, choices: impl FnOnce(&mut Ui)) -> Response {
    let combo = |ui: &mut Ui| {
        let width = ui.available_width().min(170.0);
        let now = widgets::chosen(ui, now, width);
        let r = egui::ComboBox::from_id_salt(key)
            .selected_text(now)
            .width(width)
            .truncate()
            .show_ui(ui, choices)
            .response;
        crate::focus::name(&r, tr(key));
        r
    };
    if ui.available_width() >= 220.0 {
        return row(ui, key, combo);
    }
    let dim = widgets::palette(ui).text_dim;
    widgets::label(ui, tr(key), 12.0, dim);
    combo(ui)
}

pub fn panel(ui: &mut Ui, opts: &mut Preview, playing: bool) -> Option<Action> {
    ui.add_space(4.0);
    let (r, _) = ui.allocate_exact_size(Vec2::new(TRANSPORT, 24.0), egui::Sense::hover());
    let out = transport(ui, r, playing);
    section(ui, "preview-playback");
    let range = tr(opts.range.name_key());
    list(ui, "preview-range", range, |ui| {
        for r in PlayRange::ALL {
            ui.selectable_value(&mut opts.range, r, tr(r.name_key()));
        }
    });
    ui.check(&mut opts.repeat, tr("preview-loop"));
    ui.check(&mut opts.sound, tr("preview-sound"));
    section(ui, "preview-picture");
    let resolution = resolution_name(opts.downsample);
    let shown = list(ui, "preview-resolution", &resolution, |ui| {
        for d in Preview::RESOLUTIONS {
            ui.selectable_value(&mut opts.downsample, d, resolution_name(d));
        }
    });
    shown.on_hover_text(tr("preview-resolution-tip"));
    ui.check(&mut opts.adaptive, tr("preview-adaptive"))
        .on_hover_text(tr("preview-adaptive-tip"));
    ui.check(&mut opts.ahead, tr("preview-ahead"))
        .on_hover_text(tr("preview-ahead-tip"));
    out
}
