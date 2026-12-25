// SPDX-License-Identifier: GPL-3.0-only
//! Fractal noise against the same worked out here.

mod common;

use common::{B, at, render_with};
use mish_core::effect::Effect;
use mish_core::project::BitDepth;
use mish_core::property::{PropGroup, Property};
use mish_core::{Command, Id, Value};
use mish_render::{Engine, RenderSettings};

type Own<'a> = &'a [(&'a str, Value)];

fn n(v: f64) -> Value {
    Value::Scalar(v)
}

/// A white solid of 160 by 120 in the corner of a frame of its size, with the noise.
fn scene(values: Own<'_>) -> (B, Id) {
    let mut b = B::new();
    b.depth(BitDepth::ThirtyTwo, false, None);
    let c = b.comp(160, 120, [0.0; 3]);
    let l = b.solid(c, [1.0; 4], 160, 120, [0.0; 2]);
    let id = b.p().peek_id();
    let mut props = PropGroup::default();
    for (name, v) in values {
        props.insert(&[(*name).to_owned()], Property::new(v.clone()));
    }
    b.ap(Command::AddEffect {
        at: l,
        index: 0,
        effect: Effect::new(id, "fractal_noise"),
        props,
    });
    (b, c)
}

fn see(e: &mut Engine, values: Own<'_>, downsample: u32) -> (u32, Vec<f32>) {
    let (b, c) = scene(values);
    let s = RenderSettings {
        downsample,
        ..RenderSettings::default()
    };
    render_with(e, b.p(), c, 0, &s)
}

fn scrambled([x, y, z]: [i64; 3], seed: u32) -> u32 {
    let of = |v: i64| v as i32 as u32;
    let mut h = seed.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    h = (h ^ (h >> 16) ^ of(x)).wrapping_mul(2_654_435_769);
    h = (h ^ (h >> 15) ^ of(y)).wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13) ^ of(z)).wrapping_mul(3_266_489_917);
    h = (h ^ (h >> 16)).wrapping_mul(668_265_263);
    h ^ (h >> 15)
}

/// Gradient noise by its definition: the corners of a cell, each with a slope of its own.
fn smooth(p: [f64; 3], seed: u32) -> f64 {
    let k = p.map(f64::floor);
    let mut sum = 0.0;
    for corner in 0..8 {
        let c = [corner & 1, (corner >> 1) & 1, (corner >> 2) & 1];
        let d = [0, 1, 2].map(|i| p[i] - k[i] - f64::from(c[i]));
        let h = scrambled([0, 1, 2].map(|i| k[i] as i64 + i64::from(c[i])), seed);
        let sign = |bit: u32| if h & bit == 0 { 1.0 } else { -1.0 };
        let (a, b) = [(0, 1), (1, 2), (2, 0)][((h >> 2) % 3) as usize];
        let slope = sign(1) * d[a] + sign(2) * d[b];
        let fade = |x: f64| {
            let t = 1.0 - x.abs();
            t * t * t * (t * (t * 6.0 - 15.0) + 10.0)
        };
        sum += slope * d.iter().map(|x| fade(*x)).product::<f64>();
    }
    sum
}

#[test]
fn noise_is_the_same_as_worked_out() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let offset = Value::Vec2([13.0, -8.0]);
    for kind in 0..3u32 {
        let own = [
            ("kind", Value::Enum(kind)),
            ("size", n(40.0)),
            ("stretch", n(150.0)),
            ("rotation", n(30.0)),
            ("offset", offset.clone()),
            ("complexity", n(2.5)),
            ("influence", n(70.0)),
            ("detail", n(50.0)),
            ("evolution", n(400.0)),
            ("seed", n(7.0)),
        ];
        let (w, px) = see(&mut e, &own, 1);
        let (sin, cos) = 30f64.to_radians().sin_cos();
        let mut worst = 0.0f64;
        for y in (0..120).step_by(3) {
            for x in (0..160).step_by(3) {
                let (dx, dy) = (f64::from(x) + 0.5 - 13.0, f64::from(y) + 0.5 + 8.0);
                let q = [(cos * dx + sin * dy) / 60.0, (cos * dy - sin * dx) / 40.0];
                let (mut sum, mut all) = (0.0, 0.0);
                for i in 0..3u32 {
                    let part = 0.7f64.powi(i as i32) * (2.5 - f64::from(i)).min(1.0);
                    let by = 2f64.powi(i as i32);
                    let aside = 0.37 * f64::from(i);
                    let p = [q[0] * by + aside, q[1] * by + aside, 400.0 / 360.0];
                    let v = smooth(p, 7 * 16 + i);
                    sum += part * if kind == 0 { v } else { v.abs() };
                    all += part;
                }
                let v = sum / all;
                let want = [0.5 + 0.5 * v, v, 1.0 - v][kind as usize].clamp(0.0, 1.0);
                let got = at(&px, w, x, y);
                for c in &got[..3] {
                    worst = worst.max((f64::from(*c) - want).abs());
                }
            }
        }
        println!("{kind}: {worst:.6}");
        assert!(worst < 1e-3, "{kind}: {worst}");
    }
}

fn apart(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).fold(0.0, |w, (a, b)| w.max((a - b).abs()))
}

#[test]
fn noise_evolves_and_comes_round() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut at = |own: Own<'_>| see(&mut e, own, 1).1;
    let first = at(&[]);
    let mean = first.chunks_exact(4).map(|p| p[0]).sum::<f32>() / (160.0 * 120.0);
    assert!((0.4..0.6).contains(&mean), "{mean}");
    let near = at(&[("evolution", n(1.0))]);
    let step = apart(&first, &near);
    assert!(step > 0.0 && step < 0.05, "it flows: {step}");
    let turn = at(&[("evolution", n(720.0))]);
    assert!(
        apart(&first, &turn) > 0.1,
        "it does not come round by itself"
    );
    let looped = |by: f64| [("evolution", n(by)), ("cycle", n(2.0))];
    let (a, b) = (at(&looped(90.0)), at(&looped(90.0 + 720.0)));
    assert!(apart(&a, &b) < 2e-3, "after two turns: {}", apart(&a, &b));
    assert!(apart(&at(&looped(0.0)), &at(&looped(360.0))) > 0.1);
    assert!(apart(&first, &at(&[("seed", n(1.0))])) > 0.1);
    let plain = at(&[("amount", n(0.0))]);
    assert!(plain.iter().all(|v| *v == 1.0), "nothing of it");
}

/// A preview of half the size shows the same clouds.
#[test]
fn noise_is_the_same_at_every_size() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let own = [("size", n(60.0)), ("complexity", n(3.0))];
    let (w, whole) = see(&mut e, &own, 1);
    for by in [2u32, 4] {
        let (small_w, small) = see(&mut e, &own, by);
        let (mut sum, mut count) = (0.0, 0.0);
        for y in 0..120 / by {
            for x in 0..160 / by {
                let mut mean = 0.0;
                for j in 0..by {
                    for i in 0..by {
                        mean += at(&whole, w, x * by + i, y * by + j)[0];
                    }
                }
                let got = at(&small, small_w, x, y)[0];
                sum += f64::from((got - mean / (by * by) as f32).abs());
                count += 1.0;
            }
        }
        let mean = sum / count;
        println!("1/{by}: {mean:.5}");
        assert!(mean < 6e-3, "1/{by}: {mean}");
    }
}
