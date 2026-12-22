// SPDX-License-Identifier: GPL-3.0-only
//! Copying and ordering layers and keyframes, through real commands.

use mish_anim::arrange::{
    LayerClip, copy_keys, copy_layers, duplicate_layers, paste_keys, paste_layers, reorder_layers,
    shift_layers,
};
use mish_core::layer::{LayerKind, MatteMode, Switch, TrackMatte, props};
use mish_core::project::CompSettings;
use mish_core::property::{Property, path};
use mish_core::{
    CmdError, Command, Comp, FrameRate, Id, Keyframe, Layer, LayerRef, Project, Time, Value,
    validate,
};
use std::collections::BTreeSet;

const S: i64 = mish_core::time::FLICKS_PER_SECOND;

fn add_comp(p: &mut Project) -> Id {
    let id = p.peek_id();
    let settings = CompSettings {
        width: 100,
        height: 100,
        pixel_aspect: [1, 1],
        frame_rate: FrameRate::FPS_25,
        duration: Time(10 * S),
        start_time: Time::ZERO,
        background: [0.0; 3],
        motion_blur: Default::default(),
    };
    let name = "c".into();
    let parent = None;
    run(
        p,
        vec![Command::AddComp {
            id,
            name,
            parent,
            settings,
        }],
    );
    id
}

/// Under the layers already there.
fn add(p: &mut Project, comp: Id, l: Layer) -> Id {
    let id = p.peek_id();
    let index = p.comp(comp).expect("comp").order.len();
    let layer = Box::new(l);
    run(
        p,
        vec![Command::AddLayer {
            comp,
            id,
            index,
            layer,
        }],
    );
    id
}

fn null(name: &str) -> Layer {
    Layer::new(name, LayerKind::Null, Time(S), Time(5 * S))
}

fn run(p: &mut Project, commands: Vec<Command>) {
    let label = "test".into();
    Command::Batch { label, commands }
        .apply(p)
        .expect("applies");
    validate::project(p).expect("valid");
}

fn names(p: &Project, comp: Id) -> Vec<String> {
    let c = p.comp(comp).expect("comp");
    c.layers_in_order().map(|(_, l)| l.name.clone()).collect()
}

fn layer<'a>(p: &'a Project, comp: Id, name: &str) -> (Id, &'a Layer) {
    let c: &Comp = p.comp(comp).expect("comp");
    let mut found = c.layers_in_order().filter(|(_, l)| l.name == name);
    found.next().unwrap_or_else(|| panic!("no layer {name}"))
}

fn set(ids: &[Id]) -> BTreeSet<Id> {
    ids.iter().copied().collect()
}

/// A child, its parent, the matte of the child, and one more, from the top; the child is
/// locked and names the parent in a property too.
fn family(p: &mut Project) -> (Id, [Id; 4]) {
    let comp = add_comp(p);
    let ids = ["Child", "Parent", "Matte 9", "Other"].map(|n| add(p, comp, null(n)));
    let at = LayerRef {
        comp,
        layer: ids[0],
    };
    let mut points = Property::new(Value::Layer(Some(ids[1])));
    points.set_key(Keyframe::linear(Time(S), Value::Layer(Some(ids[3])), 1));
    run(
        p,
        vec![
            Command::SetParent {
                at,
                parent: Some(ids[1]),
            },
            Command::SetTrackMatte {
                at,
                matte: Some(TrackMatte {
                    layer: ids[2],
                    mode: MatteMode::Luma,
                }),
            },
            Command::InsertProperty {
                at,
                path: path(&["effects", "layer"]),
                prop: points,
            },
            Command::SetSwitch {
                at,
                switch: Switch::Lock,
                on: true,
            },
        ],
    );
    (comp, ids)
}

fn points_to(l: &Layer) -> [Option<Id>; 2] {
    let p = l.props.get(&path(&["effects", "layer"])).expect("property");
    [&p.value, &p.keys[0].value].map(|v| match v {
        Value::Layer(id) => *id,
        other => panic!("{other:?}"),
    })
}

