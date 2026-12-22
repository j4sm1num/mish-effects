// SPDX-License-Identifier: GPL-3.0-only
//! Precomposing layers and replacing what they show, through real commands. That the
//! picture stays the same is checked in `mish-render`.

use mish_anim::nesting::{
    Precompose, Precomposed, can_show, has_source, precompose, replace_source,
};
use mish_anim::{source_seconds, transform, world_matrix};
use mish_core::layer::{LayerKind, MatteMode, Switch, TrackMatte, props};
use mish_core::project::{CompSettings, Footage, FootageMeta};
use mish_core::property::path;
use mish_core::{
    CmdError, Command, Comp, FrameRate, Id, Keyframe, Layer, LayerRef, Project, Time, Value,
};
use std::collections::BTreeSet;

const S: i64 = mish_core::time::FLICKS_PER_SECOND;

struct World {
    p: Project,
    comp: Id,
}

impl World {
    fn new() -> World {
        let mut p = Project::new();
        let comp = p.peek_id();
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
        let name = "Main".into();
        Command::AddComp {
            id: comp,
            name,
            parent: None,
            settings,
        }
        .apply(&mut p)
        .expect("comp");
        World { p, comp }
    }

    fn run(&mut self, c: Command) {
        c.apply(&mut self.p).expect("applies");
    }

    fn at(&self, layer: Id) -> LayerRef {
        LayerRef {
            comp: self.comp,
            layer,
        }
    }

    /// Below all others.
    fn add(&mut self, name: &str, kind: LayerKind, x: f64) -> Id {
        let id = self.p.peek_id();
        let mut l = Layer::new(name, kind, Time::ZERO, Time(4 * S));
        let position = path(&[props::TRANSFORM, props::POSITION]);
        l.props.get_mut(&position).expect("position").value = Value::Vec3([x, 20.0, 0.0]);
        let index = self.main().order.len();
        self.run(Command::AddLayer {
            comp: self.comp,
            id,
            index,
            layer: Box::new(l),
        });
        id
    }

    fn solid(&mut self, name: &str, x: f64) -> Id {
        let kind = LayerKind::Solid {
            color: [1.0; 4],
            width: 100,
            height: 50,
        };
        self.add(name, kind, x)
    }

    fn footage(&mut self, name: &str, seconds: f64, has_audio: bool) -> Id {
        let id = self.p.peek_id();
        let mut footage = Footage::file(format!("/{name}"));
        footage.meta = Some(FootageMeta {
            width: 320,
            height: 240,
            frames: 60,
            frame_rate: FrameRate::FPS_24,
            duration: Time((seconds * S as f64) as i64),
            has_video: true,
            has_audio,
            still: seconds == 0.0,
        });
        self.run(Command::AddFootage {
            id,
            name: name.into(),
            parent: None,
            footage,
        });
        id
    }

    fn main(&self) -> &Comp {
        self.p.comp(self.comp).expect("comp")
    }

    fn precompose(&mut self, layers: &[Id], how: Precompose) -> Precomposed {
        let layers: BTreeSet<Id> = layers.iter().copied().collect();
        let made = precompose(&self.p, self.comp, &layers, "Pre", how, Time(S)).expect("made");
        self.run(Command::Batch {
            label: "cmd-precompose".into(),
            commands: made.commands.clone(),
        });
        made
    }
}

fn names(c: &Comp) -> Vec<&str> {
    c.layers_in_order().map(|(_, l)| l.name.as_str()).collect()
}

fn named<'a>(c: &'a Comp, name: &str) -> (Id, &'a Layer) {
    let mut all = c.layers_in_order();
    all.find(|(_, l)| l.name == name).expect("a layer")
}

#[test]
fn layers_go_together_and_keep_what_connects_them() {
    let mut w = World::new();
    let ids = ["top", "a", "between", "b", "low"].map(|n| w.solid(n, 100.0));
    let [_, a, _, b, _] = ids;
    w.run(Command::SetParent {
        at: w.at(a),
        parent: Some(b),
    });
    let made = w.precompose(&[a, b], Precompose::Layers);
    assert_eq!(names(w.main()), ["top", "Pre", "between", "low"]);
    let inner = w.p.comp(made.comp).expect("new");
    assert_eq!(names(inner), ["a", "b"]);
    assert_eq!(inner.settings, w.main().settings);
    let (b, _) = named(inner, "b");
    assert_eq!(named(inner, "a").1.parent, Some(b));
    // The layer covers the frame exactly.
    let place = world_matrix(w.main(), made.layer, Time(S));
    assert_eq!(place, transform::IDENTITY);
    assert_eq!(w.main().layers[&made.layer].out_point, Time(4 * S));
}

