// SPDX-License-Identifier: GPL-3.0-only
//! The Character and Paragraph panels used through their controls.
//!
//! Needs a GPU, as the viewer does; without one it skips, unless MISH_REQUIRE_GPU=1.

use super::handle_tests::{BOX, Bench, COMP, OTHER, the_box};
use super::viewer_tests::gpu;
use super::writing_tests as writing;
use crate::panels::Panel;
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers};
use egui_kittest::kittest::{NodeT as _, Queryable};
use mish_core::layer::props;
use mish_core::property::path;
use mish_core::time::FLICKS_PER_SECOND;
use mish_core::{Id, Layer, LayerKind, Time, Value};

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

/// Width, corners and order of the stroke, for all texts that are selected.
#[test]
fn letters_get_a_stroke() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench(Panel::Character);
    // The panel is higher than it has room for here.
    b.h.get_by_label("Stroke above the fill").scroll_to_me();
    b.h.run_steps(5);
    assert_eq!(value(&b, OTHER, props::STROKE_WIDTH), None);
    enter(&mut b, "Stroke Width", "6");
    for id in [OTHER, THIRD] {
        assert_eq!(value(&b, id, props::STROKE_WIDTH), Some(Value::Scalar(6.0)));
    }
    assert_eq!(value(&b, LOCKED, props::STROKE_WIDTH), None);
    press(&mut b, "Stroke above the fill");
    assert_eq!(value(&b, OTHER, props::STROKE_ORDER), Some(Value::Enum(1)));
    b.h.get_by_role_and_label(Role::ComboBox, "Corners").click();
    b.h.run_steps(3);
    b.h.get_by_label("Bevel").click();
    b.h.run_steps(3);
    assert_eq!(value(&b, THIRD, props::STROKE_JOIN), Some(Value::Enum(2)));
    b.undo();
    b.undo();
    b.undo();
    assert_eq!(value(&b, OTHER, props::STROKE_WIDTH), None);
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

fn layer(b: &Bench, id: Id) -> Layer {
    let s = b.h.state().session.as_ref().expect("session");
    let c = s.doc.project().comp(COMP).expect("comp");
    c.layers.get(&id).expect("the layer").clone()
}

fn written(b: &Bench, id: Id) -> String {
    match layer(b, id).kind {
        LayerKind::Text { text, .. } => text,
        other => panic!("{other:?}"),
    }
}

/// The text layer that is on top.
fn top(b: &Bench) -> Id {
    let s = b.h.state().session.as_ref().expect("session");
    let c = s.doc.project().comp(COMP).expect("comp");
    c.layers_in_order().next().expect("a layer").0
}

/// A control of the panels at the left, by its role and name.
fn control(b: &Bench, role: Role, label: &str) -> egui::Pos2 {
    b.h.get_all_by_role_and_label(role, label)
        .map(|n| n.rect().center())
        .find(|p| p.x < 400.0)
        .unwrap_or_else(|| panic!("no {label} in the panel"))
}

fn font_of(b: &Bench, id: Id) -> String {
    match value(b, id, props::FONT) {
        Some(Value::Text(f)) => f,
        other => panic!("{other:?}"),
    }
}

/// The letters of a text in its composition: which, and where, without a parent.
fn letters(l: &Layer) -> Vec<(u32, [f64; 2])> {
    let LayerKind::Text { text, .. } = &l.kind else {
        panic!("not a text");
    };
    let m = mish_anim::transform::transform_at(l, Time::ZERO);
    let laid = mish_text::layout(text, &mish_render::text_style(l, Time::ZERO));
    let (a, p) = (m.anchor, m.position);
    let at = |x: f64, y: f64| [x - a[0] + p[0], y - a[1] + p[1]];
    laid.glyphs
        .iter()
        .map(|g| (g.glyph, at(g.x, g.y)))
        .collect()
}

#[track_caller]
fn assert_same(a: &[(u32, [f64; 2])], b: &[(u32, [f64; 2])]) {
    assert_eq!(a.len(), b.len());
    for ((g, p), (h, q)) in a.iter().zip(b) {
        assert_eq!(g, h);
        let near = (p[0] - q[0]).hypot(p[1] - q[1]) < 1e-6;
        assert!(near, "{p:?} {q:?}");
    }
}

#[test]
fn a_font_is_found_by_its_name_and_has_styles() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench(Panel::Character);
    let list = control(&b, Role::ComboBox, "Font");
    b.click(list, Modifiers::NONE);
    b.h.get_by_label("Find a font");
    b.h.event(Event::Text("plex mo".into()));
    b.h.run_steps(3);
    b.h.key_press(Key::Enter);
    b.h.run_steps(3);
    for id in [OTHER, THIRD] {
        assert_eq!(font_of(&b, id), "IBM Plex Mono");
    }
    assert_eq!(font_of(&b, LOCKED), mish_text::DEFAULT_FONT);
    assert!(b.h.query_by_label("Find a font").is_none(), "it closed");
    b.undo();
    assert_eq!(font_of(&b, OTHER), mish_text::DEFAULT_FONT);

    let list = control(&b, Role::ComboBox, "Font style");
    b.click(list, Modifiers::NONE);
    b.h.get_by_label("SemiBold").click();
    b.h.run_steps(3);
    assert_eq!(font_of(&b, THIRD), "IBM Plex Sans SemiBold");
}

