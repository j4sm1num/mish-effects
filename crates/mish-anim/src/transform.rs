// SPDX-License-Identifier: GPL-3.0-only
//! Layer transforms and parenting.
//!
//! Composition space: x right, y down, z away from the viewer, units are pixels, angles
//! are degrees. A layer's matrix maps layer space to its parent's space:
//! `T(position) · R(orientation) · Rx · Ry · Rz · S(scale) · T(-anchor)`.

use crate::eval::{scalar_at, spatial_at, vec3_at};
use crate::time::layer_time;
use mish_core::layer::{AutoOrient, props};
use mish_core::property::path;
use mish_core::{Comp, Id, Layer, Time};

/// Row-major 4×4 matrix acting on column vectors.
pub type Mat4 = [[f64; 4]; 4];

pub const IDENTITY: Mat4 = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
    [0.0, 0.0, 0.0, 1.0],
];

pub fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    let mut m = [[0.0; 4]; 4];
    for (i, row) in m.iter_mut().enumerate() {
        for (j, cell) in row.iter_mut().enumerate() {
            *cell = (0..4).map(|k| a[i][k] * b[k][j]).sum();
        }
    }
    m
}

pub fn apply(m: &Mat4, p: [f64; 3]) -> [f64; 3] {
    let v = [p[0], p[1], p[2], 1.0];
    let r = [0, 1, 2, 3].map(|i| (0..4).map(|k| m[i][k] * v[k]).sum::<f64>());
    let w = if r[3] == 0.0 { 1.0 } else { r[3] };
    [r[0] / w, r[1] / w, r[2] / w]
}

pub fn translate(t: [f64; 3]) -> Mat4 {
    let mut m = IDENTITY;
    m[0][3] = t[0];
    m[1][3] = t[1];
    m[2][3] = t[2];
    m
}

pub fn scale(s: [f64; 3]) -> Mat4 {
    let mut m = IDENTITY;
    m[0][0] = s[0];
    m[1][1] = s[1];
    m[2][2] = s[2];
    m
}

