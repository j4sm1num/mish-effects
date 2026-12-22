// SPDX-License-Identifier: GPL-3.0-only
//! Masks and shapes made and changed the way a user does it: with the tools in the viewer,
//! the keys, the rows of the timeline and the Properties panel.
//!
//! What is drawn needs a GPU, as the viewer does; without one those tests skip, unless
//! MISH_REQUIRE_GPU=1.

use super::arrange_tests::{Window, press};
use super::handle_tests::{BOX, Bench, COMP, OTHER, solid, the_box};
use super::viewer_tests::gpu;
use crate::drawing::Tool;
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use mish_anim::drawing::Item;
use mish_core::drawing::{MaskMode, PaintKind, Shape, ShapeKind, find};
use mish_core::layer::props;
use mish_core::value::{BezierPath, Value};
use mish_core::{Command, FrameRate, Id, Keyframe, Layer, LayerKind, LayerRef, Time};

const NONE: Modifiers = Modifiers::NONE;

fn layer(b: &Bench, id: Id) -> &Layer {
    &comp(&b.h).layers[&id]
}

fn comp(h: &Window) -> &mish_core::Comp {
    let s = h.state().session.as_ref().expect("session");
    s.doc.project().comp(COMP).expect("comp")
}

/// The layer that is on top.
fn top(b: &Bench) -> (Id, &Layer) {
    comp(&b.h).layers_in_order().next().expect("a layer")
}

/// The path of a mask or a shape without keyframes.
fn path_of(l: &Layer, item: Item) -> BezierPath {
    match l.props.get(&item.prop(props::PATH)).map(|p| &p.value) {
        Some(Value::Path(p)) => p.clone(),
        other => panic!("{other:?}"),
    }
}

fn mask(l: &Layer, i: usize) -> Item {
    Item::Mask(l.masks[i].id)
}

fn number(l: &Layer, item: Item, name: &str) -> Vec<f64> {
    let p = l.props.get(&item.prop(name)).expect("a property");
    p.value.components()
}

#[track_caller]
fn near(got: &[f64], want: &[f64]) {
    let same = got.len() == want.len() && got.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.2);
    assert!(same, "{got:?}, expected {want:?}");
}

fn items(h: &Window) -> Vec<Item> {
    let st = &h.state().timelines[&COMP];
    st.items.iter().map(|(_, i)| *i).collect()
}

/// `drawing` shapes as text: what they are, with those of groups in brackets.
fn shapes(l: &Layer) -> String {
    fn one(s: &Shape) -> String {
        match &s.kind {
            ShapeKind::Group { items } => {
                let inner: Vec<String> = items.iter().map(one).collect();
                format!("({})", inner.join(" "))
            }
            ShapeKind::Rectangle => "rect".into(),
            ShapeKind::Ellipse => "ellipse".into(),
            ShapeKind::Polygon { .. } => "star".into(),
            ShapeKind::Path => "path".into(),
            ShapeKind::Fill { .. } => "fill".into(),
            ShapeKind::Stroke { .. } => "stroke".into(),
            ShapeKind::Trim { .. } => "trim".into(),
            ShapeKind::Repeat { .. } => "repeat".into(),
            k => format!("{k:?}"),
        }
    }
    let all: Vec<String> = l.shapes.iter().map(one).collect();
    all.join(" ")
}

fn undo_steps(h: &Window) -> usize {
    let s = h.state().session.as_ref().expect("session");
    s.doc.undo_labels().count()
}