/// Trying one font after another is a single step to undo.
#[test]
fn the_arrows_go_through_the_fonts() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench(Panel::Character);
    b.select(&[OTHER]);
    let list = control(&b, Role::ComboBox, "Font");
    b.click(list, Modifiers::NONE);
    b.h.event(Event::Text("ibm plex".into()));
    b.h.run_steps(3);
    let found: Vec<&String> = mish_text::families()
        .iter()
        .filter(|f| f.to_lowercase().starts_with("ibm plex"))
        .collect();
    let at = found.iter().position(|f| *f == mish_text::DEFAULT_FONT);
    let at = at.expect("the shipped font");
    for _ in 0..found.len() {
        b.h.key_press(Key::ArrowUp);
        b.h.run_steps(2);
    }
    assert_eq!(font_of(&b, OTHER), *found[0]);
    assert!(at > 0, "Mono comes before Sans");
    b.h.key_press(Key::Enter);
    b.h.run_steps(3);
    assert_eq!(font_of(&b, OTHER), *found[0], "Enter keeps it");
    b.undo();
    assert_eq!(font_of(&b, OTHER), mish_text::DEFAULT_FONT);
}

#[test]
fn a_font_that_is_not_here_is_told_and_found() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut lost = text("Lost", 50.0);
    let font = path(&[props::TEXT, props::FONT]);
    lost.props.get_mut(&font).expect("a font").value = Value::Text("No Such Font Bold".into());
    let mut b = Bench::new(vec![
        (BOX, the_box()),
        (OTHER, text("One", 50.0)),
        (THIRD, lost),
    ]);
    let told = "“No Such Font Bold” is not on this computer. IBM Plex Sans is shown instead.";
    // It is looked for in the background.
    for _ in 0..200 {
        if !b.h.state().gone.fonts().is_empty() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        b.h.run_steps(1);
    }
    b.h.run_steps(2);
    b.h.get_by_label("1 font is missing");
    b.h.get_by_label("Show").click();
    b.h.run_steps(4);
    assert_eq!(b.selected(), [THIRD]);
    assert!(b.h.query_all_by_label(told).count() > 0);
    b.select(&[OTHER]);
    assert_eq!(b.h.query_all_by_label(told).count(), 0);
}

#[test]
fn the_text_tool_makes_lines_and_boxes_to_write_in() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    b.h.key_press(Key::T);
    b.h.run_steps(2);
    let at = b.screen(100.0, 60.0);
    b.click(at, Modifiers::NONE);
    b.h.run_steps(3);
    let line = top(&b);
    assert_ne!(line, BOX);
    assert_eq!(b.selected(), [line]);
    b.assert_value(line, props::POSITION, &[100.0, 60.0, 0.0]);
    // What is typed takes the place of the text it began with, and is seen at once.
    b.h.event(Event::Text("Hello".into()));
    b.h.run_steps(2);
    assert_eq!(written(&b, line), "Hello");
    b.h.event(Event::Text(" there".into()));
    b.h.run_steps(2);
    assert_eq!(written(&b, line), "Hello there");
    b.h.state_mut().session.as_mut().expect("session").undo();
    b.h.run_steps(2);
    assert_eq!(written(&b, line), "Title", "one step");
    assert_eq!(value(&b, line, props::BOX_SIZE), None);

    // A drag makes a box, with the layer's origin in its middle.
    b.drag(
        b.screen(300.0, 200.0),
        b.screen(500.0, 300.0),
        Modifiers::NONE,
    );
    b.h.run_steps(3);
    let framed = top(&b);
    assert_ne!(framed, line);
    b.assert_value(framed, props::POSITION, &[400.0, 250.0, 0.0]);
    let size = |b: &Bench, name| match value(b, framed, name) {
        Some(Value::Vec2(v)) => v.map(|v| v.round()),
        other => panic!("{other:?}"),
    };
    assert_eq!(size(&b, props::BOX_SIZE), [200.0, 100.0]);
    assert_eq!(size(&b, props::BOX_POSITION), [-100.0, -50.0]);
    let long = "one two three four five six seven eight nine ten eleven twelve";
    b.h.event(Event::Text(long.into()));
    b.h.run_steps(2);
    assert_eq!(written(&b, framed), long);

    // A handle moves its side; the lines go with it.
    let lines = |b: &Bench| {
        let l = layer(b, framed);
        mish_text::layout(long, &mish_render::text_style(&l, Time::ZERO)).lines
    };
    let before = lines(&b).len();
    let right = b.at("Text box of Title (right)");
    b.drag(
        right,
        right - egui::Vec2::X * 100.0 * b.scale.x,
        Modifiers::NONE,
    );
    assert_eq!(size(&b, props::BOX_SIZE), [100.0, 100.0]);
    assert_eq!(size(&b, props::BOX_POSITION), [-100.0, -50.0]);
    assert!(lines(&b)[0].text.end < 14, "{before} {:?}", lines(&b));
    b.undo();
    assert_eq!(size(&b, props::BOX_SIZE), [200.0, 100.0]);

    // A click on a text is for that text, wherever the letters are in its box.
    b.click(b.screen(490.0, 290.0), Modifiers::NONE);
    assert_eq!(top(&b), framed, "nothing new");
    assert_eq!(b.selected(), [framed]);
}

