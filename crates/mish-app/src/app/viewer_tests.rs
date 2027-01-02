// SPDX-License-Identifier: GPL-3.0-only
//! The composition viewer in a window drawn on the GPU: a snapshot and the comparison
//! with it, the alpha channel, and a guide pulled out of a ruler and undone. Controls are
//! found by their accessible names.
//!
//! Needs a GPU; without one it skips, unless MISH_REQUIRE_GPU=1.

use super::{Launch, MishApp};
use crate::i18n::Lang;
use crate::session::Session;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use mish_core::layer::{Layer, LayerKind};
use mish_core::project::{CompSettings, MotionBlur};
use mish_core::time::{FLICKS_PER_SECOND, FrameRate};
use mish_core::{Command, Id, Time};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

/// Tests that open a GPU device take turns. The program has one window; tests side by side
/// open and close devices at the same time in one process, and NVIDIA's Vulkan driver on
/// Windows then deadlocks with the system's library loader. Keep it until the test's end.
pub fn gpu_turn() -> MutexGuard<'static, ()> {
    static TURN: Mutex<()> = Mutex::new(());
    // A failed test must not fail the others.
    let turn = TURN.lock().unwrap_or_else(PoisonError::into_inner);
    mish_gpu::keep_drivers();
    turn
}

/// A turn on the GPU, or none without an adapter.
pub fn gpu() -> Option<MutexGuard<'static, ()>> {
    let turn = gpu_turn();
    let ok = mish_gpu::Gpu::new_headless(mish_gpu::AdapterChoice::Auto).is_ok();
    if std::env::var("MISH_REQUIRE_GPU").as_deref() == Ok("1") {
        assert!(ok, "no GPU adapter");
    }
    ok.then_some(turn)
}

/// A 640×360 composition with a solid over its left half.
fn session() -> (Session, Id) {
    let mut s = Session::untitled();
    let comp = Id(1);
    s.apply_in(
        Command::AddComp {
            id: comp,
            name: "Main".into(),
            parent: None,
            settings: CompSettings {
                width: 640,
                height: 360,
                pixel_aspect: [1, 1],
                frame_rate: FrameRate::FPS_25,
                duration: Time(2 * FLICKS_PER_SECOND),
                start_time: Time::ZERO,
                background: [0.0; 3],
                motion_blur: MotionBlur::default(),
            },
        },
        None,
    );
    s.apply_in(
        Command::AddLayer {
            comp,
            id: Id(2),
            index: 0,
            layer: Box::new(Layer::new(
                "Half",
                LayerKind::Solid {
                    color: [0.9, 0.3, 0.2, 1.0],
                    width: 320,
                    height: 360,
                },
                Time::ZERO,
                Time(2 * FLICKS_PER_SECOND),
            )),
        },
        None,
    );
    (s, comp)
}

pub(super) fn wait(
    h: &mut Harness<'_, MishApp>,
    limit: Duration,
    done: impl Fn(&MishApp) -> bool,
) -> bool {
    let start = Instant::now();
    while !done(h.state()) && start.elapsed() < limit {
        std::thread::sleep(Duration::from_millis(15));
        h.step();
    }
    h.run_steps(2);
    done(h.state())
}

pub(super) fn shown_key(a: &MishApp) -> Option<crate::viewer::FrameKey> {
    a.viewer.as_ref()?.shown().map(|(_, k, _)| k)
}

#[test]
fn snapshot_compare_alpha_and_guides() {
    let Some(_turn) = gpu() else {
        return;
    };
    let (session, comp) = session();
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .wgpu()
        .build_eframe(|cc| {
            MishApp::new(
                cc,
                Launch {
                    session: Some(session),
                    adapter: "test".into(),
                    lang: Some(Lang::En),
                    ..Launch::default()
                },
            )
        });
    h.run_steps(3);
    assert!(
        wait(&mut h, Duration::from_secs(20), |a| shown_key(a).is_some()),
        "a frame on screen"
    );

    // Snapshot, then compare with it.
    h.key_press_modifiers(
        egui::Modifiers::COMMAND | egui::Modifiers::SHIFT,
        egui::Key::P,
    );
    h.run_steps(2);
    assert!(
        h.state()
            .viewer
            .as_ref()
            .and_then(|v| v.snapshot())
            .is_some(),
        "snapshot taken"
    );
    h.get_by_label("Compare with Snapshot").click();
    h.run_steps(2);
    assert_eq!(h.state().views[&comp].compare, Some(0.5));

    // The alpha channel renders the composition without its background.
    h.get_by_label("Channel: RGB").click();
    h.run_steps(2);
    h.get_by_label("Alpha").click();
    assert!(
        wait(&mut h, Duration::from_secs(20), |a| shown_key(a)
            .is_some_and(
                |k| k.transparent && k.look.channel == mish_render::Channel::Alpha
            )),
        "the alpha channel on screen"
    );

    // Rulers on; a guide pulled down from the top ruler onto the image.
    h.get_by_label("Rulers and Guides").click();
    h.run_steps(2);
    let ruler = h.get_by_label("Ruler along the top").rect();
    let from = ruler.center();
    let to = from + egui::vec2(0.0, 160.0);
    h.hover_at(from);
    h.step();
    h.drag_at(from);
    h.step();
    for k in 1..=6 {
        h.hover_at(from + (to - from) * (k as f32 / 6.0));
        h.step();
    }
    h.drop_at(to);
    h.run_steps(3);
    let guides: Vec<_> = h
        .state()
        .session
        .as_ref()
        .and_then(|s| s.doc.project().comp(comp))
        .map(|c| c.guides.iter().copied().collect())
        .unwrap_or_default();
    assert_eq!(guides.len(), 1, "one guide");
    assert!(!guides[0].vertical);
    assert!(
        (0.0..=360.0).contains(&guides[0].position),
        "on the image: {}",
        guides[0].position
    );
    assert_eq!(
        guides[0].position,
        guides[0].position.round(),
        "whole pixels"
    );

    // Undone like any change.
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::Z);
    h.run_steps(2);
    let left = h
        .state()
        .session
        .as_ref()
        .and_then(|s| s.doc.project().comp(comp))
        .map_or(1, |c| c.guides.len());
    assert_eq!(left, 0);
}
