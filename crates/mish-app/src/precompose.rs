// SPDX-License-Identifier: GPL-3.0-only
//! The questions before layers go into a composition of their own.

use crate::dialogs::{self, Outcome};
use crate::i18n::tr;
use crate::theme::LEMON;
use crate::widgets;
use egui::{Color32, Vec2};
use mish_anim::nesting::Precompose;

#[derive(Clone, Debug, PartialEq)]
pub struct Form {
    pub name: String,
    pub how: Precompose,
    /// One layer with a source: that can go alone.
    pub has_source: bool,
    /// Show the new composition afterwards.
    pub open: bool,
    /// The window has just been opened: the name is ready to be typed.
    fresh: bool,
}

impl Form {
    pub fn new(name: String, has_source: bool) -> Form {
        Form {
            name,
            how: Precompose::Layers,
            has_source,
            open: false,
            fresh: true,
        }
    }
}

pub fn dialog(ctx: &egui::Context, f: &mut Form) -> Outcome {
    let mut out = Outcome::Stay;
    let resp = egui::Modal::new(egui::Id::unique("precompose"))
        .frame(dialogs::frame(ctx))
        .show(ctx, |ui| {
            ui.set_width(440.0);
            let dim = widgets::palette(ui).text_dim;
            dialogs::title(ui, tr("precompose-title"));
            ui.add_space(6.0);
            dialogs::section(ui, tr("comp-name"));
            let edit = egui::Id::unique("precompose_name");
            let field = ui.add(
                egui::TextEdit::singleline(&mut f.name)
                    .id(edit)
                    .desired_width(f32::INFINITY),
            );
            crate::focus::name(&field, tr("comp-name"));
            if std::mem::take(&mut f.fresh) {
                field.request_focus();
                widgets::select_all(ui, edit, &f.name);
            }
            dialogs::section(ui, tr("precompose-what"));
            for (how, name, hint) in [
                (
                    Precompose::Layers,
                    "precompose-layers",
                    "precompose-layers-hint",
                ),
                (
                    Precompose::Source,
                    "precompose-source",
                    "precompose-source-hint",
                ),
            ] {
                let ready = how == Precompose::Layers || f.has_source;
                let on = egui::RadioButton::new(f.how == how, tr(name));
                if ui.add_enabled(ready, on).clicked() {
                    f.how = how;
                }
                ui.indent(name, |ui| {
                    ui.label(egui::RichText::new(tr(hint)).size(11.0).color(dim));
                });
                ui.add_space(2.0);
            }
            ui.add_space(6.0);
            ui.checkbox(&mut f.open, tr("precompose-open"));
            ui.add_space(12.0);
            let valid = !f.name.trim().is_empty();
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = egui::RichText::new(tr("precompose-ok")).color(Color32::BLACK);
                let ok = egui::Button::new(label)
                    .fill(LEMON)
                    .min_size(Vec2::new(80.0, 26.0));
                if ui.add_enabled(valid, ok).clicked() || valid && enter {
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
