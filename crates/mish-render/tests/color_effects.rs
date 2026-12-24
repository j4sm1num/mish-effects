// SPDX-License-Identifier: GPL-3.0-only
//! Effects on colours against their formulas, worked out here a second time, in projects that
//! keep what a screen gets and in those that count light.

mod common;

use common::{B, at, close, render_with};
use mish_color::{ColorEngine as _, Conversion, Ocio, linear_to_srgb, srgb_to_linear};
use mish_core::effect::{Effect, FILE};
use mish_core::project::BitDepth;
use mish_core::property::{PropGroup, Property};
use mish_core::value::BezierPath;
use mish_core::{Command, LayerRef, Value};
use mish_render::{Engine, RenderSettings};
use std::path::PathBuf;

type Rgb = [f64; 3];

fn add(b: &mut B, at: LayerRef, kind: &str, values: &[(&str, Value)]) {
    let id = b.p().peek_id();
    let mut props = PropGroup::default();
    for (name, v) in values {
        props.insert(&[(*name).to_owned()], Property::new(v.clone()));
    }
    let effect = Effect::new(id, kind);
    b.ap(Command::AddEffect {
        at,
        index: 0,
        effect,
        props,
    });
}

const COLORS: [[f64; 4]; 8] = [
    [0.2, 0.6, 0.9, 1.0],
    [0.9, 0.3, 0.1, 0.5],
    [0.05, 0.04, 0.02, 1.0],
    [1.0, 1.0, 1.0, 0.25],
    [0.0, 0.0, 0.0, 1.0],
    [0.5, 0.5, 0.5, 0.8],
    [0.3, 0.8, 0.35, 1.0],
    [0.7, 0.1, 0.8, 1.0],
];

/// The effect on every colour, in both kinds of projects. `want` gets and gives colours as a
/// screen has them.
fn check(kind: &str, values: &[(&str, Value)], want: impl Fn([f64; 4]) -> [f64; 4]) {
    let Some(mut e) = common::engine() else {
        return;
    };
    for linear in [false, true] {
        for color in COLORS {
            let got = one(&mut e, linear, color, kind, values);
            let [r, g, b, a] = want(color);
            let mut rgb = [r, g, b];
            if linear {
                rgb = rgb.map(srgb_to_linear);
            }
            let [r, g, b] = rgb.map(|v| (v * a) as f32);
            let want = [r, g, b, a as f32];
            assert!(
                close(got, want, 2e-3),
                "{kind}, linear {linear}, {color:?}: {got:?}, not {want:?}"
            );
        }
    }
}

fn one(
    e: &mut Engine,
    linear: bool,
    color: [f64; 4],
    kind: &str,
    values: &[(&str, Value)],
) -> [f32; 4] {
    let mut b = B::new();
    b.depth(BitDepth::ThirtyTwo, linear, None);
    let c = b.comp(8, 8, [0.0; 3]);
    let l = b.solid(c, color, 8, 8, [0.0, 0.0]);
    add(&mut b, l, kind, values);
    let see = RenderSettings {
        transparent: true,
        ..RenderSettings::default()
    };
    let (w, px) = render_with(e, b.p(), c, 0, &see);
    at(&px, w, 4, 4)
}

fn n(v: f64) -> Value {
    Value::Scalar(v)
}

fn rgb(of: impl Fn(Rgb) -> Rgb) -> impl Fn([f64; 4]) -> [f64; 4] {
    move |[r, g, b, a]| {
        let [r, g, b] = of([r, g, b]);
        [r, g, b, a]
    }
}

fn light(c: Rgb) -> f64 {
    0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]
}

fn power(v: f64, e: f64) -> f64 {
    v.abs().powf(e).copysign(v)
}

fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

#[test]
fn exposure_counts_light() {
    let values = [("stops", n(1.0)), ("offset", n(0.01)), ("gamma", n(1.25))];
    let one = |v| linear_to_srgb(power(srgb_to_linear(v) * 2.0 + 0.01, 0.8));
    check("exposure", &values, rgb(|c| c.map(one)));
}

