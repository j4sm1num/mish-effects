// SPDX-License-Identifier: GPL-3.0-only
//! Text layers on the GPU against the areas that their letters cover.

mod common;

use common::*;
use mish_core::layer::{LayerKind, props};
use mish_core::letters::Letters;
use mish_core::property::path;
use mish_core::{Command, Keyframe, Layer, Time, Value};
use mish_render::plan::{RenderSettings, SourcePlan, plan};
use mish_vector::kurbo::{self, Affine, BezPath, PathEl, Point};

fn add_text(
    b: &mut B,
    comp: mish_core::Id,
    text: &str,
    size: f64,
    pos: [f64; 2],
) -> mish_core::LayerRef {
    let id = b.p().peek_id();
    let mut l = Layer::text("t", text, "IBM Plex Sans", size, Time::ZERO, Time(2 * S));
    l.props
        .get_mut(&path(&[props::TRANSFORM, props::POSITION]))
        .expect("position")
        .value = Value::Vec3([pos[0], pos[1], 0.0]);
    b.ap(Command::AddLayer {
        comp,
        id,
        index: 0,
        layer: Box::new(l),
    });
    mish_core::LayerRef { comp, layer: id }
}

/// How much of each pixel of a 400×200 frame `path` covers when its origin is at (40, 120).
/// Worked out without the renderer: along many lines across each row of pixels it is known
/// exactly where the path is entered and left.
fn covered(path: &BezPath) -> Vec<f32> {
    const LINES: usize = 128;
    let mut edges = Vec::new();
    let (mut start, mut at) = (Point::ZERO, Point::ZERO);
    let moved = Affine::translate((40.0, 120.0)) * path;
    kurbo::flatten(moved.iter(), 1e-3, |el| {
        let to = match el {
            PathEl::MoveTo(p) => {
                (start, at) = (p, p);
                return;
            }
            PathEl::LineTo(p) => p,
            _ => start,
        };
        edges.push((at, to));
        at = to;
    });
    let mut out = vec![0.0; 400 * 200];
    for (y, row) in out.chunks_exact_mut(400).enumerate() {
        let near =
            |(a, b): &&(Point, Point)| a.y.min(b.y) < y as f64 + 1.0 && a.y.max(b.y) > y as f64;
        let near: Vec<_> = edges.iter().filter(near).collect();
        for i in 0..LINES {
            let h = y as f64 + (i as f64 + 0.5) / LINES as f64;
            let mut ends: Vec<(f64, i32)> = near
                .iter()
                .filter(|(a, b)| (a.y <= h) != (b.y <= h))
                .map(|(a, b)| {
                    let x = a.x + (h - a.y) / (b.y - a.y) * (b.x - a.x);
                    (x, if b.y > a.y { 1 } else { -1 })
                })
                .collect();
            ends.sort_by(|p, q| p.0.total_cmp(&q.0));
            let mut winding = 0;
            for pair in ends.windows(2) {
                winding += pair[0].1;
                if winding == 0 {
                    continue;
                }
                let (from, to) = (pair[0].0.max(0.0), pair[1].0.min(400.0));
                let last = to.ceil().max(0.0) as usize;
                let cells = row.iter_mut().enumerate().take(last);
                for (x, cell) in cells.skip(from as usize) {
                    let part = to.min(x as f64 + 1.0) - from.max(x as f64);
                    *cell += (part.max(0.0) / LINES as f64) as f32;
                }
            }
        }
    }
    out
}

/// A 400×200 frame shows the letters in white for a layer at (40, 120), and nothing else.
#[track_caller]
fn assert_letters(px: &[f32], text: &str, style: &mish_text::Style) {
    let o = &mish_text::outlines(text, style, &[], 1.0)[0];
    let want = covered(&o.letters.as_ref().expect("letters").path);
    let mut worst = 0.0f32;
    for (got, want) in px.chunks_exact(4).zip(&want) {
        worst = worst.max((got[0] - want).abs()).max((got[3] - 1.0).abs());
    }
    let lit = want.iter().filter(|w| **w > 0.5).count();
    assert!(lit > 1500, "text drawn: {lit} pixels");
    // An edge that lies level may be off by half of the distance between two lines.
    assert!(worst <= 1.0 / 256.0 + 1e-3, "worst difference {worst}");
}

