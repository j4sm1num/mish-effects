// SPDX-License-Identifier: GPL-3.0-only
//! Giving layers a parent, or taking it away, without moving them on screen.

use crate::eval::scalar_at;
use crate::time::layer_time;
use crate::transform::{Mat4, path_direction, transform_at, world_matrix};
use mish_core::layer::{AutoOrient, props};
use mish_core::property::path;
use mish_core::{Command, Comp, Ease, Id, Layer, LayerRef, Property, Time, Value};
use std::collections::BTreeSet;

/// Whether `parent` can be the parent of `child`: it does not hang on `child` itself.
pub fn can_parent(comp: &Comp, child: Id, parent: Id) -> bool {
    let mut cur = Some(parent);
    for _ in 0..=comp.layers.len() {
        match cur {
            None => return true,
            Some(id) if id == child => return false,
            Some(id) => cur = comp.layers.get(&id).and_then(|l| l.parent),
        }
    }
    false
}

/// Make `parent` the parent of the layers, or leave them without one.
///
/// At composition time `t` they stay where they are: position, scale and rotation, with
/// all their keyframes, are carried over into the space of the new parent. The rest of
/// their motion is kept too, as far as the parents do not move. A parent scaled more in
/// one direction than in the other would skew a turned layer; that skew is left out.
///
/// Locked layers and those that `parent` hangs on are passed over.
pub fn set_parent(
    comp_id: Id,
    comp: &Comp,
    layers: &BTreeSet<Id>,
    parent: Option<Id>,
    t: Time,
) -> Vec<Command> {
    set_parent_drawn(comp_id, comp, comp, layers, parent, t)
}

/// The same if the parents are not where their keyframes have them: `drawn` is the composition
/// with what its expressions give at `t`.
pub fn set_parent_drawn(
    comp_id: Id,
    comp: &Comp,
    drawn: &Comp,
    layers: &BTreeSet<Id>,
    parent: Option<Id>,
    t: Time,
) -> Vec<Command> {
    let space = |id: Option<Id>| id.map_or(FLAT, |id| flat(&world_matrix(drawn, id, t)));
    let to_new = inverse(&space(parent));
    let mut out = Vec::new();
    for id in layers {
        let Some(l) = comp.layers.get(id).filter(|l| !l.switches.lock) else {
            continue;
        };
        if l.parent == parent || parent.is_some_and(|p| !can_parent(comp, *id, p)) {
            continue;
        }
        let at = LayerRef {
            comp: comp_id,
            layer: *id,
        };
        out.push(Command::SetParent { at, parent });
        // A parent scaled to nothing has no place to be carried into.
        if let Some(to_new) = &to_new {
            let k = compose(to_new, &space(l.parent));
            let changed = carried(l, &k, layer_time(l, t)).into_iter();
            out.extend(changed.map(|(path, prop)| Command::SetProperty { at, path, prop }));
        }
    }
    out
}

/// A 2D affine map, two rows of x, y and the offset.
///
/// Depth is left alone. TODO: carry x and y rotation, orientation and z over once layers
/// can be 3D in the window.
type Flat = [[f64; 3]; 2];

const FLAT: Flat = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0]];

fn flat(m: &Mat4) -> Flat {
    [[m[0][0], m[0][1], m[0][3]], [m[1][0], m[1][1], m[1][3]]]
}

fn compose(a: &Flat, b: &Flat) -> Flat {
    let cell = |i: usize, j: usize| {
        let offset = if j == 2 { a[i][2] } else { 0.0 };
        a[i][0] * b[0][j] + a[i][1] * b[1][j] + offset
    };
    [0, 1].map(|i| [0, 1, 2].map(|j| cell(i, j)))
}

fn inverse(m: &Flat) -> Option<Flat> {
    let det = m[0][0] * m[1][1] - m[0][1] * m[1][0];
    if !det.is_finite() || det.abs() < 1e-12 {
        return None;
    }
    let (a, b) = (m[1][1] / det, -m[0][1] / det);
    let (c, d) = (-m[1][0] / det, m[0][0] / det);
    Some([
        [a, b, -(a * m[0][2] + b * m[1][2])],
        [c, d, -(c * m[0][2] + d * m[1][2])],
    ])
}

/// A direction under the map: turned and scaled, not moved.
fn turned(k: &Flat, v: [f64; 2]) -> [f64; 2] {
    [0, 1].map(|i| k[i][0] * v[0] + k[i][1] * v[1])
}

/// Rounding errors out of numbers people read.
fn tidy(v: f64) -> f64 {
    let near = (v * 1e6).round() / 1e6;
    if (v - near).abs() < 1e-9 { near } else { v }
}

