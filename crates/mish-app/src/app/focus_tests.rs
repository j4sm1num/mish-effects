// SPDX-License-Identifier: GPL-3.0-only
//! The window used without a mouse: Tab, the arrows, and the commands that do what
//! dragging does.
//!
//! Needs a GPU, as the viewer does; without one it skips, unless MISH_REQUIRE_GPU=1.

use super::handle_tests::{BOX, Bench, OTHER, solid, the_moving_box};
use super::viewer_tests::gpu;
use crate::focus::outlined;
use egui::accesskit::Role;
use egui::{Key, Modifiers, Rect};
use egui_kittest::kittest::NodeT;
use mish_core::Id;
use mish_core::layer::props;

const COMP: Id = Id(1);

/// An animated box, expanded in the timeline and selected, over another layer.
fn bench() -> Bench {
    let mut b = Bench::new(vec![
        (BOX, the_moving_box()),
        (OTHER, solid("Other", [100, 60], [80.0, 60.0])),
    ]);
    b.select(&[BOX]);
    let st = b.h.state_mut().timelines.entry(COMP).or_default();
    st.expanded.insert(BOX);
    b.h.run_steps(2);
    b
}

fn press(b: &mut Bench, m: Modifiers, key: Key) {
    b.h.key_press_modifiers(m, key);
    // Going round takes a hundred presses: two frames are enough for the focus to move.
    b.h.run_steps(if key == Key::Tab { 2 } else { 3 });
}

/// Role, name and place of what has the focus.
fn focused(b: &Bench) -> (Role, String, Rect) {
    let n =
        b.h.root()
            .children_recursive()
            .find(|n| n.is_focused())
            .expect("something has the focus");
    let a = n.accesskit_node();
    (a.role(), a.label().unwrap_or_default(), n.rect())
}

fn tab_to(b: &mut Bench, name: &str, right_of: f32) {
    for _ in 0..200 {
        press(b, Modifiers::NONE, Key::Tab);
        let (_, n, r) = focused(b);
        if n == name && r.left() > right_of {
            return;
        }
    }
    panic!("Tab does not get to {name}");
}

fn frame(b: &Bench) -> i64 {
    b.h.state().times.get(&COMP).copied().unwrap_or(0)
}

/// First and last frame of a layer in the timeline.
fn span(b: &Bench, id: Id) -> [i64; 2] {
    let s = b.h.state().session.as_ref().expect("session");
    let c = s.doc.project().comp(COMP).expect("comp");
    let l = c.layers.get(&id).expect("layer");
    let fr = c.settings.frame_rate;
    [
        fr.time_to_frame(l.in_point),
        fr.time_to_frame(l.out_point) - 1,
    ]
}

fn key_frames(b: &Bench) -> Vec<i64> {
    let fr = mish_core::FrameRate::FPS_25;
    let p = b.prop(BOX, props::POSITION);
    p.keys.iter().map(|k| fr.time_to_frame(k.time)).collect()
}

#[test]
fn tab_goes_round_the_window_and_is_always_seen() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench();
    let window = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440.0, 900.0));
    let mut stops: Vec<String> = Vec::new();
    loop {
        press(&mut b, Modifiers::NONE, Key::Tab);
        let (role, name, rect) = focused(&b);
        assert!(window.contains_rect(rect), "{name} is outside at {rect:?}");
        if role != Role::TextInput {
            let seen = outlined(&b.h.ctx).unwrap_or_else(|| panic!("no outline on {name}"));
            assert!(
                seen.intersects(rect),
                "{name}: outline at {seen:?}, not {rect:?}"
            );
        }
        // The dock's dividers are the library's own and have no names.
        if role != Role::Splitter {
            assert!(!name.is_empty(), "a {role:?} without a name at {rect:?}");
            assert!(
                !name.starts_with("Resize") && !name.starts_with("Rotate"),
                "{name} does nothing from the keyboard"
            );
        }
        let stop = format!("{role:?} {name} {rect:?}");
        if stops.first() == Some(&stop) {
            break;
        }
        assert!(!stops.contains(&stop), "going in circles at {stop}");
        stops.push(stop);
        assert!(stops.len() < 150, "too far round");
    }
    for part in ["Button File", "Row Box", "Slider Opacity", "Tab Properties"] {
        assert!(
            stops.iter().any(|s| s.starts_with(part)),
            "{part} is passed by"
        );
    }
    // A click means the mouse is used: no outline.
    let at = b.screen(20.0, 20.0);
    b.click(at, Modifiers::NONE);
    assert_eq!(outlined(&b.h.ctx), None);
}

#[test]
fn shortcuts_work_while_a_control_has_the_focus() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench();
    tab_to(&mut b, "Grid", 0.0);
    press(&mut b, Modifiers::NONE, Key::ArrowRight);
    assert_eq!(frame(&b), 1, "an arrow still steps a frame");
    assert_eq!(focused(&b).1, "Grid", "and leaves the focus where it is");
    press(&mut b, Modifiers::NONE, Key::Space);
    assert!(b.h.state().views[&COMP].grid, "Space presses the control");
    assert!(b.h.state().playback.is_none(), "and does not play");
    // After a click Space plays again, though the control may keep the focus.
    let at = b.at("Grid");
    b.click(at, Modifiers::NONE);
    assert!(!b.h.state().views[&COMP].grid);
    b.h.key_down(Key::Space);
    b.h.step();
    assert!(b.h.state().playback.is_some());
}

