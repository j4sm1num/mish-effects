// SPDX-License-Identifier: GPL-3.0-only
//! What a pass writes into a 16 bit texture is rounded to the nearest half on every driver.
//!
//! Left to the driver, Apple M5 cuts the rest off. The error then always goes one way and
//! adds up from pass to pass.

mod common;

use mish_render::Depth;
use mish_render::blend::{BlendMode, BlendParams};

#[test]
fn a_pass_rounds_to_the_nearest_half() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let (w, h) = (256u32, 64u32);
    let n = (w * h) as usize;
    let mut rng = common::Rng(0x4A1F);
    // Of every size that a picture has: from the smallest halves to far above white.
    let mut values: Vec<f32> = (0..n * 3)
        .map(|i| (rng.unit() * f64::from((i as i32 % 28) - 18).exp2()) as f32)
        .collect();
    // Halves themselves, values in the middle between two, and one bit to either side.
    for (i, v) in values.iter_mut().enumerate().take(n) {
        let half = v.to_bits() & 0xffff_e000;
        *v = f32::from_bits(match i % 5 {
            0 => half,
            1 => half | 0x1000,
            2 => half | 0x0fff,
            3 => half | 0x1001,
            _ => half | 0x1fff,
        });
    }
    let layer: Vec<f32> = values
        .chunks_exact(3)
        .flat_map(|c| [c[0], c[1], c[2], 1.0])
        .collect();
    let below = vec![0.0; n * 4];
    // An opaque layer over nothing: the pass has only to write what it read.
    let mut p = BlendParams::new(BlendMode::Normal);
    p.clamp = false;
    let got = e
        .blend_images(&p, w, h, &below, &layer, None, Depth::Sixteen)
        .expect("blend");
    let smallest = 2.0f32.powi(-14);
    for (g, v) in got.iter().zip(&layer) {
        if *v < smallest {
            // A driver may take these for zero.
            assert!((g - v).abs() <= smallest, "{v:e} became {g:e}");
            continue;
        }
        let want = mish_gpu::round_to_f16(*v);
        assert_eq!(*g, want, "{v:e} ({:#010x})", v.to_bits());
    }
}
