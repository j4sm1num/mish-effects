// SPDX-License-Identifier: GPL-3.0-only
//! Glow, shadow, fill and gradients against their formulas, worked out here a second time.

mod common;

use common::{B, at, close, render_with};
use mish_color::{linear_to_srgb, srgb_to_linear};
use mish_core::effect::Effect;
use mish_core::layer::{LayerKind, props};
use mish_core::project::BitDepth;
use mish_core::property::{PropGroup, Property};
use mish_core::{Command, LayerRef, Value};
use mish_render::RenderSettings;

fn add(b: &mut B, at: LayerRef, kind: &str, values: &[(&str, Value)]) {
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

fn see() -> RenderSettings {
    RenderSettings {
        transparent: true,
        ..RenderSettings::default()
    }
}

/// How much of an edge at 0 is left at `x`, right of it, by a blur of this radius: the area
/// of the bell beyond `x`, which ends at the radius.
fn edge(x: f64, radius: f64) -> f64 {
    let bell = |v: f64| ((-0.5 * (3.0 * v / radius).powi(2)).exp() - 0.011_109).max(0.0);
    let steps = 4000;
    let at = |i: i32| (f64::from(i) + 0.5) / f64::from(steps) * 2.0 * radius - radius;
    let all: f64 = (0..steps).map(|i| bell(at(i))).sum();
    let there: f64 = (0..steps).map(at).filter(|v| *v > x).map(bell).sum();
    there / all
}

/// A solid from 0 to `wide` after the blur.
fn bar(x: f64, wide: f64, radius: f64) -> f64 {
    edge(-x, radius) - edge(wide - x, radius)
}

#[test]
fn a_shadow_is_the_shape_moved_and_soft() {
    let Some(mut e) = common::engine() else {
        return;
    };
    for (softness, tol) in [(0.0, 1e-3), (10.0, 4e-3), (60.0, 4e-3), (150.0, 4e-3)] {
        let mut b = B::new();
        b.depth(BitDepth::ThirtyTwo, false, None);
        let c = b.comp(500, 420, [0.0; 3]);
        let l = b.solid(c, [0.9, 0.5, 0.1, 1.0], 100, 80, [190.0, 170.0]);
        let color = Value::Color([0.2, 0.0, 0.4, 1.0]);
        let values = [
            ("color", color),
            ("opacity", n(80.0)),
            ("direction", n(90.0)),
            ("distance", n(40.0)),
            ("softness", n(softness)),
        ];
        add(&mut b, l, "drop_shadow", &values);
        let (w, px) = render_with(&mut e, b.p(), c, 0, &see());
        for (x, y) in [
            (200, 200),
            (250, 210),
            (295, 210),
            (320, 210),
            (328, 210),
            (335, 210),
            (360, 200),
            (300, 160),
            (180, 210),
            (120, 250),
            (400, 330),
        ] {
            let (fx, fy) = (f64::from(x) + 0.5 - 230.0, f64::from(y) + 0.5 - 170.0);
            let a = if softness > 0.0 {
                bar(fx, 100.0, softness) * bar(fy, 80.0, softness)
            } else {
                f64::from(u8::from(
                    (0.0..100.0).contains(&fx) && (0.0..80.0).contains(&fy),
                ))
            };
            let a = a * 0.8;
            let on = (190..290).contains(&x) && (170..250).contains(&y);
            let want = if on {
                [0.9, 0.5, 0.1, 1.0]
            } else {
                [0.2 * a, 0.0, 0.4 * a, a].map(|v| v as f32)
            };
            let got = at(&px, w, x, y);
            assert!(
                close(got, want, tol),
                "{softness} at {x} {y}: {got:?}, not {want:?}"
            );
        }
    }
}

#[test]
fn a_glow_is_the_light_of_what_is_bright() {
    let Some(mut e) = common::engine() else {
        return;
    };
    // The dark half of the layer gives none.
    let scene = |values: &[(&str, Value)]| {
        let mut b = B::new();
        b.depth(BitDepth::ThirtyTwo, false, None);
        let inner = b.comp(100, 200, [0.0; 3]);
        b.solid(inner, [0.8, 0.6, 0.4, 1.0], 50, 200, [0.0, 0.0]);
        b.solid(inner, [0.3, 0.2, 0.1, 1.0], 50, 200, [50.0, 0.0]);
        let c = b.comp(300, 200, [0.0; 3]);
        let l = b.layer(c, LayerKind::Comp { item: inner }, [100.0, 0.0]);
        add(&mut b, l, "glow", values);
        (b, c)
    };
    for radius in [15.0, 60.0] {
        for (mode, colors) in [(0, 0), (1, 0), (0, 1)] {
            let (b, c) = scene(&[
                ("threshold", n(70.0)),
                ("radius", n(radius)),
                ("intensity", n(150.0)),
                ("mode", Value::Enum(mode)),
                ("colors", Value::Enum(colors)),
                ("color", Value::Color([0.1, 0.3, 1.0, 1.0])),
            ]);
            let (w, px) = render_with(&mut e, b.p(), c, 0, &see());
            for x in [60, 95, 104, 125, 145, 155, 180, 205] {
                let k = 1.5 * bar(f64::from(x) + 0.5 - 100.0, 50.0, radius);
                let own = match x {
                    100..150 => [0.8, 0.6, 0.4, 1.0],
                    150..200 => [0.3, 0.2, 0.1, 1.0],
                    _ => [0.0; 4],
                };
                let of = if colors == 1 {
                    [0.1, 0.3, 1.0]
                } else {
                    [0.8, 0.6, 0.4]
                };
                let a = k.min(1.0);
                let mut want = [0.0; 4];
                for i in 0..3 {
                    let left = if mode == 1 { 1.0 - own[i] } else { 1.0 };
                    want[i] = own[i] + of[i] * k * left;
                }
                want[3] = own[3] + a * (1.0 - own[3]);
                let got = at(&px, w, x, 100);
                let want = want.map(|v| v as f32);
                assert!(
                    close(got, want, 6e-3),
                    "{radius} {mode} {colors} {x}: {got:?}, not {want:?}"
                );
            }
        }
    }
}

#[test]
fn colours_are_laid_over_what_is_there() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mix = |a: [f64; 3], b: [f64; 3], t: f64| [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t);
    let corners = [[20.0, 20.0], [180.0, 30.0], [30.0, 90.0], [170.0, 80.0]];
    let four = [
        [1.0, 0.8, 0.25],
        [0.1, 0.7, 0.6],
        [0.9, 0.25, 0.35],
        [0.2, 0.3, 0.9],
    ];
    let (black, white) = ([0.1, 0.0, 0.3], [1.0, 0.9, 0.5]);
    let color = |c: [f64; 3]| Value::Color([c[0], c[1], c[2], 1.0]);
    let line = |shape| {
        vec![
            ("start", Value::Vec2([40.0, 20.0])),
            ("start_color", color(black)),
            ("end", Value::Vec2([140.0, 70.0])),
            ("end_color", color(white)),
            ("shape", Value::Enum(shape)),
            ("amount", n(75.0)),
        ]
    };
    let mut points = vec![("softness", n(30.0)), ("amount", n(75.0))];
    let names = ["point_1", "point_2", "point_3", "point_4"];
    let colors = ["color_1", "color_2", "color_3", "color_4"];
    for i in 0..4 {
        points.push((names[i], Value::Vec2(corners[i])));
        points.push((colors[i], color(four[i])));
    }
    let fill = vec![("color", color(white)), ("amount", n(75.0))];
    let own = [0.3, 0.5, 0.7];
    for linear in [false, true] {
        for (kind, which, values) in [
            ("fill", 0, fill.clone()),
            ("gradient", 1, line(0)),
            ("gradient", 2, line(1)),
            ("four_colors", 3, points.clone()),
        ] {
            let mut b = B::new();
            b.depth(BitDepth::ThirtyTwo, linear, None);
            let c = b.comp(200, 100, [0.0; 3]);
            let l = b.solid(c, [own[0], own[1], own[2], 0.6], 200, 100, [0.0, 0.0]);
            add(&mut b, l, kind, &values);
            let (w, px) = render_with(&mut e, b.p(), c, 0, &see());
            for (x, y) in [(5, 5), (40, 20), (90, 45), (150, 90), (199, 0), (20, 20)] {
                let p = [f64::from(x) + 0.5, f64::from(y) + 0.5];
                let far = |a: [f64; 2]| (p[0] - a[0]).hypot(p[1] - a[1]);
                let made = match which {
                    0 => white,
                    1 => {
                        let t = ((p[0] - 40.0) * 100.0 + (p[1] - 20.0) * 50.0) / 12500.0;
                        mix(black, white, t.clamp(0.0, 1.0))
                    }
                    2 => {
                        let t = far([40.0, 20.0]) / 12500f64.sqrt();
                        mix(black, white, t.min(1.0))
                    }
                    _ => {
                        let w = corners.map(|c| far(c).max(0.5).powf(-(8.0 - 6.5 * 0.3)));
                        let all: f64 = w.iter().sum();
                        [0, 1, 2].map(|i| (0..4).map(|k| four[k][i] * w[k]).sum::<f64>() / all)
                    }
                };
                // Mixed as a screen gets them, laid over as the project mixes.
                let to = |c: [f64; 3]| if linear { c.map(srgb_to_linear) } else { c };
                let v = mix(to(own), to(made), 0.75).map(|v| (v * 0.6) as f32);
                let got = at(&px, w, x, y);
                assert!(
                    close(got, [v[0], v[1], v[2], 0.6], 2e-3),
                    "{kind} {which}, linear {linear}, {x} {y}: {got:?}, not {v:?}"
                );
            }
        }
    }
    assert!((linear_to_srgb(srgb_to_linear(0.5)) - 0.5).abs() < 1e-6);
}

