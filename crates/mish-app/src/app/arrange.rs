// SPDX-License-Identifier: GPL-3.0-only
//! Editing what is selected in the timeline: cut, copy, paste, duplicate, delete, the
//! order of layers and their names.

use super::MishApp;
use crate::actions::Action;
use crate::i18n::{tr, trf};
use crate::panels::Panel;
use crate::timeline::{self, KeyRef};
use mish_anim::arrange::{self, KeyClip, LayerClip};
use mish_anim::drawing::{DrawClip, Item};
use mish_core::layer::Switch;
use mish_core::{Command, Gesture, Id, LayerRef};
use std::collections::BTreeSet;

/// What was cut or copied. It belongs to the project that is open: its layers name items
/// of that project.
pub(super) enum Clipboard {
    Layers(LayerClip),
    Keys(KeyClip),
    Items(DrawClip),
}

/// What was last moved from the keyboard. Moving the same on is the same step to undo.
#[derive(PartialEq)]
pub(super) enum Moved {
    Keys(BTreeSet<KeyRef>),
    Layers(BTreeSet<Id>),
    Items(BTreeSet<(Id, Item)>),
}

fn batch(label: &str, commands: Vec<Command>) -> Command {
    Command::Batch {
        label: label.into(),
        commands,
    }
}

impl MishApp {
    /// Whether layers are selected, or keyframes.
    pub(super) fn has_selection(&self, or_keys: bool) -> bool {
        self.active_comp
            .and_then(|id| self.timelines.get(&id))
            .is_some_and(|t| !t.selected.is_empty() || or_keys && !t.keys.is_empty())
    }

    pub(super) fn can_paste(&self) -> bool {
        self.clipboard.is_some() && self.comp_info().is_some()
    }

    /// Copy the selected keyframes, or else the selected masks and shapes, or else the
    /// selected layers. False if there are none.
    pub(super) fn copy(&mut self) -> bool {
        let Some((id, c, st)) = self.on_timeline() else {
            return false;
        };
        let keys = st.keys.iter();
        let keys = arrange::copy_keys(c, keys.map(|k| (k.layer, k.path.clone(), k.time)));
        let items = st.chosen_items(c).into_iter().next();
        let (clip, text) = if let Some((_, l, items)) = items.filter(|_| keys.is_empty()) {
            let clip = mish_anim::drawing::copy(l, &items);
            let names: Vec<&str> = clip.names().collect();
            (Clipboard::Items(clip.clone()), names.join("\n"))
        } else if keys.is_empty() {
            let layers = arrange::copy_layers(id, c, &st.selected);
            if layers.is_empty() {
                return false;
            }
            let names: Vec<&str> = layers.names().collect();
            (Clipboard::Layers(layers.clone()), names.join("\n"))
        } else {
            let n = keys.len() as i64;
            let text = trf("timeline-keyframes", &[("n", n.into())]);
            (Clipboard::Keys(keys), text)
        };
        self.clipboard = Some(clip);
        // The system says that something is pasted only if its clipboard holds something.
        self.ctx.copy_text(match text.trim() {
            "" => tr("app-name").to_owned(),
            _ => text,
        });
        true
    }