#[test]
fn a_drag_with_a_tool_makes_a_shape_layer() {
    let Some(_turn) = gpu() else { return };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    press(&mut b.h, NONE, Key::R);
    assert_eq!(b.h.state().drawing.tool(), Tool::Rectangle);
    let before = undo_steps(&b.h);
    b.drag(b.screen(100.0, 50.0), b.screen(180.0, 110.0), NONE);
    let (id, l) = top(&b);
    assert_eq!(
        (l.kind.clone(), l.name.as_str()),
        (LayerKind::Shape, "Shape Layer 1")
    );
    assert_eq!(shapes(l), "(rect fill)");
    let rect = Item::Shape(l.shapes[0].walk()[1].id);
    near(&number(l, rect, props::SIZE), &[80.0, 60.0]);
    b.assert_value(id, props::POSITION, &[140.0, 80.0, 0.0]);
    assert_eq!(b.selected(), [id]);
    assert_eq!(undo_steps(&b.h), before + 1, "one step");

    // With the layer selected the next one goes onto it, in a group of its own.
    press(&mut b.h, NONE, Key::O);
    b.drag(
        b.screen(200.0, 100.0),
        b.screen(260.0, 120.0),
        Modifiers::SHIFT,
    );
    let l = layer(&b, id);
    assert_eq!(shapes(l), "(ellipse fill) (rect fill)");
    let (group, ellipse) = (l.shapes[0].id, l.shapes[0].walk()[1].id);
    near(&number(l, Item::Shape(ellipse), props::SIZE), &[60.0, 60.0]);
    // Around (230, 130) in the frame, from the middle of the layer.
    near(
        &number(l, Item::Shape(group), props::POSITION),
        &[90.0, 50.0],
    );
    assert_eq!(items(&b.h), [Item::Shape(group)]);

    // And another one, although the last group is selected.
    press(&mut b.h, NONE, Key::S);
    b.drag(
        b.screen(400.0, 200.0),
        b.screen(400.0, 160.0),
        Modifiers::ALT,
    );
    assert_eq!(
        shapes(layer(&b, id)),
        "(star fill) (ellipse fill) (rect fill)"
    );
    // A group that was selected on purpose takes it in: the paint there is for both.
    let st = b.h.state_mut().timelines.get_mut(&COMP).expect("timeline");
    st.choose_items(id, [Item::Shape(group)]);
    b.h.run_steps(2);
    b.drag(b.screen(400.0, 200.0), b.screen(400.0, 160.0), NONE);
    let l = layer(&b, id);
    assert_eq!(shapes(l), "(star fill) (star ellipse fill) (rect fill)");
    let star = Item::Shape(l.shapes[1].walk()[1].id);
    near(&number(l, star, props::OUTER_RADIUS), &[40.0]);
    // In the space of that group, which is at (230, 130) of the frame.
    near(&number(l, star, props::POSITION), &[170.0, 70.0]);
    for _ in 0..4 {
        b.undo();
    }
    assert_eq!(comp(&b.h).layers.len(), 1, "all of it is undone");
    // Escape closes an open window, and only then puts the tool down.
    b.h.get_by_label("Fill of new shapes").click();
    b.h.run_steps(3);
    for tool in [Tool::Star, Tool::Select] {
        press(&mut b.h, NONE, Key::Escape);
        assert_eq!(b.h.state().drawing.tool(), tool);
    }
}

#[test]
fn on_a_picture_the_tools_draw_masks() {
    let Some(_turn) = gpu() else { return };
    let mut locked = solid("Locked", [100, 100], [560.0, 300.0]);
    locked.switches.lock = true;
    let mut b = Bench::new(vec![(BOX, the_box()), (OTHER, locked)]);
    b.select(&[BOX]);
    press(&mut b.h, NONE, Key::R);
    // The box begins at (220, 130).
    b.drag(b.screen(230.0, 140.0), b.screen(300.0, 200.0), NONE);
    let l = layer(&b, BOX);
    assert_eq!(l.masks.len(), 1);
    assert_eq!(
        (l.masks[0].name.as_str(), l.masks[0].mode),
        ("Mask 1", MaskMode::Add)
    );
    let p = path_of(l, mask(l, 0));
    assert!(p.closed);
    near(
        &p.vertices.concat(),
        &[80.0, 10.0, 80.0, 70.0, 10.0, 70.0, 10.0, 10.0],
    );
    assert_eq!(items(&b.h), [mask(l, 0)]);
    b.assert_value(BOX, props::POSITION, &[320.0, 180.0, 0.0]);
    b.undo();
    assert!(layer(&b, BOX).masks.is_empty(), "one step");

    // Nothing is drawn on a locked layer, nor beside it.
    b.select(&[OTHER]);
    b.drag(b.screen(530.0, 280.0), b.screen(580.0, 330.0), NONE);
    assert!(layer(&b, OTHER).masks.is_empty());
    assert_eq!(comp(&b.h).layers.len(), 2);
}

#[test]
fn the_pen_draws_and_closes_a_path() {
    let Some(_turn) = gpu() else { return };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    b.select(&[BOX]);
    press(&mut b.h, NONE, Key::P);
    let at = |b: &Bench, x: f64, y: f64| b.screen(220.0 + x, 130.0 + y);
    b.click(at(&b, 20.0, 20.0), NONE);
    b.click(at(&b, 120.0, 20.0), NONE);
    // This one is dragged: a smooth vertex.
    b.drag(at(&b, 120.0, 80.0), at(&b, 90.0, 80.0), NONE);
    let item = mask(layer(&b, BOX), 0);
    let p = path_of(layer(&b, BOX), item);
    near(
        &p.vertices.concat(),
        &[20.0, 20.0, 120.0, 20.0, 120.0, 80.0],
    );
    near(&p.out_tangents[2], &[-30.0, 0.0]);
    near(&p.in_tangents[2], &[30.0, 0.0]);
    assert!(!p.closed);
    // Undo takes back one vertex, and the pen goes on from there.
    b.undo();
    assert_eq!(path_of(layer(&b, BOX), item).vertices.len(), 2);
    b.click(at(&b, 120.0, 90.0), NONE);
    b.click(at(&b, 60.0, 90.0), NONE);
    assert_eq!(path_of(layer(&b, BOX), item).vertices.len(), 4);
    // The one drawn last goes with a key.
    press(&mut b.h, NONE, Key::Backspace);
    assert_eq!(path_of(layer(&b, BOX), item).vertices.len(), 3);
    b.click(at(&b, 20.0, 20.0), NONE);
    let p = path_of(layer(&b, BOX), item);
    assert!(p.closed && p.vertices.len() == 3);
    assert_eq!(layer(&b, BOX).masks.len(), 1);

    // On the closed path the pen adds a vertex, in the middle of its first line.
    b.click(at(&b, 70.0, 20.0), NONE);
    let p = path_of(layer(&b, BOX), item);
    near(&p.vertices[1], &[70.0, 20.0]);
    assert_eq!(p.vertices.len(), 4);
    // And Alt makes a corner smooth, and a corner again.
    b.click(at(&b, 120.0, 20.0), Modifiers::ALT);
    assert!(path_of(layer(&b, BOX), item).out_tangents[2] != [0.0; 2]);
    b.click(at(&b, 120.0, 20.0), Modifiers::ALT);
    assert_eq!(path_of(layer(&b, BOX), item).out_tangents[2], [0.0; 2]);
    // Two quick clicks did not change the view.
    assert_eq!(b.h.state().views[&COMP].zoom, None);
}

