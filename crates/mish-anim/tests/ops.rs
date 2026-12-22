// SPDX-License-Identifier: GPL-3.0-only
//! Time remap, freeze frame, reverse and separate dimensions, through real commands.

use mish_anim::{ops, scalar_at, source_seconds, transform_at};
use mish_core::layer::{LayerKind, MatteMode, Switch, TrackMatte, props};
use mish_core::project::CompSettings;
use mish_core::property::path;
use mish_core::{
    CmdError, Command, FrameRate, Id, Keyframe, Layer, LayerRef, Project, Time, Value,
};

const S: i64 = mish_core::time::FLICKS_PER_SECOND;

fn setup() -> (Project, LayerRef) {
    let mut p = Project::new();
    let comp = p.peek_id();
    let settings = CompSettings {
        width: 100,
        height: 100,
        pixel_aspect: [1, 1],
        frame_rate: FrameRate::FPS_30,
        duration: Time(10 * S),
        start_time: Time::ZERO,
        background: [0.0; 3],
        motion_blur: Default::default(),
    };
    Command::AddComp {
        id: comp,
        name: "c".into(),
        parent: None,
        settings,
    }
    .apply(&mut p)
    .expect("comp");
    let layer = p.peek_id();
    let l = Layer::new("l", LayerKind::Null, Time(S), Time(5 * S));
    Command::AddLayer {
        comp,
        id: layer,
        index: 0,
        layer: Box::new(l),
    }
    .apply(&mut p)
    .expect("layer");
    (p, LayerRef { comp, layer })
}

fn layer(p: &Project, at: LayerRef) -> &Layer {
    &p.comp(at.comp).expect("comp").layers[&at.layer]
}

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

#[test]
fn time_remap_starts_as_identity_and_can_be_retimed() {
    let (mut p, at) = setup();
    ops::enable_time_remap(&p, at)
        .expect("build")
        .apply(&mut p)
        .expect("apply");
    for t in [S, 2 * S, 4 * S] {
        assert!(close(
            source_seconds(layer(&p, at), Time(t)),
            (t - S) as f64 / S as f64
        ));
    }
    assert!(matches!(
        ops::enable_time_remap(&p, at),
        Err(CmdError::PropertyExists(_))
    ));
    // Play the first second of source over four seconds.
    let remap = path(&[props::TIME_REMAP]);
    let key = Keyframe::linear(Time(4 * S), Value::Scalar(1.0), 1);
    Command::SetKey {
        at,
        path: remap,
        key,
    }
    .apply(&mut p)
    .expect("retime");
    assert!(close(source_seconds(layer(&p, at), Time(3 * S)), 0.5));
}

#[test]
fn freeze_frame_holds_the_current_source_time() {
    let (mut p, at) = setup();
    ops::freeze_frame(&p, at, Time(3 * S))
        .expect("build")
        .apply(&mut p)
        .expect("apply");
    for t in [S, 2 * S, 3 * S, 5 * S - 1] {
        assert!(close(source_seconds(layer(&p, at), Time(t)), 2.0), "t={t}");
    }
}

#[test]
fn reverse_plays_backwards_in_place_with_keys() {
    let (mut p, at) = setup();
    let op = path(&[props::TRANSFORM, props::OPACITY]);
    for (t, v) in [(0, 0.0), (4 * S, 100.0)] {
        Command::SetKey {
            at,
            path: op.clone(),
            key: Keyframe::linear(Time(t), Value::Scalar(v), 1),
        }
        .apply(&mut p)
        .expect("key");
    }
    let frames = 30..150;
    let shown = |p: &Project| -> Vec<f64> {
        let at_frame = |f| source_seconds(layer(p, at), FrameRate::FPS_30.frame_to_time(f));
        frames.clone().map(at_frame).collect()
    };
    let reverse = |p: &mut Project| {
        let c = ops::reverse_layer(p, at).expect("build");
        c.apply(p).expect("apply");
    };
    let mut before = shown(&p);
    reverse(&mut p);
    // The same frames in the opposite order: none twice, none left out, and nothing from
    // after the out point, where footage may have ended.
    let after = shown(&p);
    before.reverse();
    assert!(before.iter().zip(&after).all(|(a, b)| close(*a, *b)));
    let l = layer(&p, at);
    assert_eq!((l.in_point, l.out_point), (Time(S), Time(5 * S)));
    // Opacity now falls over the layer instead of rising.
    let opacity = |t: i64| transform_at(l, mish_anim::layer_time(l, Time(t))).opacity;
    let frame = S / 30;
    assert!(close(opacity(S - frame), 100.0) && close(opacity(5 * S - frame), 0.0));
    // Twice gives the layer back.
    let (start, stretch) = (l.start_time, l.stretch);
    reverse(&mut p);
    reverse(&mut p);
    let l = layer(&p, at);
    assert_eq!((l.start_time, l.stretch), (start, stretch));
}

