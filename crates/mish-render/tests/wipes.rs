// SPDX-License-Identifier: GPL-3.0-only
//! Transitions, the mirror and the offset against what they are by definition.

mod common;

use common::{B, at, render_with};
use mish_core::effect::Effect;
use mish_core::layer::{LayerKind, Switch, props};
use mish_core::project::BitDepth;
use mish_core::property::{PropGroup, Property};
use mish_core::{Command, Id, LayerRef, Value};
use mish_render::{Engine, RenderSettings};

type Own<'a> = &'a [(&'a str, Value)];

fn add(b: &mut B, at: LayerRef, kind: &str, values: Own<'_>) {
    let id = b.p().peek_id();
    let mut props = PropGroup::default();
    for (name, v) in values {
        props.insert(&[(*name).to_owned()], Property::new(v.clone()));
    }
    b.ap(Command::AddEffect {
        at,
        index: 0,
        effect: Effect::new(id, kind),
        props,
    });
}

fn n(v: f64) -> Value {
    Value::Scalar(v)
}

const W: i32 = 120;
const H: i32 = 80;
/// Where the layer lies in a frame of 200 by 150.
const X: i32 = 40;
const Y: i32 = 30;

/// A picture of 120 by 80 with nothing alike in it, whole up to its edges.
fn scene(kind: &str, values: Own<'_>) -> (B, Id, LayerRef) {
    let mut b = B::new();
    b.depth(BitDepth::ThirtyTwo, false, None);
    let inner = b.comp(W as u32, H as u32, [0.0; 3]);
    b.solid(inner, [0.2, 0.2, 0.2, 1.0], W as u32, H as u32, [0.0; 2]);
    for (i, x) in (0..W).step_by(8).enumerate() {
        let v = f64::from(x) / f64::from(W);
        let color = [0.1 + 0.8 * v, 0.3, 0.9 - 0.7 * v, 1.0];
        let top = (i as f64 * 13.0) % 50.0;
        b.solid(inner, color, 8, 24, [f64::from(x), top]);
    }
    let c = b.comp(200, 150, [0.0; 3]);
    let kind_of = LayerKind::Comp { item: inner };
    let l = b.layer(c, kind_of, [f64::from(X), f64::from(Y)]);
    if !kind.is_empty() {
        add(&mut b, l, kind, values);
    }
    (b, c, l)
}

fn see(e: &mut Engine, b: &B, c: Id, downsample: u32) -> (u32, Vec<f32>) {
    let s = RenderSettings {
        transparent: true,
        downsample,
        ..RenderSettings::default()
    };
    render_with(e, b.p(), c, 0, &s)
}

/// Every pixel of the frame against the picture without the effect: `want` gives how much of
/// which of its pixels is there.
fn compare(e: &mut Engine, what: &str, got: &(B, Id), want: impl Fn(i32, i32) -> (f32, i32, i32)) {
    let (plain, c, _) = scene("", &[]);
    let (w, before) = see(e, &plain, c, 1);
    let (_, px) = see(e, &got.0, got.1, 1);
    let mut worst = (0.0f32, 0, 0);
    for y in Y..Y + H {
        for x in X..X + W {
            let (part, fx, fy) = want(x - X, y - Y);
            let from = at(&before, w, (fx + X) as u32, (fy + Y) as u32);
            let own = at(&px, w, x as u32, y as u32);
            for i in 0..4 {
                let off = (own[i] - from[i] * part).abs();
                if off > worst.0 {
                    worst = (off, x - X, y - Y);
                }
            }
        }
    }
    println!("{what}: {worst:?}");
    assert!(worst.0 < 4e-3, "{what}: {worst:?}");
}

fn smooth(t: f64) -> f32 {
    let t = t.clamp(0.0, 1.0);
    (t * t * (3.0 - 2.0 * t)) as f32
}

#[test]
fn a_linear_wipe_crosses_the_layer() {
    let Some(mut e) = common::engine() else {
        return;
    };
    for (done, angle, feather) in [(25.0, 90.0, 0.0), (60.0, 90.0, 30.0), (40.0, 215.0, 20.0)] {
        let values = [
            ("completion", n(done)),
            ("angle", n(angle)),
            ("feather", n(feather)),
        ];
        let (b, c, _) = scene("linear_wipe", &values);
        let (sin, cos) = f64::to_radians(angle).sin_cos();
        let along = |x: f64, y: f64| x * sin - y * cos;
        let (w, h) = (f64::from(W), f64::from(H));
        let ends = [0.0, along(w, 0.0), along(0.0, h), along(w, h)];
        let first = ends.iter().copied().fold(f64::MAX, f64::min);
        let last = ends.iter().copied().fold(f64::MIN, f64::max);
        let soft = f64::max(feather, 1.0);
        let edge = first - soft + done / 100.0 * (last - first + soft);
        compare(&mut e, "linear", &(b, c), |x, y| {
            let d = along(f64::from(x) + 0.5, f64::from(y) + 0.5);
            (smooth((d - edge) / soft), x, y)
        });
    }
}

#[test]
fn a_radial_wipe_goes_around_like_a_clock() {
    let Some(mut e) = common::engine() else {
        return;
    };
    // A quarter from the top: which quarters of the layer are gone.
    for (way, gone) in [(0, [1, -1]), (1, [-1, -1])] {
        let (b, c, _) = scene(
            "radial_wipe",
            &[("completion", n(25.0)), ("way", Value::Enum(way))],
        );
        let (plain, pc, _) = scene("", &[]);
        let (w, before) = see(&mut e, &plain, pc, 1);
        let (_, px) = see(&mut e, &b, c, 1);
        for y in (Y..Y + H).step_by(3) {
            for x in (X..X + W).step_by(3) {
                let away = [x - X - W / 2, y - Y - H / 2];
                if away.iter().any(|v| v.abs() < 3) {
                    continue;
                }
                let part = if away.map(i32::signum) == gone {
                    0.0
                } else {
                    1.0
                };
                let own = at(&px, w, x as u32, y as u32);
                let from = at(&before, w, x as u32, y as u32);
                for i in 0..4 {
                    assert!(
                        (own[i] - part * from[i]).abs() < 2e-3,
                        "{way}: {away:?} {own:?}"
                    );
                }
            }
        }
    }
    // Both ways: as much on the left as on the right, and half of it below the middle.
    let (b, c, _) = scene(
        "radial_wipe",
        &[("completion", n(50.0)), ("way", Value::Enum(2))],
    );
    let (w, px) = see(&mut e, &b, c, 1);
    let alpha = |x: i32, y: i32| at(&px, w, (X + x) as u32, (Y + y) as u32)[3];
    assert_eq!([alpha(20, 10), alpha(100, 10)], [0.0; 2]);
    assert_eq!([alpha(20, 70), alpha(100, 70)], [1.0; 2]);
}

#[test]
fn a_gradient_wipe_takes_the_dark_parts_first() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let light = |c: [f32; 4]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let (plain, pc, _) = scene("", &[]);
    let (w, before) = see(&mut e, &plain, pc, 1);
    for invert in [0, 1] {
        for done in [20.0, 30.0, 45.0, 75.0] {
            let values = [("completion", n(done)), ("invert", Value::Enum(invert))];
            let (b, c, _) = scene("gradient_wipe", &values);
            let (_, px) = see(&mut e, &b, c, 1);
            let mut kept = 0;
            for y in Y..Y + H {
                for x in X..X + W {
                    let from = light(at(&before, w, x as u32, y as u32));
                    let from = if invert == 1 { 1.0 - from } else { from };
                    let edge = done as f32 / 100.0;
                    if (from - edge).abs() < 5e-3 {
                        continue;
                    }
                    let a = at(&px, w, x as u32, y as u32)[3];
                    assert_eq!(a, f32::from(u8::from(from > edge)), "{done} {from}");
                    kept += a as i32;
                }
            }
            println!("{invert} {done}: {kept} left");
        }
    }
}

/// Whatever the values: the layer is whole at 0 and gone at 100 %, at every resolution.
#[test]
fn wipes_begin_with_all_and_end_with_nothing() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let all: [(&str, Own<'_>); 5] = [
        ("linear_wipe", &[("feather", Value::Scalar(300.0))]),
        ("linear_wipe", &[("angle", Value::Scalar(33.0))]),
        ("radial_wipe", &[("feather", Value::Scalar(80.0))]),
        ("radial_wipe", &[("way", Value::Enum(2))]),
        ("gradient_wipe", &[("softness", Value::Scalar(70.0))]),
    ];
    let (plain, pc, _) = scene("", &[]);
    for (kind, values) in all {
        let with = |done: f64| {
            let mut own = values.to_vec();
            own.push(("completion", n(done)));
            scene(kind, &own)
        };
        for downsample in [1, 2, 4] {
            let whole = see(&mut e, &plain, pc, downsample).1;
            let (b, c, _) = with(0.0);
            assert_eq!(see(&mut e, &b, c, downsample).1, whole, "{kind}");
            let (b, c, _) = with(100.0);
            let left = see(&mut e, &b, c, downsample).1;
            assert!(left.iter().all(|v| *v == 0.0), "{kind}");
            // It is on its way without a jump at either end.
            let sum = |px: &[f32]| px.chunks_exact(4).map(|p| f64::from(p[3])).sum::<f64>();
            let (b, c, _) = with(0.05);
            let near = sum(&see(&mut e, &b, c, downsample).1) / sum(&whole);
            assert!(near > 0.985, "{kind}, {downsample}: {near}");
            let (b, c, _) = with(99.95);
            let near = sum(&see(&mut e, &b, c, downsample).1) / sum(&whole);
            assert!(near < 0.015, "{kind}, {downsample}: {near}");
        }
    }
}

#[test]
fn a_mirror_shows_one_side_on_the_other() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let (b, c, _) = scene("mirror", &[]);
    compare(&mut e, "left on the right", &(b, c), |x, y| {
        (1.0, x.min(W - 1 - x), y)
    });
    let (b, c, _) = scene("mirror", &[("angle", n(180.0))]);
    compare(&mut e, "right on the left", &(b, c), |x, y| {
        (1.0, x.max(W - 1 - x), y)
    });
    let center = Value::Vec2([60.0, 25.0]);
    let (b, c, _) = scene("mirror", &[("angle", n(90.0)), ("center", center)]);
    // Below 50 there is what would lie above the layer.
    compare(&mut e, "above below", &(b, c), |x, y| match 49 - y {
        up if y < 25 || up < 0 => (if y < 25 { 1.0 } else { 0.0 }, x, y),
        up => (1.0, x, up),
    });
}