#[test]
fn a_text_goes_into_a_box_and_out_without_moving() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench(Panel::Paragraph);
    b.select(&[OTHER]);
    press(&mut b, "Centre");
    let before = letters(&layer(&b, OTHER));
    assert!(b.h.query_by_label("Justify all lines").is_none());
    press(&mut b, "In a box");
    assert!(value(&b, OTHER, props::BOX_SIZE).is_some());
    assert_same(&letters(&layer(&b, OTHER)), &before);
    b.h.get_all_by_label("Justify all lines")
        .next()
        .expect("there now");

    // Narrower, it breaks into lines; they stay what they are without the box.
    let text = "several words that need more than one line";
    b.undo();
    let at = mish_core::LayerRef {
        comp: COMP,
        layer: OTHER,
    };
    let kind = LayerKind::Text {
        text: text.into(),
        letters: Default::default(),
    };
    let s = b.h.state_mut().session.as_mut().expect("session");
    assert!(s.apply_in(mish_core::Command::SetLayerKind { at, kind }, None));
    b.h.run_steps(2);
    press(&mut b, "In a box");
    enter(&mut b, "Box width", "300");
    let framed = letters(&layer(&b, OTHER));
    press(&mut b, "In a box");
    assert!(written(&b, OTHER).lines().count() > 2);
    assert_eq!(value(&b, OTHER, props::BOX_SIZE), None);
    assert_same(&letters(&layer(&b, OTHER)), &framed);

    // A height that is too small is told.
    b.undo();
    enter(&mut b, "Box height", "70");
    let told = |b: &Bench| {
        b.h.query_all_by_label_contains("not fit into the box")
            .count()
    };
    assert_eq!(told(&b), 1);
    press(&mut b, "Auto");
    assert_eq!(told(&b), 0);
}

/// What a control of the panels at the left says it has.
fn said(b: &Bench, role: Role, label: &str) -> String {
    b.h.get_all_by_role_and_label(role, label)
        .find(|n| n.rect().center().x < 400.0)
        .unwrap_or_else(|| panic!("no {label} in the panel"))
        .accesskit_node()
        .value()
        .unwrap_or_default()
}

#[test]
fn numbers_that_differ_are_a_dash_until_one_is_set() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench(Panel::Character);
    let size = |b: &Bench, id| value(b, id, props::FONT_SIZE);
    let both = |b: &Bench| [size(b, OTHER), size(b, THIRD)];
    let of = |a: f64, b: f64| [Some(Value::Scalar(a)), Some(Value::Scalar(b))];
    assert_eq!(said(&b, Role::Slider, "Size"), "Mixed");
    assert_ne!(said(&b, Role::Slider, "Tracking"), "Mixed");
    // The leading follows the size.
    assert_eq!(said(&b, Role::Slider, "Leading"), "Mixed");

    // What the first one has already is for the others too.
    enter(&mut b, "Size", "50");
    assert_eq!(both(&b), of(50.0, 50.0));
    assert_ne!(said(&b, Role::Slider, "Size"), "Mixed");
    b.undo();
    assert_eq!(both(&b), of(50.0, 80.0));
    assert_eq!(said(&b, Role::Slider, "Size"), "Mixed");

    // A drag begins at the first one: 20 points at a half each.
    let at = control(&b, Role::Slider, "Size");
    b.drag(at, at + egui::vec2(20.0, 0.0), Modifiers::NONE);
    assert_eq!(both(&b), of(60.0, 60.0));
    b.undo();
    assert_eq!(both(&b), of(50.0, 80.0), "one step to undo");

    b.select(&[THIRD]);
    assert_ne!(said(&b, Role::Slider, "Size"), "Mixed");
}

#[test]
fn fonts_that_differ_keep_their_families_with_another_style() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench(Panel::Character);
    b.select(&[THIRD]);
    b.click(control(&b, Role::ComboBox, "Font"), Modifiers::NONE);
    b.h.event(Event::Text("plex mo".into()));
    b.h.run_steps(3);
    b.h.key_press(Key::Enter);
    b.h.run_steps(3);
    b.select(&[OTHER, THIRD]);
    assert_eq!(said(&b, Role::ComboBox, "Font"), "Mixed");
    let style = said(&b, Role::ComboBox, "Font style");
    assert_eq!(style, "Regular", "that is the same");

    // Only styles that both have are offered.
    let [sans, mono] = ["IBM Plex Sans", "IBM Plex Mono"].map(mish_text::styles);
    let another = sans.iter().find(|s| **s != style && mono.contains(s));
    if let Some(another) = another {
        b.click(control(&b, Role::ComboBox, "Font style"), Modifiers::NONE);
        for s in sans.iter().filter(|s| !mono.contains(s)) {
            assert!(b.h.query_by_label(s).is_none(), "{s}");
        }
        b.h.get_by_label(another).click();
        b.h.run_steps(3);
        assert_eq!(font_of(&b, OTHER), format!("IBM Plex Sans {another}"));
        assert_eq!(font_of(&b, THIRD), format!("IBM Plex Mono {another}"));
        b.undo();
    }

    // A family is for all of them.
    b.click(control(&b, Role::ComboBox, "Font"), Modifiers::NONE);
    b.h.event(Event::Text("plex sans".into()));
    b.h.run_steps(3);
    b.h.key_press(Key::Enter);
    b.h.run_steps(3);
    assert_eq!(
        [OTHER, THIRD].map(|id| font_of(&b, id)),
        [mish_text::DEFAULT_FONT; 2]
    );
    assert_eq!(said(&b, Role::ComboBox, "Font"), "IBM Plex Sans");
}

