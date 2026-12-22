// SPDX-License-Identifier: GPL-3.0-only
//! The compositor on the GPU, checked against values worked out by hand.

mod common;

use common::{B, S, at, close, render, render_with};
use mish_core::layer::{BlendMode, LayerKind, MatteMode, Switch, TrackMatte, props};
use mish_core::project::{BitDepth, MotionBlur};
use mish_core::{Command, Time, Value};
use mish_render::{CancelToken, Latest, NoMedia, RenderError, RenderSettings};

const TOL: f32 = 1.0 / 1024.0;

#[test]
fn solid_edges_are_box_filtered() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(32, 8, [0.0; 3]);
    b.solid(c, [1.0; 4], 10, 8, [5.5, 0.0]);
    let (w, px) = render(&mut e, b.p(), c, 0);
    // The solid covers x from 5.5 to 15.5: pixels 5 and 15 are half covered.
    assert!(close(at(&px, w, 4, 3), [0.0, 0.0, 0.0, 1.0], TOL));
    assert!(
        close(at(&px, w, 5, 3), [0.5, 0.5, 0.5, 1.0], TOL),
        "{:?}",
        at(&px, w, 5, 3)
    );
    assert!(close(at(&px, w, 10, 3), [1.0; 4], TOL));
    assert!(close(at(&px, w, 15, 3), [0.5, 0.5, 0.5, 1.0], TOL));
    assert!(close(at(&px, w, 16, 3), [0.0, 0.0, 0.0, 1.0], TOL));
}

/// A nested composition of one-pixel stripes, shown at 25%.
fn stripes(b: &mut B, scale: f64, rotation: f64) -> mish_core::Id {
    let n = b.comp(64, 64, [0.0; 3]);
    for i in 0..32 {
        b.solid(n, [1.0; 4], 1, 64, [2.0 * f64::from(i), 0.0]);
    }
    let main = b.comp(64, 64, [0.0; 3]);
    let l = b.layer(main, LayerKind::Comp { item: n }, [8.0, 8.0]);
    b.set(l, props::SCALE, Value::Vec3([scale, scale, 100.0]));
    b.set(l, props::ROTATION_Z, Value::Scalar(rotation));
    main
}

#[test]
fn minified_layers_are_filtered_not_aliased() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let main = stripes(&mut b, 25.0, 0.0);
    let (w, px) = render(&mut e, b.p(), main, 0);
    // Each output pixel covers two white and two black source columns.
    for y in 8..24 {
        for x in 8..24 {
            assert!(
                close(at(&px, w, x, y), [0.5, 0.5, 0.5, 1.0], TOL),
                "({x},{y}) {:?}",
                at(&px, w, x, y)
            );
        }
    }
    // Rotated, the mip levels still give an even grey instead of a moiré of 0 and 1.
    let mut b = B::new();
    let main = stripes(&mut b, 25.0, 30.0);
    let (w, px) = render(&mut e, b.p(), main, 0);
    let mut values = Vec::new();
    for y in 14..20 {
        for x in 8..14 {
            values.push(at(&px, w, x, y)[0]);
        }
    }
    let lo = values.iter().copied().fold(f32::MAX, f32::min);
    let hi = values.iter().copied().fold(f32::MIN, f32::max);
    assert!(lo > 0.35 && hi < 0.65, "aliasing: {lo}..{hi}");
}

#[test]
fn track_matte_from_any_layer_in_the_stack() {
    let Some(mut e) = common::engine() else {
        return;
    };
    for (mode, gray, left, right) in [
        (
            MatteMode::Alpha,
            1.0,
            [0.0, 1.0, 0.0, 1.0],
            [1.0, 0.0, 0.0, 1.0],
        ),
        (
            MatteMode::AlphaInverted,
            1.0,
            [1.0, 0.0, 0.0, 1.0],
            [0.0, 1.0, 0.0, 1.0],
        ),
        (
            MatteMode::Luma,
            0.5,
            [0.5, 0.5, 0.0, 1.0],
            [1.0, 0.0, 0.0, 1.0],
        ),
        (
            MatteMode::LumaInverted,
            0.5,
            [0.5, 0.5, 0.0, 1.0],
            [0.0, 1.0, 0.0, 1.0],
        ),
    ] {
        let mut b = B::new();
        let c = b.comp(16, 4, [0.0; 3]);
        // The matte is the bottom layer and its video is off.
        let m = b.solid(c, [gray, gray, gray, 1.0], 8, 4, [0.0, 0.0]);
        b.ap(Command::SetSwitch {
            at: m,
            switch: Switch::Visible,
            on: false,
        });
        b.solid(c, [1.0, 0.0, 0.0, 1.0], 16, 4, [0.0, 0.0]);
        let l = b.solid(c, [0.0, 1.0, 0.0, 1.0], 16, 4, [0.0, 0.0]);
        b.ap(Command::SetTrackMatte {
            at: l,
            matte: Some(TrackMatte {
                layer: m.layer,
                mode,
            }),
        });
        let (w, px) = render(&mut e, b.p(), c, 0);
        assert!(
            close(at(&px, w, 2, 1), left, TOL),
            "{mode:?} left {:?}",
            at(&px, w, 2, 1)
        );
        assert!(
            close(at(&px, w, 12, 1), right, TOL),
            "{mode:?} right {:?}",
            at(&px, w, 12, 1)
        );
    }
}