#[test]
fn an_open_path_is_finished_and_taken_up_again() {
    let Some(_turn) = gpu() else { return };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    b.h.state_mut().drawing.style.stroke = true;
    press(&mut b.h, NONE, Key::P);
    for (x, y) in [(100.0, 100.0), (200.0, 60.0)] {
        b.click(b.screen(x, y), NONE);
    }
    press(&mut b.h, NONE, Key::Enter);
    let (id, l) = top(&b);
    assert_eq!(shapes(l), "(path stroke fill)");
    let item = Item::Shape(l.shapes[0].walk()[1].id);
    // From the middle of the frame.
    let p = path_of(l, item);
    near(&p.vertices.concat(), &[-220.0, -80.0, -120.0, -120.0]);
    // From its beginning it goes on in the other direction.
    b.click(b.screen(100.0, 100.0), NONE);
    b.click(b.screen(100.0, 200.0), NONE);
    let p = path_of(layer(&b, id), item);
    near(
        &p.vertices.concat(),
        &[-120.0, -120.0, -220.0, -80.0, -220.0, 20.0],
    );
    assert_eq!(comp(&b.h).layers.len(), 2);
    // Escape ends the path, a second time the tool.
    press(&mut b.h, NONE, Key::Escape);
    assert_eq!(b.h.state().drawing.tool(), Tool::Pen);
    press(&mut b.h, NONE, Key::Escape);
    assert_eq!(b.h.state().drawing.tool(), Tool::Select);
}

/// The box with a mask of 100×50 in its corner, selected.
fn masked() -> Bench {
    let mut b = Bench::new(vec![(BOX, the_box())]);
    b.select(&[BOX]);
    press(&mut b.h, NONE, Key::R);
    b.drag(b.screen(240.0, 140.0), b.screen(340.0, 190.0), NONE);
    press(&mut b.h, NONE, Key::V);
    b
}

#[test]
fn vertices_and_tangents_are_moved() {
    let Some(_turn) = gpu() else { return };
    let mut b = masked();
    let item = mask(layer(&b, BOX), 0);
    // It begins at the right of the top: (120, 10) in the layer.
    let from = b.at("Vertex 1 of Mask 1");
    let steps = undo_steps(&b.h);
    b.drag(from, b.screen(350.0, 150.0), NONE);
    let p = path_of(layer(&b, BOX), item);
    near(&p.vertices[0], &[130.0, 20.0]);
    near(&p.vertices[1], &[120.0, 60.0]);
    assert_eq!(undo_steps(&b.h), steps + 1);
    b.undo();

    // Two together, along one axis.
    b.click(b.at("Vertex 1 of Mask 1"), NONE);
    b.click(b.at("Vertex 2 of Mask 1"), Modifiers::SHIFT);
    b.drag(
        b.at("Vertex 2 of Mask 1"),
        b.screen(360.0, 193.0),
        Modifiers::SHIFT,
    );
    let p = path_of(layer(&b, BOX), item);
    near(&p.vertices[..2].concat(), &[140.0, 10.0, 140.0, 60.0]);
    b.undo();

    // Alt pulls tangents out of a corner; one of them turns the other, with Alt it does not.
    b.drag(
        b.at("Vertex 1 of Mask 1"),
        b.screen(360.0, 140.0),
        Modifiers::ALT,
    );
    let p = path_of(layer(&b, BOX), item);
    near(
        &[p.out_tangents[0], p.in_tangents[0]].concat(),
        &[20.0, 0.0, -20.0, 0.0],
    );
    let out = "Outgoing tangent of vertex 1 of Mask 1";
    b.drag(b.at(out), b.screen(340.0, 170.0), NONE);
    let p = path_of(layer(&b, BOX), item);
    near(
        &[p.out_tangents[0], p.in_tangents[0]].concat(),
        &[0.0, 30.0, 0.0, -20.0],
    );
    b.drag(b.at(out), b.screen(370.0, 140.0), Modifiers::ALT);
    let p = path_of(layer(&b, BOX), item);
    near(
        &[p.out_tangents[0], p.in_tangents[0]].concat(),
        &[30.0, 0.0, 0.0, -20.0],
    );

    // Delete is about the vertex; without any left the mask goes.
    b.click(b.at("Vertex 1 of Mask 1"), NONE);
    press(&mut b.h, NONE, Key::Delete);
    assert_eq!(path_of(layer(&b, BOX), item).vertices.len(), 3);
    assert_eq!(layer(&b, BOX).masks.len(), 1);
    for i in 1..=3 {
        b.click(b.at(&format!("Vertex {i} of Mask 1")), Modifiers::SHIFT);
    }
    press(&mut b.h, NONE, Key::Delete);
    assert!(layer(&b, BOX).masks.is_empty());
    assert_eq!(comp(&b.h).layers.len(), 1, "the layer stays");
}

