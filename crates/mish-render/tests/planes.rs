// SPDX-License-Identifier: GPL-3.0-only
//! Decoded planes put together by the shader against the same formulas on the processor.
//!
//! Tolerance: 4e-6 absolute. That is the rounding of a few operations on 32 bit floats
//! near 1, and less than a tenth of a 16-bit code value.

mod common;

use common::B;
use mish_core::layer::{LayerKind, props};
use mish_core::project::{AlphaMode, BitDepth, Footage};
use mish_core::value::Value;
use mish_core::{Command, Id, LayerRef, Time};
use mish_media::frame::{Family, FrameDesc, code, packed};
use mish_media::source::Field;
use mish_render::{CancelToken, Engine, Image, Media, Pixels, Planes, RenderSettings};
use std::sync::Arc;

const TOL: f32 = 4e-6;
/// Odd sides: the last chroma sample stands for one pixel only.
const SIZE: (u32, u32) = (23, 17);

struct OneImage(Arc<Image>);

impl Media for OneImage {
    fn frame(&self, _item: Id, _seconds: f64) -> Option<Arc<Image>> {
        Some(self.0.clone())
    }
}

/// A 32 bit composition as large as the footage in it.
fn project(w: u32, h: u32) -> (B, Id, LayerRef) {
    let mut b = B::new();
    b.depth(BitDepth::ThirtyTwo, false, None);
    let item = b.p().peek_id();
    let mut footage = Footage::file("/f.mov");
    footage.alpha = AlphaMode::Straight;
    b.ap(Command::AddFootage {
        id: item,
        name: "f".into(),
        parent: None,
        footage,
    });
    let c = b.comp(w, h, [0.0; 3]);
    let l = b.layer(c, LayerKind::Footage { item }, [0.0, 0.0]);
    (b, c, l)
}

fn show(e: &mut Engine, b: &B, c: Id, media: &OneImage) -> Vec<f32> {
    let s = RenderSettings::default();
    let f = e
        .render(b.p(), c, Time::ZERO, &s, media, &CancelToken::new())
        .expect("render");
    e.read_f32(&f).expect("read")
}

/// Noise over every code, or a little past 0..1 for floats, with gaps between the rows.
fn noise(mut d: FrameDesc, gap: u64) -> (FrameDesc, Vec<u8>) {
    let bps = d.bytes_per_sample();
    let mut offset = gap;
    for p in &mut d.planes {
        p.offset = offset;
        p.stride += gap * bps as u64;
        offset += p.stride * u64::from(p.height);
    }
    let mut data = vec![0xa5u8; offset as usize];
    let mut state = 0x1234_5678u32;
    for p in &d.planes {
        for y in 0..u64::from(p.height) {
            for x in 0..p.width as usize {
                state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                let v = state >> 16;
                let i = (p.offset + y * p.stride) as usize + x * bps;
                match bps {
                    1 => data[i] = (v & 0xff) as u8,
                    2 => {
                        let v = (v & ((1 << d.bits) - 1)) as u16;
                        data[i..i + 2].copy_from_slice(&v.to_le_bytes());
                    }
                    _ => {
                        let v = v as f32 / 65535.0 * 1.4 - 0.2;
                        data[i..i + 4].copy_from_slice(&v.to_le_bytes());
                    }
                }
            }
        }
    }
    (d, data)
}

fn compare(e: &mut Engine, d: &FrameDesc, data: &[u8], turn: u16, field: Option<Field>) {
    let what = format!("{d:?} turned {turn}, {field:?}");
    let planes = Planes::new(d, data, turn, field).expect("a frame");
    let want = planes.to_rgba().expect("a picture");
    let got = Image::from_planes(planes).expect("a picture");
    assert!(matches!(got.pixels(), Pixels::Planes(_)), "{what}");
    assert_eq!((got.width, got.height), (want.width, want.height), "{what}");
    let (b, c, _) = project(want.width, want.height);
    let want = show(e, &b, c, &OneImage(Arc::new(want)));
    let got = show(e, &b, c, &OneImage(Arc::new(got)));
    assert!(want.iter().any(|v| *v > 0.1), "{what}: something is there");
    for (i, (g, w)) in got.iter().zip(&want).enumerate() {
        assert!((g - w).abs() <= TOL, "{what}: value {i} is {g}, not {w}");
    }
}

