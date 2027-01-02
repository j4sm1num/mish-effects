// SPDX-License-Identifier: GPL-3.0-only
//! The script runs against a stand-in for After Effects, tests/mishx/stage.js, and what it
//! writes is read and put into a project.

use super::*;
use mish_anim::eval::value_at;
use mish_core::drawing::{Mask, MaskMode};
use mish_core::effect::Effect;
use mish_core::layer::{AutoOrient, BlendMode, MatteMode, Stretch, props};
use mish_core::project::{AlphaMode, FieldMode, ItemKind};
use mish_core::property::path;
use mish_core::value::BezierPath;
use mish_core::{Doc, FrameRate, Interp, Layer, LayerKind, Time, Value};
use std::path::{Path as File, PathBuf};

const STAGE: &str = include_str!("../../tests/mishx/stage.js");
const FILM: &str = include_str!("../../tests/mishx/film.js");

/// Runs the script with the project that `film` makes. `more` is run before it, and what it
/// gives at the end is the result.
fn run(film: &str, more: &str, end: &str) -> String {
    let runtime = rquickjs::Runtime::new().expect("an engine");
    let context = rquickjs::Context::full(&runtime).expect("a context");
    context.with(|c| {
        let run = |text: &str| {
            let done: rquickjs::Result<rquickjs::Value<'_>> = c.eval(text);
            if let Err(e) = done {
                let why = c.catch();
                let why = why.as_exception().map(ToString::to_string);
                panic!("{e}: {}", why.unwrap_or_default());
            }
        };
        run(STAGE);
        run(film);
        run(more);
        run(SCRIPT);
        run("stage.play();");
        c.eval::<String, _>(end).expect("a text")
    })
}

fn written() -> String {
    run(FILM, "", "stage.text")
}

/// The project that a file becomes, without its footage.
fn moved(text: &str) -> (Project, Report) {
    let source = read(text.as_bytes()).expect("a project");
    let files = source.wanted(File::new("/nowhere"));
    let files: Vec<_> = files.into_iter().map(|w| (w, None)).collect();
    let mut doc = Doc::new(Project::new());
    let moved = source.convert(doc.project(), None, &files);
    for c in moved.commands {
        doc.apply(c.clone())
            .unwrap_or_else(|e| panic!("{e}: {c:?}"));
    }
    mish_core::validate::project(doc.project()).expect("a project that is as it should be");
    (doc.project().clone(), moved.report)
}

fn layer<'a>(p: &'a Project, comp: &str, name: &str) -> (Id, &'a Layer) {
    let (_, _, c) = p.find_comp(comp).expect("the composition");
    let mut all = c.layers_in_order();
    all.find(|(_, l)| l.name == name).expect("the layer")
}

fn value(l: &Layer, at: &[&str]) -> Value {
    let p = l.props.get(&path(at));
    p.unwrap_or_else(|| panic!("no {at:?}")).value.clone()
}

/// How often something is told, and what about it.
fn told(r: &Report, what: What) -> Vec<(&str, usize)> {
    let notes = r.notes.iter().filter(|n| n.what == what);
    notes.map(|n| (n.detail.as_str(), n.at.len())).collect()
}

const SECOND: i64 = mish_core::time::FLICKS_PER_SECOND;

#[test]
fn the_script_keeps_to_the_language_it_runs_in() {
    // What the stand-in cannot take away: the grammar.
    for (n, line) in SCRIPT.lines().enumerate() {
        let code = line.split("//").next().unwrap_or_default();
        for new in ["let ", "const ", "=>", "`", "class ", "...", " of "] {
            // Words of messages are not code.
            let code: String = code.split('"').step_by(2).collect();
            assert!(!code.contains(new), "line {}: {new:?}", n + 1);
        }
    }
    let bare: String = SCRIPT.split_whitespace().collect();
    for end in [",}", ",]", ",)"] {
        assert!(!bare.contains(end), "{end} ends the script there");
    }
}

#[test]
fn the_script_writes_a_whole_file_and_says_so() {
    let end = "stage.name + '|' + stage.closed + '|' + stage.said.length + '|' + stage.said[0]";
    let said = run(FILM, "", end);
    assert!(
        said.starts_with("/work/My film.mishx|true|1|Written: "),
        "{said}"
    );
    // With a turn after every thing it writes the same.
    let slow = "let now = 0; Date.prototype.getTime = () => now += 1000;";
    let whole = written();
    assert_eq!(run(FILM, slow, "stage.text"), whole);
    let turns = run(FILM, slow, "String(stage.turns)");
    assert_eq!(turns.parse(), Ok(whole.lines().count() - 2));
}

