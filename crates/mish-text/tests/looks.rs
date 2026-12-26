// SPDX-License-Identifier: GPL-3.0-only
//! Capitals, letters above and below the line, features, axes and colours of letters, with small
//! fonts made for it (`tools/testfonts/make.py`): their letters are boxes, so all that is drawn
//! can be told in numbers, and it is the same on every system.

use mish_text::{Case, Colored, Look, Part, Place, Style, abilities, add_font, layout, outlines};
use mish_vector::kurbo::{Rect, Shape};
use std::sync::Once;

const AXES: &str = "Mish Test Axes";
const COLORS: &str = "Mish Test Colors";
const STRIKES: &str = "Mish Test Strikes";
const BITMAPS: &str = "Mish Test Bitmaps";

fn fonts() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let all: [(&str, &[u8]); 4] = [
            (AXES, include_bytes!("fonts/axes.ttf")),
            (COLORS, include_bytes!("fonts/colors.ttf")),
            (STRIKES, include_bytes!("fonts/strikes.ttf")),
            (BITMAPS, include_bytes!("fonts/bitmaps.ttf")),
        ];
        for (name, data) in all {
            assert!(add_font(data.to_vec(), name), "{name}");
        }
        assert!(!add_font(b"no font".to_vec(), "Nothing"));
    });
}

/// 100 pixels to an em, so that a unit of the font is a tenth of a pixel.
fn style(font: &str, look: Look) -> Style {
    fonts();
    Style {
        font: font.into(),
        size: 100.0,
        look,
        ..Style::default()
    }
}

/// The boxes of the letters of a text, from left to right.
fn boxes(text: &str, style: &Style) -> Vec<Rect> {
    let all = outlines(text, style, &[], 1.0);
    let paths = all.iter().filter_map(|o| o.letters.as_ref());
    let mut out: Vec<Rect> = Vec::new();
    for path in paths {
        let subs = path
            .path
            .elements()
            .split(|e| matches!(e, mish_vector::kurbo::PathEl::ClosePath));
        let subs = subs.filter(|s| !s.is_empty());
        out.extend(subs.map(|s| mish_vector::kurbo::BezPath::from_vec(s.to_vec()).bounding_box()));
    }
    out.sort_by(|a, b| a.x0.total_cmp(&b.x0));
    out
}

#[track_caller]
fn assert_box(got: Rect, [x0, y0, x1, y1]: [f64; 4]) {
    let want = Rect::new(x0, y0, x1, y1);
    let far = [got.x0 - x0, got.y0 - y0, got.x1 - x1, got.y1 - y1];
    assert!(far.iter().all(|d| d.abs() < 0.02), "{got:?}, not {want:?}");
}

fn axis(tag: &[u8; 4], at: f64) -> Look {
    Look {
        axes: vec![(*tag, at)],
        ..Look::default()
    }
}

#[test]
fn an_axis_moves_the_letters_and_what_is_after_them() {
    let of = |font: &str, look| boxes("AB", &style(font, look));
    let plain = of(AXES, Look::default());
    assert_box(plain[0], [10.0, -70.0, 70.0, 0.0]);
    assert_box(plain[1], [90.0, -70.0, 140.0, 0.0]);
    let heavy = of(AXES, axis(b"wght", 900.0));
    assert_box(heavy[0], [10.0, -70.0, 90.0, 0.0]);
    assert_box(heavy[1], [110.0, -70.0, 160.0, 0.0]);
    // Halfway, and past the end, where it stays.
    assert_box(of(AXES, axis(b"wght", 650.0))[0], [10.0, -70.0, 80.0, 0.0]);
    assert_eq!(of(AXES, axis(b"wght", 5000.0)), heavy);
    // The other one, by itself and together.
    assert_box(of(AXES, axis(b"HOLE", 100.0))[0], [10.0, -40.0, 70.0, 0.0]);
    let mut both = axis(b"HOLE", 50.0);
    both.axes.push((*b"wght", 900.0));
    assert_box(of(AXES, both)[0], [10.0, -55.0, 90.0, 0.0]);
    // The style says where on the axis it is, unless the axis is asked for itself.
    let bold = of("Mish Test Axes Bold", Look::default());
    assert_box(bold[0], [10.0, -70.0, 82.0, 0.0]);
    assert_eq!(of("Mish Test Axes Bold", axis(b"wght", 400.0)), plain);
    // What the font does not have changes nothing.
    assert_eq!(of(AXES, axis(b"wdth", 50.0)), plain);
    assert_eq!(of(AXES, axis(b"wght", f64::NAN)), plain);
}

