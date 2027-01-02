// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::testing::film;
use mish_core::layer::TrackMatte;
use mish_core::project::{CompSettings, MotionBlur};
use mish_core::{Command, Interp, LayerRef};

/// Nothing is drawn and no picture is read.
fn plain(p: &Project, comp: Id) -> (Json, Vec<(Lost, usize, String)>) {
    with(p, comp, &|_| None)
}

fn with(
    p: &Project,
    comp: Id,
    picture: &dyn Fn(&Footage) -> Option<Vec<u8>>,
) -> (Json, Vec<(Lost, usize, String)>) {
    let drawn = |_: &Layer, _: Time| (Vec::new(), true);
    let help = Help {
        drawn: &drawn,
        picture,
    };
    let saved = save(p, comp, &help).expect("a composition");
    let json = serde_json::from_str(&saved.json).expect("it is JSON");
    (json, saved.lost)
}

/// A composition of 60 frames, 30 in a second.
fn project() -> (Project, Id) {
    let mut p = Project::new();
    let id = p.peek_id();
    let settings = CompSettings {
        width: 100,
        height: 80,
        pixel_aspect: [1, 1],
        frame_rate: FrameRate::FPS_30,
        duration: at(60),
        start_time: Time::ZERO,
        background: [0.0; 3],
        motion_blur: MotionBlur::default(),
    };
    let add = Command::AddComp {
        id,
        name: "film".into(),
        parent: None,
        settings,
    };
    add.apply(&mut p).expect("a composition");
    (p, id)
}

fn at(frame: i64) -> Time {
    FrameRate::FPS_30.frame_to_time(frame)
}

fn add(p: &mut Project, comp: Id, name: &str, kind: LayerKind, more: impl Fn(&mut Layer)) -> Id {
    let id = p.peek_id();
    let mut layer = Layer::new(name, kind, Time::ZERO, at(60));
    more(&mut layer);
    let add = Command::AddLayer {
        comp,
        id,
        index: p.comp(comp).expect("there").order.len(),
        layer: Box::new(layer),
    };
    add.apply(p).expect("the layer");
    id
}

fn red() -> LayerKind {
    LayerKind::Solid {
        color: [1.0, 0.0, 0.0, 1.0],
        width: 10,
        height: 10,
    }
}

#[test]
fn letters_of_data_are_right() {
    for (data, want) in [("", ""), ("M", "TQ=="), ("Ma", "TWE="), ("Man", "TWFu")] {
        assert_eq!(base64(data.as_bytes()), want);
    }
}

#[test]
fn a_layer_keeps_its_time_and_its_keyframes() {
    let (mut p, comp) = project();
    add(&mut p, comp, "one", red(), |l| {
        l.start_time = at(10);
        l.in_point = at(12);
        let mut o = Property::new(Value::Scalar(100.0));
        o.set_key(Keyframe::linear(at(5), Value::Scalar(0.0), 1).with_interp(Interp::Hold));
        o.set_key(Keyframe::linear(at(20), Value::Scalar(80.0), 1));
        l.props
            .insert(&path(&[props::TRANSFORM, props::OPACITY]), o);
    });
    let (json, lost) = plain(&p, comp);
    assert!(lost.is_empty(), "{lost:?}");
    assert_eq!([&json["fr"], &json["op"], &json["w"]], [30, 60, 100]);
    let l = &json["layers"][0];
    assert_eq!(l["sc"], "#ff0000");
    assert_eq!([&l["ip"], &l["op"], &l["st"]], [12, 60, 10]);
    let keys = &l["ks"]["o"]["k"];
    assert_eq!(
        [&keys[0]["t"], &keys[1]["t"]],
        [15, 30],
        "frames of the composition"
    );
    assert_eq!(keys[0]["h"], 1);
    assert_eq!(keys[1]["s"][0], 80);
}

/// A layer that goes backwards is shown by a way through its time.
#[test]
fn a_reversed_composition_keeps_its_way() {
    let (mut p, comp) = project();
    let inner = p.peek_id();
    let settings = p.comp(comp).expect("there").settings.clone();
    let more = Command::AddComp {
        id: inner,
        name: "inner".into(),
        parent: None,
        settings,
    };
    more.apply(&mut p).expect("applies");
    add(&mut p, inner, "dot", red(), |_| {});
    add(&mut p, comp, "back", LayerKind::Comp { item: inner }, |l| {
        l.stretch = mish_core::layer::Stretch { num: -1, den: 1 };
        l.start_time = at(60);
    });
    add(&mut p, comp, "slow", LayerKind::Comp { item: inner }, |l| {
        l.stretch = mish_anim::ops::stretch_of(200.0);
    });
    let (json, _) = plain(&p, comp);
    let back = &json["layers"][0];
    let keys = back["tm"]["k"].as_array().expect("keyframes");
    let (first, last) = (&keys[0], &keys[keys.len() - 1]);
    assert_eq!([&first["t"], &last["t"]], [0, 60]);
    assert_eq!([&first["s"][0], &last["s"][0]], [2, 0], "seconds");
    assert_eq!(json["layers"][1]["sr"], 2);
    assert_eq!(json["assets"].as_array().map(Vec::len), Some(1), "once");
}

