// SPDX-License-Identifier: GPL-3.0-only
//! Effects that show the picture somewhere else: turned over at a line, shifted around, many
//! times beside itself, or moved like a layer.

use crate::{
    Area, Category, Description, Param, ParamKind, Pass, Picture, Unit, Values, grown, same,
};

fn around(points: impl IntoIterator<Item = [f64; 2]>, and: Area) -> Area {
    points.into_iter().fold(and, |a, [x, y]| {
        [a[0].min(x), a[1].min(y), a[2].max(x), a[3].max(y)]
    })
}

fn corners([x0, y0, x1, y1]: Area) -> [[f64; 2]; 4] {
    [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
}

/// The corners of the layer, made so many times larger around its middle.
fn whole(v: &Values, by: [f64; 2]) -> [[f64; 2]; 4] {
    let [corner, across, down] = v.layer();
    let to = |x: f64, y: f64| {
        let (x, y) = (0.5 + (x - 0.5) * by[0], 0.5 + (y - 0.5) * by[1]);
        [0, 1].map(|i| corner[i] + across[i] * x + down[i] * y)
    };
    [to(0.0, 0.0), to(1.0, 0.0), to(1.0, 1.0), to(0.0, 1.0)]
}

/// The other side of the line through the centre. The angle is that of the side that is
/// covered: 0 shows the left half on the right.
fn mirrored(v: &Values, [x, y]: [f64; 2]) -> [f64; 2] {
    let ([cx, cy], [sx, sy]) = (v.pair("center"), v.scale());
    let (sin, cos) = v.number("angle").sin_cos();
    // In pixels of the layer, or a stretched one would not be turned over at a right angle.
    let (dx, dy) = ((x - cx) / sx, (y - cy) / sy);
    let far = 2.0 * (dx * cos + dy * sin);
    [cx + (dx - far * cos) * sx, cy + (dy - far * sin) * sy]
}

pub static MIRROR: Description = Description {
    id: "mirror",
    category: Category::Distort,
    params: &[
        Param::new("center", ParamKind::Point { default: [0.5; 2] }),
        Param::new("angle", ParamKind::Angle { default: 0.0 }),
    ],
    shader: include_str!("shaders/mirror.wgsl"),
    covers: same,
    reads: |v, area| {
        let other = corners(area).map(|p| mirrored(v, p));
        grown(around(other, area), [2.0; 2])
    },
    passes: |_, _: &Picture| vec![Pass::new("fs_mirror")],
};

/// What goes out at one edge comes in at the other.
pub static OFFSET: Description = Description {
    id: "offset",
    category: Category::Distort,
    params: &[
        Param::new("center", ParamKind::Point { default: [0.5; 2] }),
        Param::percent("original", 0.0),
    ],
    shader: concat!(
        include_str!("shaders/tiles.wgsl"),
        include_str!("shaders/offset.wgsl")
    ),
    covers: same,
    reads: |v, area| grown(around(whole(v, [1.0; 2]), area), [2.0; 2]),
    passes: |v, _: &Picture| {
        let [corner, across, down] = v.layer();
        let middle = [0, 1].map(|i| corner[i] + (across[i] + down[i]) / 2.0);
        let center = v.pair("center");
        let still = (0..2).all(|i| (center[i] - middle[i]).abs() < 1e-6);
        if still || v.number("original") >= 1.0 {
            return Vec::new();
        }
        vec![Pass {
            work: 4.0,
            ..Pass::new("fs_offset")
        }]
    },
};

const fn percent(id: &'static str, default: f64, range: [f64; 2], slider: [f64; 2]) -> Param {
    let unit = Unit::Percent;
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

const fn degrees(id: &'static str, range: [f64; 2], slider: [f64; 2]) -> Param {
    let unit = Unit::Degrees;
    Param::new(
        id,
        ParamKind::Number {
            default: 0.0,
            range,
            slider,
            unit,
        },
    )
}

const TURNS: [f64; 2] = [-360_000.0, 360_000.0];

/// The layer again and again, as far as the output is asked to reach.
pub static MOTION_TILE: Description = Description {
    id: "motion_tile",
    category: Category::Distort,
    params: &[
        Param::new("center", ParamKind::Point { default: [0.5; 2] }),
        percent("tile_width", 100.0, [1.0, 1000.0], [1.0, 200.0]),
        percent("tile_height", 100.0, [1.0, 1000.0], [1.0, 200.0]),
        percent("output_width", 100.0, [0.0, 3000.0], [0.0, 500.0]),
        percent("output_height", 100.0, [0.0, 3000.0], [0.0, 500.0]),
        Param::new("mirror", ParamKind::Switch { default: false }),
        degrees("phase", TURNS, [0.0, 360.0]),
        Param::new("rows", ParamKind::Switch { default: false }),
    ],
    shader: include_str!("shaders/motion_tile.wgsl"),
    covers: |v, _| {
        let out = whole(v, [v.number("output_width"), v.number("output_height")]);
        let [first, ..] = out;
        grown(
            around(out, [first[0], first[1], first[0], first[1]]),
            [1.0; 2],
        )
    },
    reads: |v, _| {
        let all = whole(v, [1.0; 2]);
        let [first, ..] = all;
        grown(
            around(all, [first[0], first[1], first[0], first[1]]),
            [2.0; 2],
        )
    },
    passes: |v, _: &Picture| {
        let [_, across, down] = v.layer();
        let size = [across[0].hypot(across[1]), down[0].hypot(down[1])];
        // How many pixels of the layer come to one of the picture, each way. A few places in
        // each stand for all of them.
        let n = ["tile_width", "tile_height"].map(|id| (1.0 / v.number(id)).ceil().clamp(1.0, 5.0));
        vec![Pass {
            numbers: [n[0] as f32, n[1] as f32, size[0] as f32, size[1] as f32],
            work: n[0] * n[1],
            ..Pass::new("fs_motion_tile")
        }]
    },
};

type Rows = [f64; 4];

fn times([a, b, c, d]: Rows, [e, f, g, h]: Rows) -> Rows {
    [a * e + b * g, a * f + b * h, c * e + d * g, c * f + d * h]
}

fn back([a, b, c, d]: Rows) -> Option<Rows> {
    let whole = a * d - b * c;
    let there = whole.abs() > 1e-9 && whole.is_finite();
    there.then(|| [d / whole, -b / whole, -c / whole, a / whole])
}

fn to([a, b, c, d]: Rows, [x, y]: [f64; 2]) -> [f64; 2] {
    [a * x + b * y, c * x + d * y]
}

/// What the effect does to lengths, in the picture: scaled, then slanted, then turned, all of it
/// as the layer lies there.
fn moved(v: &Values) -> Rows {
    let height = v.number("scale");
    let width = if v.is_on("uniform") {
        height
    } else {
        v.number("scale_width")
    };
    let turn = |by: f64| {
        let (sin, cos) = by.sin_cos();
        [cos, -sin, sin, cos]
    };
    let axis = v.number("skew_axis");
    let slant = [1.0, -v.number("skew").tan(), 0.0, 1.0];
    let slant = times(turn(axis), times(slant, turn(-axis)));
    let own = times(
        turn(v.number("rotation")),
        times(slant, [width, 0.0, 0.0, height]),
    );
    let there = v.turned();
    match back(there) {
        Some(from) => times(there, times(own, from)),
        None => [0.0; 4],
    }
}

/// The transform of a layer once more, in between its other effects.
pub static TRANSFORM: Description = Description {
    id: "transform",
    category: Category::Distort,
    params: &[
        Param::new("anchor", ParamKind::Point { default: [0.5; 2] }),
        Param::new("position", ParamKind::Point { default: [0.5; 2] }),
        Param::new("uniform", ParamKind::Switch { default: true }),
        percent("scale", 100.0, [-10_000.0, 10_000.0], [0.0, 200.0]),
        percent("scale_width", 100.0, [-10_000.0, 10_000.0], [0.0, 200.0]),
        degrees("skew", [-85.0, 85.0], [-70.0, 70.0]),
        degrees("skew_axis", TURNS, [-180.0, 180.0]),
        degrees("rotation", TURNS, [-180.0, 180.0]),
        Param::percent("opacity", 100.0),
    ],
    shader: include_str!("shaders/transform.wgsl"),
    covers: |v, area| {
        let (m, a, p) = (moved(v), v.pair("anchor"), v.pair("position"));
        let all = corners(area).map(|c| {
            let [x, y] = to(m, [c[0] - a[0], c[1] - a[1]]);
            [p[0] + x, p[1] + y]
        });
        let [first, ..] = all;
        grown(
            around(all, [first[0], first[1], first[0], first[1]]),
            [1.0; 2],
        )
    },
    reads: |v, area| {
        let (a, p) = (v.pair("anchor"), v.pair("position"));
        let Some(m) = back(moved(v)) else {
            return [a[0], a[1], a[0], a[1]];
        };
        let all = corners(area).map(|c| {
            let [x, y] = to(m, [c[0] - p[0], c[1] - p[1]]);
            [a[0] + x, a[1] + y]
        });
        let [first, ..] = all;
        // A pixel that is made smaller stands for more of them.
        let wide = [0, 1].map(|i| 2.0 + m[2 * i].abs() + m[2 * i + 1].abs());
        grown(around(all, [first[0], first[1], first[0], first[1]]), wide)
    },
    passes: |v, _: &Picture| {
        let Some(m) = back(moved(v)) else {
            return vec![Pass::new("fs_nothing")];
        };
        let (a, p) = (v.pair("anchor"), v.pair("position"));
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        let same = near(m[0], 1.0) && near(m[1], 0.0) && near(m[2], 0.0) && near(m[3], 1.0);
        if same && a == p && v.number("opacity") >= 1.0 {
            return Vec::new();
        }
        vec![Pass {
            numbers: m.map(|v| v as f32),
            work: 4.0,
            ..Pass::new("fs_transform")
        }]
    },
};
