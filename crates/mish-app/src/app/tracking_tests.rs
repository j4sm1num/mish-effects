// SPDX-License-Identifier: GPL-3.0-only
//! The space between letters, from the panel to the timeline and the viewer: set, animated,
//! moved in time, played and given to a part of a text.
//!
//! Needs a GPU, as the viewer does; without one it skips, unless MISH_REQUIRE_GPU=1.

use super::handle_tests::{BOX, Bench, COMP, OTHER, the_box};
use super::viewer_tests::gpu;
use super::writing_tests::line;
use crate::panels::Panel;
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers, Pos2, Vec2};
use egui_kittest::kittest::Queryable;
use mish_core::layer::props;
use mish_core::property::path;
use mish_core::time::FrameRate;
use mish_core::{Layer, LayerKind, Value};

/// Five letters of 40 points: four spaces between them.
const WORD: &str = "Hello";
/// How much wider it gets by a tracking of 100, in pixels of the composition.
const BY_100: f64 = 4.0 * 0.1 * 40.0;

/// The text with its properties open in the timeline.
fn bench() -> Bench {
    let mut b = Bench::new(vec![(OTHER, line(WORD, 0.0)), (BOX, the_box())]);
    let a = b.h.state_mut();
    let tab = a.dock.find_tab(&Panel::Character).expect("the panel");
    let _ = a.dock.set_active_tab(tab);
    a.timelines
        .get_mut(&COMP)
        .expect("timeline")
        .expanded
        .insert(OTHER);
    b.select(&[OTHER]);
    b
}

fn layer(b: &Bench) -> Layer {
    let s = b.h.state().session.as_ref().expect("session");
    let c = s.doc.project().comp(COMP).expect("comp");
    c.layers.get(&OTHER).expect("the text").clone()
}

/// The keys of the tracking: their frames and values.
fn keys(b: &Bench) -> Vec<(i64, f64)> {
    let l = layer(b);
    let p = l.props.get(&path(&[props::TEXT, props::TRACKING]));
    let one = |k: &mish_core::Keyframe| match k.value {
        Value::Scalar(v) => (FrameRate::FPS_25.time_to_frame(k.time), v),
        ref other => panic!("{other:?}"),
    };
    p.map(|p| p.keys.iter().map(one).collect())
        .unwrap_or_default()
}

/// How wide the text is in the viewer, by its handles, in pixels of the composition.
fn width(b: &Bench) -> f64 {
    let side = |name: &str| b.at(&format!("Resize Line ({name})")).x;
    f64::from((side("right") - side("left")) / b.scale.x)
}

/// A field of the panel at the left, or of the timeline.
fn field(b: &Bench, panel: bool) -> Pos2 {
    let mut all = b.h.get_all_by_role_and_label(Role::Slider, "Tracking");
    let found = all.find(|n| {
        let c = n.rect().center();
        if panel {
            c.x < 400.0
        } else {
            c.x > 400.0 && c.y > 560.0
        }
    });
    found.expect("a field for the tracking").rect().center()
}

fn enter(b: &mut Bench, panel: bool, value: &str) {
    let at = field(b, panel);
    b.click(at, Modifiers::NONE);
    b.h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    b.h.event(Event::Text(value.into()));
    b.h.key_press(Key::Enter);
    b.h.run_steps(3);
}

#[track_caller]
fn wider(b: &Bench, than: f64, by: f64) {
    let now = width(b);
    assert!((now - than - by).abs() < 1.0, "{now}, not {than} and {by}");
}

#[test]
fn letters_are_spaced_from_the_panel() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench();
    let usual = width(&b);
    // Between the letters only: the text begins and ends where they do.
    enter(&mut b, true, "200");
    wider(&b, usual, 2.0 * BY_100);
    // A sum is worked out, and closer than usual is possible.
    enter(&mut b, true, "200-250");
    wider(&b, usual, -0.5 * BY_100);
    b.undo();
    wider(&b, usual, 2.0 * BY_100);
    b.undo();
    wider(&b, usual, 0.0);

    // As much as can be: the handles are still there, and nothing falls over.
    enter(&mut b, true, "99999");
    wider(&b, usual, 50.0 * BY_100);
    enter(&mut b, true, "-99999");
    assert!(width(&b).is_finite());
}

