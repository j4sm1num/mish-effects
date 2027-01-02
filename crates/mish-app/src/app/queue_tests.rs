// SPDX-License-Identifier: GPL-3.0-only
//! What the render queue says about how a render went: in the language of the window, also
//! when that is changed later.

use super::scenario::{Folder, ready, wait};
use super::{Launch, MishApp};
use crate::i18n::Lang;
use crate::queue::{Concern, Failure, Preset, State};
use crate::session::Session;
use egui::Shape;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use mish_core::layer::LayerKind;
use mish_core::project::{CompSettings, Footage, MotionBlur};
use mish_core::property::Expression;
use mish_core::{Command, FrameRate, Id, Layer, LayerRef, Time};
use mish_export::{Broken, ExportError, Report, Unread, Warning, Wrote};
use mish_project::store::Store;
use std::path::Path;
use std::time::Duration;

type Window = Harness<'static, MishApp>;

const GOOD: Id = Id(1);
const WRONG: Id = Id(2);
const LOST: Id = Id(3);

pub(crate) fn settings() -> CompSettings {
    CompSettings {
        width: 64,
        height: 48,
        pixel_aspect: [1, 1],
        frame_rate: FrameRate::FPS_25,
        duration: Time(mish_core::time::FLICKS_PER_SECOND),
        start_time: Time::ZERO,
        background: [0.1, 0.2, 0.3],
        motion_blur: MotionBlur::default(),
    }
}

fn comp(s: &mut Session, id: Id, name: &str) {
    let settings = settings();
    let name = name.into();
    let add = Command::AddComp {
        id,
        name,
        parent: None,
        settings,
    };
    assert!(s.apply_in(add, None));
}

fn window(lang: Lang) -> Window {
    window_in(lang, None)
}

/// With what earlier windows left in that folder.
fn window_in(lang: Lang, store: Option<&Path>) -> Window {
    let store = store.map(|d| Store::new(d.to_path_buf()));
    let mut s = Session::untitled();
    comp(&mut s, GOOD, "Good");
    comp(&mut s, WRONG, "Wrong");
    comp(&mut s, LOST, "Lost");
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .with_max_steps(20)
        .build_eframe(|cc| {
            MishApp::new(
                cc,
                Launch {
                    session: Some(s),
                    adapter: "test".into(),
                    lang: Some(lang),
                    store,
                    ..Launch::default()
                },
            )
        });
    h.run_steps(8);
    h.get_by_label(crate::i18n::tr_in(lang, "panel-render-queue"))
        .click();
    h.run_steps(4);
    h
}

fn texts(s: &Shape, out: &mut Vec<String>) {
    match s {
        Shape::Vec(all) => all.iter().for_each(|s| texts(s, out)),
        Shape::Text(t) => out.push(t.galley.text().to_owned()),
        _ => {}
    }
}

/// All that is written in the window.
fn written(h: &Window) -> Vec<String> {
    let mut all = Vec::new();
    h.output()
        .shapes
        .iter()
        .for_each(|s| texts(&s.shape, &mut all));
    all
}

fn assert_said(h: &Window, all: &[&str]) {
    let said = written(h);
    for want in all {
        assert!(said.iter().any(|s| s == want), "no {want:?} in {said:?}");
    }
}

fn unread() -> Vec<Unread> {
    ["a.mov", "b.png"]
        .map(|name| Unread {
            name: name.into(),
            why: "media helper stopped: gone".into(),
        })
        .into()
}

fn broken(message: &str) -> Warning {
    Warning::Expression(Broken {
        comp: "Main".into(),
        layer: "Title".into(),
        problem: mish_expr::Problem {
            comp: GOOD,
            layer: Id(9),
            path: vec!["opacity".into()],
            message: message.into(),
            place: None,
        },
        line: format!("expression in \"Main\": {message}"),
    })
}

