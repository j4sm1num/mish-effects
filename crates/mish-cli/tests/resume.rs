// SPDX-License-Identifier: GPL-3.0-only
//! A render that was cut off goes on, and the file is the same as one that was made in one go:
//! byte for byte, in every kind of file. And one render that writes several files at once.

use mish_core::command::{Command, LayerRef};
use mish_core::layer::{Layer, LayerKind, props};
use mish_core::project::{CompSettings, Footage, FootageMeta, ItemKind, MotionBlur};
use mish_core::property::path;
use mish_core::time::{FLICKS_PER_SECOND, FrameRate, Time};
use mish_core::value::Value;
use mish_core::{Doc, Id, Project};
use mish_export::{ExportError, Go, How, Output, Report, Wrote, export_all, kind};
use mish_render::Engine;
use std::path::{Path, PathBuf};
use std::process::Command as Proc;
use std::time::{Duration, Instant};

const COMP: Id = Id(1);
/// More than two pieces of a film: a piece is 80 frames of ten a second.
const FRAMES: i64 = 190;

fn have_tools() -> bool {
    let ff = Proc::new("ffmpeg").arg("-version").output();
    let ff = ff.is_ok_and(|o| o.status.success());
    let helper = Path::new(env!("CARGO_BIN_EXE_mish-cli"))
        .with_file_name(format!("mish-media-helper{}", std::env::consts::EXE_SUFFIX))
        .is_file();
    if std::env::var("MISH_REQUIRE_FFMPEG").as_deref() == Ok("1") {
        assert!(ff && helper, "ffmpeg {ff}, helper {helper}");
    }
    ff && helper
}

fn engine() -> Option<Engine> {
    let color = std::sync::Arc::new(mish_color::Ocio::new());
    match Engine::new(mish_gpu::AdapterChoice::Auto, color) {
        Ok(e) => Some(e),
        Err(e) => {
            let required = std::env::var("MISH_REQUIRE_GPU").as_deref() == Ok("1");
            assert!(!required, "MISH_REQUIRE_GPU=1 but {e}");
            None
        }
    }
}

fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("resume-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    dir
}

/// A box that turns and grows over a colour, with a tone that rises.
fn project(dir: &Path) -> Project {
    let tone = dir.join("tone.wav");
    let o = Proc::new("ffmpeg")
        .args(["-y", "-v", "error", "-f", "lavfi", "-i"])
        .arg("aevalsrc=0.3*sin(600*t*(1+t)):s=48000:d=19")
        .arg(&tone)
        .output()
        .expect("ffmpeg");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let mut doc = Doc::new(Project::new());
    let mut apply = |c| doc.apply(c).expect("applies");
    let end = Time(FLICKS_PER_SECOND / 10 * FRAMES);
    apply(Command::AddComp {
        id: COMP,
        name: "Main".into(),
        parent: None,
        settings: CompSettings {
            width: 256,
            height: 144,
            pixel_aspect: [1, 1],
            frame_rate: FrameRate::new(10, 1).expect("a rate"),
            duration: end,
            start_time: Time::ZERO,
            background: [0.1, 0.3, 0.5],
            motion_blur: MotionBlur::default(),
        },
    });
    apply(Command::AddFootage {
        id: Id(2),
        name: "tone".into(),
        parent: None,
        footage: Footage {
            meta: Some(FootageMeta {
                width: 0,
                height: 0,
                frames: 0,
                frame_rate: FrameRate::FPS_25,
                duration: end,
                has_video: false,
                has_audio: true,
                still: false,
                sounds: Vec::new(),
                layers: Vec::new(),
            }),
            ..Footage::file(tone.to_string_lossy())
        },
    });
    let solid = LayerKind::Solid {
        color: [0.9, 0.6, 0.2, 1.0],
        width: 90,
        height: 60,
    };
    for (id, kind) in [(3, LayerKind::Footage { item: Id(2) }), (4, solid)] {
        apply(Command::AddLayer {
            comp: COMP,
            id: Id(id),
            index: 0,
            layer: Box::new(Layer::new("layer", kind, Time::ZERO, end)),
        });
    }
    for (frame, degrees) in [(0, 0.0), (FRAMES, 700.0)] {
        apply(Command::SetKey {
            at: LayerRef {
                comp: COMP,
                layer: Id(4),
            },
            path: path(&[props::TRANSFORM, props::ROTATION_Z]),
            key: mish_core::property::Keyframe::linear(
                Time(FLICKS_PER_SECOND / 10 * frame),
                Value::Scalar(degrees),
                1,
            ),
        });
    }
    doc.project().clone()
}

fn file(dir: &Path, name: &str, codec: &str) -> Output {
    Output {
        out: dir.join(name),
        kind: kind(codec).expect(codec),
        audio: None,
        transparent: None,
    }
}

const ALL: How = How {
    from: 0,
    to: FRAMES,
    hardware: false,
    allow_missing: false,
};

