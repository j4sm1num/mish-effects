// SPDX-License-Identifier: GPL-3.0-only
//! Effects as things to copy, move, rename and delete, together with masks.

use mish_anim::drawing::{self, Item, Shift};
use mish_core::effect::Effect;
use mish_core::layer::props;
use mish_core::project::{CompSettings, MotionBlur};
use mish_core::property::{PropGroup, Property};
use mish_core::time::FrameRate;
use mish_core::{Command, Id, Layer, LayerKind, LayerRef, Project, Time, Value};
use std::collections::BTreeSet;

const AT: LayerRef = LayerRef {
    comp: Id(1),
    layer: Id(2),
};

fn effect(id: u64, name: &str) -> Command {
    let mut own = PropGroup::default();
    let amount = Property::new(Value::Scalar(id as f64));
    own.insert(&["amount".into()], amount);
    Command::AddEffect {
        at: AT,
        index: id as usize - 10,
        effect: Effect {
            name: name.into(),
            ..Effect::new(Id(id), "tint")
        },
        props: own,
    }
}

/// A layer with the effects 10, 11 ("Night") and 12.
fn project() -> Project {
    let mut p = Project::default();
    let settings = CompSettings {
        width: 100,
        height: 100,
        pixel_aspect: [1, 1],
        frame_rate: FrameRate::FPS_25,
        duration: Time(1000),
        start_time: Time::ZERO,
        background: [0.0; 3],
        motion_blur: MotionBlur::default(),
    };
    let comp = Command::AddComp {
        id: AT.comp,
        name: "c".into(),
        parent: None,
        settings,
    };
    let layer = Command::AddLayer {
        comp: AT.comp,
        id: AT.layer,
        index: 0,
        layer: Box::new(Layer::new("l", LayerKind::Null, Time::ZERO, Time(1000))),
    };
    let effects = [effect(10, ""), effect(11, "Night"), effect(12, "")];
    run(&mut p, [vec![comp, layer], effects.into()].concat());
    p
}

fn run(p: &mut Project, commands: Vec<Command>) {
    for c in commands {
        c.apply(p).expect("applies");
    }
    mish_core::validate::project(p).expect("valid");
}

fn layer(p: &Project) -> &Layer {
    &p.comp(AT.comp).expect("there").layers[&AT.layer]
}

/// Each effect by its amount, which copies keep.
fn amounts(p: &Project) -> Vec<f64> {
    let l = layer(p);
    let amount = |e: &Effect| match l.props.get(&Effect::prop(e.id, "amount"))?.value {
        Value::Scalar(v) => Some(v),
        _ => None,
    };
    l.effects.iter().filter_map(amount).collect()
}

fn items(ids: &[u64]) -> BTreeSet<Item> {
    ids.iter().map(|i| Item::Effect(Id(*i))).collect()
}

#[test]
fn the_path_of_a_parameter_leads_to_its_effect() {
    let path = Effect::prop(Id(11), "amount");
    assert_eq!(path[0], props::EFFECTS);
    assert_eq!(Item::of(&path), Some(Item::Effect(Id(11))));
    assert_eq!(Item::Effect(Id(11)).prop("amount"), path);
}

#[test]
fn copies_go_after_what_is_chosen() {
    let mut p = project();
    let clip = drawing::copy(layer(&p), &items(&[10, 11]));
    let (commands, new) = drawing::paste(&p, AT, layer(&p), &clip, &items(&[10]));
    run(&mut p, commands);
    assert_eq!(amounts(&p), [10.0, 10.0, 11.0, 11.0, 12.0]);
    let names: Vec<_> = layer(&p).effects.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["", "", "Night 2", "Night", ""]);
    assert_eq!(new.len(), 2);

    // With nothing chosen they go to the end.
    let (commands, _) = drawing::paste(&p, AT, layer(&p), &clip, &BTreeSet::new());
    run(&mut p, commands);
    assert_eq!(amounts(&p)[5..], [10.0, 11.0]);

    let mut p = project();
    let (commands, _) = drawing::duplicate(&p, AT, layer(&p), &items(&[10, 12]));
    run(&mut p, commands);
    assert_eq!(amounts(&p), [10.0, 10.0, 11.0, 12.0, 12.0]);
}

#[test]
fn effects_change_places() {
    for (how, wanted) in [
        (Shift::Up, [11.0, 10.0, 12.0]),
        (Shift::Down, [10.0, 12.0, 11.0]),
        (Shift::Top, [11.0, 10.0, 12.0]),
        (Shift::Bottom, [10.0, 12.0, 11.0]),
    ] {
        let mut p = project();
        let commands = drawing::shift(AT, layer(&p), &items(&[11]), how);
        run(&mut p, commands);
        assert_eq!(amounts(&p), wanted, "{how:?}");
    }
    for (chosen, index, wanted) in [
        (&[12][..], 0, [12.0, 10.0, 11.0]),
        (&[10, 12], 2, [11.0, 10.0, 12.0]),
        (&[10], 3, [11.0, 12.0, 10.0]),
        (&[10], 99, [11.0, 12.0, 10.0]),
        (&[11], 1, [10.0, 11.0, 12.0]),
        (&[11], 2, [10.0, 11.0, 12.0]),
    ] {
        let mut p = project();
        let commands = drawing::move_effects(AT, layer(&p), &items(chosen), index);
        run(&mut p, commands);
        assert_eq!(amounts(&p), wanted, "{chosen:?} to {index}");
    }
}

#[test]
fn effects_are_renamed_and_deleted() {
    let mut p = project();
    let rename = drawing::rename(AT, layer(&p), Item::Effect(Id(10)), "Day");
    run(&mut p, rename.into_iter().collect());
    assert_eq!(drawing::name(layer(&p), Item::Effect(Id(10))), Some("Day"));
    let commands = drawing::remove(AT, layer(&p), &items(&[10, 12]));
    run(&mut p, commands);
    assert_eq!(amounts(&p), [11.0]);
    assert_eq!(drawing::name(layer(&p), Item::Effect(Id(10))), None);
}