    /// Layers go above the topmost selected one, keyframes to the current time, masks and
    /// shapes into the topmost selected layer.
    pub(super) fn paste(&mut self) {
        let (Some((id, _, _)), Some(s)) = (self.comp_info(), &mut self.session) else {
            return;
        };
        let p = s.doc.project();
        let (Some(c), Some(clip)) = (p.comp(id), &self.clipboard) else {
            return;
        };
        let st = self.timelines.entry(id).or_default();
        let chosen: Vec<Id> = c
            .order
            .iter()
            .copied()
            .filter(|l| st.selected.contains(l))
            .collect();
        match clip {
            Clipboard::Items(clip) => {
                let layer = chosen.first().and_then(|l| Some((*l, c.layers.get(l)?)));
                let added = layer.map(|(layer, l)| {
                    let at = LayerRef { comp: id, layer };
                    let near = st.items_of(layer, l);
                    (layer, mish_anim::drawing::paste(p, at, l, clip, &near))
                });
                match added {
                    Some((layer, (commands, new))) if !new.is_empty() => {
                        self.notice = None;
                        if s.apply_in(batch("cmd-paste", commands), None) {
                            st.expanded.insert(layer);
                            st.choose_items(layer, new);
                        }
                    }
                    _ => self.notice = Some(tr("status-nothing-to-paste").to_owned()),
                }
            }
            Clipboard::Layers(clip) => {
                let top = c.order.iter().position(|l| chosen.first() == Some(l));
                let Ok((commands, new)) = arrange::paste_layers(p, id, clip, top.unwrap_or(0))
                else {
                    return;
                };
                if s.apply_in(batch("cmd-paste", commands), None) {
                    st.choose(new);
                }
            }
            Clipboard::Keys(clip) => {
                let frame = self.times.get(&id).copied().unwrap_or(0);
                let t = c.settings.frame_rate.frame_to_time(frame);
                let (commands, places) = arrange::paste_keys(id, c, clip, &chosen, t);
                if commands.is_empty() {
                    self.notice = Some(tr("status-nothing-to-paste").to_owned());
                    return;
                }
                self.notice = None;
                if s.apply_in(batch("cmd-paste", commands), None) {
                    // Where they landed is seen, and they can be moved on.
                    st.expanded
                        .extend(places.iter().map(|(layer, _, _)| *layer));
                    if let Some(c) = s.doc.project().comp(id) {
                        let paths = places.iter().map(|(layer, path, _)| (*layer, &path[..]));
                        st.uncover_props(c, paths);
                    }
                    st.keys = places
                        .into_iter()
                        .map(|(layer, path, time)| KeyRef { layer, path, time })
                        .collect();
                }
            }
        }
    }

    pub(super) fn duplicate(&mut self) {
        if self.duplicate_items() {
            return;
        }
        let (Some((id, _, _)), Some(s)) = (self.comp_info(), &mut self.session) else {
            return;
        };
        let st = self.timelines.entry(id).or_default();
        if let Ok((commands, new)) = arrange::duplicate_layers(s.doc.project(), id, &st.selected)
            && !new.is_empty()
            && s.apply_in(batch("cmd-duplicate-layers", commands), None)
        {
            st.choose(new);
        }
    }

    /// Delete the innermost of what is selected as one undo step: vertices, keyframes, masks
    /// and shapes, or else layers. Locked layers stay, and stay selected.
    pub(super) fn delete_selection(&mut self, cut: bool) {
        if !cut && self.delete_vertices() {
            return;
        }
        let Some((id, c, st)) = self.on_timeline() else {
            return;
        };
        let locked = |l: &Id| c.layers.get(l).is_some_and(|l| l.switches.lock);
        let at = |layer| LayerRef { comp: id, layer };
        let items = st.chosen_items(c);
        let of_items = st.keys.is_empty() && !items.is_empty();
        let (label, commands): (&str, Vec<Command>) = if of_items {
            let one = items.iter().find_map(|(_, _, i)| i.first());
            let free = items.iter().filter(|(id, _, _)| !locked(id));
            let remove = free.flat_map(|(id, l, i)| mish_anim::drawing::remove(at(*id), l, i));
            let label = match one {
                Some(Item::Mask(_)) => "cmd-delete-mask",
                Some(Item::Effect(_)) => "cmd-delete-effect",
                Some(Item::Animator(_)) => "cmd-delete-animator",
                _ => "cmd-delete-shape",
            };
            (label, remove.collect())
        } else if st.keys.is_empty() {
            let layers = st.selected.iter().filter(|l| !locked(l));
            let remove = layers.map(|l| Command::RemoveLayer { at: at(*l) });
            ("cmd-delete-layer", remove.collect())
        } else {
            let keys = st.keys.iter().filter(|k| !locked(&k.layer));
            let remove = keys.map(|k| Command::RemoveKey {
                at: at(k.layer),
                path: k.path.clone(),
                time: k.time,
            });
            ("cmd-delete-keyframe", remove.collect())
        };
        if commands.is_empty() {
            if self.has_selection(true) {
                self.notice = Some(tr("status-all-locked").to_owned());
            }
            return;
        }
        if of_items {
            st.clear_parts();
        } else if st.keys.is_empty() {
            st.selected.retain(locked);
        } else {
            st.keys.retain(|k| locked(&k.layer));
        }
        self.notice = None;
        if let Some(s) = &mut self.session {
            s.apply_in(batch(if cut { "cmd-cut" } else { label }, commands), None);
        }
    }

