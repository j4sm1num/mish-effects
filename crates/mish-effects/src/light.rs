// SPDX-License-Identifier: GPL-3.0-only
//! Glow and shadow.

use crate::{Area, Category, Description, Input, Param, ParamKind, Pass, Unit, Values, blur};

const fn length(id: &'static str, default: f64, slider: f64) -> Param {
    Param::new(
        id,
        ParamKind::Number {
            default,
            range: [0.0, 2000.0],
            slider: [0.0, slider],
            unit: Unit::Pixels,
        },
    )
}

fn join(a: Area, b: Area) -> Area {
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

pub static GLOW: Description = Description {
    id: "glow",
    category: Category::Stylize,
    params: &[
        Param::percent("threshold", 60.0),
        length("radius", 40.0, 200.0),
        Param::new(
            "intensity",
            ParamKind::Number {
                default: 100.0,
                range: [0.0, 1000.0],
                slider: [0.0, 300.0],
                unit: Unit::Percent,
            },
        ),
        Param::new(
            "colors",
            ParamKind::Menu {
                default: 0,
                items: &["own", "chosen"],
            },
        ),
        Param::new(
            "color",
            ParamKind::Color {
                default: [1.0, 0.72, 0.3, 1.0],
            },
        ),
        Param::new(
            "mode",
            ParamKind::Menu {
                default: 0,
                items: &["add", "screen"],
            },
        ),
        Param::new("only", ParamKind::Switch { default: false }),
    ],
    shader: include_str!("shaders/glow.wgsl"),
    covers: |v, a| blur::around(a, v.pair("radius")),
    reads: |v, a| blur::around(a, v.pair("radius")),
    passes: |v, _| {
        if v.number("intensity") == 0.0 && !v.is_on("only") {
            return Vec::new();
        }
        let mut all = vec![Pass::new("fs_bright")];
        let (blur, light) = blur::passes(Input::Pass(0), 1, v.pair("radius"));
        all.extend(blur);
        all.push(Pass {
            inputs: vec![Input::Source, light],
            work: 4.0,
            ..Pass::new("fs_glow")
        });
        all
    },
};

/// Where the shadow of a point falls.
fn offset(v: &Values) -> [f64; 2] {
    let ([x, y], turn) = (v.pair("distance"), v.number("direction"));
    [x * turn.sin(), -y * turn.cos()]
}

fn moved(a: Area, [x, y]: [f64; 2]) -> Area {
    [a[0] + x, a[1] + y, a[2] + x, a[3] + y]
}

pub static DROP_SHADOW: Description = Description {
    id: "drop_shadow",
    category: Category::Stylize,
    params: &[
        Param::new(
            "color",
            ParamKind::Color {
                default: [0.0, 0.0, 0.0, 1.0],
            },
        ),
        Param::percent("opacity", 50.0),
        // Clockwise from above, where it falls.
        Param::new("direction", ParamKind::Angle { default: 135.0 }),
        length("distance", 12.0, 200.0),
        length("softness", 18.0, 200.0),
        Param::new("only", ParamKind::Switch { default: false }),
    ],
    shader: include_str!("shaders/drop_shadow.wgsl"),
    covers: |v, a| join(a, moved(blur::around(a, v.pair("softness")), offset(v))),
    reads: |v, a| {
        let back = offset(v).map(|n| -n);
        join(a, blur::around(moved(a, back), v.pair("softness")))
    },
    passes: |v, _| {
        if v.number("opacity") == 0.0 && !v.is_on("only") {
            return Vec::new();
        }
        let (mut all, soft) = blur::passes(Input::Source, 0, v.pair("softness"));
        let [x, y] = offset(v).map(|n| n as f32);
        all.push(Pass {
            inputs: vec![Input::Source, soft],
            numbers: [x, y, 0.0, 0.0],
            work: 4.0,
            ..Pass::new("fs_shadow")
        });
        all
    },
};
