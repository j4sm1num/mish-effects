// SPDX-License-Identifier: GPL-3.0-only
//! Writing in the viewer: a cursor among the letters, marked ones, and what the panels do with
//! them.
//!
//! Needs a GPU, as the viewer does; without one it skips, unless MISH_REQUIRE_GPU=1.

use super::handle_tests::{BOX, Bench, COMP, OTHER, the_box};
use super::viewer_tests::gpu;
use crate::panels::Panel;
use egui::accesskit::Role;
use egui::{Event, ImeEvent, Key, Modifiers, Pos2};
use egui_kittest::kittest::Queryable;
use mish_core::layer::props;
use mish_core::letters::{Letters, Own};
use mish_core::property::path;
use mish_core::time::FLICKS_PER_SECOND;
use mish_core::{Id, Layer, LayerKind, Time, Value};

/// The key that makes the arrows go by words in the system that the test window plays.
pub(super) const WORD: Modifiers = Modifiers::CTRL;

/// A text at (100, 100), turned by so many degrees around its first letter.
pub(super) fn line(text: &str, turned: f64) -> Layer {
    let end = Time(2 * FLICKS_PER_SECOND);
    let mut l = Layer::text("Line", text, mish_text::DEFAULT_FONT, 40.0, Time::ZERO, end);
    let mut set = |name, v| {
        let p = l.props.get_mut(&path(&[props::TRANSFORM, name]));
        p.expect("a property").value = v;
    };
    set(props::POSITION, Value::Vec3([100.0, 100.0, 0.0]));
    set(props::ROTATION_Z, Value::Scalar(turned));
    l
}

pub(super) fn bench(text: &str, turned: f64) -> Bench {
    bench_of(line(text, turned))
}

pub(super) fn bench_of(line: Layer) -> Bench {
    let mut b = Bench::new(vec![(BOX, the_box()), (OTHER, line)]);
    let dock = &mut b.h.state_mut().dock;
    let tab = dock.find_tab(&Panel::Character).expect("the panel");
    let _ = dock.set_active_tab(tab);
    b.h.key_press(Key::T);
    b.h.run_steps(2);
    b
}

fn layer(b: &Bench, id: Id) -> Layer {
    let s = b.h.state().session.as_ref().expect("session");
    let c = s.doc.project().comp(COMP).expect("comp");
    c.layers.get(&id).expect("the layer").clone()
}

pub(super) fn written(b: &Bench, id: Id) -> (String, Letters) {
    match layer(b, id).kind {
        LayerKind::Text { text, letters } => (text, letters),
        other => panic!("{other:?}"),
    }
}

fn text(b: &Bench) -> String {
    written(b, OTHER).0
}

/// Where a letter of the text begins on the screen, in the middle of its height.
pub(super) fn letter(b: &Bench, byte: usize) -> Pos2 {
    let l = layer(b, OTHER);
    let (text, _) = written(b, OTHER);
    let laid = mish_text::layout(&text, &mish_render::text_style(&l, Time::ZERO));
    let c = laid.caret(&text, byte).expect("a place");
    let (x, y) = (c.x, laid.lines[c.line].baseline - 10.0);
    let turned = l.props.get(&path(&[props::TRANSFORM, props::ROTATION_Z]));
    let Some(Value::Scalar(turned)) = turned.map(|p| p.value.clone()) else {
        panic!("no rotation");
    };
    let (sin, cos) = turned.to_radians().sin_cos();
    b.screen(100.0 + x * cos - y * sin, 100.0 + x * sin + y * cos)
}

pub(super) fn write(b: &mut Bench, text: &str) {
    b.h.event(Event::Text(text.into()));
    b.h.run_steps(2);
}

pub(super) fn press(b: &mut Bench, m: Modifiers, key: Key) {
    b.h.key_press_modifiers(m, key);
    b.h.run_steps(2);
}

