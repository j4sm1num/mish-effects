// SPDX-License-Identifier: GPL-3.0-only
//! The tiles against the picture they are made of, and the transform against that of a layer.

mod common;

use common::{B, at, render_with};
use mish_core::effect::Effect;
use mish_core::layer::{LayerKind, props};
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

const W: i32 = 40;
const H: i32 = 30;
/// Where the layer lies in a frame of 200 by 150: with as much room as two more of it.
const X: i32 = 80;
const Y: i32 = 60;

/// A picture of 40 by 30 with nothing alike in it, whole up to its edges.
fn scene(kind: &str, values: Own<'_>) -> (B, Id, LayerRef) {
    let mut b = B::new();
    b.depth(BitDepth::ThirtyTwo, false, None);
    let inner = b.comp(W as u32, H as u32, [0.0; 3]);
    b.solid(inner, [0.2, 0.2, 0.2, 1.0], W as u32, H as u32, [0.0; 2]);
    for (i, x) in (0..W).step_by(4).enumerate() {
        let v = f64::from(x) / f64::from(W);
        let color = [0.1 + 0.8 * v, 0.3, 0.9 - 0.7 * v, 1.0];
        let top = (i as f64 * 7.0) % 19.0;
        b.solid(inner, color, 4, 11, [f64::from(x), top]);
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

/// Every pixel of the frame: `want` gives the pixel of the layer that is there, if any.
#[track_caller]
fn tiles(e: &mut Engine, values: Own<'_>, want: impl Fn(i32, i32) -> Option<[i32; 2]>) {
    let (plain, c, _) = scene("", &[]);
    let (w, before) = see(e, &plain, c, 1);
    let (b, c, _) = scene("motion_tile", values);
    let (_, px) = see(e, &b, c, 1);
    for y in 0..150 {
        for x in 0..200 {
            let own = at(&px, w, x as u32, y as u32);
            let from = want(x - X, y - Y).map_or([0.0; 4], |[fx, fy]| {
                at(&before, w, (fx + X) as u32, (fy + Y) as u32)
            });
            for i in 0..4 {
                let off = (own[i] - from[i]).abs();
                assert!(off < 2e-3, "{} {}: {own:?}, not {from:?}", x - X, y - Y);
            }
        }
    }
}

const WIDE: [(&str, Value); 2] = [
    ("output_width", Value::Scalar(300.0)),
    ("output_height", Value::Scalar(200.0)),
];

/// What an output of three by two layers covers.
fn within(x: i32, y: i32) -> bool {
    (-W..2 * W).contains(&x) && (-H / 2..H + H / 2).contains(&y)
}

#[test]
fn tiles_lie_side_by_side() {
    let Some(mut e) = common::engine() else {
        return;
    };
    tiles(&mut e, &WIDE, |x, y| {
        within(x, y).then(|| [x.rem_euclid(W), y.rem_euclid(H)])
    });
    let mut own = WIDE.to_vec();
    own.push(("mirror", Value::Enum(1)));
    let back = |v: i32, n: i32| match v.div_euclid(n) % 2 {
        0 => v.rem_euclid(n),
        _ => n - 1 - v.rem_euclid(n),
    };
    tiles(&mut e, &own, |x, y| {
        within(x, y).then(|| [back(x, W), back(y, H)])
    });
    // Every other column half a tile lower, every other row a quarter to the side.
    let mut own = WIDE.to_vec();
    own.push(("phase", n(-180.0)));
    tiles(&mut e, &own, |x, y| {
        let lower = if x.div_euclid(W) % 2 == 0 { 0 } else { H / 2 };
        within(x, y).then(|| [x.rem_euclid(W), (y - lower).rem_euclid(H)])
    });
    own[2] = ("phase", n(-90.0));
    own.push(("rows", Value::Enum(1)));
    tiles(&mut e, &own, |x, y| {
        let aside = if y.div_euclid(H) % 2 == 0 { 0 } else { W / 4 };
        within(x, y).then(|| [(x - aside).rem_euclid(W), y.rem_euclid(H)])
    });
    // A part of the layer alone, moved by its centre.
    let center = Value::Vec2([25.0, 15.0]);
    let own = [("output_width", n(50.0)), ("center", center)];
    tiles(&mut e, &own, |x, y| {
        let there = (W / 4..3 * W / 4).contains(&x) && (0..H).contains(&y);
        there.then(|| [(x - 5).rem_euclid(W), y])
    });
}

/// A small tile is the mean of the pixels it stands for: as bright as the layer.
#[test]
fn small_tiles_keep_what_is_on_them() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mean = |e: &mut Engine, scene: &(B, Id, LayerRef)| {
        let (w, px) = see(e, &scene.0, scene.1, 1);
        let mut sum = [0.0f64; 4];
        for y in Y..Y + H {
            for x in X..X + W {
                let own = at(&px, w, x as u32, y as u32);
                (0..4).for_each(|i| sum[i] += f64::from(own[i]));
            }
        }
        sum.map(|s| s / f64::from(W * H))
    };
    let before = mean(&mut e, &scene("", &[]));
    for size in [50.0, 25.0, 20.0] {
        let own = [("tile_width", n(size)), ("tile_height", n(size))];
        let after = mean(&mut e, &scene("motion_tile", &own));
        for i in 0..4 {
            let off = (after[i] - before[i]).abs();
            assert!(off < 6e-3, "{size}: {after:?}, not {before:?}");
        }
    }
}

/// The effect does what the transform of the layer would.
#[test]
fn a_transform_is_that_of_a_layer() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let (dx, dy) = (f64::from(X), f64::from(Y));
    // The scale, the turn, and where the anchor point goes on the layer.
    for (scale, turned, to, most) in [
        ([100.0, 100.0], 0.0, [33.0, 7.0], 1e-3),
        ([100.0, 100.0], 90.0, [20.0, 15.0], 2e-3),
        ([-100.0, 100.0], 0.0, [20.0, 15.0], 2e-3),
        ([200.0, 200.0], 0.0, [20.0, 15.0], 1e-2),
        ([170.0, 130.0], 33.0, [25.0, 10.0], 2e-2),
    ] {
        let anchor = Value::Vec2([20.0, 15.0]);
        let own = [
            ("anchor", anchor),
            ("position", Value::Vec2(to)),
            ("uniform", Value::Enum(0)),
            ("scale_width", n(scale[0])),
            ("scale", n(scale[1])),
            ("rotation", n(turned)),
        ];
        let (b, c, _) = scene("transform", &own);
        let (w, px) = see(&mut e, &b, c, 1);
        let (mut b, c, l) = scene("", &[]);
        b.set(l, props::ANCHOR, Value::Vec3([20.0, 15.0, 0.0]));
        let at_ = Value::Vec3([dx + to[0], dy + to[1], 0.0]);
        b.set(l, props::POSITION, at_);
        b.set(l, props::SCALE, Value::Vec3([scale[0], scale[1], 100.0]));
        b.set(l, props::ROTATION_Z, n(turned));
        let (_, want) = see(&mut e, &b, c, 1);
        let all = px.iter().zip(&want).map(|(a, b)| f64::from((a - b).abs()));
        let mean = all.sum::<f64>() / f64::from(w * 150 * 4);
        println!("{scale:?} {turned}: {mean:.5}");
        assert!(mean < most, "{scale:?} {turned}: {mean}");
        let lit = px.chunks_exact(4).filter(|p| p[3] > 0.5).count();
        assert!(lit > 500, "{lit}");
    }
}