/// The states of renders that ended in every way there is.
fn ends() -> Vec<State> {
    let done = |wrote, warnings| State::Done(Report { wrote, warnings });
    let film = Wrote::Movie {
        frames: 21,
        video: "h264".into(),
        audio: Some("aac".into()),
    };
    let failed = |e: ExportError| State::Failed(Failure::of(e));
    let full = || std::io::Error::from(std::io::ErrorKind::StorageFull);
    vec![
        done(film, vec![]),
        done(Wrote::Frames(5), vec![broken("x is not defined")]),
        done(Wrote::Frames(2), vec![broken("x"), broken("y")]),
        done(
            Wrote::Sound { seconds: 1.5 },
            vec![Warning::Without(unread())],
        ),
        failed(ExportError::Missing {
            files: unread(),
            frame: Some(7),
        }),
        failed(full().into()),
        failed(ExportError::Unnamed {
            out: "film.mp4".into(),
            kept: "film.part-1.mp4".into(),
            error: std::io::ErrorKind::PermissionDenied.into(),
        }),
        failed(ExportError::NoComp),
        State::Failed(Failure::Crashed),
        State::Stopped,
    ]
}

const RU: [&str; 10] = [
    "Готово: 21 кадр, h264 + aac",
    "Готово: 5 кадров. Не работает 1 выражение",
    "Готово: 2 кадра. Не работают 2 выражения",
    "Готово: 1.5 с звука. Отрендерено без футажа, который не удалось прочитать: a.mov, b.png",
    "Ошибка: не удалось прочитать футаж: a.mov, b.png",
    "Ошибка: на диске нет места",
    "Ошибка: нет доступа; готовое лежит в film.part-1.mp4",
    "Ошибка: этой композиции больше нет в проекте",
    "Ошибка: рендер неожиданно прервался",
    "Остановлено",
];

const EN: [&str; 10] = [
    "Done: 21 frames, h264 + aac",
    "Done: 5 frames. 1 expression does not work",
    "Done: 2 frames. 2 expressions do not work",
    "Done: 1.5 s of sound. Rendered without footage that cannot be read: a.mov, b.png",
    "Failed: some footage cannot be read: a.mov, b.png",
    "Failed: there is no space left on the disk",
    "Failed: access is denied; what was rendered is in film.part-1.mp4",
    "Failed: the composition is no longer in the project",
    "Failed: the render ended unexpectedly",
    "Stopped",
];

#[test]
fn how_renders_went_is_said_in_the_language_of_the_window() {
    let mut h = window(Lang::Ru);
    for (n, state) in ends().into_iter().enumerate() {
        let q = &mut h.state_mut().queue;
        q.items.clear();
        q.add(GOOD, "Good".into(), "good.mp4".into(), [0, 21]);
        q.items[0].state = state;
        for (lang, want) in [(Lang::Ru, RU[n]), (Lang::En, EN[n])] {
            // What was said before changes with the language.
            h.state_mut().settings.language = Some(lang);
            h.run_steps(4);
            assert_said(&h, &[want]);
        }
    }
}

/// The expressions that did not work are named under the pointer.
#[test]
fn a_render_with_a_broken_expression_names_it_under_the_pointer() {
    let mut h = window(Lang::Ru);
    let q = &mut h.state_mut().queue;
    q.add(GOOD, "Good".into(), "good.mp4".into(), [0, 5]);
    q.items[0].state = ends().swap_remove(1);
    h.run_steps(4);
    let mut at = None;
    for s in &h.output().shapes {
        if let Shape::Text(t) = &s.shape
            && t.galley.text() == RU[1]
        {
            at = Some(t.visual_bounding_rect().center());
        }
    }
    h.hover_at(at.expect("the line about it"));
    std::thread::sleep(Duration::from_millis(600));
    h.run_steps(8);
    let want = format!("{}\nTitle (Main): x is not defined", RU[1]);
    assert_said(&h, &[&want]);
}

