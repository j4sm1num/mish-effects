// SPDX-License-Identifier: GPL-3.0-only
//! Precomposing, going into a composition, adding items as layers and replacing a source,
//! from the window.

use super::arrange_tests::{A, B, COMP, comp, press, select, stack, window};
use crate::actions::Action;
use crate::panels::Request;
use egui::{Event, Key, Modifiers};
use egui_kittest::kittest::Queryable;
use mish_core::project::{Footage, FootageMeta};
use mish_core::{Command, FrameRate, Id, LayerKind, LayerRef, Time};

const CMD: Modifiers = Modifiers::COMMAND;

fn cmd_with(m: Modifiers) -> Modifiers {
    CMD | m
}

#[test]
fn new_layers_go_above_the_selected_one() {
    let mut h = window();
    select(&mut h, &[B]);
    press(&mut h, cmd_with(Modifiers::ALT), Key::E);
    assert_eq!(stack(&h), "A [Null 1] B C");
    press(&mut h, cmd_with(Modifiers::ALT), Key::A);
    assert_eq!(stack(&h), "A [Adjustment Layer 1] Null 1 B C");
    let c = comp(&h);
    assert!(c.layers[&c.order[1]].switches.adjustment);
    assert_eq!(c.layers[&c.order[2]].kind, LayerKind::Null);
    press(&mut h, cmd_with(Modifiers::ALT), Key::E);
    assert_eq!(stack(&h), "A [Null 2] Adjustment Layer 1 Null 1 B C");
}

#[test]
fn layers_go_into_a_composition_and_can_be_followed_there() {
    let mut h = window();
    assert!(!h.state().enabled(Action::Precompose));
    select(&mut h, &[A, B]);
    press(&mut h, cmd_with(Modifiers::SHIFT), Key::C);
    // Several layers have no one source; the name is ready to be typed over.
    h.event(Event::Text("Titles".into()));
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(4);
    assert!(!h.state().dialog.is_open());
    assert_eq!(stack(&h), "[Titles] C");
    assert_eq!(h.state().active_comp, Some(COMP), "still here");
    press(&mut h, CMD, Key::Enter);
    let inside = h.state().active_comp.expect("open");
    assert_ne!(inside, COMP);
    let p = h.state().session.as_ref().expect("session").doc.project();
    assert_eq!(p.items[&inside].name, "Titles");
    assert_eq!(p.comp(inside).expect("comp").layers.len(), 2);
    h.state_mut().active_comp = Some(COMP);
    press(&mut h, CMD, Key::Z);
    assert_eq!(stack(&h), "A B C", "one step");

    // Escape leaves everything as it is; the check box opens the new composition.
    select(&mut h, &[A]);
    press(&mut h, cmd_with(Modifiers::SHIFT), Key::C);
    press(&mut h, Modifiers::NONE, Key::Escape);
    assert!(!h.state().dialog.is_open());
    assert_eq!(stack(&h), "[A] B C");
    press(&mut h, cmd_with(Modifiers::SHIFT), Key::C);
    h.get_by_label("Open the new composition").click();
    h.run_steps(3);
    let mut buttons = h.get_all_by_label("Precompose");
    buttons.next_back().expect("the button").click();
    drop(buttons);
    h.run_steps(4);
    assert_ne!(h.state().active_comp, Some(COMP));
}

/// Two pieces of footage in the project; returns their ids.
fn footage(h: &mut super::arrange_tests::Window) -> [Id; 2] {
    let s = h.state_mut().session.as_mut().expect("session");
    ["one.png", "two.mov"].map(|name| {
        let id = s.doc.project().peek_id();
        let mut footage = Footage::file(format!("/nowhere/{name}"));
        footage.meta = Some(FootageMeta {
            width: 320,
            height: 240,
            frames: 50,
            frame_rate: FrameRate::FPS_25,
            duration: FrameRate::FPS_25.frame_to_time(50),
            has_video: true,
            has_audio: name == "two.mov",
            still: name == "one.png",
        });
        let add = Command::AddFootage {
            id,
            name: name.into(),
            parent: None,
            footage,
        };
        assert!(s.apply_in(add, None));
        id
    })
}

#[test]
fn items_become_layers_and_replace_what_layers_show() {
    let mut h = window();
    let [one, two] = footage(&mut h);
    select(&mut h, &[B]);
    h.state_mut().times.insert(COMP, 30);
    h.state_mut().handle_request(Request::AddToComp(one));
    h.run_steps(2);
    assert_eq!(stack(&h), "A [one.png] B C");
    let c = comp(&h);
    let start = c.layers[&c.order[1]].in_point;
    assert_eq!(c.settings.frame_rate.time_to_frame(start), 30);

    // What is selected in the Project panel takes the place of the source.
    assert!(!h.state().enabled(Action::ReplaceSource));
    h.state_mut().project_selected = Some(two);
    press(&mut h, cmd_with(Modifiers::ALT), Key::V);
    assert_eq!(stack(&h), "A [two.mov] B C");
    // The composition itself does not.
    h.state_mut().project_selected = Some(COMP);
    assert!(!h.state().enabled(Action::ReplaceSource));

    // The source alone goes into a composition as large as it is.
    press(&mut h, cmd_with(Modifiers::SHIFT), Key::C);
    h.get_by_label("Only the source").click();
    h.run_steps(3);
    h.key_press(Key::Enter);
    h.run_steps(4);
    if h.state().dialog.is_open() {
        let mut buttons = h.get_all_by_label("Precompose");
        buttons.next_back().expect("the button").click();
        drop(buttons);
        h.run_steps(4);
    }
    let c = comp(&h);
    let LayerKind::Comp { item } = c.layers[&c.order[1]].kind else {
        panic!("shows a composition");
    };
    let s = h.state().session.as_ref().expect("session");
    let inner = s.doc.project().comp(item).expect("comp");
    assert_eq!((inner.settings.width, inner.settings.height), (320, 240));

    // A composition is a layer like any other item, but never in itself.
    h.state_mut().handle_request(Request::AddToComp(item));
    h.run_steps(2);
    assert_eq!(stack(&h), "A [two.mov] two.mov B C");
    h.state_mut().active_comp = Some(item);
    h.state_mut().handle_request(Request::AddToComp(COMP));
    let s = h.state().session.as_ref().expect("session");
    assert_eq!(s.doc.project().comp(item).expect("comp").layers.len(), 1);
}

#[test]
fn a_locked_layer_does_not_go_along() {
    let mut h = window();
    let s = h.state_mut().session.as_mut().expect("session");
    let lock = Command::SetSwitch {
        at: LayerRef {
            comp: COMP,
            layer: A,
        },
        switch: mish_core::layer::Switch::Lock,
        on: true,
    };
    assert!(s.apply_in(lock, None));
    select(&mut h, &[A]);
    assert!(!h.state().enabled(Action::Precompose));
    select(&mut h, &[A, B]);
    h.state_mut().run(Action::Precompose);
    h.run_steps(3);
    h.key_press(Key::Enter);
    h.run_steps(4);
    // Named after the one layer that goes.
    assert_eq!(stack(&h), "A [B] C");
    let c = comp(&h);
    assert!(matches!(c.layers[&c.order[1]].kind, LayerKind::Comp { .. }));
    assert_eq!(c.layers[&A].out_point, c.settings.duration);
    assert!(c.settings.duration > Time::ZERO);
}
