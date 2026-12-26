// SPDX-License-Identifier: GPL-3.0-only
//! Effects on layers: what all of them rely on, with Tint and with a blur made for tests.

mod common;

use common::{B, S, at, close, render, render_with};
use mish_core::drawing::{Mask, MaskMode};
use mish_core::effect::Effect;
use mish_core::layer::{BlendMode, LayerKind, Switch, props};
use mish_core::project::{BitDepth, MotionBlur};
use mish_core::property::PropGroup;
use mish_core::value::BezierPath;
use mish_core::{Command, Id, Interp, Keyframe, LayerRef, Time, Value};
use mish_render::{Engine, RenderSettings};

fn effect(b: &mut B, at: LayerRef, kind: &str, values: &[(&str, Value)]) -> Id {
    let id = b.p().peek_id();
    let index = b.p().comp(at.comp).expect("comp").layers[&at.layer]
        .effects
        .len();
    let mut own = PropGroup::default();
    for (name, v) in values {
        own.insert(
            &[(*name).to_owned()],
            mish_core::property::Property::new(v.clone()),
        );
    }
    b.ap(Command::AddEffect {
        at,
        index,
        effect: Effect::new(id, kind),
        props: own,
    });
    id
}

fn blur(b: &mut B, at: LayerRef, radius: f64) -> Id {
    effect(b, at, "probe", &[("radius", Value::Scalar(radius))])
}

fn switch(b: &mut B, at: LayerRef, switch: Switch) {
    b.ap(Command::SetSwitch {
        at,
        switch,
        on: true,
    });
}

fn worst(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    let far = a.iter().zip(b).map(|(a, b)| (a - b).abs());
    far.fold(0.0, |m, d| if d.is_nan() { f32::NAN } else { m.max(d) })
}

fn settings(downsample: u32) -> RenderSettings {
    RenderSettings {
        downsample,
        ..RenderSettings::default()
    }
}

/// Every other `n`th of the picture, by the mean of the pixels it stands for.
fn smaller(px: &[f32], w: u32, n: u32) -> Vec<f32> {
    let h = px.len() as u32 / 4 / w;
    let mut out = Vec::new();
    for y in 0..h / n {
        for x in 0..w / n {
            let mut sum = [0.0; 4];
            for (i, j) in (0..n).flat_map(|j| (0..n).map(move |i| (i, j))) {
                let v = at(px, w, x * n + i, y * n + j);
                for (s, v) in sum.iter_mut().zip(v) {
                    *s += v / (n * n) as f32;
                }
            }
            out.extend(sum);
        }
    }
    out
}

const RED: [f64; 4] = [1.0, 0.0, 0.0, 1.0];

#[test]
fn tint_is_its_formula() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let (black, white) = ([0.1, 0.0, 0.4], [1.0, 0.8, 0.2]);
    for (color, amount) in [
        ([0.2, 0.6, 0.9, 1.0], 100.0),
        ([0.2, 0.6, 0.9, 0.5], 30.0),
        ([1.0, 1.0, 1.0, 0.25], 100.0),
        ([0.0, 0.0, 0.0, 1.0], 75.0),
    ] {
        let mut b = B::new();
        let c = b.comp(8, 8, [0.0; 3]);
        let l = b.solid(c, color, 8, 8, [0.0, 0.0]);
        let full = |[r, g, b]: [f64; 3]| Value::Color([r, g, b, 1.0]);
        effect(
            &mut b,
            l,
            "tint",
            &[
                ("black", full(black)),
                ("white", full(white)),
                ("amount", Value::Scalar(amount)),
            ],
        );
        let see = RenderSettings {
            transparent: true,
            ..RenderSettings::default()
        };
        let (w, px) = render_with(&mut e, b.p(), c, 0, &see);
        let [r, g, bl, a] = color;
        let light = 0.2126 * r + 0.7152 * g + 0.0722 * bl;
        let mut want = [a as f32; 4];
        for i in 0..3 {
            let tinted = black[i] + (white[i] - black[i]) * light;
            let v = color[i] + (tinted - color[i]) * amount / 100.0;
            want[i] = (v * a) as f32;
        }
        let got = at(&px, w, 4, 4);
        assert!(close(got, want, 1e-3), "{got:?}, not {want:?}");
    }
}