/// White text on black: every pixel is as bright as the part of it that is covered.
#[test]
fn text_draws_its_mask_where_the_layer_is() {
    let Some(mut e) = engine() else { return };
    let mut b = B::new();
    let comp = b.comp(400, 200, [0.0; 3]);
    add_text(&mut b, comp, "Hi there", 64.0, [40.0, 120.0]);
    let (_, px) = render(&mut e, b.p(), comp, 0);
    let style = mish_text::Style {
        size: 64.0,
        ..mish_text::Style::default()
    };
    assert_letters(&px, "Hi there", &style);
}

/// Every character and paragraph property reaches the picture, and changing one draws the
/// text again instead of taking it from a cache.
#[test]
fn character_and_paragraph_settings_are_drawn() {
    let Some(mut e) = engine() else { return };
    let mut b = B::new();
    let comp = b.comp(400, 200, [0.0; 3]);
    let t = add_text(&mut b, comp, "Hi\nthere", 64.0, [40.0, 120.0]);
    let mut style = mish_text::Style {
        size: 64.0,
        ..mish_text::Style::default()
    };
    type Change = (&'static str, f64, fn(&mut mish_text::Style));
    let changes: [Change; 9] = [
        (props::LEADING, 40.0, |s| s.leading = 40.0),
        (props::BASELINE_SHIFT, 12.0, |s| s.baseline_shift = 12.0),
        (props::CHAR_WIDTH, 150.0, |s| s.stretch[0] = 1.5),
        (props::CHAR_HEIGHT, 80.0, |s| s.stretch[1] = 0.8),
        (props::INDENT_LEFT, 20.0, |s| s.indent[0] = 20.0),
        (props::INDENT_RIGHT, 9.0, |s| s.indent[1] = 9.0),
        (props::INDENT_FIRST, -8.0, |s| s.indent[2] = -8.0),
        (props::SPACE_BEFORE, 6.0, |s| s.space[0] = 6.0),
        (props::SPACE_AFTER, 3.0, |s| s.space[1] = 3.0),
    ];
    for (name, value, change) in changes {
        b.ap(Command::InsertProperty {
            at: t,
            path: path(&[props::TEXT, name]),
            prop: mish_core::Property::new(Value::Scalar(value)),
        });
        change(&mut style);
        let (_, px) = render(&mut e, b.p(), comp, 0);
        assert_letters(&px, "Hi\nthere", &style);
    }
}

/// A box breaks the lines and has a place of its own; both ends of a line meet its sides.
#[test]
fn a_text_in_a_box_is_drawn() {
    let Some(mut e) = engine() else { return };
    let mut b = B::new();
    let comp = b.comp(400, 200, [0.0; 3]);
    let text = "Words that go on for a few lines";
    let t = add_text(&mut b, comp, text, 34.0, [40.0, 120.0]);
    let mut style = mish_text::Style {
        size: 34.0,
        ..mish_text::Style::default()
    };
    let mut set = |b: &mut B, name, value| {
        let prop = mish_core::Property::new(value);
        let path = path(&[props::TEXT, name]);
        let at = t;
        b.ap(match name {
            props::JUSTIFY => Command::SetProperty { at, path, prop },
            _ => Command::InsertProperty { at, path, prop },
        });
        let (_, px) = render(&mut e, b.p(), comp, 0);
        match name {
            props::BOX_POSITION => {}
            props::BOX_SIZE => style.frame = Some([-20.0, -90.0, 300.0, 130.0]),
            _ => style.justify = mish_text::Justify::All,
        }
        // The place of a box means nothing before it has a size.
        assert_letters(&px, text, &style);
    };
    set(&mut b, props::BOX_POSITION, Value::Vec2([-20.0, -90.0]));
    set(&mut b, props::BOX_SIZE, Value::Vec2([300.0, 130.0]));
    set(&mut b, props::JUSTIFY, Value::Enum(6));
}

/// Colour, size and scale: a red text at twice the size scaled to 50 % covers the same
/// pixels as the text at its size, within edge antialiasing.
#[test]
fn colour_and_scale_apply() {
    let Some(mut e) = engine() else { return };
    let mut b = B::new();
    let comp = b.comp(400, 200, [0.0; 3]);
    let t = add_text(&mut b, comp, "Ab", 120.0, [50.0, 150.0]);
    b.ap(Command::SetValue {
        at: t,
        path: path(&[props::TEXT, props::FILL_COLOR]),
        value: Value::Color([1.0, 0.0, 0.0, 1.0]),
    });
    b.ap(Command::SetValue {
        at: t,
        path: path(&[props::TRANSFORM, props::SCALE]),
        value: Value::Vec3([50.0, 50.0, 100.0]),
    });
    let mut b2 = B::new();
    let comp2 = b2.comp(400, 200, [0.0; 3]);
    let t2 = add_text(&mut b2, comp2, "Ab", 60.0, [50.0, 150.0]);
    b2.ap(Command::SetValue {
        at: t2,
        path: path(&[props::TEXT, props::FILL_COLOR]),
        value: Value::Color([1.0, 0.0, 0.0, 1.0]),
    });
    let (w, a) = render(&mut e, b.p(), comp, 0);
    let (_, c) = render(&mut e, b2.p(), comp2, 0);
    let (mut same, mut lit, mut green) = (0, 0, 0.0f32);
    for y in 0..200 {
        for x in 0..400 {
            let (p, q) = (at(&a, w, x, y), at(&c, w, x, y));
            green = green.max(p[1]).max(p[2]);
            if q[0] > 0.5 {
                lit += 1;
                if p[0] > 0.25 {
                    same += 1;
                }
            }
        }
    }
    assert!(green < 1e-3, "red stays red");
    assert!(lit > 800);
    assert!(same as f64 / lit as f64 > 0.97, "{same} of {lit}");
}

/// However large a title is, no more of it is drawn than the frame shows.
#[test]
fn large_titles_do_not_pile_up() {
    let Some(mut e) = engine() else {
        return;
    };
    e.set_cache_budget(1 << 20);
    for i in 0..6 {
        let mut b = B::new();
        let c = b.comp(64, 64, [0.0; 3]);
        add_text(&mut b, c, &format!("TITLE {i}"), 2600.0, [0.0, 60.0]);
        let plan = plan(b.p(), c, Time::ZERO, &RenderSettings::default()).expect("a plan");
        let SourcePlan::Shapes(s) = &plan.ops[0].source else {
            panic!("letters are shapes");
        };
        assert!(
            s.text && s.grid.width <= 64 && s.grid.height <= 64,
            "{:?}",
            s.grid
        );
        render(&mut e, b.p(), c, 0);
    }
    assert!(e.cache_bytes() <= 1 << 20, "{}", e.cache_bytes());
}

/// What a text property is set to, stored or not.
fn set(b: &mut B, at: mish_core::LayerRef, name: &str, value: Value) {
    let path = path(&[props::TEXT, name]);
    let stored = b.p().comp(at.comp).and_then(|c| c.layers.get(&at.layer));
    let stored = stored.is_some_and(|l| l.props.get(&path).is_some());
    let prop = mish_core::Property::new(value);
    b.ap(if stored {
        Command::SetProperty { at, path, prop }
    } else {
        Command::InsertProperty { at, path, prop }
    });
}

/// The stroke lies on both sides of the edge of a letter, below the fill or above it, and is
/// seen alone without a fill.
#[test]
fn a_stroke_goes_around_the_letters() {
    let Some(mut e) = engine() else { return };
    let mut b = B::new();
    let comp = b.comp(400, 200, [0.0; 3]);
    let t = add_text(&mut b, comp, "Hi", 150.0, [40.0, 120.0]);
    let style = mish_text::Style {
        size: 150.0,
        ..mish_text::Style::default()
    };
    set(
        &mut b,
        t,
        props::STROKE_COLOR,
        Value::Color([1.0, 0.0, 0.0, 1.0]),
    );
    let (_, px) = render(&mut e, b.p(), comp, 0);
    assert_letters(&px, "Hi", &style);

    set(&mut b, t, props::STROKE_WIDTH, Value::Scalar(8.0));
    let line = mish_vector::geometry::Line {
        width: 8.0,
        ..Default::default()
    };
    let o = &mish_text::outlines("Hi", &style, &[Some(line)], 1.0)[0];
    let letters = covered(&o.letters.as_ref().expect("letters").path);
    let around = covered(&o.line.as_ref().expect("a line").path);
    let mut check = |b: &B, what: &str, want: &dyn Fn(f32, f32) -> [f32; 2]| {
        let (_, px) = render(&mut e, b.p(), comp, 0);
        let mut worst = 0.0f32;
        for (i, got) in px.chunks_exact(4).enumerate() {
            let [red, green] = want(letters[i], around[i]);
            worst = worst.max((got[0] - red).abs()).max((got[1] - green).abs());
        }
        assert!(worst <= 1.0 / 128.0 + 2e-3, "{what}: {worst}");
    };
    // White over red, and red over white.
    check(&b, "below", &|l, s| [l + (1.0 - l) * s, l]);
    set(&mut b, t, props::STROKE_ORDER, Value::Enum(1));
    check(&b, "above", &|l, s| [s + (1.0 - s) * l, (1.0 - s) * l]);
    set(
        &mut b,
        t,
        props::FILL_COLOR,
        Value::Color([1.0, 1.0, 1.0, 0.0]),
    );
    check(&b, "alone", &|_, s| [s, 0.0]);
    // Its corners reach the picture.
    let (_, pointed) = render(&mut e, b.p(), comp, 0);
    set(&mut b, t, props::STROKE_JOIN, Value::Enum(1));
    let (_, round) = render(&mut e, b.p(), comp, 0);
    assert_ne!(pointed, round);
}

/// Its width has keyframes like all else.
#[test]
fn a_stroke_grows_over_time() {
    let Some(mut e) = engine() else { return };
    let mut b = B::new();
    let comp = b.comp(400, 200, [0.0; 3]);
    let t = add_text(&mut b, comp, "Hi", 100.0, [40.0, 120.0]);
    set(
        &mut b,
        t,
        props::STROKE_COLOR,
        Value::Color([1.0, 0.0, 0.0, 1.0]),
    );
    set(&mut b, t, props::STROKE_WIDTH, Value::Scalar(0.0));
    for (at, v) in [(0, 0.0), (S, 10.0)] {
        b.ap(Command::SetKey {
            at: t,
            path: path(&[props::TEXT, props::STROKE_WIDTH]),
            key: Keyframe::linear(Time(at), Value::Scalar(v), 1),
        });
    }
    let mut lit = |frame: i64| {
        let (_, px) = render(&mut e, b.p(), comp, frame);
        px.chunks_exact(4).map(|p| p[0]).sum::<f32>()
    };
    let [none, half, all] = [0, 15, 30].map(&mut lit);
    assert!(none < half && half < all, "{none} {half} {all}");
    let steps = (half - none) / (all - none);
    assert!((0.45..0.55).contains(&steps), "even: {steps}");
}

const COLORS: &str = "Mish Test Colors";
const AXES: &str = "Mish Test Axes";

/// The small fonts of `mish-text`, whose letters are boxes.
fn boxes() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let colors = include_bytes!("../../mish-text/tests/fonts/colors.ttf");
        let axes = include_bytes!("../../mish-text/tests/fonts/axes.ttf");
        assert!(mish_text::add_font(colors.to_vec(), COLORS));
        assert!(mish_text::add_font(axes.to_vec(), AXES));
    });
}