#[test]
fn families_and_mattes_on_two_sides_stay_in_place() {
    let mut w = World::new();
    let [child, boss, matte, pic, user] =
        ["child", "boss", "matte", "pic", "user"].map(|n| w.solid(n, 100.0));
    let rotation = path(&[props::TRANSFORM, props::ROTATION_Z]);
    for (time, v) in [(0, 0.0), (2 * S, 90.0)] {
        w.run(Command::SetKey {
            at: w.at(boss),
            path: rotation.clone(),
            key: Keyframe::linear(Time(time), Value::Scalar(v), 1),
        });
    }
    for (id, parent) in [(child, boss), (matte, boss), (pic, boss)] {
        w.run(Command::SetParent {
            at: w.at(id),
            parent: Some(parent),
        });
    }
    let mode = MatteMode::LumaInverted;
    for id in [pic, user] {
        w.run(Command::SetTrackMatte {
            at: w.at(id),
            matte: Some(TrackMatte { layer: matte, mode }),
        });
    }
    let before = [child, pic, matte].map(|id| world_matrix(w.main(), id, Time(S)));
    // The parent goes, its child stays; the picture goes, its matte and parent do not.
    let made = w.precompose(&[pic, boss], Precompose::Layers);
    let main = w.main();
    assert_eq!(names(main), ["child", "Pre", "matte", "user"]);
    assert_eq!(main.layers[&child].parent, None);
    assert_eq!(
        main.layers[&user].track_matte,
        Some(TrackMatte { layer: matte, mode })
    );
    assert!(main.layers[&matte].switches.visible, "as it was");
    let inner = w.p.comp(made.comp).expect("new");
    assert_eq!(names(inner), ["boss", "matte", "pic"]);
    let (copy, l) = named(inner, "matte");
    assert!(!l.switches.visible, "only a matte here");
    let (pic, l) = named(inner, "pic");
    assert_eq!(l.track_matte, Some(TrackMatte { layer: copy, mode }));
    assert!(l.parent.is_some());
    let after = [
        world_matrix(main, child, Time(S)),
        world_matrix(inner, pic, Time(S)),
        world_matrix(inner, copy, Time(S)),
    ];
    for (a, b) in after.iter().flatten().zip(before.iter().flatten()) {
        assert!(a.iter().zip(b).all(|(x, y)| (x - y).abs() < 1e-9));
    }
}

#[test]
fn a_hidden_matte_is_still_a_matte_in_its_own_composition() {
    let mut w = World::new();
    let [matte, pic, locked] = ["matte", "pic", "locked"].map(|n| w.solid(n, 100.0));
    let mode = MatteMode::Alpha;
    for id in [pic, locked] {
        w.run(Command::SetTrackMatte {
            at: w.at(id),
            matte: Some(TrackMatte { layer: matte, mode }),
        });
    }
    for (id, switch, on) in [
        (matte, Switch::Visible, false),
        (locked, Switch::Lock, true),
    ] {
        w.run(Command::SetSwitch {
            at: w.at(id),
            switch,
            on,
        });
    }
    let made = w.precompose(&[matte, locked], Precompose::Layers);
    let main = w.main();
    assert_eq!(
        names(main),
        ["Pre", "pic", "locked"],
        "the locked one stays"
    );
    let layer = made.layer;
    assert_eq!(
        main.layers[&pic].track_matte,
        Some(TrackMatte { layer, mode })
    );
    assert!(!main.layers[&layer].switches.visible);
    let inner = w.p.comp(made.comp).expect("new");
    assert!(named(inner, "matte").1.switches.visible);
}