/// A control of the panels at the left; the Properties panel has the same names.
fn control(b: &Bench, role: Role, label: &str) -> Pos2 {
    b.h.get_all_by_role_and_label(role, label)
        .map(|n| n.rect().center())
        .find(|p| p.x < 400.0)
        .unwrap_or_else(|| panic!("no {label} in the panel"))
}

/// Type a value into a field of the panel, then Enter.
pub(super) fn enter(b: &mut Bench, role: Role, label: &str, value: &str) {
    let at = control(b, role, label);
    b.click(at, Modifiers::NONE);
    press(b, Modifiers::COMMAND, Key::A);
    write(b, value);
    press(b, Modifiers::NONE, Key::Enter);
}

fn own(letters: &Letters, byte: usize) -> Own {
    letters.at(byte).cloned().unwrap_or_default()
}

/// Click, type, mark a word, give it another size and colour, and undo it all step by step.
#[test]
fn a_word_is_written_marked_and_painted_where_it_is() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench("Old", 0.0);
    b.click(b.screen(100.0, 250.0), Modifiers::NONE);
    let s = b.h.state().session.as_ref().expect("session");
    let c = s.doc.project().comp(COMP).expect("comp");
    let id = c.layers_in_order().next().expect("a layer").0;
    assert_ne!(id, OTHER);
    write(&mut b, "Big");
    write(&mut b, " word");
    assert_eq!(written(&b, id).0, "Big word");

    press(&mut b, WORD | Modifiers::SHIFT, Key::ArrowLeft);
    enter(&mut b, Role::Slider, "Size", "90");
    let (_, letters) = written(&b, id);
    assert_eq!(own(&letters, 0), Own::new(), "only what is marked");
    let size = Own::from([(props::FONT_SIZE.to_owned(), Value::Scalar(90.0))]);
    assert_eq!(
        (own(&letters, 4), own(&letters, 7)),
        (size.clone(), size.clone())
    );
    let first = path(&[props::TEXT, props::FONT_SIZE]);
    let whole = layer(&b, id)
        .props
        .get(&first)
        .expect("a size")
        .value
        .clone();
    assert_ne!(whole, Value::Scalar(90.0), "the layer has its own still");

    // The letters stay marked while the panel is used.
    let well = control(&b, Role::ColorWell, "Colour");
    b.click(well, Modifiers::NONE);
    let hex =
        b.h.get_by_label("Colour as text, like #FF8000")
            .rect()
            .center();
    b.click(hex, Modifiers::NONE);
    press(&mut b, Modifiers::COMMAND, Key::A);
    write(&mut b, "#FF0000");
    press(&mut b, Modifiers::NONE, Key::Enter);
    press(&mut b, Modifiers::NONE, Key::Escape);
    let (text, letters) = written(&b, id);
    assert_eq!(text, "Big word");
    let red = Value::Color([1.0, 0.0, 0.0, 1.0]);
    assert_eq!(own(&letters, 4).get(props::FILL_COLOR), Some(&red));
    assert_eq!(own(&letters, 0), Own::new());

    // What is typed over them looks like them.
    write(&mut b, "x");
    let (text, letters) = written(&b, id);
    assert_eq!(text, "Big x");
    assert_eq!(own(&letters, 4).get(props::FILL_COLOR), Some(&red));

    b.undo();
    assert_eq!(written(&b, id).0, "Big word");
    b.undo();
    assert_eq!(own(&written(&b, id).1, 4), size, "without the colour");
    b.undo();
    assert!(written(&b, id).1.is_empty());
    b.undo();
    assert_eq!(written(&b, id).0, "Title", "typed in one go, one step");
}

