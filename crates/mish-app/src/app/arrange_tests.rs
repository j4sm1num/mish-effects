// SPDX-License-Identifier: GPL-3.0-only
//! Cut, copy, paste, duplicate, order and names of layers, with the keys and the menus of
//! the window.

use super::{Launch, MishApp};
use crate::i18n::Lang;
use crate::session::Session;
use crate::timeline::KeyRef;
use egui::{Event, Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use mish_core::layer::{Layer, LayerKind, Switch, props};
use mish_core::property::{Keyframe, path};
use mish_core::{Command, FrameRate, Id, LayerRef, Time, Value};

pub(super) const COMP: Id = Id(1);
pub(super) const A: Id = Id(2);
pub(super) const B: Id = Id(3);
pub(super) const C: Id = Id(4);

fn at(layer: Id) -> LayerRef {
    LayerRef { comp: COMP, layer }
}

fn opacity() -> Vec<String> {
    path(&[props::TRANSFORM, props::OPACITY])
}

fn rate() -> FrameRate {
    crate::dialogs::default_comp().frame_rate
}

/// Layers A, B and C from the top, all of the composition long. Opacity of A has keyframes
/// at frames 10 and 20.
pub(super) fn window() -> Harness<'static, MishApp> {
    let mut s = Session::untitled();
    let settings = crate::dialogs::default_comp();
    let end = settings.duration;
    let mut commands = vec![Command::AddComp {
        id: COMP,
        name: "Main".into(),
        parent: None,
        settings,
    }];
    for (index, (id, name)) in [(A, "A"), (B, "B"), (C, "C")].into_iter().enumerate() {
        let layer = Layer::new(name, LayerKind::Null, Time::ZERO, end);
        commands.push(Command::AddLayer {
            comp: COMP,
            id,
            index,
            layer: Box::new(layer),
        });
    }
    for (frame, value) in [(10, 0.0), (20, 100.0)] {
        let time = rate().frame_to_time(frame);
        commands.push(Command::SetKey {
            at: at(A),
            path: opacity(),
            key: Keyframe::linear(time, Value::Scalar(value), 1),
        });
    }
    for c in commands {
        assert!(s.apply_in(c, None));
    }
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| {
            MishApp::new(
                cc,
                Launch {
                    session: Some(s),
                    adapter: "test".into(),
                    lang: Some(Lang::En),
                    ..Launch::default()
                },
            )
        });
    h.run_steps(3);
    h
}

pub(super) type Window = Harness<'static, MishApp>;

pub(super) fn press(h: &mut Window, m: Modifiers, key: Key) {
    h.key_press_modifiers(m, key);
    h.run_steps(3);
}

/// The primary key with C, X or V, the way the system reports it.
fn clipboard(h: &mut Window, e: Event) {
    h.event(Event::ModifiersChanged(Modifiers::COMMAND));
    h.event(e);
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    h.run_steps(4);
}

fn paste(h: &mut Window) {
    clipboard(h, Event::Paste("anything".into()));
}

pub(super) fn comp(h: &Window) -> &mish_core::Comp {
    let s = h.state().session.as_ref().expect("session");
    s.doc.project().comp(COMP).expect("comp")
}

/// Names from the top; the selected ones in brackets.
pub(super) fn stack(h: &Window) -> String {
    let st = h.state().timelines.get(&COMP);
    let on = |id: &Id| st.is_some_and(|t| t.selected.contains(id));
    let name = |(id, l): (Id, &Layer)| {
        if on(&id) {
            format!("[{}]", l.name)
        } else {
            l.name.clone()
        }
    };
    let names: Vec<String> = comp(h).layers_in_order().map(name).collect();
    names.join(" ")
}

pub(super) fn select(h: &mut Window, ids: &[Id]) {
    let st = h.state_mut().timelines.entry(COMP).or_default();
    st.choose(ids.iter().copied());
    h.run_steps(2);
}

fn key_frames(h: &Window, layer: Id) -> Vec<i64> {
    let p = comp(h).layers[&layer].props.get(&opacity());
    let keys = &p.expect("opacity").keys;
    keys.iter().map(|k| rate().time_to_frame(k.time)).collect()
}

