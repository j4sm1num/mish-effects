// SPDX-License-Identifier: GPL-3.0-only
//! Commands that need evaluation to build: time remap, freeze frame, stretch, reverse,
//! separate dimensions, keyframe at the current time, splitting layers.

use crate::eval::{scalar_at, value_at, vec3_at};
use crate::time::{comp_time, layer_time, source_seconds};
use mish_core::layer::{Stretch, TrackMatte, props};
use mish_core::property::{path, temporal_dims};
use mish_core::{
    CmdError, Command, Id, Interp, Keyframe, Layer, LayerRef, Project, Property, Time, Value,
};
use std::collections::{BTreeMap, BTreeSet};

fn layer(p: &Project, at: LayerRef) -> Result<&Layer, CmdError> {
    p.comp(at.comp)
        .ok_or(CmdError::NotComp(at.comp))?
        .layers
        .get(&at.layer)
        .ok_or(CmdError::NoLayer(at.comp, at.layer))
}

fn remap_path() -> Vec<String> {
    path(&[props::TIME_REMAP])
}

/// Enable Time Remap: keys at the in and out points holding the source time there.
pub fn enable_time_remap(p: &Project, at: LayerRef) -> Result<Command, CmdError> {
    let l = layer(p, at)?;
    if l.time_remap_enabled() {
        return Err(CmdError::PropertyExists(props::TIME_REMAP.into()));
    }
    let mut prop = Property::new(Value::Scalar(0.0));
    for t in [l.in_point, l.out_point] {
        let tau = layer_time(l, t);
        prop.set_key(Keyframe::linear(
            tau,
            Value::Scalar(tau.as_seconds_f64()),
            1,
        ));
    }
    Ok(Command::InsertProperty {
        at,
        path: remap_path(),
        prop,
    })
}

/// Freeze the layer on the source frame shown at composition time `t`.
pub fn freeze_frame(p: &Project, at: LayerRef, t: Time) -> Result<Command, CmdError> {
    let l = layer(p, at)?;
    let src = source_seconds(l, t);
    let mut prop = Property::new(Value::Scalar(src));
    prop.set_key(
        Keyframe::linear(layer_time(l, t), Value::Scalar(src), 1).with_interp(Interp::Hold),
    );
    Ok(if l.time_remap_enabled() {
        Command::SetProperty {
            at,
            path: remap_path(),
            prop,
        }
    } else {
        Command::InsertProperty {
            at,
            path: remap_path(),
            prop,
        }
    })
}

/// What stays where it is in the composition when a layer is stretched.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    InPoint,
    OutPoint,
    /// The frame shown at this composition time.
    At(Time),
}

/// `percent` as a stretch: 200 takes twice as long.
pub fn stretch_of(percent: f64) -> Stretch {
    let (mut a, mut b) = ((percent * 100.0).round().clamp(1.0, 2e9) as i32, 10_000);
    let num = a;
    while b != 0 {
        (a, b) = (b, a % b);
    }
    Stretch {
        num: num / a,
        den: (10_000 / a) as u32,
    }
}

/// Let the layer last `to` times its own length, with its keyframes. One that plays
/// backwards goes on doing so. The ends stay on whole frames.
pub fn stretch_layer(
    p: &Project,
    at: LayerRef,
    to: Stretch,
    hold: Hold,
) -> Result<Command, CmdError> {
    let l = layer(p, at)?;
    let c = p.comp(at.comp).ok_or(CmdError::NotComp(at.comp))?;
    let fr = c.settings.frame_rate;
    let mut next = l.clone();
    next.stretch = Stretch {
        num: to.num.abs() * l.stretch.num.signum(),
        den: to.den,
    };
    let fixed = match hold {
        Hold::InPoint => l.in_point,
        Hold::OutPoint => l.out_point,
        Hold::At(t) => t,
    };
    // The same moment of the layer at the same time.
    let moment = layer_time(l, fixed);
    next.start_time = Time::ZERO;
    let from_start = comp_time(&next, moment);
    let start = Time(fixed.0.saturating_sub(from_start.0));
    // Both ends as far from there as the layer got longer.
    let old = f64::from(l.stretch.num.abs()) / f64::from(l.stretch.den);
    let longer = f64::from(to.num.abs()) / f64::from(to.den) / old;
    let place = |t: Time| {
        let far = (t.0 - fixed.0) as f64 * longer;
        // To the nearest frame.
        let half = fr.frame_to_time(1).0 / 2;
        let at = fixed.0.saturating_add(far.round() as i64);
        fr.time_to_frame(Time(at.saturating_add(half)))
    };
    let (a, b) = match hold {
        // A frame at least, and the end that is held does not move.
        Hold::OutPoint => {
            let b = fr.time_to_frame(l.out_point);
            (place(l.in_point).min(b - 1), b)
        }
        _ => {
            let a = place(l.in_point);
            (a, place(l.out_point).max(a + 1))
        }
    };
    Ok(Command::SetTiming {
        at,
        in_point: fr.frame_to_time(a),
        out_point: fr.frame_to_time(b),
        start_time: start,
        stretch: next.stretch,
    })
}

