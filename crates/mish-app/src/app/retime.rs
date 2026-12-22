// SPDX-License-Identifier: GPL-3.0-only
//! The time of layers, how they move along their path, and how their keyframes meet it.

use super::MishApp;
use crate::actions::Action;
use crate::dialogs::Dialog;
use crate::stretch::{Anchor, Form};
use mish_anim::ops::{self, Hold};
use mish_core::layer::{AutoOrient, props};
use mish_core::project::ItemKind;
use mish_core::property::path;
use mish_core::{CmdError, Command, Id, Layer, LayerKind, LayerRef, Project, Time};

/// Whether the source of a layer changes with time, so that its time can be remapped.
fn plays(p: &Project, l: &Layer) -> bool {
    match &l.kind {
        LayerKind::Comp { .. } => true,
        LayerKind::Footage { item } => match p.items.get(item).map(|i| &i.kind) {
            Some(ItemKind::Footage(f)) => f.meta.as_ref().is_none_or(|m| !m.still),
            _ => false,
        },
        _ => false,
    }
}

/// Whether an action can do something with a layer, and whether it is done already: such
/// actions switch back.
fn state(p: &Project, l: &Layer, a: Action) -> Option<bool> {
    match a {
        Action::TimeRemap => plays(p, l).then(|| l.time_remap_enabled()),
        Action::FreezeFrame => plays(p, l).then_some(false),
        Action::SeparatePosition => Some(l.position_separated),
        Action::AutoOrient => Some(l.auto_orient == AutoOrient::AlongPath),
        _ => Some(false),
    }
}

impl MishApp {
    /// The selected, unlocked layers an action can do something with.
    fn can_change(&self, a: Action) -> Vec<(Id, &Layer, bool)> {
        let Some(p) = self.session.as_ref().map(|s| s.doc.project()) else {
            return Vec::new();
        };
        let free = self.free_selection().into_iter();
        free.filter_map(|(id, l)| Some((id, l, state(p, l, a)?)))
            .collect()
    }

    pub(super) fn can_change_time(&self, a: Action) -> bool {
        !self.can_change(a).is_empty()
    }

    fn now(&self, comp: Id) -> Time {
        let frame = self.times.get(&comp).copied().unwrap_or(0);
        let c = self
            .session
            .as_ref()
            .and_then(|s| s.doc.project().comp(comp));
        c.map_or(Time::ZERO, |c| c.settings.frame_rate.frame_to_time(frame))
    }

    /// The same command for every layer, as one step.
    fn change_layers(
        &mut self,
        label: &str,
        layers: &[Id],
        f: impl Fn(&Project, LayerRef) -> Result<Command, CmdError>,
    ) {
        let (Some(s), Some(comp)) = (&mut self.session, self.active_comp) else {
            return;
        };
        let p = s.doc.project();
        let made = layers.iter().map(|layer| {
            f(
                p,
                LayerRef {
                    comp,
                    layer: *layer,
                },
            )
        });
        match made.collect::<Result<Vec<_>, _>>() {
            Ok(commands) if !commands.is_empty() => {
                let label = label.into();
                s.apply_in(Command::Batch { label, commands }, None);
            }
            Ok(_) => {}
            Err(e) => self.notice = Some(crate::i18n::command_error(&e)),
        }
    }

    /// Actions that are done to layers at once, or switched on and off: on for all of them
    /// unless all have it.
    pub(super) fn change_time(&mut self, a: Action) {
        let Some(comp) = self.active_comp else { return };
        let found = self.can_change(a);
        let on = !found.iter().all(|(_, _, done)| *done);
        let layers: Vec<Id> = found
            .into_iter()
            .filter(|(_, _, done)| *done != on)
            .map(|(id, _, _)| id)
            .collect();
        let t = self.now(comp);
        match a {
            Action::ReverseLayer => {
                self.change_layers("cmd-reverse", &layers, ops::reverse_layer);
            }
            Action::FreezeFrame => {
                self.change_layers("cmd-freeze-frame", &layers, |p, at| {
                    ops::freeze_frame(p, at, t)
                });
            }
            Action::TimeRemap => self.change_layers("cmd-time-remap", &layers, |p, at| {
                if on {
                    ops::enable_time_remap(p, at)
                } else {
                    let path = path(&[props::TIME_REMAP]);
                    Ok(Command::RemoveProperty { at, path })
                }
            }),
            Action::SeparatePosition => {
                self.change_layers("cmd-separate-dimensions", &layers, |p, at| {
                    ops::separate_dimensions(p, at, on)
                });
            }
            _ => self.change_layers("cmd-auto-orient", &layers, |_, at| {
                let mode = if on {
                    AutoOrient::AlongPath
                } else {
                    AutoOrient::Off
                };
                Ok(Command::SetAutoOrient { at, mode })
            }),
        }
        // The keyframes this makes are there to be moved.
        if on && matches!(a, Action::TimeRemap | Action::FreezeFrame) {
            self.timelines
                .entry(comp)
                .or_default()
                .expanded
                .extend(layers);
        }
    }

    pub(super) fn stretch_dialog(&mut self) {
        if let Some((_, l)) = self.free_selection().first() {
            let s = l.stretch;
            let percent = f64::from(s.num.abs()) / f64::from(s.den) * 100.0;
            let long = Time(l.out_point.0 - l.in_point.0).as_seconds_f64();
            self.dialog = Dialog::Stretch(Form::new(percent, long));
        }
    }

    pub(super) fn accept_stretch(&mut self, f: &Form) {
        let Some(comp) = self.active_comp else { return };
        let hold = match f.anchor {
            Anchor::Start => Hold::InPoint,
            Anchor::Now => Hold::At(self.now(comp)),
            Anchor::End => Hold::OutPoint,
        };
        let layers: Vec<Id> = self.free_selection().iter().map(|(id, _)| *id).collect();
        let to = ops::stretch_of(f.percent);
        self.change_layers("cmd-time-stretch", &layers, |p, at| {
            ops::stretch_layer(p, at, to, hold)
        });
    }

    /// How the selected keyframes lie on the path, or whether they rove.
    pub(super) fn change_path_keys(&mut self, a: Action) {
        use crate::timeline::{PathKey, path_key_command};
        let how = match a {
            Action::KeyPathLinear => PathKey::Straight,
            Action::KeyPathAuto => PathKey::Smooth,
            _ => PathKey::Roving,
        };
        let Some((id, c, st)) = self.on_timeline() else {
            return;
        };
        let command = path_key_command(id, c, &st.keys, how);
        if let (Some(cmd), Some(s)) = (command, &mut self.session) {
            s.apply_in(cmd, None);
        }
    }

    pub(super) fn has_path_keys(&self) -> bool {
        let found = self.active_comp.and_then(|id| {
            let c = self.session.as_ref()?.doc.project().comp(id)?;
            Some((c, self.timelines.get(&id)?))
        });
        found.is_some_and(|(c, st)| crate::timeline::has_path_keys(c, &st.keys))
    }
}
