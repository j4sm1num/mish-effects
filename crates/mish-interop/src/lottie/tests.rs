// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::testing::film;
use mish_core::layer::{MatteMode, props};
use mish_core::property::path;
use mish_core::{Comp, FrameRate, Interp, Project, Property, Value};
use serde_json::json;
use std::path::PathBuf;

fn files() -> Vec<(String, Vec<u8>)> {
    let dir = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/lottie"));
    let all = std::fs::read_dir(dir).expect("a folder").flatten();
    let all = all.map(|e| e.path());
    let all = all.filter(|p| p.extension().is_some_and(|x| x == "json"));
    let all = all.map(|p| (p.display().to_string(), std::fs::read(&p).expect("reads")));
    let all: Vec<_> = all.collect();
    assert!(all.len() > 30, "the files are there");
    all
}

/// An animation of 60 frames, 30 in a second, with these layers.
fn with(layers: &Json) -> Json {
    json!({ "v": "5.7.0", "fr": 30, "ip": 0, "op": 60, "w": 100, "h": 80, "layers": layers })
}

/// A solid of 10 by 10 that is there all the time.
fn solid(name: &str, more: &Json) -> Json {
    let mut l = json!({
        "ty": 1, "nm": name, "sc": "#ff8000", "sw": 10, "sh": 10, "ip": 0, "op": 60, "st": 0, "ks": {}
    });
    let more = more.as_object().expect("an object").clone();
    l.as_object_mut().expect("an object").extend(more);
    l
}

fn main_of(p: &Project) -> &Comp {
    p.find_comp("film").expect("the composition").2
}

fn layer<'a>(c: &'a Comp, name: &str) -> &'a Layer {
    let mut all = c.layers.values();
    all.find(|l| l.name == name).expect("the layer")
}

fn of<'a>(l: &'a Layer, name: &str) -> &'a Property {
    let p = l.props.get(&path(&[props::TRANSFORM, name]));
    p.expect("the property")
}

fn why(data: &[u8]) -> Error {
    read(data, &Names::default()).expect_err("no animation")
}

/// Whatever is in a file, reading it ends, and not with a panic.
#[test]
fn a_damaged_file_is_an_error_or_an_animation() {
    let files = files();
    let parts = std::thread::available_parallelism().map_or(2, |n| n.get().min(8));
    std::thread::scope(|s| {
        for part in files.chunks(files.len().div_ceil(parts)) {
            s.spawn(move || {
                let mut seed = 7u32;
                let mut any = |n: usize| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (seed >> 8) as usize % n
                };
                for (name, data) in part {
                    println!("{name}");
                    for i in 0..8 {
                        let cut = read(&data[..data.len() * i / 8], &Names::default());
                        assert!(cut.is_err());
                    }
                    let numbers: Vec<usize> = (0..data.len())
                        .filter(|i| data[*i].is_ascii_digit())
                        .collect();
                    for _ in 0..60 {
                        // Other numbers keep it readable, with other meanings.
                        let mut bad = data.clone();
                        for _ in 0..=any(6) {
                            bad[numbers[any(numbers.len())]] = b"0179"[any(4)];
                        }
                        let at = numbers[any(numbers.len())];
                        let odd: [&[u8]; 6] = [b"-1", b"1e9", b"-1e300", b"[]", b"null", b"\"x\""];
                        bad.splice(at..=at, odd[any(6)].iter().copied());
                        let Ok(d) = read(&bad, &Names::default()) else {
                            continue;
                        };
                        assert!(d.film.is_some());
                    }
                }
            });
        }
    });
}

/// What it makes is taken by a project, all of it.
#[test]
fn every_file_makes_a_sound_project() {
    for (name, data) in files() {
        let Ok((p, _)) = film(&data) else {
            let none = ["invalid", "embedded-image", "local-image"];
            assert!(none.iter().any(|n| name.contains(n)), "{name}");
            continue;
        };
        mish_core::validate::project(&p).unwrap_or_else(|e| panic!("{name}: {e}"));
    }
}