#[test]
fn spacing_is_animated_in_the_timeline() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench();
    let usual = width(&b);
    enter(&mut b, true, "100");
    assert!(keys(&b).is_empty(), "set, not animated");
    b.go_to(10);
    // The row in the timeline has a stopwatch, and the panel of properties one of its own.
    let stopwatch = b.h.get_all_by_label("Animate Tracking");
    let stopwatch = stopwatch
        .map(|n| n.rect().center())
        .find(|c| c.y > 560.0)
        .expect("in the timeline");
    b.click(stopwatch, Modifiers::NONE);
    assert_eq!(keys(&b), [(10, 100.0)]);
    b.go_to(30);
    enter(&mut b, false, "500");
    assert_eq!(keys(&b), [(10, 100.0), (30, 500.0)]);

    // The text and its handles go along with the time, and stand still before and after.
    for (frame, tracking) in [(0, 1.0), (10, 1.0), (20, 3.0), (30, 5.0), (45, 5.0)] {
        b.go_to(frame);
        wider(&b, usual, tracking * BY_100);
    }

    // A key is pulled along the timeline.
    let from = b.at("Tracking keyframe at frame 30");
    let first = b.at("Tracking keyframe at frame 10");
    let step = (from.x - first.x) / 20.0;
    b.drag(from, from + Vec2::new(10.0 * step, 0.0), Modifiers::NONE);
    assert_eq!(keys(&b), [(10, 100.0), (40, 500.0)]);
    b.go_to(25);
    wider(&b, usual, 3.0 * BY_100);
    b.undo();
    assert_eq!(keys(&b), [(10, 100.0), (30, 500.0)]);

    // From key to key with the keyboard, and one of them away.
    let at = b.at("Tracking keyframe at frame 30");
    b.click(at, Modifiers::NONE);
    b.h.key_press(Key::Delete);
    b.h.run_steps(3);
    assert_eq!(keys(&b), [(10, 100.0)]);
    b.undo();
    assert_eq!(keys(&b).len(), 2);
}

/// Spaces are counted in parts of the size, so a larger text keeps its look, also when they
/// are animated; the keys stay as they are.
#[test]
fn a_text_with_animated_spacing_is_made_larger() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench();
    enter(&mut b, true, "100");
    let stopwatch = b.h.get_all_by_label("Animate Tracking").next();
    let stopwatch = stopwatch.expect("a stopwatch").rect().center();
    b.click(stopwatch, Modifiers::NONE);
    b.go_to(20);
    enter(&mut b, true, "300");
    let before = width(&b);
    let (from, fixed) = (
        b.at("Resize Line (bottom right)"),
        b.at("Resize Line (top left)"),
    );
    b.drag(from, fixed + (from - fixed) * 1.5, Modifiers::NONE);
    let size = layer(&b);
    let size = size.props.get(&path(&[props::TEXT, props::FONT_SIZE]));
    assert_eq!(size.map(|p| p.value.clone()), Some(Value::Scalar(60.0)));
    assert_eq!(keys(&b), [(0, 100.0), (20, 300.0)]);
    wider(&b, before * 1.5, 0.0);
}

#[test]
fn marked_letters_have_spacing_of_their_own() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench();
    let usual = width(&b);
    b.h.key_press(Key::T);
    b.h.run_steps(2);
    let [from, to] = [0, 2].map(|i| super::writing_tests::letter(&b, i));
    b.drag(from, to, Modifiers::NONE);
    enter(&mut b, true, "400");
    let l = layer(&b);
    let LayerKind::Text { letters, .. } = &l.kind else {
        panic!("a text");
    };
    let own = |i: usize| letters.at(i).and_then(|o| o.get(props::TRACKING)).cloned();
    assert_eq!(own(0), Some(Value::Scalar(400.0)));
    assert_eq!(own(1), Some(Value::Scalar(400.0)));
    assert_eq!(own(2), None);
    b.h.key_press(Key::Escape);
    b.h.run_steps(2);
    b.h.key_press(Key::V);
    b.h.run_steps(2);
    b.select(&[OTHER]);
    // Two of the four spaces.
    wider(&b, usual, 2.0 * BY_100);
}