#[test]
fn levels_spread_what_is_between() {
    let values = [
        ("black", n(10.0)),
        ("white", n(80.0)),
        ("gamma", n(2.0)),
        ("out_black", n(5.0)),
        ("out_white", n(90.0)),
    ];
    let one = |v: f64| 0.05 + ((v - 0.1) / 0.7).max(0.0).sqrt() * 0.85;
    check("levels", &values, rgb(|c| c.map(one)));
    let mut green = values.to_vec();
    green.push(("channel", Value::Enum(2)));
    check("levels", &green, rgb(|c| [c[0], one(c[1]), c[2]]));
    let alpha = [("channel", Value::Enum(4)), ("out_white", n(50.0))];
    check("levels", &alpha, |[r, g, b, a]| [r, g, b, a / 2.0]);
    // Both at one place, and the wrong way round.
    let hard = [
        ("black", n(50.0)),
        ("white", n(50.0)),
        ("clip_white", Value::Enum(1)),
    ];
    let step = |v: f64| f64::from(u8::from(v > 0.5));
    check("levels", &hard, rgb(|c| c.map(step)));
    let turned = [("black", n(100.0)), ("white", n(0.0))];
    check("levels", &turned, rgb(|c| c.map(|v| 1.0 - v)));
}

fn curve(points: &[[f64; 2]]) -> Value {
    Value::Path(BezierPath {
        vertices: points.to_vec(),
        in_tangents: vec![[0.0; 2]; points.len()],
        out_tangents: vec![[0.0; 2]; points.len()],
        ..BezierPath::default()
    })
}

#[test]
fn curves_are_the_lines_through_their_points() {
    let all = [[0.0, 0.05], [0.25, 0.1], [0.6, 0.85], [1.0, 0.9]];
    let red = [[0.0, 1.0], [1.0, 0.0]];
    let values = [
        ("all", curve(&all)),
        ("red", curve(&red)),
        ("alpha", curve(&[[0.0, 0.0], [1.0, 0.5]])),
    ];
    let d = mish_effects::find("curves").expect("built in");
    let get = |id: &str| {
        values
            .iter()
            .find(|(n, _)| *n == id)
            .map(|(_, v)| v.clone())
    };
    let v = mish_effects::Values::new(d, [8.0; 2], get, |c| c);
    check("curves", &values, |[r, g, b, a]| {
        let [r, g, b] = [1.0 - r, g, b].map(|x| v.along("all", x));
        [r, g, b, a / 2.0]
    });
    // At its points it has their values, by hand.
    for [x, y] in all {
        assert!((v.along("all", x) - y).abs() < 1e-12);
    }
}

/// Hue, saturation and lightness the long way round, by the sector of the hue.
fn turned(c: Rgb, by: f64, stronger: f64, lighter: f64) -> Rgb {
    let (high, low) = (
        c.into_iter().fold(0.0, f64::max),
        c.into_iter().fold(1.0, f64::min),
    );
    let (span, middle) = (high - low, (high + low) / 2.0);
    let mut h = if span == 0.0 {
        0.0
    } else if high == c[0] {
        60.0 * (c[1] - c[2]) / span
    } else if high == c[1] {
        120.0 + 60.0 * (c[2] - c[0]) / span
    } else {
        240.0 + 60.0 * (c[0] - c[1]) / span
    };
    h = (h + by).rem_euclid(360.0);
    let span = span * (1.0 + stronger);
    let (low, x) = (
        middle - span / 2.0,
        span * (1.0 - (h / 60.0 % 2.0 - 1.0).abs()),
    );
    let own = match (h / 60.0) as u32 {
        0 => [span, x, 0.0],
        1 => [x, span, 0.0],
        2 => [0.0, span, x],
        3 => [0.0, x, span],
        4 => [x, 0.0, span],
        _ => [span, 0.0, x],
    };
    own.map(|v| {
        let v = low + v;
        if lighter > 0.0 {
            v + (1.0 - v).max(0.0) * lighter
        } else {
            v * (1.0 + lighter)
        }
    })
}

#[test]
fn hues_turn_and_colours_get_stronger() {
    for (hue, strong, lighter) in [
        (75.0, 0.0, 0.0),
        (-200.0, -40.0, 0.0),
        (0.0, 30.0, 25.0),
        (400.0, -100.0, -50.0),
    ] {
        let values = [
            ("hue", n(hue)),
            ("saturation", n(strong)),
            ("lightness", n(lighter)),
        ];
        let want = |c| turned(c, hue, strong / 100.0, lighter / 100.0);
        check("hue_saturation", &values, rgb(want));
    }
    // Only the greens: one of the colours is wholly green, the others have nothing of it.
    let greens = [("range", Value::Enum(3)), ("hue", n(90.0))];
    let want = |c: Rgb| {
        if c == [0.3, 0.8, 0.35] {
            turned(c, 90.0, 0.0, 0.0)
        } else {
            c
        }
    };
    check("hue_saturation", &greens, rgb(want));
    // One hue for all.
    let one = [
        ("colorize", Value::Enum(1)),
        ("hue", n(210.0)),
        ("saturation", n(0.0)),
    ];
    let want = |c: Rgb| {
        let middle = (c[0].max(c[1]).max(c[2]) + c[0].min(c[1]).min(c[2])) / 2.0;
        let half = (1.0 - (2.0 * middle - 1.0).abs()) / 4.0;
        [middle - half, middle, middle + half]
    };
    check("hue_saturation", &one, rgb(want));
}