/// Also in a text that is turned.
#[test]
fn the_pointer_puts_the_cursor_and_marks_letters() {
    let Some(_turn) = gpu() else {
        return;
    };
    for turned in [0.0, 25.0] {
        let mut b = bench("Hello world", turned);
        b.click(letter(&b, 5), Modifiers::NONE);
        assert_eq!(b.selected(), [OTHER]);
        write(&mut b, "!");
        assert_eq!(text(&b), "Hello! world", "{turned}");
        // A drag marks from letter to letter, back as well.
        b.drag(letter(&b, 9), letter(&b, 7), Modifiers::NONE);
        write(&mut b, "W");
        assert_eq!(text(&b), "Hello! Wrld", "{turned}");
        // With Shift from where the cursor is.
        b.click(letter(&b, 11), Modifiers::SHIFT);
        press(&mut b, Modifiers::NONE, Key::Backspace);
        assert_eq!(text(&b), "Hello! W", "{turned}");
        // Two clicks mark a word. Time goes in large steps here.
        let slow = |o: &mut egui::Options| o.input_options.max_double_click_delay = 2.0;
        b.h.ctx.options_mut(slow);
        // The click before is long ago, or this would be the third.
        b.h.run_steps(40);
        let on = letter(&b, 2);
        for _ in 0..2 {
            b.h.hover_at(on);
            b.h.drag_at(on);
            b.h.drop_at(on);
        }
        b.h.run_steps(3);
        write(&mut b, "Bye");
        assert_eq!(text(&b), "Bye! W", "{turned}");
    }
}

#[test]
fn keys_move_the_cursor_and_edit() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench("one two", 0.0);
    b.click(letter(&b, 7), Modifiers::NONE);
    press(&mut b, Modifiers::NONE, Key::Enter);
    write(&mut b, "three");
    assert_eq!(text(&b), "one two\nthree");
    // Up to the same place across, and to the ends of the line.
    press(&mut b, Modifiers::NONE, Key::ArrowUp);
    press(&mut b, Modifiers::NONE, Key::Home);
    write(&mut b, "<");
    press(&mut b, Modifiers::NONE, Key::End);
    write(&mut b, ">");
    assert_eq!(text(&b), "<one two>\nthree");
    press(&mut b, WORD, Key::Backspace);
    assert_eq!(text(&b), "<one \nthree");
    press(&mut b, Modifiers::NONE, Key::Delete);
    assert_eq!(text(&b), "<one three");
    press(&mut b, Modifiers::NONE, Key::ArrowLeft);
    press(&mut b, Modifiers::SHIFT, Key::ArrowLeft);
    b.h.event(Event::Paste("a\r\nb".into()));
    b.h.run_steps(2);
    assert_eq!(text(&b), "<ona\nb three");
    press(&mut b, Modifiers::COMMAND, Key::A);
    b.h.event(Event::Cut);
    b.h.run_steps(2);
    assert_eq!(text(&b), "");
    write(&mut b, "again");
    // The undo of the program, while the text has the keys. All that was done since the cursor
    // was moved last is one step.
    b.undo();
    assert_eq!(text(&b), "<ona\nb three");

    // Letters are typed and choose no tool; after Escape they do.
    press(&mut b, Modifiers::NONE, Key::V);
    assert!(b.h.state().drawing.tool() == crate::drawing::Tool::Text);
    press(&mut b, Modifiers::NONE, Key::Escape);
    assert!(b.h.state().drawing.tool() == crate::drawing::Tool::Text);
    let before = text(&b);
    write(&mut b, "x");
    assert_eq!(text(&b), before, "it is over");
    press(&mut b, Modifiers::NONE, Key::V);
    assert!(b.h.state().drawing.tool() == crate::drawing::Tool::Select);
}

