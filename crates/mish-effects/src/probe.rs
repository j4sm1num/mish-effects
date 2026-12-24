// SPDX-License-Identifier: GPL-3.0-only
//! A plain blur for the tests of what all effects rely on: pictures that get larger, several
//! passes, one of them smaller, and lengths and places that follow the resolution.

use crate::{Category, Description, Input, Param, ParamKind, Pass, Unit, grown};

pub static PROBE: Description = Description {
    id: "probe",
    category: Category::Blur,
    params: &[
        Param::new(
            "radius",
            ParamKind::Number {
                default: 4.0,
                range: [0.0, 200.0],
                slider: [0.0, 50.0],
                unit: Unit::Pixels,
            },
        ),
        // Works at a quarter of the size.
        Param::new("rough", ParamKind::Switch { default: false }),
        // What is left of here stays sharp.
        Param::new(
            "edge",
            ParamKind::Point {
                default: [-100.0, 0.0],
            },
        ),
    ],
    shader: include_str!("shaders/probe.wgsl"),
    covers: |v, a| grown(a, v.pair("radius").map(|r| r + 8.0)),
    reads: |v, a| grown(a, v.pair("radius").map(|r| r + 8.0)),
    passes: |v, _| {
        let [x, y] = v.pair("radius").map(|r| r as f32);
        if x <= 0.0 && y <= 0.0 {
            return Vec::new();
        }
        let along = |input, dir: [f32; 2]| Pass {
            inputs: vec![input],
            // The first one brings the pixels together.
            numbers: [dir[0], dir[1], dir[0], 0.0],
            work: 8.0,
            // A narrow one would lose too much.
            shrink: if v.is_on("rough") && x.max(y) >= 8.0 {
                4
            } else {
                1
            },
            ..Pass::new("fs_along")
        };
        vec![
            along(Input::Source, [1.0, 0.0]),
            along(Input::Pass(0), [0.0, 1.0]),
            Pass {
                inputs: vec![Input::Source, Input::Pass(1)],
                ..Pass::new("fs_edge")
            },
        ]
    },
};
