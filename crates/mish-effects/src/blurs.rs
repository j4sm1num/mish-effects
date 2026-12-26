// SPDX-License-Identifier: GPL-3.0-only
//! Blurs of several kinds, and sharpening.
//!
//! A pass reads a pixel at most about a hundred times, so a long blur is made of two: the
//! first one brings together what lies between the steps of the second.

use crate::{
    Area, Category, Description, INPUTS, Input, PLACE, Param, ParamKind, Pass, Picture, Unit,
    Values,
};
use crate::{blur, grown, same};

const fn length(id: &'static str, default: f64, most: f64, slider: f64) -> Param {
    Param::new(
        id,
        ParamKind::Number {
            default,
            range: [0.0, most],
            slider: [0.0, slider],
            unit: Unit::Pixels,
        },
    )
}

/// How far a Gaussian blur goes across and down.
fn spread(v: &Values) -> [f64; 2] {
    let [x, y] = v.pair("radius");
    match v.choice("directions") {
        1 => [x, 0.0],
        2 => [0.0, y],
        _ => [x, y],
    }
}

pub static GAUSSIAN: Description = Description {
    id: "gaussian_blur",
    category: Category::Blur,
    params: &[
        length("radius", 20.0, 2000.0, 200.0),
        Param::new(
            "directions",
            ParamKind::Menu {
                default: 0,
                items: &["both", "across", "down"],
            },
        ),
        // The colours are blurred and the outline stays.
        Param::new("keep_shape", ParamKind::Switch { default: false }),
    ],
    shader: include_str!("shaders/gaussian_blur.wgsl"),
    covers: |v, a| {
        if v.is_on("keep_shape") {
            a
        } else {
            blur::around(a, spread(v))
        }
    },
    reads: |v, a| blur::around(a, spread(v)),
    passes: |v, _| {
        let (mut all, soft) = blur::passes(Input::Source, 0, spread(v));
        let small = all.last().map(|p| p.shrink);
        if small.is_some_and(|s| s > 1 || v.is_on("keep_shape")) {
            all.push(Pass {
                inputs: vec![Input::Source, soft],
                work: 4.0,
                ..Pass::new("fs_gaussian")
            });
        }
        all
    },
};

/// How many times a picture is blurred for [`MAP`] at most, and how much farther each time. The
/// closer together they are, the less what is mixed of two differs from a blur of its own.
const LEVELS: i32 = 18;
const STEP: f64 = std::f64::consts::SQRT_2;
/// Up to so many pixels each place is blurred by itself, by its own radius.
const NEAR: f64 = 6.0;

/// How far a blur by a map goes beyond [`NEAR`], as parts of its radius, the nearest one first.
fn levels(radius: [f64; 2]) -> Vec<f64> {
    let far = radius[0].max(radius[1]);
    let all = (0..LEVELS).map(|i| STEP.powi(-i));
    let mut all: Vec<f64> = all.take_while(|t| t * far >= NEAR).collect();
    all.reverse();
    all
}

/// Each place is blurred as far as it is bright, in this layer or in another one. A small blur is
/// worked out for each place. For larger ones the picture is blurred by radii that grow step by
/// step, and every place gets a mix of the two around its own: as much of each as makes it spread
/// as far as one bell of that radius does.
pub static MAP: Description = Description {
    id: "map_blur",
    category: Category::Blur,
    params: &[
        length("radius", 40.0, 2000.0, 200.0),
        Param::new("map", ParamKind::Layer),
        PLACE,
        Param::new("invert", ParamKind::Switch { default: false }),
    ],
    shader: include_str!("shaders/map_blur.wgsl"),
    covers: |v, a| blur::around(a, v.pair("radius")),
    reads: |v, a| blur::around(a, v.pair("radius")),
    passes: |v, _| {
        let radius = v.pair("radius");
        if radius.iter().all(|r| *r <= 0.0) {
            return Vec::new();
        }
        let (by, entry) = match v.other() {
            Some(_) => (Input::Layer, "fs_map_blur_by"),
            None => (Input::Source, "fs_map_blur"),
        };
        let levels = levels(radius);
        // Up to here a place is blurred by itself. If the largest radius is more than all the
        // steps go down from, the first of them is as good.
        let mut done = levels.first().map_or(1.0, |t| t / STEP);
        let direct = done * radius[0].max(radius[1]) < NEAR;
        if !direct {
            done = 0.0;
        }
        let mut now = Input::Source;
        let mut all = blur::Several::default();
        let mut chunks: Vec<&[f64]> = levels.chunks(INPUTS - 2).collect();
        if chunks.is_empty() {
            chunks.push(&[]);
        }
        for some in chunks {
            let by_itself = direct && now == Input::Source;
            let mut inputs = vec![by, now];
            inputs.extend(some.iter().map(|t| all.blurred(radius.map(|r| r * t))));
            all.passes.push(Pass {
                inputs,
                numbers: [
                    done as f32,
                    some.first().copied().unwrap_or(1.0) as f32,
                    some.len() as f32,
                    f32::from(u8::from(by_itself)),
                ],
                work: 40.0,
                ..Pass::new(entry)
            });
            now = Input::Pass(all.passes.len() - 1);
            done = some.last().copied().unwrap_or(1.0);
        }
        all.passes
    },
};

