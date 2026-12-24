// SPDX-License-Identifier: GPL-3.0-only
//! The compositor on the GPU, checked against values worked out by hand.

mod common;

use common::{B, S, at, close, render, render_with};
use mish_core::layer::{BlendMode, LayerKind, MatteMode, Switch, TrackMatte, props};
use mish_core::project::{BitDepth, MotionBlur};
use mish_core::{Command, Id, Time, Value};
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

#[test]
fn precomposing_layers_keeps_the_picture() {
    use mish_anim::nesting::{Precompose, precompose};
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(32, 16, [0.1, 0.2, 0.3]);
    b.solid(c, [1.0, 0.0, 0.0, 1.0], 20, 16, [0.0, 0.0]);
    // A parent that turns, a matte on it, and a layer the matte cuts out.
    let boss = b.layer(c, LayerKind::Null, [6.0, 4.0]);
    b.key(boss, props::ROTATION_Z, Time(0), Value::Scalar(0.0));
    b.key(boss, props::ROTATION_Z, Time(S), Value::Scalar(90.0));
    let m = b.solid(c, [1.0; 4], 12, 8, [0.0, 0.0]);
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
    b.ap(Command::SetParent {
        at: m,
        parent: Some(boss.layer),
    });
    // Turned by its own keyframes, with the source going alone.
    let own = b.solid(c, [0.2, 0.2, 0.9, 1.0], 6, 6, [20.0, 6.0]);
    b.key(own, props::ROTATION_Z, Time(0), Value::Scalar(0.0));
    b.key(own, props::ROTATION_Z, Time(S), Value::Scalar(45.0));
    b.ap(Command::SetBlendMode {
        at: own,
        mode: BlendMode::Screen,
    });
    let frames = [0, 7, 15, 29];
    let before: Vec<_> = frames
        .iter()
        .map(|f| render(&mut e, b.p(), c, *f).1)
        .collect();
    assert_ne!(before[0], before[2], "the picture moves");
    let group = [boss.layer, m.layer, l.layer].into();
    for (layers, how) in [
        (group, Precompose::Layers),
        ([own.layer].into(), Precompose::Source),
    ] {
        let made = precompose(b.p(), c, &layers, "Pre", how, Time(S / 2)).expect("made");
        for cmd in made.commands {
            b.ap(cmd);
        }
        for (f, px) in frames.iter().zip(&before) {
            let after = render(&mut e, b.p(), c, *f).1;
            let worst = after
                .iter()
                .zip(px)
                .map(|(a, b)| (a - b).abs())
                .fold(0.0, f32::max);
            // One more texture on the way: a rounding step of 16 bit.
            println!("{how:?}, frame {f}: {worst}");
            assert!(worst <= 1.0 / 1024.0, "{how:?}, frame {f}: {worst}");
        }
    }
    assert_eq!(b.p().comp(c).expect("comp").layers.len(), 3);
}

/// Footage whose first frame arrives together with a newer request.
struct Interrupted<'a>(&'a CancelToken);

impl mish_render::Media for Interrupted<'_> {
    fn frame(&self, _item: Id, _seconds: f64) -> Option<std::sync::Arc<mish_render::Image>> {
        self.0.cancel();
        Some(std::sync::Arc::new(mish_render::Image::new(
            8,
            8,
            [0.1, 0.9, 0.2, 1.0].repeat(64),
        )))
    }
}