#[test]
fn the_script_leaves_nothing_behind_when_it_stops() {
    let end = "stage.text + '|' + stage.removed + '|' + stage.said.join()";
    let slow = "let now = 0; Date.prototype.getTime = () => now += 1000;";
    let cancel = format!("{slow} stage.each = (n) => {{ if (n === 3) stage.button.onClick(); }};");
    let said = run(FILM, &cancel, end);
    assert!(said.starts_with("null|true|Stopped."), "{said}");
    let change = format!("{slow} stage.each = (n) => {{ if (n === 3) app.project.revision++; }};");
    let said = run(FILM, &change, end);
    assert!(
        said.starts_with("null|true|The project was changed"),
        "{said}"
    );
    // Scripts may not write files until somebody allows it.
    let said = run(FILM, "stage.refuse = true;", end);
    assert!(said.contains("Allow Scripts to Write Files"), "{said}");
}

#[test]
fn a_thing_that_cannot_be_read_does_not_stop_the_others() {
    let broken = "make.comp('Broken', [Object.defineProperty(make.layer('Odd'), 'parent', \
                  { get() { throw new Error('it is gone'); } }), make.layer('Good')]);";
    let (p, r) = moved(&run(broken, "", "stage.text"));
    assert_eq!(layer(&p, "Broken", "Good").1.kind, LayerKind::Null);
    assert_eq!(told(&r, What::Unread), [("Error: it is gone", 1)]);
    assert_eq!(r.counts.layers, 1);
}

#[test]
fn folders_footage_and_compositions_come_over() {
    let (p, r) = moved(&written());
    let find = |name: &str| p.items.iter().find(|(_, i)| i.name == name);
    let (shots, _) = find("Shots").expect("the folder");
    let (_, clip) = find("интервью.mov").expect("the footage");
    assert_eq!(clip.parent, Some(*shots));
    let ItemKind::Footage(f) = &clip.kind else {
        panic!("footage");
    };
    assert_eq!(f.alpha, AlphaMode::Premultiplied);
    assert_eq!((f.frame_rate, f.loops), (Some(FrameRate::FPS_24), 2));
    assert!(
        f.use_proxy
            && f.proxy
                .as_deref()
                .is_some_and(|p| p.ends_with("interview.mov"))
    );
    let meta = f.meta.as_ref().expect("what was known of it");
    assert_eq!(
        (meta.width, meta.height, meta.has_audio),
        (1920, 1080, true)
    );
    assert_eq!(
        meta.duration,
        Time(10 * SECOND),
        "it is played twice in 20 seconds"
    );
    let Some(ItemKind::Footage(film)) = find("film.mov").map(|f| &f.1.kind) else {
        panic!("footage");
    };
    assert_eq!(
        (film.fields, film.pulldown),
        (FieldMode::LowerFirst, Some(4))
    );
    // A solid is no item here.
    assert!(find("Red Solid 1").is_none());

    let (_, _, inner) = p.find_comp("Inner").expect("the composition");
    assert_eq!(inner.settings.frame_rate, FrameRate::FPS_29_97);
    assert_eq!(inner.settings.duration_frames(), 300);
    let frame = |n| FrameRate::FPS_29_97.frame_to_time(n);
    assert_eq!(inner.work_area, [frame(30), frame(90)]);
    let (_, _, main) = p.find_comp("Main").expect("the composition");
    assert!(main.settings.motion_blur.enabled);
    assert_eq!(main.markers[0].comment, "Начало");
    assert_eq!(main.guides[0].position, 100.0);
    let c = r.counts;
    assert_eq!(
        (c.folders, c.footage, c.comps, c.layers, c.masks),
        (1, 3, 2, 9, 2)
    );
}

