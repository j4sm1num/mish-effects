// SPDX-License-Identifier: GPL-3.0-only
//! The `.mish` format: round trips, migration, bad input, journal, collect.

use mish_core::testgen::{Rng, command};
use mish_core::{Doc, Project, Value};
use mish_project::journal::{Journal, journal_path, recover};
use mish_project::{LoadError, from_bytes, load, save, to_bytes};
use proptest::prelude::*;
use std::path::{Path, PathBuf};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mish-format-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

fn example(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../examples")
        .join(name)
}

fn random_project(seed: u64, n: usize) -> Project {
    let mut rng = Rng::new(seed);
    let mut p = Project::new();
    for _ in 0..n {
        let _ = command(&p, &mut rng).apply(&mut p);
    }
    p
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 48, failure_persistence: None, ..ProptestConfig::default() })]

    /// Save and load lose nothing, and saving again gives the same bytes.
    #[test]
    fn save_load_is_lossless(seed in any::<u64>(), n in 0usize..600) {
        let p = random_project(seed, n);
        let base = std::env::temp_dir().join("mish-base");
        let bytes = to_bytes(&p, &base).expect("encode");
        let back = from_bytes(&bytes, &base).expect("decode");
        prop_assert!(back == p, "project changed in a round trip");
        prop_assert!(to_bytes(&back, &base).expect("encode") == bytes, "bytes changed in a round trip");
    }
}

#[test]
fn example_project_loads_and_is_stable() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/hello.mish");
    let p = load(&path).expect("example loads");
    let (_, item, comp) = p.find_comp("Main").expect("Main exists");
    assert_eq!(item.name, "Main");
    assert_eq!((comp.settings.width, comp.settings.height), (1920, 1080));
    assert_eq!(comp.settings.duration_frames(), 300);
    let original = std::fs::read(&path).expect("read");
    assert_eq!(
        to_bytes(&p, &mish_project::base_dir(&path)).expect("encode"),
        original,
        "example is not in canonical form"
    );
}

#[test]
fn schema_0_is_migrated() {
    let v0 = r#"{"schema":0,"comps":[{"id":"main","name":"Main","width":640,"height":360,
        "frame_rate":[30000,1001],"duration_frames":300,"background":[0.054902,0.164706,0.168627]}]}"#;
    let p = from_bytes(v0.as_bytes(), Path::new("/")).expect("v0 loads");
    let (_, _, c) = p.find_comp("Main").expect("Main exists");
    assert_eq!(c.settings.duration_frames(), 300);
    assert_eq!(c.settings.background, [0.054902, 0.164706, 0.168627]);
}

