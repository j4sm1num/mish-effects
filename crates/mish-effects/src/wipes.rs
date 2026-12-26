// SPDX-License-Identifier: GPL-3.0-only
//! Transitions: a layer goes away bit by bit, and nothing of it is left at 100 %.

use crate::{
    Category, Description, Input, PLACE, Param, ParamKind, Pass, Picture, Unit, Values, same,
};

const COMPLETION: Param = Param::percent("completion", 0.0);

const FEATHER: Param = Param::new(
    "feather",
    ParamKind::Number {
        default: 0.0,
        range: [0.0, 10_000.0],
        slider: [0.0, 500.0],
        unit: Unit::Pixels,
    },
);

/// Nothing is gone yet: the layer stays as it is.
fn begun(v: &Values, pass: impl Fn(f64) -> Pass) -> Vec<Pass> {
    let done = v.number("completion");
    if done <= 0.0 {
        return Vec::new();
    }
    vec![pass(done)]
}

/// The edge goes over the layer in the direction of the angle. Where it starts and ends goes by
/// the corners of the layer, so that it takes the whole time to cross it.
pub static LINEAR: Description = Description {
    id: "linear_wipe",
    category: Category::Transition,
    params: &[
        COMPLETION,
        Param::new("angle", ParamKind::Angle { default: 90.0 }),
        FEATHER,
    ],
    shader: include_str!("shaders/linear_wipe.wgsl"),
    covers: same,
    reads: same,
    passes: |v, _: &Picture| {
        begun(v, |done| {
            let (sin, cos) = v.number("angle").sin_cos();
            let to = [sin, -cos];
            let [corner, across, down] = v.layer();
            let along = |p: [f64; 2]| p[0] * to[0] + p[1] * to[1];
            let ends = [0.0, along(across), along(down), along(across) + along(down)];
            let first = ends.iter().copied().fold(f64::INFINITY, f64::min);
            let last = ends.iter().copied().fold(f64::NEG_INFINITY, f64::max);
            let [fx, fy] = v.pair("feather");
            // An edge is never harder than a pixel.
            let soft = (to[0] * fx).hypot(to[1] * fy).max(1.0);
            // Where the layer is gone, from its corner on; `soft` farther it is whole.
            let gone = first - soft + done * (last - first + soft);
            let from = along(corner) + gone;
            Pass {
                numbers: [to[0] as f32, to[1] as f32, from as f32, (1.0 / soft) as f32],
                ..Pass::new("fs_linear_wipe")
            }
        })
    },
};

/// A hand goes around a point like that of a clock.
pub static RADIAL: Description = Description {
    id: "radial_wipe",
    category: Category::Transition,
    params: &[
        COMPLETION,
        Param::new("start", ParamKind::Angle { default: 0.0 }),
        Param::new("center", ParamKind::Point { default: [0.5; 2] }),
        Param::new(
            "way",
            ParamKind::Menu {
                default: 0,
                items: &["clockwise", "counterclockwise", "both"],
            },
        ),
        FEATHER,
    ],
    shader: include_str!("shaders/radial_wipe.wgsl"),
    covers: same,
    reads: same,
    passes: |v, _: &Picture| begun(v, |_| Pass::new("fs_radial_wipe")),
};

/// The dark parts go first: those of the layer itself, or of another one.
pub static GRADIENT: Description = Description {
    id: "gradient_wipe",
    category: Category::Transition,
    params: &[
        COMPLETION,
        Param::percent("softness", 0.0),
        Param::new("invert", ParamKind::Switch { default: false }),
        Param::new("map", ParamKind::Layer),
        PLACE,
    ],
    shader: include_str!("shaders/gradient_wipe.wgsl"),
    covers: same,
    reads: same,
    passes: |v, _: &Picture| {
        begun(v, |_| match v.other() {
            Some(_) => Pass {
                inputs: vec![Input::Source, Input::Layer],
                work: 2.0,
                ..Pass::new("fs_gradient_wipe_by")
            },
            None => Pass::new("fs_gradient_wipe"),
        })
    },
};

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::Value;

    fn pass(of: &'static Description, angle: f64, done: f64, area: crate::Area) -> Option<Pass> {
        let get = |n: &str| match n {
            "completion" => Some(Value::Scalar(done)),
            "angle" => Some(Value::Scalar(angle)),
            _ => None,
        };
        let v = Values::new(of, [200.0, 100.0], get, |c| c).on(area);
        let one = Picture {
            size: [200, 100],
            scale: [1.0; 2],
        };
        (of.passes)(&v, &one).pop()
    }

    #[test]
    fn a_wipe_begins_and_ends_at_the_edges_of_the_layer() {
        // A text lies above and to the left of its origin as well.
        let area = [-50.0, -80.0, 150.0, 20.0];
        assert!(pass(&LINEAR, 90.0, 0.0, area).is_none());
        for (angle, first, last) in [
            (90.0, -50.0, 150.0),
            (270.0, -150.0, 50.0),
            (180.0, -80.0, 20.0),
            (0.0, -20.0, 80.0),
        ] {
            let at = |done| f64::from(pass(&LINEAR, angle, done, area).expect("begun").numbers[2]);
            // One pixel of softness is on its way.
            assert!((at(1e-6) - (first - 1.0)).abs() < 1e-3, "{angle}");
            assert!((at(100.0) - last).abs() < 1e-3, "{angle}");
            assert!((at(50.0) - (first + last - 1.0) / 2.0).abs() < 1e-3);
        }
    }
}