#[test]
fn what_is_no_animation_is_said() {
    assert!(matches!(why(b"{\"a\": "), Error::NotLottie(_)));
    assert!(matches!(why(b"{\"a\": 1}"), Error::NotLottie(_)));
    let of = |name: &str, v: Json| {
        let mut file = with(&json!([solid("one", &json!({}))]));
        file[name] = v;
        why(file.to_string().as_bytes())
    };
    assert_eq!(of("layers", json!([])), Error::Empty);
    assert_eq!(of("w", json!(0)), Error::NoSize);
    assert_eq!(of("h", json!(1e7)), Error::TooWide);
    assert!(matches!(of("fr", json!(0)), Error::NotLottie(_)));
    assert!(matches!(of("op", json!(0)), Error::NotLottie(_)));
    assert!(matches!(of("op", json!(1e12)), Error::NotLottie(_)));
    let many = vec![json!({ "ty": 3 }); MAX_LAYERS + 1];
    assert_eq!(of("layers", many.into()), Error::TooManyLayers);
}

#[test]
fn layers_are_there_with_their_keyframes() {
    let moves = json!({
        "p": { "a": 1, "k": [
            { "t": 10, "s": [0, 0], "o": { "x": 0.3, "y": 0 }, "i": { "x": 0.7, "y": 1 } },
            { "t": 40, "s": [90, 30], "h": 1 },
            { "t": 50, "s": [5, 5] },
        ] },
        "o": { "a": 0, "k": 40 },
    });
    let mut file = with(&json!([
        solid(
            "front",
            &json!({ "ks": moves, "ind": 5, "parent": 9, "st": 10, "bm": 1 })
        ),
        solid("back", &json!({ "ind": 9, "ip": 6, "op": 36, "hd": true })),
    ]));
    file["markers"] = json!([{ "tm": 15, "dr": 3, "cm": "here\0" }]);
    let (p, d) = film(file.to_string().as_bytes()).expect("reads");
    assert!(d.left_out.is_empty());
    let c = main_of(&p);
    assert_eq!((c.settings.width, c.settings.height), (100, 80));
    assert_eq!(c.settings.duration, FrameRate::FPS_30.frame_to_time(60));
    assert_eq!(c.markers[0].comment, "here");
    let names: Vec<_> = c
        .order
        .iter()
        .map(|id| c.layers[id].name.as_str())
        .collect();
    assert_eq!(names, ["front", "back"]);
    let (front, back) = (layer(c, "front"), layer(c, "back"));
    assert_eq!(front.parent, Some(c.order[1]));
    assert_eq!(front.blend_mode, mish_core::layer::BlendMode::Multiply);
    assert!(!back.switches.visible);
    assert_eq!(back.in_point, FrameRate::FPS_30.frame_to_time(6));
    assert_eq!(of(front, props::OPACITY).value, Value::Scalar(40.0));
    let p = of(front, props::POSITION);
    let times: Vec<i64> = p
        .keys
        .iter()
        .map(|k| FrameRate::FPS_30.time_to_frame(k.time))
        .collect();
    assert_eq!(times, [0, 30, 40], "the layer begins at frame 10");
    assert_eq!(p.keys[0].out_interp, Interp::Bezier);
    assert_eq!(p.keys[1].out_interp, Interp::Hold);
    let influence = p.keys[0].out_ease[0].influence;
    assert!((influence - 0.3).abs() < 1e-6, "{influence}");
}

#[test]
fn known_rates_are_exact() {
    for (said, want) in [
        (29.97, (30000, 1001)),
        (23.976, (24000, 1001)),
        (60.0, (60, 1)),
    ] {
        let r = Clock::new(said).rate;
        assert_eq!(r, FrameRate::new(want.0, want.1).expect("a rate"), "{said}");
    }
    // A rest of what it was worked out from.
    let c = Clock::new(30.0);
    assert_eq!(c.time(12.000_049), c.time(12.0));
}

#[test]
fn values_may_stand_in_slots() {
    let mut file = with(&json!([solid(
        "one",
        &json!({ "ks": { "o": { "sid": "half" }, "r": { "a": 0, "k": 9, "sid": "none" } } })
    )]));
    file["slots"] = json!({ "half": { "p": { "a": 0, "k": 50 } } });
    let (p, _) = film(file.to_string().as_bytes()).expect("reads");
    let one = layer(main_of(&p), "one");
    assert_eq!(of(one, props::OPACITY).value, Value::Scalar(50.0));
    assert_eq!(of(one, props::ROTATION_Z).value, Value::Scalar(9.0));
}