fn give(b: &mut B, at: mish_core::LayerRef, name: &str, prop: mish_core::Property) {
    b.ap(Command::InsertProperty {
        at,
        path: path(&[props::TEXT, name]),
        prop,
    });
}

/// Emoji have the colours of their font, in the space that the project works in, and are as
/// clear as the fill. The letters next to them keep theirs.
#[test]
fn letters_with_colours_of_their_own_are_drawn() {
    let Some(mut e) = engine() else { return };
    boxes();
    let mut b = B::new();
    let comp = b.comp(400, 200, [0.0; 3]);
    // A ring of green, 100 pixels to an em, and an area whose right half is like the text.
    let t = add_text(&mut b, comp, "\u{1F604}\u{1F600}", 100.0, [40.0, 120.0]);
    set(&mut b, t, props::FONT, Value::Text(COLORS.into()));
    let sky = Value::Color([0.0, 0.5, 1.0, 1.0]);
    set(&mut b, t, props::FILL_COLOR, sky);
    let at = |px: &[f32], x: usize, y: usize| {
        let i = 4 * (y * 400 + x);
        [px[i], px[i + 1], px[i + 2]]
    };
    let check = |got: [f32; 3], want: [f32; 3], what: &str| {
        let far = got.iter().zip(want).map(|(a, b)| (a - b).abs());
        assert!(
            far.fold(0.0, f32::max) < 0.012,
            "{what}: {got:?}, not {want:?}"
        );
    };
    let (_, plain) = render(&mut e, b.p(), comp, 0);
    check(at(&plain, 50, 30), [0.0, 1.0, 0.0], "the ring");
    check(at(&plain, 90, 70), [0.0; 3], "its hole");
    check(at(&plain, 160, 70), [1.0, 0.0, 0.0], "the left half");
    check(at(&plain, 220, 70), [0.0, 0.5, 1.0], "the right half");
    check(at(&plain, 36, 70), [0.0; 3], "before it");
    check(at(&plain, 220, 124), [0.0; 3], "below it");
    // Their edges are where the em ends, not half a pixel further.
    let row: f32 = (30..150).map(|x| at(&plain, x, 30)[1]).sum();
    assert!((row - 100.0).abs() < 0.6, "{row} pixels are green");

    let clear = Value::Color([0.0, 0.5, 1.0, 0.25]);
    set(&mut b, t, props::FILL_COLOR, clear);
    let (_, px) = render(&mut e, b.p(), comp, 0);
    check(at(&px, 50, 30), [0.0, 0.25, 0.0], "a quarter");
    // In linear light a colour of the font is the light it stands for.
    let mut settings = b.p().settings.clone();
    settings.linear_blending = true;
    b.ap(Command::SetProjectSettings { settings });
    set(
        &mut b,
        t,
        props::FILL_COLOR,
        Value::Color([0.0, 0.5, 1.0, 1.0]),
    );
    let (_, px) = render(&mut e, b.p(), comp, 0);
    check(at(&px, 220, 70), [0.0, 0.5, 1.0], "there and back");
}

