// SPDX-License-Identifier: GPL-3.0-only
//! Motion blur: as many samples as the speed needs, and one shutter for a layer and for what
//! moves in it.
//!
//! Needs a GPU; without one the tests skip, unless MISH_REQUIRE_GPU=1.

mod common;

use common::{B, S, at, close, render};
use mish_core::layer::{LayerKind, MatteMode, Switch, props};
use mish_core::project::MotionBlur;
use mish_core::{Command, Id, LayerRef, Time, Value};
use mish_render::{RenderSettings, plan};

const TOL: f32 = 1.0 / 1024.0;

fn shutter(b: &mut B, c: Id, phase: f64, samples: u32) {
    let mb = MotionBlur {
        enabled: true,
        shutter_angle: 180.0,
        shutter_phase: phase,
        samples,
    };
    b.motion_blur(c, mb);
}

/// Moves `x0` to `x1` over two frames, so at frame 1 it is in the middle.
fn moving(b: &mut B, l: LayerRef, [x0, x1]: [f64; 2], blur: bool) {
    b.key(l, props::POSITION, Time::ZERO, Value::Vec3([x0, 0.0, 0.0]));
    let end = Time(2 * S / 30);
    b.key(l, props::POSITION, end, Value::Vec3([x1, 0.0, 0.0]));
    b.ap(Command::SetSwitch {
        at: l,
        switch: Switch::MotionBlur,
        on: blur,
    });
}

fn samples(b: &B, c: Id) -> Vec<usize> {
    let p = plan(b.p(), c, Time(S / 30), &RenderSettings::default()).expect("a plan");
    p.ops.iter().map(|op| op.samples.len()).collect()
}

/// A narrow bar that goes 100 pixels while the shutter is open leaves an even streak, though
/// the composition asks for four samples.
#[test]
fn a_fast_layer_leaves_no_copies() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(240, 4, [0.0; 3]);
    shutter(&mut b, c, -90.0, 4);
    let l = b.solid(c, [1.0; 4], 2, 4, [0.0, 0.0]);
    moving(&mut b, l, [0.0, 400.0], true);
    let n = samples(&b, c)[0];
    assert!((95..=128).contains(&n), "{n}");
    let (w, px) = render(&mut e, b.p(), c, 1);
    for x in 155..240 {
        let v = at(&px, w, x, 1)[0];
        assert!((v - 0.02).abs() < 0.004, "{v} at {x}");
    }
    // What stands still is drawn once, what is slow as often as asked for.
    let mut b = B::new();
    let c = b.comp(240, 4, [0.0; 3]);
    shutter(&mut b, c, -90.0, 4);
    for to in [0.0, 8.0] {
        let l = b.solid(c, [1.0; 4], 2, 4, [0.0, 0.0]);
        moving(&mut b, l, [0.0, to], true);
    }
    assert_eq!(samples(&b, c), [1, 4]);
}

/// Something that goes left in a composition that goes right as fast stands still.
#[test]
fn one_shutter_for_a_composition_and_what_is_in_it() {
    let Some(mut e) = common::engine() else {
        return;
    };
    for collapse in [false, true] {
        let mut b = B::new();
        let inner = b.comp(200, 4, [0.0; 3]);
        shutter(&mut b, inner, -90.0, 16);
        let l = b.solid(inner, [1.0; 4], 30, 4, [0.0, 0.0]);
        moving(&mut b, l, [120.0, 40.0], true);
        let c = b.comp(200, 4, [0.0; 3]);
        shutter(&mut b, c, -90.0, 16);
        let outer = b.layer(c, LayerKind::Comp { item: inner }, [0.0, 0.0]);
        moving(&mut b, outer, [-40.0, 40.0], true);
        b.ap(Command::SetSwitch {
            at: outer,
            switch: Switch::Collapse,
            on: collapse,
        });
        let (w, px) = render(&mut e, b.p(), c, 1);
        let row: Vec<f32> = (0..200).map(|x| at(&px, w, x, 1)[0]).collect();
        for (x, v) in row.iter().enumerate() {
            let want = f32::from(u8::from((80..110).contains(&x)));
            let edge = x.abs_diff(80).min(x.abs_diff(110)) < 5;
            assert!(edge || (v - want).abs() < 0.01, "{collapse} {x} {row:?}");
        }
        // As bright as it was altogether.
        let sum: f32 = row.iter().sum();
        assert!((sum - 30.0).abs() < 0.2, "{sum}");

        // The one that does not move leaves the blur of the other as it is.
        let mut still = B::new();
        let c = still.comp(200, 4, [0.0; 3]);
        shutter(&mut still, c, -90.0, 16);
        let l = still.solid(c, [1.0; 4], 30, 4, [0.0, 0.0]);
        moving(&mut still, l, [120.0, 40.0], true);
        let (_, want) = render(&mut e, still.p(), c, 1);
        b.set(outer, props::POSITION, Value::Vec3([0.0; 3]));
        let mut one = b.p().comp(outer.comp).expect("there").clone();
        let l = one.layers.get_mut(&outer.layer).expect("there");
        let path = mish_core::property::path(&[props::TRANSFORM, props::POSITION]);
        l.props.get_mut(&path).expect("there").keys.clear();
        assert_eq!(l.props.get(&path).expect("there").keys.len(), 0);
        let mut p = b.p().clone();
        if let Some(i) = p.items.get_mut(&outer.comp) {
            i.kind = mish_core::ItemKind::Comp(one);
        }
        let (_, got) = render(&mut e, &p, outer.comp, 1);
        for x in 0..200 {
            assert!(
                close(at(&got, w, x, 1), at(&want, w, x, 1), 0.02),
                "{collapse} {x}"
            );
        }
    }
}

