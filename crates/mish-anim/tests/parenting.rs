// SPDX-License-Identifier: GPL-3.0-only
//! Parents are given and taken without moving a layer.

use mish_anim::parenting::{can_parent, set_parent, set_parent_drawn};
use mish_anim::transform::{Mat4, world_matrix};
use mish_anim::{ops, transform_at};
use mish_core::layer::{AutoOrient, LayerKind, Switch, props};
use mish_core::project::CompSettings;
use mish_core::property::{Property, path};
use mish_core::{
    Command, Ease, FrameRate, Id, Interp, Keyframe, Layer, LayerRef, Project, Time, Value,
};
use std::collections::BTreeSet;

const S: i64 = mish_core::time::FLICKS_PER_SECOND;

fn run(p: &mut Project, commands: Vec<Command>) {
    for c in commands {
        c.apply(p).expect("applies");
    }
}

fn add_comp(p: &mut Project) -> Id {
    let id = p.peek_id();
    let settings = CompSettings {
        width: 640,
        height: 360,
        pixel_aspect: [1, 1],
        frame_rate: FrameRate::FPS_25,
        duration: Time(4 * S),
        start_time: Time::ZERO,
        background: [0.0; 3],
        motion_blur: Default::default(),
    };
    let name = "c".into();
    run(
        p,
        vec![Command::AddComp {
            id,
            name,
            parent: None,
            settings,
        }],
    );
    id
}

fn prop(name: &str) -> Vec<String> {
    path(&[props::TRANSFORM, name])
}

/// A layer at a place, turned and scaled (percent).
fn layer(at: [f64; 2], turn: f64, scale: [f64; 2]) -> Layer {
    let mut l = Layer::new("l", LayerKind::Null, Time::ZERO, Time(4 * S));
    let mut set = |name: &str, v: Value| l.props.get_mut(&prop(name)).expect("prop").value = v;
    set(props::POSITION, Value::Vec3([at[0], at[1], 0.0]));
    set(props::ANCHOR, Value::Vec3([7.0, 3.0, 0.0]));
    set(props::ROTATION_Z, Value::Scalar(turn));
    set(props::SCALE, Value::Vec3([scale[0], scale[1], 100.0]));
    l
}

fn add(p: &mut Project, comp: Id, layer: Layer) -> Id {
    let id = p.peek_id();
    let layer = Box::new(layer);
    run(
        p,
        vec![Command::AddLayer {
            comp,
            id,
            index: 0,
            layer,
        }],
    );
    id
}

/// Moves on a curve with eased keyframes, turns and grows.
fn animated() -> Layer {
    let mut l = layer([100.0, 50.0], 10.0, [100.0, 100.0]);
    let eased = |t: i64, v: Value, dims: usize, speed: f64| {
        let mut k = Keyframe::linear(Time(t), v, dims).with_interp(Interp::Bezier);
        k.in_ease = vec![Ease::new(speed, 0.4); dims];
        k.out_ease = vec![Ease::new(speed * 0.5, 0.3); dims];
        k
    };
    let at = |x: f64, y: f64| Value::Vec3([x, y, 0.0]);
    let position = l.props.get_mut(&prop(props::POSITION)).expect("position");
    let mut a = eased(0, at(100.0, 50.0), 1, 80.0);
    a.spatial_out = [60.0, 90.0, 0.0];
    let mut b = eased(2 * S, at(300.0, 200.0), 1, 120.0);
    b.spatial_in = [-40.0, 10.0, 0.0];
    b.spatial_out = [40.0, -10.0, 0.0];
    for k in [a, b, eased(3 * S, at(320.0, 90.0), 1, 30.0)] {
        position.set_key(k);
    }
    let turn = l.props.get_mut(&prop(props::ROTATION_Z)).expect("rotation");
    turn.set_key(eased(0, Value::Scalar(10.0), 1, 30.0));
    turn.set_key(eased(3 * S, Value::Scalar(200.0), 1, 90.0));
    let scale = l.props.get_mut(&prop(props::SCALE)).expect("scale");
    scale.set_key(eased(0, Value::Vec3([50.0, 80.0, 100.0]), 3, 20.0));
    scale.set_key(eased(3 * S, Value::Vec3([150.0, 30.0, 100.0]), 3, 40.0));
    l
}

fn world(p: &Project, comp: Id, id: Id, t: i64) -> Mat4 {
    world_matrix(p.comp(comp).expect("comp"), id, Time(t))
}

#[track_caller]
fn same(a: &Mat4, b: &Mat4, what: &str) {
    let off = |i: usize| (a[i / 4][i % 4] - b[i / 4][i % 4]).abs();
    let worst = (0..16).map(off).fold(0.0, f64::max);
    assert!(worst < 1e-6, "{what}: {worst}\n{a:?}\n{b:?}");
}