/// Without letters that are marked the panel is about all of them.
#[test]
fn letters_of_one_text_differ_too() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut one = text("One two", 50.0);
    let LayerKind::Text { letters, .. } = &mut one.kind else {
        panic!("a text");
    };
    let red = Value::Color([1.0, 0.0, 0.0, 1.0]);
    letters.set(4..7, props::FONT_SIZE, Some(&Value::Scalar(90.0)));
    letters.set(4..7, props::FILL_COLOR, Some(&red));
    let mut b = Bench::new(vec![(BOX, the_box()), (OTHER, one)]);
    let dock = &mut b.h.state_mut().dock;
    let tab = dock.find_tab(&Panel::Character).expect("the panel");
    let _ = dock.set_active_tab(tab);
    b.select(&[OTHER]);
    assert_eq!(said(&b, Role::Slider, "Size"), "Mixed");
    let colours = said(&b, Role::ColorWell, "Colour");
    let [first, second] = colours
        .strip_prefix("Mixed: ")
        .and_then(|c| c.split_once(", "))
        .map(|(a, b)| [a, b])
        .expect("two colours");
    assert_eq!(second, "#FF0000");
    assert_ne!(first, second);
    // The Properties panel says it as well.
    let all = b.h.get_all_by_role_and_label(Role::Slider, "Size");
    let mixed = all.filter(|n| n.accesskit_node().value().as_deref() == Some("Mixed"));
    assert_eq!(mixed.count(), 2);

    enter(&mut b, "Size", "40");
    assert_eq!(
        value(&b, OTHER, props::FONT_SIZE),
        Some(Value::Scalar(40.0))
    );
    assert_ne!(said(&b, Role::Slider, "Size"), "Mixed");
    let (_, letters) = writing::written(&b, OTHER);
    let own = letters.at(4).expect("the colour stays");
    assert_eq!((own.len(), own.get(props::FILL_COLOR)), (1, Some(&red)));
}

/// Some letters are marked in the viewer: then it is about these.
#[test]
fn letters_that_are_marked_differ_or_not() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = writing::bench("Big word", 0.0);
    b.click(writing::letter(&b, 8), Modifiers::NONE);
    let word = writing::WORD | Modifiers::SHIFT;
    writing::press(&mut b, word, Key::ArrowLeft);
    writing::enter(&mut b, Role::Slider, "Size", "90");
    assert_ne!(said(&b, Role::Slider, "Size"), "Mixed", "only the word");
    // The keyboard is with the field now.
    let [first, last] = [0, 8].map(|byte| writing::letter(&b, byte));
    b.drag(last, first, Modifiers::NONE);
    assert_eq!(said(&b, Role::Slider, "Size"), "Mixed", "both words");
    assert_ne!(said(&b, Role::Slider, "Tracking"), "Mixed");
    writing::enter(&mut b, Role::Slider, "Size", "30");
    let (text, letters) = writing::written(&b, OTHER);
    assert_eq!(text, "Big word");
    let size = |byte| letters.at(byte).and_then(|own| own.get(props::FONT_SIZE));
    assert_eq!([size(0), size(7)], [Some(&Value::Scalar(30.0)); 2]);
}

const AXES: &str = "Mish Test Axes";

/// Scroll the panel at the left down: it is higher than it has room for.
fn show_the_end(b: &mut Bench) {
    b.h.get_all_by_label("Stroke above the fill")
        .find(|n| n.rect().center().x < 400.0)
        .expect("the end of the panel")
        .scroll_to_me();
    b.h.run_steps(5);
}

/// A text in a variable font whose letters are boxes.
fn in_axes(mut l: Layer) -> Layer {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let font = include_bytes!("../../../mish-text/tests/fonts/axes.ttf");
        assert!(mish_text::add_font(font.to_vec(), AXES));
    });
    let font = l.props.get_mut(&path(&[props::TEXT, props::FONT]));
    font.expect("a font").value = Value::Text(AXES.into());
    l
}

/// Capitals and letters off the line are buttons, and once more is back.
#[test]
fn letters_become_capitals_and_leave_the_line() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench(Panel::Character);
    let both = |b: &Bench, name: &str| [OTHER, THIRD].map(|id| value(b, id, name));
    press(&mut b, "Small capitals");
    assert_eq!(
        both(&b, props::LETTER_CASE),
        [Some(Value::Enum(1)), Some(Value::Enum(1))]
    );
    press(&mut b, "All capitals");
    assert_eq!(
        both(&b, props::LETTER_CASE),
        [Some(Value::Enum(2)), Some(Value::Enum(2))]
    );
    press(&mut b, "All capitals");
    assert_eq!(
        both(&b, props::LETTER_CASE),
        [Some(Value::Enum(0)), Some(Value::Enum(0))]
    );
    press(&mut b, "Subscript");
    assert_eq!(
        value(&b, OTHER, props::LETTER_POSITION),
        Some(Value::Enum(2))
    );
    assert_eq!(value(&b, LOCKED, props::LETTER_POSITION), None);
    for _ in 0..4 {
        b.undo();
    }
    assert_eq!(both(&b, props::LETTER_CASE), [None, None]);
    assert_eq!(both(&b, props::LETTER_POSITION), [None, None]);
}

/// The features of the fonts are in a list that stays open, each switched for every text.
#[test]
fn features_of_the_font_are_switched_on_and_off() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench(Panel::Character);
    press(&mut b, "OpenType");
    b.h.get_by_role_and_label(Role::CheckBox, "Ligatures")
        .click();
    b.h.run_steps(3);
    b.h.get_by_role_and_label(Role::CheckBox, "Zero with a mark")
        .click();
    b.h.run_steps(3);
    for id in [OTHER, THIRD] {
        let now = value(&b, id, props::FONT_FEATURES);
        assert_eq!(now, Some(Value::Text("liga=0 zero".into())));
    }
    // The keys are for the list while it is open.
    b.h.key_press(Key::Escape);
    b.h.run_steps(3);
    b.undo();
    let now = value(&b, THIRD, props::FONT_FEATURES);
    assert_eq!(now, Some(Value::Text("liga=0".into())));
    b.undo();
    assert_eq!(value(&b, THIRD, props::FONT_FEATURES), None);
}

