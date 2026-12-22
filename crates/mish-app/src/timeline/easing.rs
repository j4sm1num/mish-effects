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