#[test]
fn a_cancelled_render_leaves_no_unfinished_frames_in_the_cache() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(32, 32, [0.2, 0.3, 0.4]);
    b.solid(c, [0.9, 0.1, 0.1, 1.0], 16, 16, [0.0, 0.0]);
    let item = b.p().peek_id();
    b.ap(Command::AddFootage {
        id: item,
        name: "f".into(),
        parent: None,
        footage: mish_core::project::Footage::file("/f.mov"),
    });
    b.layer(c, LayerKind::Footage { item }, [12.0, 12.0]);
    b.solid(c, [0.1, 0.1, 0.9, 1.0], 8, 8, [24.0, 24.0]);
    let go = |e: &mut mish_render::Engine, cancel: &CancelToken, media: &CancelToken| {
        let s = RenderSettings::default();
        e.render(b.p(), c, Time::ZERO, &s, &Interrupted(media), cancel)
    };
    let token = CancelToken::new();
    let r = go(&mut e, &token, &token);
    assert!(matches!(r, Err(RenderError::Cancelled)), "{r:?}");
    let other = CancelToken::new();
    let after = go(&mut e, &CancelToken::new(), &other).expect("render");
    let after = e.read_f32(&after).expect("read");
    let mut fresh = common::engine().expect("engine");
    let clean = go(&mut fresh, &CancelToken::new(), &other).expect("render");
    assert_eq!(after, fresh.read_f32(&clean).expect("read"));
}

#[test]
fn a_matte_works_only_between_its_own_ends() {
    let Some(mut e) = common::engine() else {
        return;
    };
    for (mode, after) in [
        (MatteMode::Alpha, [0.0, 0.0, 0.0, 1.0]),
        (MatteMode::AlphaInverted, [1.0; 4]),
    ] {
        let mut b = B::new();
        let c = b.comp(16, 4, [0.0; 3]);
        let m = b.solid(c, [1.0; 4], 8, 4, [0.0, 0.0]);
        b.ap(Command::SetTiming {
            at: m,
            in_point: Time::ZERO,
            out_point: Time(S),
            start_time: Time::ZERO,
            stretch: mish_core::layer::Stretch::NORMAL,
        });
        b.ap(Command::SetSwitch {
            at: m,
            switch: Switch::Visible,
            on: false,
        });
        let l = b.solid(c, [1.0; 4], 16, 4, [0.0, 0.0]);
        b.ap(Command::SetTrackMatte {
            at: l,
            matte: Some(TrackMatte {
                layer: m.layer,
                mode,
            }),
        });
        let (w, px) = render(&mut e, b.p(), c, 29);
        assert_ne!(
            at(&px, w, 2, 1),
            at(&px, w, 12, 1),
            "{mode:?} while it lasts"
        );
        let (w, px) = render(&mut e, b.p(), c, 30);
        for x in [2, 12] {
            assert!(close(at(&px, w, x, 1), after, TOL), "{mode:?} at {x}");
        }
    }
}

#[test]
fn a_collapsed_composition_mattes_with_all_its_layers() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let n = b.comp(16, 4, [0.0; 3]);
    b.solid(n, [1.0; 4], 4, 4, [0.0, 0.0]);
    b.solid(n, [1.0; 4], 4, 4, [8.0, 0.0]);
    let c = b.comp(16, 4, [0.0; 3]);
    let m = b.layer(c, LayerKind::Comp { item: n }, [0.0, 0.0]);
    for (switch, on) in [(Switch::Collapse, true), (Switch::Visible, false)] {
        b.ap(Command::SetSwitch { at: m, switch, on });
    }
    let l = b.solid(c, [1.0; 4], 16, 4, [0.0, 0.0]);
    b.ap(Command::SetTrackMatte {
        at: l,
        matte: Some(TrackMatte {
            layer: m.layer,
            mode: MatteMode::Alpha,
        }),
    });
    let (w, px) = render(&mut e, b.p(), c, 0);
    let row: Vec<f32> = (0..16).map(|x| at(&px, w, x, 1)[0]).collect();
    let want: Vec<f32> = (0..16)
        .map(|x| if x / 4 % 2 == 0 { 1.0 } else { 0.0 })
        .collect();
    assert_eq!(row, want);
}

/// A green picture, once it can be read.
struct Slides {
    ready: std::cell::Cell<bool>,
}

impl mish_render::Media for Slides {
    fn frame(&self, _item: Id, _seconds: f64) -> Option<std::sync::Arc<mish_render::Image>> {
        self.ready.get().then(|| {
            std::sync::Arc::new(mish_render::Image::new(
                8,
                8,
                [0.0, 1.0, 0.0, 1.0].repeat(64),
            ))
        })
    }
}

