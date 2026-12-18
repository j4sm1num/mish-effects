// SPDX-License-Identifier: GPL-3.0-only
//! A viewer's look, applied on output: one channel as opaque grey, and exposure in stops
//! on linear light.

mod common;

use common::*;
use mish_core::Time;
use mish_render::{CancelToken, Channel, Look, NoMedia, Output, RenderSettings};

fn shown(e: &mut mish_render::Engine, b: &B, comp: mish_core::Id, look: Look) -> Vec<f32> {
    // The alpha channel is looked at without the background, as a viewer does.
    let settings = RenderSettings {
        transparent: look.channel == Channel::Alpha,
        ..RenderSettings::default()
    };
    let f = e
        .render(
            b.p(),
            comp,
            Time::ZERO,
            &settings,
            &NoMedia,
            &CancelToken::new(),
        )
        .expect("render");
    let mut out =
        Output::for_project(b.p(), e.color(), wgpu::TextureFormat::Rgba32Float).expect("output");
    out.look = look;
    let t = e.output(&f, &out).expect("output");
    e.gpu().read_texture_rgba_f32(&t).expect("read")
}

fn srgb_to_linear(v: f64) -> f64 {
    if v <= 0.04045 {
        v / 12.92
    } else {
        ((v + 0.055) / 1.055).powf(2.4)
    }
}

fn linear_to_srgb(v: f64) -> f64 {
    if v <= 0.0031308 {
        v * 12.92
    } else {
        1.055 * v.powf(1.0 / 2.4) - 0.055
    }
}

/// A solid on the left half of a transparent composition.
fn scene() -> (B, mish_core::Id) {
    let mut b = B::new();
    let comp = b.comp(8, 4, [0.0; 3]);
    // A solid's anchor is its top left corner.
    b.solid(comp, [0.2, 0.5, 0.8, 1.0], 4, 4, [0.0, 0.0]);
    (b, comp)
}

#[test]
fn one_channel_shows_as_opaque_grey() {
    let Some(mut e) = engine() else { return };
    let (b, comp) = scene();
    let plain = shown(&mut e, &b, comp, Look::default());
    assert!(close(at(&plain, 8, 1, 1), [0.2, 0.5, 0.8, 1.0], 1e-3));
    for (channel, v) in [
        (Channel::Red, 0.2),
        (Channel::Green, 0.5),
        (Channel::Blue, 0.8),
    ] {
        let px = shown(
            &mut e,
            &b,
            comp,
            Look {
                channel,
                exposure: 0.0,
            },
        );
        let v = v as f32;
        assert!(close(at(&px, 8, 1, 1), [v, v, v, 1.0], 1e-3), "{channel:?}");
    }
    let alpha = shown(
        &mut e,
        &b,
        comp,
        Look {
            channel: Channel::Alpha,
            exposure: 0.0,
        },
    );
    assert!(close(at(&alpha, 8, 1, 1), [1.0; 4], 1e-3));
    // Where nothing covers the composition, alpha is black, and opaque.
    assert!(close(at(&alpha, 8, 6, 1), [0.0, 0.0, 0.0, 1.0], 1e-3));
}

#[test]
fn exposure_scales_light_by_powers_of_two() {
    let Some(mut e) = engine() else { return };
    let (b, comp) = scene();
    for stops in [1.0f64, -2.0] {
        let px = shown(
            &mut e,
            &b,
            comp,
            Look {
                channel: Channel::Rgb,
                exposure: stops as f32,
            },
        );
        let want = [0.2, 0.5, 0.8].map(|v| linear_to_srgb(srgb_to_linear(v) * 2f64.powf(stops)));
        let got = at(&px, 8, 1, 1);
        for i in 0..3 {
            assert!(
                (f64::from(got[i]) - want[i]).abs() < 2e-3,
                "{stops} stops, channel {i}: {} against {}",
                got[i],
                want[i]
            );
        }
        assert!((got[3] - 1.0).abs() < 1e-6, "alpha stays");
    }
}
