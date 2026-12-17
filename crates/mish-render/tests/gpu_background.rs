// SPDX-License-Identifier: GPL-3.0-only
//! GPU test: needs an adapter. On CI Linux this is lavapipe, on Windows WARP.

use mish_gpu::{AdapterChoice, Gpu};
use mish_project::Project;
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
    let mut project = Project::from_json(include_str!("../../../examples/hello.mish")).unwrap();
    let comp = &mut project.comps[0];
    comp.width = 64;
    comp.height = 48;
    comp.background = [14.0 / 255.0, 42.0 / 255.0, 43.0 / 255.0];
    let renderer = Renderer::new(&gpu);
    let px = render_frame_rgba8(&gpu, &renderer, comp, 0).unwrap();
    assert_eq!(px.len(), 64 * 48 * 4);
    for p in px.chunks(4) {
        assert_eq!(p, [14, 42, 43, 255]);
    }
}