/// The same with real renders: one that goes well, one with an expression that does not work,
/// and one whose footage is gone.
#[test]
fn real_renders_tell_how_they_went() {
    let _turn = super::viewer_tests::gpu_turn();
    if !ready() {
        return;
    }
    let dir = Folder::new("mish-queue");
    let mut h = window(Lang::Ru);
    let s = h.state_mut().session.as_mut().expect("session");
    let end = Time(mish_core::time::FLICKS_PER_SECOND);
    let item = Id(10);
    let footage = Footage::file(dir.join("gone.mp4").to_string_lossy());
    let add = Command::AddFootage {
        id: item,
        name: "gone.mp4".into(),
        parent: None,
        footage,
    };
    assert!(s.apply_in(add, None));
    let solid = LayerKind::Solid {
        color: [1.0; 4],
        width: 32,
        height: 24,
    };
    for (comp, id, name, kind) in [
        (WRONG, Id(11), "Title", solid),
        (LOST, Id(12), "Clip", LayerKind::Footage { item }),
    ] {
        let layer = Box::new(Layer::new(name, kind, Time::ZERO, end));
        let add = Command::AddLayer {
            comp,
            id,
            index: 0,
            layer,
        };
        assert!(s.apply_in(add, None));
    }
    let write = Command::SetExpression {
        at: LayerRef {
            comp: WRONG,
            layer: Id(11),
        },
        path: mish_core::property::path(&["transform", "opacity"]),
        expression: Some(Expression::new("nothing.at.all")),
    };
    assert!(s.apply_in(write, None));
    let project = s.doc.project().clone();

    let q = &mut h.state_mut().queue;
    for (comp, name) in [(GOOD, "good"), (WRONG, "wrong"), (LOST, "lost")] {
        let out = dir.join(format!("{name}.png"));
        q.add(comp, name.into(), out, [0, 5]);
    }
    q.start(&project);
    wait(&mut h, Duration::from_secs(120), |a| !a.queue.rendering());
    let states: Vec<_> = h.state().queue.items.iter().map(|i| &i.state).collect();
    assert!(matches!(states[0], State::Done(_)), "{states:?}");

    for (lang, want) in [
        (
            Lang::Ru,
            [
                "Готово: 5 кадров",
                "Готово: 5 кадров. Не работает 1 выражение",
                "Ошибка: не удалось прочитать футаж: gone.mp4",
            ],
        ),
        (
            Lang::En,
            [
                "Done: 5 frames",
                "Done: 5 frames. 1 expression does not work",
                "Failed: some footage cannot be read: gone.mp4",
            ],
        ),
    ] {
        h.state_mut().settings.language = Some(lang);
        h.run_steps(4);
        assert_said(&h, &want);
    }
    assert!(dir.join("good_00004.png").is_file());
}

fn click(h: &mut Window, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(4);
}

/// So many that there is time to do something meanwhile.
const MANY: i64 = 1500;

/// Make a composition so many frames long.
fn lasts(h: &mut Window, comp: Id, frames: i64) {
    let mut settings = settings();
    settings.duration = settings.frame_rate.frame_to_time(frames);
    let s = h.state_mut().session.as_mut().expect("session");
    assert!(s.apply_in(Command::SetCompSettings { comp, settings }, None));
}

fn frames_done(h: &Window) -> i64 {
    match h.state().queue.items[0].state {
        State::Rendering { done, .. } => done,
        _ => -1,
    }
}

fn until_drawn(h: &mut Window, frames: i64) {
    wait(h, Duration::from_secs(120), |a| {
        let s = &a.queue.items[0].state;
        matches!(s, State::Rendering { done, .. } if *done >= frames) || !a.queue.rendering()
    });
    assert!(
        h.state().queue.rendering(),
        "{:?}",
        h.state().queue.items[0].state
    );
}

