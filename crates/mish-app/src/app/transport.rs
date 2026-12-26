// SPDX-License-Identifier: GPL-3.0-only
//! The current time: playing, and stepping from frame to frame.

use super::MishApp;
use crate::actions::Action;
use crate::i18n::trf;
use crate::playback::{Options, Playback};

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
        let o = Options {
            range: opts.range.of(c.work_area, c.settings.duration, from),
            repeat: opts.repeat,
            sound: opts.sound,
        };
        self.playback = Some(Playback::start(p, id, from, o));
        self.played_revision = s.doc.revision();
        self.timelines.entry(id).or_default().reveal_time = true;
        self.say_no_sound();
    }

    /// Say why playback is silent, if it is not meant to be.
    fn say_no_sound(&mut self) {
        let why = self
            .playback
            .as_ref()
            .and_then(|p| p.silent_because.clone());
        if let Some(why) = why {
            self.notice = Some(trf("status-no-sound", &[("why", why.into())]));
        }
    }

    /// Move the playhead with the sound, until the end if it is not to start over.
    pub(super) fn follow_playback(&mut self, ctx: &egui::Context) {
        let Some(pb) = &mut self.playback else {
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
        pb.set_repeat(opts.repeat);
        let now = pb.now();
        let before = self.times.get(&id).copied().unwrap_or(0);
        self.timelines.entry(id).or_default().follow = Some(before);
        if now == Some(None) {
            // Played once: stay on the last frame.
            let [first, end] = pb.options().range.map(|t| fr.time_to_frame(t));
            self.times.insert(id, (end - 1).max(first));
            self.playback = None;
            ctx.request_repaint();
            return;
        }
        if let Some(t) = now.flatten() {
            self.times.insert(id, fr.time_to_frame(t));
        }
        let frame = self.times.get(&id).copied().unwrap_or(0);
        let t = now.flatten().unwrap_or_else(|| fr.frame_to_time(frame));
        if pb.sound != opts.sound {
            // Sound switched on or off: carry on from here.
            let o = Options {
                sound: opts.sound,
                ..pb.options()
            };
            *pb = Playback::start(s.doc.project(), id, t, o);
            self.say_no_sound();
        } else if pb.recover(t) {
            self.say_no_sound();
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
        self.timelines.entry(id).or_default().reveal_time = true;
    }
}