fn select_keys(h: &mut Window, frames: &[i64]) {
    let st = h.state_mut().timelines.entry(COMP).or_default();
    let keys = frames.iter().map(|f| KeyRef {
        layer: A,
        path: opacity(),
        time: rate().frame_to_time(*f),
    });
    st.keys = keys.collect();
    h.run_steps(2);
}

fn menu(h: &mut Window, menu: &str, item: &str) {
    h.get_by_label(menu).click();
    h.run_steps(4);
    h.get_by_label(item).click();
    h.run_steps(4);
}

#[test]
fn layers_are_copied_cut_and_pasted() {
    let mut h = window();
    paste(&mut h);
    assert_eq!(stack(&h), "A B C", "nothing was copied");
    select(&mut h, &[B, C]);
    clipboard(&mut h, Event::Copy);
    assert_eq!(stack(&h), "A [B] [C]");
    paste(&mut h);
    assert_eq!(stack(&h), "A [B 2] [C 2] B C");
    paste(&mut h);
    assert_eq!(stack(&h), "A [B 3] [C 3] B 2 C 2 B C");
    press(&mut h, Modifiers::COMMAND, Key::Z);
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(stack(&h), "A B C", "each paste is one step");

    // Everything out, and back into the empty composition.
    press(&mut h, Modifiers::COMMAND, Key::A);
    clipboard(&mut h, Event::Cut);
    assert_eq!(stack(&h), "");
    let undo = h.state().action_text(crate::actions::Action::Undo);
    assert_eq!(undo, "Undo Cut");
    paste(&mut h);
    assert_eq!(stack(&h), "[A] [B] [C]");
    let first = comp(&h).order[0];
    assert_eq!(key_frames(&h, first), [10, 20], "with their keyframes");

    // Another project knows nothing of these layers.
    h.state_mut().replace_session(Session::untitled());
    assert!(!h.state().enabled(crate::actions::Action::Paste));
}

#[test]
fn keyframes_are_pasted_at_the_current_time() {
    let mut h = window();
    select(&mut h, &[A]);
    select_keys(&mut h, &[10, 20]);
    clipboard(&mut h, Event::Copy);
    // To the layers that are selected.
    select(&mut h, &[B, C]);
    h.state_mut().times.insert(COMP, 30);
    paste(&mut h);
    assert_eq!(key_frames(&h, A), [10, 20]);
    assert_eq!(key_frames(&h, B), [30, 40]);
    assert_eq!(key_frames(&h, C), [30, 40]);
    // They are selected, so they move on from here.
    press(&mut h, Modifiers::ALT, Key::ArrowRight);
    assert_eq!(key_frames(&h, B), [31, 41]);
    press(&mut h, Modifiers::COMMAND, Key::Z);
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert!(key_frames(&h, B).is_empty());

    // Cut takes them away, only them.
    select(&mut h, &[A]);
    select_keys(&mut h, &[20]);
    clipboard(&mut h, Event::Cut);
    assert_eq!(key_frames(&h, A), [10]);
    h.state_mut().times.insert(COMP, 50);
    paste(&mut h);
    assert_eq!(key_frames(&h, A), [10, 50]);
    assert_eq!(stack(&h), "[A] B C");
}

#[test]
fn locked_layers_are_left_alone() {
    let mut h = window();
    let lock = Command::SetSwitch {
        at: at(B),
        switch: Switch::Lock,
        on: true,
    };
    let s = h.state_mut().session.as_mut().expect("session");
    assert!(s.apply_in(lock, None));
    select(&mut h, &[A, B]);
    press(&mut h, Modifiers::NONE, Key::Delete);
    assert_eq!(stack(&h), "[B] C", "the others are deleted");
    press(&mut h, Modifiers::NONE, Key::Delete);
    assert_eq!(stack(&h), "[B] C");
    h.get_by_label("Nothing changed: the selected layers are locked");
    press(&mut h, Modifiers::NONE, Key::F2);
    assert!(h.query_by_label_contains("New name of").is_none());
    // Keyframes have nowhere to go on a locked layer.
    press(&mut h, Modifiers::COMMAND, Key::Z);
    select_keys(&mut h, &[10]);
    clipboard(&mut h, Event::Copy);
    select(&mut h, &[B]);
    paste(&mut h);
    assert!(key_frames(&h, B).is_empty());
    h.get_by_label_contains("These keyframes do not fit");
}