#[test]
fn a_font_says_what_it_can_do() {
    fonts();
    let a = abilities(AXES);
    let features: Vec<_> = a
        .features
        .iter()
        .map(|f| (&*f.tag, f.name.as_deref()))
        .collect();
    assert_eq!(features, [("ss01", Some("Pointed"))]);
    let axes: Vec<_> = a
        .axes
        .iter()
        .map(|x| (&*x.tag, &*x.name, x.least, x.own, x.most))
        .collect();
    let want = [
        ("wght", "Weight", 100.0, 400.0, 900.0),
        ("HOLE", "Headroom", 0.0, 0.0, 100.0),
    ];
    assert_eq!(axes, want);
    assert_eq!(abilities("Mish Test Axes Bold").axes[0].own, 700.0);
}

#[test]
fn small_capitals_are_the_ones_of_the_font_or_made() {
    let small = Look {
        case: Case::Small,
        ..Look::default()
    };
    let b = boxes("Aab", &style(AXES, small));
    assert_box(b[0], [10.0, -70.0, 70.0, 0.0]);
    // The font has one for the a, 600 high.
    assert_box(b[1], [90.0, -60.0, 140.0, 0.0]);
    // It has none for the b: a capital, smaller.
    assert_box(b[2], [157.0, -49.0, 192.0, 0.0]);
    let large = Look {
        case: Case::Capitals,
        ..Look::default()
    };
    let all = style(AXES, large.clone());
    assert_eq!(
        boxes("ab", &all),
        boxes("AB", &style(AXES, Look::default()))
    );
    // A letter that becomes two is one for the cursor, and has the room of both.
    let one = layout("aß b", &style("IBM Plex Sans", large));
    let two = layout("ASS B", &style("IBM Plex Sans", Look::default()));
    assert_eq!(one.glyphs.len(), two.glyphs.len());
    let far = one
        .glyphs
        .iter()
        .zip(&two.glyphs)
        .map(|(a, b)| (a.x - b.x).abs());
    assert!(far.fold(0.0, f64::max) < 1e-9);
    let spots: Vec<_> = one.lines[0].spots.iter().map(|s| s.text.clone()).collect();
    assert_eq!(spots, [0..1, 1..3, 3..4, 4..5]);
    assert_eq!(one.lines[0].spots[1].right, two.lines[0].spots[2].right);
}

#[test]
fn letters_go_above_and_below_the_line() {
    let at = |place| Look {
        place,
        ..Look::default()
    };
    let (high, low) = (
        boxes("A", &style(AXES, at(Place::Above))),
        boxes("A", &style(AXES, at(Place::Below))),
    );
    assert_box(high[0], [5.83, -33.3 - 40.81, 40.81, -33.3]);
    assert_box(low[0], [5.83, 33.3 - 40.81, 40.81, 33.3]);
    // Next to others: the line does not grow, and everybody else stays.
    let plain = style(AXES, Look::default());
    let mut mixed = plain.clone();
    mixed.parts = vec![Part {
        text: 1..2,
        font: AXES.into(),
        size: 100.0,
        tracking: 0.0,
        baseline_shift: 0.0,
        stretch: [1.0; 2],
        look: at(Place::Above),
    }];
    let b = boxes("AAA", &mixed);
    assert_box(b[0], [10.0, -70.0, 70.0, 0.0]);
    assert_box(b[1], [85.83, -74.11, 120.81, -33.3]);
    assert_box(b[2], [80.0 + 46.64 + 10.0, -70.0, 80.0 + 46.64 + 70.0, 0.0]);
    let (a, b) = (layout("AAA", &plain), layout("AAA", &mixed));
    let line = |l: &mish_text::Laid| [l.lines[0].above, l.lines[0].below];
    assert_eq!(line(&a), line(&b));
    // Its place is counted from where the letters are anyway.
    mixed.parts[0].baseline_shift = 10.0;
    assert_box(boxes("AAA", &mixed)[1], [85.83, -84.11, 120.81, -43.3]);
}