#[test]
fn outlines_move_masks_and_the_rest_moves_layers() {
    let Some(_turn) = gpu() else { return };
    let mut b = masked();
    let item = mask(layer(&b, BOX), 0);
    b.click(b.screen(400.0, 215.0), NONE);
    assert!(
        items(&b.h).is_empty(),
        "a click beside it is about the layer"
    );
    b.drag(b.screen(290.0, 190.0), b.screen(300.0, 200.0), NONE);
    assert_eq!(items(&b.h), [item]);
    let p = path_of(layer(&b, BOX), item);
    near(&p.vertices[0], &[130.0, 20.0]);
    b.assert_value(BOX, props::POSITION, &[320.0, 180.0, 0.0]);
    b.drag(b.screen(400.0, 215.0), b.screen(410.0, 225.0), NONE);
    b.assert_value(BOX, props::POSITION, &[330.0, 190.0, 0.0]);
    assert_eq!(path_of(layer(&b, BOX), item), p);
}

#[test]
fn a_path_with_keyframes_gets_one_where_it_is_changed() {
    let Some(_turn) = gpu() else { return };
    let mut b = masked();
    let item = mask(layer(&b, BOX), 0);
    let path = item.prop(props::PATH);
    let now = path_of(layer(&b, BOX), item);
    let at = LayerRef {
        comp: COMP,
        layer: BOX,
    };
    let key = mish_core::Keyframe::linear(Time::ZERO, Value::Path(now), 1);
    let s = b.h.state_mut().session.as_mut().expect("session");
    s.apply_in(
        Command::SetKey {
            at,
            path: path.clone(),
            key,
        },
        None,
    );
    b.go_to(10);
    b.drag(b.at("Vertex 1 of Mask 1"), b.screen(360.0, 140.0), NONE);
    let keys = |b: &Bench| -> Vec<(i64, usize, f64)> {
        let p = layer(b, BOX).props.get(&path).expect("path");
        let one = |k: &mish_core::Keyframe| match &k.value {
            Value::Path(p) => {
                let f = FrameRate::FPS_25.time_to_frame(k.time);
                (f, p.vertices.len(), p.vertices[0][0].round())
            }
            other => panic!("{other:?}"),
        };
        p.keys.iter().map(one).collect()
    };
    assert_eq!(keys(&b), [(0, 4, 120.0), (10, 4, 140.0)]);
    // A vertex more is there at all times.
    b.go_to(5);
    press(&mut b.h, NONE, Key::P);
    b.click(b.screen(300.0, 190.0), NONE);
    assert_eq!(keys(&b), [(0, 5, 120.0), (10, 5, 140.0)]);
}

/// The row of the list with this name; the other panels are above it.
fn row(h: &Window, label: &str) -> egui::Pos2 {
    let all = h.get_all_by_label(label);
    let rows = all.map(|n| n.rect().center()).filter(|c| c.y > 560.0);
    rows.min_by(|a, b| a.y.total_cmp(&b.y))
        .unwrap_or_else(|| panic!("no row {label}"))
}

fn click(h: &mut Window, at: egui::Pos2) {
    h.hover_at(at);
    h.drag_at(at);
    h.drop_at(at);
    h.run_steps(3);
}

fn pick(h: &mut Window, label: &str) {
    let at = row(h, label);
    click(h, at);
}

/// Choose an entry of an open menu.
fn choose(h: &mut Window, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(3);
}