#[test]
fn color_balance_shifts_by_lightness() {
    let values = [
        ("shadow_blue", n(40.0)),
        ("middle_red", n(-30.0)),
        ("light_red", n(50.0)),
        ("light_green", n(20.0)),
    ];
    for keep in [0, 1] {
        let mut values = values.to_vec();
        values.push(("keep_light", Value::Enum(keep)));
        check(
            "color_balance",
            &values,
            rgb(|c| {
                let l = light(c);
                let (dark, bright) = ((1.0 - l).powi(2), l * l);
                let middle = 2.0 * l * (1.0 - l);
                let by = [-0.15 * middle + 0.25 * bright, 0.1 * bright, 0.2 * dark];
                let back = if keep == 1 { light(by) } else { 0.0 };
                [0, 1, 2].map(|i| c[i] + by[i] - back)
            }),
        );
    }
}

#[test]
fn a_photo_filter_lets_a_part_of_the_light_through() {
    let glass = [0.9, 0.5, 0.1];
    let color = Value::Color([glass[0], glass[1], glass[2], 1.0]);
    for keep in [0, 1] {
        let values = [
            ("color", color.clone()),
            ("density", n(60.0)),
            ("keep_light", Value::Enum(keep)),
        ];
        check(
            "photo_filter",
            &values,
            rgb(|c| {
                let v = c.map(srgb_to_linear);
                let through = [0, 1, 2].map(|i| v[i] * srgb_to_linear(glass[i]));
                let mut out = mix(v, through, 0.6);
                if keep == 1 && light(out) > 0.0 {
                    let k = light(v) / light(out);
                    out = out.map(|v| v * k);
                }
                out.map(linear_to_srgb)
            }),
        );
    }
}

#[test]
fn tritone_goes_from_one_colour_over_the_next_to_the_last() {
    let all = [[0.1, 0.0, 0.3], [0.8, 0.4, 0.2], [1.0, 0.95, 0.7]];
    let color = |c: Rgb| Value::Color([c[0], c[1], c[2], 1.0]);
    let values = [
        ("shadows", color(all[0])),
        ("middle", color(all[1])),
        ("highlights", color(all[2])),
        ("amount", n(70.0)),
    ];
    check(
        "tritone",
        &values,
        rgb(|c| {
            let l = light(c);
            let toned = if l < 0.5 {
                mix(all[0], all[1], l * 2.0)
            } else {
                mix(all[1], all[2], l * 2.0 - 1.0)
            };
            mix(c, toned, 0.7)
        }),
    );
}

