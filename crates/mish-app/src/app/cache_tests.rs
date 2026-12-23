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
use mish_core::project::{CompSettings, MotionBlur};
use mish_core::property::path;
use mish_core::time::{FLICKS_PER_SECOND, FrameRate};
use mish_core::{Command, Id, Keyframe, LayerRef, Time, Value};
use mish_render::Place;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const COMP: Id = Id(1);
const LIMIT: Duration = Duration::from_secs(20);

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
    open(Harness::builder().wgpu(), session, cache)
}

fn open(
    builder: HarnessBuilder<MishApp>,
    session: Session,
    cache: &Path,
) -> Harness<'static, MishApp> {
    let mut h = builder
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| {
            MishApp::new(
                cc,
                Launch {
                    session: Some(session),
                    cache: Some(cache.to_owned()),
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
    let mut drawn = Vec::new();
    for f in 5..8 {
        go(&mut h, f);
        drawn.push(h.state().viewer.as_ref().expect("viewer").shown_pixels());
    }
    assert_ne!(drawn[0], drawn[1]);
    let memory = mark(5..8, Place::Memory);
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

    h.state_mut().dialog = crate::dialogs::Dialog::Settings;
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
    let mut h = open(builder, session(3840, 2160), &dir.0);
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
