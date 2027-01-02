// SPDX-License-Identifier: GPL-3.0-only
//! The status bar.

use super::MishApp;
use crate::dialogs::Dialog;
use crate::i18n::{tr, trf};
use crate::icons::{self, Icon};
use crate::updates::Stage;
use egui::{Align, Color32, Layout, Response, Ui, Vec2};

/// The graphics card and what drives it. The last part, `IntegratedGpu` and the like, is a
/// name from the code.
fn card(adapter: &str) -> &str {
    adapter.rsplit_once(" · ").map_or(adapter, |(card, _)| card)
}

/// The least room for a text, with the icon before it.
const TEXT: f32 = 150.0;
/// Room for how far the copying of files is, and the link that stops it.
const COPYING: f32 = 220.0;

/// A text in the room there is, without the `later` points for what comes after it. One that
/// is too long ends with "…", and the pointer over it shows it whole.
fn text(ui: &mut Ui, text: &str, color: Color32, later: f32) -> Response {
    let room = (ui.available_width() - later).max(0.0);
    ui.scope(|ui| {
        ui.set_max_width(room);
        crate::widgets::label(ui, text, 11.0, color)
    })
    .inner
}

impl MishApp {
    pub(super) fn status_bar(&mut self, ui: &mut Ui) {
        let p = self.theme().palette();
        let mut show_update = false;
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let version = trf(
                "status-version",
                &[("version", env!("CARGO_PKG_VERSION").into())],
            );
            ui.label(egui::RichText::new(version).size(11.0).color(p.text_faint));
            if let Some(r) = self.updates.newer() {
                ui.add_space(8.0);
                let version = ("version", r.version.to_string().into());
                // The window may be closed while the version comes: the line goes on telling.
                let text = match self.updates.stage() {
                    Some(Stage::Getting { done, of }) => {
                        let percent = (done * 100 / of.max(1)).to_string();
                        let percent = ("percent", percent.into());
                        trf("update-status-getting", &[version, percent])
                    }
                    Some(Stage::Ready) => trf("update-status-ready", &[version]),
                    _ => trf("update-found", &[version]),
                };
                let text = egui::RichText::new(text).size(11.0).color(p.text);
                show_update = ui.link(text).clicked();
            }
            ui.add_space(8.0);
            self.pointer_hint(ui);
            ui.with_layout(Layout::left_to_right(Align::Center), |ui| self.messages(ui));
        });
        if show_update && !self.dialog.is_open() {
            self.dialog = Dialog::Update;
        }
    }

    /// What the pointer does where it is: all of it, or nothing if what is at the left needs
    /// the room.
    fn pointer_hint(&self, ui: &mut Ui) {
        let Some(key) = self.hint else { return };
        let said = self.session.as_ref().is_some_and(|s| !s.status.is_empty());
        let mut others = TEXT;
        for there in [
            self.media_problem.is_some(),
            self.notice.is_some() || said,
            self.jobs.collecting().is_some(),
            self.proxies.now().is_some(),
        ] {
            others += if there { COPYING } else { 0.0 };
        }
        let font = egui::FontId::proportional(11.0);
        let color = self.theme().palette().text_dim;
        let line = tr(key).to_owned();
        let wide = ui.painter().layout_no_wrap(line, font, color).size().x;
        if wide + others <= ui.available_width() {
            ui.label(egui::RichText::new(tr(key)).size(11.0).color(color));
            ui.add_space(8.0);
        }
    }

    /// What draws, what is wrong, and what was done last, from the left.
    fn messages(&mut self, ui: &mut Ui) {
        let p = self.theme().palette();
        let status = self
            .notice
            .clone()
            .or(self.session.as_ref().map(|s| s.status.clone()))
            .filter(|s| !s.is_empty());
        let copying = self.jobs.collecting().map_or(0.0, |_| COPYING)
            + self.proxies.now().map_or(0.0, |_| COPYING);
        let after_media = copying + status.as_ref().map_or(0.0, |_| TEXT);
        let after_card = after_media + self.media_problem.as_ref().map_or(0.0, |_| TEXT);
        let software = self.adapter.is_empty() || self.adapter.starts_with('!');
        let (icon, color) = if software {
            (Icon::Warning, p.warn)
        } else {
            (Icon::Gpu, p.text_faint)
        };
        let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
        icons::paint(ui, icon, r, color);
        let name = match self.adapter.strip_prefix('!') {
            // Rendering on the CPU is never silent (docs/ROADMAP.md, phase 2).
            Some(name) => trf("status-software-gpu", &[("adapter", card(name).into())]),
            None if self.adapter.is_empty() => tr("status-no-gpu").to_owned(),
            None => card(&self.adapter).to_owned(),
        };
        let color = if software { p.warn } else { p.text_dim };
        text(ui, &name, color, after_card);
        if let Some(why) = &self.media_problem {
            ui.add_space(8.0);
            let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
            icons::paint(ui, Icon::Warning, r, p.warn);
            text(ui, tr("status-no-media"), p.warn, after_media).on_hover_text(why);
        }
        if let Some(said) = status {
            ui.add_space(8.0);
            text(ui, &said, p.text, copying);
        }
        self.collecting(ui);
        self.making_proxies(ui);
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