/// Two files from one render, by a template that was saved for an earlier one; it waits when it is
/// told to, and the log says what happened.
#[test]
fn one_render_writes_the_files_of_a_template_and_waits_when_told() {
    let _turn = super::viewer_tests::gpu_turn();
    if !ready() {
        return;
    }
    let dir = Folder::new("mish-queue-template");
    let mut h = window_in(Lang::En, Some(&dir.join("data")));
    let q = &mut h.state_mut().queue;
    q.add(GOOD, "First".into(), dir.join("first.mp4"), [0, 5]);
    h.run_steps(4);
    click(&mut h, "Write one more file from the same render");
    let item = &mut h.state_mut().queue.items[0];
    assert_eq!(item.files.len(), 2);
    item.set_preset(1, Preset::named("png").expect("known"));
    h.run_steps(2);
    click(&mut h, "Templates");
    h.get_by_label("Name of the template").focus();
    h.run_steps(2);
    h.get_by_label("Name of the template")
        .type_text("Film and stills");
    h.run_steps(4);
    click(&mut h, "Save These Formats as a Template");
    let saved = h.state().settings.render_templates.clone();
    assert_eq!(saved.len(), 1);
    assert_eq!(saved[0].name, "Film and stills");
    h.key_press(egui::Key::Escape);
    h.run_steps(4);

    lasts(&mut h, GOOD, MANY);
    let q = &mut h.state_mut().queue;
    let first = q.items[0].id;
    q.remove(first);
    q.add(GOOD, "Second".into(), dir.join("second.mov"), [0, MANY]);
    h.run_steps(4);
    click(&mut h, "Templates");
    click(&mut h, "Film and stills");
    let names: Vec<_> = (h.state().queue.items[0].files.iter())
        .map(|f| f.out.file_name().expect("a name").to_os_string())
        .collect();
    assert_eq!(names, ["second.mp4", "second.png"]);

    click(&mut h, "Render");
    until_drawn(&mut h, 5);
    click(&mut h, "Pause");
    // The frame that was being drawn may still come.
    std::thread::sleep(Duration::from_millis(300));
    h.run_steps(4);
    let at = frames_done(&h);
    std::thread::sleep(Duration::from_millis(400));
    h.run_steps(4);
    assert_eq!(frames_done(&h), at, "it waits");
    assert!(h.state().queue.paused() && !h.state().queue.busy());
    assert_said(&h, &[&format!("Paused: {at} of {MANY} frames")]);
    click(&mut h, "Go On");
    wait(&mut h, Duration::from_secs(180), |a| !a.queue.rendering());
    let state = &h.state().queue.items[0].state;
    assert!(matches!(state, State::Done(_)), "{state:?}");
    assert!(dir.join("second.mp4").is_file());
    assert!(dir.join(format!("second_{:05}.png", MANY - 1)).is_file());
    click(&mut h, "Log");
    let log = written(&h).join("\n");
    let started = format!(
        "Second: started, frames 0–{} → second.mp4, second.png",
        MANY - 1
    );
    assert!(log.contains(&started), "{log}");
    assert!(log.contains("Second: Done: "), "{log}");
}

/// The window closes in the middle of a render, and the next one goes on with it, also when
/// another project is open there.
#[test]
fn a_render_that_was_cut_off_is_in_the_next_window() {
    let _turn = super::viewer_tests::gpu_turn();
    if !ready() {
        return;
    }
    let dir = Folder::new("mish-queue-cut");
    let data = dir.join("data");
    let mut h = window_in(Lang::En, Some(&data));
    lasts(&mut h, GOOD, MANY);
    let q = &mut h.state_mut().queue;
    q.add(GOOD, "Good".into(), dir.join("film.mp4"), [0, MANY]);
    h.run_steps(4);
    click(&mut h, "Render");
    until_drawn(&mut h, 450);
    drop(h);
    assert!(!dir.join("film.mp4").exists());
    assert!(dir.join("film.mp4.rendering").is_dir());

    let mut h = window_in(Lang::En, Some(&data));
    wait(&mut h, Duration::from_secs(20), |a| {
        !a.queue.items.is_empty()
    });
    h.run_steps(4);
    assert_said(&h, &["Good", "Cut off; goes on where it was"]);
    h.state_mut().session = None;
    click(&mut h, "Render");
    until_drawn(&mut h, 1);
    let at = frames_done(&h);
    assert!(at >= 400, "two pieces are there already: {at}");
    wait(&mut h, Duration::from_secs(120), |a| !a.queue.rendering());
    let state = &h.state().queue.items[0].state;
    assert!(
        matches!(state, State::Done(r) if matches!(r.wrote, Wrote::Movie { frames: MANY, .. })),
        "{state:?}"
    );
    assert!(dir.join("film.mp4").is_file());
    assert!(!dir.join("film.mp4.rendering").exists());
    drop(h);
    let mut h = window_in(Lang::En, Some(&data));
    std::thread::sleep(Duration::from_millis(300));
    h.run_steps(4);
    assert!(h.state().queue.items.is_empty(), "it is over");
}