#[test]
fn separate_and_join_dimensions_keep_values_at_keys() {
    let (mut p, at) = setup();
    let pos = path(&[props::TRANSFORM, props::POSITION]);
    for (t, v) in [
        (0, [0.0, 0.0, 0.0]),
        (S, [100.0, 50.0, 0.0]),
        (2 * S, [100.0, 100.0, 10.0]),
    ] {
        let mut k = Keyframe::linear(Time(t), Value::Vec3(v), 1);
        k.spatial_auto = true;
        Command::SetKey {
            at,
            path: pos.clone(),
            key: k,
        }
        .apply(&mut p)
        .expect("key");
    }
    let position = |p: &Project, t: i64| transform_at(layer(p, at), Time(t)).position;
    let keys_before: Vec<[f64; 3]> = [0, S, 2 * S].iter().map(|t| position(&p, *t)).collect();
    ops::separate_dimensions(&p, at, true)
        .expect("build")
        .apply(&mut p)
        .expect("separate");
    assert!(layer(&p, at).position_separated);
    let x = layer(&p, at)
        .props
        .get(&path(&[props::TRANSFORM, props::POSITION_X]))
        .expect("x");
    assert!(close(scalar_at(x, Time(S)), 100.0));
    for (i, t) in [0, S, 2 * S].iter().enumerate() {
        let now = position(&p, *t);
        assert!(
            now.iter().zip(keys_before[i]).all(|(a, b)| close(*a, b)),
            "{now:?}"
        );
    }
    ops::separate_dimensions(&p, at, false)
        .expect("build")
        .apply(&mut p)
        .expect("join");
    for (i, t) in [0, S, 2 * S].iter().enumerate() {
        let now = position(&p, *t);
        assert!(
            now.iter().zip(keys_before[i]).all(|(a, b)| close(*a, b)),
            "{now:?}"
        );
    }
}

#[test]
fn nesting_and_parent_cycles_are_refused() {
    let (mut p, at) = setup();
    let inner = p.peek_id();
    let settings = p.comp(at.comp).expect("comp").settings.clone();
    Command::AddComp {
        id: inner,
        name: "inner".into(),
        parent: None,
        settings,
    }
    .apply(&mut p)
    .expect("comp");
    let nest = |p: &mut Project, comp: Id, item: Id| {
        let id = p.peek_id();
        let l = Layer::new("n", LayerKind::Comp { item }, Time::ZERO, Time(S));
        Command::AddLayer {
            comp,
            id,
            index: 0,
            layer: Box::new(l),
        }
        .apply(p)
    };
    nest(&mut p, at.comp, inner).expect("outer contains inner");
    assert_eq!(nest(&mut p, inner, at.comp), Err(CmdError::Cycle));
    assert_eq!(nest(&mut p, inner, inner), Err(CmdError::Cycle));

    let other = p.comp(at.comp).expect("comp").order[0];
    Command::SetParent {
        at,
        parent: Some(other),
    }
    .apply(&mut p)
    .expect("parent");
    let back = Command::SetParent {
        at: LayerRef {
            comp: at.comp,
            layer: other,
        },
        parent: Some(at.layer),
    };
    assert_eq!(back.apply(&mut p), Err(CmdError::Cycle));
}

fn add(p: &mut Project, comp: Id, l: Layer) -> LayerRef {
    let id = p.peek_id();
    Command::AddLayer {
        comp,
        id,
        index: 0,
        layer: Box::new(l),
    }
    .apply(p)
    .expect("layer");
    LayerRef { comp, layer: id }
}

/// Split and apply; the new parts.
fn split(p: &mut Project, at: LayerRef, t: Time) -> Vec<Id> {
    let (commands, new) = ops::split_layers(p, at.comp, &[at.layer], t).expect("build");
    for c in commands {
        c.apply(p).expect("apply");
    }
    new
}

#[test]
fn a_split_layer_goes_on_in_the_part_above_it() {
    let (mut p, at) = setup();
    let over = add(
        &mut p,
        at.comp,
        Layer::new("over", LayerKind::Null, Time(0), Time(S)),
    );
    let before = layer(&p, at).clone();
    let new = split(&mut p, at, Time(3 * S));
    let [part] = new[..] else {
        panic!("one new part: {new:?}")
    };
    let c = p.comp(at.comp).expect("comp");
    let order: Vec<Id> = c.order.iter().copied().collect();
    assert_eq!(order, [over.layer, part, at.layer]);
    let (first, rest) = (&c.layers[&at.layer], &c.layers[&part]);
    assert_eq!((first.in_point, first.out_point), (Time(S), Time(3 * S)));
    assert_eq!((rest.in_point, rest.out_point), (Time(3 * S), Time(5 * S)));
    // Everything else is as it was, the start of the source included.
    for l in [first, rest] {
        let mut l = l.clone();
        (l.in_point, l.out_point) = (before.in_point, before.out_point);
        assert_eq!(l, before);
    }
}