#[test]
fn masks_are_managed_in_the_timeline() {
    let Some(_turn) = gpu() else { return };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    b.select(&[BOX]);
    press(&mut b.h, Modifiers::COMMAND | Modifiers::ALT, Key::M);
    let one = mask(layer(&b, BOX), 0);
    let p = path_of(layer(&b, BOX), one);
    near(&p.vertices[1], &[200.0, 100.0]);
    // The button beside "Masks" makes another one.
    let h = &mut b.h;
    pick(h, "New mask: Box");
    let l = |h: &Window| comp(h).layers[&BOX].clone();
    let names = |h: &Window| -> Vec<String> { l(h).masks.iter().map(|m| m.name.clone()).collect() };
    assert_eq!(names(h), ["Mask 1", "Mask 2"]);
    let two = mask(&l(h), 1);
    assert_eq!(items(h), [two]);
    pick(h, "Mask Mode: Mask 2");
    choose(h, "Subtract");
    assert_eq!(l(h).masks[1].mode, MaskMode::Subtract);
    pick(h, "Inverted: Mask 2");
    assert!(l(h).masks[1].inverted && !l(h).masks[0].inverted);

    // The keys are about the mask that is selected, not about its layer.
    press(h, Modifiers::ALT, Key::ArrowUp);
    assert_eq!(names(h), ["Mask 2", "Mask 1"]);
    press(h, Modifiers::COMMAND, Key::D);
    assert_eq!(names(h), ["Mask 2", "Mask 3", "Mask 1"]);
    assert_eq!(comp(h).layers.len(), 1);
    press(h, NONE, Key::F2);
    h.event(egui::Event::Text("Face".into()));
    h.run_steps(2);
    press(h, NONE, Key::Enter);
    assert_eq!(names(h), ["Mask 2", "Face", "Mask 1"]);
    press(h, NONE, Key::Delete);
    assert_eq!(names(h), ["Mask 2", "Mask 1"]);

    // A locked one stays as it is.
    pick(h, "Lock: Mask 1");
    pick(h, "Mask 1");
    press(h, NONE, Key::Delete);
    assert_eq!(names(h), ["Mask 2", "Mask 1"]);
    assert_eq!(comp(h).layers.len(), 1);
}

#[test]
fn masks_go_from_layer_to_layer_with_the_clipboard() {
    let Some(_turn) = gpu() else { return };
    let other = solid("Other", [100, 100], [80.0, 80.0]);
    let mut b = Bench::new(vec![(BOX, the_box()), (OTHER, other)]);
    b.select(&[BOX]);
    press(&mut b.h, Modifiers::COMMAND | Modifiers::ALT, Key::M);
    let event = |h: &mut Window, e: egui::Event| {
        h.event(egui::Event::ModifiersChanged(Modifiers::COMMAND));
        h.event(e);
        h.event(egui::Event::ModifiersChanged(NONE));
        h.run_steps(4);
    };
    event(&mut b.h, egui::Event::Copy);
    let st = b.h.state_mut().timelines.get_mut(&COMP).expect("timeline");
    st.choose([OTHER]);
    b.h.run_steps(2);
    event(&mut b.h, egui::Event::Paste("anything".into()));
    let (a, c) = (layer(&b, BOX), layer(&b, OTHER));
    assert_eq!((a.masks.len(), c.masks.len()), (1, 1));
    assert_ne!(a.masks[0].id, c.masks[0].id);
    assert_eq!(path_of(a, mask(a, 0)), path_of(c, mask(c, 0)));
    assert_eq!(comp(&b.h).layers.len(), 2);
}

#[test]
fn shapes_are_added_painted_and_grouped_in_the_timeline() {
    let Some(_turn) = gpu() else { return };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    press(&mut b.h, Modifiers::COMMAND | Modifiers::ALT, Key::F);
    let (id, l) = top(&b);
    assert_eq!((l.kind.clone(), l.shapes.len()), (LayerKind::Shape, 0));
    let h = &mut b.h;
    let now = |h: &Window| comp(h).layers[&id].clone();
    pick(h, "Add: Shape Layer 1");
    choose(h, "Star");
    assert_eq!(shapes(&now(h)), "(star fill)");
    // Open the figure and give its fill a gradient.
    pick(h, "Show the properties of Star 1");
    let fill = now(h).shapes[0].walk()[2].id;
    pick(h, "Paint: Fill 1");
    choose(h, "Linear Gradient");
    let kind = |h: &Window| find(&now(h).shapes, fill).map(|s| s.kind.clone());
    assert!(matches!(
        kind(h),
        Some(ShapeKind::Fill {
            paint: PaintKind::Linear,
            ..
        })
    ));
    pick(h, "Show the properties of Fill 1");
    let colours = row(h, "Colours");
    assert!(
        now(h)
            .props
            .get(&Shape::prop(fill, props::GRADIENT))
            .is_some()
    );
    assert!(colours.y > row(h, "Fill 1").y);

    // Hidden, shown again, and into a group.
    pick(h, "Visible: Star 1");
    assert!(!now(h).shapes[0].visible);
    pick(h, "Visible: Star 1");
    pick(h, "Fill 1");
    press(h, Modifiers::COMMAND, Key::G);
    assert_eq!(shapes(&now(h)), "(star (fill))");
    press(h, Modifiers::COMMAND | Modifiers::SHIFT, Key::G);
    assert_eq!(shapes(&now(h)), "(star fill)");
    // By hand out of the group: dropped under it.
    let from = row(h, "Fill 1");
    let to = row(h, "Star 1");
    h.hover_at(from);
    h.drag_at(from);
    for k in 1..=6 {
        h.hover_at(from + (to - egui::vec2(0.0, 9.0) - from) * (k as f32 / 6.0));
        h.step();
    }
    h.drop_at(to - egui::vec2(0.0, 9.0));
    h.run_steps(4);
    assert_eq!(shapes(&now(h)), "fill (star)");
}

