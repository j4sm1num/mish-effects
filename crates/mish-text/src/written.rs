// SPDX-License-Identifier: GPL-3.0-only
//! A paragraph the way its font is given it: with capitals in the place of small letters where
//! that is asked for. Which of its bytes stand for which of the text is remembered, since a
//! capital can have more of them, and "\u{df}" becomes two letters.

use crate::look::Case;
use std::borrow::Cow;
use std::collections::HashSet;
use std::ops::Range;
use std::sync::Arc;
use unicode_segmentation::UnicodeSegmentation;

/// How the letters of a part are written.
pub(crate) struct Way {
    pub case: Case,
    /// For small capitals.
    pub small: Option<Small>,
}

/// Where small letters go that become small capitals.
pub(crate) struct Small {
    /// The letters that the font has small capitals for, and the set they are in then.
    pub own: Arc<HashSet<char>>,
    pub font: usize,
    /// The set of capitals that are made smaller.
    pub made: usize,
}

pub(crate) struct Written<'a> {
    pub text: Cow<'a, str>,
    /// For each byte of `text`, and its end, the byte of the paragraph. Empty if they are the
    /// same. Within what one letter became it is the end of that letter.
    back: Vec<usize>,
    /// The sets that the letters are in, all of them, in the order of the text.
    pub runs: Vec<(Range<usize>, usize)>,
}

impl Written<'_> {
    /// The bytes of the paragraph that these stand for.
    pub fn back(&self, r: Range<usize>) -> Range<usize> {
        let at = |i: usize| self.back.get(i).copied().unwrap_or(i);
        match self.back.is_empty() {
            true => r,
            false => at(r.start)..at(r.end),
        }
    }
}

/// If the letter has a capital that fonts know it by.
fn is_small(c: char) -> bool {
    // Georgian has capitals for titles alone, and hardly a font has them.
    let georgian = matches!(c, '\u{10D0}'..='\u{10FF}');
    c.is_lowercase() && !georgian && !c.to_uppercase().eq([c])
}

/// Write a paragraph, whose `runs` say in which part its letters are. `ways` are those of the
/// parts.
pub(crate) fn write<'a>(
    body: &'a str,
    runs: Vec<(Range<usize>, usize)>,
    ways: &[Way],
) -> Written<'a> {
    if runs.iter().all(|(_, i)| ways[*i].case == Case::AsWritten) {
        return Written {
            text: Cow::Borrowed(body),
            back: Vec::new(),
            runs,
        };
    }
    let mut out = Written {
        text: Cow::Borrowed(""),
        back: Vec::with_capacity(body.len() + 1),
        runs: Vec::new(),
    };
    let mut text = String::with_capacity(body.len());
    for (range, part) in runs {
        // A letter keeps its marks: they are written the way it is.
        for (i, letter) in body[range.clone()].grapheme_indices(true) {
            let small = letter.chars().next().is_some_and(is_small);
            let way = &ways[part];
            let (set, capital) = match (way.case, &way.small) {
                (Case::Capitals, _) => (part, true),
                (Case::Small, Some(s)) if small => {
                    let own = letter.chars().next().is_some_and(|c| s.own.contains(&c));
                    if own { (s.font, false) } else { (s.made, true) }
                }
                _ => (part, false),
            };
            let from = text.len();
            for (j, c) in letter.char_indices() {
                let at = range.start + i + j;
                let first = text.len();
                if capital && is_small(c) {
                    text.extend(c.to_uppercase());
                } else {
                    text.push(c);
                }
                out.back.push(at);
                out.back.resize(text.len(), at + c.len_utf8());
                debug_assert!(text.len() > first);
            }
            match out.runs.last_mut() {
                Some((r, s)) if *s == set => r.end = text.len(),
                _ => out.runs.push((from..text.len(), set)),
            }
        }
    }
    out.back.push(body.len());
    out.text = Cow::Owned(text);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn way(case: Case, own: &str) -> Way {
        Way {
            case,
            small: Some(Small {
                own: Arc::new(own.chars().collect()),
                font: 7,
                made: 8,
            }),
        }
    }

    #[test]
    fn capitals_know_their_letters() {
        let ways = [way(Case::Capitals, "")];
        let text = "aß é";
        let all = std::iter::once((0..text.len(), 0)).collect();
        let w = write(text, all, &ways);
        assert_eq!(w.text, "ASS É");
        assert_eq!(w.runs, [(0..6, 0)]);
        // The first S is the whole letter, the second nothing more.
        assert_eq!(w.back(1..2), 1..3);
        assert_eq!(w.back(2..3), 3..3);
        assert_eq!(w.back(3..6), 3..6);
        let plain = write(text, vec![(0..text.len(), 0)], &[way(Case::AsWritten, "")]);
        assert_eq!(plain.text, text);
        assert_eq!(plain.back(1..3), 1..3);
    }

    #[test]
    fn small_capitals_come_from_the_font_where_it_has_them() {
        let ways = [way(Case::AsWritten, ""), way(Case::Small, "ab")];
        // The last letter is an e with a mark after it.
        let text = "ab Abc 1e\u{301}";
        let w = write(text, vec![(0..3, 0), (3..text.len(), 1)], &ways);
        assert_eq!(w.text, "ab AbC 1E\u{301}");
        let want = [
            (0..3, 0),
            (3..4, 1),
            (4..5, 7),
            (5..6, 8),
            (6..8, 1),
            (8..11, 8),
        ];
        assert_eq!(w.runs, want);
        assert!(!is_small('\u{10D0}') && !is_small('A') && !is_small('1') && is_small('я'));
    }
}