#[test]
fn copies_go_above_and_belong_together() {
    let mut p = Project::new();
    let (comp, ids) = family(&mut p);
    let (commands, new) = duplicate_layers(&p, comp, &set(&ids[..3])).expect("copies");
    run(&mut p, commands);
    assert_eq!(
        names(&p, comp),
        [
            "Child 2", "Child", "Parent 2", "Parent", "Matte 10", "Matte 9", "Other"
        ]
    );
    let (id, l) = layer(&p, comp, "Child 2");
    assert_eq!(id, new[0]);
    assert_eq!(l.parent, Some(new[1]));
    let m = l.track_matte.expect("matte");
    assert_eq!((m.layer, m.mode), (new[2], MatteMode::Luma));
    // The property follows the copied parent and keeps the layer that was not copied.
    assert_eq!(points_to(l), [Some(new[1]), Some(ids[3])]);
    assert!(l.switches.lock, "a copy of a locked layer is locked");
    assert_eq!((l.in_point, l.out_point), (Time(S), Time(5 * S)));
    // The originals are untouched.
    let (_, old) = layer(&p, comp, "Child");
    assert_eq!(old.parent, Some(ids[1]));
    assert_eq!(points_to(old), [Some(ids[1]), Some(ids[3])]);
}

#[test]
fn one_copy_keeps_what_its_original_leans_on() {
    let mut p = Project::new();
    let (comp, ids) = family(&mut p);
    let (commands, _) = duplicate_layers(&p, comp, &set(&ids[..1])).expect("copies");
    run(&mut p, commands);
    let (_, l) = layer(&p, comp, "Child 2");
    assert_eq!(l.parent, Some(ids[1]));
    assert_eq!(l.track_matte.map(|m| m.layer), Some(ids[2]));
}

#[test]
fn another_composition_gets_the_layers_without_loose_ends() {
    let mut p = Project::new();
    let (from, ids) = family(&mut p);
    let to = add_comp(&mut p);
    add(&mut p, to, null("Here"));
    let clip = copy_layers(from, p.comp(from).expect("comp"), &set(&[ids[0], ids[2]]));
    assert_eq!(clip.names().collect::<Vec<_>>(), ["Child", "Matte 9"]);
    let (commands, new) = paste_layers(&p, to, &clip, 1).expect("paste");
    run(&mut p, commands);
    assert_eq!(names(&p, to), ["Here", "Child", "Matte 9"]);
    let (_, l) = layer(&p, to, "Child");
    assert_eq!(l.parent, None, "the parent stayed behind");
    assert_eq!(l.track_matte.map(|m| m.layer), Some(new[1]));
    assert_eq!(points_to(l), [None, None]);
}

#[test]
fn layers_that_were_cut_can_come_back() {
    let mut p = Project::new();
    let (comp, ids) = family(&mut p);
    let clip = copy_layers(comp, p.comp(comp).expect("comp"), &set(&[ids[1], ids[3]]));
    let gone = [ids[1], ids[3]].map(|layer| Command::RemoveLayer {
        at: LayerRef { comp, layer },
    });
    run(&mut p, gone.to_vec());
    let (commands, _) = paste_layers(&p, comp, &clip, 0).expect("paste");
    run(&mut p, commands);
    assert_eq!(names(&p, comp), ["Parent", "Other", "Child", "Matte 9"]);
}

#[test]
fn a_composition_cannot_be_pasted_into_itself() {
    let mut p = Project::new();
    let (inner, outer) = (add_comp(&mut p), add_comp(&mut p));
    let kind = LayerKind::Comp { item: inner };
    let l = add(&mut p, outer, Layer::new("in", kind, Time::ZERO, Time(S)));
    let clip: LayerClip = copy_layers(outer, p.comp(outer).expect("comp"), &set(&[l]));
    let (commands, _) = paste_layers(&p, inner, &clip, 0).expect("commands");
    let label = "paste".into();
    let before = p.clone();
    let r = Command::Batch { label, commands }.apply(&mut p);
    assert_eq!(r, Err(CmdError::Cycle));
    assert_eq!(p, before);
}

/// Layers "a" to "f" with `c` locked.
fn six(p: &mut Project) -> (Id, Vec<Id>) {
    let comp = add_comp(p);
    let ids: Vec<Id> = ["a", "b", "c", "d", "e", "f"]
        .map(|n| add(p, comp, null(n)))
        .to_vec();
    let at = LayerRef {
        comp,
        layer: ids[2],
    };
    let switch = Switch::Lock;
    run(
        p,
        vec![Command::SetSwitch {
            at,
            switch,
            on: true,
        }],
    );
    (comp, ids)
}