#[test]
fn layers_are_as_they_were() {
    let (p, _) = moved(&written());
    let (control, c) = layer(&p, "Main", "Control");
    assert_eq!(
        (c.kind.clone(), c.stretch),
        (LayerKind::Null, Stretch { num: 2, den: 1 })
    );
    assert_eq!(c.auto_orient, AutoOrient::AlongPath);
    let (interview, l) = layer(&p, "Main", "Interview");
    assert!(matches!(l.kind, LayerKind::Footage { .. }));
    assert_eq!((l.parent, l.label), (Some(control), 3));
    assert_eq!(l.blend_mode, BlendMode::SilhouetteAlpha);
    assert!(l.switches.frame_blend && l.switches.frame_motion && l.switches.motion_blur);
    assert!(l.position_separated);
    assert_eq!(value(l, &["transform", "position_y"]), Value::Scalar(34.0));
    assert_eq!(value(l, &["audio", "audio_levels"]), Value::Vec2([-6.0; 2]));
    assert_eq!(l.markers[0].time, Time(2 * SECOND));
    assert_eq!(l.markers[0].duration, Time(SECOND));
    // The renderer takes the nearest flick, so the last digit does not count.
    let seconds = mish_anim::source_seconds(l, Time(4 * SECOND));
    assert!((seconds - 2.0).abs() < 1e-9, "{seconds}");

    let (_, n) = layer(&p, "Main", "Nested");
    assert_eq!(n.stretch, Stretch::REVERSED);
    assert!(n.switches.collapse);
    let matte = n.track_matte.expect("a matte");
    assert_eq!(
        (matte.layer, matte.mode),
        (interview, MatteMode::LumaInverted)
    );
    let (_, t) = layer(&p, "Main", "Turned");
    let red = [0.9, 0.2, 0.1, 1.0];
    let solid = LayerKind::Solid {
        color: red,
        width: 640,
        height: 360,
    };
    assert_eq!(t.kind, solid);
}

#[test]
fn keyframes_go_the_same_way() {
    let (p, r) = moved(&written());
    let (_, b) = layer(&p, "Inner", "Box");
    let o = b
        .props
        .get(&path(&["transform", "opacity"]))
        .expect("opacity");
    let frame = |n| FrameRate::FPS_29_97.frame_to_time(n);
    assert_eq!(o.keys[0].out_interp, Interp::Bezier);
    assert!((o.keys[0].out_ease[0].influence - 1.0 / 3.0).abs() < 1e-9);
    assert_eq!(o.keys[1].out_interp, Interp::Hold);
    assert_eq!(value_at(o, frame(50)), Value::Scalar(100.0));
    // The layer runs at half the speed, and begins at a second.
    let (_, c) = layer(&p, "Main", "Control");
    let place = c
        .props
        .get(&path(&["transform", "position"]))
        .expect("position");
    let times: Vec<Time> = place.keys.iter().map(|k| k.time).collect();
    assert_eq!(times, [0, 1, 2].map(|t| Time(t * SECOND)));
    assert!(place.keys[1].roving);
    assert!(
        told(&r, What::Motion).is_empty(),
        "all go as they did there"
    );

    // Where one goes another way, that is told.
    let text = written().replace("\"easeOut\":[[0,33.33", "\"easeOut\":[[0,93.33");
    assert_eq!(told(&moved(&text).1, What::Motion), [("", 1)]);
}

#[test]
fn keyframes_of_a_layer_that_runs_backwards_are_turned() {
    let film = "const { prop, comp, transform, layer } = make;
        comp('Back', [layer('L', { is: { stretch: -200, startTime: 10 }, transform: transform({
            opacity: prop('ADBE Opacity', 'Opacity', 'OneD', {
                keys: [
                    { t: 2, v: 0, out: 'BEZIER', easeOut: [{ speed: 0, influence: 50 }] },
                    { t: 6, v: 80, in: 'LINEAR' },
                ],
                at: () => 0,
            }),
        }) })]);";
    let (p, _) = moved(&run(film, "", "stage.text"));
    let (_, l) = layer(&p, "Back", "L");
    let o = l
        .props
        .get(&path(&["transform", "opacity"]))
        .expect("opacity");
    let keys: Vec<_> = o
        .keys
        .iter()
        .map(|k| (k.time.0 / SECOND, k.value.clone()))
        .collect();
    assert_eq!(keys, [(2, Value::Scalar(80.0)), (4, Value::Scalar(0.0))]);
    assert_eq!(
        o.keys[1].in_interp,
        Interp::Bezier,
        "it slows down where it began"
    );
    assert_eq!(o.keys[1].in_ease[0].influence, 0.5);
}

