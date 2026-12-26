// SPDX-License-Identifier: GPL-3.0-only
//! What some letters of a text have for themselves: another font, size or colour.
//!
//! A text layer has properties for all of its letters, with keyframes and expressions. A part of
//! the text can have values of its own under the same names; they hold still and stand in for
//! those of the layer. They are kept next to the text, so that writing in it and moving them
//! along is one change.

use crate::layer::{axis_tag, props, text_default};
use crate::value::{Value, ValueKind};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::ops::Range;

/// The properties of a text that a letter can have for itself, next to the axes of its font. The
/// others belong to a line, a paragraph or the whole text.
pub const NAMES: [&str; 12] = [
    props::FONT,
    props::FONT_SIZE,
    props::FILL_COLOR,
    props::TRACKING,
    props::BASELINE_SHIFT,
    props::CHAR_WIDTH,
    props::CHAR_HEIGHT,
    props::STROKE_COLOR,
    props::STROKE_WIDTH,
    props::LETTER_CASE,
    props::LETTER_POSITION,
    props::FONT_FEATURES,
];

/// If a letter can have the property for itself.
pub fn can_have(name: &str) -> bool {
    NAMES.contains(&name) || axis_tag(name).is_some()
}

/// Values by the names that [`can_have`] knows.
pub type Own = BTreeMap<String, Value>;

/// Letters next to each other that have the same values of their own.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Span {
    /// The bytes of the text, `from` to before `to`.
    pub from: usize,
    pub to: usize,
    pub own: Own,
}

/// The parts of a text with values of their own, in the order of the text. Letters in between
/// have those of the layer.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Letters(Vec<Span>);

impl Letters {
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn spans(&self) -> &[Span] {
        &self.0
    }

    /// What the letter at this byte has for itself.
    pub fn at(&self, byte: usize) -> Option<&Own> {
        let i = self.0.partition_point(|s| s.to <= byte);
        self.0.get(i).filter(|s| s.from <= byte).map(|s| &s.own)
    }

    /// What is written next at this byte has the values of the letter before it, or, at the
    /// start of the text, of the first one.
    pub fn before(&self, byte: usize) -> Option<&Own> {
        self.at(byte.saturating_sub(1))
    }

    /// Add letters at the end.
    fn push(&mut self, range: Range<usize>, own: Own) {
        if range.is_empty() || own.is_empty() {
            return;
        }
        match self.0.last_mut() {
            Some(last) if last.to == range.start && last.own == own => last.to = range.end,
            _ => self.0.push(Span {
                from: range.start,
                to: range.end,
                own,
            }),
        }
    }

    /// The text in pieces that look alike, all of it up to `len` bytes.
    pub fn pieces(&self, len: usize) -> Vec<(Range<usize>, Option<&Own>)> {
        let mut out = Vec::with_capacity(2 * self.0.len() + 1);
        let mut at = 0;
        for s in &self.0 {
            if s.from > at {
                out.push((at..s.from, None));
            }
            out.push((s.from..s.to, Some(&s.own)));
            at = s.to;
        }
        if at < len || out.is_empty() {
            out.push((at..len, None));
        }
        out
    }

    /// Give the letters of `range` a value of their own, or with `None` the layer's again.
    pub fn set(&mut self, range: Range<usize>, name: &str, value: Option<&Value>) {
        if range.is_empty() {
            return;
        }
        let ends = self.0.iter().flat_map(|s| [s.from, s.to]);
        let mut cuts: Vec<usize> = ends.chain([range.start, range.end]).collect();
        cuts.sort_unstable();
        cuts.dedup();
        let mut out = Letters::default();
        for cut in cuts.windows(2) {
            let mut own = self.at(cut[0]).cloned().unwrap_or_default();
            if range.contains(&cut[0]) {
                match value {
                    Some(v) => own.insert(name.to_owned(), v.clone()),
                    None => own.remove(name),
                };
            }
            out.push(cut[0]..cut[1], own);
        }
        *self = out;
    }

    /// The bytes of `range` were replaced by `long` others. These look like the first letter
    /// that was replaced; if there was none, like the one before them.
    pub fn replace(&mut self, range: Range<usize>, long: usize) {
        let own = match range.is_empty() {
            true => self.before(range.start),
            false => self.at(range.start),
        };
        let own = own.cloned().unwrap_or_default();
        let mut out = Letters::default();
        for s in &self.0 {
            out.push(s.from..s.to.min(range.start), s.own.clone());
        }
        out.push(range.start..range.start + long, own);
        for s in &self.0 {
            let from = s.from.max(range.end);
            if from < s.to {
                let moved = |at: usize| at - range.end + range.start + long;
                out.push(moved(from)..moved(s.to), s.own.clone());
            }
        }
        *self = out;
    }