#[test]
fn only_unlocked_layers_that_the_time_crosses_are_split() {
    let (mut p, at) = setup();
    let same = p.clone();
    for t in [0, 1, 5, 6] {
        assert!(split(&mut p, at, Time(t * S)).is_empty(), "at {t} s");
    }
    assert_eq!(p, same);
    Command::SetSwitch {
        at,
        switch: Switch::Lock,
        on: true,
    }
    .apply(&mut p)
    .expect("lock");
    assert!(split(&mut p, at, Time(3 * S)).is_empty());
}

#[test]
fn parts_keep_their_parent_and_matte_together() {
    let (mut p, matte) = setup();
    let uses = |p: &mut Project, name: &str, from: i64, to: i64| {
        let mut l = Layer::new(name, LayerKind::Null, Time(from * S), Time(to * S));
        l.track_matte = Some(TrackMatte {
            layer: matte.layer,
            mode: MatteMode::Luma,
        });
        l.parent = Some(matte.layer);
        add(p, matte.comp, l)
    };
    let across = uses(&mut p, "across", 1, 5);
    let early = uses(&mut p, "early", 1, 2);
    let late = uses(&mut p, "late", 4, 5);
    // Only the matte is asked for; the layer it cuts through goes with it.
    let new = split(&mut p, matte, Time(3 * S));
    assert_eq!(new.len(), 2);
    let c = p.comp(matte.comp).expect("comp");
    let part = |name: &str| {
        let id = new.iter().find(|id| c.layers[*id].name == name);
        *id.expect(name)
    };
    let refs = |id: Id| {
        let l = &c.layers[&id];
        (l.track_matte.expect("matte").layer, l.parent)
    };
    let (old, rest) = (matte.layer, part("l"));
    assert_eq!(refs(across.layer), (old, Some(old)));
    assert_eq!(refs(part("across")), (rest, Some(rest)));
    assert_eq!(refs(early.layer), (old, Some(old)));
    // The parent moves a layer at any time, so it need not change.
    assert_eq!(refs(late.layer), (rest, Some(old)));
}

#[test]
fn a_stretched_layer_keeps_the_held_moment_in_place() {
    use mish_anim::layer_time;
    use mish_anim::ops::{Hold, stretch_layer, stretch_of};
    use mish_core::layer::Stretch;
    assert_eq!(stretch_of(200.0), Stretch { num: 2, den: 1 });
    assert_eq!(
        stretch_of(33.33),
        Stretch {
            num: 3333,
            den: 10_000
        }
    );
    assert_eq!(stretch_of(100.0), Stretch::NORMAL);
    // The layer goes from 1 to 5 seconds.
    for (percent, hold, span) in [
        (200.0, Hold::InPoint, (1.0, 9.0)),
        (200.0, Hold::OutPoint, (-3.0, 5.0)),
        (50.0, Hold::At(Time(3 * S)), (2.0, 4.0)),
        (1.0, Hold::InPoint, (1.0, 1.0 + 1.0 / 30.0)),
        (1.0, Hold::OutPoint, (5.0 - 1.0 / 30.0, 5.0)),
    ] {
        for backwards in [false, true] {
            let (mut p, at) = setup();
            if backwards {
                let c = ops::reverse_layer(&p, at).expect("reverse");
                c.apply(&mut p).expect("apply");
            }
            let fixed = match hold {
                Hold::InPoint => Time(S),
                Hold::OutPoint => Time(5 * S),
                Hold::At(t) => t,
            };
            let before = layer_time(layer(&p, at), fixed);
            let c = stretch_layer(&p, at, stretch_of(percent), hold).expect("stretch");
            c.apply(&mut p).expect("apply");
            let l = layer(&p, at);
            let ends = [l.in_point, l.out_point].map(|t| t.as_seconds_f64());
            assert!(close(ends[0], span.0) && close(ends[1], span.1), "{ends:?}");
            let after = layer_time(l, fixed);
            // To the smallest step of composition time.
            let step = (100.0 / percent).ceil() as i64;
            assert!((after.0 - before.0).abs() <= step, "{percent} {hold:?}");
            assert_eq!(l.stretch.is_reversed(), backwards);
        }
    }
    // The factor is the layer's own, not on top of the last one.
    let (mut p, at) = setup();
    for percent in [300.0, 100.0] {
        let c = stretch_layer(&p, at, stretch_of(percent), Hold::InPoint).expect("stretch");
        c.apply(&mut p).expect("apply");
    }
    assert_eq!(layer(&p, at), layer(&setup().0, at));
}