#[test]
fn masks_come_with_their_edges() {
    let (p, r) = moved(&written());
    let (_, l) = layer(&p, "Main", "Interview");
    let [a, b] = [&l.masks[0], &l.masks[1]];
    assert_eq!(
        (a.mode, a.inverted, b.mode),
        (MaskMode::Subtract, true, MaskMode::None)
    );
    let of = |m: &Mask, name| {
        l.props
            .get(&Mask::prop(m.id, name))
            .expect(name)
            .value
            .clone()
    };
    assert_eq!(of(a, props::FEATHER), Value::Vec2([4.0, 8.0]));
    let Value::Path(soft) = of(a, props::PATH) else {
        panic!("a path");
    };
    // The one place where it is soft gets a vertex, and all others are as soft.
    assert_eq!(soft.vertices[2], [100.0, 50.0]);
    assert_eq!(soft.feather, [20.0; 5]);
    assert_eq!(told(&r, What::Feather), [("", 1)]);
    assert_eq!(told(&r, What::MaskBlur), [("", 1)]);
    let Value::Path(open) = of(b, props::PATH) else {
        panic!("a path");
    };
    assert!(!open.closed && open.feather.is_empty());
}

#[test]
fn a_path_keeps_its_form_where_it_gets_vertices() {
    let json = serde_json::json!({
        "closed": true,
        "vertices": [[0, 0], [100, 0], [50, 90]],
        "inTangents": [[-20, 30], [-30, -40], [30, 5]],
        "outTangents": [[20, -30], [25, 35], [-30, -5]],
        "featherRadii": [30, 10, -5],
        "featherSegLocs": [2, 0, 0],
        "featherRelSegLocs": [0.5, 0.75, 0.25],
    });
    let soft = path::read(&json).expect("a path");
    let mut plain = json.clone();
    plain["featherRadii"] = serde_json::json!([]);
    let plain = path::read(&plain).expect("a path");
    assert_eq!((plain.vertices.len(), soft.vertices.len()), (3, 6));
    let point = |p: &BezierPath, i: usize, t: f64| {
        let j = (i + 1) % p.vertices.len();
        let (a, d) = (p.vertices[i], p.vertices[j]);
        let u = 1.0 - t;
        [0, 1].map(|k| {
            let (b, c) = (a[k] + p.out_tangents[i][k], d[k] + p.in_tangents[j][k]);
            u * u * u * a[k] + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d[k]
        })
    };
    // Each piece of the first one in the pieces it became: segment, from, to.
    let pieces = [
        (0, 0.0, 0.25),
        (0, 0.25, 0.75),
        (0, 0.75, 1.0),
        (1, 0.0, 1.0),
        (2, 0.0, 0.5),
        (2, 0.5, 1.0),
    ];
    for (i, (from, a, b)) in pieces.into_iter().enumerate() {
        for t in [0.0, 0.3, 0.8] {
            let (x, y) = (point(&soft, i, t), point(&plain, from, a + (b - a) * t));
            let off = (x[0] - y[0]).hypot(x[1] - y[1]);
            assert!(off < 1e-9, "piece {i} at {t}: {off}");
        }
    }
    assert_eq!(
        (soft.feather[1], soft.feather[2], soft.feather[5]),
        (-5.0, 10.0, 30.0)
    );
}