/// Taken out of the queue, a render that was cut off leaves nothing.
#[test]
fn a_render_that_was_cut_off_can_be_given_up() {
    let _turn = super::viewer_tests::gpu_turn();
    if !ready() {
        return;
    }
    let dir = Folder::new("mish-queue-up");
    let data = dir.join("data");
    let mut h = window_in(Lang::En, Some(&data));
    lasts(&mut h, GOOD, MANY);
    let q = &mut h.state_mut().queue;
    q.add(GOOD, "Good".into(), dir.join("film.mp4"), [0, MANY]);
    h.run_steps(4);
    click(&mut h, "Render");
    until_drawn(&mut h, 250);
    drop(h);
    assert!(dir.join("film.mp4.rendering").is_dir());
    let mut h = window_in(Lang::En, Some(&data));
    wait(&mut h, Duration::from_secs(20), |a| {
        !a.queue.items.is_empty()
    });
    h.run_steps(4);
    click(&mut h, "Remove from the queue");
    assert!(h.state().queue.items.is_empty());
    assert!(!dir.join("film.mp4.rendering").exists());
    let notes = std::fs::read_dir(data.join("renders"))
        .expect("dir")
        .flatten();
    let notes = notes.filter(|e| e.path().extension().is_some_and(|e| e == "json"));
    assert_eq!(notes.count(), 0);
}

/// Before the start it is said what is missing, and nothing begins until that is answered.
#[test]
fn what_is_missing_is_said_before_the_start() {
    let _turn = super::viewer_tests::gpu_turn();
    if !ready() {
        return;
    }
    let dir = Folder::new("mish-queue-before");
    let mut h = window(Lang::En);
    let s = h.state_mut().session.as_mut().expect("session");
    let end = Time(mish_core::time::FLICKS_PER_SECOND);
    let add = Command::AddFootage {
        id: Id(10),
        name: "gone.mp4".into(),
        parent: None,
        footage: Footage::file(dir.join("gone.mp4").to_string_lossy()),
    };
    assert!(s.apply_in(add, None));
    let layers = [
        Layer::new("Clip", LayerKind::Footage { item: Id(10) }, Time::ZERO, end),
        Layer::text("Title", "Title", "No Such Face", 20.0, Time::ZERO, end),
    ];
    for (id, layer) in (11..).zip(layers) {
        let add = Command::AddLayer {
            comp: LOST,
            id: Id(id),
            index: 0,
            layer: Box::new(layer),
        };
        assert!(s.apply_in(add, None));
    }
    let q = &mut h.state_mut().queue;
    q.add(LOST, "Lost".into(), dir.join("lost.png"), [0, 3]);
    wait(&mut h, Duration::from_secs(60), |a| {
        !a.gone.fonts().is_empty()
    });
    h.run_steps(4);
    click(&mut h, "Render");
    let files = "These files are missing, and their layers will be empty: gone.mp4";
    let fonts = "These fonts are missing, and others will stand in: No Such Face";
    assert_said(&h, &["Before it starts", files, fonts]);
    assert!(!h.state().queue.rendering());
    click(&mut h, "Not Now");
    assert!(h.state().queue.concerns.is_empty() && !h.state().queue.rendering());
    click(&mut h, "Render");
    click(&mut h, "Render Anyway");
    wait(&mut h, Duration::from_secs(120), |a| !a.queue.rendering());
    let state = &h.state().queue.items[0].state;
    let State::Done(r) = state else {
        panic!("{state:?}");
    };
    assert!(matches!(&r.warnings[..], [Warning::Without(f)] if f[0].name == "gone.mp4"));

    // A film of some years does not fit on a disk.
    lasts(&mut h, GOOD, 1 << 34);
    let q = &mut h.state_mut().queue;
    q.items.clear();
    q.add(GOOD, "Long".into(), dir.join("long.exr"), [0, 1 << 34]);
    h.run_steps(4);
    click(&mut h, "Render");
    let said = written(&h);
    let room = |s: &String| s.starts_with("The disk may not have enough room: about ");
    assert!(said.iter().any(room), "{said:?}");
    assert!(!h.state().queue.rendering());
}

