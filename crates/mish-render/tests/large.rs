// SPDX-License-Identifier: GPL-3.0-only
//! Pictures and compositions larger than one texture: drawn in parts they look as they do
//! drawn whole.
//!
//! Most of it is compared at small sizes, where both ways are open. Tolerance: 2e-4. A
//! part has its own corner, so places in a picture of 1280 pixels are other numbers, good
//! to 6e-5 of a pixel each in 32 bit floats; an edge or the noise between two pixels
//! changes by as much, both ways, with each of the two pictures compared. The sides here
//! halve evenly: at odd ones the two ways are not the same formula.

mod common;

use common::B;
use mish_core::layer::{BlendMode, LayerKind, props};
use mish_core::project::{BitDepth, Footage, MotionBlur};
use mish_core::value::Value;
use mish_core::{Command, Id, LayerRef, Time};
use mish_media::frame::{Family, FrameDesc, packed};
use mish_media::source::Field;
use mish_render::{CancelToken, Engine, Image, LARGEST, Media, NoMedia, Planes, RenderSettings};
use std::sync::Arc;

const TOL: f32 = 2e-4;
/// What counts as large here.
const SIDE: u32 = 256;

struct OneImage(Arc<Image>);

impl Media for OneImage {
    fn frame(&self, _item: Id, _seconds: f64) -> Option<Arc<Image>> {
        Some(self.0.clone())
    }
}

fn settings(largest: u32) -> RenderSettings {
    RenderSettings {
        largest,
        ..RenderSettings::default()
    }
}

fn frame(e: &mut Engine, b: &B, c: Id, largest: u32, media: &dyn Media) -> Vec<f32> {
    e.set_largest(largest);
    let s = settings(largest);
    let f = e
        .render(b.p(), c, Time::ZERO, &s, media, &CancelToken::new())
        .expect("render");
    e.read_f32(&f).expect("read")
}

fn same(got: &[f32], want: &[f32], tol: f32, what: &str) {
    assert_eq!(got.len(), want.len(), "{what}");
    assert!(want.iter().any(|v| *v > 0.1), "{what}: something is there");
    let far = got.iter().zip(want).map(|(g, w)| (g - w).abs());
    let (i, d) = far
        .enumerate()
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .expect("pixels");
    assert!(d <= tol, "{what}: value {i} is {}, not {}", got[i], want[i]);
}

fn footage(b: &mut B, c: Id) -> LayerRef {
    let item = b.p().peek_id();
    b.ap(Command::AddFootage {
        id: item,
        name: "f".into(),
        parent: None,
        footage: Footage::file("/f.png"),
    });
    b.layer(c, LayerKind::Footage { item }, [0.0, 0.0])
}

fn place(b: &mut B, l: LayerRef, scale: f64, turn: f64, pos: [f64; 2]) {
    b.set(l, props::SCALE, Value::Vec3([scale, scale, 100.0]));
    b.set(l, props::ROTATION_Z, Value::Scalar(turn));
    b.set(l, props::POSITION, Value::Vec3([pos[0], pos[1], 0.0]));
}

/// Scale in percent, angle and position: whole, a part, at an angle, off the frame.
const PLACES: [(f64, f64, [f64; 2]); 6] = [
    (10.0, 0.0, [0.0, 0.0]),
    (100.0, 0.0, [-611.0, -405.0]),
    (100.0, 0.0, [20.0, 10.0]),
    (55.0, 30.0, [-60.25, -101.5]),
    (230.0, 0.0, [-1000.0, -600.0]),
    (37.0, -75.0, [-40.0, 60.0]),
];

fn noise(d: &FrameDesc) -> Vec<u8> {
    let mut rng = common::Rng(7);
    let len = d.payload_len().expect("a layout");
    (0..len).map(|_| rng.next() as u8).collect()
}

