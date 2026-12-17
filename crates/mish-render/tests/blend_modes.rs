// SPDX-License-Identifier: GPL-3.0-only
//! Every blending mode on the GPU against the CPU formula in `mish_render::blend`.
//!
//! Done-when of phase 2: the difference is at most 1/1024 in 16 bit mode. The same check
//! runs in 32 bit mode (relative 1e-4, values outside 0..1 included) and 8 bit mode (one
//! code value, since rounding to 8 bits on either side of a tie is allowed, plus the
//! half-float storage of the working buffer).
//!
//! Pixels where the formula itself jumps (Hard Mix at cb + cs = 1, Darker Color at equal
//! luma, the hue of an almost grey color, the Dissolve threshold, an 8-bit rounding tie)
//! cannot be compared across f32 and f64: a change of 1e-4 in the input already moves the
//! reference by more than the tolerance there. Those pixels are found by evaluating the
//! reference with each input channel moved on its own, skipped, counted, and limited to 3%
//! of a mode's pixels.

mod common;

use common::Rng;
use mish_render::Depth;
use mish_render::blend::{BlendMode, BlendParams, MatteMode, Rgba, blend};

const W: u32 = 64;
const H: u32 = 64;

fn quantize(v: f64, depth: Depth) -> f32 {
    match depth {
        Depth::ThirtyTwo => v as f32,
        _ => mish_gpu::round_to_f16(v as f32),
    }
}

/// Premultiplied pixels with the edge cases on purpose: transparent, opaque, alpha zero
/// with light in it, exact 0.5 and 1, values above 1 in 32 bit mode.
fn image(rng: &mut Rng, depth: Depth) -> Vec<f32> {
    let hi = if depth == Depth::ThirtyTwo { 1.6 } else { 1.0 };
    let mut v = Vec::with_capacity((W * H * 4) as usize);
    for i in 0..W * H {
        let a = match i % 7 {
            0 => 0.0,
            1 | 2 => 1.0,
            _ => rng.unit(),
        };
        let c: [f64; 3] = std::array::from_fn(|_| match rng.next() % 9 {
            0 => 0.0,
            1 => 0.5,
            2 => 1.0,
            _ => rng.unit() * hi,
        });
        let mut px = [c[0] * a, c[1] * a, c[2] * a, a];
        if i % 23 == 5 {
            // Luminescent: light with zero alpha.
            px = [c[0] * 0.5, c[1] * 0.5, c[2] * 0.5, 0.0];
        }
        v.extend(px.map(|x| quantize(x, depth)));
    }
    v
}

fn px(v: &[f32], i: usize) -> Rgba {
    [0, 1, 2, 3].map(|k| f64::from(v[i * 4 + k]))
}

struct Tol {
    abs: f64,
    rel: f64,
    delta: f64,
}

fn tol(depth: Depth) -> Tol {
    match depth {
        Depth::Sixteen => Tol {
            abs: 1.0 / 1024.0,
            rel: 0.0,
            delta: 1e-4,
        },
        Depth::ThirtyTwo => Tol {
            abs: 1e-4,
            rel: 1e-4,
            delta: 1e-5,
        },
        Depth::Eight => Tol {
            // One code value (a rounding tie may go either way) plus the half-float
            // storage of the working buffer.
            abs: 1.0 / 255.0 + 1.0 / 2048.0,
            rel: 0.0,
            delta: 1e-4,
        },
    }
}

fn limit(t: &Tol, r: f64) -> f64 {
    t.abs.max(t.rel * r.abs())
}

/// True when the formula moves by more than the tolerance within `delta` of the inputs:
/// each of the twelve input channels is moved by ±delta on its own.
fn jumps(p: &BlendParams, d: Rgba, s: Rgba, m: Rgba, x: u32, y: u32, t: &Tol) -> bool {
    let base = blend(p, d, s, m, x, y);
    let mut inputs = [d, s, m];
    for which in 0..3 {
        for k in 0..4 {
            for sign in [-1.0, 1.0] {
                let keep = inputs[which][k];
                inputs[which][k] = keep + sign * t.delta * keep.abs().max(1.0);
                let o = blend(p, inputs[0], inputs[1], inputs[2], x, y);
                inputs[which][k] = keep;
                if (0..4).any(|c| (o[c] - base[c]).abs() > limit(t, base[c])) {
                    return true;
                }
            }
        }
    }
    false
}