#[test]
fn a_frame_without_its_footage_is_not_kept() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let n = b.comp(4, 4, [0.0; 3]);
    let item = b.p().peek_id();
    b.ap(Command::AddFootage {
        id: item,
        name: "f".into(),
        parent: None,
        footage: mish_core::project::Footage::file("/f.mov"),
    });
    b.layer(n, LayerKind::Footage { item }, [-2.0, -2.0]);
    let c = b.comp(4, 4, [0.0; 3]);
    b.layer(c, LayerKind::Comp { item: n }, [0.0, 0.0]);
    b.solid(c, [0.0, 0.0, 1.0, 1.0], 1, 1, [0.0, 0.0]);
    let media = Slides {
        ready: std::cell::Cell::new(false),
    };
    let mut go = || {
        let s = RenderSettings::default();
        let f = e
            .render(b.p(), c, Time::ZERO, &s, &media, &CancelToken::new())
            .expect("render");
        at(&e.read_f32(&f).expect("read"), 4, 2, 2)
    };
    assert_eq!(go(), [0.0, 0.0, 0.0, 1.0]);
    media.ready.set(true);
    assert_eq!(go(), [0.0, 1.0, 0.0, 1.0]);
}

#[test]
fn reading_footage_in_another_way_draws_it_again() {
    let mut b = B::new();
    let item = b.p().peek_id();
    let file = mish_core::project::Footage::file("/f.mov");
    b.ap(Command::AddFootage {
        id: item,
        name: "f".into(),
        parent: None,
        footage: file.clone(),
    });
    let c = b.comp(4, 4, [0.0; 3]);
    b.layer(c, LayerKind::Footage { item }, [0.0, 0.0]);
    let key = |b: &B| {
        let s = RenderSettings::default();
        mish_render::plan(b.p(), c, Time(S), &s).expect("plan").key
    };
    let mut keys = vec![key(&b)];
    let changes: [fn(&mut mish_core::project::Footage); 5] = [
        |f| f.path = "/other.mov".into(),
        |f| f.frame_rate = Some(mish_core::FrameRate::FPS_25),
        |f| f.loops = 3,
        |f| f.fields = mish_core::project::FieldMode::UpperFirst,
        |f| (f.proxy, f.use_proxy) = (Some("/small.mov".into()), true),
    ];
    for change in changes {
        let mut footage = file.clone();
        change(&mut footage);
        b.ap(Command::SetFootage { id: item, footage });
        keys.push(key(&b));
    }
    for (i, k) in keys.iter().enumerate() {
        assert!(!keys[..i].contains(k), "change {i} keeps the old picture");
    }
}

#[test]
fn a_very_deep_project_is_refused_without_a_crash() {
    let mut b = B::new();
    let mut inner = b.comp(4, 4, [0.0; 3]);
    b.solid(inner, [1.0; 4], 4, 4, [0.0, 0.0]);
    for _ in 0..1500 {
        let c = b.comp(4, 4, [0.0; 3]);
        let at = b.layer(c, LayerKind::Comp { item: inner }, [0.0, 0.0]);
        b.ap(Command::SetSwitch {
            at,
            switch: Switch::Collapse,
            on: true,
        });
        inner = c;
    }
    let s = RenderSettings::default();
    let r = mish_render::plan(b.p(), inner, Time::ZERO, &s);
    assert_eq!(r.err(), Some(mish_render::plan::PlanError::TooDeep));
}

