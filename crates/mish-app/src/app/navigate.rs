// SPDX-License-Identifier: GPL-3.0-only
//! Getting around with the keyboard: layers, keyframes and panels.

use super::MishApp;
use crate::actions::Action;
use crate::timeline::TimelineState;
use mish_core::Id;

impl MishApp {
    /// The composition on screen and what its timeline remembers.
    fn on_timeline(&mut self) -> Option<(Id, &mish_core::Comp, &mut TimelineState)> {
        let id = self.active_comp?;
        let c = self.session.as_ref()?.doc.project().comp(id)?;
        Some((id, c, self.timelines.entry(id).or_default()))
    }

    pub(super) fn step_layer(&mut self, down: bool) {
        if let Some((_, c, st)) = self.on_timeline() {
            crate::timeline::step_layer(c, st, down);
        }
    }

    /// Go to the next or the previous keyframe.
    pub(super) fn go_to_key(&mut self, forward: bool) {
        let now = self.active_comp.and_then(|id| self.times.get(&id).copied());
        let Some((id, c, st)) = self.on_timeline() else {
            return;
        };
        if let Some(f) = crate::timeline::key_frame(c, st, now.unwrap_or(0), forward) {
            st.reveal_time = true;
            self.times.insert(id, f);
            self.playback = None;
        }
    }

    pub(super) fn nudge_keys(&mut self, delta: i64) {
        let Some((id, c, st)) = self.on_timeline() else {
            return;
        };
        let before = st.keys.clone();
        let command = crate::timeline::nudge_keys(id, c, st, delta);
        let after = st.keys.clone();
        // Moving the same keyframes on is the same step to undo.
        let gesture = match self.nudge.take() {
            Some((keys, g)) if keys == before => g,
            _ => {
                static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
                let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                mish_core::Gesture((5 << 48) | n)
            }
        };
        self.nudge = Some((after, gesture));
        if let (Some(cmd), Some(s)) = (command, &mut self.session) {
            s.apply_in(cmd, Some(gesture));
        }
    }

    /// Move or trim the selected layers to the current time.
    pub(super) fn retime(&mut self, a: Action) {
        use crate::timeline::Retime;
        let how = match a {
            Action::StartHere => Retime::StartHere,
            Action::EndHere => Retime::EndHere,
            Action::TrimStart => Retime::TrimStart,
            _ => Retime::TrimEnd,
        };
        let now = self.active_comp.and_then(|id| self.times.get(&id).copied());
        let Some((id, c, st)) = self.on_timeline() else {
            return;
        };
        let command = crate::timeline::retime(id, c, st, now.unwrap_or(0), how);
        if let (Some(cmd), Some(s)) = (command, &mut self.session) {
            s.apply_in(cmd, None);
        }
    }

    /// Give the focus to the next panel on screen, or the previous one, in reading order.
    pub(super) fn step_panel(&mut self, forward: bool) {
        let mut places: Vec<_> = self
            .dock
            .iter_leaves()
            .filter(|(_, l)| l.rect.is_positive())
            .filter_map(|(path, l)| {
                let tab = self.tabs.get(l.tabs.get(l.active.0)?)?;
                Some((path, l.rect, *tab))
            })
            .collect();
        if places.is_empty() {
            return;
        }
        places.sort_by(|(_, a, _), (_, b, _)| {
            (a.top(), a.left())
                .partial_cmp(&(b.top(), b.left()))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        let focused = self
            .ctx
            .memory(|m| m.focused())
            .and_then(|id| self.ctx.read_response(id))
            .map(|r| r.rect.center());
        let here = focused.and_then(|c| places.iter().position(|(_, r, _)| r.contains(c)));
        let n = places.len();
        let to = match (here, forward) {
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
            (None, true) => 0,
            (None, false) => n - 1,
        };
        let (path, _, tab) = places[to];
        self.dock.set_focused_node_and_surface(path);
        self.ctx.memory_mut(|m| m.request_focus(tab));
        crate::focus::set_visible(&self.ctx, true);
    }
}