/// Axes have numbers in the panel and rows in the timeline, and give way to a style.
#[test]
fn a_variable_font_has_its_axes_in_the_panel() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(vec![(BOX, the_box()), (OTHER, in_axes(text("AB", 50.0)))]);
    let dock = &mut b.h.state_mut().dock;
    let tab = dock.find_tab(&Panel::Character).expect("the panel");
    let _ = dock.set_active_tab(tab);
    b.select(&[OTHER]);
    // The panel is higher than it has room for here.
    show_the_end(&mut b);
    enter(&mut b, "Weight", "650");
    assert_eq!(value(&b, OTHER, "axis_wght"), Some(Value::Scalar(650.0)));
    // By the name that the font has for it, and no further than it goes.
    enter(&mut b, "Headroom", "400");
    assert_eq!(value(&b, OTHER, "axis_HOLE"), Some(Value::Scalar(100.0)));
    let s = b.h.state().session.as_ref().expect("a project");
    let c = s.doc.project().comps().next().expect("a composition").2;
    let rows = crate::timeline::all_props(&c.layers[&OTHER]);
    let names: Vec<&str> = rows.iter().map(|(key, _)| crate::i18n::tr(key)).collect();
    assert!(
        names.contains(&"Weight") && names.contains(&"Headroom"),
        "{names:?}"
    );
    // A style says where the weight is; the other axis is not its matter.
    b.h.get_all_by_role_and_label(Role::ComboBox, "Font style")
        .find(|n| n.rect().center().x < 400.0)
        .expect("a list of styles")
        .scroll_to_me();
    b.h.run_steps(5);
    b.click(control(&b, Role::ComboBox, "Font style"), Modifiers::NONE);
    b.h.get_by_label("Bold").click();
    b.h.run_steps(3);
    let font = value(&b, OTHER, props::FONT);
    assert_eq!(font, Some(Value::Text("Mish Test Axes Bold".into())));
    assert_eq!(value(&b, OTHER, "axis_wght"), None);
    assert_eq!(value(&b, OTHER, "axis_HOLE"), Some(Value::Scalar(100.0)));
    b.undo();
    assert_eq!(value(&b, OTHER, "axis_wght"), Some(Value::Scalar(650.0)));
    show_the_end(&mut b);
    press(&mut b, "As in the style");
    assert_eq!(value(&b, OTHER, "axis_wght"), None);
    assert_eq!(value(&b, OTHER, "axis_HOLE"), None);
    b.undo();
    assert_eq!(value(&b, OTHER, "axis_HOLE"), Some(Value::Scalar(100.0)));
}

/// What is marked while writing is changed alone, also when the whole text is somewhere on an
/// axis, and a style that is chosen for it counts.
#[test]
fn marked_letters_have_case_features_and_axes_of_their_own() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut l = in_axes(writing::line("AB AB", 0.0));
    let weight = mish_core::Property::new(Value::Scalar(650.0));
    l.props.insert(&path(&[props::TEXT, "axis_wght"]), weight);
    let mut b = writing::bench_of(l);
    b.click(writing::letter(&b, 5), Modifiers::NONE);
    let word = writing::WORD | Modifiers::SHIFT;
    writing::press(&mut b, word, Key::ArrowLeft);
    let own = |b: &Bench, name: &str| {
        let (_, letters) = writing::written(b, OTHER);
        assert_eq!(letters.at(0), None, "the first word stays");
        letters.at(3).and_then(|own| own.get(name)).cloned()
    };
    press(&mut b, "Superscript");
    assert_eq!(own(&b, props::LETTER_POSITION), Some(Value::Enum(1)));
    assert_eq!(value(&b, OTHER, props::LETTER_POSITION), None);
    press(&mut b, "OpenType");
    b.h.get_by_role_and_label(Role::CheckBox, "Pointed").click();
    b.h.run_steps(3);
    b.h.key_press(Key::Escape);
    b.h.run_steps(3);
    let pointed = Value::Text("ss01".into());
    assert_eq!(own(&b, props::FONT_FEATURES), Some(pointed));
    b.click(control(&b, Role::ComboBox, "Font style"), Modifiers::NONE);
    b.h.get_by_label("Bold").click();
    b.h.run_steps(3);
    assert_eq!(own(&b, "axis_wght"), Some(Value::Scalar(700.0)));
    show_the_end(&mut b);
    writing::enter(&mut b, Role::Slider, "Weight", "200");
    assert_eq!(own(&b, "axis_wght"), Some(Value::Scalar(200.0)));
    assert_eq!(value(&b, OTHER, "axis_wght"), Some(Value::Scalar(650.0)));
}