/// Half of the way that a point is smeared over.
fn half(v: &Values) -> [f64; 2] {
    let ([x, y], turn) = (v.pair("length"), v.number("direction"));
    [x * turn.sin(), -y * turn.cos()]
}

pub static DIRECTIONAL: Description = Description {
    id: "directional_blur",
    category: Category::Blur,
    params: &[
        // Clockwise from above.
        Param::new("direction", ParamKind::Angle { default: 90.0 }),
        // To either side.
        length("length", 40.0, 2000.0, 200.0),
    ],
    shader: include_str!("shaders/directional_blur.wgsl"),
    covers: |v, a| grown(a, half(v).map(|n| n.abs() * 1.02 + 2.0)),
    reads: |v, a| grown(a, half(v).map(|n| n.abs() * 1.02 + 2.0)),
    passes: |v, _| {
        let [x, y] = half(v);
        let long = x.hypot(y);
        if long <= 0.0 {
            return Vec::new();
        }
        blur::line([x / long, y / long], long)
    },
};

/// The corners of an area as seen from a place, in pixels of the layer: there a circle is one.
fn farthest(a: Area, from: [f64; 2], scale: [f64; 2]) -> f64 {
    let side = |i: usize| (a[i] - from[i]).abs().max((a[i + 2] - from[i]).abs()) / scale[i];
    side(0).hypot(side(1))
}

/// In how many steps two passes go over `long` pixels, and how many each of them makes.
fn steps(long: f64) -> [f64; 2] {
    let all = long.clamp(1.0, 4096.0).ceil();
    if all <= 64.0 {
        return [1.0, all];
    }
    let first = all.sqrt().ceil();
    [first, (all / first).ceil()]
}

/// Passes over a way of this length in what the shader counts, a turn or a growth.
fn around(entry: &'static str, way: f64, long: f64) -> Vec<Pass> {
    let [first, second] = steps(long);
    let pass = |input, way: f64, n: f64| Pass {
        inputs: vec![input],
        numbers: [way as f32, n as f32, 0.0, 0.0],
        work: n + 1.0,
        ..Pass::new(entry)
    };
    if first <= 1.0 {
        return vec![pass(Input::Source, way, second)];
    }
    vec![
        pass(Input::Source, way / second, first),
        pass(Input::Pass(0), way, second),
    ]
}

fn whole(p: &Picture) -> Area {
    [0.0, 0.0, f64::from(p.size[0]), f64::from(p.size[1])]
}

/// Where the points of an area get to when it is turned by half the angle to either side.
fn turned(v: &Values, a: Area) -> Area {
    let (from, scale) = (v.pair("center"), v.scale());
    let far = farthest(a, from, scale);
    let way = far * (v.number("angle") / 2.0).min(2.0);
    let near = grown(a, scale.map(|s| way * s + 2.0));
    let round = scale.map(|s| far * s + 2.0);
    [
        near[0].max(from[0] - round[0]),
        near[1].max(from[1] - round[1]),
        near[2].min(from[0] + round[0]),
        near[3].min(from[1] + round[1]),
    ]
}