pub fn rot_x(deg: f64) -> Mat4 {
    let (s, c) = deg.to_radians().sin_cos();
    [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, c, -s, 0.0],
        [0.0, s, c, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

pub fn rot_y(deg: f64) -> Mat4 {
    let (s, c) = deg.to_radians().sin_cos();
    [
        [c, 0.0, s, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [-s, 0.0, c, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// With y pointing down, a positive angle turns clockwise on screen.
pub fn rot_z(deg: f64) -> Mat4 {
    let (s, c) = deg.to_radians().sin_cos();
    [
        [c, -s, 0.0, 0.0],
        [s, c, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
        [0.0, 0.0, 0.0, 1.0],
    ]
}

/// Evaluated transform properties of a layer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Transform {
    pub anchor: [f64; 3],
    pub position: [f64; 3],
    /// Percent.
    pub scale: [f64; 3],
    pub orientation: [f64; 3],
    pub rotation: [f64; 3],
    /// Percent.
    pub opacity: f64,
}

fn tprop<'a>(layer: &'a Layer, name: &str) -> Option<&'a mish_core::Property> {
    layer.props.get(&path(&[props::TRANSFORM, name]))
}

/// Transform properties at layer time `tau`.
pub fn transform_at(layer: &Layer, tau: Time) -> Transform {
    let v3 = |n: &str, d: [f64; 3]| tprop(layer, n).map(|p| vec3_at(p, tau)).unwrap_or(d);
    let s = |n: &str, d: f64| tprop(layer, n).map(|p| scalar_at(p, tau)).unwrap_or(d);
    let position = if layer.position_separated {
        [
            s(props::POSITION_X, 0.0),
            s(props::POSITION_Y, 0.0),
            s(props::POSITION_Z, 0.0),
        ]
    } else {
        v3(props::POSITION, [0.0; 3])
    };
    let mut rotation = [
        s(props::ROTATION_X, 0.0),
        s(props::ROTATION_Y, 0.0),
        s(props::ROTATION_Z, 0.0),
    ];
    if layer.auto_orient == AutoOrient::AlongPath
        && let Some(dir) = path_direction(layer, tau)
    {
        rotation[2] += dir[1].atan2(dir[0]).to_degrees();
    }
    Transform {
        anchor: v3(props::ANCHOR, [0.0; 3]),
        position,
        scale: v3(props::SCALE, [100.0; 3]),
        orientation: v3(props::ORIENTATION, [0.0; 3]),
        rotation,
        opacity: s(props::OPACITY, 100.0),
    }
}

/// Direction of motion of the layer's position, if it moves.
pub(crate) fn path_direction(layer: &Layer, tau: Time) -> Option<[f64; 3]> {
    if !layer.position_separated {
        let p = tprop(layer, props::POSITION)?;
        return spatial_at(p, tau).map(|(_, d)| d);
    }
    // Separated dimensions: direction from the velocity of x and y.
    let h = Time(mish_core::time::FLICKS_PER_SECOND / 1000);
    let x = tprop(layer, props::POSITION_X)?;
    let y = tprop(layer, props::POSITION_Y)?;
    let a = Time(tau.0.saturating_sub(h.0));
    let b = Time(tau.0.saturating_add(h.0));
    let d = [
        scalar_at(x, b) - scalar_at(x, a),
        scalar_at(y, b) - scalar_at(y, a),
        0.0,
    ];
    (d[0] != 0.0 || d[1] != 0.0).then_some(d)
}

impl Transform {
    /// Layer space to parent space.
    pub fn matrix(&self) -> Mat4 {
        let o = self.orientation;
        let r = self.rotation;
        let parts = [
            translate(self.position),
            rot_z(o[2]),
            rot_y(o[1]),
            rot_x(o[0]),
            rot_x(r[0]),
            rot_y(r[1]),
            rot_z(r[2]),
            scale(self.scale.map(|s| s / 100.0)),
            translate(self.anchor.map(|a| -a)),
        ];
        parts.iter().fold(IDENTITY, |acc, m| mul(&acc, m))
    }
}

/// Layer space to composition space at composition time `t`, through all parents.
/// Parents contribute their transform only, not their opacity.
pub fn world_matrix(comp: &Comp, id: Id, t: Time) -> Mat4 {
    let mut m = IDENTITY;
    let mut cur = Some(id);
    // Validation forbids parent loops; the step limit guards against a corrupt model.
    for _ in 0..=comp.layers.len() {
        let Some(c) = cur else { break };
        let Some(layer) = comp.layers.get(&c) else {
            break;
        };
        m = mul(&transform_at(layer, layer_time(layer, t)).matrix(), &m);
        cur = layer.parent;
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::layer::LayerKind;
    use mish_core::project::CompSettings;
    use mish_core::{FrameRate, Value};

    fn close(a: [f64; 3], b: [f64; 3]) -> bool {
        a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9)
    }

    fn set(l: &mut Layer, name: &str, v: Value) {
        if let Some(p) = l.props.get_mut(&path(&[props::TRANSFORM, name])) {
            p.value = v;
        }
    }

    #[test]
    fn parent_chain() {
        let s = mish_core::time::FLICKS_PER_SECOND;
        let mut comp = Comp::new(CompSettings {
            width: 100,
            height: 100,
            pixel_aspect: [1, 1],
            frame_rate: FrameRate::FPS_30,
            duration: Time(10 * s),
            start_time: Time::ZERO,
            background: [0.0; 3],
            motion_blur: Default::default(),
        });
        let mut parent = Layer::new("p", LayerKind::Null, Time::ZERO, Time(10 * s));
        set(&mut parent, props::POSITION, Value::Vec3([50.0, 50.0, 0.0]));
        set(&mut parent, props::ROTATION_Z, Value::Scalar(90.0));
        let mut child = Layer::new("c", LayerKind::Null, Time::ZERO, Time(10 * s));
        child.parent = Some(Id(1));
        set(&mut child, props::POSITION, Value::Vec3([10.0, 0.0, 0.0]));
        comp.layers.insert(Id(1), parent);
        comp.layers.insert(Id(2), child);
        // The child's origin is 10 px along the parent's x axis, which points down after 90°.
        let p = apply(&world_matrix(&comp, Id(2), Time::ZERO), [0.0; 3]);
        assert!(close(p, [50.0, 60.0, 0.0]), "{p:?}");
    }

    #[test]
    fn anchor_and_scale() {
        let mut l = Layer::new("l", LayerKind::Null, Time::ZERO, Time(1));
        set(&mut l, props::ANCHOR, Value::Vec3([10.0, 10.0, 0.0]));
        set(&mut l, props::POSITION, Value::Vec3([100.0, 100.0, 0.0]));
        set(&mut l, props::SCALE, Value::Vec3([200.0, 200.0, 100.0]));
        let m = transform_at(&l, Time::ZERO).matrix();
        assert!(close(apply(&m, [10.0, 10.0, 0.0]), [100.0, 100.0, 0.0]));
        assert!(close(apply(&m, [20.0, 10.0, 0.0]), [120.0, 100.0, 0.0]));
    }

    #[test]
    fn auto_orient_follows_the_path() {
        let s = mish_core::time::FLICKS_PER_SECOND;
        let mut l = Layer::new("l", LayerKind::Null, Time::ZERO, Time(s));
        l.auto_orient = AutoOrient::AlongPath;
        if let Some(p) = l.props.get_mut(&path(&[props::TRANSFORM, props::POSITION])) {
            p.set_key(mish_core::Keyframe::linear(
                Time::ZERO,
                Value::Vec3([0.0; 3]),
                1,
            ));
            p.set_key(mish_core::Keyframe::linear(
                Time(s),
                Value::Vec3([0.0, 100.0, 0.0]),
                1,
            ));
        }
        // Moving down the screen (+y) is a 90° clockwise turn.
        let r = transform_at(&l, Time(s / 2)).rotation[2];
        assert!((r - 90.0).abs() < 1e-9, "{r}");
    }
}