/// An animator is made, given another property and a selector, set, moved over the timeline and
/// taken away, all with the controls there are for it.
#[test]
fn animators_are_made_and_set_in_the_timeline() {
    use mish_core::animator::{Animator, RangeShape, SelectorKind, Unit};
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench(Panel::Character);
    b.select(&[OTHER]);
    let layer = |b: &Bench| -> Layer {
        let s = b.h.state().session.as_ref().expect("a project");
        let c = s.doc.project().comps().next().expect("a composition").2;
        c.layers[&OTHER].clone()
    };
    // The panel of properties has a button for it.
    // It comes after everything else, below what there is room for.
    b.h.get_by_role_and_label(Role::Button, "Add an animator")
        .scroll_to_me();
    b.h.run_steps(5);
    b.h.get_by_role_and_label(Role::Button, "Add an animator")
        .click();
    b.h.run_steps(3);
    b.h.get_by_label("Rise by letters").click();
    b.h.run_steps(4);
    let l = layer(&b);
    assert_eq!(l.animators.len(), 1);
    let a = l.animators[0].clone();
    assert_eq!(a.name, "Rise by letters 1");
    let opacity = Animator::prop(a.id, props::OPACITY);
    assert_eq!(
        l.props.get(&opacity).map(|p| p.value.clone()),
        Some(Value::Scalar(0.0))
    );
    let offset = Animator::prop(a.selectors[0].id, props::OFFSET);
    assert_eq!(l.props.get(&offset).expect("the offset").keys.len(), 2);
    // Its row in the timeline is open, and adds more to it.
    let add = "Add: Rise by letters 1";
    b.h.get_by_label(add).click();
    b.h.run_steps(3);
    // Nothing else in the window is called so.
    b.h.get_by_label("Skew").click();
    b.h.run_steps(3);
    let skew = Animator::prop(a.id, props::SKEW);
    assert!(layer(&b).props.get(&skew).is_some());
    b.h.get_by_label(add).click();
    b.h.run_steps(3);
    b.h.get_by_label("Wiggle").click();
    b.h.run_steps(3);
    let now = layer(&b).animators[0].clone();
    assert_eq!(now.selectors[1].kind, SelectorKind::WIGGLE);
    // The shape of the range is chosen in its row.
    b.h.get_by_label("Shape: Range").click();
    b.h.run_steps(3);
    b.h.get_by_label("Triangle").click();
    b.h.run_steps(3);
    let kind = layer(&b).animators[0].selectors[0].kind;
    let triangle = |k| {
        matches!(
            k,
            SelectorKind::Range {
                shape: RangeShape::Triangle,
                ..
            }
        )
    };
    assert!(triangle(kind));
    b.h.get_by_label("On: Rise by letters 1").click();
    b.h.run_steps(3);
    assert!(!layer(&b).animators[0].enabled);
    for _ in 0..5 {
        b.undo();
    }
    assert!(layer(&b).animators.is_empty());
    assert_eq!(a.selectors[0].unit, Unit::LettersWithoutSpaces);
}

/// A mask on a text is chosen as its path in the panel, does not cut it, and a click on a letter
/// there puts the cursor in front of it.
#[test]
fn a_text_is_put_on_a_mask_and_written_there() {
    use mish_core::drawing::{Mask, MaskMode};
    use mish_core::value::BezierPath;
    let Some(_turn) = gpu() else {
        return;
    };
    // A line that goes down through the frame.
    let mut l = writing::line("Going down", 0.0);
    let mask = Mask::new(Id(50), "Way");
    let way = BezierPath {
        vertices: vec![[200.0, -40.0], [200.0, 220.0]],
        in_tangents: vec![[0.0; 2]; 2],
        out_tangents: vec![[0.0; 2]; 2],
        ..BezierPath::default()
    };
    l.masks.push_back(mask);
    let own = Mask::props(way);
    for (p, prop) in own.walk() {
        l.props.insert(&Mask::prop(Id(50), &p[0]), prop.clone());
    }
    let mut b = Bench::new(vec![(BOX, the_box()), (OTHER, l)]);
    let dock = &mut b.h.state_mut().dock;
    let tab = dock.find_tab(&Panel::Paragraph).expect("the panel");
    let _ = dock.set_active_tab(tab);
    b.select(&[OTHER]);
    let layer = |b: &Bench| -> Layer {
        let s = b.h.state().session.as_ref().expect("a project");
        let c = s.doc.project().comps().next().expect("a composition").2;
        c.layers[&OTHER].clone()
    };
    b.h.get_all_by_role_and_label(Role::ComboBox, "Along a mask")
        .find(|n| n.rect().center().x < 400.0)
        .expect("the choice of a path")
        .scroll_to_me();
    b.h.run_steps(5);
    b.click(control(&b, Role::ComboBox, "Along a mask"), Modifiers::NONE);
    b.h.get_all_by_label("Way")
        .find(|n| n.rect().center().x < 400.0)
        .expect("the mask in the list")
        .click();
    b.h.run_steps(4);
    let now = layer(&b);
    assert_eq!(now.text_path.map(|p| p.mask), Some(Id(50)));
    assert_eq!(
        now.masks[0].mode,
        MaskMode::None,
        "it does not cut the text"
    );
    // One step for both.
    b.undo();
    assert_eq!(
        (layer(&b).text_path, layer(&b).masks[0].mode),
        (None, MaskMode::Add)
    );
    b.h.key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    b.h.run_steps(3);
    let now = layer(&b);
    assert!(now.text_path.is_some());

    // The third letter is on the way down, to the right of the line.
    let text = "Going down";
    let laid = mish_text::layout(text, &mish_render::text_style(&now, Time::ZERO));
    let rails = mish_render::vector::rails_of(&now, &laid, Time::ZERO).expect("a path");
    let x = laid.caret(text, 2).expect("a place").x;
    let p = rails.place(0, x) * mish_vector::kurbo::Point::new(x, -10.0);
    b.h.key_press(Key::T);
    b.h.run_steps(2);
    let at = b.screen(100.0 + p.x, 100.0 + p.y);
    b.click(at, Modifiers::NONE);
    writing::write(&mut b, "X");
    assert_eq!(writing::written(&b, OTHER).0, "GoXing down");
}