    /// `old` became `new` in one go. The values stay with their letters.
    pub fn follow(&self, old: &str, new: &str) -> Letters {
        let mut out = self.clone();
        let (range, long) = written(old, new);
        out.replace(range, long);
        out
    }

    /// Pieces of the text were put together again, with one byte between them.
    pub fn joined(&self, pieces: &[Range<usize>]) -> Letters {
        let mut out = Letters::default();
        let mut at = 0;
        for r in pieces {
            for s in &self.0 {
                let (from, to) = (s.from.max(r.start), s.to.min(r.end));
                if from < to {
                    out.push(at + from - r.start..at + to - r.start, s.own.clone());
                }
            }
            at += r.len() + 1;
        }
        out
    }

    /// Whether they belong to `text`: in its order, on whole letters, with values that letters
    /// can have. What is wrong otherwise.
    pub fn check(&self, text: &str) -> Result<(), &'static str> {
        let mut at = 0;
        for s in &self.0 {
            if s.from < at || s.to <= s.from {
                return Err("letters of a text are out of order");
            }
            if !text.is_char_boundary(s.from) || !text.is_char_boundary(s.to) {
                return Err("letters of a text are not in it");
            }
            at = s.to;
            if s.own.is_empty() {
                return Err("letters of a text have no values");
            }
            for (name, v) in &s.own {
                if !can_have(name) || kind(name) != Some(v.kind()) || !v.is_valid() {
                    return Err("letters of a text have a value they cannot have");
                }
            }
        }
        Ok(())
    }
}

/// The kind of value a property of a letter has.
fn kind(name: &str) -> Option<ValueKind> {
    match name {
        props::FONT => Some(ValueKind::Text),
        _ if axis_tag(name).is_some() => Some(ValueKind::Scalar),
        _ => text_default(name).map(|v| v.kind()),
    }
}