/// The grain is about even, and leaves what is not mixed alone.
#[test]
fn a_scattered_gradient_is_the_same_on_the_whole() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut mean = Vec::new();
    for scatter in [0.0, 20.0] {
        let mut b = B::new();
        b.depth(BitDepth::ThirtyTwo, false, None);
        let c = b.comp(200, 200, [0.0; 3]);
        let l = b.solid(c, [1.0; 4], 200, 200, [0.0, 0.0]);
        let values = [
            ("start", Value::Vec2([0.0, 0.0])),
            ("end", Value::Vec2([200.0, 0.0])),
            ("scatter", n(scatter)),
        ];
        add(&mut b, l, "gradient", &values);
        let (w, px) = render_with(&mut e, b.p(), c, 0, &see());
        let column = |x: u32| (0..200).map(|y| at(&px, w, x, y)[0]).collect::<Vec<_>>();
        for x in [60, 140] {
            let all = column(x);
            mean.push(all.iter().sum::<f32>() / 200.0);
            let far = all.iter().fold(0.0f32, |m, v| m.max((v - all[0]).abs()));
            assert_eq!(far > 0.1, scatter > 0.0, "{far}");
        }
    }
    assert!((mean[0] - mean[2]).abs() < 0.015 && (mean[1] - mean[3]).abs() < 0.015);
}