/// The axes of a font have keyframes like everything else, and case and place are drawn.
#[test]
fn an_axis_is_animated() {
    let Some(mut e) = engine() else { return };
    boxes();
    let mut b = B::new();
    let comp = b.comp(400, 200, [0.0; 3]);
    let t = add_text(&mut b, comp, "A", 100.0, [40.0, 120.0]);
    set(&mut b, t, props::FONT, Value::Text(AXES.into()));
    let mut weight = mish_core::Property::new(Value::Scalar(400.0));
    weight.set_key(Keyframe::linear(Time::ZERO, Value::Scalar(400.0), 1));
    weight.set_key(Keyframe::linear(Time(S), Value::Scalar(900.0), 1));
    give(&mut b, t, "axis_wght", weight);
    // How wide the box is in a row of the frame, in pixels.
    let mut wide = |b: &B, frame: i64, y: usize| {
        let (_, px) = render(&mut e, b.p(), comp, frame);
        px.chunks_exact(4)
            .skip(400 * y)
            .take(400)
            .map(|p| p[0])
            .sum::<f32>()
    };
    let frames = b.p().comp(comp).expect("comp").settings.frame_rate;
    let last = frames.time_to_frame(Time(S));
    assert!((wide(&b, 0, 90) - 60.0).abs() < 0.05);
    assert!((wide(&b, last / 2, 90) - 70.0).abs() < 0.8);
    assert!((wide(&b, last, 90) - 80.0).abs() < 0.05);
    // Below the line, and smaller.
    let below = mish_core::Property::new(Value::Enum(2));
    give(&mut b, t, props::LETTER_POSITION, below);
    assert!((wide(&b, 0, 130) - 60.0 * 0.583).abs() < 0.05);
    assert_eq!(wide(&b, 0, 90), 0.0);
}