fn parent(p: &mut Project, comp: Id, layers: &[Id], to: Option<Id>, t: i64) -> usize {
    let c = p.comp(comp).expect("comp");
    let layers: BTreeSet<Id> = layers.iter().copied().collect();
    let commands = set_parent(comp, c, &layers, to, Time(t));
    let n = commands.len();
    let label = "cmd-parent".into();
    run(p, vec![Command::Batch { label, commands }]);
    n
}

const TIMES: [i64; 6] = [0, S / 2, S, 3 * S / 2, 5 * S / 2, 3 * S];

#[test]
fn all_motion_is_kept_under_a_parent_that_stands_still() {
    // Turned and scaled evenly, also mirrored; and scaled unevenly without a turn.
    for (turn, scale) in [
        (0.0, [100.0, 100.0]),
        (30.0, [50.0, 50.0]),
        (-140.0, [250.0, 250.0]),
        (25.0, [-80.0, 80.0]),
    ] {
        let mut p = Project::new();
        let comp = add_comp(&mut p);
        let to = add(&mut p, comp, layer([200.0, 120.0], turn, scale));
        let id = add(&mut p, comp, animated());
        let before = TIMES.map(|t| world(&p, comp, id, t));
        let was = p.comp(comp).expect("comp").layers[&id].clone();
        parent(&mut p, comp, &[id], Some(to), S);
        assert_eq!(p.comp(comp).expect("comp").layers[&id].parent, Some(to));
        for (t, b) in TIMES.iter().zip(&before) {
            same(
                &world(&p, comp, id, *t),
                b,
                &format!("{turn} {scale:?} {t}"),
            );
        }
        // And back: the numbers are those from before.
        parent(&mut p, comp, &[id], None, 2 * S);
        let l = &p.comp(comp).expect("comp").layers[&id];
        for name in [props::POSITION, props::SCALE, props::ROTATION_Z] {
            let of = |l: &Layer| l.props.get(&prop(name)).expect("prop").clone();
            near(&of(l), &of(&was));
        }
    }
}

/// Equal up to rounding.
#[track_caller]
fn near(a: &Property, b: &Property) {
    let numbers = |p: &Property| -> Vec<f64> {
        let mut out = Vec::new();
        for (v, k) in [(&p.value, None)]
            .into_iter()
            .chain(p.keys.iter().map(|k| (&k.value, Some(k))))
        {
            match v {
                Value::Scalar(x) => out.push(*x),
                Value::Vec3(x) => out.extend(x),
                other => panic!("{other:?}"),
            }
            if let Some(k) = k {
                out.extend(k.in_ease.iter().chain(&k.out_ease).map(|e| e.speed));
                out.extend(k.spatial_in.iter().chain(&k.spatial_out));
            }
        }
        out
    };
    let (a, b) = (numbers(a), numbers(b));
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(&b) {
        assert!((x - y).abs() < 1e-6, "{x} {y}\n{a:?}\n{b:?}");
    }
}

#[test]
fn a_layer_stays_at_the_current_time_under_a_moving_parent() {
    let mut p = Project::new();
    let comp = add_comp(&mut p);
    let (a, b) = (
        add(&mut p, comp, animated()),
        add(&mut p, comp, layer([400.0, 10.0], 70.0, [30.0, 30.0])),
    );
    // Even scale only, so that nothing is skewed.
    let even = Property::new(Value::Vec3([60.0, 60.0, 100.0]));
    let at = LayerRef { comp, layer: a };
    run(
        &mut p,
        vec![Command::SetProperty {
            at,
            path: prop(props::SCALE),
            prop: even,
        }],
    );
    let c = add(&mut p, comp, layer([20.0, 30.0], 15.0, [120.0, 70.0]));
    let t = 3 * S / 2;
    let before = world(&p, comp, c, t);
    parent(&mut p, comp, &[c], Some(a), t);
    same(&world(&p, comp, c, t), &before, "to the first");
    parent(&mut p, comp, &[c], Some(b), t);
    same(&world(&p, comp, c, t), &before, "from one to another");
    parent(&mut p, comp, &[c], None, t);
    same(&world(&p, comp, c, t), &before, "and free again");
}