#[test]
fn footage_in_parts_is_the_same_picture() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    b.depth(BitDepth::ThirtyTwo, false, None);
    let c = b.comp(64, 48, [0.0; 3]);
    let l = footage(&mut b, c);
    let mut images = Vec::new();
    let d = packed(1280, 768, Family::Yuv, 8, false, [1, 1]);
    let data = noise(&d);
    for turn in [0, 90, 180, 270] {
        let p = Planes::new(&d, &data, turn, None).expect("a frame");
        images.push((format!("turned {turn}"), p));
    }
    let p = Planes::new(&d, &data, 0, Some(Field::Bottom)).expect("a frame");
    images.push(("one field".into(), p));
    let d = packed(1280, 768, Family::Gbr, 8, true, [0, 0]);
    let p = Planes::new(&d, &noise(&d), 0, None).expect("a frame");
    images.push(("rgb".into(), p));
    let whole = images[0].1.to_rgba().expect("a picture");
    let mut images: Vec<_> = images
        .into_iter()
        .map(|(n, p)| (n, Image::from_planes(p).expect("a picture")))
        .collect();
    images.push(("floats".into(), whole));
    for (name, img) in images {
        let media = OneImage(Arc::new(img));
        let mut pieces = 0;
        for (scale, turn, pos) in PLACES {
            place(&mut b, l, scale, turn, pos);
            let want = frame(&mut e, &b, c, LARGEST, &media);
            let before = e.stats.uploads;
            let got = frame(&mut e, &b, c, SIDE, &media);
            pieces += e.stats.uploads - before;
            same(&got, &want, TOL, &format!("{name}, {scale} % at {turn}°"));
        }
        assert!(pieces as usize > 2 * PLACES.len(), "in parts");
        // A step to the side does not bring it here again.
        place(&mut b, l, 100.0, 0.0, [-620.0, -405.0]);
        frame(&mut e, &b, c, SIDE, &media);
        let before = e.stats.uploads;
        place(&mut b, l, 100.0, 0.0, [-621.0, -405.0]);
        let s = settings(SIDE);
        e.render(b.p(), c, Time::ZERO, &s, &media, &CancelToken::new())
            .expect("render");
        assert_eq!(e.stats.uploads, before);
    }
}

/// A composition with colours, an angle, and dissolve, whose noise lies on its pixels.
fn busy(b: &mut B, w: u32, h: u32) -> Id {
    let c = b.comp(w, h, [0.1, 0.2, 0.3]);
    let mut rng = common::Rng(3);
    for i in 0..24 {
        let color = [rng.unit(), rng.unit(), rng.unit(), 0.8];
        let pos = [
            rng.unit() * f64::from(w) * 0.9,
            rng.unit() * f64::from(h) * 0.9,
        ];
        let l = b.solid(c, color, 90, 60, pos);
        b.set(l, props::ROTATION_Z, Value::Scalar(rng.unit() * 90.0));
        if i % 6 == 0 {
            b.ap(Command::SetBlendMode {
                at: l,
                mode: BlendMode::Dissolve,
            });
        }
    }
    c
}

#[test]
fn a_nested_composition_in_parts_is_the_same_picture() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    b.depth(BitDepth::ThirtyTwo, false, None);
    let big = busy(&mut b, 1280, 768);
    let middle = b.comp(1024, 1024, [0.0; 3]);
    b.layer(middle, LayerKind::Comp { item: big }, [-64.0, 32.0]);
    let c = b.comp(64, 48, [0.0; 3]);
    for item in [big, middle] {
        let l = b.layer(c, LayerKind::Comp { item }, [0.0, 0.0]);
        for (scale, turn, pos) in PLACES {
            place(&mut b, l, scale, turn, pos);
            let want = frame(&mut e, &b, c, LARGEST, &NoMedia);
            let got = frame(&mut e, &b, c, SIDE, &NoMedia);
            same(&got, &want, TOL, &format!("{item}, {scale} % at {turn}°"));
        }
        // Coarser frames see it through its own render pixels.
        place(&mut b, l, 100.0, 0.0, [-100.0, -70.0]);
        let mut both = [LARGEST, SIDE].map(|largest| {
            e.set_largest(largest);
            let s = RenderSettings {
                downsample: 2,
                ..settings(largest)
            };
            let f = e
                .render(b.p(), c, Time::ZERO, &s, &NoMedia, &CancelToken::new())
                .expect("render");
            e.read_f32(&f).expect("read")
        });
        let got = std::mem::take(&mut both[1]);
        same(&got, &both[0], TOL, "at half resolution");
        b.ap(Command::RemoveLayer { at: l });
    }
}