pub static SPIN: Description = Description {
    id: "spin_blur",
    category: Category::Blur,
    params: &[
        Param::new("center", ParamKind::Point { default: [0.5; 2] }),
        Param::new(
            "angle",
            ParamKind::Number {
                default: 15.0,
                range: [0.0, 359.0],
                slider: [0.0, 90.0],
                unit: Unit::Degrees,
            },
        ),
    ],
    shader: include_str!("shaders/spin_blur.wgsl"),
    covers: turned,
    reads: turned,
    passes: |v, p| {
        let angle = v.number("angle");
        if angle <= 0.0 {
            return Vec::new();
        }
        let scale = v.scale();
        let far = farthest(whole(p), v.pair("center"), scale) * scale[0].max(scale[1]);
        around("fs_spin", angle, far * angle)
    },
};

/// Where the points of an area get to when it grows and shrinks around the centre.
fn zoomed(v: &Values, a: Area) -> Area {
    let from = v.pair("center");
    let by = (v.number("amount") / 2.0).exp();
    let to = |i: usize, k: f64| from[i % 2] + (a[i] - from[i % 2]) * k;
    [
        to(0, by).min(to(0, 1.0 / by)) - 2.0,
        to(1, by).min(to(1, 1.0 / by)) - 2.0,
        to(2, by).max(to(2, 1.0 / by)) + 2.0,
        to(3, by).max(to(3, 1.0 / by)) + 2.0,
    ]
}

pub static ZOOM: Description = Description {
    id: "zoom_blur",
    category: Category::Blur,
    params: &[
        Param::new("center", ParamKind::Point { default: [0.5; 2] }),
        // The way of a point in parts of its distance.
        Param::new(
            "amount",
            ParamKind::Number {
                default: 20.0,
                range: [0.0, 200.0],
                slider: [0.0, 100.0],
                unit: Unit::Percent,
            },
        ),
    ],
    shader: include_str!("shaders/zoom_blur.wgsl"),
    covers: zoomed,
    reads: zoomed,
    passes: |v, p| {
        let amount = v.number("amount");
        if amount <= 0.0 {
            return Vec::new();
        }
        let far = farthest(whole(p), v.pair("center"), [1.0; 2]);
        around("fs_zoom", amount, far * amount)
    },
};

/// How many places the shader of the lens looks at in one pass, the same number there.
const GATHER: usize = 96;
/// The radius in pixels of the picture that is gathered from. A larger one makes it smaller.
const SMOOTH: f64 = 10.0;
/// More are not looked at each way, then there are gaps.
const MOST: f64 = 31.0;

/// How a lens is gathered.
struct Lens {
    shrink: u32,
    /// Places to each side of the middle, and pixels between them.
    side: usize,
    gap: f64,
    /// Of all places together.
    weight: f64,
}

/// How much of a place at `at` lies in the opening, whose radius is `r` pixels across and
/// down. The shader has the same.
fn opening(v: &Values, r: [f64; 2], at: [f64; 2]) -> f64 {
    let q = [at[0] / r[0], at[1] / r[1]];
    let far = q[0].hypot(q[1]);
    let sides = f64::from(v.choice("shape")) + 2.0;
    // The edge in this direction, and how much of a step towards it goes straight at it.
    let (mut edge, mut straight) = (1.0, 1.0);
    if sides > 2.5 && far > 0.0 {
        let part = std::f64::consts::TAU / sides;
        let turn = q[0].atan2(-q[1]) - v.number("rotation");
        let turn = turn - part * (turn / part).floor() - part / 2.0;
        let round = v.number("roundness");
        edge = (part / 2.0).cos() / turn.cos();
        edge += (1.0 - edge) * round;
        straight = turn.cos() + (1.0 - turn.cos()) * round;
    }
    ((edge - far) * straight * r[0].min(r[1]) + 0.5).clamp(0.0, 1.0)
}

fn lens(v: &Values) -> Lens {
    let r = v.pair("radius");
    let long = r[0].max(r[1]);
    let fits = [1, 2, 4, 8, 16]
        .into_iter()
        .find(|s| long <= SMOOTH * f64::from(*s));
    let shrink = fits.unwrap_or(16);
    let small = r.map(|n| (n / f64::from(shrink)).max(0.01));
    let long = small[0].max(small[1]);
    let gap = (long / MOST).max(1.0);
    let side = (long / gap + 0.5).ceil() as usize;
    let at = |i: usize| (i as f64 - side as f64) * gap;
    let places = (0..=2 * side).flat_map(|y| (0..=2 * side).map(move |x| [at(x), at(y)]));
    Lens {
        shrink,
        side,
        gap,
        weight: places.map(|p| opening(v, small, p)).sum(),
    }
}