/// Letters with a font, a size, a colour and a stroke of their own, next to others that have
/// those of the layer.
#[test]
fn parts_of_a_text_are_drawn_in_their_own_way() {
    let Some(mut e) = engine() else { return };
    let mut b = B::new();
    let comp = b.comp(400, 200, [0.0; 3]);
    let t = add_text(&mut b, comp, "Hog", 100.0, [40.0, 120.0]);
    let red = Value::Color([1.0, 0.0, 0.0, 1.0]);
    set(&mut b, t, props::FILL_COLOR, red);
    let text = "Hog".to_owned();
    let mut letters = Letters::default();
    let mut give = |b: &mut B, name: &str, v: Value| {
        letters.set(1..2, name, Some(&v));
        let (text, letters) = (text.clone(), letters.clone());
        let kind = LayerKind::Text { text, letters };
        b.ap(Command::SetLayerKind { at: t, kind });
    };
    let mut style = mish_text::Style {
        size: 100.0,
        ..mish_text::Style::default()
    };
    style.parts = vec![mish_text::Part {
        text: 1..2,
        font: style.font.clone(),
        size: 100.0,
        tracking: 0.0,
        baseline_shift: 0.0,
        stretch: [1.0; 2],
        look: mish_text::Look::default(),
    }];
    let mut check = |b: &B, what: &str, style: &mish_text::Style, width: f64| {
        let line = mish_vector::geometry::Line {
            width,
            ..Default::default()
        };
        let all = mish_text::outlines("Hog", style, &[None, Some(line)], 1.0);
        let of = |o: &Option<mish_text::Outline>| match o {
            Some(o) => covered(&o.path),
            None => vec![0.0; 400 * 200],
        };
        let (rest, own, line) = (of(&all[0].letters), of(&all[1].letters), of(&all[1].line));
        let (_, px) = render(&mut e, b.p(), comp, 0);
        let mut worst = 0.0f32;
        for (i, got) in px.chunks_exact(4).enumerate() {
            let blue = line[i] * (1.0 - own[i]) * (1.0 - rest[i]);
            for (got, want) in got.iter().zip([rest[i], own[i], blue]) {
                worst = worst.max((got - want).abs());
            }
        }
        assert!(worst <= 1.0 / 128.0 + 2e-3, "{what}: {worst}");
        px
    };
    let mut seen = Vec::new();
    give(
        &mut b,
        props::FILL_COLOR,
        Value::Color([0.0, 1.0, 0.0, 1.0]),
    );
    seen.push(check(&b, "colour", &style, 0.0));
    give(&mut b, props::FONT_SIZE, Value::Scalar(130.0));
    style.parts[0].size = 130.0;
    seen.push(check(&b, "size", &style, 0.0));
    give(
        &mut b,
        props::FONT,
        Value::Text("IBM Plex Sans Bold".into()),
    );
    style.parts[0].font = "IBM Plex Sans Bold".into();
    seen.push(check(&b, "font", &style, 0.0));
    give(&mut b, props::CHAR_WIDTH, Value::Scalar(120.0));
    give(&mut b, props::BASELINE_SHIFT, Value::Scalar(12.0));
    give(&mut b, props::TRACKING, Value::Scalar(90.0));
    style.parts[0].stretch[0] = 1.2;
    style.parts[0].baseline_shift = 12.0;
    style.parts[0].tracking = 90.0;
    seen.push(check(&b, "place", &style, 0.0));
    give(
        &mut b,
        props::STROKE_COLOR,
        Value::Color([0.0, 0.0, 1.0, 1.0]),
    );
    give(&mut b, props::STROKE_WIDTH, Value::Scalar(6.0));
    seen.push(check(&b, "stroke", &style, 6.0));
    for pair in seen.windows(2) {
        assert_ne!(pair[0], pair[1], "every change is seen");
    }
}