#[test]
fn separate_axes_and_oriented_layers_stay_too() {
    for (auto, turn) in [(false, 0.0), (false, 40.0), (true, 40.0)] {
        for separate in [false, true] {
            let mut p = Project::new();
            let comp = add_comp(&mut p);
            let to = add(&mut p, comp, layer([200.0, 120.0], turn, [50.0, 50.0]));
            let id = add(&mut p, comp, animated());
            let at = LayerRef { comp, layer: id };
            if separate {
                let c = ops::separate_dimensions(&p, at, true).expect("separate");
                run(&mut p, vec![c]);
            }
            if auto {
                let mode = AutoOrient::AlongPath;
                run(&mut p, vec![Command::SetAutoOrient { at, mode }]);
            }
            let before = TIMES.map(|t| world(&p, comp, id, t));
            parent(&mut p, comp, &[id], Some(to), S);
            let what = format!("auto {auto}, separate {separate}, turned {turn}");
            for (t, b) in TIMES.iter().zip(&before) {
                let after = world(&p, comp, id, *t);
                // Turned axes move the layer elsewhere at other times, and its direction
                // with it.
                if !separate || turn == 0.0 {
                    same(&after, b, &format!("{what} at {t}"));
                } else if *t == S && !auto {
                    same(&after, b, &what);
                }
            }
        }
    }
}

#[test]
fn loops_locked_layers_and_layers_that_have_it_are_passed_over() {
    let mut p = Project::new();
    let comp = add_comp(&mut p);
    let ids: Vec<Id> = (0..4)
        .map(|i| add(&mut p, comp, layer([f64::from(i), 0.0], 0.0, [100.0; 2])))
        .collect();
    let [a, b, c, locked] = ids[..] else {
        panic!("four layers");
    };
    parent(&mut p, comp, &[b], Some(a), 0);
    parent(&mut p, comp, &[c], Some(b), 0);
    let at = LayerRef {
        comp,
        layer: locked,
    };
    let switch = Switch::Lock;
    run(
        &mut p,
        vec![Command::SetSwitch {
            at,
            switch,
            on: true,
        }],
    );
    let now = p.comp(comp).expect("comp");
    assert!(can_parent(now, c, a) && can_parent(now, locked, c));
    assert!(!can_parent(now, a, a) && !can_parent(now, a, c));
    let before = p.clone();
    assert_eq!(parent(&mut p, comp, &[a, b, c, locked], Some(c), 0), 0);
    assert_eq!(parent(&mut p, comp, &[b], Some(a), 0), 0, "it has it");
    assert_eq!(p, before);
    // A parent and its child given the same one: both stay.
    let to = add(&mut p, comp, layer([90.0, 40.0], 20.0, [200.0, 200.0]));
    let worlds = [b, c].map(|id| world(&p, comp, id, 0));
    parent(&mut p, comp, &[b, c], Some(to), 0);
    for (id, w) in [b, c].iter().zip(&worlds) {
        same(&world(&p, comp, *id, 0), w, "both");
    }
}

#[test]
fn a_parent_scaled_to_nothing_changes_only_the_link() {
    let mut p = Project::new();
    let comp = add_comp(&mut p);
    let to = add(&mut p, comp, layer([90.0, 40.0], 20.0, [0.0, 0.0]));
    let id = add(&mut p, comp, layer([10.0, 40.0], 20.0, [100.0, 100.0]));
    let before = transform_at(&p.comp(comp).expect("comp").layers[&id], Time::ZERO);
    assert_eq!(parent(&mut p, comp, &[id], Some(to), 0), 1);
    let l = &p.comp(comp).expect("comp").layers[&id];
    assert_eq!(l.parent, Some(to));
    assert_eq!(transform_at(l, Time::ZERO), before);
}

/// Parents that are drawn elsewhere than their keyframes have them: expressions do that.
#[test]
fn a_layer_stays_under_parents_that_are_drawn_elsewhere() {
    let mut p = Project::new();
    let comp = add_comp(&mut p);
    let a = add(&mut p, comp, layer([100.0, 40.0], 10.0, [100.0, 100.0]));
    let b = add(&mut p, comp, layer([20.0, 90.0], 0.0, [50.0, 50.0]));
    let child = add(&mut p, comp, layer([30.0, 60.0], 25.0, [80.0, 120.0]));
    // The same composition with the parents somewhere else.
    let drawn = |p: &Project| {
        let mut c = p.comp(comp).expect("comp").clone();
        for (id, at, turn) in [(a, [-60.0, 200.0], 70.0), (b, [300.0, 10.0], -130.0)] {
            let l = c.layers.get_mut(&id).expect("layer");
            let mut set = |n: &str, v| l.props.get_mut(&prop(n)).expect("prop").value = v;
            set(props::POSITION, Value::Vec3([at[0], at[1], 0.0]));
            set(props::ROTATION_Z, Value::Scalar(turn));
        }
        c
    };
    let place = |p: &Project| world_matrix(&drawn(p), child, Time::ZERO);
    let before = place(&p);
    for to in [Some(a), Some(b), None] {
        let now = drawn(&p);
        let c = p.comp(comp).expect("comp");
        let set = set_parent_drawn(comp, c, &now, &[child].into(), to, Time::ZERO);
        assert!(set.len() > 1);
        run(&mut p, set);
        assert_eq!(p.comp(comp).expect("comp").layers[&child].parent, to);
        same(&place(&p), &before, "drawn in the same place");
    }
}