#[test]
fn a_feature_puts_other_letters_in_their_places() {
    let of = |features: &str| {
        let look = Look {
            features: features.into(),
            ..Look::default()
        };
        let all = outlines("A", &style(AXES, look), &[], 1.0);
        all[0].letters.as_ref().map_or(0.0, |o| o.path.area().abs())
    };
    assert!((of("") - 4200.0).abs() < 1.0);
    assert!((of("ss01") - 2100.0).abs() < 1.0);
    assert!((of("ss01=0") - 4200.0).abs() < 1.0);
    assert!((of("ss02 zero") - 4200.0).abs() < 1.0);
    // Ligatures are taken apart in a font that has them.
    let count = |features: &str| {
        let look = Look {
            features: features.into(),
            ..Look::default()
        };
        layout("ffi", &style("IBM Plex Sans", look)).glyphs.len()
    };
    assert!(count("") < 3);
    assert_eq!(count("liga=0"), 3);
}

/// The only letter of a text, which has colours.
fn colored(font: &str, letter: char) -> Colored {
    let all = outlines(&letter.to_string(), &style(font, Look::default()), &[], 1.0);
    assert!(all[0].letters.is_none(), "it is not drawn twice");
    assert_eq!(all[0].colored.len(), 1, "{font} {letter:?}");
    all[0].colored[0].clone()
}

/// The colour of a letter at a place of its em, from the bottom left, with `px` pixels to an em.
fn color_at(c: &Colored, px: f64, [x, y]: [f64; 2], text: [f64; 4]) -> [f64; 4] {
    let p = c.picture(px, text).expect("a picture");
    let at = p.to_em.inverse() * mish_vector::kurbo::Point::new(x, -y);
    // A picture is no larger than what there is to see.
    let whole = Rect::new(0.0, 0.0, p.width.into(), p.height.into());
    if !whole.contains(at) {
        return NOTHING;
    }
    let i = 4 * (at.y as usize * p.width as usize + at.x as usize);
    [0, 1, 2, 3].map(|k| f64::from(p.rgba[i + k]) / 255.0)
}

#[track_caller]
fn assert_color(got: [f64; 4], want: [f64; 4]) {
    let far = got.iter().zip(want).map(|(a, b)| (a - b).abs());
    assert!(far.fold(0.0, f64::max) < 0.02, "{got:?}, not {want:?}");
}

const RED: [f64; 4] = [1.0, 0.0, 0.0, 1.0];
const GREEN: [f64; 4] = [0.0, 1.0, 0.0, 1.0];
const BLUE: [f64; 4] = [0.0, 0.0, 1.0, 1.0];
const NOTHING: [f64; 4] = [0.0; 4];
const LOW: [f64; 2] = [0.25, 0.25];
const HIGH: [f64; 2] = [0.75, 0.75];

#[test]
fn letters_are_drawn_from_areas_of_colour() {
    let white = [1.0; 4];
    let at = |letter, place| color_at(&colored(COLORS, letter), 100.0, place, white);
    // Two areas, the right one in the colour of the text.
    let two = colored(COLORS, '\u{1F600}');
    assert_box(two.bounds, [0.0, -100.0, 100.0, 0.0]);
    assert_color(color_at(&two, 100.0, LOW, white), RED);
    assert_color(color_at(&two, 100.0, HIGH, white), white);
    assert_color(color_at(&two, 100.0, HIGH, BLUE), BLUE);
    // Gradients: along, around the middle, and against the clock from the right.
    assert_color(at('\u{1F601}', [0.25, 0.5]), [0.75, 0.0, 0.25, 1.0]);
    assert_color(at('\u{1F602}', [0.5, 0.75]), [0.5, 0.5, 0.5, 1.0]);
    assert_color(at('\u{1F603}', [0.5, 0.95]), GREEN);
    assert_color(at('\u{1F603}', [0.05, 0.5]), BLUE);
    // One area cut out of another.
    assert_color(at('\u{1F604}', [0.1, 0.1]), GREEN);
    assert_color(at('\u{1F604}', [0.5, 0.5]), NOTHING);
    // One that is moved, half clear.
    assert_color(at('\u{1F605}', LOW), NOTHING);
    assert_color(at('\u{1F605}', [0.9, 0.9]), [0.0, 0.0, 0.5, 0.5]);
}