#[test]
fn every_layout_looks_as_the_processor_makes_it() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let (w, h) = SIZE;
    let mut n = 0;
    for bits in [8, 10, 12, 16, 32] {
        for alpha in [false, true] {
            for range in [0, code::RANGE_LIMITED, code::RANGE_FULL] {
                let mut all = vec![
                    packed(w, h, Family::Gray, bits, alpha, [0, 0]),
                    packed(w, h, Family::Gbr, bits, alpha, [0, 0]),
                ];
                for shift in [[0, 0], [1, 0], [1, 1], [2, 0], [2, 2], [0, 1]] {
                    all.push(packed(w, h, Family::Yuv, bits, alpha, shift));
                }
                for (i, mut d) in all.into_iter().enumerate() {
                    d.color.range = range;
                    d.color.matrix = code::MATRIX_BT709;
                    let (d, data) = noise(d, (i as u64 % 3) * 5);
                    compare(&mut e, &d, &data, 0, None);
                    n += 1;
                }
            }
        }
    }
    println!("{n} layouts");
}

#[test]
fn matrices_and_places_of_chroma() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let (w, h) = SIZE;
    for matrix in 0..=10 {
        let mut d = packed(w, h, Family::Yuv, 10, false, [1, 1]);
        d.color.matrix = matrix;
        let (d, data) = noise(d, 0);
        compare(&mut e, &d, &data, 0, None);
    }
    for location in 0..=6 {
        let mut d = packed(w, h, Family::Yuv, 8, false, [1, 1]);
        d.color.chroma_location = location;
        let (d, data) = noise(d, 0);
        compare(&mut e, &d, &data, 0, None);
    }
}

#[test]
fn turned_frames_and_single_fields() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let (w, h) = SIZE;
    for (w, h) in [(w, h), (w, h + 1), (w, 1)] {
        let d = packed(w, h, Family::Yuv, 8, true, [1, 1]);
        let (d, data) = noise(d, 0);
        for turn in [0, 90, 180, 270] {
            for field in [None, Some(Field::Top), Some(Field::Bottom)] {
                compare(&mut e, &d, &data, turn, field);
            }
        }
    }
}

/// Rows that do not start on a whole sample cannot go to a texture as they are.
#[test]
fn crooked_rows_are_put_together_here() {
    let (w, h) = SIZE;
    let mut d = packed(w, h, Family::Yuv, 10, false, [1, 1]);
    let mut offset = 1;
    for p in &mut d.planes {
        p.offset = offset;
        p.stride += 1;
        offset += p.stride * u64::from(p.height);
    }
    let data = vec![1u8; offset as usize];
    let planes = Planes::new(&d, &data, 90, None).expect("a frame");
    let img = Image::from_planes(planes).expect("a picture");
    assert!(matches!(img.pixels(), Pixels::Rgba(_)));
    assert_eq!((img.width, img.height), (h, w));
    assert!(Planes::new(&d, &data[..data.len() / 2], 0, None).is_none());
}

/// The same picture goes to the graphics card once, whatever its layer does; another one
/// goes there, and a limit of the cache is kept.
#[test]
fn a_still_is_brought_to_the_graphics_card_once() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let (w, h) = SIZE;
    let picture = |bits| {
        let (d, data) = noise(packed(w, h, Family::Yuv, bits, false, [1, 1]), 0);
        let planes = Planes::new(&d, &data, 0, None).expect("a frame");
        OneImage(Arc::new(Image::from_planes(planes).expect("a picture")))
    };
    let (still, other) = (picture(8), picture(10));
    let (mut b, c, l) = project(w, h);
    let first = show(&mut e, &b, c, &still);
    for i in 1..5 {
        b.set(l, props::OPACITY, Value::Scalar(100.0 - f64::from(i)));
        assert_ne!(show(&mut e, &b, c, &still), first, "the edit shows");
    }
    assert_eq!(e.stats.uploads, 1);
    b.set(l, props::OPACITY, Value::Scalar(50.0));
    show(&mut e, &b, c, &other);
    assert_eq!(e.stats.uploads, 2);
    // Without room to keep it, it is brought again and looks the same.
    e.clear_cache();
    e.set_cache_budget(1);
    b.set(l, props::OPACITY, Value::Scalar(100.0));
    assert_eq!(show(&mut e, &b, c, &still), first);
    assert_eq!(e.stats.uploads, 3);
}