/// A folder with a table that is not symmetric in any way.
fn table(name: &str) -> (PathBuf, PathBuf) {
    let dir = std::env::temp_dir().join(format!("mish-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("a folder");
    let side = 9;
    let mut text = format!("LUT_3D_SIZE {side}\n");
    for i in 0..side * side * side {
        let [r, g, b] = [i % side, i / side % side, i / side / side]
            .map(|v| f64::from(v) / f64::from(side - 1));
        text += &format!("{:.6} {:.6} {:.6}\n", r * r, (g + b) / 2.0, 1.0 - b);
    }
    let path = dir.join("look.cube");
    std::fs::write(&path, text).expect("a table");
    (dir, path)
}

#[test]
fn a_table_is_applied_as_its_file_says() {
    let (dir, path) = table("table");
    let values = [
        (FILE, Value::Text(path.to_string_lossy().into_owned())),
        ("amount", n(75.0)),
    ];
    let conv = Conversion::Lut {
        path,
        inverse: false,
    };
    let ocio = Ocio::new();
    // The part of the table is laid over in the working space: whole here, a part below.
    let whole = [values[0].clone()];
    check(
        "lut",
        &whole,
        rgb(|c| {
            let mut px = [c[0] as f32, c[1] as f32, c[2] as f32, 1.0];
            ocio.apply(&conv, &mut px).expect("a good file");
            [0, 1, 2].map(|i| f64::from(px[i]))
        }),
    );
    if let Some(mut e) = common::engine() {
        let before = COLORS[0];
        let all = one(&mut e, false, before, "lut", &whole);
        let part = one(&mut e, false, before, "lut", &values);
        for i in 0..3 {
            let want = before[i] as f32 * 0.25 + all[i] * 0.75;
            assert!((part[i] - want).abs() < 1e-3);
        }
    }
    std::fs::remove_dir_all(dir).expect("mine");
}

/// Whatever is chosen as a table, the layer stays as it was, and such a frame is not kept.
#[test]
fn a_file_that_is_no_table_changes_nothing() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let (dir, good) = table("no-table");
    let broken = dir.join("broken.cube");
    std::fs::write(&broken, "LUT_3D_SIZE 100000\n0 0 0\n").expect("a file");
    let other = dir.join("notes.txt");
    std::fs::copy(&good, &other).expect("a file");
    for path in [broken, other, dir.clone(), dir.join("not-here.cube")] {
        let file = Value::Text(path.to_string_lossy().into_owned());
        let got = one(&mut e, false, COLORS[1], "lut", &[(FILE, file)]);
        let [r, g, b, a] = COLORS[1].map(|v| v as f32);
        assert!(
            close(got, [r * a, g * a, b * a, a], 1e-6),
            "{path:?}: {got:?}"
        );
    }
    // It comes back while the program runs: the next frame has it.
    let late = dir.join("late.cube");
    let file = [(FILE, Value::Text(late.to_string_lossy().into_owned()))];
    let without = one(&mut e, false, COLORS[0], "lut", &file);
    std::fs::copy(&good, &late).expect("a file");
    assert_ne!(one(&mut e, false, COLORS[0], "lut", &file), without);
    std::fs::remove_dir_all(dir).expect("mine");
}

/// A frame that is kept on disk knows its table: without the file there is no key.
#[test]
fn the_key_of_a_frame_has_the_table_in_it() {
    use mish_core::Time;
    let (dir, path) = table("key");
    let mut b = B::new();
    let c = b.comp(8, 8, [0.0; 3]);
    let l = b.solid(c, COLORS[0], 8, 8, [0.0, 0.0]);
    let file = Value::Text(path.to_string_lossy().into_owned());
    add(&mut b, l, "lut", &[(FILE, file)]);
    let key = |b: &B| {
        let plan = mish_render::plan(b.p(), c, Time(0), &RenderSettings::default()).expect("plan");

        let out = mish_render::Output::png(b.p(), &Ocio::new()).expect("output");
        mish_render::frame_key(b.p(), &plan, &out, &mish_render::Stamps::new())
    };
    let first = key(&b).expect("a key");
    let text = std::fs::read_to_string(&path).expect("read");
    std::fs::write(&path, format!("# changed\n{text}")).expect("write");
    assert_ne!(key(&b), Some(first));
    std::fs::remove_dir_all(dir).expect("mine");
    assert_eq!(key(&b), None);
}

/// Colours brighter than white stay that, and an effect with nothing to do keeps them.
#[test]
fn what_is_brighter_than_white_is_not_cut() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let bright = [4.0, 2.0, 1.0, 1.0];
    let mut see = |kind: &str, values: &[(&str, Value)]| one(&mut e, true, bright, kind, values);
    let linear = bright.map(|v| v as f32);
    let before = see("exposure", &[]);
    for (kind, values) in [
        (
            "curves",
            vec![("red", curve(&[[0.0, 0.0], [0.5, 0.5], [1.0, 1.0]]))],
        ),
        ("hue_saturation", vec![("hue", n(360.0))]),
        ("levels", vec![("white", n(100.0))]),
        ("color_balance", vec![]),
    ] {
        assert!(close(see(kind, &values), before, 1e-3), "{kind}");
    }
    let brighter = see("exposure", &[("stops", n(1.0))]);
    assert!(
        brighter[0] > before[0] * 1.9 && before[0] > 1.0,
        "{linear:?}"
    );
    let curved = see(
        "curves",
        &[("all", curve(&[[0.0, 0.0], [0.5, 0.6], [1.0, 1.0]]))],
    );
    assert!(curved[0] > 1.0 && curved[0] > curved[1]);
    let less = see("hue_saturation", &[("saturation", n(-50.0))]);
    assert!(less[0] > 1.0 && less[0] < before[0]);
}
