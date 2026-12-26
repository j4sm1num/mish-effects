// SPDX-License-Identifier: GPL-3.0-only
//! Where a cursor is among the letters of a laid out text, and where it goes.
//!
//! A cursor is a byte of the text, in front of a letter or at the end. A letter is what is taken
//! for one: with its marks, or an emoji of several characters.

use crate::{Laid, Line, Spot};
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

/// A cursor in the space of the layer: a line down from `top` to `bottom`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Caret {
    pub x: f64,
    pub top: f64,
    pub bottom: f64,
    /// Index in [`Laid::lines`].
    pub line: usize,
}

/// How far a cursor goes with one key.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Letter,
    /// To the end of a word going on, to the start of one going back.
    Word,
}

impl Step {
    /// The place after `at` in the text.
    pub fn next(self, text: &str, at: usize) -> usize {
        let rest = &text[at..];
        let long = match self {
            Step::Letter => rest.graphemes(true).next().map(str::len),
            Step::Word => rest
                .unicode_word_indices()
                .next()
                .map(|(i, w)| i + w.len())
                .or(Some(rest.len())),
        };
        at + long.unwrap_or(0)
    }

    /// The place before `at` in the text.
    pub fn back(self, text: &str, at: usize) -> usize {
        let before = &text[..at];
        match self {
            Step::Letter => before
                .grapheme_indices(true)
                .next_back()
                .map_or(0, |(i, _)| i),
            Step::Word => before
                .unicode_word_indices()
                .next_back()
                .map_or(0, |(i, _)| i),
        }
    }
}

/// The word at a byte of the text, or what is between two of them.
pub(crate) fn word_at(text: &str, byte: usize) -> Range<usize> {
    let words = text.split_word_bound_indices();
    let mut last = 0..0;
    for (i, w) in words {
        last = i..i + w.len();
        if byte < last.end {
            break;
        }
    }
    last
}

/// The places of a cursor within a spot, by their bytes: its ends and between its letters.
fn stops(text: &str, s: &Spot) -> Vec<(usize, f64)> {
    let letters = &text[s.text.clone()];
    let mut at: Vec<usize> = letters.grapheme_indices(true).map(|(i, _)| i).collect();
    at.push(letters.len());
    let n = (at.len() - 1).max(1) as f64;
    let (from, to) = match s.rtl {
        false => (s.left, s.right),
        true => (s.right, s.left),
    };
    let x = |i: usize| from + (to - from) * i as f64 / n;
    let places = at.into_iter().enumerate();
    places.map(|(i, b)| (s.text.start + b, x(i))).collect()
}

impl Line {
    fn x(&self, text: &str, byte: usize) -> f64 {
        // In front of a letter; behind the last one, also if spaces after it are not shown.
        let there = self.spots.iter().find(|s| s.text.contains(&byte));
        if let Some(s) = there {
            let all = stops(text, s);
            let at = all.iter().rev().find(|(b, _)| *b <= byte);
            return at.map_or(s.left, |(_, x)| *x);
        }
        let behind = self.spots.iter().filter(|s| s.text.end <= byte);
        match behind.max_by_key(|s| s.text.end) {
            Some(s) if s.rtl => s.left,
            Some(s) => s.right,
            None => self.left,
        }
    }
}

impl Laid {
    /// The line that a byte of the text is on; None if the box has no room for it.
    fn line_of(&self, byte: usize) -> Option<usize> {
        let i = self
            .lines
            .partition_point(|l| l.text.start <= byte)
            .checked_sub(1)?;
        let past = i + 1 == self.lines.len() && byte > self.lines[i].text.end;
        (!past || self.left_out == 0).then_some(i)
    }

    /// The cursor in front of the letter at a byte of `text`, which is the one laid out.
    pub fn caret(&self, text: &str, byte: usize) -> Option<Caret> {
        let line = self.line_of(byte)?;
        let l = &self.lines[line];
        Some(Caret {
            x: l.x(text, byte),
            top: l.baseline - l.above,
            bottom: l.baseline + l.below,
            line,
        })
    }