#[test]
fn preserve_transparency_draws_only_over_opaque_pixels() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let n = b.comp(16, 4, [0.0; 3]);
    b.solid(n, [1.0, 0.0, 0.0, 1.0], 8, 4, [0.0, 0.0]);
    let top = b.solid(n, [0.0, 1.0, 0.0, 1.0], 16, 4, [0.0, 0.0]);
    b.ap(Command::SetPreserveTransparency { at: top, on: true });
    let main = b.comp(16, 4, [0.0, 0.0, 1.0]);
    b.layer(main, LayerKind::Comp { item: n }, [0.0, 0.0]);
    let (w, px) = render(&mut e, b.p(), main, 0);
    assert!(close(at(&px, w, 2, 1), [0.0, 1.0, 0.0, 1.0], TOL));
    assert!(
        close(at(&px, w, 12, 1), [0.0, 0.0, 1.0, 1.0], TOL),
        "{:?}",
        at(&px, w, 12, 1)
    );
}

#[test]
fn collapsed_layers_blend_with_the_outer_composition() {
    let Some(mut e) = common::engine() else {
        return;
    };
    for (collapse, expected) in [(false, 0.5f32), (true, 0.25)] {
        let mut b = B::new();
        let n = b.comp(8, 2, [0.0; 3]);
        let g = b.solid(n, [0.5, 0.5, 0.5, 1.0], 8, 2, [0.0, 0.0]);
        b.ap(Command::SetBlendMode {
            at: g,
            mode: BlendMode::Multiply,
        });
        let main = b.comp(8, 2, [0.5, 0.5, 0.5]);
        let l = b.layer(main, LayerKind::Comp { item: n }, [0.0, 0.0]);
        b.ap(Command::SetSwitch {
            at: l,
            switch: Switch::Collapse,
            on: collapse,
        });
        let (w, px) = render(&mut e, b.p(), main, 0);
        let v = at(&px, w, 3, 1);
        assert!(
            close(v, [expected, expected, expected, 1.0], TOL),
            "collapse {collapse}: {v:?}"
        );
    }
}

#[test]
fn adjustment_layer_applies_its_mode_to_the_layers_below() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(8, 2, [0.5, 0.5, 0.5]);
    let a = b.solid(c, [1.0; 4], 4, 2, [0.0, 0.0]);
    b.ap(Command::SetSwitch {
        at: a,
        switch: Switch::Adjustment,
        on: true,
    });
    b.ap(Command::SetBlendMode {
        at: a,
        mode: BlendMode::Multiply,
    });
    let (w, px) = render(&mut e, b.p(), c, 0);
    assert!(
        close(at(&px, w, 1, 1), [0.25, 0.25, 0.25, 1.0], TOL),
        "{:?}",
        at(&px, w, 1, 1)
    );
    assert!(close(at(&px, w, 6, 1), [0.5, 0.5, 0.5, 1.0], TOL));
}