/// Smaller, in parts and turned with the layer the light falls where it did.
#[test]
fn a_shadow_and_a_glow_are_the_same_at_every_size() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    b.depth(BitDepth::ThirtyTwo, false, None);
    let c = b.comp(512, 384, [0.1; 3]);
    let l = b.solid(c, [1.0, 0.9, 0.7, 1.0], 120, 90, [200.0, 120.0]);
    b.set(l, props::ROTATION_Z, n(30.0));
    let shadow = [("distance", n(60.0)), ("softness", n(70.0))];
    add(&mut b, l, "drop_shadow", &shadow);
    add(&mut b, l, "glow", &[("radius", n(120.0))]);
    let (w, whole) = render_with(&mut e, b.p(), c, 0, &RenderSettings::default());
    for d in [2, 4] {
        let s = RenderSettings {
            downsample: d,
            ..RenderSettings::default()
        };
        let (pw, px) = render_with(&mut e, b.p(), c, 0, &s);
        let mut sum = 0.0;
        for (i, v) in px.chunks_exact(4).enumerate() {
            let (x, y) = (i as u32 % pw * d + d / 2, i as u32 / pw * d + d / 2);
            sum += (at(&whole, w, x.min(w - 1), y.min(383))[2] - v[2]).abs();
        }
        let mean = sum / (px.len() / 4) as f32;
        assert!(mean < 0.004, "1/{d}: {mean}");
    }
    let region = [150, 100, 200, 160];
    let s = RenderSettings {
        region: Some(region),
        ..RenderSettings::default()
    };
    let (pw, px) = render_with(&mut e, b.p(), c, 0, &s);
    for (i, v) in px.chunks_exact(4).enumerate() {
        let (x, y) = (i as u32 % pw + region[0], i as u32 / pw + region[1]);
        let v = [v[0], v[1], v[2], v[3]];
        assert!(close(at(&whole, w, x, y), v, 2e-3), "{x} {y}");
    }
}