#[test]
fn a_matte_is_the_layer_above_or_the_named_one() {
    let file = with(&json!([
        solid("far", &json!({ "ind": 1, "td": 1 })),
        solid("near", &json!({ "ind": 2, "td": 1 })),
        solid("a", &json!({ "ind": 3, "tt": 1 })),
        solid("b", &json!({ "ind": 4, "tt": 4, "tp": 1 })),
    ]));
    let (p, _) = film(file.to_string().as_bytes()).expect("reads");
    let c = main_of(&p);
    let matte = |name: &str| layer(c, name).track_matte.expect("a matte");
    assert_eq!(c.layers[&matte("a").layer].name, "near");
    assert_eq!(c.layers[&matte("b").layer].name, "far");
    assert_eq!(matte("b").mode, MatteMode::LumaInverted);
    assert!(!layer(c, "far").switches.visible);
}

/// Layers that are each other's parents or mattes, and compositions in themselves.
#[test]
fn circles_are_cut() {
    let mut file = with(&json!([
        solid("a", &json!({ "ind": 1, "parent": 2, "tt": 1, "tp": 2 })),
        solid("b", &json!({ "ind": 2, "parent": 1, "tt": 1, "tp": 1 })),
        { "ty": 0, "nm": "c", "refId": "x", "w": 9, "h": 9, "ip": 0, "op": 60, "st": 0, "ks": {} },
    ]));
    file["assets"] = json!([{ "id": "x", "layers": [
        solid("in", &json!({})),
        { "ty": 0, "nm": "self", "refId": "x", "w": 9, "h": 9, "ip": 0, "op": 9, "st": 0, "ks": {} },
    ] }]);
    let (p, _) = film(file.to_string().as_bytes()).expect("reads");
    mish_core::validate::project(&p).expect("a sound project");
    assert_eq!(
        p.items
            .values()
            .filter(|i| matches!(i.kind, mish_core::ItemKind::Comp(_)))
            .count(),
        2
    );
}

/// Only pictures that are inside come over, and no file is looked for.
#[test]
fn pictures_are_taken_from_inside() {
    const DOT: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    let show =
        |id: &str| json!({ "ty": 2, "nm": id, "refId": id, "ip": 0, "op": 9, "st": 0, "ks": {} });
    let mut file = with(&json!([
        show("dot"),
        show("beside"),
        show("dot"),
        show("torn")
    ]));
    file["assets"] = json!([
        { "id": "dot", "w": 8, "h": 8, "e": 1, "p": format!("data:image/png;base64,{DOT}") },
        { "id": "beside", "w": 8, "h": 8, "e": 0, "u": "C:/Windows/", "p": "secret.png" },
        { "id": "torn", "w": 8, "h": 8, "e": 1, "p": "data:image/png;base64,####" },
    ]);
    let d = read(file.to_string().as_bytes(), &Names::default()).expect("reads");
    assert_eq!(d.pictures.len(), 1, "once, though two layers show it");
    assert!(d.pictures[0].data.starts_with(b"\x89PNG"));
    assert_eq!(d.left_out.len(), 1);
    assert_eq!(
        (d.left_out[0].what, d.left_out[0].times),
        (What::Picture, 2)
    );
}

#[test]
fn what_has_no_counterpart_is_listed() {
    let file = with(&json!([
        solid("one", &json!({ "ks": { "o": { "a": 0, "k": 40, "x": "time * 9" } } })),
        { "ty": 13, "nm": "eye", "ip": 0, "op": 60, "st": 0, "ks": {} },
    ]));
    let (_, d) = film(file.to_string().as_bytes()).expect("reads");
    let what: Vec<_> = d.left_out.iter().map(|l| (l.what, l.at.as_str())).collect();
    assert!(what.contains(&(What::Expression, "one")), "{what:?}");
    assert!(what.contains(&(What::Unknown, "eye")), "{what:?}");
}