    /// Move the selected layers in the stack: by one place, or all the way.
    pub(super) fn reorder(&mut self, a: Action) {
        if self.shift_items(a) {
            return;
        }
        let Some((id, c, st)) = self.on_timeline() else {
            return;
        };
        let commands = match a {
            Action::LayerUp => arrange::shift_layers(id, c, &st.selected, false),
            Action::LayerDown => arrange::shift_layers(id, c, &st.selected, true),
            Action::LayerTop => arrange::reorder_layers(id, c, &st.selected, 0),
            _ => arrange::reorder_layers(id, c, &st.selected, c.order.len()),
        };
        if commands.is_empty() {
            return;
        }
        let layers = st.selected.clone();
        // Keep the one that leads in view.
        let mut order = c.order.iter().filter(|l| layers.contains(l)).copied();
        let lead = match a {
            Action::LayerUp | Action::LayerTop => order.next(),
            _ => order.next_back(),
        };
        st.reveal(lead);
        let gesture = self.moving(&Moved::Layers(layers.clone()));
        self.nudge = Some((Moved::Layers(layers), gesture));
        if let Some(s) = &mut self.session {
            s.apply_in(batch("cmd-reorder-layers", commands), Some(gesture));
        }
    }

    /// The undo step for moving `what`: the last one, if that was moved just before.
    pub(super) fn moving(&mut self, what: &Moved) -> Gesture {
        match self.nudge.take() {
            Some((last, g)) if last == *what => g,
            _ => Gesture::fresh(),
        }
    }

    /// Edit the name of the selected layer in its row of the timeline.
    pub(super) fn rename_layer(&mut self) {
        let Some((_, c, st)) = self.on_timeline() else {
            return;
        };
        if st.rename(c) {
            match self.dock.find_tab(&Panel::Timeline) {
                Some(tab) => {
                    let _ = self.dock.set_active_tab(tab);
                }
                None => self.show_panel(Panel::Timeline, true),
            }
        } else {
            self.notice = Some(tr("status-all-locked").to_owned());
        }
    }

    /// The selected layers that have the switch, and whether all of them have it on.
    fn switched(&self, a: Action) -> Option<(Switch, bool)> {
        let (id, switch) = (self.active_comp?, a.switch()?);
        let p = self.session.as_ref()?.doc.project();
        let (c, st) = (p.comp(id)?, self.timelines.get(&id)?);
        let mut layers = st
            .selected
            .iter()
            .filter_map(|l| c.layers.get(l))
            .filter(|l| timeline::offers(p, l, switch))
            .peekable();
        layers.peek()?;
        Some((switch, layers.all(|l| l.switches.get(switch))))
    }

    pub(super) fn can_toggle(&self, a: Action) -> bool {
        self.switched(a).is_some()
    }

    /// Turn a switch on for all selected layers, or off if all of them have it on.
    pub(super) fn toggle_switch(&mut self, a: Action) {
        let (Some((switch, all)), Some(id)) = (self.switched(a), self.active_comp) else {
            return;
        };
        let (Some(s), Some(st)) = (&mut self.session, self.timelines.get(&id)) else {
            return;
        };
        let p = s.doc.project();
        let command = p
            .comp(id)
            .and_then(|c| timeline::switch_command(id, p, c, &st.selected, switch, !all));
        if let Some(c) = command {
            s.apply_in(c, None);
        }
    }

    pub(super) fn toggle_motion_blur(&mut self) {
        let (Some(s), Some(id)) = (&mut self.session, self.active_comp) else {
            return;
        };
        let command =
            s.doc.project().comp(id).and_then(|c| {
                timeline::motion_blur_command(id, c, !c.settings.motion_blur.enabled)
            });
        if let Some(c) = command {
            s.apply_in(c, None);
        }
    }
}