#[test]
fn an_effect_animates_and_is_undone() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(8, 8, [0.0; 3]);
    let l = b.solid(c, RED, 8, 8, [0.0, 0.0]);
    let before = render(&mut e, b.p(), c, 0).1;
    let id = effect(&mut b, l, "tint", &[]);
    for (t, v) in [(0, 0.0), (S, 100.0)] {
        let path = Effect::prop(id, "amount");
        if t == 0
            && b.p().comp(c).expect("comp").layers[&l.layer]
                .props
                .get(&path)
                .is_none()
        {
            b.ap(Command::InsertProperty {
                at: l,
                path: path.clone(),
                prop: mish_core::property::Property::new(Value::Scalar(0.0)),
            });
        }
        b.ap(Command::SetKey {
            at: l,
            path,
            key: Keyframe::linear(Time(t), Value::Scalar(v), 1).with_interp(Interp::Linear),
        });
    }
    let green = |e: &mut Engine, b: &B, frame| at(&render(e, b.p(), c, frame).1, 8, 4, 4)[1];
    assert_eq!(green(&mut e, &b, 0), 0.0);
    assert!((green(&mut e, &b, 15) - 0.1063).abs() < 1e-3);
    assert!((green(&mut e, &b, 30) - 0.2126).abs() < 1e-3);
    while b.p().comp(c).expect("comp").layers[&l.layer].effects.len() == 1 {
        assert!(b.doc.undo());
    }
    assert_eq!(render(&mut e, b.p(), c, 0).1, before);
}

/// Switched off, unknown to this build, or with values that change nothing: the picture is
/// the same to the bit, and nothing is drawn for them.
#[test]
fn an_effect_that_does_nothing_costs_nothing() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(32, 32, [0.2; 3]);
    let l = b.solid(c, [0.3, 0.6, 0.9, 0.7], 20, 20, [3.3, 4.7]);
    b.set(l, props::ROTATION_Z, Value::Scalar(20.0));
    let plain = render(&mut e, b.p(), c, 0).1;
    let off = effect(&mut b, l, "tint", &[]);
    b.ap(Command::SetEffect {
        at: l,
        effect: Effect {
            enabled: false,
            ..Effect::new(off, "tint")
        },
    });
    effect(&mut b, l, "org.example.not_here", &[]);
    effect(&mut b, l, "tint", &[("amount", Value::Scalar(0.0))]);
    blur(&mut b, l, 0.0);
    // Those that only hold a value never do anything.
    let control = |d: &&&mish_effects::Description| d.category == mish_effects::Category::Control;
    for d in mish_effects::ALL.iter().filter(control) {
        effect(&mut b, l, d.id, &[]);
    }
    e.clear_cache();
    let passes = e.stats.effect_passes;
    assert_eq!(render(&mut e, b.p(), c, 0).1, plain);
    assert_eq!(e.stats.effect_passes, passes);
}

/// The blur of a solid is known: across an edge it falls evenly over twice the radius, and it
/// goes on outside the layer.
#[test]
fn an_effect_reaches_out_of_its_layer() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(96, 96, [0.0; 3]);
    let l = b.solid(c, [1.0; 4], 40, 40, [28.0, 28.0]);
    blur(&mut b, l, 8.0);
    let (w, px) = render(&mut e, b.p(), c, 0);
    for x in 0..96u32 {
        // The pixels of a box of 17 that lie on the solid, the two outermost by half.
        let mut sum = 0.0;
        for i in -8i32..=8 {
            let weight = if i.abs() == 8 { 0.5 } else { 1.0 };
            if (28..68).contains(&(x as i32 + i)) {
                sum += weight;
            }
        }
        let want = sum / 16.0;
        let got = at(&px, w, x, 48)[0];
        assert!((got - want).abs() < 2e-3, "{x}: {got}, not {want}");
    }
}