/// Give a text an animator that selects its letters from `start` to `end` percent, with these
/// values.
fn animate(b: &mut B, at: mish_core::LayerRef, ends: [f64; 2], own: &[(&str, Value)]) {
    use mish_core::animator::Animator;
    let next = b.p().peek_id().0;
    let [id, range] = [next, next + 1].map(mish_core::Id);
    let mut group = mish_core::PropGroup::default();
    let mut put = |id: mish_core::Id, name: &str, v: Value| {
        let to = [id.0.to_string(), name.to_owned()];
        group.insert(&to, mish_core::Property::new(v));
    };
    for (name, v) in own {
        put(id, name, v.clone());
    }
    put(range, props::START, Value::Scalar(ends[0]));
    put(range, props::END, Value::Scalar(ends[1]));
    b.ap(Command::AddAnimator {
        at,
        index: 0,
        animator: Animator::new(id, range),
        props: group,
    });
}

/// An animator that selects nothing leaves every pixel as it was, although the letters are
/// drawn in another way then: a line, a part with its own look, and emoji among them.
#[test]
fn a_text_is_the_same_with_an_animator_that_does_nothing() {
    let Some(mut e) = engine() else { return };
    boxes();
    for order in [0, 1] {
        let mut b = B::new();
        let comp = b.comp(400, 200, [0.1, 0.2, 0.3]);
        let t = add_text(&mut b, comp, "Hog a\u{1F604}", 70.0, [40.0, 120.0]);
        let clear = Value::Color([1.0, 0.8, 0.2, 0.7]);
        set(&mut b, t, props::FILL_COLOR, clear);
        for (name, v) in [
            (props::STROKE_WIDTH, Value::Scalar(5.0)),
            (props::STROKE_COLOR, Value::Color([0.0, 0.4, 1.0, 0.8])),
            (props::STROKE_ORDER, Value::Enum(order)),
        ] {
            give(&mut b, t, name, mish_core::Property::new(v));
        }
        let mut letters = Letters::default();
        letters.set(1..2, props::FONT_SIZE, Some(&Value::Scalar(100.0)));
        letters.set(5..9, props::FONT, Some(&Value::Text(COLORS.into())));
        let text = "Hog a\u{1F604}".to_owned();
        b.ap(Command::SetLayerKind {
            at: t,
            kind: LayerKind::Text { text, letters },
        });
        let (_, plain) = render(&mut e, b.p(), comp, 0);
        animate(
            &mut b,
            t,
            [0.0, 0.0],
            &[(props::OPACITY, Value::Scalar(0.0))],
        );
        let (_, same) = render(&mut e, b.p(), comp, 0);
        let far = plain.iter().zip(&same).map(|(a, b)| (a - b).abs());
        let far = far.fold(0.0, f32::max);
        // Letters that touch are one area before and two after.
        assert!(far < 1.0 / 128.0, "{order}: {far}");
        assert!(plain.iter().any(|v| *v > 0.7));
    }
}