#[test]
fn a_frame_read_in_parts_is_the_same_frame() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    b.depth(BitDepth::ThirtyTwo, false, None);
    let c = busy(&mut b, 333, 201);
    let mb = MotionBlur {
        enabled: true,
        ..MotionBlur::default()
    };
    b.motion_blur(c, mb);
    for downsample in [1, 2] {
        let mut read = |largest| {
            e.set_largest(largest);
            let s = RenderSettings {
                downsample,
                ..settings(largest)
            };
            let f = e.render_output_f32(b.p(), c, 0, &s, &NoMedia);
            let png = e.render_rgba8(b.p(), c, 0, &s, &NoMedia);
            (f.expect("floats"), png.expect("bytes"))
        };
        let (want, want8) = read(LARGEST);
        let (got, got8) = read(64);
        assert_eq!((got.0, got.1), (want.0, want.1));
        same(&got.2, &want.2, TOL, "floats");
        assert_eq!((got8.0, got8.1), (want8.0, want8.1));
        // A value may lie where a code value ends.
        let far = |(g, w): (&u8, &u8)| g.abs_diff(*w);
        assert!(
            got8.2.iter().zip(&want8.2).map(far).max() <= Some(1),
            "bytes"
        );
    }
}

/// A real one: 20 000 pixels a side is more than any texture of Direct3D 12 has. Drawn a
/// twentieth as large it is the picture made smaller beforehand by plain means.
#[test]
fn a_picture_of_20_000_pixels_is_the_small_one() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let (w, h) = (20_000u32, 10_000u32);
    let wave = |x: f64, y: f64| 0.5 + 0.2 * (x * 0.0007).sin() + 0.25 * (y * 0.0011).cos();
    let d = packed(w, h, Family::Gray, 8, false, [0, 0]);
    let mut d = d;
    d.color.range = mish_media::frame::code::RANGE_FULL;
    // Rows of eight pixels are alike: it is quicker made.
    let mut data = Vec::with_capacity(w as usize * h as usize);
    for y in 0..h / 8 {
        let row: Vec<u8> = (0..w)
            .map(|x| (wave(f64::from(x), f64::from(y * 8 + 4)) * 255.0).round() as u8)
            .collect();
        for _ in 0..8 {
            data.extend_from_slice(&row);
        }
    }
    let k = 20;
    let small: Vec<f32> = (0..h / k)
        .flat_map(|y| (0..w / k).map(move |x| (x, y)))
        .flat_map(|(x, y)| {
            let mid = |v: u32| f64::from(v * k + k / 2);
            let v = wave(mid(x), mid(y)) as f32;
            [v, v, v, 1.0]
        })
        .collect();
    let planes = Planes::new(&d, &data, 0, None).expect("a frame");
    drop(data);
    let large = OneImage(Arc::new(Image::from_planes(planes).expect("a picture")));
    let small = OneImage(Arc::new(Image::new(w / k, h / k, small)));

    let mut b = B::new();
    b.depth(BitDepth::ThirtyTwo, false, None);
    let c = b.comp(w / k, h / k, [0.0; 3]);
    let l = footage(&mut b, c);
    let want = frame(&mut e, &b, c, LARGEST, &small);
    place(&mut b, l, 100.0 / f64::from(k), 0.0, [0.0, 0.0]);
    let got = frame(&mut e, &b, c, LARGEST, &large);
    // Not at the very edge, where the larger picture is filtered with what is around it.
    let inside = |px: &[f32]| -> Vec<f32> {
        let row = (w / k) as usize * 4;
        px.chunks_exact(row)
            .skip(2)
            .take((h / k) as usize - 4)
            .flat_map(|r| r[8..row - 8].to_vec())
            .collect()
    };
    // Half a code value of eight bits: the picture has no more.
    same(&inside(&got), &inside(&want), 0.5 / 255.0, "small");

    // And at its own size, its far corner.
    place(
        &mut b,
        l,
        100.0,
        0.0,
        [
            f64::from(w / k) - f64::from(w),
            f64::from(h / k) - f64::from(h),
        ],
    );
    let got = frame(&mut e, &b, c, LARGEST, &large);
    let at = |x: u32, y: u32| got[((y * (w / k) + x) * 4) as usize];
    for (x, y) in [(0, 0), (500, 250), (999, 499)] {
        let (px, py) = (w - w / k + x, h - h / k + y);
        let v = wave(f64::from(px), f64::from(py / 8 * 8 + 4)) as f32;
        assert!((at(x, y) - v).abs() <= 0.51 / 255.0, "{x}, {y}");
    }
}
