// SPDX-License-Identifier: GPL-3.0-only
//! Effects that go by the picture of another layer: which picture that is, where it lies, and what
//! happens if it is not there or reads this one.

mod common;

use common::{B, S, at, render, render_with};
use mish_core::effect::Effect;
use mish_core::layer::{LayerKind, Switch, props};
use mish_core::project::BitDepth;
use mish_core::property::{PropGroup, Property};
use mish_core::{Command, Id, LayerRef, Time, Value};
use mish_render::{Engine, RenderSettings};

type Own<'a> = &'a [(&'a str, Value)];

fn add(b: &mut B, at: LayerRef, kind: &str, values: Own<'_>) -> Id {
    let id = b.p().peek_id();
    let index = b.p().comp(at.comp).expect("comp").layers[&at.layer]
        .effects
        .len();
    let mut props = PropGroup::default();
    for (name, v) in values {
        props.insert(&[(*name).to_owned()], Property::new(v.clone()));
    }
    b.ap(Command::AddEffect {
        at,
        index,
        effect: Effect::new(id, kind),
        props,
    });
    id
}

fn n(v: f64) -> Value {
    Value::Scalar(v)
}

fn grey(v: f64) -> [f64; 4] {
    [v, v, v, 1.0]
}

fn hide(b: &mut B, at: LayerRef) {
    let switch = Switch::Visible;
    b.ap(Command::SetSwitch {
        at,
        switch,
        on: false,
    });
}

fn worst(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    let far = a.iter().zip(b).map(|(a, b)| (a - b).abs());
    far.fold(0.0, |m, d| if d.is_nan() { f32::NAN } else { m.max(d) })
}

/// A composition of 400 by 300 with a solid of 100 by 60 in it, and a map that is not seen.
fn scene(map: impl Fn(&mut B, Id) -> LayerRef) -> (B, Id, LayerRef, LayerRef) {
    let mut b = B::new();
    b.depth(BitDepth::ThirtyTwo, false, None);
    let c = b.comp(400, 300, [0.0; 3]);
    let map = map(&mut b, c);
    hide(&mut b, map);
    let l = b.solid(c, [0.9, 0.5, 0.2, 1.0], 100, 60, [150.0, 120.0]);
    (b, c, l, map)
}

fn by(map: LayerRef, place: u32) -> [(&'static str, Value); 2] {
    [
        ("map", Value::Layer(Some(map.layer))),
        ("place", Value::Enum(place)),
    ]
}

fn see(e: &mut Engine, b: &B, c: Id) -> Vec<f32> {
    render(e, b.p(), c, 0).1
}

/// A map of one brightness blurs all of it as the usual blur does: exactly up to six pixels, and
/// near enough beyond, where it is mixed of blurs of smaller pictures.
#[test]
fn an_even_map_gives_the_usual_blur() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut wrong = Vec::new();
    for radius in [3.0, 40.0, 150.0] {
        for light in [0.0, 1.0, 0.5, 0.25, 0.8, 0.35, 0.1] {
            let (mut b, c, l, map) = scene(|b, c| b.solid(c, grey(light), 7, 9, [0.0, 0.0]));
            let mut own = vec![("radius", n(radius))];
            own.extend(by(map, 0));
            add(&mut b, l, "map_blur", &own);
            let got = see(&mut e, &b, c);
            let (mut b, c, l, _) = scene(|b, c| b.solid(c, grey(light), 7, 9, [0.0, 0.0]));
            add(&mut b, l, "gaussian_blur", &[("radius", n(radius * light))]);
            let want = see(&mut e, &b, c);
            let far = worst(&got, &want);
            let there = got
                .iter()
                .zip(&want)
                .filter(|(a, b)| **a > 0.0 || **b > 0.0);
            let (sum, count) =
                there.fold((0.0, 0.0), |(s, n), (a, b)| (s + (a - b).abs(), n + 1.0));
            let mean = sum / f32::max(count, 1.0);
            println!("{radius} at {light}: worst {far}, mean {mean}");
            let most = if radius * light < 6.0 {
                [1e-5, 1e-5]
            } else {
                [0.03, 0.004]
            };
            if far >= most[0] || mean >= most[1] {
                wrong.push((radius, light, far, mean));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// Without another layer it goes by its own light: the dark half stays sharp.
#[test]
fn a_layer_can_be_its_own_map() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let build = |kind: Option<(&str, f64)>, invert: bool| {
        let mut b = B::new();
        b.depth(BitDepth::ThirtyTwo, false, None);
        let inner = b.comp(200, 100, [0.0; 3]);
        b.solid(inner, [0.0, 0.0, 0.0, 1.0], 100, 100, [0.0, 0.0]);
        b.solid(inner, grey(1.0), 100, 100, [100.0, 0.0]);
        let c = b.comp(300, 200, [0.2, 0.4, 0.6]);
        let l = b.layer(c, LayerKind::Comp { item: inner }, [50.0, 50.0]);
        if let Some((kind, radius)) = kind {
            let mut own = vec![("radius", n(radius))];
            if kind == "map_blur" {
                own.push(("invert", Value::Enum(invert.into())));
            }
            add(&mut b, l, kind, &own);
        }
        (b, c)
    };
    let pick = |e: &mut Engine, of: (B, Id)| see(e, &of.0, of.1);
    let sharp = pick(&mut e, build(None, false));
    let soft = pick(&mut e, build(Some(("gaussian_blur", 20.0)), false));
    for invert in [false, true] {
        let got = pick(&mut e, build(Some(("map_blur", 20.0)), invert));
        for y in (3..200).step_by(9) {
            // The edges of both halves, and what goes out beside them.
            for (x, bright) in [
                (45, false),
                (52, false),
                (90, false),
                (245, true),
                (252, true),
            ] {
                let want = if bright != invert { &soft } else { &sharp };
                let (got, want) = (at(&got, 300, x, y), at(want, 300, x, y));
                assert!(common::close(got, want, 0.012), "{x} {y}: {got:?} {want:?}");
            }
        }
    }
}

/// Black at the left and white at the right, by a number of steps.
fn stairs(b: &mut B, c: Id, steps: u32, [w, h]: [u32; 2], place: [f64; 2]) -> LayerRef {
    let inner = b.comp(w, h, [0.0; 3]);
    for i in 0..steps {
        let light = f64::from(i) / f64::from(steps - 1);
        let at = f64::from(i * w / steps);
        b.solid(inner, grey(light), w / steps, h, [at, 0.0]);
    }
    b.layer(c, LayerKind::Comp { item: inner }, place)
}

/// What is left of a wipe at 50 % where the map is this bright.
fn left(light: f64) -> f32 {
    let soft = 0.2;
    let t = ((light - 0.5 * (1.0 + soft)) / soft + 1.0).clamp(0.0, 1.0);
    (t * t * (3.0 - 2.0 * t)) as f32
}

fn wipe(b: &mut B, l: LayerRef, map: LayerRef, place: u32) {
    let mut own = vec![("completion", n(50.0)), ("softness", n(20.0))];
    own.extend(by(map, place));
    add(b, l, "gradient_wipe", &own);
}

/// Stretched, the map covers the layer wherever that is and however it is turned; in its place it
/// stays where the composition has it.
#[test]
fn a_map_is_stretched_or_in_its_place() {
    let Some(mut e) = common::engine() else {
        return;
    };
    for downsample in [1, 2] {
        let s = RenderSettings {
            downsample,
            ..RenderSettings::default()
        };
        let mut look = |b: &B, c: Id, x: u32, y: u32| {
            let (w, px) = render_with(&mut e, b.p(), c, 0, &s);
            at(&px, w, x / downsample, y / downsample)[0]
        };
        // Ten steps over a layer of 100 pixels, from a map of another shape.
        let (mut b, c, l, map) = scene(|b, c| stairs(b, c, 10, [320, 40], [7.0, 3.0]));
        wipe(&mut b, l, map, 0);
        for i in 0..10 {
            let got = look(&b, c, 154 + i * 10, 150);
            let want = 0.9 * left(f64::from(i) / 9.0);
            assert!((got - want).abs() < 2e-3, "step {i}: {got}, not {want}");
        }
        // Turned with its layer: the steps go down now.
        b.set(l, props::ROTATION_Z, n(90.0));
        for i in 0..10 {
            let got = look(&b, c, 120, 124 + i * 10);
            let want = 0.9 * left(f64::from(i) / 9.0);
            assert!(
                (got - want).abs() < 2e-3,
                "turned, step {i}: {got}, not {want}"
            );
        }
        // In its place, as the composition has it: moved and twice as large.
        let (mut b, c, l, map) = scene(|b, c| stairs(b, c, 10, [100, 50], [100.0, 110.0]));
        b.set(map, props::SCALE, Value::Vec3([200.0, 200.0, 100.0]));
        wipe(&mut b, l, map, 1);
        for x in [154, 166, 194, 206, 246] {
            let got = look(&b, c, x, 150);
            let want = 0.9 * left(f64::from((x - 100) / 20) / 9.0);
            assert!((got - want).abs() < 2e-3, "at {x}: {got}, not {want}");
        }
        // Also if the layer is turned.
        b.set(l, props::ROTATION_Z, n(90.0));
        for (x, y) in [(104, 140), (126, 180), (144, 200)] {
            let got = look(&b, c, x, y);
            let want = 0.9 * left(f64::from((x - 100) / 20) / 9.0);
            assert!((got - want).abs() < 2e-3, "at {x}: {got}, not {want}");
        }
        // Where there is no map it is dark, and all is gone.
        assert_eq!(look(&b, c, 96, 180), 0.0);
    }
}

/// The map has its own masks, effects and opacity, and is there while its own video is off. One
/// that is not there at this time, or was deleted, is dark.
#[test]
fn a_map_is_the_layer_with_its_effects() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut look = |b: &B, c: Id| {
        let px = see(&mut e, b, c);
        at(&px, 400, 200, 150)[0]
    };
    let (mut b, c, l, map) = scene(|b, c| b.solid(c, grey(0.0), 30, 30, [0.0, 0.0]));
    wipe(&mut b, l, map, 0);
    assert_eq!(look(&b, c), 0.0, "the dark goes first");
    // Tint paints it white.
    let white = Value::Color(grey(1.0));
    let own = [
        ("black", white.clone()),
        ("white", white),
        ("amount", n(100.0)),
    ];
    let tint = add(&mut b, map, "tint", &own);
    assert!((look(&b, c) - 0.9).abs() < 1e-3, "the bright stays");
    // Stretched it is the layer as it is, and where the composition has it also as clear.
    b.set(map, props::OPACITY, n(50.0));
    assert!((look(&b, c) - 0.9).abs() < 1e-3);
    b.ap(Command::RemoveEffect {
        at: map,
        effect: tint,
    });
    assert_eq!(look(&b, c), 0.0);
    let (mut b, c, l, map) = scene(|b, c| b.solid(c, grey(1.0), 400, 300, [0.0, 0.0]));
    b.set(map, props::OPACITY, n(50.0));
    wipe(&mut b, l, map, 1);
    assert!(
        (look(&b, c) - 0.9 * left(0.5)).abs() < 2e-3,
        "half of the light"
    );
    // An adjustment layer is a map as any other.
    let mut b2 = B::new();
    let c2 = b2.comp(400, 300, [0.0; 3]);
    let map2 = b2.solid(c2, grey(1.0), 30, 30, [0.0, 0.0]);
    b2.ap(Command::SetSwitch {
        at: map2,
        switch: Switch::Adjustment,
        on: true,
    });
    let l2 = b2.solid(c2, [0.9, 0.5, 0.2, 1.0], 100, 60, [150.0, 120.0]);
    wipe(&mut b2, l2, map2, 0);
    assert!((look(&b2, c2) - 0.9).abs() < 1e-3);
    // Later it is not there any more.
    let stretch = b2.p().comp(c2).expect("comp").layers[&map2.layer].stretch;
    b2.ap(Command::SetTiming {
        at: map2,
        in_point: Time(S),
        out_point: Time(2 * S),
        start_time: Time::ZERO,
        stretch,
    });
    assert_eq!(look(&b2, c2), 0.0);
    b2.ap(Command::RemoveLayer { at: map2 });
    let _ = look(&b2, c2);
}

/// Layers that read each other, or themselves, come to an end.
#[test]
fn layers_that_read_each_other_come_to_an_end() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let (mut b, c, l, map) = scene(|b, c| b.solid(c, grey(1.0), 30, 30, [0.0, 0.0]));
    wipe(&mut b, l, map, 0);
    wipe(&mut b, map, l, 1);
    let px = see(&mut e, &b, c);
    assert!(px.iter().all(|v| v.is_finite()));
    // Itself, without its effects: by its own light, as if none was chosen.
    let (mut b, c, l, _) = scene(|b, c| b.solid(c, grey(1.0), 30, 30, [0.0, 0.0]));
    wipe(&mut b, l, l, 0);
    let itself = see(&mut e, &b, c);
    let (mut b, c, l, _) = scene(|b, c| b.solid(c, grey(1.0), 30, 30, [0.0, 0.0]));
    let own = [("completion", n(50.0)), ("softness", n(20.0))];
    add(&mut b, l, "gradient_wipe", &own);
    assert!(worst(&itself, &see(&mut e, &b, c)) < 1e-3);
    // Many that read all the others: an answer or an error, and soon.
    let mut b = B::new();
    let c = b.comp(64, 64, [0.0; 3]);
    let all: Vec<_> = (0..12)
        .map(|i| b.solid(c, grey(f64::from(i) / 12.0), 20, 20, [f64::from(i), 0.0]))
        .collect();
    for a in &all {
        for o in &all {
            let mut own = vec![("completion", n(5.0))];
            own.extend(by(*o, 0));
            add(&mut b, *a, "gradient_wipe", &own);
        }
    }
    let start = std::time::Instant::now();
    let s = RenderSettings::default();
    let plan = mish_render::plan(b.p(), c, Time::ZERO, &s);
    println!("{:?}, {:?}", plan.map(|p| p.ops.len()), start.elapsed());
    assert!(start.elapsed().as_secs() < 20);
}

/// The frame is drawn anew when only the map changes, and an adjustment layer reads one as well.
/// Parts of a frame fit together.
#[test]
fn a_change_of_the_map_is_seen_and_parts_have_no_seams() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(300, 200, [0.1, 0.2, 0.3]);
    let map = stairs(&mut b, c, 6, [300, 200], [0.0, 0.0]);
    hide(&mut b, map);
    for i in 0..6u32 {
        let x = f64::from(i) * 50.0;
        b.solid(c, [1.0, f64::from(i) / 6.0, 0.0, 1.0], 25, 200, [x, 0.0]);
    }
    let over = b.solid(c, [1.0; 4], 300, 200, [0.0, 0.0]);
    b.ap(Command::SetSwitch {
        at: over,
        switch: Switch::Adjustment,
        on: true,
    });
    let mut own = vec![("radius", n(24.0))];
    own.extend(by(map, 1));
    add(&mut b, over, "map_blur", &own);
    let before = see(&mut e, &b, c);
    // Sharp where the map is black, soft where it is white.
    let step = |px: &[f32], x: u32| (at(px, 300, x, 100)[0] - at(px, 300, x + 1, 100)[0]).abs();
    assert!(step(&before, 24) > 0.5, "{}", step(&before, 24));
    assert!(step(&before, 274) < 0.1, "{}", step(&before, 274));
    for region in [[100, 60, 80, 80], [0, 0, 50, 200], [222, 130, 78, 70]] {
        let s = RenderSettings {
            region: Some(region),
            ..RenderSettings::default()
        };
        let (pw, px) = render_with(&mut e, b.p(), c, 0, &s);
        let [x0, y0, _, h] = mish_render::region_pixels([300, 200], Some(region), 1);
        let whole = (0..h).flat_map(|y| (0..pw).map(move |x| (x, y)));
        let cut: Vec<f32> = whole
            .flat_map(|(x, y)| at(&before, 300, x0 + x, y0 + y))
            .collect();
        let far = worst(&cut, &px);
        assert!(far < 1e-3, "{region:?}: {far}");
    }
    b.set(map, props::POSITION, Value::Vec3([-150.0, 0.0, 0.0]));
    let after = see(&mut e, &b, c);
    assert!(worst(&before, &after) > 0.1, "the map has moved");
}
