// SPDX-License-Identifier: GPL-3.0-only
//! A region of a composition is the same pixels as that part of the whole frame, whatever
//! draws them, at full and lower resolution.

mod common;

use common::*;
use mish_core::layer::{BlendMode, LayerKind, MatteMode, Switch, TrackMatte, props};
use mish_core::project::MotionBlur;
use mish_core::{Command, Id, Time, Value};
use mish_render::{RenderSettings, region_pixels};

/// Every kind of pass whose result could depend on where the frame's corner is: turned
/// edges, dissolve, a nested composition with mip levels, a collapsed one that needs its
/// own pass, a matte, an adjustment layer, text and motion blur.
fn scene(b: &mut B) -> Id {
    let nested = b.comp(64, 48, [0.0; 3]);
    for i in 0..8 {
        b.solid(
            nested,
            [0.9, 0.5, 0.1, 1.0],
            4,
            48,
            [8.0 * f64::from(i), 0.0],
        );
    }
    let speckled = b.solid(nested, [0.1, 0.6, 0.9, 0.5], 64, 20, [0.0, 10.0]);
    b.ap(Command::SetBlendMode {
        at: speckled,
        mode: BlendMode::Dissolve,
    });
    let c = b.comp(161, 91, [0.1, 0.2, 0.3]);
    b.motion_blur(
        c,
        MotionBlur {
            enabled: true,
            shutter_angle: 180.0,
            shutter_phase: -90.0,
            samples: 8,
        },
    );
    let small = b.layer(c, LayerKind::Comp { item: nested }, [20.0, 10.0]);
    b.set(small, props::SCALE, Value::Vec3([60.0, 60.0, 100.0]));
    b.set(small, props::ROTATION_Z, Value::Scalar(12.0));
    let group = b.layer(c, LayerKind::Comp { item: nested }, [70.0, 30.0]);
    b.ap(Command::SetSwitch {
        at: group,
        switch: Switch::Collapse,
        on: true,
    });
    b.ap(Command::SetBlendMode {
        at: group,
        mode: BlendMode::Screen,
    });
    let noise = b.solid(c, [0.8, 0.1, 0.4, 0.5], 120, 60, [15.5, 20.25]);
    b.ap(Command::SetBlendMode {
        at: noise,
        mode: BlendMode::DancingDissolve,
    });
    let shape = b.solid(c, [1.0; 4], 50, 50, [60.0, 20.0]);
    b.set(shape, props::ROTATION_Z, Value::Scalar(30.0));
    let matted = b.solid(c, [0.2, 0.9, 0.3, 1.0], 161, 91, [0.0, 0.0]);
    b.ap(Command::SetTrackMatte {
        at: matted,
        matte: Some(TrackMatte {
            layer: shape.layer,
            mode: MatteMode::AlphaInverted,
        }),
    });
    b.set(matted, props::OPACITY, Value::Scalar(40.0));
    b.layer(
        c,
        LayerKind::Text {
            text: "Region".into(),
            letters: Default::default(),
        },
        [30.0, 60.0],
    );
    let moving = b.solid(c, [1.0, 1.0, 0.0, 1.0], 10, 10, [0.0, 0.0]);
    b.key(
        moving,
        props::POSITION,
        Time::ZERO,
        Value::Vec3([40.0, 30.0, 0.0]),
    );
    b.key(
        moving,
        props::POSITION,
        Time(2 * S / 30),
        Value::Vec3([100.0, 50.0, 0.0]),
    );
    b.ap(Command::SetSwitch {
        at: moving,
        switch: Switch::MotionBlur,
        on: true,
    });
    let adjust = b.solid(c, [1.0; 4], 60, 60, [50.0, 25.0]);
    b.ap(Command::SetSwitch {
        at: adjust,
        switch: Switch::Adjustment,
        on: true,
    });
    b.ap(Command::SetBlendMode {
        at: adjust,
        mode: BlendMode::Multiply,
    });
    c
}

#[test]
fn a_region_is_that_part_of_the_whole_frame() {
    let Some(mut e) = engine() else {
        return;
    };
    let mut b = B::new();
    let c = scene(&mut b);
    for downsample in [1, 2, 4] {
        let whole = RenderSettings {
            downsample,
            ..RenderSettings::default()
        };
        let (w, full) = render_with(&mut e, b.p(), c, 1, &whole);
        for region in [
            [41, 23, 77, 45],
            [0, 0, 30, 91],
            [120, 60, 900, 900],
            [63, 40, 1, 1],
        ] {
            let part = RenderSettings {
                region: Some(region),
                ..whole.clone()
            };
            let [x0, y0, rw, rh] = region_pixels([161, 91], Some(region), downsample);
            let (pw, px) = render_with(&mut e, b.p(), c, 1, &part);
            assert_eq!((pw, px.len()), (rw, (rw * rh * 4) as usize), "{region:?}");
            for y in 0..rh {
                for x in 0..rw {
                    let (got, want) = (at(&px, pw, x, y), at(&full, w, x0 + x, y0 + y));
                    assert!(
                        close(got, want, 1.0 / 1024.0),
                        "1/{downsample} {region:?} ({x},{y}): {got:?}, whole {want:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_region_covers_whole_render_pixels() {
    let size = [161, 91];
    assert_eq!(region_pixels(size, None, 2), [0, 0, 81, 46]);
    assert_eq!(
        region_pixels(size, Some([41, 23, 10, 10]), 1),
        [41, 23, 10, 10]
    );
    // 41..51 is in pixels 20..26 at half size, 23..33 in 11..17.
    assert_eq!(
        region_pixels(size, Some([41, 23, 10, 10]), 2),
        [20, 11, 6, 6]
    );
    // Cut at the composition's edge; one that misses it means the whole frame.
    assert_eq!(
        region_pixels(size, Some([150, 80, 99, 99]), 1),
        [150, 80, 11, 11]
    );
    assert_eq!(
        region_pixels(size, Some([161, 0, 5, 5]), 1),
        [0, 0, 161, 91]
    );
    assert_eq!(region_pixels(size, Some([3, 3, 0, 5]), 1), [0, 0, 161, 91]);
}

#[test]
fn many_regions_leave_no_textures_behind() {
    let Some(mut e) = engine() else {
        return;
    };
    let mut b = B::new();
    let c = scene(&mut b);
    // Nothing kept but the spare textures.
    e.set_cache_budget(0);
    let mut most = 0;
    for i in 0..12 {
        let part = RenderSettings {
            region: Some([i, i, 60 + i, 40]),
            ..RenderSettings::default()
        };
        render_with(&mut e, b.p(), c, 1, &part);
        if i == 1 {
            most = e.spare_textures();
        }
    }
    assert!(most > 0);
    assert!(
        e.spare_textures() <= most,
        "{} > {most}",
        e.spare_textures()
    );
}