#[test]
fn an_offset_brings_in_what_goes_out() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let center = |x: i32, y: i32| {
        let to = [f64::from(W / 2 + x), f64::from(H / 2 + y)];
        ("center", Value::Vec2(to))
    };
    for (x, y) in [(17, 0), (-31, 22), (W + 5, -3 * H - 7)] {
        let (b, c, _) = scene("offset", &[center(x, y)]);
        compare(&mut e, "offset", &(b, c), |px, py| {
            (1.0, (px - x).rem_euclid(W), (py - y).rem_euclid(H))
        });
    }
    // Not moved, or not to be seen: nothing to do.
    let (plain, pc, _) = scene("", &[]);
    let whole = see(&mut e, &plain, pc, 1).1;
    for own in [&[center(0, 0)][..], &[center(9, 9), ("original", n(100.0))]] {
        let (b, c, _) = scene("offset", own);
        assert_eq!(see(&mut e, &b, c, 1).1, whole);
    }
    // Between two pixels there is no seam: all of it is as opaque as before.
    let half = Value::Vec2([73.4, 51.7]);
    let (b, c, _) = scene("offset", &[("center", half)]);
    let (w, px) = see(&mut e, &b, c, 1);
    for y in Y..Y + H {
        for x in X..X + W {
            let a = at(&px, w, x as u32, y as u32)[3];
            assert!((a - 1.0).abs() < 1e-3, "{x} {y}: {a}");
        }
    }
}

/// On an adjustment layer the picture is the frame, and the layer may be turned in it: a wipe
/// goes along the layer.
#[test]
fn an_adjustment_layer_wipes_along_itself() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    b.depth(BitDepth::ThirtyTwo, false, None);
    let c = b.comp(200, 150, [0.0; 3]);
    b.solid(c, [1.0; 4], 200, 150, [0.0; 2]);
    let l = b.solid(c, [1.0; 4], 100, 60, [150.0, 25.0]);
    b.ap(Command::SetSwitch {
        at: l,
        switch: Switch::Adjustment,
        on: true,
    });
    // Its upper edge goes down from (150, 25), the layer is on the left of it.
    b.set(l, props::ROTATION_Z, n(90.0));
    add(&mut b, l, "linear_wipe", &[("completion", n(50.0))]);
    let (w, px) = see(&mut e, &b, c, 1);
    let alpha = |x: u32, y: u32| at(&px, w, x, y)[3];
    // The first half of its width, from y 25 to 75, is gone.
    assert!(alpha(120, 40) < 0.01, "{}", alpha(120, 40));
    assert!(alpha(120, 110) > 0.99, "{}", alpha(120, 110));
    assert!(alpha(40, 40) > 0.99, "beside the layer nothing changes");
}