/// Masks come before effects: the blur softens the edge of the mask.
#[test]
fn masks_come_first() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(64, 64, [0.0; 3]);
    let l = b.solid(c, [1.0; 4], 64, 64, [0.0, 0.0]);
    let id = b.p().peek_id();
    let mut mask = Mask::new(id, "m");
    mask.mode = MaskMode::Add;
    b.ap(Command::AddMask {
        at: l,
        index: 0,
        mask,
        props: Mask::props(BezierPath {
            vertices: vec![[0.0, 0.0], [32.0, 0.0], [32.0, 64.0], [0.0, 64.0]],
            in_tangents: vec![[0.0; 2]; 4],
            out_tangents: vec![[0.0; 2]; 4],
            closed: true,
            feather: Vec::new(),
        }),
    });
    blur(&mut b, l, 8.0);
    let (w, px) = render(&mut e, b.p(), c, 0);
    assert!(
        (at(&px, w, 36, 32)[0] - 0.25).abs() < 0.05,
        "outside the mask"
    );
    assert!((at(&px, w, 20, 32)[0] - 1.0).abs() < 1e-3);
    assert!(at(&px, w, 44, 32)[0] < 1e-3);
}

/// A layer of every kind with effects, turned and moved, at half and at a quarter of the
/// size looks as the whole one made smaller.
#[test]
fn a_smaller_preview_is_the_same_picture() {
    let Some(mut e) = common::engine() else {
        return;
    };
    for rough in [0, 1] {
        for kind in 0..4 {
            let mut b = B::new();
            let inner = b.comp(120, 80, [0.0; 3]);
            b.solid(inner, [0.2, 0.9, 0.4, 1.0], 60, 80, [30.0, 0.0]);
            let c = b.comp(256, 256, [0.1; 3]);
            let kind = match kind {
                0 => LayerKind::Solid {
                    color: [0.9, 0.5, 0.1, 0.8],
                    width: 120,
                    height: 80,
                },
                1 => LayerKind::Comp { item: inner },
                2 => LayerKind::Text {
                    text: "Mish".into(),
                    letters: Default::default(),
                },
                _ => LayerKind::Comp { item: inner },
            };
            let text = matches!(kind, LayerKind::Text { .. });
            let l = b.layer(c, kind, if text { [40.0, 150.0] } else { [70.0, 60.0] });
            b.set(l, props::ROTATION_Z, Value::Scalar(15.0));
            if rough == 1 {
                switch(&mut b, l, Switch::Collapse);
            }
            effect(
                &mut b,
                l,
                "probe",
                &[
                    ("radius", Value::Scalar(16.0)),
                    ("rough", Value::Enum(rough)),
                    ("edge", Value::Vec2([40.0, 0.0])),
                ],
            );
            effect(&mut b, l, "tint", &[("amount", Value::Scalar(40.0))]);
            let (w, whole) = render(&mut e, b.p(), c, 0);
            for n in [2, 4] {
                let (_, px) = render_with(&mut e, b.p(), c, 0, &settings(n));
                let small = smaller(&whole, w, n);
                let far = small.iter().zip(&px).map(|(a, b)| (a - b).abs());
                let mean = far.sum::<f32>() / px.len() as f32;
                assert!(mean < 0.006, "1/{n}, rough {rough}, text {text}: {mean}");
            }
        }
    }
}

/// Of a layer that is partly out of sight only a part is drawn, and nobody sees it.
#[test]
fn what_is_out_of_sight_changes_nothing() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(1200, 300, [0.0; 3]);
    let wide = b.comp(1200, 300, [0.0; 3]);
    for i in 0..12u32 {
        let x = f64::from(i) * 100.0;
        b.solid(
            wide,
            [f64::from(i) / 12.0, 0.5, 0.2, 1.0],
            50,
            300,
            [x, 0.0],
        );
    }
    let l = b.layer(c, LayerKind::Comp { item: wide }, [0.0, 0.0]);
    effect(
        &mut b,
        l,
        "probe",
        &[("radius", Value::Scalar(20.0)), ("rough", Value::Enum(1))],
    );
    let (w, whole) = render(&mut e, b.p(), c, 0);
    for x in [130.0, 700.0] {
        let part = b.comp(100, 300, [0.0; 3]);
        let l2 = b.layer(part, LayerKind::Comp { item: wide }, [-x, 0.0]);
        effect(
            &mut b,
            l2,
            "probe",
            &[("radius", Value::Scalar(20.0)), ("rough", Value::Enum(1))],
        );
        let (pw, px) = render(&mut e, b.p(), part, 0);
        let mut cut = Vec::new();
        for y in 0..300 {
            for i in 0..pw {
                cut.extend(at(&whole, w, x as u32 + i, y));
            }
        }
        assert!(worst(&cut, &px) < 1e-3, "{x}: {}", worst(&cut, &px));
    }
}