#[test]
fn operations_are_added_below_what_they_change() {
    let Some(_turn) = gpu() else { return };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    press(&mut b.h, Modifiers::COMMAND | Modifiers::ALT, Key::F);
    let (id, _) = top(&b);
    let h = &mut b.h;
    let now = |h: &Window| comp(h).layers[&id].clone();
    pick(h, "Add: Shape Layer 1");
    choose(h, "Star");
    pick(h, "Show the properties of Star 1");
    let figure = now(h).shapes[0].id;
    // From the menu of the figure: into it, below its paint.
    h.get_by_label("Star 1").click_secondary();
    h.run_steps(3);
    choose(h, "Add");
    choose(h, "Trim Paths");
    assert_eq!(shapes(&now(h)), "(star fill trim)");
    let trim = now(h).shapes[0].walk()[3].clone();
    assert_eq!(trim.name, "Trim Paths 1");
    assert_eq!(items(h), [Item::Shape(trim.id)]);
    pick(h, "Paths: Trim Paths 1");
    choose(h, "One after Another");
    let kind = |h: &Window| find(&now(h).shapes, trim.id).map(|s| s.kind.clone());
    assert_eq!(kind(h), Some(ShapeKind::Trim { in_a_row: true }));
    pick(h, "Show the properties of Trim Paths 1");
    for name in ["Start", "End", "Offset"] {
        row(h, name);
    }
    // Closed again, so that the row of the layer is in view.
    pick(h, "Show the properties of Trim Paths 1");
    pick(h, "Show the properties of Star 1");
    // On the layer: below its figures, for all of them.
    pick(h, "Add: Shape Layer 1");
    choose(h, "Repeater");
    assert_eq!(shapes(&now(h)), "(star fill trim) repeat");

    // The numbers of a stroke that gets thinner are there only while it does.
    pick(h, "Add: Shape Layer 1");
    choose(h, "Stroke");
    let stroke = items(h)[0];
    let Item::Shape(id_of) = stroke else {
        panic!("a shape");
    };
    let numbers = |h: &Window| {
        let l = now(h);
        let has = |n: &str| l.props.get(&Shape::prop(id_of, n)).is_some();
        [props::TAPER_START, props::WAVE_LENGTH, props::STROKE_WIDTH].map(has)
    };
    assert_eq!(numbers(h), [false, false, true]);
    h.get_by_label("Stroke 1").click_secondary();
    h.run_steps(3);
    choose(h, "Width");
    choose(h, "Tapered and in Waves");
    assert_eq!(numbers(h), [true, true, true]);
    press(h, Modifiers::COMMAND, Key::Z);
    press(h, Modifiers::COMMAND, Key::Z);
    assert_eq!(shapes(&now(h)), "(star fill trim) repeat");

    // Each of them can be added, is drawn, and goes away again.
    let before = now(h).shapes.clone();
    let names = [
        "Trim Paths",
        "Repeater",
        "Merge Paths",
        "Offset Paths",
        "Round Corners",
        "Zig Zag",
        "Pucker and Bloat",
        "Twist",
        "Wiggle Paths",
        "Wiggle Transform",
    ];
    for (name, kind) in names.into_iter().zip(ShapeKind::operations()) {
        pick(h, "Add: Shape Layer 1");
        choose(h, name);
        let l = now(h);
        let last = l.shapes.last().expect("a shape").clone();
        assert_eq!(last.kind, kind, "{name}");
        for (prop, _) in kind.defaults() {
            assert!(
                l.props.get(&Shape::prop(last.id, prop)).is_some(),
                "{name}: {prop}"
            );
        }
        press(h, Modifiers::COMMAND, Key::Z);
        assert_eq!(now(h).shapes, before, "{name}: one step");
    }
    assert_eq!(now(h).shapes[0].id, figure);
}