/// Shapes made of texts on their way look the same as the texts did, and one step takes them
/// back.
#[test]
fn shapes_made_of_a_text_look_like_it() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut one = text("Shape it", 60.0);
    one.props
        .get_mut(&path(&[props::TRANSFORM, props::POSITION]))
        .expect("a position")
        .value = Value::Vec3([60.0, 200.0, 0.0]);
    for (name, v) in [
        (props::STROKE_WIDTH, Value::Scalar(5.0)),
        (props::STROKE_COLOR, Value::Color([0.9, 0.3, 0.1, 1.0])),
        (props::LETTER_CASE, Value::Enum(1)),
    ] {
        let prop = mish_core::Property::new(v);
        one.props.insert(&path(&[props::TEXT, name]), prop);
    }
    let mut b = Bench::new(vec![(BOX, the_box()), (OTHER, one)]);
    b.select(&[OTHER]);
    b.go_to(0);
    let look = |b: &Bench| {
        let color = std::sync::Arc::new(mish_color::Ocio::new());
        let mut e = mish_render::Engine::new(mish_gpu::AdapterChoice::Auto, color).expect("a GPU");
        let p =
            b.h.state()
                .session
                .as_ref()
                .expect("a project")
                .doc
                .project();
        let how = mish_render::RenderSettings::default();
        let out = e.render_rgba8(p, COMP, 0, &how, &mish_render::NoMedia);
        out.expect("a frame").2
    };
    // Letters on their way: some are moved, faded and painted.
    let next =
        b.h.state()
            .session
            .as_ref()
            .expect("s")
            .doc
            .project()
            .peek_id();
    let l = {
        let s = b.h.state().session.as_ref().expect("a project");
        s.doc.project().comp(COMP).expect("comp").layers[&OTHER].clone()
    };
    let at = mish_core::LayerRef {
        comp: COMP,
        layer: OTHER,
    };
    let wave = crate::animators::New::Preset(crate::animators::Preset::RiseLetters);
    let half = Time(-FLICKS_PER_SECOND / 2);
    let (add, _) = crate::animators::add(next, at, &l, None, wave, half).expect("an animator");
    let s = b.h.state_mut().session.as_mut().expect("a project");
    assert!(s.apply_in(add, None));
    let before = look(&b);
    b.h.state_mut().run(crate::actions::Action::TextToShapes);
    b.h.run_steps(3);
    let c = {
        let s = b.h.state().session.as_ref().expect("a project");
        s.doc.project().comp(COMP).expect("comp").clone()
    };
    assert_eq!(c.order.len(), 3);
    let made = &c.layers[c.order.iter().nth(1).expect("above the text")];
    let made = if made.kind == LayerKind::Shape {
        made
    } else {
        &c.layers[&c.order[0]]
    };
    assert_eq!(made.name, "Shape it outlines");
    let after = look(&b);
    let far = before.iter().zip(&after).map(|(a, b)| a.abs_diff(*b)).max();
    let lit = before.chunks_exact(4).filter(|p| p[2] > 100).count();
    assert!(lit > 300, "there are letters: {lit}");
    // Where letters lie over each other, a line of one is above the fill of the next now.
    let off = before.chunks_exact(4).zip(after.chunks_exact(4));
    let off = off.filter(|(a, b)| a.iter().zip(*b).any(|(a, b)| a.abs_diff(*b) > 2));
    let off = off.count();
    assert!(off < 60, "{off} pixels differ, by {far:?} at most");
    b.undo();
    assert_eq!(look(&b), before);
}

/// The stopwatch by the text: what is written later is another keyframe, both show their own
/// text, and letters of the one that is seen are set.
#[test]
fn a_text_is_written_anew_at_another_time() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = writing::bench("First", 0.0);
    b.select(&[OTHER]);
    b.h.get_by_label("Animate the text").click();
    b.h.run_steps(3);
    let keys = |b: &Bench| -> Vec<(i64, String)> {
        let s = b.h.state().session.as_ref().expect("a project");
        let c = s.doc.project().comp(COMP).expect("comp");
        let prop = c.layers[&OTHER].props.get(&mish_anim::text::source());
        let all = prop.into_iter().flat_map(|p| p.keys.iter());
        let rate = c.settings.frame_rate;
        all.map(|k| match &k.value {
            Value::Text(t) => (rate.time_to_frame(k.time), t.clone()),
            other => panic!("{other:?}"),
        })
        .collect()
    };
    assert_eq!(keys(&b), [(0, "First".to_owned())]);
    b.go_to(25);
    // In the picture: all of it is marked and written over.
    b.click(writing::letter(&b, 2), Modifiers::NONE);
    writing::press(&mut b, Modifiers::COMMAND, Key::A);
    writing::write(&mut b, "Then");
    let both = [(0, "First".to_owned()), (25, "Then".to_owned())];
    assert_eq!(keys(&b), both);
    writing::press(&mut b, Modifiers::NONE, Key::Escape);
    let field = |b: &Bench| -> String {
        let all =
            b.h.get_all_by_role_and_label(Role::MultilineTextInput, "Text");
        let first = all.into_iter().next().expect("the field of the text");
        first.accesskit_node().value().unwrap_or_default()
    };
    assert_eq!(field(&b), "Then");
    b.go_to(10);
    assert_eq!(field(&b), "First");
    // Off again: the text that is seen stays.
    b.h.get_by_label("Animate the text").click();
    b.h.run_steps(3);
    assert!(keys(&b).is_empty());
    assert_eq!(writing::written(&b, OTHER).0, "First");
}

