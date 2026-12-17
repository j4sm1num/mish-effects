// SPDX-License-Identifier: GPL-3.0-only
//! GPU test: needs an adapter. On CI Linux this is lavapipe, on Windows WARP.

use mish_core::{Comp, CompSettings, FrameRate, Time};
use mish_gpu::{AdapterChoice, Gpu};
use mish_render::{Renderer, render_frame_rgba8};

#[test]
fn background_reaches_the_png_exactly() {
    let gpu = match Gpu::new_headless(AdapterChoice::Auto) {
        Ok(g) => g,
        Err(e) if std::env::var_os("MISH_REQUIRE_GPU").is_none() => {
            eprintln!("skipping: {e} (set MISH_REQUIRE_GPU=1 to fail instead)");
            return;
        }
        Err(e) => panic!("{e}"),
    };
    eprintln!("adapter: {}", gpu.describe());
    let s = mish_core::time::FLICKS_PER_SECOND;
    let comp = Comp::new(CompSettings {
        width: 64,
        height: 48,
        pixel_aspect: [1, 1],
        frame_rate: FrameRate::FPS_30,
        duration: Time(s),
        start_time: Time::ZERO,
        background: [14.0 / 255.0, 42.0 / 255.0, 43.0 / 255.0],
        motion_blur: Default::default(),
    });
    let renderer = Renderer::new(&gpu);
    let px = render_frame_rgba8(&gpu, &renderer, &comp, 0).unwrap();
    assert_eq!(px.len(), 64 * 48 * 4);
    for p in px.chunks(4) {
        assert_eq!(p, [14, 42, 43, 255]);
    }
}
