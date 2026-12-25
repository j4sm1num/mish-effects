// SPDX-License-Identifier: GPL-3.0-only
//! Noise: clouds, smoke, water and all that has no pattern.

use crate::{Category, Description, Param, ParamKind, Pass, Picture, Unit, Values, same};

const fn number(
    id: &'static str,
    unit: Unit,
    default: f64,
    range: [f64; 2],
    slider: [f64; 2],
) -> Param {
    Param::new(
        id,
        ParamKind::Number {
            default,
            range,
            slider,
            unit,
        },
    )
}

/// Several layers of smooth random numbers, each finer and weaker than the one before. It is
/// laid out over the layer, in its pixels, and changes with the evolution: a full turn takes it
/// one cell on, and after `cycle` turns it is what it was.
pub static FRACTAL_NOISE: Description = Description {
    id: "fractal_noise",
    category: Category::Noise,
    params: &[
        Param::new(
            "kind",
            ParamKind::Menu {
                default: 0,
                items: &["basic", "turbulent", "ridged"],
            },
        ),
        Param::new("invert", ParamKind::Switch { default: false }),
        number(
            "contrast",
            Unit::Percent,
            100.0,
            [0.0, 10_000.0],
            [0.0, 400.0],
        ),
        number(
            "brightness",
            Unit::Percent,
            0.0,
            [-1000.0, 1000.0],
            [-100.0, 100.0],
        ),
        // In pixels of the layer, which is what it is counted in.
        number("size", Unit::None, 100.0, [1.0, 10_000.0], [1.0, 600.0]),
        number(
            "stretch",
            Unit::Percent,
            100.0,
            [1.0, 10_000.0],
            [10.0, 1000.0],
        ),
        number(
            "rotation",
            Unit::Degrees,
            0.0,
            [-360_000.0, 360_000.0],
            [-180.0, 180.0],
        ),
        Param::new("offset", ParamKind::Point { default: [0.0; 2] }),
        number("complexity", Unit::None, 6.0, [1.0, 10.0], [1.0, 10.0]),
        Param::percent("influence", 60.0),
        number("detail", Unit::Percent, 50.0, [10.0, 100.0], [10.0, 100.0]),
        number(
            "evolution",
            Unit::None,
            0.0,
            [-360_000.0, 360_000.0],
            [0.0, 360.0],
        ),
        number("cycle", Unit::None, 0.0, [0.0, 100.0], [0.0, 30.0]),
        number("seed", Unit::None, 0.0, [0.0, 100_000.0], [0.0, 1000.0]),
        Param::percent("amount", 100.0),
    ],
    shader: include_str!("shaders/fractal_noise.wgsl"),
    covers: same,
    reads: same,
    passes: |v: &Values, _: &Picture| {
        if v.number("amount") <= 0.0 {
            return Vec::new();
        }
        vec![Pass {
            work: 4.0 * v.number("complexity"),
            ..Pass::new("fs_fractal_noise")
        }]
    },
};