#[test]
fn motion_blur_spreads_a_moving_edge_over_the_shutter() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(64, 4, [0.0; 3]);
    b.motion_blur(
        c,
        MotionBlur {
            enabled: true,
            shutter_angle: 180.0,
            shutter_phase: -90.0,
            samples: 64,
        },
    );
    let l = b.solid(c, [1.0; 4], 8, 4, [0.0, 0.0]);
    // 30 pixels per frame.
    b.key(l, props::POSITION, Time::ZERO, Value::Vec3([0.0, 0.0, 0.0]));
    b.key(
        l,
        props::POSITION,
        Time(2 * S / 30),
        Value::Vec3([60.0, 0.0, 0.0]),
    );
    b.ap(Command::SetSwitch {
        at: l,
        switch: Switch::MotionBlur,
        on: true,
    });
    let (w, px) = render(&mut e, b.p(), c, 1);
    // The left edge sweeps 22.5..37.5 while the shutter is open; the solid is 8 wide, so
    // the middle of the streak is covered 8/15 of the time.
    let mid = at(&px, w, 33, 1)[0];
    assert!((mid - 8.0 / 15.0).abs() < 0.03, "{mid}");
    assert!(at(&px, w, 18, 1)[0] < TOL && at(&px, w, 48, 1)[0] < TOL);
    let row: Vec<f32> = (20..34).map(|x| at(&px, w, x, 1)[0]).collect();
    assert!(
        row.windows(2).all(|p| p[1] >= p[0] - TOL),
        "the ramp rises: {row:?}"
    );

    // Draft previews and layers without the switch get a hard edge.
    let draft = RenderSettings {
        motion_blur: false,
        ..RenderSettings::default()
    };
    let (w, px) = render_with(&mut e, b.p(), c, 1, &draft);
    assert!(close(at(&px, w, 33, 1), [1.0; 4], TOL));
    assert!(at(&px, w, 28, 1)[0] < TOL);
}

#[test]
fn bit_depth_decides_clamping_and_quantizing() {
    let Some(mut e) = common::engine() else {
        return;
    };
    for (depth, add, normal) in [
        (BitDepth::ThirtyTwo, 1.6f32, 0.4f32),
        (BitDepth::Sixteen, 1.0, 0.4),
        (BitDepth::Eight, 1.0, 102.0 / 255.0),
    ] {
        let mut b = B::new();
        b.depth(depth, false, None);
        let c = b.comp(8, 2, [0.0; 3]);
        b.solid(c, [0.4, 0.4, 0.4, 1.0], 4, 2, [4.0, 0.0]);
        b.solid(c, [0.8, 0.8, 0.8, 1.0], 4, 2, [0.0, 0.0]);
        let top = b.solid(c, [0.8, 0.8, 0.8, 1.0], 4, 2, [0.0, 0.0]);
        b.ap(Command::SetBlendMode {
            at: top,
            mode: BlendMode::Add,
        });
        let (w, px) = render(&mut e, b.p(), c, 0);
        let tol = if depth == BitDepth::ThirtyTwo {
            1e-6
        } else {
            1.0 / 2048.0
        };
        assert!(
            (at(&px, w, 1, 1)[0] - add).abs() <= tol,
            "{depth:?} add {:?}",
            at(&px, w, 1, 1)
        );
        assert!(
            (at(&px, w, 6, 1)[0] - normal).abs() <= tol,
            "{depth:?} normal {:?}",
            at(&px, w, 6, 1)
        );
    }
}

#[test]
fn linear_blending_mixes_light_not_code_values() {
    let Some(mut e) = common::engine() else {
        return;
    };
    for (linear, expected) in [(false, 102u8), (true, 170)] {
        let mut b = B::new();
        b.depth(BitDepth::Sixteen, linear, None);
        let c = b.comp(4, 2, [0.0; 3]);
        let l = b.solid(c, [1.0; 4], 4, 2, [0.0, 0.0]);
        b.set(l, props::OPACITY, Value::Scalar(40.0));
        let (_, _, px) = e
            .render_rgba8(b.p(), c, 0, &RenderSettings::default(), &NoMedia)
            .unwrap();
        assert_eq!(px[0], expected, "linear {linear}");
        assert_eq!(px[3], 255);
    }
}

#[test]
fn nested_composition_follows_layer_time() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let n = b.comp(4, 2, [0.0; 3]);
    let fade = b.solid(n, [1.0; 4], 4, 2, [0.0, 0.0]);
    b.key(fade, props::OPACITY, Time::ZERO, Value::Scalar(0.0));
    b.key(fade, props::OPACITY, Time(S), Value::Scalar(100.0));
    let main = b.comp(4, 2, [0.0; 3]);
    let l = b.layer(main, LayerKind::Comp { item: n }, [0.0, 0.0]);
    // Starts half a second later, so frame 30 (1 s) shows the nested comp at 0.5 s.
    b.ap(Command::SetTiming {
        at: l,
        in_point: Time::ZERO,
        out_point: Time(2 * S),
        start_time: Time(S / 2),
        stretch: mish_core::layer::Stretch { num: 1, den: 1 },
    });
    let (w, px) = render(&mut e, b.p(), main, 30);
    assert!(
        close(at(&px, w, 1, 1), [0.5, 0.5, 0.5, 1.0], TOL),
        "{:?}",
        at(&px, w, 1, 1)
    );
}