/// A shutter that opens at the frame does not move what has no motion blur.
#[test]
fn a_layer_without_motion_blur_is_drawn_at_the_frame() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(64, 4, [0.0; 3]);
    shutter(&mut b, c, 0.0, 16);
    let l = b.solid(c, [1.0; 4], 8, 4, [0.0, 0.0]);
    moving(&mut b, l, [0.0, 40.0], false);
    let (w, px) = render(&mut e, b.p(), c, 1);
    for x in 0..64 {
        let want = f32::from(u8::from((20..28).contains(&x)));
        assert!((at(&px, w, x, 1)[0] - want).abs() < TOL, "{x}");
    }
}

/// A matte is blurred by its own switch, not by that of the layer it cuts.
#[test]
fn a_moving_matte_is_soft_on_a_layer_that_stands_still() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(64, 4, [0.0; 3]);
    shutter(&mut b, c, -90.0, 16);
    let l = b.solid(c, [1.0; 4], 64, 4, [0.0, 0.0]);
    let m = b.solid(c, [1.0; 4], 20, 4, [0.0, 0.0]);
    moving(&mut b, m, [0.0, 40.0], true);
    b.ap(Command::SetTrackMatte {
        at: l,
        matte: Some(mish_core::layer::TrackMatte {
            layer: m.layer,
            mode: MatteMode::Alpha,
        }),
    });
    b.ap(Command::SetSwitch {
        at: m,
        switch: Switch::Visible,
        on: false,
    });
    let (w, px) = render(&mut e, b.p(), c, 1);
    // Its left edge goes from 15 to 25.
    let v = at(&px, w, 20, 1)[0];
    assert!((v - 0.55).abs() < 0.06, "{v}");
}

/// Fast layers in 4K, with as many samples as there can be. Run alone and in release, see
/// docs/BENCH.md.
#[test]
#[ignore = "a measurement"]
fn time_of_motion_blur_in_4k() {
    let Some(mut e) = common::engine() else {
        return;
    };
    for (what, nested) in [("a layer", false), ("a moving layer in a moving one", true)] {
        let mut b = B::new();
        let c = b.comp(3840, 2160, [0.1; 3]);
        shutter(&mut b, c, -90.0, 16);
        let inner = b.comp(3840, 2160, [0.0; 3]);
        shutter(&mut b, inner, -90.0, 16);
        let l = b.solid(inner, [0.9, 0.4, 0.1, 1.0], 800, 800, [0.0, 600.0]);
        moving(&mut b, l, [0.0, 2000.0], nested);
        let l = b.layer(c, LayerKind::Comp { item: inner }, [0.0, 0.0]);
        moving(&mut b, l, [-1000.0, 1000.0], true);
        let mut took = Vec::new();
        for i in 0..30 {
            // Never the same moment twice, or the cache would have it.
            let t = Time(S / 30 + i * S / 6000);
            let start = std::time::Instant::now();
            let none = mish_render::CancelToken::new();
            let s = RenderSettings::default();
            let f = e.render(b.p(), c, t, &s, &mish_render::NoMedia, &none);
            f.expect("render");
            let done = wgpu::PollType::wait_indefinitely();
            e.gpu().device.poll(done).expect("the GPU answers");
            took.push(start.elapsed().as_secs_f64() * 1e3);
        }
        took.sort_by(f64::total_cmp);
        println!(
            "{what}: median {:.1} ms, worst {:.1} ms",
            took[15], took[29]
        );
    }
}