    /// The place on a line whose cursor is nearest to `x`.
    pub fn on_line(&self, text: &str, line: usize, x: f64) -> usize {
        let Some(l) = self.lines.get(line) else {
            return text.len();
        };
        let mut all: Vec<_> = l.spots.iter().flat_map(|s| stops(text, s)).collect();
        all.sort_by(|a, b| (a.1 - x).abs().total_cmp(&(b.1 - x).abs()));
        // Where the direction of writing turns, the end of a letter is not where the cursor in
        // front of the next one is drawn: that is on its other side.
        let drawn = |p: &&(usize, f64)| (l.x(text, p.0) - p.1).abs() < 1e-6;
        let there = all.iter().find(drawn).or(all.first());
        there.map_or(l.text.start, |(b, _)| *b)
    }

    /// The first and the last place of a line, without spaces at its end that are not shown.
    pub fn ends(&self, line: usize) -> Range<usize> {
        let Some(l) = self.lines.get(line) else {
            return 0..0;
        };
        let end = l.spots.iter().map(|s| s.text.end).max();
        l.text.start..end.unwrap_or(l.text.start)
    }

    /// If the letters at a byte of the text are read from the right to the left.
    pub fn goes_left(&self, byte: usize) -> bool {
        let spots = || self.lines.iter().flat_map(|l| &l.spots);
        let at = spots().find(|s| s.text.contains(&byte));
        let at = at.or_else(|| spots().find(|s| s.text.end == byte));
        at.is_some_and(|s| s.rtl)
    }

    /// The place in the text that is nearest to a point of the layer.
    pub fn nearest(&self, text: &str, [x, y]: [f64; 2]) -> usize {
        let under = |l: &Line| y <= l.baseline + l.below;
        let last = self.lines.len().saturating_sub(1);
        let line = self.lines.iter().position(under).unwrap_or(last);
        self.on_line(text, line, x)
    }

    /// The word at a point of the layer.
    pub fn word(&self, text: &str, at: [f64; 2]) -> Range<usize> {
        word_at(text, self.nearest(text, at))
    }

