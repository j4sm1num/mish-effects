// SPDX-License-Identifier: GPL-3.0-only
//! Text layout and the outlines of letters for text layers.
//!
//! The fonts are the ones the program ships (IBM Plex) and those of the system. Parley picks
//! them, shapes the letters (kerning, ligatures, marks, writing from right to left) and finds
//! where lines may break; the outlines of the letters come from Skrifa. The renderer fills
//! them like any other shape.
//!
//! Layout follows the convention of motion graphics tools. The origin of a text without a box
//! is on the baseline of the first line, at its left end, centre or right end depending on
//! the justification; lines below step down by the leading (120 % of the size by default).
//! Every line is a paragraph of its own then, so paragraph spacing goes between all lines,
//! and the first line indent moves each of them. In a box the lines wrap at its width, the
//! first one hangs from its top, and lines that its height has no room for are left out.
//!
//! Parts of a text can have a font, a size and a spacing of their own ([`Style::parts`]). A line
//! is then as far below the last one as its largest letters ask for.
#![forbid(unsafe_code)]

use std::ops::Range;

mod abilities;
mod animate;
mod caret;
mod colored;
mod files;
mod fonts;
mod frame;
mod layout;
mod look;
mod matching;
mod on_path;
mod outline;
mod raster;
mod select;
mod specimen;
mod written;

pub use abilities::{Abilities, Axis, FEATURES, Feature, abilities};
pub use animate::{Animator, Moved, animated};
pub use caret::{Caret, Step};
pub use colored::{Colored, Picture};
pub use files::{FontFile, can_write, file_for, ships};
pub use fonts::{
    DEFAULT_FONT, add_font, families, family_shown, is_available, join, split, stamp, styles,
};
pub use frame::{Unframed, frame_around, unframed};
pub use layout::{Face, Laid, Line, Placed, Spot, layout};
pub use look::{Case, Look, Place, is_on, switch};
pub use matching::{Kind, Matched, Slant, by_postscript, family_of, matching};
pub use on_path::{Rails, Track};
pub use outline::{Outline, Outlines, outlines};
pub use raster::{MAX_SIDE, Raster, bounds, rasterize};
pub use select::{Join, Places, Range as SelectedRange, Selector, Shape, Source, Unit, selected};
pub use specimen::{Weighted, digits_are_even, specimen, weighted, writes};

/// Where the lines of a paragraph are. The last four stretch the spaces so that both ends of
/// a line meet the box, and differ in what they do with the last line. Without a box there is
/// nothing to stretch to.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Justify {
    #[default]
    Left,
    Center,
    Right,
    LastLeft,
    LastCenter,
    LastRight,
    All,
}

impl Justify {
    pub const ALL: [Justify; 7] = [
        Justify::Left,
        Justify::Center,
        Justify::Right,
        Justify::LastLeft,
        Justify::LastCenter,
        Justify::LastRight,
        Justify::All,
    ];

    pub fn from_index(i: u32) -> Justify {
        Self::ALL.get(i as usize).copied().unwrap_or_default()
    }

    pub fn index(self) -> u32 {
        self as u32
    }

    /// Where a line stands on its own, as the last one of a paragraph and all lines without a
    /// box do.
    pub fn alone(self) -> Justify {
        match self {
            Justify::LastLeft | Justify::All => Justify::Left,
            Justify::LastCenter => Justify::Center,
            Justify::LastRight => Justify::Right,
            j => j,
        }
    }
}

/// Letters that are set in another way than the rest of their text.
#[derive(Clone, Debug, PartialEq)]
pub struct Part {
    /// The bytes of the text, on whole letters.
    pub text: Range<usize>,
    /// What it has instead of the values of the [`Style`] with these names.
    pub font: String,
    pub size: f64,
    pub tracking: f64,
    pub baseline_shift: f64,
    pub stretch: [f64; 2],
    pub look: Look,
}