/// An adjustment layer: its effects go over what is below it, where it is, as much as its
/// opacity says, and transparent places stay as transparent as they were.
#[test]
fn an_adjustment_layer_puts_its_effects_on_what_is_below() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let see = RenderSettings {
        transparent: true,
        ..RenderSettings::default()
    };
    let mut b = B::new();
    let c = b.comp(32, 32, [0.0; 3]);
    b.solid(c, [1.0, 0.0, 0.0, 0.5], 32, 32, [0.0, 0.0]);
    let l = b.solid(c, [1.0; 4], 16, 32, [0.0, 0.0]);
    switch(&mut b, l, Switch::Adjustment);
    let before = render_with(&mut e, b.p(), c, 0, &see).1;
    assert!(
        close(at(&before, 32, 4, 4), [0.5, 0.0, 0.0, 0.5], 1e-3),
        "{:?}",
        at(&before, 32, 4, 4)
    );
    effect(&mut b, l, "tint", &[]);
    b.set(l, props::OPACITY, Value::Scalar(50.0));
    let (w, px) = render_with(&mut e, b.p(), c, 0, &see);
    let grey = 0.2126 * 0.5 / 2.0;
    let got = at(&px, w, 4, 4);
    assert!(close(got, [0.25 + grey, grey, grey, 0.5], 1e-3), "{got:?}");
    assert!(close(at(&px, w, 24, 4), [0.5, 0.0, 0.0, 0.5], 1e-3));
}

/// Parts of a frame are the frame's: what the effects read around them is there.
#[test]
fn parts_of_a_frame_have_no_seams() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(300, 200, [0.1, 0.2, 0.3]);
    for i in 0..6u32 {
        let x = f64::from(i) * 50.0;
        b.solid(c, [1.0, f64::from(i) / 6.0, 0.0, 1.0], 25, 200, [x, 0.0]);
    }
    let own = b.solid(c, [0.0, 1.0, 0.0, 1.0], 90, 60, [100.0, 70.0]);
    b.set(own, props::ROTATION_Z, Value::Scalar(30.0));
    effect(
        &mut b,
        own,
        "probe",
        &[("radius", Value::Scalar(12.0)), ("rough", Value::Enum(1))],
    );
    let over = b.solid(c, [1.0; 4], 300, 200, [0.0, 0.0]);
    switch(&mut b, over, Switch::Adjustment);
    effect(
        &mut b,
        over,
        "probe",
        &[("radius", Value::Scalar(10.0)), ("rough", Value::Enum(1))],
    );
    for downsample in [1, 2] {
        let (w, whole) = render_with(&mut e, b.p(), c, 0, &settings(downsample));
        for region in [[100, 60, 80, 80], [0, 0, 50, 200], [222, 130, 78, 70]] {
            let s = RenderSettings {
                region: Some(region),
                ..settings(downsample)
            };
            let (pw, px) = render_with(&mut e, b.p(), c, 0, &s);
            let [x0, y0, _, h] = mish_render::region_pixels([300, 200], Some(region), downsample);
            let mut cut = Vec::new();
            for y in 0..h {
                for x in 0..pw {
                    cut.extend(at(&whole, w, x0 + x, y0 + y));
                }
            }
            let far = worst(&cut, &px);
            assert!(far < 1e-3, "{region:?} at 1/{downsample}: {far}");
        }
    }
}

/// A picture that is the same as before is not made again, also when the layer moves.
#[test]
fn a_moving_layer_keeps_its_effects() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(200, 200, [0.0; 3]);
    let l = b.solid(c, RED, 60, 60, [50.0, 50.0]);
    blur(&mut b, l, 6.0);
    render(&mut e, b.p(), c, 0);
    let passes = e.stats.effect_passes;
    assert_eq!(passes, 3);
    b.set(l, props::POSITION, Value::Vec3([70.0, 61.0, 0.0]));
    render(&mut e, b.p(), c, 0);
    assert_eq!(e.stats.effect_passes, passes);
}