/// Letters that are half selected are moved half as far, half as clear and half painted.
#[test]
fn an_animator_changes_the_letters_it_selects() {
    let Some(mut e) = engine() else { return };
    boxes();
    let mut b = B::new();
    let comp = b.comp(400, 200, [0.0; 3]);
    // Boxes 60 wide and 70 high, every 80 pixels.
    let t = add_text(&mut b, comp, "AAA", 100.0, [40.0, 120.0]);
    set(&mut b, t, props::FONT, Value::Text(AXES.into()));
    let own = [
        (props::POSITION, Value::Vec2([0.0, 40.0])),
        (props::OPACITY, Value::Scalar(50.0)),
        (props::FILL_COLOR, Value::Color([1.0, 0.0, 0.0, 1.0])),
    ];
    animate(&mut b, t, [0.0, 50.0], &own);
    let (_, px) = render(&mut e, b.p(), comp, 0);
    let at = |x: usize, y: usize| {
        let i = 4 * (y * 400 + x);
        [px[i], px[i + 1], px[i + 2]]
    };
    let check = |got: [f32; 3], want: [f32; 3], what: &str| {
        let far = got.iter().zip(want).map(|(a, b)| (a - b).abs());
        assert!(far.fold(0.0, f32::max) < 1e-3, "{what}: {got:?}");
    };
    // The first is 40 lower, half clear and red; the second half of each; the third as it was.
    check(at(80, 88), [0.0; 3], "above the first");
    check(at(80, 92), [0.5, 0.0, 0.0], "in the first");
    check(at(80, 158), [0.5, 0.0, 0.0], "its end");
    check(at(160, 68), [0.0; 3], "above the second");
    check(at(160, 72), [0.75, 0.375, 0.375], "in the second");
    check(at(240, 52), [1.0; 3], "in the third");
    check(at(240, 122), [0.0; 3], "below it");
}