/// Renders, and leaves it for later at that frame, if one is given. Says at which it began.
fn render(
    engine: &mut Engine,
    p: &Project,
    files: &[Output],
    how: &How,
    leave: Option<i64>,
    slow: bool,
) -> (i64, Result<Vec<Report>, ExportError>) {
    let mut began = None;
    let mut go = |done: i64, _| {
        began.get_or_insert(done);
        if slow {
            std::thread::sleep(Duration::from_millis(270));
        }
        if leave.is_some_and(|at| done >= at) {
            Go::Leave
        } else {
            Go::On
        }
    };
    let r = export_all(engine, p, COMP, files, how, &mut go);
    (began.unwrap_or(-1), r)
}

fn left(r: Result<Vec<Report>, ExportError>) {
    assert!(matches!(r, Err(ExportError::Stopped)), "{r:?}");
}

/// Files of a folder and what is in them, without the tone.
fn all(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut all: Vec<_> = std::fs::read_dir(dir)
        .expect("dir")
        .flatten()
        .filter(|e| e.file_name() != "tone.wav")
        .map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let bytes = std::fs::read(e.path());
            (
                name.clone(),
                bytes.unwrap_or_else(|e| panic!("{name}: {e}")),
            )
        })
        .collect();
    all.sort();
    all
}

fn assert_same(a: &Path, b: &Path, files: usize) {
    let (a, b) = (all(a), all(b));
    let names = |v: &[(String, Vec<u8>)]| v.iter().map(|f| f.0.clone()).collect::<Vec<_>>();
    assert_eq!(names(&a), names(&b));
    assert_eq!(a.len(), files);
    for (a, b) in a.iter().zip(&b) {
        assert!(a.1 == b.1, "{} differs", a.0);
    }
}

/// Every way a file is made, in one render that is left in the first piece, in the second, and
/// in the last.
#[test]
fn a_render_that_was_left_goes_on_and_gives_the_same_files() {
    let (true, Some(mut engine)) = (have_tools(), engine()) else {
        return;
    };
    let (src, one, parts) = (folder("src"), folder("one"), folder("parts"));
    let p = project(&src);
    let files = |dir: &Path| {
        [
            file(dir, "a.mp4", "h264"),
            file(dir, "b.mov", "prores422"),
            file(dir, "c.gif", "gif"),
            file(dir, "d.png", "png"),
            file(dir, "e.exr", "exrlayers"),
            file(dir, "f.wav", "wav"),
        ]
    };
    let (_, r) = render(&mut engine, &p, &files(&one), &ALL, None, false);
    let wrote: Vec<Wrote> = r.expect("whole").into_iter().map(|r| r.wrote).collect();
    assert_eq!(wrote.len(), 6);
    assert!(matches!(&wrote[0], Wrote::Movie { frames: FRAMES, audio: Some(a), .. } if a == "aac"));
    assert_eq!(wrote[3], Wrote::Frames(FRAMES));
    assert_eq!(wrote[5], Wrote::Sound { seconds: 19.0 });

    for at in [30, 100, 185] {
        left(render(&mut engine, &p, &files(&parts), &ALL, Some(at), false).1);
        assert!(!parts.join("a.mp4").exists());
    }
    render(&mut engine, &p, &files(&parts), &ALL, None, false)
        .1
        .expect("the rest");
    assert_same(&one, &parts, 4 + 2 * FRAMES as usize);
}

/// A film alone goes on with its piece, and with the very frame if frames take long.
#[test]
fn no_frame_that_took_long_is_drawn_twice() {
    let (true, Some(mut engine)) = (have_tools(), engine()) else {
        return;
    };
    let (src, one, parts) = (folder("slow-src"), folder("slow-one"), folder("slow"));
    let p = project(&src);
    let how = How { to: 95, ..ALL };
    let films = |dir: &Path| [file(dir, "a.mp4", "h264")];
    render(&mut engine, &p, &films(&one), &how, None, false)
        .1
        .expect("whole");
    left(render(&mut engine, &p, &films(&parts), &how, Some(90), false).1);
    let (began, r) = render(&mut engine, &p, &films(&parts), &how, Some(86), true);
    left(r);
    assert_eq!(began, 80, "the first piece is finished");
    let (began, r) = render(&mut engine, &p, &films(&parts), &how, None, false);
    r.expect("the rest");
    // Those that were on their way when it ended may not have got there.
    assert!((84..=86).contains(&began), "{began}");
    assert_same(&one, &parts, 1);
}