/// Double-click a number field, type and press Enter.
fn enter(h: &mut Window, label: &str, text: &str) {
    let at = h.get_by_label(label).rect().center();
    for _ in 0..2 {
        h.hover_at(at);
        h.drag_at(at);
        h.drop_at(at);
        h.step();
    }
    h.run_steps(2);
    h.key_press_modifiers(Modifiers::COMMAND, Key::A);
    h.event(egui::Event::Text(text.into()));
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(3);
}

#[test]
fn selected_vertices_are_scaled_and_turned_together() {
    let Some(_turn) = gpu() else { return };
    let mut b = masked();
    let item = mask(layer(&b, BOX), 0);
    // A tangent, to see it go along.
    b.drag(
        b.at("Vertex 1 of Mask 1"),
        b.screen(360.0, 140.0),
        Modifiers::ALT,
    );
    b.click(b.at("Vertex 1 of Mask 1"), NONE);
    let frame = "Resize selected vertices (bottom right)";
    assert!(b.h.query_by_label(frame).is_none(), "one has no size");
    for i in 2..=4 {
        b.click(b.at(&format!("Vertex {i} of Mask 1")), Modifiers::SHIFT);
    }
    let start = path_of(layer(&b, BOX), item);
    near(
        &start.vertices.concat(),
        &[120.0, 10.0, 120.0, 60.0, 20.0, 60.0, 20.0, 10.0],
    );
    near(&start.out_tangents[0], &[20.0, 0.0]);
    // The box of the layer stands back.
    assert!(b.h.query_by_label("Resize Box (bottom right)").is_none());
    let steps = undo_steps(&b.h);

    // Twice as large, away from the opposite corner.
    let by = |b: &Bench, x: f64, y: f64| b.screen(x, y) - b.screen(0.0, 0.0);
    let corner = b.at(frame);
    b.drag(corner, corner + by(&b, 100.0, 50.0), NONE);
    let p = path_of(layer(&b, BOX), item);
    near(
        &p.vertices.concat(),
        &[220.0, 10.0, 220.0, 110.0, 20.0, 110.0, 20.0, 10.0],
    );
    near(&p.out_tangents[0], &[40.0, 0.0]);
    assert_eq!(undo_steps(&b.h), steps + 1, "one step");
    b.undo();
    // With Alt around the middle, with Shift in proportion.
    b.drag(corner, corner + by(&b, 50.0, 25.0), Modifiers::ALT);
    let p = path_of(layer(&b, BOX), item);
    near(&p.vertices[1], &[170.0, 85.0]);
    near(&p.vertices[3], &[-30.0, -15.0]);
    b.undo();
    let right = b.at("Resize selected vertices (right)");
    b.drag(right, right + by(&b, 100.0, 0.0), Modifiers::SHIFT);
    let p = path_of(layer(&b, BOX), item);
    near(&p.vertices[1], &[220.0, 85.0]);
    b.undo();

    // A quarter of a turn from outside a corner, around (70, 35).
    let centre = b.screen(290.0, 165.0);
    let corner = b.at("Resize selected vertices (top right)");
    let from = corner + (corner - centre).normalized() * 14.0;
    let to = centre + egui::emath::Rot2::from_angle(90f32.to_radians()) * (from - centre);
    b.drag(from, to, Modifiers::SHIFT);
    let p = path_of(layer(&b, BOX), item);
    near(&p.vertices[0], &[95.0, 85.0]);
    near(&p.out_tangents[0], &[0.0, 20.0]);
    b.undo();
    assert_eq!(path_of(layer(&b, BOX), item), start);

    // The same by numbers.
    let h = &mut b.h;
    enter(h, "Vertices, width", "200");
    let now = |h: &Window| path_of(&comp(h).layers[&BOX], item);
    near(
        &now(h).vertices.concat(),
        &[170.0, 10.0, 170.0, 60.0, -30.0, 60.0, -30.0, 10.0],
    );
    enter(h, "Vertices, X", "100");
    near(&now(h).vertices[0], &[200.0, 10.0]);
    press(h, Modifiers::COMMAND, Key::Z);
    press(h, Modifiers::COMMAND, Key::Z);
    enter(h, "Turn vertices by", "90");
    near(&now(h).vertices[0], &[95.0, 85.0]);
    enter(h, "Turn vertices by", "90");
    near(&now(h).vertices[0], &[20.0, 60.0]);
}