#[test]
fn a_source_goes_alone_and_the_layer_keeps_its_settings() {
    let mut w = World::new();
    let clip = w.footage("clip.mov", 2.51, true);
    let l = w.add("Shot", LayerKind::Footage { item: clip }, 77.0);
    w.run(Command::InsertProperty {
        at: w.at(l),
        path: path(&[props::AUDIO, props::AUDIO_LEVELS]),
        prop: mish_core::Property::new(Value::Vec2([-6.0, -6.0])),
    });
    let before = w.main().layers[&l].clone();
    let made = w.precompose(&[l], Precompose::Source);
    assert_eq!(made.layer, l);
    let after = &w.main().layers[&l];
    assert_eq!(after.kind, LayerKind::Comp { item: made.comp });
    assert_eq!((&after.name, &after.props), (&before.name, &before.props));
    let inner = w.p.comp(made.comp).expect("new");
    let s = &inner.settings;
    assert_eq!((s.width, s.height), (320, 240));
    // 62.75 frames: all of the source is there.
    assert_eq!(s.frame_rate.time_to_frame(s.duration), 63);
    let (id, source) = named(inner, "clip.mov");
    assert_eq!(world_matrix(inner, id, Time::ZERO), transform::IDENTITY);
    assert!(source.props.0.contains_key(props::AUDIO));
    // Several layers have no one source.
    let null = w.add("n", LayerKind::Null, 0.0);
    assert!(!has_source(&w.p, &w.main().layers[&null]));
    let one = [null].into();
    let r = precompose(&w.p, w.comp, &one, "x", Precompose::Source, Time::ZERO);
    assert!(matches!(r, Err(CmdError::Invalid(_))));
}

/// A solid pulled out to the left begins before its own time zero, where a composition has
/// nothing to show.
#[test]
fn a_solid_is_there_for_all_of_its_layer() {
    let mut w = World::new();
    let l = w.solid("s", 10.0);
    let opacity = path(&[props::TRANSFORM, props::OPACITY]);
    w.run(Command::SetTiming {
        at: w.at(l),
        in_point: Time(S),
        out_point: Time(4 * S),
        start_time: Time(3 * S),
        stretch: mish_core::layer::Stretch::NORMAL,
    });
    for (time, v) in [(-S, 0.0), (S / 2, 100.0)] {
        w.run(Command::SetKey {
            at: w.at(l),
            path: opacity.clone(),
            key: Keyframe::linear(Time(time), Value::Scalar(v), 1),
        });
    }
    let shown = |w: &World, t: i64| {
        let l = &w.main().layers[&l];
        mish_anim::transform_at(l, mish_anim::layer_time(l, Time(t))).opacity
    };
    let times = [S, 2 * S, 5 * S / 2, 3 * S, 4 * S];
    let before = times.map(|t| shown(&w, t));
    let made = w.precompose(&[l], Precompose::Source);
    assert_eq!(times.map(|t| shown(&w, t)), before);
    let l = &w.main().layers[&l];
    let long = w.p.comp(made.comp).expect("new").settings.duration;
    let seconds = |t: Time| source_seconds(l, t);
    assert!(seconds(l.in_point) >= 0.0);
    assert!(seconds(l.out_point) <= long.as_seconds_f64());
}

#[test]
fn layers_show_something_else() {
    let mut w = World::new();
    let (a, b) = (
        w.footage("a.mov", 1.0, false),
        w.footage("b.mov", 2.0, true),
    );
    let same = w.add("a.mov", LayerKind::Footage { item: a }, 5.0);
    let own = w.add("Mine", LayerKind::Footage { item: a }, 5.0);
    let null = w.add("n", LayerKind::Null, 0.0);
    let all: BTreeSet<Id> = [same, own, null].into();
    for c in replace_source(&w.p, w.comp, &all, b) {
        w.run(c);
    }
    let main = w.main();
    assert_eq!(names(main), ["b.mov", "Mine", "n"]);
    for id in [same, own] {
        let l = &main.layers[&id];
        assert_eq!(l.kind, LayerKind::Footage { item: b });
        assert!(l.props.0.contains_key(props::AUDIO), "it has sound now");
    }
    assert_eq!(main.layers[&null].kind, LayerKind::Null);
    assert!(replace_source(&w.p, w.comp, &all, b).is_empty(), "again");
    // A composition cannot show itself, directly or not.
    let made = w.precompose(&[own], Precompose::Layers);
    assert!(can_show(&w.p, w.comp, made.comp));
    assert!(!can_show(&w.p, made.comp, w.comp) && !can_show(&w.p, w.comp, w.comp));
    assert!(replace_source(&w.p, made.comp, &all, w.comp).is_empty());
}
