// SPDX-License-Identifier: GPL-3.0-only
//! GPU test: needs an adapter. On CI Linux this is lavapipe, on Windows WARP.

mod common;

use mish_core::project::{Item, ItemKind};
use mish_core::{Comp, CompSettings, FrameRate, Id, Project, Time};
use mish_render::{NoMedia, RenderSettings};

#[test]
fn background_reaches_the_png_exactly() {
    let Some(mut engine) = common::engine() else {
        return;
    };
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
    let mut p = Project::new();
    p.items.insert(
        Id(1),
        Item {
            name: "Main".into(),
            parent: None,
            kind: ItemKind::Comp(comp),
        },
    );
    p.next_id = 2;
    let (w, h, px) = engine
        .render_rgba8(&p, Id(1), 0, &RenderSettings::default(), &NoMedia)
        .unwrap();
    assert_eq!((w, h), (64, 48));
    for c in px.chunks(4) {
        assert_eq!(c, [14, 42, 43, 255]);
    }
}