#[test]
fn layers_move_together_to_a_gap() {
    for (picked, gap, want) in [
        (&[3, 5][..], 0, "dfabce"),
        (&[0, 1], 6, "cdefab"),
        // To a place between them, and to where one already is.
        (&[0, 3], 2, "badcef"),
        (&[1], 1, "abcdef"),
        (&[1], 2, "abcdef"),
        (&[1], 3, "acbdef"),
        (&[3, 5], 6, "abcedf"),
        (&[4, 5], 6, "abcdef"),
        // The locked one stays.
        (&[2, 4], 0, "eabcdf"),
    ] {
        let mut p = Project::new();
        let (comp, ids) = six(&mut p);
        let picked: BTreeSet<Id> = picked.iter().map(|i| ids[*i]).collect();
        let c = p.comp(comp).expect("comp");
        let commands = reorder_layers(comp, c, &picked, gap);
        assert_eq!(commands.is_empty(), want == "abcdef", "gap {gap}");
        run(&mut p, commands);
        assert_eq!(names(&p, comp).concat(), want, "gap {gap}");
    }
}

#[test]
fn layers_step_up_and_down() {
    for (picked, down, want) in [
        (&[1][..], false, "bacdef"),
        (&[1], true, "acbdef"),
        // At the end they stay, without changing places.
        (&[0, 1, 4], false, "abcedf"),
        (&[4, 5, 0], true, "bacdef"),
        (&[2], true, "abcdef"),
    ] {
        let mut p = Project::new();
        let (comp, ids) = six(&mut p);
        let picked: BTreeSet<Id> = picked.iter().map(|i| ids[*i]).collect();
        let c = p.comp(comp).expect("comp");
        let commands = shift_layers(comp, c, &picked, down);
        run(&mut p, commands);
        assert_eq!(names(&p, comp).concat(), want, "{picked:?} down {down}");
    }
}

fn opacity() -> Vec<String> {
    path(&[props::TRANSFORM, props::OPACITY])
}

fn position() -> Vec<String> {
    path(&[props::TRANSFORM, props::POSITION])
}

#[test]
fn keyframes_land_at_the_current_time_with_their_distances() {
    let mut p = Project::new();
    let comp = add_comp(&mut p);
    let ids = ["a", "b", "c"].map(|n| add(&mut p, comp, null(n)));
    let at = |layer| LayerRef { comp, layer };
    let key = |t: i64, v: Value| Keyframe::linear(Time(t), v, 1);
    // Layers start at second 1: keys at 1 s and 3 s of the composition.
    run(
        &mut p,
        vec![
            Command::SetKey {
                at: at(ids[0]),
                path: opacity(),
                key: key(0, Value::Scalar(10.0)),
            },
            Command::SetKey {
                at: at(ids[0]),
                path: position(),
                key: key(2 * S, Value::Vec3([1.0, 2.0, 0.0])),
            },
            Command::SetSwitch {
                at: at(ids[2]),
                switch: Switch::Lock,
                on: true,
            },
        ],
    );
    let c = p.comp(comp).expect("comp");
    let clip = copy_keys(
        c,
        [
            (ids[0], opacity(), Time(0)),
            (ids[0], position(), Time(2 * S)),
            (ids[0], opacity(), Time(77)),
        ],
    );
    assert_eq!(clip.len(), 2, "there is no key at 77");
    let (commands, places) = paste_keys(comp, c, &clip, &ids[1..], Time(2 * S));
    assert_eq!(
        places,
        [
            (ids[1], opacity(), Time(S)),
            (ids[1], position(), Time(3 * S))
        ],
        "the locked layer is passed over"
    );
    run(&mut p, commands);
    let (_, b) = layer(&p, comp, "b");
    let prop = b.props.get(&opacity()).expect("opacity");
    assert_eq!(prop.keys[0].value, Value::Scalar(10.0));
    // Nothing selected: back to where they are from.
    let c = p.comp(comp).expect("comp");
    let (_, places) = paste_keys(comp, c, &clip, &[], Time(4 * S));
    assert!(places.iter().all(|k| k.0 == ids[0]));
}
