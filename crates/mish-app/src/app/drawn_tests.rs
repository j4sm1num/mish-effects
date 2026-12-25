// SPDX-License-Identifier: GPL-3.0-only
//! What stands over the picture is where the picture is, also when an expression has put it
//! there: handles, alignment, the cursor in a text and the vertices of a path. What changes is
//! still the value under the expression.
//!
//! Needs a GPU, as the viewer does; without one it skips, unless MISH_REQUIRE_GPU=1.

use super::handle_tests::{BOX, Bench, COMP, OTHER, solid, the_box, tr};
use super::viewer_tests::gpu;
use super::writing_tests;
use egui::{Key, Modifiers, Pos2};
use egui_kittest::kittest::Queryable;
use mish_anim::drawing::Item;
use mish_core::layer::props;
use mish_core::property::path;
use mish_core::{Command, Expression, Id, Layer, LayerRef, Time, Value};
use std::time::{Duration, Instant};

const NONE: Modifiers = Modifiers::NONE;

/// Until the values that belong to what is on the screen have come.
fn wait(b: &mut Bench) {
    let start = Instant::now();
    b.h.run_steps(3);
    while b.h.state().expressions.watch.busy() {
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(5));
        b.h.run_steps(1);
    }
    b.h.run_steps(2);
}

fn write(b: &mut Bench, layer: Id, path: Vec<String>, text: &str) {
    let at = LayerRef { comp: COMP, layer };
    let expression = Some(Expression::new(text));
    let set = Command::SetExpression {
        at,
        path,
        expression,
    };
    let s = b.h.state_mut().session.as_mut().expect("session");
    assert!(s.apply_in(set, None));
    wait(b);
}

fn layer(b: &Bench, id: Id) -> Layer {
    let s = b.h.state().session.as_ref().expect("session");
    let c = s.doc.project().comp(COMP).expect("comp");
    c.layers.get(&id).expect("the layer").clone()
}

#[track_caller]
fn is_at(b: &Bench, label: &str, x: f64, y: f64) {
    let (got, want) = (b.at(label), b.screen(x, y));
    assert!((got - want).length() < 0.2, "{label}: {got}, not {want}");
}

/// `p` turned a quarter around `c`, clockwise on the screen.
fn quarter(c: Pos2, p: Pos2) -> Pos2 {
    let d = p - c;
    c + egui::vec2(-d.y, d.x)
}

#[test]
fn a_layer_is_found_and_moved_where_an_expression_puts_it() {
    let Some(_turn) = gpu() else { return };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    let to = "[value[0] + 100, value[1] + 50]";
    write(&mut b, BOX, tr(props::POSITION), to);
    // Its keyframes have it from 220 to 420, the expression from 320 to 520.
    b.click(b.screen(240.0, 140.0), NONE);
    assert_eq!(b.selected(), [], "nothing is drawn there");
    b.click(b.screen(500.0, 260.0), NONE);
    assert_eq!(b.selected(), [BOX]);
    is_at(&b, "Resize Box (left)", 320.0, 230.0);

    b.drag(b.screen(500.0, 260.0), b.screen(530.0, 280.0), NONE);
    wait(&mut b);
    b.assert_value(BOX, props::POSITION, &[350.0, 200.0, 0.0]);
    let p = b.prop(BOX, props::POSITION);
    assert!(p.live_expression() == Some(to) && !p.is_animated());
    is_at(&b, "Resize Box (left)", 350.0, 250.0);
    b.undo();
    wait(&mut b);
    is_at(&b, "Resize Box (left)", 320.0, 230.0);

    // By what is seen, too: its left edge goes to that of the frame.
    b.h.get_by_label("Align left edges").click();
    wait(&mut b);
    b.assert_value(BOX, props::POSITION, &[0.0, 180.0, 0.0]);
    is_at(&b, "Resize Box (left)", 0.0, 230.0);
    b.undo();

    // Put away, it leaves the layer to its own value.
    let at = LayerRef {
        comp: COMP,
        layer: BOX,
    };
    let expression = None;
    let path = tr(props::POSITION);
    let s = b.h.state_mut().session.as_mut().expect("session");
    s.apply_in(
        Command::SetExpression {
            at,
            path,
            expression,
        },
        None,
    );
    b.h.run_steps(2);
    is_at(&b, "Resize Box (left)", 220.0, 180.0);
}