#[test]
fn layers_are_duplicated_and_ordered() {
    let (alt, all) = (Modifiers::ALT, Modifiers::ALT | Modifiers::SHIFT);
    let mut h = window();
    select(&mut h, &[A, C]);
    press(&mut h, Modifiers::COMMAND, Key::D);
    assert_eq!(stack(&h), "[A 2] A B [C 2] C");
    press(&mut h, alt, Key::ArrowDown);
    press(&mut h, alt, Key::ArrowDown);
    assert_eq!(stack(&h), "A B [A 2] C [C 2]");
    press(&mut h, all, Key::ArrowUp);
    assert_eq!(stack(&h), "[A 2] [C 2] A B C");
    press(&mut h, all, Key::ArrowDown);
    assert_eq!(stack(&h), "A B C [A 2] [C 2]");
    press(&mut h, alt, Key::ArrowUp);
    assert_eq!(stack(&h), "A B [A 2] [C 2] C");
    // Moved one after the other they are one step.
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(stack(&h), "[A 2] A B [C 2] C");
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(stack(&h), "A B C");
    // The same from the menus.
    select(&mut h, &[B]);
    menu(&mut h, "Edit", "Duplicate");
    assert_eq!(stack(&h), "A [B 2] B C");
    menu(&mut h, "Layer", "Move Layer to Top");
    assert_eq!(stack(&h), "[B 2] A B C");
}

#[test]
fn a_layer_is_renamed_from_the_keyboard() {
    let mut h = window();
    select(&mut h, &[A]);
    select_keys(&mut h, &[10]);
    press(&mut h, Modifiers::NONE, Key::F2);
    h.get_by_label("New name of A");
    // What is typed and pasted is text here, not shortcuts.
    let before = comp(&h).layers[&A].props.get(&opacity()).cloned();
    h.event(Event::Key {
        key: Key::H,
        physical_key: Some(Key::H),
        pressed: true,
        repeat: false,
        modifiers: Modifiers::NONE,
    });
    h.event(Event::Text("H".into()));
    h.run_steps(2);
    clipboard(&mut h, Event::Paste("ouse".into()));
    press(&mut h, Modifiers::NONE, Key::F2);
    press(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(stack(&h), "[House] B C");
    assert_eq!(comp(&h).layers[&A].props.get(&opacity()).cloned(), before);
    // The row has the focus again, and shortcuts work.
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(stack(&h), "[A] B C");
}

#[test]
fn switches_have_keys_and_what_is_hidden_is_not_selected() {
    let (cmd, shift) = (Modifiers::COMMAND, Modifiers::COMMAND | Modifiers::SHIFT);
    let mut h = window();
    let on = |h: &Window, s: Switch| [A, B, C].map(|id| comp(h).layers[&id].switches.get(s));
    assert!(!h.state().enabled(crate::actions::Action::ToggleLock));
    select(&mut h, &[A, B]);
    press(&mut h, shift, Key::H);
    assert_eq!(on(&h, Switch::Visible), [false, false, true]);
    // On for all while one of them is off, off when all are on.
    select(&mut h, &[B, C]);
    press(&mut h, shift, Key::H);
    assert_eq!(on(&h, Switch::Visible), [false, true, true]);
    press(&mut h, shift, Key::H);
    assert_eq!(on(&h, Switch::Visible), [false; 3]);
    press(&mut h, cmd, Key::L);
    assert_eq!(on(&h, Switch::Lock), [false, true, true]);
    press(&mut h, cmd, Key::L);
    assert_eq!(on(&h, Switch::Lock), [false; 3]);
    // These layers have no picture: there is nothing to blur.
    assert!(!h.state().enabled(crate::actions::Action::ToggleMotionBlur));

    // Shy layers that are hidden are safe from "select all" and "delete".
    select(&mut h, &[B]);
    h.state_mut().run(crate::actions::Action::ToggleShy);
    h.state_mut().run(crate::actions::Action::HideShy);
    h.run_steps(2);
    press(&mut h, cmd, Key::A);
    press(&mut h, Modifiers::NONE, Key::Delete);
    assert_eq!(stack(&h), "B");
}
