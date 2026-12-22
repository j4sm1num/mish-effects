// SPDX-License-Identifier: GPL-3.0-only
//! The Align panel used through its buttons.
//!
//! Needs a GPU, as the viewer does; without one it skips, unless MISH_REQUIRE_GPU=1.

use super::handle_tests::{BOX, Bench, OTHER, solid, the_box, the_moving_box, tr};
use super::viewer_tests::gpu;
use egui_kittest::kittest::Queryable;
use mish_core::Id;
use mish_core::layer::props;
use mish_core::property::Property;
use mish_core::value::Value;

const THIRD: Id = Id(4);

fn press(b: &mut Bench, label: &str) {
    b.h.get_by_label(label).click();
    b.h.run_steps(3);
}

#[test]
fn layers_line_up_with_the_composition_and_the_selection() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut turned = solid("Other", [100, 40], [100.0, 100.0]);
    turned
        .props
        .insert(&tr(props::ROTATION_Z), Property::new(Value::Scalar(90.0)));
    let mut b = Bench::new(vec![(BOX, the_box()), (OTHER, turned)]);
    b.select(&[BOX, OTHER]);
    // By what is seen: turned, the second one is 40 wide and 100 tall.
    press(&mut b, "Align left edges");
    b.assert_value(BOX, props::POSITION, &[100.0, 180.0, 0.0]);
    b.assert_value(OTHER, props::POSITION, &[20.0, 100.0, 0.0]);
    b.undo();
    b.assert_value(BOX, props::POSITION, &[320.0, 180.0, 0.0]);
    b.assert_value(OTHER, props::POSITION, &[100.0, 100.0, 0.0]);

    press(&mut b, "Selection");
    press(&mut b, "Align bottom edges");
    b.assert_value(BOX, props::POSITION, &[320.0, 180.0, 0.0]);
    b.assert_value(OTHER, props::POSITION, &[100.0, 180.0, 0.0]);

    // One layer has nothing to line up with.
    b.select(&[OTHER]);
    press(&mut b, "Align left edges");
    b.assert_value(OTHER, props::POSITION, &[100.0, 180.0, 0.0]);
}

#[test]
fn layers_are_spaced_evenly_and_locked_ones_stay() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(vec![
        (BOX, the_box()),
        (OTHER, solid("Other", [20, 20], [600.0, 50.0])),
        (THIRD, solid("Third", [40, 40], [60.0, 300.0])),
    ]);
    b.select(&[BOX, OTHER, THIRD]);
    press(&mut b, "Distribute centers horizontally");
    b.assert_value(BOX, props::POSITION, &[330.0, 180.0, 0.0]);
    b.assert_value(OTHER, props::POSITION, &[600.0, 50.0, 0.0]);
    b.assert_value(THIRD, props::POSITION, &[60.0, 300.0, 0.0]);

    let mut locked = solid("Other", [20, 20], [600.0, 50.0]);
    locked.switches.lock = true;
    let mut b = Bench::new(vec![(BOX, the_box()), (OTHER, locked)]);
    b.select(&[BOX, OTHER]);
    press(&mut b, "Align top edges");
    b.assert_value(BOX, props::POSITION, &[320.0, 50.0, 0.0]);
    b.assert_value(OTHER, props::POSITION, &[600.0, 50.0, 0.0]);
}

#[test]
fn a_child_is_not_moved_twice_and_an_animated_layer_gets_a_key() {
    let Some(_turn) = gpu() else {
        return;
    };
    // Its middle is at (170, 180): 50 from the parent's corner, which is at 220.
    let mut child = solid("Child", [40, 40], [-50.0, 50.0]);
    child.parent = Some(BOX);
    let mut b = Bench::new(vec![(THIRD, child), (BOX, the_box())]);
    b.select(&[BOX, THIRD]);
    press(&mut b, "Align left edges");
    b.assert_value(BOX, props::POSITION, &[100.0, 180.0, 0.0]);
    // The parent's corner is at 0 now, so the child's middle belongs at 20.
    b.assert_value(THIRD, props::POSITION, &[20.0, 50.0, 0.0]);

    let mut b = Bench::new(vec![(BOX, the_moving_box())]);
    b.go_to(10);
    b.select(&[BOX]);
    press(&mut b, "Align right edges");
    assert_eq!(b.prop(BOX, props::POSITION).keys.len(), 4);
    b.assert_key(1, &[540.0, 180.0, 0.0]);
}