#[test]
fn the_edge_of_a_mask_is_made_soft_vertex_by_vertex() {
    let Some(_turn) = gpu() else { return };
    let mut b = masked();
    let item = mask(layer(&b, BOX), 0);
    let soft = |b: &Bench| path_of(layer(b, BOX), item).feather;
    let steps = undo_steps(&b.h);
    b.click(b.at("Vertex 1 of Mask 1"), NONE);
    let handle = "Softness at vertex 1 of Mask 1";
    // Out of the upper right corner.
    let out = (b.screen(1.0, 0.0) - b.screen(0.0, 0.0)).x / 2f32.sqrt();
    let by = |far: f32| egui::vec2(out * far, -out * far);
    b.drag(b.at(handle), b.at(handle) + by(30.0), NONE);
    near(&soft(&b), &[30.0, 0.0, 0.0, 0.0]);
    assert_eq!(undo_steps(&b.h), steps + 1, "one step");
    // It stands where the softness ends now; back past the vertex it goes inwards.
    b.drag(b.at(handle), b.at(handle) + by(-45.0), NONE);
    near(&soft(&b), &[-15.0, 0.0, 0.0, 0.0]);
    b.undo();
    b.undo();
    assert!(soft(&b).is_empty(), "hard, as it was");

    // Two at once, also by a number.
    b.click(b.at("Vertex 2 of Mask 1"), Modifiers::SHIFT);
    b.drag(b.at(handle), b.at(handle) + by(10.0), NONE);
    near(&soft(&b), &[10.0, 10.0, 0.0, 0.0]);
    enter(&mut b.h, "Vertices, feather", "25");
    near(&soft(&b), &[25.0, 25.0, 0.0, 0.0]);
    enter(&mut b.h, "Vertices, feather", "0");
    assert!(soft(&b).is_empty());
    // A single vertex is moved by numbers, too.
    b.click(b.at("Vertex 3 of Mask 1"), NONE);
    enter(&mut b.h, "Vertices, X", "5");
    near(&path_of(layer(&b, BOX), item).vertices[2], &[5.0, 60.0]);
    assert!(
        b.h.query_by_label("Vertices, width").is_none(),
        "one has no size"
    );
}

#[test]
fn figures_become_paths_without_a_change_to_the_picture() {
    let Some(_turn) = gpu() else { return };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    press(&mut b.h, Modifiers::COMMAND | Modifiers::ALT, Key::F);
    let (id, _) = top(&b);
    let h = &mut b.h;
    let now = |h: &Window| comp(h).layers[&id].clone();
    pick(h, "Add: Shape Layer 1");
    choose(h, "Star");
    let star = now(h).shapes[0].walk()[1].id;
    // It turns and grows.
    let at = LayerRef {
        comp: COMP,
        layer: id,
    };
    let keys = [(0, 0.0), (1, 100.0)].map(|(s, v)| Command::SetKey {
        at,
        path: Shape::prop(star, props::ROTATION_Z),
        key: Keyframe::linear(
            Time(s * mish_core::time::FLICKS_PER_SECOND),
            Value::Scalar(v),
            1,
        ),
    });
    let s = h.state_mut().session.as_mut().expect("session");
    for k in keys {
        assert!(s.apply_in(k, None));
    }
    h.run_steps(2);
    let before = now(h);
    let steps = undo_steps(h);
    // The whole figure is selected: what makes a path in it is changed.
    pick(h, "Star 1");
    press(h, Modifiers::COMMAND | Modifiers::ALT, Key::B);
    let after = now(h);
    assert_eq!(
        find(&after.shapes, star).map(|s| &s.kind),
        Some(&ShapeKind::Path)
    );
    assert_eq!(undo_steps(h), steps + 1);
    let rate = comp(h).settings.frame_rate;
    for f in 0..40 {
        let t = rate.frame_to_time(f);
        let of = |l: &Layer| mish_render::vector::shape_outline(l, star, t).expect("an outline");
        let (a, b) = (of(&before), of(&after));
        assert_eq!(a.elements().len(), b.elements().len());
        let far = (a.control_box().x1 - b.control_box().x1).abs();
        assert!(far < 1e-6, "frame {f}: {far}");
    }
    // Paint and paths are no figures.
    pick(h, "Star 1");
    press(h, Modifiers::COMMAND | Modifiers::ALT, Key::B);
    assert_eq!(undo_steps(h), steps + 1, "nothing left to do");
    press(h, Modifiers::COMMAND, Key::Z);
    assert_eq!(now(h), before);
}

#[test]
fn the_properties_panel_has_masks_and_shapes() {
    let Some(_turn) = gpu() else { return };
    let mut b = masked();
    let h = &mut b.h;
    // The panel's line is above the timeline.
    let line = |h: &Window, label: &str| {
        // The control is to the right of its name.
        let all = h.get_all_by_label(label).map(|n| n.rect().center());
        let above = all.filter(|c| c.y < 560.0);
        let right = above.max_by(|a, b| a.x.total_cmp(&b.x));
        right.unwrap_or_else(|| panic!("no {label}"))
    };
    let at = line(h, "Show the properties of Mask 1");
    click(h, at);
    let inverted = line(h, "Inverted");
    click(h, inverted);
    assert!(comp(h).layers[&BOX].masks[0].inverted);
    let mode = line(h, "Mask Mode");
    click(h, mode);
    choose(h, "Intersect");
    assert_eq!(comp(h).layers[&BOX].masks[0].mode, MaskMode::Intersect);
    assert!(line(h, "Feather X").y > mode.y);
    line(h, "4 vertices");
}
