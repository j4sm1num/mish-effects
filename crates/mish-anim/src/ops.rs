// SPDX-License-Identifier: GPL-3.0-only
//! Commands that need evaluation to build: time remap, freeze frame, reverse,
//! separate dimensions, keyframe at the current time.

use crate::eval::{scalar_at, value_at, vec3_at};
use crate::time::{layer_time, source_seconds};
use mish_core::layer::props;
use mish_core::property::{path, temporal_dims};
use mish_core::{
    CmdError, Command, Interp, Keyframe, Layer, LayerRef, Project, Property, Time, Value,
};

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

/// Play the layer backwards in the same place: the source time shown at the in point
/// becomes the one shown at the out point. Keyframes reverse with the layer.
pub fn reverse_layer(p: &Project, at: LayerRef) -> Result<Command, CmdError> {
    let l = layer(p, at)?;
    let start = Time(l.in_point.0 + l.out_point.0 - l.start_time.0);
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
