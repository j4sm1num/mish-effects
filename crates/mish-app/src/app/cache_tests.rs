// SPDX-License-Identifier: GPL-3.0-only
//! The cache of finished frames in a window drawn on the GPU: what was shown is marked in
//! the timeline, is there after a restart with the same pixels, and goes when it is told to.
//!
//! Needs a GPU; without one it skips, unless MISH_REQUIRE_GPU=1.

use super::viewer_tests::{gpu, shown_key, wait};
use super::{Launch, MishApp};
use crate::cache_bar::Mark;
use crate::i18n::Lang;
use crate::session::Session;
use egui_kittest::kittest::Queryable;
use egui_kittest::{Harness, HarnessBuilder};
use mish_core::layer::{Layer, LayerKind, props};
use mish_core::project::{CompSettings, Footage, FootageMeta, MotionBlur};
use mish_core::property::path;
use mish_core::time::{FLICKS_PER_SECOND, FrameRate};
use mish_core::{Command, Id, Keyframe, LayerRef, Time, Value};
use mish_render::Place;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const COMP: Id = Id(1);
/// How long something may take before it counts as stuck. These tests are about what is drawn,
/// not how fast: without a graphics card, as on the Windows runners, the processor runs the
/// shaders, and fifty frames of a video take up to twenty seconds.
const LIMIT: Duration = Duration::from_secs(60);

/// Two seconds at 25 frames in which a solid moves, so that no two frames are the same.
fn session(width: u32, height: u32) -> Session {
    let mut s = Session::untitled();
    let end = Time(2 * FLICKS_PER_SECOND);
    let settings = CompSettings {
        width,
        height,
        pixel_aspect: [1, 1],
        frame_rate: FrameRate::FPS_25,
        duration: end,
        start_time: Time::ZERO,
        background: [0.1, 0.2, 0.3],
        motion_blur: MotionBlur::default(),
    };
    s.apply_in(
        Command::AddComp {
            id: COMP,
            name: "Main".into(),
            parent: None,
            settings,
        },
        None,
    );
    let color = [0.9, 0.3, 0.2, 1.0];
    let (w, h) = (width / 3, height / 2);
    let kind = LayerKind::Solid {
        color,
        width: w,
        height: h,
    };
    s.apply_in(
        Command::AddLayer {
            comp: COMP,
            id: Id(2),
            index: 0,
            layer: Box::new(Layer::new("Box", kind, Time::ZERO, end)),
        },
        None,
    );
    for (t, x) in [(Time::ZERO, 0.0), (end, f64::from(width))] {
        let at = Value::Vec3([x, f64::from(height) / 2.0, 0.0]);
        s.apply_in(
            Command::SetKey {
                at: LayerRef {
                    comp: COMP,
                    layer: Id(2),
                },
                path: path(&[props::TRANSFORM, props::POSITION]),
                key: Keyframe::linear(t, at, 1),
            },
            None,
        );
    }
    s
}

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("mish-cache-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        Dir(d)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn window(session: Session, cache: &Path) -> Harness<'static, MishApp> {
    open(Harness::builder().wgpu(), session, cache, false)
}

fn open(
    builder: HarnessBuilder<MishApp>,
    session: Session,
    cache: &Path,
    ahead: bool,
) -> Harness<'static, MishApp> {
    let mut h = builder
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| {
            MishApp::new(
                cc,
                Launch {
                    session: Some(session),
                    cache: Some(cache.to_owned()),
                    ahead,
                    adapter: "test".into(),
                    lang: Some(Lang::En),
                    ..Launch::default()
                },
            )
        });
    h.state_mut().dialog = crate::dialogs::Dialog::None;
    // The whole of every frame, whatever the zoom.
    h.state_mut().settings.preview.downsample = 1;
    h
}

fn go(h: &mut Harness<'_, MishApp>, frame: i64) {
    h.state_mut().times.insert(COMP, frame);
    // First the panel asks for the frame.
    h.step();
    let there = |a: &MishApp| shown_key(a).is_some_and(|k| k.frame == frame && k.downsample == 1);
    let shown = wait(h, LIMIT, there);
    let v = h.state().viewer.as_ref().expect("viewer");
    assert!(
        shown,
        "frame {frame}: {:?}, busy {}, {:?}",
        shown_key(h.state()),
        v.busy(),
        v.error
    );
}

