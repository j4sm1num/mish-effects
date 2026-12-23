// SPDX-License-Identifier: GPL-3.0-only
//! The times of the layers in the window: measured once the picture has settled, again
//! after an edit, and gone with their column.
//!
//! Needs a GPU; without one it skips, unless MISH_REQUIRE_GPU=1.

use super::viewer_tests::{gpu, wait};
use super::{Launch, MishApp};
use crate::i18n::{Lang, tr};
use crate::session::Session;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use mish_core::layer::{Layer, LayerKind, Switch};
use mish_core::project::{CompSettings, MotionBlur};
use mish_core::time::{FLICKS_PER_SECOND, FrameRate};
use mish_core::{Command, Id, LayerRef, Time};
use std::time::Duration;

const COMP: Id = Id(1);
const LIMIT: Duration = Duration::from_secs(30);

fn session() -> Session {
    let mut s = Session::untitled();
    let end = Time(FLICKS_PER_SECOND);
    let settings = CompSettings {
        width: 320,
        height: 180,
        pixel_aspect: [1, 1],
        frame_rate: FrameRate::FPS_25,
        duration: end,
        start_time: Time::ZERO,
        background: [0.1; 3],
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
    let solid = LayerKind::Solid {
        color: [0.9, 0.3, 0.2, 1.0],
        width: 200,
        height: 100,
    };
    for (id, name, kind) in [
        (2, "Back", solid.clone()),
        (3, "Handle", LayerKind::Null),
        (4, "Front", solid),
    ] {
        s.apply_in(
            Command::AddLayer {
                comp: COMP,
                id: Id(id),
                index: 0,
                layer: Box::new(Layer::new(name, kind, Time::ZERO, end)),
            },
            None,
        );
    }
    s
}

fn timed(a: &MishApp) -> Option<Vec<Id>> {
    let t = a.viewer.as_ref()?.profiler.times(COMP);
    let p = t.profile.filter(|_| t.fresh)?;
    Some(p.layers.iter().map(|l| l.layer).collect())
}

#[test]
fn layers_are_timed_while_the_column_is_shown() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .wgpu()
        .build_eframe(|cc| {
            MishApp::new(
                cc,
                Launch {
                    session: Some(session()),
                    adapter: "test".into(),
                    lang: Some(Lang::En),
                    ..Launch::default()
                },
            )
        });
    h.state_mut().dialog = crate::dialogs::Dialog::None;
    h.run_steps(4);
    let label = tr("timeline-show-times");
    assert!(!h.state().settings.columns.times);
    h.get_by_label(label).click();
    h.run_steps(2);
    let both = |a: &MishApp| timed(a) == Some(vec![Id(2), Id(4)]);
    assert!(wait(&mut h, LIMIT, both), "{:?}", timed(h.state()));
    // The null draws nothing and has no time.
    assert!(h.query_by_label_contains("Front: ").is_some());
    assert!(h.query_by_label_contains("Handle: ").is_none());

    // An edit: what is shown is of the frame before, until it is measured again.
    let s = h.state_mut().session.as_mut().expect("session");
    s.apply_in(
        Command::SetSwitch {
            at: LayerRef {
                comp: COMP,
                layer: Id(4),
            },
            switch: Switch::Visible,
            on: false,
        },
        None,
    );
    h.run_steps(2);
    let v = h.state().viewer.as_ref().expect("viewer");
    let t = v.profiler.times(COMP);
    assert!(t.profile.is_some() && !t.fresh && v.profiler.is_busy());
    let one = |a: &MishApp| timed(a) == Some(vec![Id(2)]);
    assert!(wait(&mut h, LIMIT, one), "{:?}", timed(h.state()));

    h.get_by_label(label).click();
    h.run_steps(3);
    let v = h.state().viewer.as_ref().expect("viewer");
    assert!(v.profiler.times(COMP).profile.is_none() && !v.profiler.is_busy());
}