/// The button by the ways to justify: the lines go down and their box turns around its middle; a
/// click there puts the cursor between the letters. On a mask there is no such choice.
#[test]
fn lines_are_made_to_go_down_and_are_written_there() {
    use mish_core::drawing::Mask;
    use mish_core::value::BezierPath;
    const DOWN: &str = "Lines go down, from the right";
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(vec![(BOX, the_box()), (OTHER, writing::line("Going", 0.0))]);
    let dock = &mut b.h.state_mut().dock;
    let tab = dock.find_tab(&Panel::Paragraph).expect("the panel");
    let _ = dock.set_active_tab(tab);
    b.select(&[OTHER]);
    let pair = |b: &Bench, name| match value(b, OTHER, name) {
        Some(Value::Vec2(v)) => v,
        other => panic!("{other:?}"),
    };
    press(&mut b, "In a box");
    enter(&mut b, "Box width", "300");
    enter(&mut b, "Box height", "100");
    let ([x, y], size) = (pair(&b, props::BOX_POSITION), pair(&b, props::BOX_SIZE));
    assert_eq!(size, [300.0, 100.0]);
    press(&mut b, DOWN);
    assert_eq!(value(&b, OTHER, props::WRITING), Some(Value::Enum(1)));
    assert_eq!(pair(&b, props::BOX_SIZE), [100.0, 300.0]);
    let at = pair(&b, props::BOX_POSITION);
    assert_eq!(at, [x + 100.0, y - 100.0], "around the same middle");
    b.undo();
    assert_eq!(value(&b, OTHER, props::WRITING), None, "one step for all");
    assert_eq!(pair(&b, props::BOX_SIZE), size);
    // There and back it is where it was.
    press(&mut b, DOWN);
    press(&mut b, DOWN);
    assert_eq!(pair(&b, props::BOX_POSITION), [x, y]);
    assert_eq!(pair(&b, props::BOX_SIZE), size);

    // The box is as large as before for its handles, and the third letter is under the second.
    press(&mut b, DOWN);
    let now = layer(&b, OTHER);
    let text = "Going";
    let laid = mish_text::layout(text, &mish_render::text_style(&now, Time::ZERO));
    let rails = mish_render::vector::rails_of(&now, &laid, Time::ZERO).expect("they go down");
    let place = |byte: usize| {
        let x = laid.caret(text, byte).expect("a place").x;
        let baseline = laid.lines[0].baseline;
        rails.place(0, x) * mish_vector::kurbo::Point::new(x, baseline - 10.0)
    };
    let (second, third) = (place(1), place(2));
    assert!((second.x - third.x).abs() < 1e-6 && third.y > second.y + 5.0);
    b.h.key_press(Key::T);
    b.h.run_steps(2);
    let side = b.at("Text box of Line (left)");
    let want = b.screen(100.0 + at[0], 100.0 + at[1] + 150.0);
    assert!((side - want).length() < 1.5, "{side:?}, not {want:?}");
    b.click(b.screen(100.0 + third.x, 100.0 + third.y), Modifiers::NONE);
    writing::write(&mut b, "X");
    assert_eq!(writing::written(&b, OTHER).0, "GoXing");
    // The arrows go the way they point: down is the next letter, to the left is the next line.
    writing::press(&mut b, Modifiers::NONE, Key::ArrowDown);
    writing::write(&mut b, "Y");
    assert_eq!(writing::written(&b, OTHER).0, "GoXiYng");
    writing::press(&mut b, Modifiers::NONE, Key::ArrowUp);
    writing::press(&mut b, Modifiers::NONE, Key::Enter);
    assert_eq!(writing::written(&b, OTHER).0, "GoXi\nYng");
    writing::press(&mut b, Modifiers::NONE, Key::ArrowRight);
    writing::write(&mut b, "Z");
    assert_eq!(writing::written(&b, OTHER).0, "ZGoXi\nYng");
    writing::press(&mut b, Modifiers::NONE, Key::ArrowLeft);
    writing::press(&mut b, Modifiers::NONE, Key::End);
    writing::write(&mut b, "!");
    assert_eq!(writing::written(&b, OTHER).0, "ZGoXi\nYng!");
    writing::press(&mut b, Modifiers::NONE, Key::Escape);

    // Along a mask it neither goes down nor is in a box: both are off, and a click does nothing.
    let mut l = layer(&b, OTHER);
    l.masks.push_back(Mask::new(Id(50), "Way"));
    let way = BezierPath {
        vertices: vec![[0.0, 0.0], [300.0, 0.0]],
        in_tangents: vec![[0.0; 2]; 2],
        out_tangents: vec![[0.0; 2]; 2],
        ..BezierPath::default()
    };
    for (p, prop) in Mask::props(way).walk() {
        l.props.insert(&Mask::prop(Id(50), &p[0]), prop.clone());
    }
    l.text_path = Some(mish_core::layer::TextPath::new(Id(50)));
    let mut b = Bench::new(vec![(BOX, the_box()), (OTHER, l)]);
    let dock = &mut b.h.state_mut().dock;
    let tab = dock.find_tab(&Panel::Paragraph).expect("the panel");
    let _ = dock.set_active_tab(tab);
    b.select(&[OTHER]);
    for label in [DOWN, "In a box"] {
        let mut all = b.h.get_all_by_label(label);
        let one = all
            .find(|n| n.rect().center().x < 400.0)
            .expect("a control");
        assert!(one.accesskit_node().is_disabled(), "{label}");
    }
    let before = layer(&b, OTHER);
    let button =
        b.h.get_all_by_label(DOWN)
            .next()
            .expect("the button")
            .rect();
    b.click(button.center(), Modifiers::NONE);
    assert_eq!(layer(&b, OTHER), before);
}