#[test]
fn a_layer_is_scaled_and_turned_around_the_anchor_that_is_seen() {
    let Some(_turn) = gpu() else { return };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    // Its corner is in the middle of the frame, and it is twice as large as its value says.
    write(&mut b, BOX, tr(props::ANCHOR), "[0, 0]");
    let twice = "[value[0] * 2, value[1]]";
    write(&mut b, BOX, tr(props::SCALE), twice);
    let s = b.h.state_mut().session.as_mut().expect("session");
    let at = LayerRef {
        comp: COMP,
        layer: BOX,
    };
    let path = tr(props::SCALE);
    let value = Value::Vec3([50.0, 100.0, 100.0]);
    assert!(s.apply_in(Command::SetValue { at, path, value }, None));
    b.select(&[BOX]);
    wait(&mut b);
    is_at(&b, "Resize Box (right)", 520.0, 230.0);
    let right = b.at("Resize Box (right)");
    b.drag(right, b.screen(620.0, 230.0), NONE);
    wait(&mut b);
    b.assert_value(BOX, props::SCALE, &[75.0, 100.0, 100.0]);
    is_at(&b, "Resize Box (right)", 620.0, 230.0);
    b.undo();
    wait(&mut b);

    let corner = b.at("Rotate Box (bottom right)");
    let to = quarter(b.screen(320.0, 180.0), corner);
    b.drag(corner, to, NONE);
    wait(&mut b);
    b.assert_value(BOX, props::ROTATION_Z, &[90.0]);
    is_at(&b, "Resize Box (bottom)", 220.0, 280.0);
}

#[test]
fn a_layer_moves_under_a_parent_that_an_expression_turns() {
    let Some(_turn) = gpu() else { return };
    let mut child = solid("Child", [40, 40], [-50.0, 50.0]);
    child.parent = Some(BOX);
    let mut b = Bench::new(vec![(OTHER, child), (BOX, the_box())]);
    write(&mut b, BOX, tr(props::ROTATION_Z), "90");
    b.select(&[OTHER]);
    is_at(&b, "Resize Child (left)", 320.0, 10.0);
    // To the right in the frame is up for the parent.
    b.drag(b.screen(320.0, 30.0), b.screen(350.0, 30.0), NONE);
    wait(&mut b);
    b.assert_value(OTHER, props::POSITION, &[-50.0, 20.0, 0.0]);
    is_at(&b, "Resize Child (left)", 350.0, 10.0);
}

#[test]
fn a_text_is_written_where_and_as_large_as_it_is_seen() {
    let Some(_turn) = gpu() else { return };
    let mut b = writing_tests::bench("Old word", 0.0);
    let size = path(&[props::TEXT, props::FONT_SIZE]);
    write(&mut b, OTHER, size.clone(), "value * 2");
    let to = "[value[0] + 50, value[1] + 60]";
    write(&mut b, OTHER, tr(props::POSITION), to);

    let mut large = layer(&b, OTHER);
    large.props.get_mut(&size).expect("a size").value = Value::Scalar(80.0);
    let style = mish_render::text_style(&large, Time::ZERO);
    let laid = mish_text::layout("Old word", &style);
    let c = laid.caret("Old word", 4).expect("a place");
    let y = laid.lines[c.line].baseline - 10.0;
    b.click(b.screen(150.0 + c.x, 160.0 + y), NONE);
    writing_tests::write(&mut b, "s");
    assert_eq!(writing_tests::written(&b, OTHER).0, "Old sword");
}

#[test]
fn a_vertex_is_pulled_where_an_expression_puts_its_shape() {
    let Some(_turn) = gpu() else { return };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    b.h.key_press(Key::P);
    b.h.run_steps(2);
    for (x, y) in [(100.0, 60.0), (160.0, 60.0), (160.0, 100.0)] {
        b.click(b.screen(x, y), NONE);
    }
    let id = b.selected()[0];
    b.h.key_press(Key::V);
    b.h.run_steps(2);
    let l = layer(&b, id);
    let (group, line) = (l.shapes[0].id, l.shapes[0].walk()[1].id);
    let label = format!("Vertex 1 of {}", l.shapes[0].walk()[1].name);
    let label = label.as_str();
    is_at(&b, label, 100.0, 60.0);
    let place = Item::Shape(group).prop(props::POSITION);
    write(&mut b, id, place, "[value[0] + 40, value[1] + 30]");
    is_at(&b, label, 140.0, 90.0);

    let vertex = |b: &Bench| match layer(b, id)
        .props
        .get(&Item::Shape(line).prop(props::PATH))
        .map(|p| &p.value)
    {
        Some(Value::Path(p)) => p.vertices[0],
        other => panic!("{other:?}"),
    };
    let before = vertex(&b);
    b.drag(b.at(label), b.screen(150.0, 110.0), NONE);
    wait(&mut b);
    let now = vertex(&b);
    let moved = [now[0] - before[0], now[1] - before[1]];
    assert!((moved[0] - 10.0).abs() < 0.2 && (moved[1] - 20.0).abs() < 0.2);
    is_at(&b, label, 150.0, 110.0);
}