#[test]
fn a_solid_squeezed_in_one_direction_stays_sharp_in_the_other() {
    let Some(mut e) = common::engine() else {
        return;
    };
    // 100 by 10 pixels at 1 % of the width: exactly the pixels x = 8, y = 8 to 17. At half
    // of that it covers half of them, and a line one pixel high at half size half a pixel.
    for (scale, height, want) in [
        ([1.0, 100.0], 10, 1.0),
        ([0.5, 100.0], 10, 0.5),
        ([1.0, 50.0], 1, 0.5),
    ] {
        let mut b = B::new();
        let c = b.comp(32, 32, [0.0; 3]);
        let l = b.solid(c, [1.0; 4], 100, height, [8.0, 8.0]);
        b.set(l, props::SCALE, Value::Vec3([scale[0], scale[1], 100.0]));
        let (w, px) = render(&mut e, b.p(), c, 0);
        let lit: Vec<(u32, u32, f32)> = (0..32 * 32)
            .map(|i| (i % 32, i / 32, at(&px, w, i % 32, i / 32)[0]))
            .filter(|p| p.2 > TOL)
            .collect();
        let rows = if height == 10 { 10 } else { 1 };
        assert_eq!(lit.len(), rows, "{scale:?}: {lit:?}");
        for (x, y, v) in lit {
            assert!(x == 8 && (8..18).contains(&y), "{scale:?}: ({x}, {y})");
            assert!((v - want).abs() < TOL, "{scale:?}: {v} at ({x}, {y})");
        }
    }
}

#[test]
fn another_thread_can_submit_the_commands() {
    let Some(mut plain) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(16, 16, [0.2, 0.3, 0.4]);
    b.solid(c, [0.9, 0.5, 0.1, 1.0], 8, 8, [4.0, 4.0]);
    let (_, want) = render(&mut plain, b.p(), c, 0);

    let gpu = mish_gpu::Gpu::new_headless(mish_gpu::AdapterChoice::Auto).expect("gpu");
    let queue = gpu.queue.clone();
    let (tx, commands) = std::sync::mpsc::channel();
    let gpu = gpu.submit_through(move |c| tx.send(c).expect("sent"));
    let mut e = mish_render::Engine::with_gpu(
        gpu,
        Box::new(|| Err(mish_gpu::GpuError::Lost)),
        std::sync::Arc::new(mish_color::Ocio::new()),
    );
    let s = RenderSettings::default();
    let f = e
        .render(b.p(), c, Time::ZERO, &s, &NoMedia, &CancelToken::new())
        .expect("render");
    let waiting: Vec<_> = commands.try_iter().collect();
    assert_eq!(waiting.len(), 1, "nothing is submitted behind our back");
    queue.submit(waiting);
    assert_eq!(e.read_f32(&f).expect("read"), want);
}

/// How often the device is not idle right after waiting for it, while another thread
/// draws. Configuring a window's surface does the same wait and fails then.
fn busy_after_waiting(through: bool) -> Option<usize> {
    use mish_gpu::{AdapterChoice, Gpu};
    let gpu = Gpu::new_headless(AdapterChoice::Auto).ok()?;
    let (device, queue) = (gpu.device.clone(), gpu.queue.clone());
    // A device takes only so many commands that wait to be submitted.
    let (tx, commands) = std::sync::mpsc::sync_channel(4);
    let gpu = if through {
        gpu.submit_through(move |c| drop(tx.send(c)))
    } else {
        gpu
    };
    let stop = CancelToken::new();
    let stopped = stop.clone();
    let drawing = std::thread::spawn(move || {
        let color = std::sync::Arc::new(mish_color::Ocio::new());
        let lost = Box::new(|| Err(mish_gpu::GpuError::Lost));
        let mut e = mish_render::Engine::with_gpu(gpu, lost, color);
        let mut b = B::new();
        let c = b.comp(512, 512, [0.2, 0.3, 0.4]);
        let l = b.solid(c, [0.9, 0.5, 0.1, 1.0], 300, 300, [4.0, 4.0]);
        b.key(l, props::ROTATION_Z, Time::ZERO, Value::Scalar(0.0));
        b.key(l, props::ROTATION_Z, Time(2 * S), Value::Scalar(90.0));
        let s = RenderSettings::default();
        for n in 0.. {
            if stopped.is_cancelled() {
                break;
            }
            let t = Time(n % 1000 * S / 500);
            e.render(b.p(), c, t, &s, &NoMedia, &CancelToken::new())
                .expect("render");
        }
    });
    std::thread::sleep(std::time::Duration::from_millis(200));
    let busy = (0..300)
        .filter(|_| {
            queue.submit(commands.try_iter().take(8));
            let wait = device.poll(wgpu::PollType::wait_indefinitely());
            !wait.expect("waits").is_queue_empty()
        })
        .count();
    stop.cancel();
    drop(commands);
    drawing.join().expect("drawing thread");
    Some(busy)
}

