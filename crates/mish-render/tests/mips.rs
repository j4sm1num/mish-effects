// SPDX-License-Identifier: GPL-3.0-only
//! Pictures made smaller, whatever their sides are.
//!
//! The formula: a ramp stays the same ramp. A level of a picture holds the mean of what
//! each of its pixels covers, the mean of a straight line is its middle, and what lies
//! between two pixels of a level is on the line again. So wherever the picture's edge is
//! not near, the frame shows the ramp at the place its pixel looks at, at every scale.
//!
//! One thing is not exact: a pixel of an odd side of `n` is shared by two of the level
//! below it, and it has one value, not a slope. The two parts at the ends of what a pixel
//! covers are off in opposite directions, by up to 1 / 2n of a pixel in all, which is
//! 1 / 2n² of the ramp. The test allows that for every odd side on the way, and 1e-4.

mod common;

use common::B;
use mish_core::layer::{LayerKind, props};
use mish_core::project::{BitDepth, Footage};
use mish_core::value::Value;
use mish_core::{Command, Id, Time};
use mish_render::{CancelToken, Engine, Image, Media, RenderSettings};
use std::sync::Arc;

struct OneImage(Arc<Image>);

impl Media for OneImage {
    fn frame(&self, _item: Id, _seconds: f64) -> Option<Arc<Image>> {
        Some(self.0.clone())
    }
}

/// A picture of `w` × `h` drawn `to` pixels large; red goes from 0 to 1 across it, green
/// down it, blue is 1 everywhere.
fn ramp(e: &mut Engine, [w, h]: [u32; 2], to: [u32; 2]) -> Vec<f32> {
    let mut px = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let at = |i: u32, n: u32| (i as f32 + 0.5) / n as f32;
            px.extend([at(x, w), at(y, h), 1.0, 1.0]);
        }
    }
    let mut b = B::new();
    b.depth(BitDepth::ThirtyTwo, false, None);
    let item = b.p().peek_id();
    b.ap(Command::AddFootage {
        id: item,
        name: "ramp".into(),
        parent: None,
        footage: Footage::file("/ramp.exr"),
    });
    let c = b.comp(to[0], to[1], [0.0; 3]);
    let l = b.layer(c, LayerKind::Footage { item }, [0.0, 0.0]);
    let scale = |i: usize| 100.0 * f64::from(to[i]) / f64::from([w, h][i]);
    b.set(l, props::SCALE, Value::Vec3([scale(0), scale(1), 100.0]));
    let media = OneImage(Arc::new(Image::new(w, h, px)));
    let s = RenderSettings::default();
    let f = e
        .render(b.p(), c, Time::ZERO, &s, &media, &CancelToken::new())
        .expect("render");
    e.read_f32(&f).expect("read")
}

#[test]
fn a_ramp_is_the_same_ramp_at_every_size() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut checked = 0;
    for from in [
        [64, 64],
        [45, 45],
        [63, 33],
        [101, 7],
        [255, 129],
        [1, 64],
        [77, 1],
        [3, 200],
        [1920, 1080],
        [1001, 999],
    ] {
        for less in [1.0, 2.0, 2.7, 4.0, 7.3, 15.0] {
            // A side of a few pixels stays as it is.
            let to = from.map(|n: u32| match n {
                0..8 => n,
                _ => (f64::from(n) / less).round() as u32,
            });
            let px = ramp(&mut e, from, to);
            // The coarser of the two levels the frame is made from.
            let most = (0..2).map(|i| f64::from(from[i]) / f64::from(to[i]));
            let level = most.fold(1.0, f64::max).log2().ceil() as u32;
            // Nearer to an edge than half a pixel of that level, what is outside counts.
            let inside = |i: usize, n: u32| {
                let side = f64::from(from[i]);
                let half = 0.5 * side / f64::from((from[i] >> level).max(1));
                let q = (f64::from(n) + 0.5) * side / f64::from(to[i]);
                (half - 1e-9..=side - half + 1e-9).contains(&q)
            };
            let off = [0, 1].map(|i| {
                let sides = (0..level).map(|l| from[i] >> l);
                let odd = sides.filter(|n| *n > 1 && n % 2 == 1);
                odd.map(|n| 0.5 / (n as f32 * n as f32)).sum::<f32>()
            });
            for y in (0..to[1]).filter(|y| inside(1, *y)) {
                for x in (0..to[0]).filter(|x| inside(0, *x)) {
                    let i = ((y * to[0] + x) * 4) as usize;
                    let want = [
                        (x as f32 + 0.5) / to[0] as f32,
                        (y as f32 + 0.5) / to[1] as f32,
                        1.0,
                        1.0,
                    ];
                    let off = [off[0], off[1], 0.0, 0.0];
                    for ((g, w), off) in px[i..i + 4].iter().zip(want).zip(off) {
                        assert!(
                            (g - w).abs() < 1e-4 + off,
                            "{from:?} as {to:?} at {x}, {y}: {:?}, not {want:?}",
                            &px[i..i + 4]
                        );
                    }
                    checked += 1;
                }
            }
        }
    }
    println!("{checked} pixels");
    assert!(checked > 100_000);
}