fn marks(a: &MishApp) -> Vec<Mark> {
    let v = a.viewer.as_ref().expect("viewer");
    v.marks(COMP).to_vec()
}

fn mark(frames: std::ops::Range<i64>, place: Place) -> Vec<Mark> {
    vec![Mark { frames, place }]
}

#[test]
fn frames_are_marked_kept_through_a_restart_and_cleared() {
    let Some(_turn) = gpu() else {
        return;
    };
    let dir = Dir::new("restart");
    let mut h = window(session(640, 360), &dir.0);
    // The window opens with it, and it may or may not be drawn before the next is asked for.
    go(&mut h, 0);
    let mut drawn = Vec::new();
    for f in 5..8 {
        go(&mut h, f);
        drawn.push(h.state().viewer.as_ref().expect("viewer").shown_pixels());
    }
    assert_ne!(drawn[0], drawn[1]);
    let memory = [mark(0..1, Place::Memory), mark(5..8, Place::Memory)].concat();
    assert!(
        wait(&mut h, LIMIT, |a| marks(a) == memory),
        "{:?}",
        marks(h.state())
    );
    // Closing writes what has not been written.
    drop(h);

    let mut h = window(session(640, 360), &dir.0);
    let disk = mark(5..8, Place::Disk);
    assert!(
        wait(&mut h, LIMIT, |a| marks(a).ends_with(&disk)),
        "{:?}",
        marks(h.state())
    );
    go(&mut h, 6);
    assert_eq!(
        h.state().viewer.as_ref().expect("viewer").shown_pixels(),
        drawn[1]
    );
    // It came from the disk, and is in memory now.
    let there = |a: &MishApp| {
        marks(a).ends_with(&mark(7..8, Place::Disk))
            && marks(a).contains(&mark(6..7, Place::Memory)[0])
    };
    assert!(wait(&mut h, LIMIT, there), "{:?}", marks(h.state()));

    // Another picture: nothing of it is there. Undone, all is there again.
    let s = h.state_mut().session.as_mut().expect("session");
    s.apply_in(
        Command::SetValue {
            at: LayerRef {
                comp: COMP,
                layer: Id(2),
            },
            path: path(&[props::TRANSFORM, props::OPACITY]),
            value: Value::Scalar(40.0),
        },
        None,
    );
    let one = mark(6..7, Place::Memory);
    assert!(
        wait(&mut h, LIMIT, |a| marks(a) == one),
        "{:?}",
        marks(h.state())
    );
    h.state_mut().session.as_mut().expect("session").doc.undo();
    assert!(wait(&mut h, LIMIT, there), "{:?}", marks(h.state()));

    let page = crate::settings_window::State::at(crate::settings_window::Page::Cache);
    h.state_mut().dialog = crate::dialogs::Dialog::Settings(page);
    h.run_steps(3);
    // It may be below what fits into the window.
    h.get_by_label("Clear the Cache").scroll_to_me();
    h.run_steps(30);
    h.get_by_label("Clear the Cache").click();
    h.run_steps(2);
    let empty = |a: &MishApp| {
        let now = a.viewer.as_ref().expect("viewer").cache();
        marks(a).is_empty() && now.usage == Default::default()
    };
    assert!(wait(&mut h, LIMIT, empty), "{:?}", marks(h.state()));
}