/// Players want the matte right above the layer.
#[test]
fn a_matte_is_written_above_its_layer() {
    let (mut p, comp) = project();
    let cut = add(&mut p, comp, "cut", red(), |_| {});
    let hidden = add(&mut p, comp, "hidden", red(), |l| {
        l.switches.visible = false
    });
    for (name, layer) in [("a", hidden), ("b", hidden)] {
        let id = add(&mut p, comp, name, red(), |_| {});
        let set = Command::SetTrackMatte {
            at: LayerRef { comp, layer: id },
            matte: Some(TrackMatte {
                layer,
                mode: MatteMode::AlphaInverted,
            }),
        };
        set.apply(&mut p).expect("applies");
    }
    let _ = cut;
    let (json, _) = plain(&p, comp);
    let all = json["layers"].as_array().expect("layers");
    let names: Vec<_> = all.iter().map(|l| l["nm"].as_str().unwrap_or("")).collect();
    assert_eq!(names, ["cut", "hidden", "a", "hidden", "b"]);
    for (matte, own) in [(1, 2), (3, 4)] {
        assert_eq!(all[matte]["td"], 1);
        assert_eq!(all[own]["tt"], 2);
        assert_eq!(all[own]["tp"], all[matte]["ind"]);
    }
    let mut numbers: Vec<_> = all.iter().map(|l| l["ind"].as_u64()).collect();
    numbers.sort();
    numbers.dedup();
    assert_eq!(numbers.len(), all.len(), "no number twice");
}

#[test]
fn what_is_lost_is_listed_with_its_layer() {
    let (mut p, comp) = project();
    add(&mut p, comp, "all", red(), |l| l.switches.adjustment = true);
    add(&mut p, comp, "odd", red(), |l| {
        l.blend_mode = BlendMode::Dissolve
    });
    add(&mut p, comp, "deep", red(), |l| l.switches.three_d = true);
    add(&mut p, comp, "deeper", red(), |l| l.switches.three_d = true);
    let film = p.peek_id();
    let add_film = Command::AddFootage {
        id: film,
        name: "a.png".into(),
        parent: None,
        footage: Footage::file("a.png".to_owned()),
    };
    add_film.apply(&mut p).expect("applies");
    add(
        &mut p,
        comp,
        "gone",
        LayerKind::Footage { item: film },
        |_| {},
    );
    let (json, lost) = plain(&p, comp);
    let want = [
        (Lost::Space, 2, "deep".to_owned()),
        (Lost::Picture, 1, "gone".to_owned()),
        (Lost::Adjustment, 1, "all".to_owned()),
        (Lost::Blending, 1, "odd".to_owned()),
    ];
    assert_eq!(lost, want);
    assert_eq!(json["layers"].as_array().map(Vec::len), Some(3));

    // A file that is no picture, and one that is.
    let (_, lost) = with(&p, comp, &|_| Some(b"MZ\x90 not a picture".to_vec()));
    assert!(lost.iter().any(|l| l.0 == Lost::Picture));
    let mut png = std::io::Cursor::new(Vec::new());
    let dot = image::RgbaImage::new(3, 2);
    dot.write_to(&mut png, image::ImageFormat::Png)
        .expect("writes");
    let png = png.into_inner();
    let (json, lost) = with(&p, comp, &|_| Some(png.clone()));
    assert!(lost.iter().all(|l| l.0 != Lost::Picture));
    let asset = &json["assets"][0];
    assert_eq!([&asset["w"], &asset["h"], &asset["e"]], [3, 2, 1]);
    let inside = asset["p"].as_str().expect("an address");
    assert!(inside.starts_with("data:image/png;base64,iVBORw0"));
}

/// Shapes turned over by what players do differently come back as they were.
#[test]
fn shapes_come_back_as_they_were() {
    for name in ["motion", "nested", "masks-own", "operations", "paint"] {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/lottie/");
        let data = std::fs::read(format!("{dir}{name}.json")).expect("the file");
        let (p, _) = film(&data).expect("reads");
        let (id, ..) = p.find_comp("film").expect("there");
        let (json, lost) = plain(&p, id);
        assert!(lost.is_empty(), "{name}: {lost:?}");
        let (again, _) = film(json.to_string().as_bytes()).expect("reads");
        let (id, ..) = again.find_comp("film").expect("there");
        let (twice, _) = plain(&again, id);
        assert_eq!(json["layers"], twice["layers"], "{name}");
    }
}