/// How a text is set.
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    /// The font by family and style, "IBM Plex Sans Medium".
    pub font: String,
    /// Size in pixels (the em).
    pub size: f64,
    /// Extra space after each character, in thousandths of an em.
    pub tracking: f64,
    pub justify: Justify,
    /// Distance between baselines in pixels; 0 means 120 % of the size.
    pub leading: f64,
    /// How far the characters are raised above their line, in pixels.
    pub baseline_shift: f64,
    /// Width and height of the characters, 1 as designed. Tracking widens with them.
    pub stretch: [f64; 2],
    pub look: Look,
    /// Indents from the left and the right, and of a paragraph's first line, in pixels.
    pub indent: [f64; 3],
    /// Space before and after a paragraph, in pixels; none before the first one.
    pub space: [f64; 2],
    /// The box the text wraps in: left, top, width and height. As high as it has to be if the
    /// height is 0.
    pub frame: Option<[f64; 4]>,
    /// The lines go down, the first one at the right. What is laid out is the same text on
    /// level lines; [`Rails`] take it from there to its place.
    pub vertical: bool,
    /// In the order of the text, and none over another.
    pub parts: Vec<Part>,
}

impl Default for Style {
    fn default() -> Style {
        Style {
            font: DEFAULT_FONT.to_owned(),
            size: 96.0,
            tracking: 0.0,
            justify: Justify::Left,
            leading: 0.0,
            baseline_shift: 0.0,
            stretch: [1.0; 2],
            look: Look::default(),
            indent: [0.0; 3],
            space: [0.0; 2],
            frame: None,
            vertical: false,
            parts: Vec::new(),
        }
    }
}

/// The distance between baselines that goes with a size.
pub fn auto_leading(size: f64) -> f64 {
    size * 1.2
}

impl Style {
    /// The box as it is seen. One for lines that go down has to have a height; without one it is
    /// as high as it is wide.
    pub fn seen_frame(&self) -> Option<[f64; 4]> {
        let [x, y, w, h] = self.frame?;
        let h = if self.vertical && h <= 0.0 { w } else { h };
        Some([x, y, w, h])
    }

    /// The box that level lines are laid out in: for lines that go down it is lying.
    pub(crate) fn level_frame(&self) -> Option<[f64; 4]> {
        let [x, y, w, h] = self.seen_frame()?;
        Some(if self.vertical {
            [0.0, 0.0, h, w]
        } else {
            [x, y, w, h]
        })
    }