#[test]
fn idle_time_fills_the_range_and_an_edit_starts_over() {
    let Some(_turn) = gpu() else {
        return;
    };
    let dir = Dir::new("ahead");
    let builder = Harness::builder().wgpu();
    let mut h = open(builder, session(320, 180), &dir.0, true);
    go(&mut h, 10);
    let all = mark(0..50, Place::Memory);
    let full = |a: &MishApp| marks(a) == all;
    assert!(wait(&mut h, LIMIT, full), "{:?}", marks(h.state()));

    // Only what was looked at is written, a second later.
    let written = |a: &MishApp| a.viewer.as_ref().expect("viewer").cache().usage.disk;
    assert!(wait(&mut h, LIMIT, |a| written(a) > 0));
    let size = written(h.state());
    std::thread::sleep(Duration::from_millis(1500));
    h.run_steps(5);
    assert_eq!(written(h.state()), size);

    // What was drawn ahead is what would have been drawn when asked for.
    go(&mut h, 30);
    let ahead = h.state().viewer.as_ref().expect("viewer").shown_pixels();
    let other = Dir::new("ahead-alone");
    let mut alone = window(session(320, 180), &other.0);
    go(&mut alone, 30);
    let v = alone.state().viewer.as_ref().expect("viewer");
    assert_eq!(ahead, v.shown_pixels());
    drop(alone);

    let s = h.state_mut().session.as_mut().expect("session");
    s.apply_in(
        Command::SetValue {
            at: LayerRef {
                comp: COMP,
                layer: Id(2),
            },
            path: path(&[props::TRANSFORM, props::OPACITY]),
            value: Value::Scalar(40.0),
        },
        None,
    );
    h.run_steps(2);
    assert!(!full(h.state()));
    assert!(wait(&mut h, LIMIT, full), "{:?}", marks(h.state()));

    // Switched off, only what is looked at is drawn.
    h.state_mut().settings.preview.ahead = false;
    h.state_mut().session.as_mut().expect("session").doc.undo();
    h.run_steps(2);
    assert!(wait(&mut h, LIMIT, full), "what was made is still there");
    h.state().viewer.as_ref().expect("viewer").clear_cache();
    let none = |a: &MishApp| marks(a).is_empty();
    assert!(wait(&mut h, LIMIT, none), "{:?}", marks(h.state()));
    go(&mut h, 3);
    let one = mark(3..4, Place::Memory);
    assert!(wait(&mut h, LIMIT, |a| marks(a) == one));
    std::thread::sleep(Duration::from_millis(600));
    h.run_steps(5);
    assert_eq!(marks(h.state()), one);
}

/// Two seconds of a test picture with a counter, each frame another.
fn film(file: &Path) -> Session {
    let done = std::process::Command::new("ffmpeg")
        .args(["-y", "-v", "error", "-f", "lavfi", "-i"])
        .arg("testsrc2=s=320x180:r=25:d=2")
        .args(["-c:v", "libx264", "-pix_fmt", "yuv420p"])
        .arg(file)
        .status()
        .expect("ffmpeg");
    assert!(done.success());
    let mut s = session(320, 180);
    let mut f = Footage::file(file.to_string_lossy());
    f.meta = Some(FootageMeta {
        width: 320,
        height: 180,
        frame_rate: FrameRate::FPS_25,
        duration: Time::from_seconds(2),
        frames: 50,
        has_video: true,
        has_audio: false,
        still: false,
    });
    let item = s.doc.project().peek_id();
    assert!(s.apply_in(
        Command::AddFootage {
            id: item,
            name: "Film".into(),
            parent: None,
            footage: f,
        },
        None,
    ));
    let kind = LayerKind::Footage { item };
    let layer = Layer::new("Film", kind, Time::ZERO, Time(2 * FLICKS_PER_SECOND));
    assert!(s.apply_in(
        Command::AddLayer {
            comp: COMP,
            id: s.doc.project().peek_id(),
            index: 0,
            layer: Box::new(layer),
        },
        None,
    ));
    s
}

#[test]
fn frames_of_a_video_drawn_ahead_are_the_right_ones() {
    let _turn = super::viewer_tests::gpu_turn();
    if !super::scenario::ready() {
        return;
    }
    let dir = Dir::new("film");
    std::fs::create_dir_all(&dir.0).expect("dir");
    let file = dir.0.join("film.mp4");
    let pixels = |ahead: bool| {
        let cache = dir.0.join(format!("cache-{ahead}"));
        let builder = Harness::builder().wgpu();
        let mut h = open(builder, film(&file), &cache, ahead);
        go(&mut h, 0);
        if ahead {
            let all = mark(0..50, Place::Memory);
            let full = |a: &MishApp| marks(a) == all;
            assert!(wait(&mut h, LIMIT, full), "{:?}", marks(h.state()));
        }
        [1, 24, 25, 49].map(|f| {
            go(&mut h, f);
            h.state().viewer.as_ref().expect("viewer").shown_pixels()
        })
    };
    let (ahead, alone) = (pixels(true), pixels(false));
    assert_ne!(alone[0], alone[1]);
    for (i, (a, b)) in ahead.iter().zip(&alone).enumerate() {
        assert!(a == b, "frame number {i} differs");
    }
}