    /// Boxes behind the letters of `range`: left, top, right and bottom.
    pub fn marked(&self, text: &str, range: Range<usize>) -> Vec<[f64; 4]> {
        let mut out: Vec<[f64; 4]> = Vec::new();
        for l in &self.lines {
            let (top, bottom) = (l.baseline - l.above, l.baseline + l.below);
            let first = out.len();
            for s in &l.spots {
                let all = stops(text, s);
                let mut inside = all
                    .iter()
                    .filter(|(b, _)| (range.start..=range.end).contains(b))
                    .map(|(_, x)| *x);
                let Some(a) = inside.next() else {
                    continue;
                };
                let b = inside.next_back().unwrap_or(a);
                let (a, b) = (a.min(b), a.max(b));
                if a == b {
                    continue;
                }
                match out[first..].last_mut() {
                    Some(last) if (last[2] - a).abs() < 1e-6 => last[2] = b,
                    _ => out.push([a, top, b, bottom]),
                }
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Part, Style, layout};

    fn style() -> Style {
        Style {
            size: 100.0,
            ..Style::default()
        }
    }

    #[test]
    fn a_cursor_goes_letter_by_letter_and_word_by_word() {
        // An accent of its own, a family of four in one emoji.
        let text = "ae\u{301}b, 👨‍👩‍👧‍👦 жы";
        let mut at = vec![0];
        while at.last() != Some(&text.len()) {
            at.push(Step::Letter.next(text, at[at.len() - 1]));
        }
        assert_eq!(at.len(), 9 + 1, "{at:?}");
        for pair in at.windows(2) {
            assert_eq!(Step::Letter.back(text, pair[1]), pair[0]);
        }
        assert_eq!(Step::Letter.next(text, text.len()), text.len());
        assert_eq!(Step::Letter.back(text, 0), 0);
        let text = "one, two  три";
        let on = [3, 8, 16, 16];
        let mut at = 0;
        for want in on {
            at = Step::Word.next(text, at);
            assert_eq!(at, want);
        }
        for want in [10, 5, 0, 0] {
            at = Step::Word.back(text, at);
            assert_eq!(at, want);
        }
        assert_eq!(word_at(text, 6), 5..8);
        assert_eq!(word_at(text, text.len()), 10..16);
        assert_eq!(word_at("", 0), 0..0);
    }

    #[test]
    fn a_cursor_is_found_again_where_it_is() {
        let boxed = Style {
            frame: Some([0.0, 0.0, 420.0, 0.0]),
            ..style()
        };
        let text = "Two words\n\nand שלום טוב, ещё";
        for style in [style(), boxed] {
            let laid = layout(text, &style);
            let mut at = 0;
            loop {
                let c = laid.caret(text, at).expect("on a line");
                assert!(c.top < c.bottom);
                let y = laid.lines[c.line].baseline;
                let back = laid.nearest(text, [c.x, y]);
                let again = laid.caret(text, back).expect("on a line");
                // Maybe another place in the text, but the same one for the eye.
                assert!((again.x - c.x).abs() < 1e-6, "{at} {back} {c:?} {again:?}");
                if at == text.len() {
                    break;
                }
                at = Step::Letter.next(text, at);
            }
        }
        // An empty line has a cursor, and so has an empty text.
        let laid = layout(text, &style());
        assert_eq!(laid.caret(text, 10).map(|c| (c.line, c.x)), Some((1, 0.0)));
        let c = layout("", &style()).caret("", 0).expect("a line");
        assert!(c.bottom - c.top > 100.0, "{c:?}");
    }

    #[test]
    fn hebrew_is_read_from_the_right() {
        let text = "שלום";
        let laid = layout(text, &style());
        let x = |byte| laid.caret(text, byte).expect("on the line").x;
        assert!(x(0) > x(2) && x(2) > x(8));
        assert!(laid.goes_left(0) && laid.goes_left(8));
        assert_eq!(laid.ends(0), 0..8);
        assert_eq!(laid.nearest(text, [laid.lines[0].right + 50.0, 0.0]), 0);
        assert_eq!(laid.nearest(text, [-50.0, 0.0]), 8);
    }

    #[test]
    fn what_is_marked_is_behind_its_letters() {
        let text = "ab cd\nef";
        let laid = layout(text, &style());
        let x = |byte| laid.caret(text, byte).expect("on a line").x;
        let one = laid.marked(text, 1..4);
        assert_eq!(one.len(), 1);
        assert!((one[0][0] - x(1)).abs() < 1e-9 && (one[0][2] - x(4)).abs() < 1e-9);
        let both = laid.marked(text, 3..8);
        assert_eq!(both.len(), 2);
        assert!(both[1][1] > one[0][1] && both[1][0] == 0.0);
        assert!(laid.marked(text, 2..2).is_empty());
        assert_eq!(laid.word(text, [x(4), -20.0]), 3..5);
        // Larger letters, a higher cursor.
        let large = Style {
            parts: vec![Part {
                text: 1..2,
                font: style().font,
                size: 300.0,
                tracking: 0.0,
                baseline_shift: 0.0,
                stretch: [1.0; 2],
                look: crate::Look::default(),
            }],
            ..style()
        };
        let tall = |s: &Style| {
            let c = layout(text, s).caret(text, 0).expect("on a line");
            c.bottom - c.top
        };
        assert!((tall(&large) / tall(&style()) - 3.0).abs() < 1e-9);
    }

    #[test]
    fn what_a_box_has_no_room_for_has_no_cursor() {
        let small = Style {
            frame: Some([0.0, 0.0, 2000.0, 140.0]),
            ..style()
        };
        let laid = layout("one\ntwo", &small);
        assert_eq!(laid.left_out, 1);
        assert!(laid.caret("one\ntwo", 3).is_some());
        assert!(laid.caret("one\ntwo", 5).is_none());
    }
}