    /// Everything that tells styles apart in a cache: the fonts and the numbers.
    pub fn key(&self) -> (String, Vec<f64>) {
        // Taken apart, so that a new field cannot be left out.
        let Style {
            font,
            size,
            tracking,
            justify,
            leading,
            baseline_shift,
            stretch: [w, h],
            look,
            indent: [left, right, first],
            space: [before, after],
            frame,
            vertical,
            parts,
        } = self;
        // No box is told from any other by a width that none can have.
        let [box_x, box_y, box_w, box_h] = frame.unwrap_or([0.0, 0.0, -1.0, 0.0]);
        let mut fonts = font.clone();
        let mut numbers = vec![
            *size,
            *tracking,
            f64::from(justify.index()),
            *leading,
            *baseline_shift,
            *w,
            *h,
            *left,
            *right,
            *first,
            *before,
            *after,
            box_x,
            box_y,
            box_w,
            box_h,
            f64::from(u8::from(*vertical)),
        ];
        look.key(&mut fonts, &mut numbers);
        for p in parts {
            let Part {
                text,
                font,
                size,
                tracking,
                baseline_shift,
                stretch: [w, h],
                look,
            } = p;
            fonts.push('\0');
            fonts.push_str(font);
            let ends = [text.start as f64, text.end as f64];
            numbers.extend(ends);
            numbers.extend([*size, *tracking, *baseline_shift, *w, *h]);
            look.key(&mut fonts, &mut numbers);
        }
        (fonts, numbers)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_hold_the_raster() {
        let style = Style::default();
        let b = bounds("Hi there", &style).expect("glyphs");
        let r = rasterize("Hi there", &style, 1.0);
        // The raster adds a pixel of margin around the outline, on whole pixels.
        assert!(
            r.origin[0] <= b[0] && b[0] - r.origin[0] <= 2.0,
            "{b:?} {:?}",
            r.origin
        );
        assert!(r.origin[1] <= b[1] && b[1] - r.origin[1] <= 2.0);
        assert!(r.origin[0] + f64::from(r.width) >= b[2]);
        assert!(r.origin[1] + f64::from(r.height) >= b[3]);
        assert!(bounds("   ", &style).is_none());
        for j in Justify::ALL {
            assert_eq!(Justify::from_index(j.index()), j);
        }
    }

    #[test]
    fn lines_step_by_the_leading_and_paragraph_space() {
        let ys = |s: &Style| {
            let mut y: Vec<f64> = layout("a\nb\nc", s).glyphs.iter().map(|g| g.y).collect();
            y.dedup();
            y
        };
        let mut s = Style::default();
        assert_eq!(ys(&s), [0.0, 96.0 * 1.2, 2.0 * 96.0 * 1.2]);
        s.leading = 50.0;
        assert_eq!(ys(&s), [0.0, 50.0, 100.0]);
        s.space = [10.0, 5.0];
        assert_eq!(ys(&s), [0.0, 65.0, 130.0], "the first line stays");
        s.baseline_shift = 7.0;
        assert_eq!(ys(&s), [-7.0, 58.0, 123.0], "up is up");
    }

    #[test]
    fn characters_stretch_from_the_baseline() {
        let plain = Style {
            tracking: 100.0,
            ..Style::default()
        };
        let wide = Style {
            stretch: [2.0, 0.5],
            ..plain.clone()
        };
        let (a, b) = (layout("Hill", &plain).glyphs, layout("Hill", &wide).glyphs);
        assert!(
            a.iter()
                .zip(&b)
                .all(|(a, b)| (a.x * 2.0 - b.x).abs() < 1e-9)
        );
        let (a, b) = (
            bounds("Hill", &plain).expect("glyphs"),
            bounds("Hill", &wide).expect("glyphs"),
        );
        for (i, k) in [2.0, 0.5, 2.0, 0.5].into_iter().enumerate() {
            assert!((a[i] * k - b[i]).abs() < 1e-2, "{a:?} {b:?}");
        }
    }

    #[test]
    fn indents_go_by_the_justification() {
        let x = |justify, indent| {
            let s = Style {
                justify,
                indent,
                ..Style::default()
            };
            layout("Hi", &s).glyphs[0].x
        };
        for (j, moved) in [
            (Justify::Left, 30.0 + 5.0),
            (Justify::Center, (30.0 + 5.0 - 10.0) / 2.0),
            (Justify::Right, -10.0),
        ] {
            let d = x(j, [30.0, 10.0, 5.0]) - x(j, [0.0; 3]);
            assert!((d - moved).abs() < 1e-9, "{j:?}: {d}");
        }
    }

    #[test]
    fn lines_and_justification() {
        let mut s = Style {
            size: 100.0,
            ..Style::default()
        };
        let left = layout("AV", &s).glyphs;
        assert_eq!(left.len(), 2);
        assert_eq!(left[0].x, 0.0);
        assert_eq!(left[0].y, 0.0);
        // Kerning pulls V towards A: the pair is narrower than the two letters apart.
        let a = layout("A", &s).glyphs;
        let v_alone_x = layout("AA", &s).glyphs[1].x;
        assert!(
            left[1].x < v_alone_x,
            "kerning {} vs {}",
            left[1].x,
            v_alone_x
        );
        assert_eq!(a[0].x, 0.0);
        // Second line one leading down.
        let two = layout("A\nB", &s).glyphs;
        assert_eq!(two[1].y, 120.0);
        // Centred and right: the line ends around the origin.
        s.justify = Justify::Right;
        let right = layout("AV", &s).glyphs;
        assert!(right[0].x < 0.0);
        s.justify = Justify::Center;
        let mid = layout("AV", &s).glyphs;
        assert!((mid[0].x - right[0].x / 2.0).abs() < 1e-9);
        // Tracking adds space between characters.
        let tracked = layout(
            "AA",
            &Style {
                tracking: 100.0,
                size: 100.0,
                ..Style::default()
            },
        )
        .glyphs;
        assert!((tracked[1].x - v_alone_x - 10.0).abs() < 1e-9);
    }

    #[test]
    fn the_mask_covers_the_glyphs() {
        let s = Style {
            size: 80.0,
            ..Style::default()
        };
        let r = rasterize("Hi", &s, 1.0);
        assert!(r.width > 40 && r.height > 50, "{}×{}", r.width, r.height);
        // The text sits above the baseline: the mask starts at the cap height.
        assert!(r.origin[1] < -50.0 && r.origin[1] > -70.0, "{:?}", r.origin);
        let solid = r.alpha.iter().filter(|a| **a == 255).count();
        let edge = r.alpha.iter().filter(|a| **a > 0 && **a < 255).count();
        assert!(solid > 500 && edge > 50, "solid {solid}, edge {edge}");
        // Twice the scale: twice the size, the same place.
        let r2 = rasterize("Hi", &s, 2.0);
        assert!((f64::from(r2.width) / f64::from(r.width) - 2.0).abs() < 0.1);
        // The same place, up to the one-mask-pixel margin, which shrinks with the scale.
        assert!((r2.origin[1] - r.origin[1]).abs() <= 1.0 + 0.5);
        assert_eq!(rasterize("", &s, 1.0).width, 0);
        assert_eq!(rasterize("   ", &s, 1.0).width, 0);
    }

    #[test]
    fn huge_text_is_drawn_smaller_rather_than_not_at_all() {
        let s = Style {
            size: 4000.0,
            ..Style::default()
        };
        let r = rasterize("WWWW", &s, 4.0);
        assert!(r.width <= MAX_SIDE && r.height <= MAX_SIDE);
        assert!(r.scale < 4.0);
    }

    #[test]
    fn cyrillic_is_set() {
        let r = rasterize("Привет", &Style::default(), 1.0);
        assert!(r.width > 200, "{}", r.width);
    }

    /// Letters of the shipped fonts only, so it is the same everywhere.
    const PROSE: &str = "The quick brown fox jumps over the lazy dog and runs away";

    fn boxed(w: f64, h: f64, justify: Justify) -> Style {
        Style {
            size: 40.0,
            justify,
            frame: Some([10.0, 20.0, w, h]),
            ..Style::default()
        }
    }

    #[test]
    fn a_box_wraps_between_words() {
        let laid = layout(PROSE, &boxed(300.0, 0.0, Justify::Left));
        assert!(laid.lines.len() > 3, "{:?}", laid.lines);
        assert_eq!(laid.left_out, 0);
        let mut read = String::new();
        for (i, l) in laid.lines.iter().enumerate() {
            let t = &PROSE[l.text.clone()];
            read += t;
            assert!(!t.starts_with(' '), "{t:?}");
            assert!(t.ends_with(' ') || i + 1 == laid.lines.len(), "{t:?}");
            assert_eq!(l.left, 10.0);
            assert!(l.right <= 310.0 + 1e-6, "{l:?}");
            if i > 0 {
                assert!((l.baseline - laid.lines[i - 1].baseline - 48.0).abs() < 1e-9);
            }
        }
        assert_eq!(read, PROSE, "nothing is lost");
        // The first line hangs from the top: its tall letters reach neither over it nor far
        // below it.
        let top = bounds("Tdb", &boxed(300.0, 0.0, Justify::Left)).expect("glyphs")[1];
        assert!((20.0..40.0).contains(&top), "{top}");
        // A word wider than the box is broken.
        let laid = layout("Incomprehensibilities", &boxed(120.0, 0.0, Justify::Left));
        assert!(laid.lines.len() > 2);
        assert!(laid.lines.iter().all(|l| l.right <= 130.0 + 1e-6));
    }

    #[test]
    fn a_line_meets_the_sides_its_justification_names() {
        use Justify::*;
        for j in Justify::ALL {
            let mut s = boxed(300.0, 0.0, j);
            s.indent = [15.0, 5.0, 0.0];
            let (from, to) = (25.0, 305.0);
            let laid = layout(PROSE, &s);
            let n = laid.lines.len();
            for (i, l) in laid.lines.iter().enumerate() {
                let last = i + 1 == n;
                let left = matches!((j, last), (Left, _) | (LastLeft, _) | (All, _))
                    || matches!((j, last), (LastCenter | LastRight, false));
                let right = matches!((j, last), (Right, _) | (LastRight, _) | (All, _))
                    || matches!((j, last), (LastLeft | LastCenter, false));
                assert_eq!((l.left - from).abs() < 1e-6, left, "{j:?} {i}: {l:?}");
                assert_eq!((l.right - to).abs() < 1e-6, right, "{j:?} {i}: {l:?}");
                if j == Center {
                    assert!((l.left + l.right - from - to).abs() < 1e-6);
                }
            }
        }
        // Without a box there is no width to fill: such a text begins at the origin.
        let mut s = Style::default();
        let plain = layout("one two", &s);
        s.justify = All;
        assert_eq!(layout("one two", &s), plain);
    }

    #[test]
    fn indents_tracking_and_stretch_take_part_in_wrapping() {
        let base = boxed(300.0, 0.0, Justify::Left);
        let count = |s: &Style| layout(PROSE, s).lines.len();
        let n = count(&base);
        let changes: [fn(&mut Style); 4] = [
            |s| s.indent = [80.0, 40.0, 0.0],
            |s| s.tracking = 300.0,
            |s| s.stretch[0] = 1.6,
            |s| s.size = 70.0,
        ];
        for (i, change) in changes.into_iter().enumerate() {
            let mut s = base.clone();
            change(&mut s);
            assert!(count(&s) > n, "{i}");
            let to = 310.0 - s.indent[1];
            for l in layout(PROSE, &s).lines {
                assert!(l.right <= to + 1e-3, "{i}: {l:?}");
            }
        }
        // Only the first line of a paragraph moves, in and out.
        for first in [60.0, -8.0] {
            let mut s = base.clone();
            s.indent[2] = first;
            let laid = layout(&format!("{PROSE}\n{PROSE}"), &s);
            for l in &laid.lines {
                let starts = l.text.start == 0 || l.text.start == PROSE.len() + 1;
                assert_eq!(l.left, if starts { 10.0 + first } else { 10.0 }, "{l:?}");
                assert!(l.right <= 310.0 + 1e-3);
            }
        }
    }

    #[test]
    fn lines_without_room_are_left_out() {
        let all = layout(PROSE, &boxed(300.0, 0.0, Justify::Left));
        let some = layout(PROSE, &boxed(300.0, 130.0, Justify::Left));
        assert_eq!(some.lines[..], all.lines[..some.lines.len()]);
        assert_eq!(some.lines.len() + some.left_out, all.lines.len());
        assert_eq!(some.lines.len(), 2, "two lines of 48 and a part of a third");
        let none = layout(PROSE, &boxed(300.0, 10.0, Justify::Left));
        assert!(none.glyphs.is_empty() && none.left_out == all.lines.len());
    }

    #[test]
    fn size_scales_everything_alike() {
        let at = |size: f64| {
            let s = Style {
                size,
                tracking: 37.0,
                ..Style::default()
            };
            layout("Wave, office", &s).glyphs
        };
        for (a, b) in at(20.0).iter().zip(&at(143.7)) {
            assert!((a.x * 143.7 / 20.0 - b.x).abs() < 1e-9);
        }
    }

    #[test]
    fn a_letter_the_font_lacks_comes_from_another() {
        let mono = Style {
            font: "IBM Plex Mono".into(),
            ..Style::default()
        };
        // Greek is only in the Sans of the shipped fonts.
        let laid = layout("aλb", &mono);
        assert_eq!(laid.glyphs.len(), 3);
        let faces: Vec<usize> = laid.glyphs.iter().map(|g| g.face).collect();
        assert_eq!(faces[0], faces[2]);
        assert_ne!(faces[0], faces[1]);
        assert!(laid.glyphs.iter().all(|g| g.glyph != 0));
    }

    /// Where a word ends is in a dictionary, and does not depend on there being letters to draw.
    #[test]
    fn languages_without_spaces_break_between_words() {
        let (first, second) = ("สวัสดี", "ครับ");
        let one = layout(first, &Style::default()).lines[0].clone();
        let s = Style {
            frame: Some([0.0, 0.0, one.right - one.left + 1.0, 0.0]),
            ..Style::default()
        };
        let both = format!("{first}{second}");
        let lines = layout(&both, &s).lines;
        let read: Vec<&str> = lines.iter().map(|l| &both[l.text.clone()]).collect();
        assert_eq!(read[0], first);
        assert_eq!(read[1..].concat(), second);
        // Chinese breaks between any two characters, but no line begins with a full stop.
        let text = "中文段落会在边框处自动换行。";
        for w in 200..700 {
            let s = Style {
                size: 50.0,
                frame: Some([0.0, 0.0, f64::from(w), 0.0]),
                ..Style::default()
            };
            for l in layout(text, &s).lines {
                assert!(!text[l.text.clone()].starts_with('。'), "{w}");
            }
        }
    }

    #[test]
    fn an_unknown_font_still_draws() {
        let s = Style {
            font: "No Such Font".into(),
            ..Style::default()
        };
        assert_eq!(layout("Hi", &s), layout("Hi", &Style::default()));
    }

    /// The order does not depend on there being letters to draw.
    #[test]
    fn text_from_right_to_left_is_put_in_that_order() {
        let bytes = |t: &str, s: &Style| -> Vec<usize> {
            layout(t, s).glyphs.iter().map(|g| g.text.start).collect()
        };
        let s = Style::default();
        assert_eq!(bytes("אבג", &s), [4, 2, 0]);
        // A Latin word in the middle keeps its own order; so do digits.
        assert_eq!(bytes("א ab ג", &s), [6, 5, 3, 4, 2, 0]);
        assert_eq!(bytes("ab אב", &s), [0, 1, 2, 5, 3]);
        // The first line is indented on the right, where it starts, and an unfilled line
        // of a justified paragraph stays there.
        let mut s = boxed(300.0, 0.0, Justify::All);
        s.indent[2] = 50.0;
        let l = &layout("אבג", &s).lines[0];
        assert!((l.right - 260.0).abs() < 1e-6, "{l:?}");
    }

    fn part(text: Range<usize>, size: f64) -> Part {
        Part {
            text,
            font: DEFAULT_FONT.to_owned(),
            size,
            tracking: 0.0,
            baseline_shift: 0.0,
            stretch: [1.0; 2],
            look: Look::default(),
        }
    }

    #[test]
    fn a_part_that_is_like_the_rest_moves_nothing() {
        for text in ["AVAV fi\nПривет", "سلام لا\nab"] {
            let plain = Style::default();
            // Not within the letters that Arabic draws as one.
            let cut = text.char_indices().map(|(i, _)| i).nth(3).expect("letters");
            let mut parted = plain.clone();
            parted.parts = vec![part(cut..text.len(), plain.size)];
            let (a, b) = (layout(text, &plain), layout(text, &parted));
            assert_eq!(a.glyphs.len(), b.glyphs.len());
            for (a, b) in a.glyphs.iter().zip(&b.glyphs) {
                assert_eq!((a.glyph, &a.text), (b.glyph, &b.text));
                assert!((a.x - b.x).abs() < 1e-3 && (a.y - b.y).abs() < 1e-9);
                assert_eq!(b.part, usize::from(b.text.start >= cut));
            }
        }
    }

    #[test]
    fn letters_of_another_size_take_their_room() {
        let plain = Style::default();
        let mut s = plain.clone();
        s.parts = vec![part(1..2, 2.0 * plain.size)];
        let (a, b) = (layout("oooo", &plain), layout("oooo", &s));
        let wide = |l: &Laid, i: usize| l.glyphs[i + 1].x - l.glyphs[i].x;
        assert!((wide(&b, 0) - wide(&a, 0)).abs() < 1e-3);
        assert!((wide(&b, 1) - 2.0 * wide(&a, 1)).abs() < 1e-3);
        assert!((wide(&b, 2) - wide(&a, 2)).abs() < 1e-3);
        // The line with it is as far down as it asks for, the ones after it are not.
        s.parts = vec![part(2..3, 2.0 * plain.size)];
        let y: Vec<f64> = layout("a\nb\nc", &s)
            .lines
            .iter()
            .map(|l| l.baseline)
            .collect();
        assert!((y[1] - 2.0 * auto_leading(plain.size)).abs() < 1e-9);
        assert!((y[2] - y[1] - auto_leading(plain.size)).abs() < 1e-9);
        s.leading = 50.0;
        let y: Vec<f64> = layout("a\nb\nc", &s)
            .lines
            .iter()
            .map(|l| l.baseline)
            .collect();
        assert_eq!(y, [0.0, 50.0, 100.0]);
        // In a box the first line hangs lower, and wide letters break it sooner.
        let boxed = |parts| Style {
            frame: Some([0.0, 0.0, 400.0, 0.0]),
            parts,
            ..plain.clone()
        };
        let (a, b) = (
            layout("oooo oo", &boxed(Vec::new())),
            layout("oooo oo", &boxed(vec![part(0..4, 1.6 * plain.size)])),
        );
        assert_eq!([a.lines.len(), b.lines.len()], [1, 2]);
        assert!((b.lines[0].baseline / a.lines[0].baseline - 1.6).abs() < 1e-6);
    }

    /// "fi" is one picture in the shipped font. Half of it can have a look of its own.
    #[test]
    fn a_ligature_is_taken_apart_where_the_look_changes() {
        let s = Style::default();
        let ligature = "ffi fi";
        let whole = layout(ligature, &s).glyphs.len();
        assert!(whole < 6, "the font joins them: {whole}");
        let mut parted = s.clone();
        parted.parts = vec![part(5..6, s.size)];
        let glyphs = layout(ligature, &parted).glyphs;
        assert_eq!(glyphs.len(), whole + 1, "only the one that is cut");
        assert_eq!(glyphs.last().map(|g| g.part), Some(1));
    }

    #[test]
    fn every_value_of_a_part_tells_styles_apart() {
        let s = Style {
            parts: vec![part(0..1, 10.0)],
            ..Style::default()
        };
        let changes: [fn(&mut Part); 11] = [
            |p| p.text = 0..2,
            |p| p.font.push('x'),
            |p| p.size += 1.0,
            |p| p.tracking += 1.0,
            |p| p.baseline_shift += 1.0,
            |p| p.stretch[0] += 1.0,
            |p| p.stretch[1] += 1.0,
            |p| p.look.case = Case::Small,
            |p| p.look.place = Place::Above,
            |p| p.look.features = "ss01".into(),
            |p| p.look.axes = vec![(*b"wght", 0.0)],
        ];
        assert_ne!(s.key(), Style::default().key());
        for change in changes {
            let mut other = s.clone();
            change(&mut other.parts[0]);
            assert_ne!(other.key(), s.key());
        }
    }
}