/// Play the layer backwards in the same place: its last frame first, its first frame last.
/// Keyframes reverse with the layer.
pub fn reverse_layer(p: &Project, at: LayerRef) -> Result<Command, CmdError> {
    let l = layer(p, at)?;
    let c = p.comp(at.comp).ok_or(CmdError::NotComp(at.comp))?;
    // The last frame starts one frame before the out point.
    let last = l.out_point.0 - c.settings.frame_rate.frame_to_time(1).0;
    let start = Time(l.in_point.0 + last - l.start_time.0);
    let stretch = mish_core::layer::Stretch {
        num: -l.stretch.num,
        den: l.stretch.den,
    };
    Ok(Command::SetTiming {
        at,
        in_point: l.in_point,
        out_point: l.out_point,
        start_time: start,
        stretch,
    })
}

/// Whether a cut at composition time `t` can go through the layer.
pub fn can_split(l: &Layer, t: Time) -> bool {
    !l.switches.lock && l.in_point < t && t < l.out_point
}

/// Cut layers in two at composition time `t`: each keeps its part before `t`, and a copy
/// right above it takes the rest. Neither the picture nor the sound changes: keyframes,
/// markers and the source stay where they were in time.
///
/// Layers that use a cut layer as their matte are cut with it, or moved to the new part if
/// they start later; otherwise they would lose the matte halfway. Layers that `t` does not
/// cross and locked ones are left alone. Returns the commands and the ids of the new parts,
/// both empty if there is nothing to cut.
// NOTE: a locked layer cannot be changed, so one whose matte is cut loses it after `t`.
pub fn split_layers(
    p: &Project,
    comp: Id,
    layers: &[Id],
    t: Time,
) -> Result<(Vec<Command>, Vec<Id>), CmdError> {
    let c = p.comp(comp).ok_or(CmdError::NotComp(comp))?;
    let mut cut: BTreeSet<Id> = layers
        .iter()
        .copied()
        .filter(|id| c.layers.get(id).is_some_and(|l| can_split(l, t)))
        .collect();
    // A matte may have a matte of its own.
    loop {
        let before = cut.len();
        for (id, l) in &c.layers {
            if can_split(l, t) && l.track_matte.is_some_and(|m| cut.contains(&m.layer)) {
                cut.insert(*id);
            }
        }
        if cut.len() == before {
            break;
        }
    }
    let mut next = p.peek_id().0;
    let mut new = BTreeMap::new();
    let mut commands = Vec::new();
    for (n, id) in c.order.iter().enumerate() {
        let Some(l) = c.layers.get(id).filter(|_| cut.contains(id)) else {
            continue;
        };
        commands.push(Command::SetTiming {
            at: LayerRef { comp, layer: *id },
            in_point: l.in_point,
            out_point: t,
            start_time: l.start_time,
            stretch: l.stretch,
        });
        let mut rest = l.clone();
        rest.in_point = t;
        commands.push(Command::AddLayer {
            comp,
            id: Id(next),
            // The parts added so far are all above this layer.
            index: n + new.len(),
            layer: Box::new(rest),
        });
        new.insert(*id, Id(next));
        next += 1;
    }
    // References among the new parts, once all of them exist.
    for (id, l) in &c.layers {
        let part = new.get(id).copied();
        let at = LayerRef {
            comp,
            layer: part.unwrap_or(*id),
        };
        if part.is_some()
            && let Some(parent) = l.parent.and_then(|x| new.get(&x))
        {
            commands.push(Command::SetParent {
                at,
                parent: Some(*parent),
            });
        }
        let later = !l.switches.lock && l.in_point >= t;
        if (part.is_some() || later)
            && let Some(m) = l.track_matte
            && let Some(matte) = new.get(&m.layer)
        {
            commands.push(Command::SetTrackMatte {
                at,
                matte: Some(TrackMatte { layer: *matte, ..m }),
            });
        }
    }
    Ok((commands, new.into_values().collect()))
}