#[test]
fn a_transform_slants_fades_and_vanishes() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let (plain, pc, _) = scene("", &[]);
    let (w, whole) = see(&mut e, &plain, pc, 1);
    let (b, c, _) = scene("transform", &[]);
    assert_eq!(see(&mut e, &b, c, 1).1, whole, "a new one does nothing");
    let (b, c, _) = scene("transform", &[("opacity", n(40.0))]);
    let (_, px) = see(&mut e, &b, c, 1);
    for (a, b) in px.iter().zip(&whole) {
        assert!((a - 0.4 * b).abs() < 1e-5);
    }
    // The upper edge goes to the right, the lower one to the left, and the middle stays.
    let (b, c, _) = scene("transform", &[("skew", n(45.0))]);
    let (_, px) = see(&mut e, &b, c, 1);
    let there = |x: i32, y: i32| at(&px, w, (X + x) as u32, (Y + y) as u32)[3];
    assert!(there(1, 2) < 0.01 && there(W + 8, 2) > 0.99);
    assert!(there(-8, H - 3) > 0.99 && there(W - 2, H - 3) < 0.01);
    assert!(there(2, H / 2) > 0.99 && there(W - 3, H / 2) > 0.99);
    let (b, c, _) = scene("transform", &[("scale", n(0.0))]);
    let (_, px) = see(&mut e, &b, c, 1);
    assert!(px.iter().all(|v| *v == 0.0));
}
