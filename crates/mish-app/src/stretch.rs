// SPDX-License-Identifier: GPL-3.0-only
//! How long layers last: the window for time stretch.

use crate::dialogs::{self, Outcome};
use crate::fields::{self, Format};
use crate::i18n::{tr, trf};
use crate::theme::LEMON;
use crate::widgets;
use egui::{Color32, Vec2};

/// What stays in place.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Anchor {
    Start,
    Now,
    End,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Form {
    pub percent: f64,
    pub anchor: Anchor,
    /// Seconds the topmost layer lasts at 100 %.
    natural: f64,
}

impl Form {
    /// For a layer that lasts `seconds` at `percent`.
    pub fn new(percent: f64, seconds: f64) -> Form {
        Form {
            percent,
            anchor: Anchor::Start,
            natural: seconds / percent * 100.0,
        }
    }
}

pub fn dialog(ctx: &egui::Context, f: &mut Form) -> Outcome {
    let mut out = Outcome::Stay;
    let resp = egui::Modal::new(egui::Id::unique("stretch"))
        .frame(dialogs::frame(ctx))
        .show(ctx, |ui| {
            ui.set_width(360.0);
            let dim = widgets::palette(ui).text_dim;
            dialogs::title(ui, tr("stretch-title"));
            ui.add_space(6.0);
            dialogs::section(ui, tr("stretch-factor"));
            ui.horizontal(|ui| {
                let fmt = Format::plain(1.0).suffix(" %").range(1.0, 10_000.0);
                let id = egui::Id::unique("stretch_percent");
                let name = tr("stretch-factor");
                if let Some(c) = fields::number(ui, id, f.percent, fmt, 110.0, false, name) {
                    f.percent = c.value;
                }
                let seconds = format!("{:.2}", f.natural * f.percent / 100.0);
                let length = trf("stretch-length", &[("n", seconds.into())]);
                ui.label(egui::RichText::new(length).color(dim));
            });
            dialogs::section(ui, tr("stretch-hold"));
            for (anchor, key) in [
                (Anchor::Start, "stretch-hold-start"),
                (Anchor::Now, "stretch-hold-now"),
                (Anchor::End, "stretch-hold-end"),
            ] {
                ui.radio_value(&mut f.anchor, anchor, tr(key));
            }
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = egui::RichText::new(tr("stretch-ok")).color(Color32::BLACK);
                let ok = egui::Button::new(label)
                    .fill(LEMON)
                    .min_size(Vec2::new(80.0, 26.0));
                let enter = ui.memory(|m| m.focused().is_none())
                    && ui.input(|i| i.key_pressed(egui::Key::Enter));
                if ui.add(ok).clicked() || enter {
                    out = Outcome::Accept;
                }
                if ui.button(tr("button-cancel")).clicked() {
                    out = Outcome::Close;
                }
            });
        });
    if out == Outcome::Stay && resp.should_close() {
        out = Outcome::Close;
    }
    out
}
