// SPDX-License-Identifier: GPL-3.0-only
//! `--screenshot`: draw the window, write a picture of it, and close.

use super::MishApp;
use crate::viewer::Viewer;
use std::sync::mpsc;

impl MishApp {
    /// Screenshot mode: wait a few frames for layout to settle, capture, save, quit.
    pub(super) fn drive_screenshot(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot.clone() else {
            return;
        };
        self.frames += 1;
        ctx.request_repaint();
        // Wait for the composition frame, but never forever. A picture of 20 000 pixels takes
        // some ten seconds to be read.
        let rendering =
            self.viewer.as_ref().is_some_and(Viewer::working) && ctx.input(|i| i.time) < 60.0;
        if self.shot_rx.is_none() && self.frames >= 5 && !rendering {
            let (tx, rx) = mpsc::channel();
            let cb = egui::ScreenshotCallback::new(move |img| {
                let _ = tx.send(img);
            });
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(cb));
            self.shot_rx = Some(rx);
        }
        if let Some(img) = self.shot_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            let [w, h] = img.resolution();
            let rgba: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
            match image::save_buffer(&path, &rgba, w as u32, h as u32, image::ColorType::Rgba8) {
                Ok(()) => eprintln!("screenshot: wrote {} ({w}x{h})", path.display()),
                Err(e) => eprintln!("error: screenshot {}: {e}", path.display()),
            }
            self.screenshot = None;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}