/// What was written between two versions of a text: the bytes of the old one that were
/// replaced, and how many there are instead. Whole letters, and as few as possible.
pub fn written(old: &str, new: &str) -> (Range<usize>, usize) {
    let pairs = old.char_indices().zip(new.chars());
    let start = pairs
        .take_while(|((_, a), b)| a == b)
        .last()
        .map_or(0, |((i, a), _)| i + a.len_utf8());
    let (a, b) = (&old[start..], &new[start..]);
    let same = a.chars().rev().zip(b.chars().rev());
    let end: usize = same
        .take_while(|(a, b)| a == b)
        .map(|(a, _)| a.len_utf8())
        .sum();
    (start..old.len() - end, b.len() - end)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn size(v: f64) -> Value {
        Value::Scalar(v)
    }

    /// The size every byte has for itself; 0 for none.
    fn sizes(l: &Letters, len: usize) -> Vec<f64> {
        let of = |own: &Own| match own.get(props::FONT_SIZE) {
            Some(Value::Scalar(v)) => *v,
            _ => 0.0,
        };
        (0..len).map(|i| l.at(i).map_or(0.0, of)).collect()
    }

    fn sized(ranges: &[(Range<usize>, f64)]) -> Letters {
        let mut l = Letters::default();
        for (r, v) in ranges {
            l.set(r.clone(), props::FONT_SIZE, Some(&size(*v)));
        }
        l
    }

    #[test]
    fn a_value_goes_to_the_letters_it_is_for() {
        let mut l = sized(&[(2..5, 1.0), (4..7, 2.0)]);
        assert_eq!(sizes(&l, 8), [0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 2.0, 0.0]);
        l.set(3..5, props::FONT, Some(&Value::Text("Mono".into())));
        assert_eq!(l.spans().len(), 4);
        assert_eq!(sizes(&l, 8), [0.0, 0.0, 1.0, 1.0, 2.0, 2.0, 2.0, 0.0]);
        // Taken back, and what is alike is one part again.
        l.set(0..8, props::FONT, None);
        assert_eq!(l, sized(&[(2..4, 1.0), (4..7, 2.0)]));
        l.set(0..8, props::FONT_SIZE, None);
        assert!(l.is_empty());
        l.set(3..3, props::FONT_SIZE, Some(&size(1.0)));
        assert!(l.is_empty(), "no letters, no values");
    }

    #[test]
    fn the_pieces_are_the_whole_text() {
        let l = sized(&[(2..4, 1.0), (4..6, 2.0)]);
        let ranges = |len| l.pieces(len).into_iter().map(|(r, _)| r);
        assert_eq!(ranges(9).collect::<Vec<_>>(), [0..2, 2..4, 4..6, 6..9]);
        assert_eq!(ranges(6).collect::<Vec<_>>(), [0..2, 2..4, 4..6]);
        assert_eq!(Letters::default().pieces(0), [(0..0, None)]);
    }

    #[test]
    fn values_move_with_the_letters_when_there_is_written() {
        let l = sized(&[(2..5, 1.0)]);
        let after = |r: Range<usize>, long, len| {
            let mut l = l.clone();
            l.replace(r, long);
            sizes(&l, len)
        };
        // Before them, after them (it goes on like the last one), and inside.
        assert_eq!(after(0..0, 1, 6), [0.0, 0.0, 0.0, 1.0, 1.0, 1.0]);
        assert_eq!(after(2..2, 1, 6), [0.0, 0.0, 0.0, 1.0, 1.0, 1.0]);
        assert_eq!(after(5..5, 1, 7), [0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 0.0]);
        assert_eq!(after(3..4, 3, 7), [0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 1.0]);
        // Written over: like the first letter that was there.
        assert_eq!(after(1..4, 1, 4), [0.0, 0.0, 1.0, 0.0]);
        assert_eq!(after(4..7, 2, 6), [0.0, 0.0, 1.0, 1.0, 1.0, 1.0]);
        // Taken out.
        assert_eq!(after(0..3, 0, 3), [1.0, 1.0, 0.0]);
        assert_eq!(after(0..9, 0, 2), [0.0, 0.0]);
        // At the start of a text it looks like the first letter.
        let mut first = sized(&[(0..2, 3.0)]);
        first.replace(0..0, 2);
        assert_eq!(first, sized(&[(0..4, 3.0)]));
    }

    #[test]
    fn values_come_along_when_lines_are_put_together() {
        // "ab cd ef" becomes "ab", "cd" and "ef".
        let l = sized(&[(1..4, 1.0), (7..8, 2.0)]);
        let lines = l.joined(&[0..2, 3..5, 6..8]);
        assert_eq!(sizes(&lines, 8), [0.0, 1.0, 0.0, 1.0, 0.0, 0.0, 0.0, 2.0]);
        assert_eq!(lines.check("ab\ncd\nef"), Ok(()));
        let more = l.follow("ab cd ef", "ab cXd ef");
        assert_eq!(
            sizes(&more, 9),
            [0.0, 1.0, 1.0, 1.0, 1.0, 0.0, 0.0, 0.0, 2.0]
        );
    }

    #[test]
    fn what_was_written_is_found() {
        for (old, new, want) in [
            ("abc", "abc", (3..3, 0)),
            ("abc", "abXc", (2..2, 1)),
            ("abc", "ac", (1..2, 0)),
            ("aaa", "aa", (2..3, 0)),
            ("", "ab", (0..0, 2)),
            ("ab", "", (0..2, 0)),
            // Two letters that begin with the same byte.
            ("жы", "жь", (2..4, 2)),
            ("abab", "ab", (2..4, 0)),
        ] {
            assert_eq!(written(old, new), want, "{old} {new}");
            let (r, long) = written(old, new);
            let put = &new[r.start..r.start + long];
            assert_eq!([&old[..r.start], put, &old[r.end..]].concat(), new);
        }
    }

    #[test]
    fn values_that_do_not_belong_are_refused() {
        let text = "aж b";
        let one = |from, to, name: &str, v| {
            let own = Own::from([(name.to_owned(), v)]);
            Letters(vec![Span { from, to, own }])
        };
        let ok = one(1, 3, props::FONT_SIZE, size(20.0));
        assert_eq!(ok.check(text), Ok(()));
        assert_eq!(one(0, 1, "axis_GRAD", size(-5.0)).check(text), Ok(()));
        for bad in [
            one(1, 2, props::FONT_SIZE, size(20.0)),
            one(1, 1, props::FONT_SIZE, size(20.0)),
            one(3, 9, props::FONT_SIZE, size(20.0)),
            one(0, 1, props::FONT_SIZE, size(f64::NAN)),
            one(0, 1, props::FONT_SIZE, Value::Text("20".into())),
            one(0, 1, props::LEADING, size(20.0)),
            one(0, 1, "colour", size(20.0)),
            one(0, 1, "axis_wg", size(20.0)),
            one(0, 1, "axis_wghtt", size(20.0)),
            one(0, 1, "axis_wght", Value::Enum(1)),
            Letters(vec![Span {
                from: 0,
                to: 1,
                own: Own::new(),
            }]),
            Letters([ok.0.clone(), ok.0.clone()].concat()),
        ] {
            assert!(bad.check(text).is_err(), "{bad:?}");
        }
        for name in NAMES {
            assert!(kind(name).is_some(), "{name}");
        }
    }
}
