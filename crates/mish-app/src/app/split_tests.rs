// SPDX-License-Identifier: GPL-3.0-only
//! Splitting a layer from the keyboard and the menu, and taking it back.

use super::{Launch, MishApp};
use crate::i18n::Lang;
use crate::session::Session;
use egui::accesskit::Role;
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use mish_core::layer::{Layer, LayerKind};
use mish_core::{Command, Id, Time};

const COMP: Id = Id(1);
const CLIP: Id = Id(2);

/// A ten-second composition at 29.97 with one layer over all of it, not selected.
fn window() -> Harness<'static, MishApp> {
    let mut s = Session::untitled();
    let settings = crate::dialogs::default_comp();
    let end = settings.duration;
    s.apply_in(
        Command::AddComp {
            id: COMP,
            name: "Main".into(),
            parent: None,
            settings,
        },
        None,
    );
    let kind = LayerKind::Solid {
        color: [0.9, 0.3, 0.2, 1.0],
        width: 640,
        height: 360,
    };
    s.apply_in(
        Command::AddLayer {
            comp: COMP,
            id: CLIP,
            index: 0,
            layer: Box::new(Layer::new("Clip", kind, Time::ZERO, end)),
        },
        None,
    );
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| {
            MishApp::new(
                cc,
                Launch {
                    session: Some(s),
                    adapter: "test".into(),
                    lang: Some(Lang::En),
                    frame: Some(100),
                    ..Launch::default()
                },
            )
        });
    h.run_steps(3);
    h
}

fn press(h: &mut Harness<'_, MishApp>, key: Key) {
    h.key_press_modifiers(Modifiers::COMMAND, key);
    h.run_steps(3);
}

/// First and last frame of each layer, the top one first.
fn spans(h: &Harness<'_, MishApp>) -> Vec<(i64, i64)> {
    let s = h.state().session.as_ref().expect("session");
    let c = s.doc.project().comp(COMP).expect("comp");
    let frame = |t| c.settings.frame_rate.time_to_frame(t);
    c.order
        .iter()
        .map(|id| &c.layers[id])
        .map(|l| (frame(l.in_point), frame(l.out_point)))
        .collect()
}

#[test]
fn a_layer_is_split_at_the_current_frame_and_joined_by_undo() {
    let mut h = window();
    // Nothing is selected: the program says what to do.
    press(&mut h, Key::B);
    assert_eq!(spans(&h), [(0, 300)]);
    h.get_by_label("Select a layer that crosses the current frame, then split it");
    press(&mut h, Key::A);
    press(&mut h, Key::B);
    assert_eq!(spans(&h), [(100, 300), (0, 100)]);
    assert_eq!(h.state().notice, None);
    // The part after the cut is selected, ready for the next cut.
    let chosen = &h.state().timelines[&COMP].selected;
    assert!(chosen.len() == 1 && !chosen.contains(&CLIP));
    h.state_mut().times.insert(COMP, 200);
    h.get_by_label("Layer").click();
    h.run_steps(4);
    // The menu opens at the top; the button of the same name is in the timeline.
    h.get_all_by_label_contains("Split Layer at Current Frame")
        .find(|n| n.rect().top() < 500.0)
        .expect("the menu item")
        .click();
    h.run_steps(4);
    assert_eq!(spans(&h), [(200, 300), (100, 200), (0, 100)]);
    // Each cut is one step to undo.
    press(&mut h, Key::Z);
    assert_eq!(spans(&h), [(100, 300), (0, 100)]);
    press(&mut h, Key::Z);
    assert_eq!(spans(&h), [(0, 300)]);
}

#[test]
fn the_timeline_button_splits_when_there_is_something_to_split() {
    const NAME: &str = "Split Layer at Current Frame";
    let mut h = window();
    let off = |h: &Harness<'_, MishApp>| {
        let b = h.get_by_role_and_label(Role::Button, NAME);
        b.accesskit_node().is_disabled()
    };
    assert!(off(&h), "nothing is selected");
    press(&mut h, Key::A);
    assert!(!off(&h));
    h.get_by_role_and_label(Role::Button, NAME).click();
    h.run_steps(4);
    assert_eq!(spans(&h), [(100, 300), (0, 100)]);
    assert!(off(&h), "the new part begins at the current frame");
}