/// The fonts have a glyph for every key the scheme uses; a missing one stops the test.
#[test]
fn every_shortcut_can_be_drawn() {
    let mut h = super::workspace_tests::window();
    h.state_mut().run(crate::actions::Action::Shortcuts);
    h.run_steps(3);
    assert!(h.state().dialog.is_open());
}

#[test]
fn numbers_change_with_the_arrows_and_keep_the_focus() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(vec![(BOX, super::handle_tests::the_box())]);
    b.select(&[BOX]);
    tab_to(&mut b, "Position X", 1100.0);
    for _ in 0..3 {
        press(&mut b, Modifiers::NONE, Key::ArrowUp);
    }
    press(&mut b, Modifiers::SHIFT, Key::ArrowDown);
    b.assert_value(BOX, props::POSITION, &[313.0, 180.0, 0.0]);
    b.undo();
    b.assert_value(BOX, props::POSITION, &[320.0, 180.0, 0.0]);

    // Enter opens the field and closes it, and Tab goes on from there.
    press(&mut b, Modifiers::NONE, Key::Enter);
    b.h.event(egui::Event::Text("100".into()));
    press(&mut b, Modifiers::NONE, Key::Enter);
    b.assert_value(BOX, props::POSITION, &[100.0, 180.0, 0.0]);
    assert_eq!(focused(&b).1, "Position X");
    press(&mut b, Modifiers::NONE, Key::Tab);
    assert_eq!(focused(&b).1, "Position Y");
}

#[test]
fn a_control_out_of_sight_scrolls_into_view() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench();
    b.h.state_mut().open_workspace("text");
    b.h.run_steps(3);
    let place = |b: &Bench| {
        let dock = &b.h.state().dock;
        let tab = dock
            .find_tab(&crate::panels::Panel::Properties)
            .expect("open");
        dock.leaf(egui_dock::NodePath::new(tab.surface, tab.node))
            .expect("a leaf")
            .viewport
    };
    // Make the panel short: five rows do not fit.
    let dock = &mut b.h.state_mut().dock;
    let root = egui_dock::NodeIndex::root();
    if let egui_dock::Node::Vertical(s) = &mut dock.main_surface_mut()[root.right()] {
        s.fraction = 0.2;
    }
    b.h.run_steps(3);
    tab_to(&mut b, "Opacity", 1100.0);
    b.h.run_steps(3);
    let (_, _, rect) = focused(&b);
    assert!(place(&b).contains_rect(rect), "{rect:?} in {:?}", place(&b));
}

#[test]
fn panels_are_reached_with_one_key() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench();
    let mut order = Vec::new();
    for _ in 0..6 {
        press(&mut b, Modifiers::NONE, Key::F6);
        let (role, name, _) = focused(&b);
        assert_eq!(role, Role::Tab);
        order.push(name);
    }
    // By their top edges, then from left to right.
    assert_eq!(
        order,
        [
            "Project",
            "Composition",
            "Properties",
            "Align",
            "Timeline",
            "Info"
        ]
    );
    press(&mut b, Modifiers::SHIFT, Key::F6);
    assert_eq!(focused(&b).1, "Timeline");
    // Inside a panel the next one is still the next one.
    press(&mut b, Modifiers::NONE, Key::Tab);
    press(&mut b, Modifiers::NONE, Key::Tab);
    press(&mut b, Modifiers::NONE, Key::F6);
    assert_eq!(focused(&b).1, "Info");
}

#[test]
fn layers_and_keyframes_are_edited_from_the_keyboard() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench();
    let (cmd, alt) = (Modifiers::COMMAND, Modifiers::ALT);
    press(&mut b, cmd, Key::ArrowDown);
    assert_eq!(b.selected(), [OTHER]);
    press(&mut b, cmd, Key::ArrowDown);
    assert_eq!(b.selected(), [OTHER], "the last one stays");
    press(&mut b, cmd, Key::ArrowUp);
    assert_eq!(b.selected(), [BOX]);

    // Keyframes at 0, 20 and 40.
    press(&mut b, cmd, Key::ArrowRight);
    assert_eq!(frame(&b), 20);
    press(&mut b, cmd, Key::ArrowRight);
    press(&mut b, cmd, Key::ArrowRight);
    assert_eq!(frame(&b), 40, "there are no more");
    press(&mut b, cmd, Key::ArrowLeft);
    tab_to(&mut b, "Position keyframe at frame 20", 0.0);
    press(&mut b, Modifiers::NONE, Key::Enter);
    press(&mut b, alt, Key::ArrowRight);
    press(&mut b, alt, Key::ArrowRight);
    assert_eq!(key_frames(&b), [0, 22, 40]);
    b.undo();
    assert_eq!(key_frames(&b), [0, 20, 40], "one step to undo");

    // The other layer, 50 frames long, brought to frame 10, and cut.
    b.select(&[OTHER]);
    b.go_to(10);
    press(&mut b, Modifiers::NONE, Key::OpenBracket);
    assert_eq!(span(&b, OTHER), [10, 59]);
    press(&mut b, Modifiers::NONE, Key::CloseBracket);
    assert_eq!(span(&b, OTHER), [-39, 10]);
    b.undo();
    b.undo();
    press(&mut b, alt, Key::OpenBracket);
    assert_eq!(span(&b, OTHER), [10, 49]);
    b.go_to(30);
    press(&mut b, alt, Key::CloseBracket);
    assert_eq!(span(&b, OTHER), [10, 30]);
}