/// A text goes along a mask that moves, without being cut by it, and is straight again when the
/// mask is gone.
#[test]
fn a_text_goes_along_a_mask() {
    use mish_core::drawing::{Mask, MaskMode};
    use mish_core::layer::TextPath;
    use mish_core::value::BezierPath;
    let Some(mut e) = engine() else { return };
    boxes();
    let mut b = B::new();
    let comp = b.comp(400, 200, [0.0; 3]);
    // Boxes 60 wide and 70 high, 80 apart.
    let t = add_text(&mut b, comp, "AA", 100.0, [40.0, 120.0]);
    set(&mut b, t, props::FONT, Value::Text(AXES.into()));
    let line = |x: f64| {
        let vertices = vec![[x, -100.0], [x, 100.0]];
        Value::Path(BezierPath {
            in_tangents: vec![[0.0; 2]; 2],
            out_tangents: vec![[0.0; 2]; 2],
            vertices,
            ..BezierPath::default()
        })
    };
    let id = b.p().peek_id();
    let mut mask = Mask::new(id, "m");
    mask.mode = MaskMode::None;
    let Value::Path(path) = line(100.0) else {
        return;
    };
    b.ap(Command::AddMask {
        at: t,
        index: 0,
        mask,
        props: Mask::props(path),
    });
    let mut lit = |b: &B, frame: i64| {
        let (_, px) = render(&mut e, b.p(), comp, frame);
        let on = |x: usize, y: usize| px[4 * (y * 400 + x)] > 0.5;
        let all = (0..200).flat_map(|y| (0..400).map(move |x| (x, y)));
        let all: Vec<(usize, usize)> = all.filter(|(x, y)| on(*x, *y)).collect();
        let xs = || all.iter().map(|p| p.0);
        let ys = || all.iter().map(|p| p.1);
        [xs().min(), ys().min(), xs().max(), ys().max()].map(Option::unwrap_or_default)
    };
    assert_eq!(lit(&b, 0), [50, 50, 189, 119], "straight");
    let path = Some(TextPath::new(id));
    b.ap(Command::SetTextPath { at: t, path });
    // Down along x = 140: what was up is to the right, and the first begins 10 below 20.
    assert_eq!(lit(&b, 0), [140, 30, 209, 169]);
    // From its end up, on the other side.
    let path = path.map(|p| TextPath {
        reversed: true,
        ..p
    });
    b.ap(Command::SetTextPath { at: t, path });
    assert_eq!(lit(&b, 0), [70, 70, 139, 199]);
    let path = Some(TextPath::new(id));
    b.ap(Command::SetTextPath { at: t, path });
    // The path has keyframes, and the text goes with it.
    for (at, x) in [(Time::ZERO, 100.0), (Time(S), 200.0)] {
        b.ap(Command::SetKey {
            at: t,
            path: Mask::prop(id, props::PATH),
            key: Keyframe::linear(at, line(x), 1),
        });
    }
    let frames = b.p().comp(comp).expect("comp").settings.frame_rate;
    assert_eq!(lit(&b, frames.time_to_frame(Time(S)))[0], 240);
    b.ap(Command::RemoveMask { at: t, mask: id });
    assert_eq!(lit(&b, 0), [50, 50, 189, 119], "straight again");
}

/// Two thousand letters with three animators that move in every frame, in HD.
/// `cargo test --release -p mish-render --test text -- --ignored --nocapture time_of`
#[test]
#[ignore = "a measurement"]
fn time_of_a_long_text_with_animators() {
    let Some(mut e) = engine() else { return };
    let mut b = B::new();
    let comp = b.comp(1920, 1080, [0.0; 3]);
    let row = "Forty letters of a text in every line, ok";
    let text = [row; 50].join("\n");
    assert!(text.chars().count() > 2000);
    let t = add_text(&mut b, comp, &text, 18.0, [700.0, 40.0]);
    animate(
        &mut b,
        t,
        [0.0, 70.0],
        &[(props::OPACITY, Value::Scalar(20.0))],
    );
    let turned = [
        (props::ROTATION_Z, Value::Scalar(25.0)),
        (props::SCALE, Value::Vec2([160.0; 2])),
    ];
    animate(&mut b, t, [20.0, 60.0], &turned);
    let red = Value::Color([1.0, 0.2, 0.1, 1.0]);
    let moved = [
        (props::POSITION, Value::Vec2([12.0, -9.0])),
        (props::FILL_COLOR, red),
    ];
    animate(&mut b, t, [40.0, 90.0], &moved);
    let all: Vec<mish_core::Id> = {
        let l = &b.p().comp(comp).expect("comp").layers[&t.layer];
        l.animators.iter().map(|a| a.selectors[0].id).collect()
    };
    let offset = |id: &mish_core::Id| mish_core::animator::Animator::prop(*id, props::OFFSET);
    for id in &all {
        b.ap(Command::InsertProperty {
            at: t,
            path: offset(id),
            prop: mish_core::Property::new(Value::Scalar(0.0)),
        });
    }
    let mut times = Vec::new();
    for i in 0..60 {
        for id in &all {
            b.ap(Command::SetValue {
                at: t,
                path: offset(id),
                value: Value::Scalar(f64::from(i) * 0.7 - 20.0),
            });
        }
        let start = std::time::Instant::now();
        let out = mish_render::plan::RenderSettings::default();
        let frame = e
            .render(
                b.p(),
                comp,
                Time::ZERO,
                &out,
                &mish_render::NoMedia,
                &Default::default(),
            )
            .expect("a frame");
        let done = wgpu::PollType::wait_indefinitely();
        e.gpu().device.poll(done).expect("the GPU answers");
        drop(frame);
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    let first = times[0];
    times.sort_by(f64::total_cmp);
    println!(
        "{} letters, three animators: median {:.1} ms, worst {:.1} ms, the first {first:.1} ms",
        text.chars().count(),
        times[times.len() / 2],
        times[times.len() - 1],
    );
}
