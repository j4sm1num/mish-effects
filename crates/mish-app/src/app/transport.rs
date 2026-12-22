// SPDX-License-Identifier: GPL-3.0-only
//! The current time: playing, and stepping from frame to frame.

use super::MishApp;
use crate::actions::Action;
use crate::i18n::trf;
use crate::playback::Playback;

impl MishApp {
    pub(super) fn toggle_play(&mut self) {
        if self.playback.take().is_some() {
            return;
        }
        let (Some(s), Some(id)) = (&self.session, self.active_comp) else {
            return;
        };
        let p = s.doc.project();
        let Some(c) = p.comp(id) else {
            return;
        };
        let fr = c.settings.frame_rate;
        let from = fr.frame_to_time(self.times.get(&id).copied().unwrap_or(0));
        let opts = self.settings.preview;
        let range = opts.range.of(c.work_area, c.settings.duration, from);
        let pb = Playback::start(p, id, from, range, opts.sound);
        if let Some(why) = &pb.silent_because {
            self.notice = Some(trf("status-no-sound", &[("why", why.clone().into())]));
        }
        self.played_revision = s.doc.revision();
        self.playback = Some(pb);
    }

    /// Move the playhead with the sound; start over at the end of the work area.
    pub(super) fn follow_playback(&mut self, ctx: &egui::Context) {
        let Some(pb) = &self.playback else {
            return;
        };
        let (Some(s), Some(id)) = (&self.session, self.active_comp) else {
            self.playback = None;
            return;
        };
        let Some(c) = s.doc.project().comp(id).filter(|_| id == pb.comp) else {
            self.playback = None;
            return;
        };
        let fr = c.settings.frame_rate;
        if s.doc.revision() != self.played_revision {
            pb.update(s.doc.project());
            self.played_revision = s.doc.revision();
        }
        let opts = self.settings.preview;
        let range = pb.range();
        match pb.now() {
            Some(Some(t)) => {
                self.times.insert(id, fr.time_to_frame(t));
                // Sound switched on or off: carry on from here.
                if pb.sound != opts.sound {
                    self.playback =
                        Some(Playback::start(s.doc.project(), id, t, range, opts.sound));
                }
            }
            Some(None) if opts.repeat => {
                self.playback = Some(Playback::start(
                    s.doc.project(),
                    id,
                    range[0],
                    range,
                    opts.sound,
                ));
            }
            // Played once: stay on the last frame.
            Some(None) => {
                let first = fr.time_to_frame(range[0]);
                let last = (fr.time_to_frame(range[1]) - 1).max(first);
                self.times.insert(id, last);
                self.playback = None;
            }
            None => {}
        }
        ctx.request_repaint();
    }

    pub(super) fn step_time(&mut self, a: Action) {
        let Some((id, _, len)) = self.comp_info() else {
            return;
        };
        let last = (len - 1).max(0);
        let t = self.times.entry(id).or_insert(0);
        *t = match a {
            Action::PrevFrame => *t - 1,
            Action::NextFrame => *t + 1,
            Action::Back10 => *t - 10,
            Action::Forward10 => *t + 10,
            Action::FirstFrame => 0,
            _ => last,
        }
        .clamp(0, last);
    }
}