#[test]
fn a_window_can_wait_for_its_device_while_frames_are_drawn() {
    if common::engine().is_none() {
        return;
    }
    assert_eq!(busy_after_waiting(true), Some(0));
}

#[test]
#[ignore = "shows what the test above guards against; its result depends on the machine"]
fn submitting_from_two_threads_keeps_the_device_busy() {
    let n = busy_after_waiting(false).expect("gpu");
    eprintln!("busy after {n} of 300 waits");
    assert!(n > 0);
}

/// A composition of pixels twice as wide, shown in one of square pixels, is twice as wide
/// there, drawn on its own or with its layers one by one.
#[test]
fn a_nested_composition_keeps_the_shape_of_its_pixels() {
    let Some(mut e) = common::engine() else {
        return;
    };
    for collapse in [false, true] {
        let mut b = B::new();
        let n = b.comp(8, 4, [0.0; 3]);
        let mut s = b.p().comp(n).unwrap().settings.clone();
        s.pixel_aspect = [2, 1];
        b.ap(Command::SetCompSettings {
            comp: n,
            settings: s,
        });
        b.solid(n, [1.0; 4], 4, 4, [0.0, 0.0]);
        let main = b.comp(20, 4, [0.0; 3]);
        let l = b.layer(main, LayerKind::Comp { item: n }, [2.0, 0.0]);
        b.ap(Command::SetSwitch {
            at: l,
            switch: Switch::Collapse,
            on: collapse,
        });
        let (w, px) = render(&mut e, b.p(), main, 0);
        for x in 0..20 {
            // Four pixels, each two wide, from the second column on.
            // A picture that is stretched is smoothed over a pixel of its own at the edges.
            let white = match x {
                1 | 10 => 0.25,
                2 | 9 => 0.75,
                3..9 => 1.0,
                _ => 0.0,
            };
            let v = at(&px, w, x, 1);
            assert!(
                close(v, [white, white, white, 1.0], TOL),
                "collapse {collapse}, column {x}: {v:?}"
            );
        }
    }
}

/// Levels of compositions of 8×8, each showing the one below twice. At the bottom: a white
/// solid, or footage.
fn doubled(levels: usize, collapse: bool, footage: bool) -> (B, Id) {
    let mut b = B::new();
    let mut inner = b.comp(8, 8, [0.0; 3]);
    if footage {
        let item = b.p().peek_id();
        b.ap(Command::AddFootage {
            id: item,
            name: "f".into(),
            parent: None,
            footage: mish_core::project::Footage::file("/f.mov"),
        });
        b.layer(inner, LayerKind::Footage { item }, [0.0, 0.0]);
    }
    b.solid(inner, [1.0; 4], 4, 8, [0.0, 0.0]);
    for _ in 0..levels {
        let c = b.comp(8, 8, [0.0; 3]);
        for _ in 0..2 {
            let at = b.layer(c, LayerKind::Comp { item: inner }, [0.0, 0.0]);
            let switch = Switch::Collapse;
            b.ap(Command::SetSwitch {
                at,
                switch,
                on: collapse,
            });
        }
        inner = c;
    }
    (b, inner)
}

