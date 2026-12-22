// SPDX-License-Identifier: GPL-3.0-only
//! The Character and Paragraph panels used through their controls.
//!
//! Needs a GPU, as the viewer does; without one it skips, unless MISH_REQUIRE_GPU=1.

use super::handle_tests::{BOX, Bench, OTHER, the_box};
use super::viewer_tests::gpu;
use crate::panels::Panel;
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers};
use egui_kittest::kittest::Queryable;
use mish_core::layer::props;
use mish_core::property::path;
use mish_core::time::FLICKS_PER_SECOND;
use mish_core::{Id, Layer, Time, Value};

const THIRD: Id = Id(4);
const LOCKED: Id = Id(5);

fn text(name: &str, size: f64) -> Layer {
    let end = Time(2 * FLICKS_PER_SECOND);
    Layer::text(name, name, mish_text::DEFAULT_FONT, size, Time::ZERO, end)
}

/// A shape and three texts, the last one locked; everything is selected and `panel` is open.
fn bench(panel: Panel) -> Bench {
    let mut locked = text("Locked", 30.0);
    locked.switches.lock = true;
    let mut b = Bench::new(vec![
        (BOX, the_box()),
        (OTHER, text("One", 50.0)),
        (THIRD, text("Two", 80.0)),
        (LOCKED, locked),
    ]);
    let dock = &mut b.h.state_mut().dock;
    let tab = dock.find_tab(&panel).expect("the panel is in the window");
    let _ = dock.set_active_tab(tab);
    b.select(&[BOX, OTHER, THIRD, LOCKED]);
    b
}

/// Click a control of the panels at the left; the Properties panel has the same names.
fn press(b: &mut Bench, label: &str) {
    b.h.get_all_by_label(label)
        .find(|n| n.rect().center().x < 400.0)
        .unwrap_or_else(|| panic!("no {label} in the panel"))
        .click();
    b.h.run_steps(3);
}

/// Type a value into a number field; its caption has the same name.
fn enter(b: &mut Bench, label: &str, value: &str) {
    b.h.get_all_by_role_and_label(Role::Slider, label)
        .find(|n| n.rect().center().x < 400.0)
        .unwrap_or_else(|| panic!("no field {label} in the panel"))
        .click();
    b.h.run_steps(3);
    b.h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    b.h.event(Event::Text(value.into()));
    b.h.key_press(Key::Enter);
    b.h.run_steps(3);
}

fn value(b: &Bench, id: Id, name: &str) -> Option<Value> {
    let s = b.h.state().session.as_ref()?;
    let c = s.doc.project().comps().next()?.2;
    let p = c.layers.get(&id)?.props.get(&path(&[props::TEXT, name]))?;
    Some(p.value.clone())
}

#[test]
fn a_change_goes_to_every_selected_text_in_one_undo_step() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench(Panel::Character);
    enter(&mut b, "Size", "40");
    for id in [OTHER, THIRD] {
        assert_eq!(value(&b, id, props::FONT_SIZE), Some(Value::Scalar(40.0)));
    }
    assert_eq!(
        value(&b, LOCKED, props::FONT_SIZE),
        Some(Value::Scalar(30.0)),
        "locked"
    );
    assert_eq!(value(&b, BOX, props::FONT_SIZE), None, "not a text");
    b.undo();
    assert_eq!(
        value(&b, OTHER, props::FONT_SIZE),
        Some(Value::Scalar(50.0))
    );
    assert_eq!(
        value(&b, THIRD, props::FONT_SIZE),
        Some(Value::Scalar(80.0))
    );

    // Not stored until it is changed.
    assert_eq!(value(&b, OTHER, props::CHAR_WIDTH), None);
    enter(&mut b, "Width", "150");
    assert_eq!(
        value(&b, OTHER, props::CHAR_WIDTH),
        Some(Value::Scalar(150.0))
    );
    b.undo();
    assert_eq!(value(&b, OTHER, props::CHAR_WIDTH), None);
}

#[test]
fn the_leading_is_a_number_or_follows_the_size() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench(Panel::Character);
    b.select(&[OTHER]);
    let leading = |b: &Bench| value(b, OTHER, props::LEADING);
    press(&mut b, "Auto");
    assert_eq!(leading(&b), Some(Value::Scalar(60.0)), "120 % of 50");
    enter(&mut b, "Leading", "72");
    assert_eq!(leading(&b), Some(Value::Scalar(72.0)));
    press(&mut b, "Auto");
    assert_eq!(leading(&b), Some(Value::Scalar(0.0)));
}

#[test]
fn paragraphs_are_justified_and_indented() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench(Panel::Paragraph);
    press(&mut b, "Right");
    enter(&mut b, "Right indent", "25");
    enter(&mut b, "Space after", "8");
    for id in [OTHER, THIRD] {
        assert_eq!(value(&b, id, props::JUSTIFY), Some(Value::Enum(2)));
        assert_eq!(
            value(&b, id, props::INDENT_RIGHT),
            Some(Value::Scalar(25.0))
        );
        assert_eq!(value(&b, id, props::SPACE_AFTER), Some(Value::Scalar(8.0)));
    }
}