fn lens_around(v: &Values, a: Area) -> Area {
    let l = lens(v);
    let more = (3.0 + l.gap) * f64::from(l.shrink);
    grown(a, v.pair("radius").map(|r| r + more))
}

/// What is out of focus: every point becomes a picture of the opening of the lens.
pub static LENS: Description = Description {
    id: "lens_blur",
    category: Category::Blur,
    params: &[
        length("radius", 20.0, 500.0, 100.0),
        Param::new(
            "shape",
            ParamKind::Menu {
                default: 0,
                items: &["circle", "three", "four", "five", "six", "seven", "eight"],
            },
        ),
        Param::new("rotation", ParamKind::Angle { default: 0.0 }),
        Param::percent("roundness", 0.0),
        // Light that a picture cannot hold: without it bright points drown.
        Param::new(
            "highlights",
            ParamKind::Number {
                default: 0.0,
                range: [0.0, 2000.0],
                slider: [0.0, 500.0],
                unit: Unit::Percent,
            },
        ),
        Param::percent("threshold", 85.0),
    ],
    shader: include_str!("shaders/lens_blur.wgsl"),
    covers: lens_around,
    reads: lens_around,
    passes: |v, _| {
        let r = v.pair("radius");
        if r[0].max(r[1]) <= 0.0 {
            return Vec::new();
        }
        let l = lens(v);
        let mut all = vec![Pass::new("fs_light")];
        let mut size = 2;
        while size <= l.shrink {
            all.push(Pass {
                inputs: vec![Input::Pass(all.len() - 1)],
                shrink: size,
                ..Pass::new("fs_half")
            });
            size *= 2;
        }
        let small = Input::Pass(all.len() - 1);
        let places = (2 * l.side + 1).pow(2);
        for first in (0..places).step_by(GATHER) {
            let (entry, inputs) = if first == 0 {
                ("fs_gather", vec![small])
            } else {
                ("fs_gather_more", vec![small, Input::Pass(all.len() - 1)])
            };
            all.push(Pass {
                inputs,
                shrink: l.shrink,
                numbers: [
                    first as f32,
                    l.side as f32,
                    l.gap as f32,
                    (1.0 / l.weight.max(1e-6)) as f32,
                ],
                work: 24.0,
                ..Pass::new(entry)
            });
        }
        all.push(Pass {
            inputs: vec![Input::Pass(all.len() - 1)],
            work: 4.0,
            ..Pass::new("fs_shown")
        });
        all
    },
};