/// A render waits for the project it was made for, whatever is opened meanwhile: the numbers of
/// compositions begin anew in every project.
#[test]
fn a_waiting_render_stays_with_its_project() {
    let _turn = super::viewer_tests::gpu_turn();
    if !ready() {
        return;
    }
    let dir = Folder::new("mish-queue-project");
    let mut h = window(Lang::En);
    let out = dir.join("good.png");
    h.state_mut().queue.add(GOOD, "Good".into(), out, [0, 1]);
    let other = {
        let mut s = Session::untitled();
        comp(&mut s, GOOD, "Another");
        let solid = LayerKind::Solid {
            color: [1.0; 4],
            width: 64,
            height: 48,
        };
        let layer = Layer::new("white", solid, Time::ZERO, settings().duration);
        let add = Command::AddLayer {
            comp: GOOD,
            id: Id(50),
            index: 0,
            layer: Box::new(layer),
        };
        assert!(s.apply_in(add, None));
        s
    };
    h.state_mut().replace_session(other);
    h.run_steps(4);
    click(&mut h, "Render");
    wait(&mut h, Duration::from_secs(120), |a| !a.queue.rendering());
    let state = &h.state().queue.items[0].state;
    assert!(matches!(state, State::Done(_)), "{state:?}");
    let px = image::open(dir.join("good_00000.png")).expect("the file");
    let px = px.into_rgba8().get_pixel(60, 40).0;
    assert!(
        px[0] < 60,
        "the background of its own composition, not {px:?}"
    );
    // Once more it is the same again, and not called cut off.
    h.state_mut().queue.items[0].again();
    assert!(matches!(h.state().queue.items[0].state, State::Queued));
}

/// Opened again, a project has its renders back: what is changed then is in them.
#[test]
fn a_render_follows_its_project_when_that_is_opened_again() {
    let dir = Folder::new("mish-queue-home");
    let home = dir.join("monday.mish");
    let mut h = window(Lang::En);
    let named = |path: Option<std::path::PathBuf>| {
        let mut s = Session::untitled();
        comp(&mut s, GOOD, "Good");
        s.path = path;
        s
    };
    h.state_mut().replace_session(named(Some(home.clone())));
    let q = &mut h.state_mut().queue;
    q.items.clear();
    q.add(GOOD, "Good".into(), "good.png".into(), [0, 25]);
    // A composition that the file does not have: it was never saved.
    q.add(WRONG, "New".into(), "new.png".into(), [0, 25]);
    let s = h.state_mut().session.as_mut().expect("session");
    comp(s, WRONG, "New");
    h.state_mut().replace_session(named(None));
    h.run_steps(2);
    lasts(&mut h, GOOD, 5);
    let frames = |h: &Window, n: usize| {
        let open = h.state().session.as_ref().expect("session");
        h.state().queue.items[n].frames(Some(open.doc.project()))
    };
    assert_eq!(
        frames(&h, 0),
        [0, 25],
        "the other project is none of its business"
    );
    h.state_mut().replace_session(named(Some(home)));
    h.run_steps(2);
    lasts(&mut h, GOOD, 7);
    assert_eq!(frames(&h, 0), [0, 7], "it is the open one again");
    assert_eq!(
        frames(&h, 1),
        [0, 25],
        "it keeps the composition that it had"
    );
}