/// Lengths grow with an adjustment layer, and one of enormous scale would ask for pictures
/// as large as a texture can be around a frame of a few pixels. A slow graphics card took a
/// minute for it, or gave up and showed nothing from then on.
#[test]
fn an_enormous_layer_does_not_ask_for_enormous_pictures() {
    for (w, h, limit) in [(48, 40, 2048), (1920, 1080, 3840)] {
        let mut b = B::new();
        let c = b.comp(w, h, [0.1; 3]);
        let l = b.solid(c, RED, 30, 30, [4.0, 4.0]);
        switch(&mut b, l, Switch::Adjustment);
        b.set(l, props::SCALE, Value::Vec3([1e300, 1e6, 100.0]));
        blur(&mut b, l, 100.0);
        blur(&mut b, l, 100.0);
        let p = mish_render::plan(b.p(), c, Time::ZERO, &settings(1)).expect("plan");
        let own = p.ops.iter().find_map(|o| o.effects.as_ref());
        let steps = &own.expect("effects").steps;
        assert_eq!(steps.len(), 2);
        for s in steps {
            let [x, y] = s.picture.size;
            assert!(x.max(y) <= limit, "{x}x{y} for {w}x{h}");
        }
    }
}

/// Shaders do not see a number outside its range, whatever the project says: ten thousand
/// layers with random effects and places, and not one value that is no number.
#[test]
fn random_effects_break_nothing() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let runs = std::env::var("MISH_EFFECT_RUNS").ok();
    let runs = runs.and_then(|n| n.parse().ok()).unwrap_or(400);
    let seed = std::env::var("MISH_EFFECT_SEED").ok();
    let seed = seed.and_then(|n| n.parse().ok()).unwrap_or(0x0123_4567);
    let mut rng = common::Rng(seed);
    let extremes = [
        0.0, -0.0, 1.0, -1.0, 1e-300, 1e9, -1e9, 1e300, -1e300, 0.5, 100.0,
    ];
    let kinds: Vec<_> = mish_effects::ALL
        .iter()
        .copied()
        .chain([&mish_effects::PROBE])
        .collect();
    // A table, a file that is none, one that is not there, and no file.
    let examples = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let files = ["luts/dusk.cube", "hello.mish", "luts/none.cube"];
    let files = files.map(|f| examples.join(f).to_string_lossy().into_owned());
    let [table, broken, missing] = files;
    let files = [table.clone(), table, broken, missing, String::new()];
    let depths = [BitDepth::Eight, BitDepth::Sixteen, BitDepth::ThirtyTwo];
    for run in 0..runs {
        let mut b = B::new();
        let pick = |rng: &mut common::Rng, n: usize| (rng.next() % n as u64) as usize;
        let depth = depths[pick(&mut rng, 3)];
        b.depth(depth, pick(&mut rng, 2) == 0, None);
        let inner = b.comp(20, 14, [0.0; 3]);
        b.solid(inner, [0.3, 1.0, 0.2, 0.9], 12, 9, [3.0, 2.0]);
        let c = b.comp(48, 40, [0.1; 3]);
        b.solid(c, [0.9, 0.2, 0.4, 0.6], 30, 30, [4.0, 4.0]);
        let num = |rng: &mut common::Rng| match pick(rng, 4) {
            0 => extremes[pick(rng, extremes.len())],
            _ => (rng.unit() - 0.3) * 120.0,
        };
        for _ in 0..1 + pick(&mut rng, 2) {
            let kind = match pick(&mut rng, 4) {
                0 => LayerKind::Text {
                    text: "Aй".into(),
                    letters: Default::default(),
                },
                1 => LayerKind::Comp { item: inner },
                _ => LayerKind::Solid {
                    color: [rng.unit(), rng.unit(), rng.unit(), rng.unit()],
                    width: 1 + pick(&mut rng, 60) as u32,
                    height: 1 + pick(&mut rng, 60) as u32,
                },
            };
            let place = [rng.unit() * 40.0, rng.unit() * 40.0];
            let l = b.layer(c, kind, place);
            if pick(&mut rng, 2) == 0 {
                b.set(l, props::ROTATION_Z, Value::Scalar(num(&mut rng)));
                let scale = [num(&mut rng), num(&mut rng), 100.0];
                b.set(l, props::SCALE, Value::Vec3(scale));
            }
            for s in [Switch::Adjustment, Switch::Collapse, Switch::MotionBlur] {
                if pick(&mut rng, 4) == 0 {
                    switch(&mut b, l, s);
                }
            }
            if pick(&mut rng, 4) == 0 {
                let mode = BlendMode::ALL[pick(&mut rng, BlendMode::ALL.len())];
                b.ap(Command::SetBlendMode { at: l, mode });
            }
            for _ in 0..1 + pick(&mut rng, 3) {
                let d = kinds[pick(&mut rng, kinds.len())];
                let mut values = Vec::new();
                for p in d.params {
                    let v = match p.default_value([60.0, 60.0]) {
                        Value::Scalar(_) => Value::Scalar(num(&mut rng)),
                        Value::Vec2(_) => Value::Vec2([num(&mut rng), num(&mut rng)]),
                        Value::Color(_) => Value::Color([(); 4].map(|()| num(&mut rng))),
                        Value::Enum(_) => Value::Enum(pick(&mut rng, 8) as u32),
                        Value::Path(_) => {
                            let n = pick(&mut rng, 20);
                            let to = |rng: &mut common::Rng| num(rng) / 100.0;
                            Value::Path(BezierPath {
                                vertices: (0..n).map(|_| [to(&mut rng), to(&mut rng)]).collect(),
                                in_tangents: vec![[0.0; 2]; n],
                                out_tangents: vec![[0.0; 2]; n],
                                ..BezierPath::default()
                            })
                        }
                        Value::Text(_) => Value::Text(files[pick(&mut rng, files.len())].clone()),
                        // Itself, one that reads others too, or none.
                        Value::Layer(_) => {
                            let all = &b.p().comp(c).expect("comp").order;
                            Value::Layer(all.iter().nth(pick(&mut rng, all.len() + 1)).copied())
                        }
                        other => other,
                    };
                    if pick(&mut rng, 5) > 0 {
                        values.push((p.id, v));
                    }
                }
                effect(&mut b, l, d.id, &values);
            }
        }
        if pick(&mut rng, 5) == 0 {
            b.motion_blur(
                c,
                MotionBlur {
                    enabled: true,
                    samples: 4,
                    ..MotionBlur::default()
                },
            );
        }
        let s = RenderSettings {
            region: (pick(&mut rng, 4) == 0).then_some([7, 5, 22, 19]),
            ..settings(1 << pick(&mut rng, 3))
        };
        let (_, px) = render_with(&mut e, b.p(), c, pick(&mut rng, 30) as i64, &s);
        if !px.iter().all(|v| v.is_finite()) {
            for l in b.p().comp(c).expect("comp").layers.values() {
                eprintln!("{depth:?} {:?} {:?}", l.blend_mode, l.switches);
                for e in &l.effects {
                    let own = |(p, v): (Vec<String>, &mish_core::property::Property)| {
                        (p[1] == e.id.0.to_string()).then(|| format!("{}={:?}", p[2], v.value))
                    };
                    let all = l.props.walk().into_iter().filter(|(p, _)| p.len() == 3);
                    eprintln!("  {} {:?}", e.kind, all.filter_map(own).collect::<Vec<_>>());
                }
            }
            let bad = px.iter().find(|v| !v.is_finite());
            eprintln!("{bad:?}");
        }
        assert!(
            px.iter().all(|v| v.is_finite()),
            "run {run} of seed {seed}: {s:?}"
        );
    }
}

