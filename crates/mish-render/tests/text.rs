// SPDX-License-Identifier: GPL-3.0-only
//! Text layers on the GPU against the text engine's own coverage mask.

mod common;

use common::*;
use mish_core::layer::props;
use mish_core::property::path;
use mish_core::{Command, Layer, Time, Value};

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

/// A 400×200 frame shows `mask` in white for a layer at (40, 120), and nothing else.
#[track_caller]
fn assert_mask(px: &[f32], w: u32, mask: &mish_text::Raster) {
    let (ox, oy) = (40 + mask.origin[0] as i64, 120 + mask.origin[1] as i64);
    let mut worst = 0.0f32;
    let mut lit = 0;
    for y in 0..200i64 {
        for x in 0..400i64 {
            let (mx, my) = (x - ox, y - oy);
            let want = if mx >= 0
                && my >= 0
                && mx < i64::from(mask.width)
                && my < i64::from(mask.height)
            {
                f32::from(mask.alpha[(my as u32 * mask.width + mx as u32) as usize]) / 255.0
            } else {
                0.0
            };
            let got = at(px, w, x as u32, y as u32);
            worst = worst.max((got[0] - want).abs()).max((got[3] - 1.0).abs());
            if got[0] > 0.5 {
                lit += 1;
            }
        }
    }
    assert!(lit > 1500, "text drawn: {lit} pixels");
    assert!(worst <= 1.0 / 255.0 + 1e-4, "worst difference {worst}");
}

/// White text on black at 100 %: the mask's texels sit on the pixel grid, so every pixel
/// is the mask's coverage.
#[test]
fn text_draws_its_mask_where_the_layer_is() {
    let Some(mut e) = engine() else { return };
    let mut b = B::new();
    let comp = b.comp(400, 200, [0.0; 3]);
    add_text(&mut b, comp, "Hi there", 64.0, [40.0, 120.0]);
    let (w, px) = render(&mut e, b.p(), comp, 0);
    let mask = mish_text::rasterize(
        "Hi there",
        &mish_text::Style {
            size: 64.0,
            ..mish_text::Style::default()
        },
        1.0,
    );
    assert_mask(&px, w, &mask);
}

/// Every character and paragraph property reaches the mask, and changing one draws the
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
        let (w, px) = render(&mut e, b.p(), comp, 0);
        assert_mask(&px, w, &mish_text::rasterize("Hi\nthere", &style, 1.0));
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
        let (w, px) = render(&mut e, b.p(), comp, 0);
        match name {
            props::BOX_POSITION => {}
            props::BOX_SIZE => style.frame = Some([-20.0, -90.0, 300.0, 130.0]),
            _ => style.justify = mish_text::Justify::All,
        }
        // The place of a box means nothing before it has a size.
        assert_mask(&px, w, &mish_text::rasterize(text, &style, 1.0));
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

/// Drawn text is kept to be used again, but large titles do not fill the memory: 20 MB each.
#[test]
fn large_titles_do_not_pile_up() {
    let Some(mut e) = engine() else {
        return;
    };
    let mut largest = 0;
    for i in 0..6 {
        let mut b = B::new();
        let c = b.comp(64, 64, [0.0; 3]);
        add_text(&mut b, c, &format!("TITLE {i}"), 2600.0, [0.0, 60.0]);
        render(&mut e, b.p(), c, 0);
        largest = largest.max(e.text_bytes());
    }
    assert!(largest > 40 << 20, "several fit: {largest}");
    assert!(largest <= 64 << 20, "{largest}");
}