/// An input method shows letters that are not final, and then puts others in their place.
#[test]
fn an_input_method_writes_too() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench("ab", 0.0);
    // A computer without a font for these letters shows boxes in the panel, as the program does.
    let boxes = egui::epaint::text::MissingGlyphPolicy::Tofu;
    b.h.ctx.set_missing_glyph_policy(boxes);
    b.click(letter(&b, 1), Modifiers::NONE);
    let ime = |b: &mut Bench, e| {
        b.h.event(Event::Ime(e));
        b.h.run_steps(2);
    };
    let preedit = |text: &str| ImeEvent::Preedit {
        text: text.into(),
        active_range_chars: None,
    };
    // One that means nothing takes nothing away.
    ime(&mut b, preedit(""));
    assert_eq!(text(&b), "ab");
    ime(&mut b, preedit("に"));
    ime(&mut b, preedit("にほん"));
    assert_eq!(text(&b), "aにほんb");
    ime(&mut b, ImeEvent::Commit("日本".into()));
    assert_eq!(text(&b), "a日本b");
    write(&mut b, "!");
    assert_eq!(text(&b), "a日本!b");
    ime(&mut b, preedit("x"));
    ime(&mut b, preedit(""));
    assert_eq!(text(&b), "a日本!b", "given up");
    b.undo();
    assert_eq!(text(&b), "ab");
}

/// A drag over a text that is not written yet marks its letters, and draws no box over it.
#[test]
fn a_drag_begins_the_writing_too() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench("Hello world", 0.0);
    b.drag(letter(&b, 6), letter(&b, 11), Modifiers::NONE);
    assert_eq!(b.selected(), [OTHER]);
    write(&mut b, "you");
    assert_eq!(text(&b), "Hello you");
    let s = b.h.state().session.as_ref().expect("session");
    let layers = s.doc.project().comp(COMP).expect("comp").layers.len();
    assert_eq!(layers, 2, "nothing new");
}

/// Beside the text a click ends the writing, and makes no other text.
#[test]
fn a_click_beside_ends_the_writing() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench("ab", 0.0);
    let count = |b: &Bench| {
        let s = b.h.state().session.as_ref().expect("session");
        s.doc.project().comp(COMP).expect("comp").layers.len()
    };
    b.click(letter(&b, 2), Modifiers::NONE);
    b.click(b.screen(400.0, 300.0), Modifiers::NONE);
    write(&mut b, "x");
    assert_eq!((text(&b).as_str(), count(&b)), ("ab", 2));
    // The next one does.
    b.click(b.screen(400.0, 300.0), Modifiers::NONE);
    assert_eq!(count(&b), 3);
}

#[test]
#[ignore = "writes pictures to look at, into the folder MISH_LOOK"]
fn pictures_of_a_text_that_is_written() {
    let Some(_turn) = gpu() else {
        return;
    };
    let dir = std::path::PathBuf::from(std::env::var_os("MISH_LOOK").expect("a folder"));
    let save = |b: &mut Bench, name: &str| {
        for _ in 0..20 {
            std::thread::sleep(std::time::Duration::from_millis(20));
            b.h.step();
        }
        let img = b.h.render().expect("a picture");
        img.save(dir.join(name)).expect("written");
    };
    let mut b = bench("Hello world", -8.0);
    b.drag(letter(&b, 6), letter(&b, 11), Modifiers::NONE);
    enter(&mut b, Role::Slider, "Size", "90");
    save(&mut b, "writing.png");

    // Lines that go down, in a box, with letters of two of them marked.
    let mut l = line("縦書きの「文章」と Latin letters、一行目から。", 0.0);
    for (name, v) in [
        (props::WRITING, Value::Enum(1)),
        (props::BOX_POSITION, Value::Vec2([60.0, -60.0])),
        (props::BOX_SIZE, Value::Vec2([220.0, 300.0])),
    ] {
        let prop = mish_core::Property::new(v);
        l.props.insert(&path(&[props::TEXT, name]), prop);
    }
    let mut b = bench_of(l);
    let dock = &mut b.h.state_mut().dock;
    let tab = dock.find_tab(&Panel::Paragraph).expect("the panel");
    let _ = dock.set_active_tab(tab);
    b.select(&[OTHER]);
    b.drag(
        b.screen(357.0, 62.0),
        b.screen(300.0, 105.0),
        Modifiers::NONE,
    );
    save(&mut b, "columns.png");
}
