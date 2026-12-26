// SPDX-License-Identifier: GPL-3.0-only
//! The composition on the whole screen: opened, drawn instead of the rest of the window, and
//! closed.

use super::MishApp;
use crate::full_view::{Ask, Ctx, FullView};
use egui::ViewportCommand;

impl MishApp {
    pub(super) fn toggle_full_screen(&mut self) {
        if let Some(f) = self.full.take() {
            self.ctx
                .send_viewport_cmd(ViewportCommand::Fullscreen(f.was));
            return;
        }
        if self.comp_info().is_none() {
            return;
        }
        let (was, now) = self
            .ctx
            .input(|i| (i.viewport().fullscreen == Some(true), i.time));
        self.full = Some(FullView::new(was, now));
        self.ctx
            .send_viewport_cmd(ViewportCommand::Fullscreen(true));
    }

    /// Before the keys go to anything else: Escape leaves, and so does what needs the window: a
    /// question, or a composition that is gone.
    pub(super) fn leave_full_screen(&mut self, ctx: &egui::Context) {
        let Some(f) = &mut self.full else {
            return;
        };
        let on = ctx.input(|i| i.viewport().fullscreen);
        let escape = ctx.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape));
        if f.left(on) || escape || self.dialog.is_open() || self.comp_info().is_none() {
            self.toggle_full_screen();
        }
    }

    /// Draws it, if it is open. False if the window is to be drawn.
    pub(super) fn full_view(&mut self, ui: &mut egui::Ui) -> bool {
        let Some((id, _, len)) = self.comp_info() else {
            return false;
        };
        let (Some(f), Some(s)) = (&mut self.full, &self.session) else {
            return false;
        };
        let project = s.doc.project();
        let Some(comp) = project.comp(id) else {
            return false;
        };
        let frame = self.times.get(&id).copied().unwrap_or(0);
        let asks = f.show(
            ui,
            Ctx {
                project,
                revision: s.doc.revision(),
                id,
                comp,
                frame: frame.clamp(0, (len - 1).max(0)),
                viewer: self.viewer.as_mut(),
                generation: self.generation,
                preview: &mut self.settings.preview,
                playing: self.playback.is_some(),
                rendering: self.queue.rendering(),
            },
        );
        for a in asks {
            match a {
                Ask::Run(a) => self.run(a),
                Ask::Seek(to) => {
                    self.playback = None;
                    self.times.insert(id, to);
                    self.timelines.entry(id).or_default().reveal_time = true;
                }
            }
        }
        true
    }
}