/// Keyframe at composition time `t` holding the current value.
/// Temporal interpolation is linear; spatial interpolation is auto Bezier.
pub fn key_here(
    p: &Project,
    at: LayerRef,
    prop_path: &[String],
    t: Time,
) -> Result<Command, CmdError> {
    let l = layer(p, at)?;
    let prop = l
        .props
        .get(prop_path)
        .ok_or_else(|| CmdError::NoProperty(prop_path.join(".")))?;
    let tau = layer_time(l, t);
    let mut key = Keyframe::linear(tau, value_at(prop, tau), prop.temporal_dims());
    key.spatial_auto = prop.spatial;
    Ok(Command::SetKey {
        at,
        path: prop_path.to_vec(),
        key,
    })
}

/// Switch position between one spatial property and separate X, Y, Z.
///
/// Separating keeps every key time; each dimension gets the value at that time and a
/// speed equal to the velocity along that axis, so the motion stays the same at the keys.
/// Joining puts keys at every time any dimension had one; the path between them is
/// straight (spatial tangents zero) and timing is linear.
pub fn separate_dimensions(p: &Project, at: LayerRef, separate: bool) -> Result<Command, CmdError> {
    let l = layer(p, at)?;
    if l.position_separated == separate {
        return Err(CmdError::Invalid(
            "position is already in that state".into(),
        ));
    }
    let t = |n: &str| path(&[props::TRANSFORM, n]);
    let position = if separate {
        let pos = l
            .props
            .get(&t(props::POSITION))
            .ok_or_else(|| CmdError::NoProperty(props::POSITION.into()))?;
        let h = Time(mish_core::time::FLICKS_PER_SECOND / 1000);
        (0..3)
            .map(|d| {
                let base = vec3_at(pos, Time::ZERO);
                let mut prop =
                    Property::new(Value::Scalar(if pos.is_animated() { 0.0 } else { base[d] }));
                for k in &pos.keys {
                    let v = vec3_at(pos, k.time)[d];
                    let a = Time(k.time.0 - h.0);
                    let b = Time(k.time.0 + h.0);
                    let speed_in = (v - vec3_at(pos, a)[d]) / h.as_seconds_f64();
                    let speed_out = (vec3_at(pos, b)[d] - v) / h.as_seconds_f64();
                    let mut nk = Keyframe::linear(k.time, Value::Scalar(v), 1);
                    nk.in_interp = k.in_interp;
                    nk.out_interp = k.out_interp;
                    nk.in_ease[0] = mish_core::Ease::new(
                        speed_in,
                        k.in_ease.first().map_or(1.0 / 6.0, |e| e.influence),
                    );
                    nk.out_ease[0] = mish_core::Ease::new(
                        speed_out,
                        k.out_ease.first().map_or(1.0 / 6.0, |e| e.influence),
                    );
                    prop.set_key(nk);
                }
                if pos.is_animated() {
                    prop.value = prop.keys[0].value.clone();
                }
                prop
            })
            .collect()
    } else {
        let dims: Vec<&Property> = [props::POSITION_X, props::POSITION_Y, props::POSITION_Z]
            .iter()
            .map(|n| {
                l.props
                    .get(&t(n))
                    .ok_or_else(|| CmdError::NoProperty((*n).into()))
            })
            .collect::<Result<_, _>>()?;
        let mut times: Vec<Time> = dims
            .iter()
            .flat_map(|p| p.keys.iter().map(|k| k.time))
            .collect();
        times.sort();
        times.dedup();
        let at_t = |tt: Time| Value::Vec3([0, 1, 2].map(|d| scalar_at(dims[d], tt)));
        let mut prop = Property::spatial(at_t(Time::ZERO));
        for tt in &times {
            prop.set_key(Keyframe::linear(
                *tt,
                at_t(*tt),
                temporal_dims(prop.kind, true),
            ));
        }
        if let Some(k) = prop.keys.front() {
            prop.value = k.value.clone();
        }
        vec![prop]
    };
    Ok(Command::SetPositionSeparated {
        at,
        separated: separate,
        position,
    })
}