/// The transform properties of a layer that `k` changes, `k` being the map from the space
/// of its old parent to that of its new one and `tau` the time at which it has to stay.
fn carried(l: &Layer, k: &Flat, tau: Time) -> Vec<(Vec<String>, Property)> {
    let near = |a: f64, b: f64| (a - b).abs() < 1e-12;
    if (0..2).all(|i| (0..3).all(|j| near(k[i][j], FLAT[i][j]))) {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut change = |name: &str, f: &mut dyn FnMut(&mut Property)| {
        let path = path(&[props::TRANSFORM, name]);
        if let Some(old) = l.props.get(&path) {
            let mut new = old.clone();
            f(&mut new);
            if new != *old {
                out.push((path, new));
            }
        }
    };

    // Position.
    let now = transform_at(l, tau);
    if l.position_separated {
        let p = now.position;
        let place = turned(k, [p[0], p[1]]);
        for (i, name) in [props::POSITION_X, props::POSITION_Y]
            .into_iter()
            .enumerate()
        {
            // One axis alone cannot be turned: it is scaled, and moved so that it is right
            // at `tau`.
            let factor = k[i][i];
            let offset = place[i] + k[i][2] - factor * p[i];
            change(name, &mut |prop| {
                scale_scalar(prop, factor);
                add(prop, offset);
            });
        }
    } else {
        change(props::POSITION, &mut |prop| map_path(prop, k));
    }

    // Rotation and scale: the axes of the layer under the map, at right angles again.
    let angle = now.rotation[2].to_radians();
    let x = turned(k, [angle.cos(), angle.sin()]);
    let y = turned(k, [-angle.sin(), angle.cos()]);
    let along = x[0].hypot(x[1]);
    if along < 1e-12 {
        return out;
    }
    let across = (x[0] * y[1] - x[1] * y[0]) / along;
    let own = l.props.get(&path(&[props::TRANSFORM, props::ROTATION_Z]));
    let own = own.map_or(0.0, |p| scalar_at(p, tau));
    // A layer oriented along its path turns with the path by itself.
    let oriented = l.auto_orient == AutoOrient::AlongPath;
    let path_now = oriented.then(|| path_direction(l, tau)).flatten();
    let from_path = path_now.map_or(0.0, |d| {
        let d = turned(k, [d[0], d[1]]);
        d[1].atan2(d[0]).to_degrees()
    });
    // In a mirror everything turns the other way.
    let sense = if across < 0.0 { -1.0 } else { 1.0 };
    let turn = x[1].atan2(x[0]).to_degrees() - from_path - sense * own;
    let turn = turn - (turn / 360.0).round() * 360.0;
    change(props::ROTATION_Z, &mut |prop| {
        scale_scalar(prop, sense);
        add(prop, turn);
    });
    change(props::SCALE, &mut |prop| {
        scale_vector(prop, [along, across, 1.0]);
    });
    out
}

/// Every value of a property, with and without keyframes.
fn each_value(prop: &mut Property, f: impl Fn(&mut Value)) {
    f(&mut prop.value);
    for k in prop.keys.iter_mut() {
        f(&mut k.value);
    }
}

fn add(prop: &mut Property, d: f64) {
    each_value(prop, |v| {
        if let Value::Scalar(x) = v {
            *x = tidy(*x + d);
        }
    });
}

fn scale_scalar(prop: &mut Property, by: f64) {
    each_value(prop, |v| {
        if let Value::Scalar(x) = v {
            *x *= by;
        }
    });
    for k in prop.keys.iter_mut() {
        for e in k.in_ease.iter_mut().chain(&mut k.out_ease) {
            e.speed *= by;
        }
    }
}

fn scale_vector(prop: &mut Property, by: [f64; 3]) {
    each_value(prop, |v| {
        if let Value::Vec3(x) = v {
            *x = [0, 1, 2].map(|i| tidy(x[i] * by[i]));
        }
    });
    let ease = |all: &mut Vec<Ease>| {
        for (e, by) in all.iter_mut().zip(by) {
            e.speed *= by;
        }
    };
    for k in prop.keys.iter_mut() {
        ease(&mut k.in_ease);
        ease(&mut k.out_ease);
    }
}

/// A path under the map: its points, its tangents, and the speeds along it.
fn map_path(prop: &mut Property, k: &Flat) {
    let xy = |v: &Value| match v {
        Value::Vec3(p) => [p[0], p[1]],
        _ => [0.0; 2],
    };
    let points: Vec<[f64; 2]> = prop.keys.iter().map(|key| xy(&key.value)).collect();
    // How much longer a step in this direction becomes.
    let stretch = |tangent: [f64; 3], from: Option<&[f64; 2]>, to: Option<&[f64; 2]>| {
        let chord = match (from, to) {
            (Some(a), Some(b)) => [b[0] - a[0], b[1] - a[1]],
            _ => [0.0; 2],
        };
        let known = [[tangent[0], tangent[1]], chord];
        match known.into_iter().find(|d| d[0].hypot(d[1]) > 1e-9) {
            Some(d) => {
                let s = turned(k, d);
                s[0].hypot(s[1]) / d[0].hypot(d[1])
            }
            None => (k[0][0] * k[1][1] - k[0][1] * k[1][0]).abs().sqrt(),
        }
    };
    each_value(prop, |v| {
        if let Value::Vec3(p) = v {
            let to = turned(k, [p[0], p[1]]);
            *p = [tidy(to[0] + k[0][2]), tidy(to[1] + k[1][2]), p[2]];
        }
    });
    for (i, key) in prop.keys.iter_mut().enumerate() {
        let before = i.checked_sub(1).and_then(|i| points.get(i));
        let slower = stretch(key.spatial_in, before, points.get(i));
        let faster = stretch(key.spatial_out, points.get(i), points.get(i + 1));
        key.in_ease.iter_mut().for_each(|e| e.speed *= slower);
        key.out_ease.iter_mut().for_each(|e| e.speed *= faster);
        for t in [&mut key.spatial_in, &mut key.spatial_out] {
            let to = turned(k, [t[0], t[1]]);
            *t = [to[0], to[1], t[2]];
        }
    }
}