/// What was kept belongs to one render: of a changed project, or to another range, all is anew.
#[test]
fn another_render_to_the_same_name_begins_anew() {
    let (true, Some(mut engine)) = (have_tools(), engine()) else {
        return;
    };
    let (src, one, parts) = (folder("new-src"), folder("new-one"), folder("new"));
    let p = project(&src);
    let pictures = |dir: &Path| [file(dir, "d.png", "png")];
    let how = How { to: 20, ..ALL };
    left(render(&mut engine, &p, &pictures(&parts), &how, Some(10), false).1);
    let mut doc = Doc::new(p.clone());
    let Some(ItemKind::Comp(c)) = p.items.get(&COMP).map(|i| &i.kind) else {
        panic!("a composition");
    };
    let settings = CompSettings {
        background: [0.5, 0.1, 0.1],
        ..c.settings.clone()
    };
    let other = Command::SetCompSettings {
        comp: COMP,
        settings,
    };
    doc.apply(other).expect("applies");
    let (began, r) = render(
        &mut engine,
        doc.project(),
        &pictures(&parts),
        &how,
        None,
        false,
    );
    r.expect("whole");
    assert_eq!(began, 0);
    render(
        &mut engine,
        doc.project(),
        &pictures(&one),
        &how,
        None,
        false,
    )
    .1
    .expect("whole");
    assert_same(&one, &parts, 20);
}

/// The program is killed in the middle of it, as a crash or a cut of power would.
#[test]
fn a_render_that_was_killed_goes_on() {
    if !have_tools() || engine().is_none() {
        return;
    }
    let (src, one, parts) = (folder("kill-src"), folder("kill-one"), folder("kill"));
    let at = src.join("p.mish");
    mish_project::save(&project(&src), &at).expect("saved");
    let cli = |dir: &Path| {
        let mut c = Proc::new(env!("CARGO_BIN_EXE_mish-cli"));
        c.args(["export", "--comp", "Main", "--no-hardware", "--codec"])
            .args(["prores422", "--project"])
            .arg(&at)
            .arg("--out")
            .arg(dir.join("a.mov"));
        c
    };
    assert!(cli(&one).status().expect("runs").success());
    let mut child = cli(&parts).spawn().expect("runs");
    let piece = parts.join("a.mov.rendering").join("0000000.mov");
    let start = Instant::now();
    while !piece.is_file() && start.elapsed() < Duration::from_secs(60) {
        std::thread::sleep(Duration::from_millis(1));
    }
    child.kill().expect("killed");
    child.wait().expect("ended");
    assert!(piece.is_file(), "it had begun");
    assert!(!parts.join("a.mov").exists(), "and was not done");
    // The helper notices that nobody is there, and lets go of its file.
    let start = Instant::now();
    while !cli(&parts).status().expect("runs").success() {
        assert!(start.elapsed() < Duration::from_secs(20), "goes on");
        std::thread::sleep(Duration::from_millis(100));
    }
    assert_same(&one, &parts, 1);
}

/// An encoder of the graphics card that breaks down costs its piece and not the render. If it does
/// so again and again, the processor makes the film.
#[cfg(debug_assertions)]
#[test]
fn a_render_goes_on_when_the_encoder_breaks_down() {
    if !have_tools() || engine().is_none() {
        return;
    }
    let src = folder("card-src");
    let at = src.join("p.mish");
    mish_project::save(&project(&src), &at).expect("saved");
    // `card` has a line for every piece that is begun on the card: where it fails, if it does.
    let export = |name: &str, card: &str, more: &[&str]| {
        let (dir, list) = (folder(&format!("card-{name}")), src.join(name));
        std::fs::write(&list, card).expect("written");
        let o = Proc::new(env!("CARGO_BIN_EXE_mish-cli"))
            .args(["export", "--comp", "Main", "--codec", "h264", "--project"])
            .arg(&at)
            .arg("--out")
            .arg(dir.join("a.mp4"))
            .args(more)
            .env("MISH_MEDIA_HELPER_FAILING_CARD", &list)
            .output()
            .expect("runs");
        let said = String::from_utf8_lossy(&o.stderr).into_owned();
        assert!(o.status.success(), "{name}: {said}");
        let left = std::fs::read_to_string(&list).expect("the list");
        (dir, said, left)
    };
    let (whole, said, _) = export("none", "", &["--no-hardware"]);
    let by = |who: &str| format!("{FRAMES} frames with {who}");
    assert!(said.contains(&by("lib")), "{said}");

    // Three pieces, and the second one twice: the first one is not made again.
    let (dir, said, left) = export("once", "well\n5\nwell\nwell\nrest", &[]);
    assert!(said.contains(&by("failing_card")), "{said}");
    assert_eq!(left, "rest");
    assert_same(&whole, &dir, 1);

    // The same if it does not open for a moment.
    let (dir, said, left) = export("closed", "well\nclosed\nwell\nwell\nrest", &[]);
    assert!(said.contains(&by("failing_card")), "{said}");
    assert_eq!(left, "rest");
    assert_same(&whole, &dir, 1);

    // It is not tried for ever: neither if it always fails in the second piece, nor if it does not
    // open now and then, which throws away the first one and begins anew.
    for (name, again) in [("always", "5\n"), ("in-turn", "5\n5\nclosed\nwell\n")] {
        let card = format!("well\n{}", again.repeat(20));
        let (dir, said, left) = export(name, &card, &[]);
        assert!(said.contains(&by("lib")), "{name}: {said}");
        assert!(!left.is_empty(), "{name}: until the list was at its end");
        assert_same(&whole, &dir, 1);
    }
}
