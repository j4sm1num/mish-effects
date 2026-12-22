// SPDX-License-Identifier: GPL-3.0-only
//! How keyframes interpolate: the presets as commands.

use super::*;

/// How selected keyframes interpolate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interpolation {
    Linear,
    /// Bezier with speeds taken from the neighbours, smooth through the key.
    Auto,
    /// Slow in and out: Bezier with zero speed and a third of the segment's influence.
    Ease,
    /// Slow in and out over three quarters of the segment.
    EaseStrong,
    EaseIn,
    EaseOut,
    Hold,
}

/// One undo step that sets the interpolation of `keys`.
pub fn interpolation_command(
    comp_id: Id,
    comp: &Comp,
    keys: &BTreeSet<KeyRef>,
    how: Interpolation,
) -> Option<Command> {
    use mish_core::property::{Ease, Interp};
    let ease = Ease::new(0.0, 1.0 / 3.0);
    let strong = Ease::new(0.0, 0.75);
    let mut commands = Vec::new();
    for k in keys {
        let Some(prop) = comp.layers.get(&k.layer).and_then(|l| l.props.get(&k.path)) else {
            continue;
        };
        let Some(i) = prop.key_at(k.time) else {
            continue;
        };
        let mut key = prop.keys[i].clone();
        let dims = prop.temporal_dims();
        let eased = vec![ease; dims];
        let flat = vec![Ease::default(); dims];
        key.auto_bezier = false;
        key.continuous = false;
        match how {
            Interpolation::Linear => {
                key.in_interp = Interp::Linear;
                key.out_interp = Interp::Linear;
                key.in_ease = flat.clone();
                key.out_ease = flat;
            }
            Interpolation::Auto => {
                key.in_interp = Interp::Bezier;
                key.out_interp = Interp::Bezier;
                key.auto_bezier = true;
                key.continuous = true;
            }
            Interpolation::Ease => {
                key.in_interp = Interp::Bezier;
                key.out_interp = Interp::Bezier;
                key.in_ease = eased.clone();
                key.out_ease = eased;
            }
            Interpolation::EaseStrong => {
                key.in_interp = Interp::Bezier;
                key.out_interp = Interp::Bezier;
                key.in_ease = vec![strong; dims];
                key.out_ease = vec![strong; dims];
            }
            Interpolation::EaseIn => {
                key.in_interp = Interp::Bezier;
                key.in_ease = eased;
            }
            Interpolation::EaseOut => {
                key.out_interp = Interp::Bezier;
                key.out_ease = eased;
            }
            Interpolation::Hold => {
                key.out_interp = Interp::Hold;
            }
        }
        commands.push(Command::SetKey {
            at: LayerRef {
                comp: comp_id,
                layer: k.layer,
            },
            path: k.path.clone(),
            key,
        });
    }
    (!commands.is_empty()).then(|| Command::Batch {
        label: "cmd-keyframe-interpolation".into(),
        commands,
    })
}

/// How a keyframe lies on a motion path.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathKey {
    /// A corner: straight to it and from it.
    Straight,
    /// The path bends smoothly through it.
    Smooth,
    /// Its time follows from an even speed between its neighbours; again to fix it.
    Roving,
}

/// The selected keyframes of motion paths: layer, property and number.
fn path_keys<'a>(
    comp: &'a Comp,
    keys: &'a BTreeSet<KeyRef>,
) -> impl Iterator<Item = (&'a KeyRef, &'a Property, usize)> {
    keys.iter().filter_map(|r| {
        let l = comp.layers.get(&r.layer).filter(|l| !l.switches.lock)?;
        let prop = l.props.get(&r.path).filter(|p| p.spatial)?;
        Some((r, prop, prop.key_at(r.time)?))
    })
}

pub fn has_path_keys(comp: &Comp, keys: &BTreeSet<KeyRef>) -> bool {
    path_keys(comp, keys).next().is_some()
}

/// One undo step that sets how `keys` lie on their paths. The first and the last keyframe
/// of a path cannot rove: they say when it begins and ends.
pub fn path_key_command(
    comp_id: Id,
    comp: &Comp,
    keys: &BTreeSet<KeyRef>,
    how: PathKey,
) -> Option<Command> {
    let inner = |prop: &Property, i: usize| i > 0 && i + 1 < prop.keys.len();
    let all_rove = path_keys(comp, keys)
        .filter(|(_, p, i)| inner(p, *i))
        .all(|(_, p, i)| p.keys[i].roving);
    let mut out: Vec<(Id, Vec<String>, Property)> = Vec::new();
    for (r, prop, i) in path_keys(comp, keys) {
        if how == PathKey::Roving && !inner(prop, i) {
            continue;
        }
        let same = |(l, p, _): &&mut (Id, Vec<String>, Property)| *l == r.layer && *p == r.path;
        let next = match out.iter_mut().find(same) {
            Some((_, _, next)) => next,
            None => {
                out.push((r.layer, r.path.clone(), prop.clone()));
                let Some((_, _, next)) = out.last_mut() else {
                    continue;
                };
                next
            }
        };
        let Some(key) = next.keys.get_mut(i) else {
            continue;
        };
        match how {
            PathKey::Straight => {
                key.spatial_auto = false;
                key.spatial_in = [0.0; 3];
                key.spatial_out = [0.0; 3];
            }
            PathKey::Smooth => key.spatial_auto = true,
            PathKey::Roving => key.roving = !all_rove,
        }
    }
    let commands: Vec<Command> = out
        .into_iter()
        .map(|(layer, path, prop)| Command::SetProperty {
            at: LayerRef {
                comp: comp_id,
                layer,
            },
            path,
            prop,
        })
        .collect();
    (!commands.is_empty()).then(|| Command::Batch {
        label: "cmd-keyframe-interpolation".into(),
        commands,
    })
}

/// The menu of a keyframe, for all selected ones.
pub(super) fn key_menu(ui: &mut Ui, st: &TimelineState, cx: &mut Ctx<'_>) {
    widgets::menu_frame(ui, 260.0);
    let mut item = |ui: &mut Ui, a: Action| {
        let keys = cx.keymap.first(a);
        if widgets::menu_item(ui, tr(a.label_key()), keys, true).clicked() {
            *cx.run = Some(a);
            ui.close();
        }
    };
    for a in [
        Action::KeyLinear,
        Action::KeyAuto,
        Action::KeyEase,
        Action::KeyEaseStrong,
        Action::KeyEaseIn,
        Action::KeyEaseOut,
        Action::KeyHold,
    ] {
        item(ui, a);
    }
    if has_path_keys(cx.comp, &st.keys) {
        ui.separator();
        for a in [
            Action::KeyPathLinear,
            Action::KeyPathAuto,
            Action::KeyRoving,
        ] {
            item(ui, a);
        }
    }
    ui.separator();
    for a in [Action::Cut, Action::Copy, Action::Delete] {
        item(ui, a);
    }
}
