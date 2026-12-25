// SPDX-License-Identifier: GPL-3.0-only
//! The status bar.

use super::MishApp;
use crate::dialogs::Dialog;
use crate::i18n::{tr, trf};
use crate::icons::{self, Icon};
use egui::Vec2;

/// The graphics card and what drives it. The last part, `IntegratedGpu` and the like, is a
/// name from the code.
fn card(adapter: &str) -> &str {
    adapter.rsplit_once(" · ").map_or(adapter, |(card, _)| card)
}

impl MishApp {
    pub(super) fn status_bar(&mut self, ui: &mut egui::Ui) {
        let p = self.theme().palette();
        let mut show_update = false;
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let software = self.adapter.is_empty() || self.adapter.starts_with('!');
            let (icon, color) = if software {
                (Icon::Warning, p.warn)
            } else {
                (Icon::Gpu, p.text_faint)
            };
            let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
            icons::paint(ui, icon, r, color);
            let text = match self.adapter.strip_prefix('!') {
                // Rendering on the CPU is never silent (docs/ROADMAP.md, phase 2).
                Some(name) => trf("status-software-gpu", &[("adapter", card(name).into())]),
                None if self.adapter.is_empty() => tr("status-no-gpu").to_owned(),
                None => card(&self.adapter).to_owned(),
            };
            ui.label(egui::RichText::new(text).size(11.0).color(if software {
                p.warn
            } else {
                p.text_dim
            }));
            if let Some(why) = &self.media_problem {
                ui.add_space(8.0);
                let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
                icons::paint(ui, Icon::Warning, r, p.warn);
                ui.label(
                    egui::RichText::new(tr("status-no-media"))
                        .size(11.0)
                        .color(p.warn),
                )
                .on_hover_text(why);
            }
            let status = self
                .notice
                .as_deref()
                .or(self.session.as_ref().map(|s| s.status.as_str()))
                .filter(|s| !s.is_empty());
            if let Some(text) = status {
                ui.add_space(8.0);
                ui.label(egui::RichText::new(text).size(11.0).color(p.text));
            }
            self.collecting(ui);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let version = trf(
                    "status-version",
                    &[("version", env!("CARGO_PKG_VERSION").into())],
                );
                ui.label(egui::RichText::new(version).size(11.0).color(p.text_faint));
                if let Some(r) = self.updates.newer() {
                    ui.add_space(8.0);
                    let text = trf("update-found", &[("version", r.version.to_string().into())]);
                    let text = egui::RichText::new(text).size(11.0).color(p.text);
                    show_update = ui.link(text).clicked();
                }
            });
        });
        if show_update && !self.dialog.is_open() {
            self.dialog = Dialog::Update;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::card;

    #[test]
    fn a_card_goes_by_its_name_alone() {
        assert_eq!(card("Apple M5 · Metal · IntegratedGpu"), "Apple M5 · Metal");
        assert_eq!(card("test"), "test");
        assert_eq!(card(""), "");
    }
}