#[test]
fn a_slow_picture_is_coarser_in_a_drag_unless_the_fine_one_is_kept() {
    let Some(_turn) = gpu() else {
        return;
    };
    let dir = Dir::new("coarse");
    let mut h = window(session(640, 360), &dir.0);
    for f in [0, 5, 6] {
        go(&mut h, f);
    }
    let two = [mark(0..1, Place::Memory), mark(5..7, Place::Memory)].concat();
    assert!(wait(&mut h, LIMIT, |a| marks(a) == two));
    // Half as fine, or less where the frames of this test take even longer than that.
    let coarse = |a: &MishApp| shown_key(a).is_some_and(|k| k.downsample > 1);
    // As if frames took 120 ms, however fast this machine is.
    let slow = |h: &mut Harness<'_, MishApp>| {
        let v = h.state_mut().viewer.as_mut().expect("viewer");
        for _ in 0..3 {
            v.adaptive.drawn(120.0, 1, 1);
        }
    };
    slow(&mut h);
    let press = |h: &mut Harness<'_, MishApp>, pressed| {
        // An empty place of the status bar: it only has to be down.
        h.event(egui::Event::PointerButton {
            pos: egui::pos2(720.0, 899.0),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
        h.step();
    };
    press(&mut h, true);
    // A frame that was never drawn, then one that is there in full.
    h.state_mut().times.insert(COMP, 20);
    assert!(wait(&mut h, LIMIT, coarse), "{:?}", shown_key(h.state()));
    go(&mut h, 5);
    h.state_mut().times.insert(COMP, 21);
    assert!(wait(&mut h, LIMIT, coarse), "{:?}", shown_key(h.state()));
    // Let go, and it is sharp.
    press(&mut h, false);
    go(&mut h, 21);
}

/// Prints how long rendering ahead takes for 50 frames in 4K, and how it holds up the
/// window: `--ignored --nocapture`, in a release build.
#[test]
#[ignore = "prints times"]
fn time_of_rendering_ahead() {
    let Some(_turn) = gpu() else {
        return;
    };
    for ahead in [false, true] {
        let dir = Dir::new("time-ahead");
        let setup = crate::wgpu_options().wgpu_setup;
        let builder = Harness::builder().wgpu_setup(setup);
        let mut h = open(builder, session(3840, 2160), &dir.0, ahead);
        go(&mut h, 0);
        let all = mark(0..50, Place::Memory);
        let start = Instant::now();
        let mut steps = Vec::new();
        while start.elapsed() < LIMIT && marks(h.state()) != all {
            if !ahead && start.elapsed() > Duration::from_secs(3) {
                break;
            }
            let t = Instant::now();
            h.step();
            steps.push(t.elapsed().as_secs_f64() * 1000.0);
            std::thread::sleep(Duration::from_millis(5));
        }
        let took = start.elapsed().as_secs_f64();
        steps.sort_by(f64::total_cmp);
        let at = |q: f64| steps[((steps.len() - 1) as f64 * q) as usize];
        println!(
            "ahead {ahead}: {took:.2} s, {:?}, window frame median {:.1} ms, 99% {:.1} ms, longest {:.1} ms",
            marks(h.state()),
            at(0.5),
            at(0.99),
            at(1.0)
        );
        // An edit while it is at work: how soon the new frame is there.
        let mut edits = Vec::new();
        for i in 0..20 {
            let s = h.state_mut().session.as_mut().expect("session");
            s.apply_in(
                Command::SetValue {
                    at: LayerRef {
                        comp: COMP,
                        layer: Id(2),
                    },
                    path: path(&[props::TRANSFORM, props::OPACITY]),
                    value: Value::Scalar(40.0 + f64::from(i)),
                },
                None,
            );
            let revision = s.doc.revision();
            let t = Instant::now();
            while shown_key(h.state()).is_none_or(|k| k.revision != revision) {
                h.step();
            }
            edits.push(t.elapsed().as_secs_f64() * 1000.0);
            // Long enough for it to be busy again.
            let t = Instant::now();
            while t.elapsed() < Duration::from_millis(450) {
                h.step();
                std::thread::sleep(Duration::from_millis(5));
            }
        }
        edits.sort_by(f64::total_cmp);
        println!(
            "an edit is seen after: median {:.1} ms, longest {:.1} ms",
            edits[10], edits[19]
        );
    }
}