/// More of what a blur would take away.
pub static SHARPEN: Description = Description {
    id: "sharpen",
    category: Category::Blur,
    params: &[
        Param::new(
            "amount",
            ParamKind::Number {
                default: 100.0,
                range: [0.0, 1000.0],
                slider: [0.0, 300.0],
                unit: Unit::Percent,
            },
        ),
        length("radius", 3.0, 500.0, 50.0),
        // Smaller differences are left as they are: noise.
        Param::percent("threshold", 0.0),
    ],
    shader: include_str!("shaders/sharpen.wgsl"),
    covers: same,
    reads: |v, a| blur::around(a, v.pair("radius")),
    passes: |v, _| {
        let (mut all, soft) = blur::passes(Input::Source, 0, v.pair("radius"));
        if v.number("amount") == 0.0 || all.is_empty() {
            return Vec::new();
        }
        all.push(Pass {
            inputs: vec![Input::Source, soft],
            work: 4.0,
            ..Pass::new("fs_sharpen")
        });
        all
    },
};

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::value::Value;

    fn with(d: &'static Description, own: &[(&str, Value)]) -> Values {
        let get = |id: &str| own.iter().find(|(n, _)| *n == id).map(|(_, v)| v.clone());
        Values::new(d, [200.0, 100.0], get, |c| c)
    }

    #[test]
    fn no_pass_is_too_long_for_a_graphics_card() {
        let huge = Picture {
            size: [16384, 16384],
            scale: [1.0; 2],
        };
        for d in [&DIRECTIONAL, &GAUSSIAN, &LENS, &SHARPEN, &SPIN, &ZOOM] {
            let most = |p: &Param| match p.kind {
                ParamKind::Number { range, .. } => (p.id, Value::Scalar(range[1])),
                _ => (p.id, p.default_value([200.0, 100.0])),
            };
            let v = with(d, &d.params.iter().map(most).collect::<Vec<_>>());
            let passes = (d.passes)(&v, &huge);
            assert!(!passes.is_empty(), "{}", d.id);
            // The bell of blur.rs keeps to it by itself.
            for p in passes.iter().filter(|p| p.entry != "fs_bell") {
                assert!(p.work <= 100.0, "{}: {p:?}", d.id);
            }
            assert!(passes.len() < 64, "{}: {} passes", d.id, passes.len());
        }
    }

    /// Drawn thousands of times larger, or wider than high, lengths are as many times longer in
    /// the picture, and still no pass reads a pixel more than about a hundred times.
    #[test]
    fn no_pass_is_too_long_on_a_layer_of_any_size() {
        let picture = Picture {
            size: [2048, 2048],
            scale: [1.0; 2],
        };
        for d in crate::ALL.iter().filter(|d| d.id != "layer_control") {
            for part in [0.02, 1.0] {
                let most = |p: &Param| match p.kind {
                    ParamKind::Number { range, .. } => (p.id, Value::Scalar(range[1] * part)),
                    _ => (p.id, p.default_value([200.0, 100.0])),
                };
                let v = with(d, &d.params.iter().map(most).collect::<Vec<_>>());
                for [x, y] in [
                    [50.0, 50.0],
                    [1e4, 1.0],
                    [1.0, 1e6],
                    [1e-6, 300.0],
                    [1e9, 1e9],
                ] {
                    let v = v.in_picture([x, 0.0, 0.0, 0.0, y, 0.0]);
                    let passes = (d.passes)(&v, &picture);
                    let what = format!("{} {part} at {x} by {y}", d.id);
                    for p in &passes {
                        assert!(
                            p.work <= 200.0 && p.numbers.iter().all(|n| n.is_finite()),
                            "{what}: {p:?}"
                        );
                    }
                    let all: f64 = passes
                        .iter()
                        .map(|p| p.work / f64::from(p.shrink.pow(2)))
                        .sum();
                    assert!(
                        passes.len() < 160 && all < 8000.0,
                        "{what}: {} passes, {all}",
                        passes.len()
                    );
                }
            }
        }
    }

    #[test]
    fn an_opening_has_its_corners_where_it_is_turned_to() {
        let six = [("shape", Value::Enum(4)), ("radius", Value::Scalar(8.0))];
        let v = with(&LENS, &six);
        let r = v.pair("radius");
        // A corner is above, a side to the right.
        let near = 0.5 + 0.1 * (std::f64::consts::PI / 6.0).cos();
        assert!((opening(&v, r, [0.0, -7.9]) - near).abs() < 1e-9);
        assert_eq!(opening(&v, r, [7.9, 0.0]), 0.0);
        assert_eq!(opening(&v, r, [0.0, 0.0]), 1.0);
        let l = lens(&v);
        let area = 1.5 * 3f64.sqrt() * 64.0;
        assert!((l.weight / area - 1.0).abs() < 0.03, "{}", l.weight);
        // Wholly round, all of them are the same.
        let round = [
            six[0].clone(),
            six[1].clone(),
            ("roundness", Value::Scalar(100.0)),
        ];
        let l = lens(&with(&LENS, &round));
        let area = std::f64::consts::PI * 64.0;
        assert!((l.weight / area - 1.0).abs() < 0.03, "{}", l.weight);
    }

    #[test]
    fn a_turn_stays_in_its_circle() {
        let v = with(&SPIN, &[("angle", Value::Scalar(359.0))]);
        // The middle of a layer of 200 by 100, and all of the layer.
        let to = turned(&v, [0.0, 0.0, 200.0, 100.0]);
        let r = 100f64.hypot(50.0) + 2.0;
        for (got, want) in to.iter().zip([100.0 - r, 50.0 - r, 100.0 + r, 50.0 + r]) {
            assert!((got - want).abs() < 1e-6, "{to:?}");
        }
        let v = with(&SPIN, &[("angle", Value::Scalar(1.0))]);
        let to = turned(&v, [0.0, 0.0, 200.0, 100.0]);
        assert!(to[0] > -4.0 && to[3] < 104.0, "{to:?}");
    }
}