fn params_for(mode: BlendMode, depth: Depth, variant: usize) -> BlendParams {
    let mut p = BlendParams::new(mode);
    p.seed = 0x1234_5678 ^ variant as u32;
    p.clamp = depth != Depth::ThirtyTwo;
    p.quantize8 = depth == Depth::Eight;
    match variant {
        1 => p.preserve_transparency = true,
        2 => p.matte = Some(MatteMode::Alpha),
        3 => p.matte = Some(MatteMode::LumaInverted),
        4 => p.matte = Some(MatteMode::AlphaInverted),
        5 => p.matte = Some(MatteMode::Luma),
        _ => {}
    }
    p
}

fn check_depth(depth: Depth) {
    let Some(mut engine) = common::engine() else {
        return;
    };
    let t = tol(depth);
    let mut rng = Rng(0xB1E4D ^ depth as u64);
    let mut report = Vec::new();
    for (mi, mode) in BlendMode::ALL.into_iter().enumerate() {
        // Every mode plain and with preserve transparency; the four matte kinds rotate
        // over the modes so each appears with many of them.
        for variant in [0, 1, 2 + mi % 4] {
            let p = params_for(mode, depth, variant);
            let below = image(&mut rng, depth);
            let layer = image(&mut rng, depth);
            let matte = image(&mut rng, depth);
            let got = engine
                .blend_images(&p, W, H, &below, &layer, p.matte.map(|_| &matte[..]), depth)
                .expect("blend");
            let mut worst = 0.0f64;
            let mut skipped = 0;
            let mut bad = Vec::new();
            for i in 0..(W * H) as usize {
                let (x, y) = ((i as u32) % W, (i as u32) / W);
                let (d, s, m) = (px(&below, i), px(&layer, i), px(&matte, i));
                let r = blend(&p, d, s, m, x, y);
                let g = px(&got, i);
                let err = (0..4)
                    .map(|k| (g[k] - r[k]).abs() / limit(&t, r[k]))
                    .fold(0.0, f64::max);
                if err <= 1.0 {
                    worst = worst.max(err);
                    continue;
                }
                if jumps(&p, d, s, m, x, y, &t) {
                    skipped += 1;
                    continue;
                }
                bad.push(format!(
                    "({x},{y}) below {d:?} layer {s:?} matte {m:?}: gpu {g:?} cpu {r:?}"
                ));
            }
            assert!(
                bad.is_empty(),
                "{mode:?} variant {variant} at {depth:?}: {} pixels off, first: {}",
                bad.len(),
                bad[0]
            );
            let share = f64::from(skipped) / f64::from(W * H);
            assert!(
                share <= 0.03,
                "{mode:?} variant {variant}: {skipped} pixels at a discontinuity, too many"
            );
            report.push((mode, variant, worst, skipped));
        }
    }
    let total_skipped: u32 = report.iter().map(|r| r.3).sum();
    let worst = report.iter().map(|r| r.2).fold(0.0, f64::max);
    eprintln!(
        "{depth:?}: {} mode×variant runs of {} pixels, worst error {:.3} of the tolerance, {} pixels at discontinuities",
        report.len(),
        W * H,
        worst,
        total_skipped
    );
}

#[test]
fn every_mode_matches_the_formula_in_16_bit() {
    check_depth(Depth::Sixteen);
}

#[test]
fn every_mode_matches_the_formula_in_32_bit() {
    check_depth(Depth::ThirtyTwo);
}

#[test]
fn every_mode_matches_the_formula_in_8_bit() {
    check_depth(Depth::Eight);
}