/// Plays two seconds of 4K for a minute from the cache and prints how many frames were not
/// shown in their time: `--ignored --nocapture`, in a release build.
#[test]
#[ignore = "takes a minute and prints numbers"]
fn a_minute_of_4k_from_the_cache() {
    let Some(_turn) = gpu() else {
        return;
    };
    let dir = Dir::new("minute");
    let setup = crate::wgpu_options().wgpu_setup;
    let builder = Harness::builder().wgpu_setup(setup);
    let mut s = session(3840, 2160);
    let c = s.doc.project().comp(COMP).expect("comp");
    let mut settings = c.settings.clone();
    settings.frame_rate = FrameRate::FPS_30;
    let comp = COMP;
    s.apply_in(Command::SetCompSettings { comp, settings }, None);
    let mut h = open(builder, s, &dir.0, true);
    go(&mut h, 0);
    let all = mark(0..60, Place::Memory);
    assert!(wait(&mut h, LIMIT, |a| marks(a) == all));
    h.key_press(egui::Key::Space);
    h.step();
    assert!(h.state().playback.is_some());
    let start = Instant::now();
    let (mut asked, mut missed, mut skipped) = (0, 0, 0);
    let mut now: Option<(i64, bool)> = None;
    let mut late = Vec::new();
    let mut since = Instant::now();
    while start.elapsed() < Duration::from_secs(60) {
        h.step();
        let a = h.state();
        let wanted = a.times[&COMP];
        let there = shown_key(a).is_some_and(|k| k.frame == wanted && k.downsample == 1);
        match &mut now {
            Some((f, seen)) if *f == wanted => {
                if there && !*seen {
                    *seen = true;
                    late.push(since.elapsed().as_secs_f64() * 1000.0);
                }
            }
            _ => {
                if let Some((f, seen)) = now {
                    asked += 1;
                    missed += i32::from(!seen);
                    skipped += (wanted - f).rem_euclid(60) - 1;
                }
                since = Instant::now();
                now = Some((wanted, there));
                late.extend(there.then_some(0.0));
            }
        }
        // As often as a screen of 120 Hz.
        std::thread::sleep(Duration::from_millis(8));
    }
    late.sort_by(f64::total_cmp);
    let at = |q: f64| late[((late.len() - 1) as f64 * q) as usize];
    let v = h.state().viewer.as_ref().expect("viewer");
    println!("{}, {:?}", v.adapter(), v.cache().usage);
    println!(
        "{asked} frames asked for, {missed} not shown in time, {skipped} skipped; shown after median {:.1} ms, 99% {:.1} ms, longest {:.1} ms",
        at(0.5),
        at(0.99),
        at(1.0)
    );
}

/// Prints how long 4K frames take from being asked for to being shown: `--ignored
/// --nocapture`, in a release build.
#[test]
#[ignore = "prints times"]
fn time_of_4k_frames_from_memory() {
    let Some(_turn) = gpu() else {
        return;
    };
    let dir = Dir::new("time");
    // Test windows draw on the processor; this one is about the graphics card.
    let setup = crate::wgpu_options().wgpu_setup;
    let builder = Harness::builder().wgpu_setup(setup);
    let mut h = open(builder, session(3840, 2160), &dir.0, false);
    // Nothing stays on the graphics card, so every frame comes from memory.
    h.state_mut()
        .viewer
        .as_ref()
        .expect("viewer")
        .set_limits(crate::cache_settings::Limits {
            video: 0,
            ..Default::default()
        });
    for f in 0..50 {
        go(&mut h, f);
    }
    let all = mark(0..50, Place::Memory);
    // Those skipped while others were on their way.
    for _ in 0..20 {
        if marks(h.state()) == all {
            break;
        }
        for f in 0..50 {
            go(&mut h, f);
        }
    }
    assert!(
        wait(&mut h, LIMIT, |a| marks(a) == all),
        "{:?}",
        marks(h.state())
    );
    let mut times = Vec::new();
    for f in (0..50).cycle().take(200) {
        h.state_mut().times.insert(COMP, f);
        let t = Instant::now();
        while shown_key(h.state()).is_none_or(|k| k.frame != f) {
            h.step();
        }
        times.push(t.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(f64::total_cmp);
    let v = h.state().viewer.as_ref().expect("viewer");
    println!("{}, {:?}", v.adapter(), v.cache());
    println!(
        "median {:.1} ms, 99% {:.1} ms, longest {:.1} ms",
        times[100], times[197], times[199]
    );
}
