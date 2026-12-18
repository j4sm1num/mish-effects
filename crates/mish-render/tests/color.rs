// SPDX-License-Identifier: GPL-3.0-only
//! Color management on the GPU against the same conversion on the CPU (the ocio crate).
//!
//! Tolerance: 1e-3 relative, 1e-3 absolute below 1. That is what the ocio crate promises
//! for its WGSL against its CPU path, and a tenth of an 8-bit code value.

mod common;

use common::B;
use mish_color::{ACES_1_3, ACES_2_0, ColorEngine, Conversion, Ocio};
use mish_core::layer::LayerKind;
use mish_core::project::{AlphaMode, BitDepth, Footage};
use mish_core::{Command, Id};
use mish_render::{CancelToken, Engine, Image, Media, Output, RenderSettings};
use std::sync::Arc;

const SIDE: u32 = 64;

/// 16 levels per channel from slightly negative to HDR, every combination: 4096 colors.
fn grid() -> Vec<f32> {
    let levels: Vec<f32> = (0..16)
        .map(|i| {
            if i == 0 {
                -0.05
            } else {
                0.001 * 2f32.powf(i as f32 * 0.95)
            }
        })
        .collect();
    let mut v = Vec::new();
    for r in &levels {
        for g in &levels {
            for b in &levels {
                v.extend_from_slice(&[*r, *g, *b, 1.0]);
            }
        }
    }
    v
}

/// Values in 0..1 for LUTs.
fn unit_grid() -> Vec<f32> {
    let mut v = Vec::new();
    for i in 0..SIDE * SIDE {
        let f = |k: u32| ((i * k) % 997) as f32 / 996.0;
        v.extend_from_slice(&[f(7), f(13), f(31), 1.0]);
    }
    v
}

struct OneImage(Arc<Image>);

impl Media for OneImage {
    fn frame(&self, _item: Id, _seconds: f64) -> Option<Arc<Image>> {
        Some(self.0.clone())
    }
}

/// A 32 bit project whose composition shows `pixels` as footage tagged `space`.
fn footage_frame(
    e: &mut Engine,
    pixels: &[f32],
    working: Option<&str>,
    space: Option<&str>,
) -> mish_render::Frame {
    let mut b = B::new();
    b.depth(BitDepth::ThirtyTwo, false, working);
    let item = b.p().peek_id();
    let mut f = Footage::file("/frames/test.exr");
    f.alpha = AlphaMode::Premultiplied;
    f.color_space = space.map(str::to_owned);
    b.ap(Command::AddFootage {
        id: item,
        name: "grid".into(),
        parent: None,
        footage: f,
    });
    let c = b.comp(SIDE, SIDE, [0.0; 3]);
    b.layer(c, LayerKind::Footage { item }, [0.0, 0.0]);
    let media = OneImage(Arc::new(Image {
        width: SIDE,
        height: SIDE,
        pixels: pixels.to_vec(),
    }));
    e.render(
        b.p(),
        c,
        mish_core::Time::ZERO,
        &RenderSettings::default(),
        &media,
        &CancelToken::new(),
    )
    .expect("render")
}

fn compare(label: &str, gpu: &[f32], cpu: &[f32]) {
    let mut worst = (0.0f32, 0usize);
    for (i, (g, c)) in gpu.iter().zip(cpu).enumerate() {
        let err = (g - c).abs() / c.abs().max(1.0);
        if err > worst.0 {
            worst = (err, i);
        }
    }
    let i = worst.1 / 4 * 4;
    eprintln!(
        "{label}: worst relative error {:.2e} at gpu {:?} cpu {:?}",
        worst.0,
        &gpu[i..i + 4],
        &cpu[i..i + 4]
    );
    assert!(worst.0 <= 1e-3, "{label}: {:.2e}", worst.0);
}

fn output_f32(e: &mut Engine, frame: &mish_render::Frame, conv: Conversion) -> Vec<f32> {
    let out = Output {
        format: wgpu::TextureFormat::Rgba32Float,
        conversion: Some(conv),
        encode_srgb: false,
        straight_alpha: true,
        look: Default::default(),
    };
    let t = e.output(frame, &out).expect("output");
    e.gpu().read_texture_rgba_f32(&t).expect("read")
}

#[test]
fn display_transforms_of_aces_1_3_and_2_0_match_the_cpu() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let input = grid();
    let ocio = Ocio::new();
    for config in [ACES_1_3, ACES_2_0] {
        let frame = footage_frame(&mut e, &input, Some("ACEScg"), Some("ACEScg"));
        // The frame is the footage itself: no conversion, no filtering.
        assert_eq!(
            e.read_f32(&frame).unwrap(),
            input,
            "{config}: footage passes through"
        );
        let (display, view) = ocio.default_display_view(config).unwrap();
        let conv = Conversion::Display {
            config: config.into(),
            from: "ACEScg".into(),
            display: display.clone(),
            view: view.clone(),
        };
        let gpu = output_f32(&mut e, &frame, conv.clone());
        let mut cpu = input.clone();
        ocio.apply(&conv, &mut cpu).unwrap();
        compare(&format!("{config} {display} / {view}"), &gpu, &cpu);
    }
}

#[test]
fn footage_is_converted_into_the_working_space() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let ocio = Ocio::new();
    let srgb = ocio
        .spaces(ACES_2_0)
        .unwrap()
        .into_iter()
        .find(|s| s.starts_with("sRGB Encoded Rec.709"))
        .expect("an sRGB space in the config");
    let input = unit_grid();
    let frame = footage_frame(&mut e, &input, Some("ACEScg"), Some(&srgb));
    let gpu = e.read_f32(&frame).unwrap();
    let mut cpu = input.clone();
    ocio.apply(
        &Conversion::Spaces {
            config: ACES_2_0.into(),
            from: srgb.clone(),
            to: "ACEScg".into(),
        },
        &mut cpu,
    )
    .unwrap();
    compare(&format!("{srgb} to ACEScg"), &gpu, &cpu);
}

#[test]
fn a_cube_lut_on_the_gpu_matches_the_cpu() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("mish-lut-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("look.cube");
    let n = 17;
    let mut text = format!("TITLE \"test\"\nLUT_3D_SIZE {n}\n");
    for b in 0..n {
        for g in 0..n {
            for r in 0..n {
                let [r, g, b] = [r, g, b].map(|v| v as f64 / (n - 1) as f64);
                text += &format!("{:.6} {:.6} {:.6}\n", r * r, g.sqrt(), (r + b) / 2.0);
            }
        }
    }
    std::fs::write(&path, text).unwrap();
    let input = unit_grid();
    let frame = footage_frame(&mut e, &input, None, None);
    let conv = Conversion::Lut {
        path: path.clone(),
        inverse: false,
    };
    let gpu = output_f32(&mut e, &frame, conv.clone());
    let mut cpu = input.clone();
    Ocio::new().apply(&conv, &mut cpu).unwrap();
    compare("17³ cube LUT", &gpu, &cpu);
    std::fs::remove_file(&path).ok();
    std::fs::remove_dir(&dir).ok();
}