#[test]
fn newer_schema_is_refused_clearly() {
    let e = from_bytes(br#"{"schema":99,"project":{}}"#, Path::new("/")).expect_err("newer schema");
    assert!(matches!(e, LoadError::NewerSchema { found: 99 }), "{e}");
}

#[test]
fn bad_inputs_are_errors_not_panics() {
    let cases: &[&[u8]] = &[
        b"",
        b"null",
        b"{",
        b"\xff\xfe",
        br#"{"schema":"1"}"#,
        br#"{"schema":1}"#,
        br#"{"schema":1,"project":{"next_id":1,"settings":{"bit_depth":"eight","working_space":null,"linear_blending":false},"items":{"5":{"name":"x","parent":9,"kind":{"type":"folder"}}}}}"#,
        br#"{"schema":1,"project":{"next_id":1,"settings":{"bit_depth":"eight","working_space":null,"linear_blending":false},"items":{"5":{"name":"x","parent":null,"kind":{"type":"folder"}}}}}"#,
        br#"{"schema":1,"project":{},"extra":1}"#,
    ];
    for c in cases {
        assert!(
            from_bytes(c, Path::new("/")).is_err(),
            "accepted {:?}",
            String::from_utf8_lossy(c)
        );
    }
}

#[test]
fn atomic_save_leaves_no_temp_file() {
    let dir = scratch("atomic");
    let file = dir.join("a.mish");
    let p = random_project(1, 300);
    save(&p, &file).expect("save");
    save(&p, &file).expect("save over");
    assert_eq!(load(&file).expect("load"), p);
    assert!(!mish_project::temp_path(&file).exists());
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn journal_replays_after_a_crash() {
    let dir = scratch("journal");
    let file = dir.join("j.mish");
    let mut rng = Rng::new(11);
    let mut doc = Doc::new(random_project(5, 200));
    let saved = save(doc.project(), &file).expect("save");
    let jpath = journal_path(&file);
    let mut journal = Journal::create(&jpath, Some(&saved)).expect("journal");
    for i in 0..400 {
        if i % 17 == 0 {
            doc.undo();
        } else {
            let cmd = command(doc.project(), &mut rng);
            let _ = doc.apply(cmd);
        }
        journal.append(&doc.take_events()).expect("append");
    }
    // A crash in the middle of a write leaves a torn line at the end.
    drop(journal);
    let mut f = std::fs::OpenOptions::new()
        .append(true)
        .open(&jpath)
        .expect("open");
    std::io::Write::write_all(&mut f, br#"{"ev":"apply","cmd":{"op":"rena"#).expect("tear");
    drop(f);

    let rec = recover(&file, &jpath)
        .expect("recover")
        .expect("journal applies");
    assert_eq!(rec.skipped, 0);
    assert_eq!(rec.doc.project(), doc.project());
    // Undo works across the recovered history.
    let mut a = rec.doc;
    let mut b = doc;
    while b.undo() {
        assert!(a.undo());
        assert_eq!(a.project(), b.project());
    }

    // After a later save the journal is stale and is not replayed.
    save(&random_project(6, 50), &file).expect("save");
    assert!(recover(&file, &jpath).expect("recover").is_none());
    let _ = std::fs::remove_dir_all(dir);
}

/// The files of effects are stored like footage, animated ones too, and collected with it.
#[test]
fn files_of_effects_move_with_the_project() {
    use mish_core::effect::{Effect, FILE};
    use mish_core::layer::LayerKind;
    use mish_core::project::{CompSettings, MotionBlur};
    use mish_core::property::{Keyframe, PropGroup, Property};
    use mish_core::{Command, FrameRate, Layer, LayerRef, Time, Value};
    let dir = scratch("effect-files");
    let looks = dir.join("looks");
    std::fs::create_dir_all(&looks).expect("a folder");
    let path = |name: &str| looks.join(name).to_string_lossy().into_owned();
    std::fs::write(path("a.cube"), b"one").expect("write");
    std::fs::write(path("b.cube"), b"three").expect("write");
    let mut p = Project::new();
    let (comp, end) = (p.peek_id(), Time::from_seconds(1));
    let settings = CompSettings {
        width: 64,
        height: 64,
        pixel_aspect: [1, 1],
        frame_rate: FrameRate::FPS_25,
        duration: end,
        start_time: Time::ZERO,
        background: [0.0; 3],
        motion_blur: MotionBlur::default(),
    };
    let add = Command::AddComp {
        id: comp,
        name: "c".into(),
        parent: None,
        settings,
    };
    add.apply(&mut p).expect("a composition");
    let mut animated = Property::new(Value::Text(path("a.cube")));
    for (t, name) in [(0, "a.cube"), (9, "b.cube")] {
        animated.set_key(Keyframe::linear(Time(t), Value::Text(path(name)), 1));
    }
    let still = |name: &str| Property::new(Value::Text(path(name)));
    // The last one is missing, and one has none.
    let none = Property::new(Value::Text(String::new()));
    for own in [still("a.cube"), animated, still("gone.cube"), none] {
        let layer = p.peek_id();
        let add = Command::AddLayer {
            comp,
            id: layer,
            index: 0,
            layer: Box::new(Layer::new("l", LayerKind::Null, Time::ZERO, end)),
        };
        add.apply(&mut p).expect("a layer");
        let mut props = PropGroup::default();
        props.insert(&[FILE.to_owned()], own);
        let add = Command::AddEffect {
            at: LayerRef { comp, layer },
            index: 0,
            effect: Effect::new(p.peek_id(), "lut"),
            props,
        };
        add.apply(&mut p).expect("an effect");
    }
    let file = dir.join("p.mish");
    save(&p, &file).expect("save");
    let text = std::fs::read_to_string(&file).expect("read");
    assert!(text.contains("\"looks/b.cube\""), "{text}");
    assert_eq!(load(&file).expect("load"), p);

    let report = mish_project::collect::collect(&p, "show", &dir.join("out")).expect("collect");
    assert_eq!((report.files_copied, report.bytes_copied), (2, 8));
    assert_eq!(report.missing, [path("gone.cube")]);
    std::fs::remove_dir_all(&looks).expect("mine");
    let text = std::fs::read_to_string(&report.project_file).expect("read");
    for stored in ["effects/1/a.cube", "effects/2/b.cube", "looks/gone.cube"] {
        assert!(text.contains(stored), "{stored} in {text}");
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn collect_copies_media_and_rewrites_paths() {
    use mish_core::Command;
    use mish_core::project::Footage;
    let dir = scratch("collect");
    let media = dir.join("src");
    std::fs::create_dir_all(&media).expect("media dir");
    std::fs::write(media.join("clip.mov"), b"movie").expect("write");
    for i in 1..=3 {
        std::fs::write(media.join(format!("shot_{i:04}.exr")), b"frame").expect("write");
    }
    std::fs::write(media.join("other.exr"), b"x").expect("write");
    let mut p = Project::new();
    let clip = Footage::file(media.join("clip.mov").to_string_lossy());
    let mut seq = Footage::file(media.join("shot_0001.exr").to_string_lossy());
    seq.sequence = Some([1, 3]);
    let gone = Footage::file(media.join("gone.mov").to_string_lossy());
    for (i, f) in [clip, seq, gone].into_iter().enumerate() {
        Command::AddFootage {
            id: p.peek_id(),
            name: format!("f{i}"),
            parent: None,
            footage: f,
        }
        .apply(&mut p)
        .expect("add");
    }
    let report = mish_project::collect::collect(&p, "show", &dir.join("out")).expect("collect");
    assert_eq!(report.files_copied, 4);
    assert_eq!(report.missing.len(), 1);
    let collected = load(&report.project_file).expect("load collected");
    let text = std::fs::read_to_string(&report.project_file).expect("read");
    assert!(
        text.contains("\"media/1/clip.mov\""),
        "paths are not relative:\n{text}"
    );
    for (_, item) in collected.items.iter() {
        if let mish_core::ItemKind::Footage(f) = &item.kind
            && !f.path.ends_with("gone.mov")
        {
            assert!(Path::new(&f.path).is_file(), "{} missing", f.path);
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn collecting_takes_proxies_and_spares_its_own_files() {
    use mish_core::project::Footage;
    let dir = scratch("collect-again");
    let (big, small) = (dir.join("big.mov"), dir.join("small.mov"));
    std::fs::write(&big, b"original").expect("write");
    std::fs::write(&small, b"proxy").expect("write");
    let mut p = Project::new();
    let mut footage = Footage::file(big.to_string_lossy());
    footage.proxy = Some(small.to_string_lossy().into_owned());
    footage.use_proxy = true;
    let add = mish_core::Command::AddFootage {
        id: p.peek_id(),
        name: "f".into(),
        parent: None,
        footage,
    };
    add.apply(&mut p).expect("add");
    let out = dir.join("out");
    let report = mish_project::collect::collect(&p, "show", &out).expect("collect");
    assert_eq!((report.files_copied, report.missing.len()), (2, 0));
    // What was collected, collected once more into the same folder.
    let again = load(&report.project_file).expect("load");
    let report = mish_project::collect::collect(&again, "show", &out).expect("collect");
    assert_eq!(report.files_copied, 0);
    let p = load(&report.project_file).expect("load");
    let Some(mish_core::ItemKind::Footage(f)) = p.items.values().next().map(|i| &i.kind) else {
        panic!("footage");
    };
    assert_eq!(std::fs::read(&f.path).expect("file"), b"original");
    let proxy = f.proxy.as_ref().expect("proxy");
    assert!(Path::new(proxy).starts_with(&out), "{proxy}");
    assert_eq!(std::fs::read(proxy).expect("file"), b"proxy");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn every_example_is_valid_and_canonical() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let mut n = 0;
    for entry in std::fs::read_dir(&dir).expect("examples dir") {
        let path = entry.expect("entry").path();
        if path.extension().is_some_and(|e| e == "mish") {
            let p = load(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            let original = std::fs::read(&path).expect("read");
            let again = to_bytes(&p, &mish_project::base_dir(&path)).expect("encode");
            assert!(
                again == original,
                "{} is not in canonical form",
                path.display()
            );
            n += 1;
        }
    }
    assert!(n >= 2, "examples missing");
}

#[test]
fn schema_1_is_read_with_defaults() {
    let bytes = include_bytes!("fixtures/schema1.mish");
    let p = from_bytes(bytes, Path::new("/")).expect("schema 1 loads");
    let (_, _, c) = p.find_comp("Main").expect("Main exists");
    assert_eq!(c.layers.len(), 6);
    assert!(!c.settings.motion_blur.enabled);
    assert!(c.layers.values().all(|l| l.blend_mode == mish_core::layer::BlendMode::Normal && l.track_matte.is_none()));
    let again = to_bytes(&p, Path::new("/")).expect("encode");
    assert!(String::from_utf8_lossy(&again).starts_with("{\n  \"schema\": 15,"));
}

#[test]
fn schema_2_footage_gets_the_new_fields() {
    let bytes = include_bytes!("fixtures/schema2_footage.mish");
    // A project folder is always absolute; `/proj` is not on Windows (no drive), and a
    // footage path under a non-absolute folder is stored as it is, not made relative.
    let base = if cfg!(windows) {
        Path::new(r"C:\proj")
    } else {
        Path::new("/proj")
    };
    let p = from_bytes(bytes, base).expect("schema 2 loads");
    let Some(mish_core::ItemKind::Footage(f)) = p.items.values().next().map(|i| &i.kind) else {
        panic!("footage item");
    };
    // Compared as paths: on Windows the separator is `\`.
    assert_eq!(Path::new(&f.path), base.join("media").join("plate.mov"));
    assert!(!f.use_proxy);
    assert_eq!(f.fields, mish_core::project::FieldMode::Off);
    assert!(f.meta.is_none());
    let again = to_bytes(&p, base).expect("encode");
    let text = String::from_utf8_lossy(&again);
    assert!(text.starts_with("{\n  \"schema\": 15,"));
    assert!(text.contains("\"path\": \"media/plate.mov\""), "{text}");
}

#[test]
fn schema_3_has_no_guides_and_schema_4_keeps_them() {
    let text = include_str!("../../../examples/hello.mish").replacen(
        "\"schema\": 5,",
        "\"schema\": 3,",
        1,
    );
    let p = from_bytes(text.as_bytes(), Path::new("/")).expect("schema 3 loads");
    let (id, _, c) = p.find_comp("Main").expect("Main exists");
    assert!(c.guides.is_empty());
    let mut doc = Doc::new(p);
    let guides = vec![
        mish_core::project::Guide {
            vertical: true,
            position: 960.0,
        },
        mish_core::project::Guide {
            vertical: false,
            position: 540.5,
        },
    ];
    doc.apply(mish_core::Command::SetGuides {
        comp: id,
        guides: guides.clone(),
    })
    .expect("guides");
    let bytes = to_bytes(doc.project(), Path::new("/")).expect("encode");
    let back = from_bytes(&bytes, Path::new("/")).expect("loads again");
    let c = back.comp(id).expect("comp");
    assert_eq!(c.guides.iter().copied().collect::<Vec<_>>(), guides);
    // Guides are part of the undo history like any change.
    doc.undo();
    assert!(doc.project().comp(id).expect("comp").guides.is_empty());
    let bad = mish_core::Command::SetGuides {
        comp: id,
        guides: vec![mish_core::project::Guide {
            vertical: true,
            position: f64::NAN,
        }],
    };
    assert!(doc.apply(bad).is_err());
}

#[test]
fn older_schemas_are_read_and_newer_ones_refused() {
    // The shapes example has everything schema 5 knows.
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/shapes.mish");
    let text = std::fs::read_to_string(&path).expect("read");
    let base = mish_project::base_dir(&path);
    for schema in [5, 6, 7, 8, 9, 10, 11, 12, 13, 14] {
        let old = text.replacen("\"schema\": 15", &format!("\"schema\": {schema}"), 1);
        assert_ne!(old, text);
        let p = from_bytes(old.as_bytes(), &base).expect("an older one loads");
        assert_eq!(p, load(&path).expect("today's loads"));
    }
    let newer = text.replacen("\"schema\": 15", "\"schema\": 16", 1);
    assert!(matches!(
        from_bytes(newer.as_bytes(), &base),
        Err(LoadError::NewerSchema { found: 16 })
    ));
}

#[test]
fn schema_4_has_no_masks_and_schema_5_keeps_them() {
    use mish_core::drawing::{Mask, PaintKind, Shape, ShapeKind};
    use mish_core::layer::{Layer, LayerKind, props};
    use mish_core::value::BezierPath;
    use mish_core::{Command, Id, LayerRef, PropGroup, Time};
    let now = include_str!("../../../examples/layers.mish");
    let old = now.replacen("\"schema\": 5,", "\"schema\": 4,", 1);
    let p = from_bytes(old.as_bytes(), Path::new("/")).expect("schema 4 loads");
    // A project without masks and shapes is written as before.
    assert_eq!(
        to_bytes(&p, Path::new("/")).expect("encode"),
        now.as_bytes()
    );

    let comp = p.comps().next().expect("comp").0;
    let mut doc = Doc::new(p);
    let layer = doc.project().peek_id();
    let shape = Layer::new("Shape", LayerKind::Shape, Time::ZERO, Time(1000));
    let at = LayerRef { comp, layer };
    let (mask, group) = (Id(layer.0 + 1), Id(layer.0 + 2));
    let fill = ShapeKind::Fill {
        paint: PaintKind::Radial,
        rule: Default::default(),
    };
    let fill = Shape::new(Id(layer.0 + 3), "Fill", fill);
    let all = Shape::new(
        group,
        "Group",
        ShapeKind::Group {
            items: [fill.clone()].into_iter().collect(),
        },
    );
    let mut own = PropGroup::default();
    for s in all.walk() {
        let node = mish_core::property::PropNode::Group(s.kind.props());
        own.0.insert(s.id.0.to_string(), node);
    }
    let triangle = BezierPath {
        vertices: vec![[0.0, 0.5], [10.0, 0.0], [5.0, 8.25]],
        in_tangents: vec![[0.0; 2]; 3],
        out_tangents: vec![[0.0; 2]; 3],
        closed: true,
        feather: Vec::new(),
    };
    for c in [
        Command::AddLayer {
            comp,
            id: layer,
            index: 0,
            layer: Box::new(shape),
        },
        Command::AddMask {
            at,
            index: 0,
            mask: Mask::new(mask, "Mask"),
            props: Mask::props(triangle),
        },
        Command::AddShape {
            at,
            parent: None,
            index: 0,
            shape: all,
            props: own,
        },
    ] {
        doc.apply(c).expect("applies");
    }
    let bytes = to_bytes(doc.project(), Path::new("/")).expect("encode");
    let back = from_bytes(&bytes, Path::new("/")).expect("loads again");
    assert_eq!(back, *doc.project());
    assert_eq!(to_bytes(&back, Path::new("/")).expect("encode"), bytes);
    let l = &back.comp(comp).expect("comp").layers[&layer];
    assert_eq!((l.masks.len(), l.shapes.len()), (1, 1));
    // A file whose masks have properties of nobody is refused, not half read.
    let text = String::from_utf8(bytes).expect("text");
    let (id, other) = (format!("\"{}\": {{", mask.0), "\"777\": {");
    assert!(text.contains(&id));
    let broken = text.replacen(&id, other, 1);
    assert!(from_bytes(broken.as_bytes(), Path::new("/")).is_err());
    assert!(l.props.get(&Mask::prop(mask, props::PATH)).is_some());
}

#[test]
fn collecting_takes_every_frame_wherever_its_number_is() {
    use mish_core::project::{Footage, ItemKind};
    let dir = scratch("collect-frames");
    for n in 1..=5 {
        std::fs::write(dir.join(format!("shot_{n:03}_v.png")), b"frame").expect("write");
    }
    std::fs::write(dir.join("shot_7_v.png"), b"another").expect("write");
    let mut p = Project::new();
    let mut footage = Footage::file(dir.join("shot_002_v.png").to_string_lossy());
    footage.sequence = Some([2, 4]);
    let add = mish_core::Command::AddFootage {
        id: p.peek_id(),
        name: "f".into(),
        parent: None,
        footage,
    };
    add.apply(&mut p).expect("add");
    let mut go = |_, _| true;
    let first = mish_project::collect::collect_new(&p, "show", &dir, &mut go).expect("collect");
    assert_eq!((first.files_copied, first.missing.len()), (3, 0));
    // The name is taken now.
    let next = mish_project::collect::collect_new(&p, "show", &dir, &mut go).expect("collect");
    assert_eq!(next.project_file, dir.join("show 2").join("show.mish"));
    assert!(first.project_file.is_file());
    let copy = load(&next.project_file).expect("load");
    let Some(ItemKind::Footage(f)) = copy.items.values().next().map(|i| &i.kind) else {
        panic!("footage");
    };
    for n in 2..=4 {
        let file = mish_core::frames::sequence_frame_path(Path::new(&f.path), n);
        assert!(file.expect("name").is_file(), "{n}");
    }
    // Stopped: what was there stays, what was begun goes.
    let mut stop = |_, _| false;
    assert!(mish_project::collect::collect_new(&p, "show", &dir, &mut stop).is_err());
    assert!(!dir.join("show 3").exists());
    assert!(dir.join("show 2").exists());
    let _ = std::fs::remove_dir_all(dir);
}

/// What may be made can be saved and opened again, however deep it is.
#[test]
fn the_deepest_project_opens_again() {
    use mish_core::drawing::{MAX_SHAPE_DEPTH, Shape, ShapeKind};
    use mish_core::property::{MAX_PROP_DEPTH, PropGroup, PropNode, Property};
    use mish_core::{Command, Id, Layer, LayerKind, LayerRef, Time};
    let base = Path::new("/");
    let mut doc = Doc::new(load(&example("layers.mish")).expect("an example"));
    let comp = doc.project().comps().next().expect("a composition").0;
    let first = doc.project().peek_id().0;
    let layer = Id(first);
    doc.apply(Command::AddLayer {
        comp,
        id: layer,
        index: 0,
        layer: Box::new(Layer::new("l", LayerKind::Shape, Time::ZERO, Time(1000))),
    })
    .expect("a layer");
    let at = LayerRef { comp, layer };
    let nested = |depth: usize| {
        let group = |items| ShapeKind::Group { items };
        let mut shape = Shape::new(Id(first + 1), "s", group(Default::default()));
        for n in 1..depth as u64 {
            let items = [shape].into_iter().collect();
            shape = Shape::new(Id(first + 1 + n), "s", group(items));
        }
        Command::AddShape {
            at,
            parent: None,
            index: 0,
            shape,
            props: Default::default(),
        }
    };
    let property = |depth: usize| Command::InsertProperty {
        at,
        path: vec!["deep".to_owned(); depth],
        prop: Property::new(mish_core::Value::Scalar(1.0)),
    };
    assert!(doc.apply(nested(MAX_SHAPE_DEPTH + 1)).is_err());
    assert!(doc.apply(property(MAX_PROP_DEPTH + 1)).is_err());
    // As a damaged journal could ask for.
    assert!(doc.apply(property(100_000)).is_err());
    // Groups with nothing in them are as deep.
    let mut hollow = Layer::new("h", LayerKind::Null, Time::ZERO, Time(1000));
    let mut group = PropGroup::default();
    for _ in 0..MAX_PROP_DEPTH {
        let mut outer = PropGroup::default();
        outer.0.insert("deep".into(), PropNode::Group(group));
        group = outer;
    }
    hollow.props.0.insert("deep".into(), PropNode::Group(group));
    assert_eq!(hollow.props.depth(), MAX_PROP_DEPTH + 1);
    let hollow = Command::AddLayer {
        comp,
        id: Id(first + 500),
        index: 0,
        layer: Box::new(hollow),
    };
    assert!(doc.apply(hollow).is_err());
    doc.apply(nested(MAX_SHAPE_DEPTH)).expect("deep shapes");
    doc.apply(property(MAX_PROP_DEPTH))
        .expect("a deep property");
    let bytes = to_bytes(doc.project(), base).expect("encode");
    assert!(from_bytes(&bytes, base).expect("opens again") == *doc.project());
}

#[test]
fn schema_9_keeps_effects_also_unknown_ones() {
    use mish_core::effect::Effect;
    use mish_core::property::Property;
    use mish_core::value::Value;
    use mish_core::{Command, Id, LayerRef, PropGroup};
    let now = include_str!("../../../examples/layers.mish");
    let p = from_bytes(now.as_bytes(), Path::new("/")).expect("loads");
    let mut comps = p.comps();
    let found = comps.find(|(_, _, c)| !c.layers.is_empty());
    let (comp, _, c) = found.expect("comp");
    let layer = *c.layers.keys().next().expect("layer");
    let at = LayerRef { comp, layer };
    let next = p.peek_id().0;
    drop(comps);
    let mut doc = Doc::new(p);
    for (i, kind) in ["tint", "org.example.from_the_future"].iter().enumerate() {
        let mut own = PropGroup::default();
        own.insert(&["amount".to_owned()], Property::new(Value::Scalar(12.5)));
        doc.apply(Command::AddEffect {
            at,
            index: i,
            effect: Effect::new(Id(next + i as u64), *kind),
            props: own,
        })
        .expect("applies");
    }
    assert_eq!(doc.project().peek_id(), Id(next + 2));
    let bytes = to_bytes(doc.project(), Path::new("/")).expect("encode");
    let back = from_bytes(&bytes, Path::new("/")).expect("loads again");
    assert_eq!(back, *doc.project());
    let l = &back.comp(comp).expect("comp").layers[&layer];
    assert_eq!(l.effects[1].kind, "org.example.from_the_future");
    let amount = l.props.get(&Effect::prop(l.effects[1].id, "amount"));
    assert_eq!(amount.map(|p| &p.value), Some(&Value::Scalar(12.5)));
    // Parameters of an effect that is not there.
    let text = String::from_utf8(bytes).expect("text");
    let own = format!("\"{next}\": {{");
    assert!(text.contains(&own));
    let broken = text.replacen(&own, "\"777\": {", 1);
    assert!(from_bytes(broken.as_bytes(), Path::new("/")).is_err());
    // Taking them away and undoing leaves no trace.
    let before = doc.project().clone();
    doc.apply(Command::RemoveEffect {
        at,
        effect: Id(next),
    })
    .expect("applies");
    let l = &doc.project().comp(comp).expect("comp").layers[&layer];
    assert!(l.props.get(&Effect::prop(Id(next), "amount")).is_none());
    doc.undo();
    assert_eq!(*doc.project(), before);
}

#[test]
fn schema_10_keeps_expressions() {
    use mish_core::property::{MAX_EXPRESSION, path};
    use mish_core::{Command, Expression, LayerRef};
    let now = include_str!("../../../examples/layers.mish");
    assert!(!now.contains("\"expression\""));
    let p = from_bytes(now.as_bytes(), Path::new("/")).expect("loads");
    let mut comps = p.comps();
    let found = comps.find(|(_, _, c)| !c.layers.is_empty());
    let (comp, _, c) = found.expect("comp");
    let layer = *c.layers.keys().next().expect("layer");
    drop(comps);
    let at = LayerRef { comp, layer };
    let opacity = path(&["transform", "opacity"]);
    let set = |expression| Command::SetExpression {
        at,
        path: opacity.clone(),
        expression,
    };
    let mut doc = Doc::new(p.clone());
    let mut own = Expression::new("wiggle(2, 30)\n// \u{44f}");
    doc.apply(set(Some(own.clone()))).expect("applies");
    own.enabled = false;
    doc.apply(set(Some(own.clone()))).expect("applies");
    let bytes = to_bytes(doc.project(), Path::new("/")).expect("encode");
    let back = from_bytes(&bytes, Path::new("/")).expect("loads again");
    assert_eq!(back, *doc.project());
    let l = &back.comp(comp).expect("comp").layers[&layer];
    let prop = l.props.get(&opacity).expect("opacity");
    assert_eq!(prop.expression.as_deref(), Some(&own));
    assert_eq!(prop.live_expression(), None);
    let long = Expression::new("x".repeat(MAX_EXPRESSION + 1));
    assert!(doc.apply(set(Some(long))).is_err());
    doc.undo();
    doc.undo();
    assert_eq!(*doc.project(), p);
}

#[test]
fn schema_12_keeps_the_letters_that_differ() {
    use mish_core::layer::{LayerKind, props};
    use mish_core::letters::Letters;
    let base = Path::new("/");
    let mut letters = Letters::default();
    letters.set(2..6, props::FONT_SIZE, Some(&Value::Scalar(40.0)));
    let kind = LayerKind::Text {
        text: "a Привет".into(),
        letters,
    };
    let text = serde_json::to_string(&kind).expect("encode");
    let want = r#""letters":[{"from":2,"to":6,"own":{"font_size":{"type":"scalar","v":40.0}}}]"#;
    assert!(text.contains(want), "{text}");
    assert_eq!(
        serde_json::from_str::<LayerKind>(&text).expect("decode"),
        kind
    );
    // Without any there is nothing about them in the file, as before.
    let plain: LayerKind =
        serde_json::from_str(r#"{"type":"text","text":"a"}"#).expect("schema 11");
    let again = serde_json::to_string(&plain).expect("encode");
    assert_eq!(again, r#"{"type":"text","text":"a"}"#);

    // A file with half a letter in it is refused.
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/text.mish");
    let mut p = load(&path).expect("the example");
    let comp = p
        .comps()
        .map(|(id, _, _)| id)
        .next()
        .expect("a composition");
    let c = p.comp(comp).expect("a composition");
    let text = |l: &mish_core::Layer| matches!(l.kind, LayerKind::Text { .. });
    let layer = *c.layers.iter().find(|(_, l)| text(l)).expect("a text").0;
    let at = mish_core::LayerRef { comp, layer };
    mish_core::Command::SetLayerKind { at, kind }
        .apply(&mut p)
        .expect("a change");
    let bytes = to_bytes(&p, base).expect("encode");
    assert_eq!(from_bytes(&bytes, base).expect("decode"), p);
    let cut = String::from_utf8(bytes)
        .expect("text")
        .replacen("\"from\": 2,", "\"from\": 3,", 1);
    assert!(matches!(
        from_bytes(cut.as_bytes(), base),
        Err(LoadError::Invalid(_))
    ));
}

#[test]
fn schema_13_keeps_how_letters_are_set() {
    use mish_core::layer::{Layer, LayerKind, axis_name, props};
    use mish_core::letters::Letters;
    use mish_core::property::path;
    use mish_core::{Command, Keyframe, Property, Time};
    let now = include_str!("../../../examples/text.mish");
    let older = now.replacen("\"schema\": 15", "\"schema\": 12", 1);
    let load = |text: &str| from_bytes(text.as_bytes(), Path::new("/"));
    let p = load(now).expect("loads");
    assert_eq!(load(&older).expect("schema 12"), p);
    let (comp, ..) = p.comps().next().expect("a composition");
    let layer = p.peek_id();
    let mut doc = Doc::new(p);
    let mut l = Layer::text("t", "a Привет", "Skia", 40.0, Time::ZERO, Time(9));
    let mut letters = Letters::default();
    let weight = axis_name("wght");
    letters.set(0..1, &weight, Some(&Value::Scalar(650.0)));
    letters.set(2..6, props::LETTER_POSITION, Some(&Value::Enum(1)));
    let text = "a Привет".to_owned();
    l.kind = LayerKind::Text { text, letters };
    let own = |n: &str| path(&[props::TEXT, n]);
    let mut moving = Property::new(Value::Scalar(400.0));
    moving.set_key(Keyframe::linear(Time::ZERO, Value::Scalar(400.0), 1));
    moving.set_key(Keyframe::linear(Time(5), Value::Scalar(900.0), 1));
    l.props.insert(&own(&weight), moving);
    let features = Value::Text("ss01 liga=0".into());
    l.props
        .insert(&own(props::FONT_FEATURES), Property::new(features));
    l.props
        .insert(&own(props::LETTER_CASE), Property::new(Value::Enum(1)));
    doc.apply(Command::AddLayer {
        comp,
        id: layer,
        index: 0,
        layer: Box::new(l),
    })
    .expect("applies");
    let bytes = to_bytes(doc.project(), Path::new("/")).expect("encode");
    assert_eq!(
        from_bytes(&bytes, Path::new("/")).expect("loads"),
        *doc.project()
    );
    // An axis with a name that no font can have.
    let text = String::from_utf8(bytes).expect("text");
    let broken = text.replacen("\"axis_wght\": {\n", "\"axis_weight\": {\n", 1);
    assert_ne!(broken, text);
    assert!(load(&broken).is_err());
}

#[test]
fn schema_14_keeps_animators() {
    use mish_core::animator::{Animator, Join, Selector, SelectorKind};
    use mish_core::layer::{Layer, props};
    use mish_core::{Command, Id, LayerRef, PropGroup, Property, Time};
    let now = include_str!("../../../examples/text.mish");
    let load = |text: &str| from_bytes(text.as_bytes(), Path::new("/"));
    let p = load(now).expect("loads");
    let (comp, ..) = p.comps().next().expect("a composition");
    let next = p.peek_id().0;
    let at = LayerRef {
        comp,
        layer: Id(next),
    };
    let mut doc = Doc::new(p);
    let l = Layer::text("t", "abc", "f", 40.0, Time::ZERO, Time(9));
    doc.apply(Command::AddLayer {
        comp,
        id: at.layer,
        index: 0,
        layer: Box::new(l),
    })
    .expect("applies");
    let before = doc.project().clone();
    let [own, range, wiggle] = [1, 2, 3].map(|i| Id(next + i));
    let mut a = Animator::new(own, range);
    let group = |id: Id, name: &str, v: Value| {
        let mut g = PropGroup::default();
        g.insert(&[id.0.to_string(), name.to_owned()], Property::new(v));
        g
    };
    doc.apply(Command::AddAnimator {
        at,
        index: 0,
        animator: a.clone(),
        props: group(own, props::POSITION, Value::Vec2([0.0, -80.0])),
    })
    .expect("applies");
    assert_eq!(doc.project().peek_id(), Id(next + 3), "both ids are taken");
    let mut second = Selector::new(wiggle, SelectorKind::WIGGLE);
    second.join = Join::Difference;
    a.selectors.push(second);
    let set = |animator: &Animator, props| Command::SetAnimator {
        at,
        animator: animator.clone(),
        props,
    };
    doc.apply(set(&a, group(wiggle, props::SEED, Value::Scalar(3.0))))
        .expect("applies");
    let bytes = to_bytes(doc.project(), Path::new("/")).expect("encode");
    assert_eq!(
        from_bytes(&bytes, Path::new("/")).expect("loads"),
        *doc.project()
    );
    let value = |doc: &Doc, id: Id, name: &str| {
        let l = &doc.project().comp(comp).expect("comp").layers[&at.layer];
        l.props
            .get(&Animator::prop(id, name))
            .map(|p| p.value.clone())
    };
    assert_eq!(value(&doc, wiggle, props::SEED), Some(Value::Scalar(3.0)));
    // A selector goes with what is its own; the animator keeps its position.
    a.selectors.pop();
    doc.apply(set(&a, PropGroup::default())).expect("applies");
    assert_eq!(value(&doc, wiggle, props::SEED), None);
    let there = value(&doc, own, props::POSITION);
    assert_eq!(there, Some(Value::Vec2([0.0, -80.0])));
    // What it does not have, of the wrong kind, for nobody, or on a layer without letters.
    let next = doc.project().peek_id();
    let mut wrong = a.clone();
    wrong
        .selectors
        .push(Selector::new(next, SelectorKind::RANGE));
    for bad in [
        group(next, props::POSITION, Value::Vec2([0.0; 2])),
        group(next, props::START, Value::Vec2([0.0; 2])),
        group(Id(next.0 + 5), props::START, Value::Scalar(0.0)),
    ] {
        assert!(doc.apply(set(&wrong, bad)).is_err());
    }
    wrong.selectors[1].id = own;
    assert!(doc.apply(set(&wrong, PropGroup::default())).is_err());
    // Taken away and back.
    doc.apply(Command::RemoveAnimator { at, animator: own })
        .expect("applies");
    assert_eq!(value(&doc, own, props::POSITION), None);
    for _ in 0..4 {
        doc.undo();
    }
    assert_eq!(*doc.project(), before);
}

#[test]
fn schema_15_keeps_the_path_of_a_text() {
    use mish_core::layer::TextPath;
    use mish_core::{Command, Id, LayerKind, LayerRef};
    let now = include_str!("../../../examples/text.mish");
    assert!(!now.contains("text_path"));
    let p = from_bytes(now.as_bytes(), Path::new("/")).expect("loads");
    let (comp, _, c) = p.comps().next().expect("a composition");
    let text = |l: &mish_core::Layer| matches!(l.kind, LayerKind::Text { .. });
    let layer = *c.layers.iter().find(|(_, l)| text(l)).expect("a text").0;
    let at = LayerRef { comp, layer };
    let mut doc = Doc::new(p);
    // The mask does not have to be there: then the text is straight.
    let path = Some(TextPath {
        spread: true,
        ..TextPath::new(Id(77))
    });
    doc.apply(Command::SetTextPath { at, path })
        .expect("applies");
    let bytes = to_bytes(doc.project(), Path::new("/")).expect("encode");
    let back = from_bytes(&bytes, Path::new("/")).expect("loads");
    assert_eq!(back, *doc.project());
    assert_eq!(
        back.comp(comp).expect("comp").layers[&layer].text_path,
        path
    );
    // Only texts have one.
    let kind = LayerKind::Null;
    assert!(doc.apply(Command::SetLayerKind { at, kind }).is_err());
}