/// A changed shader is taken while the program runs, one with a mistake is not.
#[test]
fn a_shader_is_changed_while_the_program_runs() {
    let good = mish_effects::find("tint").expect("tint").shader;
    let tint = mish_effects::find("tint").expect("tint");
    assert_eq!(mish_render::check_shader(tint, good), Ok(()));
    for bad in [
        "fn",
        "@fragment fn other() -> @location(0) vec4<f32> { return vec4<f32>(1.0); }",
        &good.replace("param.amount", "param.missing"),
    ] {
        assert!(mish_render::check_shader(tint, bad).is_err(), "{bad}");
    }
    let dir = std::env::temp_dir().join(format!("mish-shaders-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("folder");
    let file = dir.join("tint.wgsl");
    let mut folder = mish_render::ShaderFolder::new(&dir);
    std::fs::write(&file, good).expect("write");
    assert!(folder.look().is_empty(), "nothing changed");
    std::fs::write(&file, "nonsense").expect("write");
    let seen = folder.look();
    assert!(seen.len() == 1 && seen[0].1.is_err());
    assert!(folder.look().is_empty(), "told once");
    let before = mish_effects::shader_version(tint);
    // The same picture, so that other tests do not notice.
    std::fs::write(&file, format!("{good}\n// changed\n")).expect("write");
    assert_eq!(folder.look(), [("tint", Ok(()))]);
    assert_ne!(mish_effects::shader_version(tint), before);
    std::fs::write(&file, good).expect("write");
    assert_eq!(folder.look(), [("tint", Ok(()))]);
    assert_eq!(mish_effects::shader_version(tint), before);
    std::fs::remove_dir_all(&dir).expect("remove");
}

/// The end of a length in pixels.
fn longest(p: &mish_effects::Param) -> Option<f64> {
    match p.kind {
        mish_effects::ParamKind::Number {
            unit: mish_effects::Unit::Pixels,
            range,
            ..
        } => Some(range[1]),
        _ => None,
    }
}

/// Every effect on a picture of 4K that changes with each frame: the budget is 30 frames a
/// second. Run alone and in release, see docs/BENCH.md.
#[test]
#[ignore = "a measurement"]
fn time_of_effects_in_4k() {
    let Some(mut e) = common::engine() else {
        return;
    };
    // The second time with lengths as large as they get.
    let all = mish_effects::ALL.iter().map(|d| (d, false));
    let long = |d: &&&mish_effects::Description| d.params.iter().any(|p| longest(p).is_some());
    let wide = mish_effects::ALL.iter().filter(long).map(|d| (d, true));
    // One alone, if it is named.
    let only = std::env::var("MISH_EFFECT").ok();
    let wanted = |d: &mish_effects::Description| only.as_ref().is_none_or(|n| n == d.id);
    for (d, widest) in all.chain(wide).filter(|(d, _)| wanted(d)) {
        let mut b = B::new();
        let c = b.comp(3840, 2160, [0.1; 3]);
        let l = b.solid(c, [0.8, 0.4, 0.2, 1.0], 3840, 2160, [0.0, 0.0]);
        let mut took = Vec::new();
        // With its usual values an effect may have nothing to do.
        let mut values = Vec::new();
        for p in d.params {
            let v = match p.default_value([3840.0, 2160.0]) {
                Value::Scalar(v) => {
                    let most = longest(p).filter(|_| widest);
                    Value::Scalar(most.unwrap_or(v + 1.0))
                }
                Value::Path(_) => Value::Path(BezierPath {
                    vertices: vec![[0.0, 0.1], [0.4, 0.5], [1.0, 0.9]],
                    in_tangents: vec![[0.0; 2]; 3],
                    out_tangents: vec![[0.0; 2]; 3],
                    ..BezierPath::default()
                }),
                Value::Text(_) => {
                    let table = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                        .join("../../examples/luts/dusk.cube");
                    Value::Text(table.to_string_lossy().into_owned())
                }
                // One as large as this one.
                Value::Layer(_) => Value::Layer(Some(l.layer)),
                other => other,
            };
            values.push((p.id, v));
        }
        effect(&mut b, l, d.id, &values);
        for frame in 0..60 {
            let color = [frame as f64 / 60.0, 0.4, 0.2, 1.0];
            b.ap(Command::SetLayerKind {
                at: l,
                kind: LayerKind::Solid {
                    color,
                    width: 3840,
                    height: 2160,
                },
            });
            let start = std::time::Instant::now();
            let (s, none) = (settings(1), mish_render::CancelToken::new());
            let f = e.render(b.p(), c, Time(0), &s, &mish_render::NoMedia, &none);
            f.expect("render");
            let done = wgpu::PollType::wait_indefinitely();
            e.gpu().device.poll(done).expect("the GPU answers");
            took.push(start.elapsed().as_secs_f64() * 1e3);
        }
        took.sort_by(f64::total_cmp);
        println!(
            "{}{}: median {:.1} ms, worst {:.1} ms",
            d.id,
            if widest { ", widest" } else { "" },
            took[30],
            took[59]
        );
    }
}