#[test]
fn what_is_not_here_stays_with_its_layer() {
    let (p, r) = moved(&written());
    let (control, c) = layer(&p, "Main", "Control");
    let (_, l) = layer(&p, "Main", "Interview");
    let [glow, shadow] = [&l.effects[0], &l.effects[1]];
    assert_eq!(
        (glow.kind.as_str(), glow.name.as_str()),
        ("foreign.tc_glow_", "Star Glow")
    );
    assert!(!glow.enabled && shadow.enabled);
    let of = |e: &Effect, name: &str| {
        l.props
            .get(&Effect::prop(e.id, name))
            .map(|p| p.value.clone())
    };
    assert_eq!(of(glow, "p0001"), Some(Value::Scalar(7.0)));
    assert_eq!(of(glow, "p0002"), Some(Value::Layer(Some(control))));
    assert_eq!(of(glow, "p0003"), Some(Value::Mask(Some(l.masks[1].id))));
    assert_eq!(of(glow, "p0004"), None);
    assert_eq!(of(glow, "p0005"), Some(Value::Vec2([3.0, 4.0])));
    assert_eq!(shadow.kind, "foreign.dropshadow_enabled");
    assert_eq!(told(&r, What::Effect), [("Star Glow", 1)]);
    assert_eq!(told(&r, What::Style), [("Drop Shadow", 1)]);
    assert_eq!(told(&r, What::Secret), [("", 1)]);

    let (_, camera) = layer(&p, "Main", "Camera 1");
    assert_eq!(
        (&camera.kind, camera.switches.visible),
        (&LayerKind::Null, false)
    );
    let place = value(camera, &["transform", "position"]);
    assert_eq!(place, Value::Vec3([960.0, 540.0, -2000.0]));
    assert_eq!(
        value(camera, &["transform", "anchor_point"]),
        Value::Vec3([0.0; 3])
    );
    let e = &camera.effects[0];
    assert_eq!(e.kind, "foreign.camera");
    let own = |l: &Layer, name: &str| value(l, &["effects", &l.effects[0].id.0.to_string(), name]);
    assert_eq!(own(camera, "adbe_camera_zoom"), Value::Scalar(2666.0));
    let looks = Value::Vec3([960.0, 540.0, 0.0]);
    assert_eq!(own(camera, "adbe_anchor_point"), looks);
    let (_, light) = layer(&p, "Main", "Light 1");
    assert_eq!(light.effects[0].kind, "foreign.light");
    assert_eq!(own(light, "light_type"), Value::Text("SPOT".to_owned()));

    // An expression is kept, and does not run.
    let turn = c
        .props
        .get(&path(&["transform", "rotation"]))
        .expect("rotation");
    assert_eq!(turn.value, Value::Scalar(5.0));
    let e = turn.expression.as_ref().expect("an expression");
    assert_eq!((e.text.as_str(), e.enabled), ("wiggle(2, 10)", false));
}

#[test]
fn the_report_names_what_did_not_come_over() {
    let (_, r) = moved(&written());
    for (what, told_) in [
        (What::Missing, vec![("", 3)]),
        (What::Text, vec![("", 1)]),
        (What::Shapes, vec![("", 1)]),
        (What::Camera, vec![("", 1)]),
        (What::Light, vec![("", 1)]),
        (What::Expression, vec![("", 1)]),
        // The camera is off, and the null lies flat.
        (What::Depth, vec![("", 1)]),
        // Changed by somebody, and there is nothing like it here.
        (
            What::Property,
            vec![("Material Options: Light Transmission", 1)],
        ),
        (What::Comment, vec![("", 1)]),
        (What::Link, vec![("", 1)]),
        (What::Unread, vec![]),
    ] {
        assert_eq!(told(&r, what), told_, "{what:?}");
    }
    let depth = r
        .notes
        .iter()
        .find(|n| n.what == What::Depth)
        .expect("it is told");
    assert_eq!(depth.at[0].name, "Main / Turned");
    assert!(depth.at[0].comp.is_some() && depth.at[0].layer.is_some());
    assert!(!What::OwnRate.nearly() && What::Motion.nearly() && What::Settings.nearly());
}

#[test]
fn nothing_that_was_changed_is_passed_over() {
    // Whatever name a property has, it is used or told.
    let text = written().replace("\"changed\":false", "\"changed\":true");
    let count = |text: &str| {
        let (_, r) = moved(text);
        told(&r, What::Property).iter().map(|t| t.1).sum::<usize>()
    };
    let usual = count(&text);
    for name in [
        "ADBE Opacity",
        "ADBE Mask Feather",
        "ADBE Audio Levels",
        "ADBE Rotate Z",
    ] {
        let named = |n: &str| format!("\"match\":\"{n}\"");
        let times = text.matches(&named(name)).count();
        let other = text.replace(&named(name), &named("ADBE New"));
        assert_eq!(count(&other), usual + times, "{name}");
    }
}

#[test]
fn a_group_that_is_missing_or_broken_is_told() {
    let text = written();
    let changed = |id: &str, to: Option<serde_json::Value>| {
        let lines = text.lines().map(|line| {
            let mut json: serde_json::Value = serde_json::from_str(line).expect("JSON");
            if json["layer"]["name"] == "Interview" {
                let of = json["layer"]["of"].as_array_mut().expect("groups");
                let i = of.iter().position(|n| n["match"] == id).expect(id);
                match &to {
                    Some(to) => of[i] = to.clone(),
                    None => drop(of.remove(i)),
                }
            }
            json.to_string()
        });
        moved(&lines.collect::<Vec<_>>().join("\n")).1
    };
    // A layer that is seen has a place, and one with time remap its keyframes.
    for id in ["ADBE Transform Group", "ADBE Time Remapping"] {
        assert_eq!(told(&changed(id, None), What::Unread), [("", 1)], "{id}");
    }
    for id in [
        "ADBE Transform Group",
        "ADBE Mask Parade",
        "ADBE Effect Parade",
        "ADBE Audio Group",
        "ADBE Time Remapping",
        "ADBE Layer Styles",
        "ADBE Material Options Group",
    ] {
        let broken = serde_json::json!({
            "match": id, "name": "Group", "changed": true, "error": "no luck",
        });
        let r = changed(id, Some(broken));
        assert_eq!(told(&r, What::Unread), [("no luck", 1)], "{id}");
    }
}