/// 2^40 times the bottom, if each layer planned and drew its composition for itself. Neither
/// a cache without room nor footage that is missing brings that back.
#[test]
fn a_composition_shown_twice_is_planned_and_drawn_once() {
    let Some(mut e) = common::engine() else {
        return;
    };
    for (footage, budget) in [(false, 1 << 30), (false, 1), (true, 1 << 30)] {
        let (b, top) = doubled(40, false, footage);
        e.clear_cache();
        e.set_cache_budget(budget);
        let before = e.stats.comps_rendered;
        let (w, px) = render(&mut e, b.p(), top, 0);
        assert!(close(at(&px, w, 1, 4), [1.0; 4], TOL));
        assert!(close(at(&px, w, 6, 4), [0.0, 0.0, 0.0, 1.0], TOL));
        assert_eq!(e.stats.comps_rendered - before, 41, "budget {budget}");
    }
    // The key of a kept frame walks the plan as well.
    let (b, top) = doubled(40, false, false);
    let plan = mish_render::plan(b.p(), top, Time::ZERO, &RenderSettings::default()).unwrap();
    let out = mish_render::Output::png(b.p(), e.color()).unwrap();
    let stamps = mish_render::Stamps::new();
    assert!(mish_render::frame_key(b.p(), &plan, &out, &stamps).is_some());
}

/// Collapsed, every one of the layers is really drawn: that many are refused, not begun.
#[test]
fn more_layers_than_can_be_drawn_are_refused() {
    let s = RenderSettings::default();
    let (b, top) = doubled(40, true, false);
    let r = mish_render::plan(b.p(), top, Time::ZERO, &s);
    assert_eq!(r.err(), Some(mish_render::plan::PlanError::TooManyLayers));
    let (b, top) = doubled(10, true, false);
    let plan = mish_render::plan(b.p(), top, Time::ZERO, &s).unwrap();
    assert_eq!(plan.ops.len(), 1 << 10);
}

/// A plan that is used again counts the levels in it where it is used: the limit does not
/// depend on which layer is planned first.
#[test]
fn the_limit_of_levels_holds_for_a_plan_used_again() {
    let s = RenderSettings::default();
    for deep_first in [false, true] {
        let mut b = B::new();
        let mut levels = vec![b.comp(4, 4, [0.0; 3])];
        b.solid(levels[0], [1.0; 4], 4, 4, [0.0, 0.0]);
        for _ in 0..40 {
            let c = b.comp(4, 4, [0.0; 3]);
            let item = *levels.last().unwrap();
            b.layer(c, LayerKind::Comp { item }, [0.0, 0.0]);
            levels.push(c);
        }
        // Another thirty above, which end in the same forty.
        let mut long = levels[40];
        for _ in 0..30 {
            let c = b.comp(4, 4, [0.0; 3]);
            b.layer(c, LayerKind::Comp { item: long }, [0.0, 0.0]);
            long = c;
        }
        let top = b.comp(4, 4, [0.0; 3]);
        let mut both = [levels[40], long];
        if deep_first {
            both.reverse();
        }
        b.layer(top, LayerKind::Comp { item: both[0] }, [0.0, 0.0]);
        assert_eq!(
            mish_render::plan(b.p(), top, Time::ZERO, &s).is_ok(),
            !deep_first
        );
        b.layer(top, LayerKind::Comp { item: both[1] }, [0.0, 0.0]);
        let r = mish_render::plan(b.p(), top, Time::ZERO, &s);
        assert_eq!(r.err(), Some(mish_render::plan::PlanError::TooDeep));
    }
}

/// A frame of many layers goes to the graphics card in portions: a list of commands keeps
/// the memory of the longest it ever was, and random editing took 6 GB that way.
#[test]
fn a_frame_of_many_layers_is_handed_over_in_portions() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(8, 8, [0.0; 3]);
    for _ in 0..200 {
        b.solid(c, [1.0, 0.5, 0.0, 0.1], 8, 8, [0.0, 0.0]);
    }
    let (w, px) = render(&mut e, b.p(), c, 0);
    let passes = e.stats.layer_passes + e.stats.blend_passes;
    assert_eq!(passes, 400);
    assert!(e.stats.portions >= passes / 100, "{}", e.stats.portions);
    // All of them are there: what is behind shines through less than 0.9 to the 200th.
    assert!(close(at(&px, w, 4, 4), [1.0, 0.5, 0.0, 1.0], 0.01));
}
