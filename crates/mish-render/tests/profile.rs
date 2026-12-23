// SPDX-License-Identifier: GPL-3.0-only
//! The time of each layer: every layer that draws is there once, under the layer of the
//! composition it belongs to, and measuring does not change the picture.

mod common;

use common::{B, engine};
use mish_core::layer::{LayerKind, MatteMode, Switch, TrackMatte, props};
use mish_core::{Command, Id, Time, Value};
use mish_render::{CancelToken, NoMedia, Profile, RenderSettings};

const RED: [f64; 4] = [1.0, 0.0, 0.0, 0.5];

fn profile(e: &mut mish_render::Engine, b: &B, comp: Id) -> Profile {
    let plan = mish_render::plan(b.p(), comp, Time::ZERO, &RenderSettings::default());
    let plan = plan.expect("plan");
    e.profile(&plan, &NoMedia, &CancelToken::new())
        .expect("profile")
}

#[test]
fn every_layer_that_draws_is_timed_once() {
    let Some(mut e) = engine() else { return };
    let mut b = B::new();
    let inner = b.comp(64, 64, [0.0; 3]);
    b.solid(inner, RED, 32, 32, [0.0, 0.0]);
    b.solid(inner, RED, 32, 32, [16.0, 16.0]);
    let comp = b.comp(128, 128, [0.1; 3]);
    let back = b.solid(comp, RED, 128, 128, [0.0, 0.0]).layer;
    let nested = b.layer(comp, LayerKind::Comp { item: inner }, [0.0, 0.0]);
    let open = b.layer(comp, LayerKind::Comp { item: inner }, [40.0, 40.0]);
    b.ap(Command::SetSwitch {
        at: open,
        switch: Switch::Collapse,
        on: true,
    });
    let matte = b.solid(comp, RED, 64, 64, [0.0, 0.0]);
    b.ap(Command::SetSwitch {
        at: matte,
        switch: Switch::Visible,
        on: false,
    });
    let cut = b.solid(comp, RED, 64, 64, [32.0, 0.0]);
    b.ap(Command::SetTrackMatte {
        at: cut,
        matte: Some(TrackMatte {
            layer: matte.layer,
            mode: MatteMode::Alpha,
        }),
    });
    let unseen = b.solid(comp, RED, 64, 64, [32.0, 0.0]);
    b.set(unseen, props::OPACITY, Value::Scalar(0.0));

    let (_, before) = common::render(&mut e, b.p(), comp, 0);
    let p = profile(&mut e, &b, comp);
    let layers: Vec<Id> = p.layers.iter().map(|l| l.layer).collect();
    assert_eq!(layers, [back, nested.layer, open.layer, cut.layer]);
    assert!(p.complete);
    assert!(p.total().as_nanos() > 0);
    // From nothing each time: the second one has as much to do.
    let blends = e.stats.blend_passes;
    let again = profile(&mut e, &b, comp);
    assert_eq!(again.layers.len(), 4);
    let each = e.stats.blend_passes - blends;
    assert!(each >= 6, "{each} passes");
    e.clear_cache();
    let (_, after) = common::render(&mut e, b.p(), comp, 0);
    assert_eq!(before, after);
}

#[test]
fn a_cancelled_profile_says_so() {
    let Some(mut e) = engine() else { return };
    let mut b = B::new();
    let comp = b.comp(64, 64, [0.0; 3]);
    b.solid(comp, RED, 32, 32, [0.0, 0.0]);
    let plan = mish_render::plan(b.p(), comp, Time::ZERO, &RenderSettings::default());
    let stop = CancelToken::new();
    stop.cancel();
    let got = e.profile(&plan.expect("plan"), &NoMedia, &stop);
    assert!(matches!(got, Err(mish_render::RenderError::Cancelled)));
}

#[test]
fn a_heavy_layer_is_found() {
    let Some(mut e) = engine() else { return };
    let mut b = B::new();
    let inner = b.comp(2048, 2048, [0.0; 3]);
    for _ in 0..24 {
        b.solid(inner, RED, 2048, 2048, [0.0, 0.0]);
    }
    let comp = b.comp(256, 256, [0.0; 3]);
    let light = b.solid(comp, RED, 32, 32, [0.0, 0.0]).layer;
    let heavy = b.layer(comp, LayerKind::Comp { item: inner }, [0.0, 0.0]);
    // The first one builds the pipelines.
    profile(&mut e, &b, comp);
    let all: Vec<Profile> = (0..3).map(|_| profile(&mut e, &b, comp)).collect();
    let p = Profile::median(&all);
    let of = |id| p.of(id).expect("timed").total();
    assert!(of(heavy.layer) > of(light), "{p:?}");
}
