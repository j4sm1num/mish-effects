// SPDX-License-Identifier: GPL-3.0-only
//! Stretching, reversing, freezing and remapping the time of layers, separate X and Y and
//! orientation along the path, from the window; and the rows all this shows in.

use super::arrange_tests::{A, B, C, COMP, Window, comp, press, select, stack, window};
use crate::actions::Action;
use crate::timeline::{RowKind, rows};
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use mish_core::layer::{AutoOrient, Layer, props};
use mish_core::property::path;
use mish_core::{Id, LayerKind, Time};

fn run(h: &mut Window, a: Action) {
    assert!(h.state().enabled(a), "{a:?}");
    h.state_mut().run(a);
    h.run_steps(4);
}

fn layer(h: &Window, id: Id) -> &Layer {
    &comp(h).layers[&id]
}

fn undo(h: &mut Window) {
    press(h, Modifiers::COMMAND, Key::Z);
}

#[test]
fn layers_are_stretched_and_reversed_together() {
    let mut h = window();
    select(&mut h, &[A, B]);
    run(&mut h, Action::StretchLayer);
    // The field has the factor there is; half of it, from the start.
    h.get_by_label("Stretch factor").click();
    h.run_steps(3);
    h.event(egui::Event::Text("50".into()));
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(3);
    h.get_by_label("Stretch").click();
    h.run_steps(4);
    assert!(!h.state().dialog.is_open());
    let long = comp(&h).settings.duration;
    let frames = |t: Time| comp(&h).settings.frame_rate.time_to_frame(t);
    for id in [A, B] {
        assert_eq!(frames(layer(&h, id).out_point), 150);
        assert_eq!(layer(&h, id).stretch.den, 2);
    }
    assert_eq!(layer(&h, C).out_point, long);
    undo(&mut h);
    assert_eq!(layer(&h, A).out_point, long, "one step");
    press(&mut h, Modifiers::COMMAND | Modifiers::ALT, Key::R);
    assert!(layer(&h, A).stretch.is_reversed() && layer(&h, B).stretch.is_reversed());
    assert!(!layer(&h, C).stretch.is_reversed());
}

#[test]
fn time_is_remapped_where_there_is_something_to_play() {
    let mut h = window();
    select(&mut h, &[A]);
    assert!(!h.state().enabled(Action::TimeRemap), "a null has no time");
    run(&mut h, Action::Precompose);
    h.key_press(Key::Enter);
    h.run_steps(4);
    let (pre, _) = comp(&h).layers_in_order().next().expect("a layer");
    assert!(matches!(layer(&h, pre).kind, LayerKind::Comp { .. }));
    select(&mut h, &[pre, B]);
    run(&mut h, Action::TimeRemap);
    assert!(layer(&h, pre).time_remap_enabled());
    assert!(!layer(&h, B).time_remap_enabled());
    // Its row is there, above the others, with the value under the playhead.
    h.get_by_role_and_label(egui::accesskit::Role::Row, "Time Remap");
    let st = &h.state().timelines[&COMP];
    let shown = rows(comp(&h), st);
    assert_eq!(shown[1].kind, RowKind::Prop(0));
    run(&mut h, Action::TimeRemap);
    assert!(!layer(&h, pre).time_remap_enabled(), "and off again");
    h.state_mut().times.insert(COMP, 30);
    run(&mut h, Action::FreezeFrame);
    let remap = path(&[props::TIME_REMAP]);
    let keys = &layer(&h, pre).props.get(&remap).expect("remap").keys;
    assert_eq!(keys.len(), 1);
}

#[test]
fn position_splits_and_layers_turn_along_the_path() {
    let mut h = window();
    select(&mut h, &[A, B]);
    run(&mut h, Action::SeparatePosition);
    assert!(layer(&h, A).position_separated && layer(&h, B).position_separated);
    select(&mut h, &[A, C]);
    run(&mut h, Action::SeparatePosition);
    assert!(layer(&h, C).position_separated, "on for all first");
    run(&mut h, Action::SeparatePosition);
    assert!(!layer(&h, A).position_separated && !layer(&h, C).position_separated);
    run(&mut h, Action::AutoOrient);
    assert_eq!(layer(&h, A).auto_orient, AutoOrient::AlongPath);
    run(&mut h, Action::AutoOrient);
    assert_eq!(layer(&h, A).auto_orient, AutoOrient::Off);
    assert_eq!(stack(&h), "[A] B [C]");
}

#[test]
fn text_and_sound_have_rows_of_their_own() {
    let mut h = window();
    h.state_mut().run(Action::NewText);
    h.run_steps(3);
    let (text, _) = comp(&h).layers_in_order().next().expect("a layer");
    let st = h.state_mut().timelines.get_mut(&COMP).expect("timeline");
    st.expanded.insert(text);
    h.run_steps(3);
    // Two groups, each with a row to close it.
    let heads = |h: &Window| {
        let st = &h.state().timelines[&COMP];
        let r = rows(comp(h), st);
        (
            r.len(),
            r.iter()
                .filter(|r| matches!(r.kind, RowKind::Group(_)))
                .count(),
        )
    };
    let (open, two) = heads(&h);
    assert_eq!(two, 2);
    let groups = crate::timeline::groups(layer(&h, text));
    assert_eq!(groups[0].name, "prop-text");
    // The Properties panel names its section in capitals: this is the row.
    h.get_all_by_label("Text")
        .find(|n| n.rect().top() > 500.0)
        .expect("the row")
        .click();
    h.run_steps(3);
    assert_eq!(heads(&h), (open - groups[0].props.len(), 2));
}