#[test]
fn editing_the_top_layer_reuses_the_layers_below() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(64, 64, [0.1, 0.1, 0.1]);
    for i in 0..5 {
        b.solid(
            c,
            [0.2 * f64::from(i), 0.5, 0.3, 1.0],
            20,
            20,
            [10.0 * f64::from(i), 5.0],
        );
    }
    let top = b.solid(c, [1.0, 1.0, 1.0, 1.0], 30, 30, [20.0, 20.0]);
    render(&mut e, b.p(), c, 0);
    b.set(top, props::OPACITY, Value::Scalar(50.0));
    let before = e.stats;
    let (_, cached) = render(&mut e, b.p(), c, 0);
    let passes = e.stats.layer_passes - before.layer_passes;
    assert_eq!(passes, 1, "only the edited layer is drawn again");

    let mut fresh = common::engine().expect("engine");
    let (_, clean) = render(&mut fresh, b.p(), c, 0);
    assert_eq!(cached, clean);
}

#[test]
fn a_newer_request_cancels_the_older_one() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(16, 16, [0.0; 3]);
    b.solid(c, [1.0; 4], 8, 8, [0.0, 0.0]);
    let latest = Latest::default();
    let first = latest.begin();
    let second = latest.begin();
    assert!(first.is_cancelled() && !second.is_cancelled());
    let r = e.render(
        b.p(),
        c,
        Time::ZERO,
        &RenderSettings::default(),
        &NoMedia,
        &first,
    );
    assert!(matches!(r, Err(RenderError::Cancelled)), "{r:?}");
    let ok = e.render(
        b.p(),
        c,
        Time::ZERO,
        &RenderSettings::default(),
        &NoMedia,
        &second,
    );
    assert!(ok.is_ok());
    let _ = CancelToken::new();
}

#[test]
fn the_engine_recovers_from_a_lost_device() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(32, 32, [0.2, 0.3, 0.4]);
    let l = b.solid(c, [0.9, 0.5, 0.1, 1.0], 10, 10, [3.0, 7.0]);
    b.ap(Command::SetBlendMode {
        at: l,
        mode: BlendMode::Screen,
    });
    let (_, before) = render(&mut e, b.p(), c, 0);
    e.simulate_device_loss();
    let (_, after) = render(&mut e, b.p(), c, 0);
    assert_eq!(e.stats.device_recoveries, 1);
    assert_eq!(before, after);
}

#[test]
fn splitting_layers_changes_no_pixel() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(32, 16, [0.1, 0.2, 0.3]);
    b.solid(c, [1.0, 0.0, 0.0, 1.0], 20, 16, [0.0, 0.0]);
    // A matte that moves, a layer it cuts out, and a child of the matte in another mode.
    let m = b.solid(c, [1.0; 4], 8, 8, [0.0, 4.0]);
    b.key(m, props::POSITION, Time(0), Value::Vec3([0.0, 4.0, 0.0]));
    b.key(m, props::POSITION, Time(S), Value::Vec3([24.0, 4.0, 0.0]));
    b.ap(Command::SetSwitch {
        at: m,
        switch: Switch::Visible,
        on: false,
    });
    let l = b.solid(c, [0.0, 1.0, 0.0, 0.7], 32, 16, [0.0, 0.0]);
    b.ap(Command::SetTrackMatte {
        at: l,
        matte: Some(TrackMatte {
            layer: m.layer,
            mode: MatteMode::Alpha,
        }),
    });
    let child = b.solid(c, [0.2, 0.2, 0.9, 1.0], 6, 6, [1.0, 1.0]);
    b.ap(Command::SetParent {
        at: child,
        parent: Some(m.layer),
    });
    b.ap(Command::SetBlendMode {
        at: child,
        mode: BlendMode::Screen,
    });
    let frames = [0, 10, 14, 15, 16, 29];
    let before: Vec<_> = frames
        .iter()
        .map(|f| render(&mut e, b.p(), c, *f).1)
        .collect();
    assert_ne!(before[1], before[4], "the picture moves");
    // Frame 15: the matte alone, then the child.
    for at in [m, child] {
        let t = Time(S / 2);
        let (commands, new) =
            mish_anim::ops::split_layers(b.p(), c, &[at.layer], t).expect("split");
        assert!(!new.is_empty());
        for cmd in commands {
            b.ap(cmd);
        }
    }
    assert_eq!(b.p().comp(c).expect("comp").layers.len(), 7);
    for (f, px) in frames.iter().zip(&before) {
        assert_eq!(&render(&mut e, b.p(), c, *f).1, px, "frame {f}");
    }
}