#[test]
fn files_are_found_again() {
    let dir = std::env::temp_dir().join(format!("mishx-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("footage")).expect("a folder");
    std::fs::write(dir.join("footage/интервью.mov"), b"x").expect("a file");
    let source = read(written().as_bytes()).expect("a project");
    let all = source.wanted(&dir);
    std::fs::remove_dir_all(&dir).expect("gone");
    assert_eq!(all[0].path, dir.join("footage").join("интервью.mov"));
    assert!(all[0].there);
    // A path of Windows, looked for on any system, and two seconds of pictures.
    assert_eq!(all[1].sequence, Some([10, 59]));
    if cfg!(not(windows)) {
        assert_eq!(all[1].path, dir.join("stock/shot_0010.png"));
    }
    assert!(!all[1].there && !all[2].there);
    assert_eq!(all[2].sequence, None);
}

#[test]
fn a_project_goes_beside_what_is_there() {
    let source = read(written().as_bytes()).expect("a project");
    let files = source.wanted(File::new("/nowhere"));
    let files: Vec<_> = files.into_iter().map(|w| (w, None)).collect();
    let mut doc = Doc::new(Project::new());
    for name in ["Old", "New"] {
        let (id, name) = (doc.project().peek_id(), name.to_owned());
        let add = Command::AddFolder {
            id,
            name,
            parent: None,
        };
        doc.apply(add).expect("a folder");
    }
    let into = Id(2);
    let moved = source.convert(doc.project(), Some(into), &files);
    let commands = moved.commands;
    let label = "cmd-import".into();
    doc.apply(Command::Batch { label, commands })
        .expect("one step");
    let (_, main, _) = doc.project().find_comp("Main").expect("the composition");
    assert_eq!(main.parent, Some(into));
    mish_core::validate::project(doc.project()).expect("a project that is as it should be");
}

#[test]
fn damaged_files_end_in_an_answer() {
    let text = written();
    let whole = text.as_bytes();
    assert!(matches!(read(b""), Err(Error::NotOne)));
    assert!(matches!(read(b"{\"v\":\"5.5\"}"), Err(Error::NotOne)));
    let newer = text.replace("\"format\":1", "\"form\":\"x\",\"format\":2");
    assert!(matches!(read(newer.as_bytes()), Err(Error::Newer(2))));
    let end = text.trim_end().rfind('\n').expect("lines");
    assert!(matches!(read(&whole[..=end]), Err(Error::Cut)));
    let less = text.replacen("{\"folder\"", "\n\n{\"mishx\"", 1);
    assert!(matches!(
        read(less.as_bytes()),
        Err(Error::Damaged { line: 4, .. })
    ));
    // A line that is gone is missed.
    let gone: Vec<&str> = text
        .lines()
        .filter(|l| !l.starts_with("{\"folder\""))
        .collect();
    assert!(read(gone.join("\n").as_bytes()).is_err());

    // Whatever is changed in it: an answer, or commands that may be refused.
    let steps = std::env::var("MISH_FUZZ_STEPS")
        .ok()
        .and_then(|s| s.parse().ok());
    let mut seed = 7u64;
    for _ in 0..steps.unwrap_or(400) {
        let mut data = whole.to_vec();
        for _ in 0..3 {
            seed = seed
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            let at = (seed >> 33) as usize % data.len();
            data[at] = b"0179-.e\"[]{},:ntf"[(seed >> 20) as usize % 17];
        }
        let Ok(source) = read(&data) else { continue };
        let files = source.wanted(&PathBuf::from("/nowhere"));
        let files: Vec<_> = files.into_iter().map(|w| (w, None)).collect();
        let moved = source.convert(&Project::new(), None, &files);
        let label = "cmd-import".into();
        let commands = moved.commands;
        let _ = Doc::new(Project::new()).apply(Command::Batch { label, commands });
    }
}