#[test]
fn letters_are_drawn_from_pictures() {
    let half = [0.5, 0.5, 0.5, 0.5];
    for font in [STRIKES, BITMAPS] {
        let c = colored(font, '\u{1F600}');
        assert_box(c.bounds, [0.0, -100.0, 100.0, 0.0]);
        for px in [10.0, 30.0, 300.0] {
            let at = |place| color_at(&c, px, place, [1.0; 4]);
            assert_color(at([0.25, 0.75]), RED);
            assert_color(at(HIGH), GREEN);
            assert_color(at(LOW), BLUE);
            assert_color(at([0.75, 0.25]), half);
        }
    }
    // The next larger size there is.
    let c = colored(STRIKES, '\u{1F600}');
    let side = |px| c.picture(px, [1.0; 4]).map(|p| p.width);
    assert_eq!(
        [side(8.0), side(30.0), side(900.0)],
        [Some(20), Some(80), Some(80)]
    );
    // The same one looking the other way.
    let turned = colored(STRIKES, '\u{1F601}');
    assert_box(turned.bounds, [0.0, -100.0, 100.0, 0.0]);
    let at = |place| color_at(&turned, 30.0, place, [1.0; 4]);
    assert_color(at([0.25, 0.75]), GREEN);
    assert_color(at(HIGH), RED);
}

/// They stand in the text like any other letter, as large as it is.
#[test]
fn coloured_letters_stand_among_the_others() {
    let mut s = style(COLORS, Look::default());
    s.stretch = [2.0, 0.5];
    s.baseline_shift = 7.0;
    s.look.place = Place::Above;
    let all = outlines("\u{1F600}\u{1F604}", &s, &[], 1.0);
    let c = &all[0].colored[1];
    let (w, h) = (200.0 * 0.583, 50.0 * 0.583);
    let y = -7.0 - 0.333 * 50.0;
    assert_box(c.bounds, [w, y - h, 2.0 * w, y]);
    let p = c.picture(100.0, [1.0; 4]).expect("a picture");
    let whole = Rect::new(0.0, 0.0, p.width.into(), p.height.into());
    let seen = c.place(&p).transform_rect_bbox(whole);
    // With a pixel around it.
    assert!(seen.contains_rect(c.bounds) && seen.width() < c.bounds.width() * 1.05);
    // What is measured has them in it.
    let b = mish_text::bounds("\u{1F600}\u{1F604}", &s).expect("letters");
    assert_box(Rect::new(b[0], b[1], b[2], b[3]), [0.0, y - h, 2.0 * w, y]);
}

/// Whatever the emoji font of the computer, if it has one: it is found, and in colours.
#[test]
fn the_emoji_of_this_computer_have_colours() {
    // One of several characters that are drawn as one is an astronaut: a family would be the
    // better test, but on Linux families are grey.
    let text = "\u{1F600}\u{1F468}\u{200D}\u{1F680}\u{1F44D}\u{1F3FD}";
    let all = outlines(text, &style("IBM Plex Sans", Look::default()), &[], 1.0);
    let found = &all[0].colored;
    if found.is_empty() {
        let must = std::env::var_os("MISH_REQUIRE_EMOJI").is_some();
        assert!(!must, "no letter of {text} has colours");
        eprintln!("skipped: there is no font with emoji");
        return;
    }
    assert_eq!(found.len(), 3, "joined into three");
    for (i, c) in found.iter().enumerate() {
        let p = c.picture(100.0, [1.0; 4]).expect("a picture");
        let gray = |p: &[u8]| p[0].abs_diff(p[1]) < 24 && p[1].abs_diff(p[2]) < 24;
        let seen = p.rgba.chunks_exact(4).filter(|p| p[3] > 128);
        let (gray, bright): (Vec<_>, Vec<_>) = seen.partition(|p| gray(p));
        assert!(bright.len() > 200, "{i}: {} {}", gray.len(), bright.len());
    }
}