/// Files that a render of another project lacks are named before it starts, too.
#[test]
fn what_a_render_of_another_project_lacks_is_said_before_it_starts() {
    let mut h = window(Lang::En);
    let s = h.state_mut().session.as_mut().expect("session");
    let add = Command::AddFootage {
        id: Id(10),
        name: "gone.mp4".into(),
        parent: None,
        footage: Footage::file("/nowhere/gone.mp4"),
    };
    assert!(s.apply_in(add, None));
    let end = settings().duration;
    let layer = Layer::new("gone", LayerKind::Footage { item: Id(10) }, Time::ZERO, end);
    let add = Command::AddLayer {
        comp: LOST,
        id: Id(11),
        index: 0,
        layer: Box::new(layer),
    };
    assert!(s.apply_in(add, None));
    let q = &mut h.state_mut().queue;
    q.add(LOST, "Lost".into(), "lost.png".into(), [0, 3]);
    h.state_mut().replace_session(Session::untitled());
    h.run_steps(4);
    click(&mut h, "Render");
    assert_said(&h, &["Before it starts"]);
    assert!(written(&h).iter().any(|s| s.contains("gone.mp4")));
    assert!(!h.state().queue.rendering());
}

/// A proxy takes the place of a file that is missing there as well, and that is said.
#[test]
fn a_render_of_another_project_says_that_it_takes_proxies() {
    let mut h = window(Lang::En);
    let here = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml");
    let s = h.state_mut().session.as_mut().expect("session");
    let end = settings().duration;
    for (i, (name, proxy)) in [("light", here), ("neither", "/nowhere/small.mov")]
        .into_iter()
        .enumerate()
    {
        let item = Id(10 + i as u64);
        let mut footage = Footage::file("/nowhere/gone.mp4");
        (footage.proxy, footage.use_proxy) = (Some(proxy.into()), true);
        let add = Command::AddFootage {
            id: item,
            name: name.into(),
            parent: None,
            footage,
        };
        assert!(s.apply_in(add, None));
        let add = Command::AddLayer {
            comp: LOST,
            id: Id(20 + i as u64),
            index: 0,
            layer: Box::new(Layer::new(
                name,
                LayerKind::Footage { item },
                Time::ZERO,
                end,
            )),
        };
        assert!(s.apply_in(add, None));
    }
    let q = &mut h.state_mut().queue;
    q.add(LOST, "Lost".into(), "lost.png".into(), [0, 3]);
    h.state_mut().replace_session(Session::untitled());
    let said = h.state().queue.look(None, &crate::gone::Gone::default());
    let has = |c| said.contains(&c);
    assert!(has(Concern::Proxies(vec!["light".into()])), "{said:?}");
    assert!(has(Concern::Files(vec!["neither".into()])), "{said:?}");
}

/// The queue renders what the composition has now, and says what that is.
#[test]
fn the_frames_of_a_render_follow_its_composition() {
    let mut h = window(Lang::En);
    let id = {
        let q = &mut h.state_mut().queue;
        let id = q.add(GOOD, "Good".into(), "good.png".into(), [5, 25]);
        q.items[0].rate = Some(FrameRate::FPS_25);
        id
    };
    let set = |h: &mut Window, change: &dyn Fn(&mut CompSettings)| {
        let mut settings = settings();
        change(&mut settings);
        let s = h.state_mut().session.as_mut().expect("session");
        let set = Command::SetCompSettings {
            comp: GOOD,
            settings,
        };
        assert!(s.apply_in(set, None));
        h.run_steps(4);
    };
    h.run_steps(4);
    assert_said(&h, &["frames 5–24"]);
    // Twice as many frames in the same time.
    set(&mut h, &|s| {
        s.frame_rate = FrameRate::new(50, 1).expect("a rate")
    });
    assert_said(&h, &["frames 10–49"]);
    // The last frame is not lost where the numbers do not come out even: a second has 23.976.
    set(&mut h, &|s| s.frame_rate = FrameRate::FPS_23_976);
    assert_said(&h, &["frames 4–22"]);
    // Shorter: what is left of it.
    set(&mut h, &|s| s.duration = s.frame_rate.frame_to_time(8));
    assert_said(&h, &["frames 5–7"]);
    // Nothing is left, so it does not start.
    set(&mut h, &|s| s.duration = s.frame_rate.frame_to_time(5));
    assert_said(&h, &["The composition ends before these frames"]);
    let open = h.state().session.as_ref().expect("session");
    assert!(!h.state().queue.can_start(open.doc.project()));
    assert_eq!(h.state().queue.items[0].id, id);
}
