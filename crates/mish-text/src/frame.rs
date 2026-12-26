// SPDX-License-Identifier: GPL-3.0-only
//! Putting a text into a box and taking it out, with every letter staying where it is.

use crate::{Justify, Style, layout};
use std::ops::Range;

/// A box for a text that has none: it is wide enough for the longest line, as high as the
/// text, and the letters stay in their places.
pub fn frame_around(text: &str, style: &Style) -> [f64; 4] {
    // Worked out for level lines.
    let bare = Style {
        frame: None,
        vertical: false,
        ..style.clone()
    };
    let longest = layout(text, &bare)
        .lines
        .iter()
        .map(|l| l.right - l.left)
        .fold(0.0, f64::max);
    // With a little room, so that no rounding breaks the longest line.
    let width = (longest + style.indent.iter().sum::<f64>()).max(0.0).ceil() + 1.0;
    let x = match style.justify.alone() {
        Justify::Center => -width / 2.0,
        Justify::Right => -width,
        _ => 0.0,
    };
    let framed = Style {
        frame: Some([x, 0.0, width, 0.0]),
        ..bare
    };
    let laid = layout(text, &framed);
    let first = laid.lines.first().map_or(0.0, |l| l.baseline);
    if style.vertical {
        // The same box standing: what was below is to the left.
        let high = laid.frame.map_or(0.0, |f| f[3]).ceil();
        return [first - high, x, high, width];
    }
    [x, -first, width, 0.0]
}

/// A text that was taken out of its box.
#[derive(Clone, Debug, PartialEq)]
pub struct Unframed {
    pub text: String,
    /// Where the origin of the text has to be for the letters to stay where they were.
    pub origin: [f64; 2],
    /// The bytes that its lines were in the text before.
    pub lines: Vec<Range<usize>>,
}

/// A text without its box: every line it was broken into is one of its own, also those the box
/// had no room for.
pub fn unframed(text: &str, style: &Style) -> Unframed {
    let down = style.vertical;
    let Some([x, y, width, _]) = style.level_frame() else {
        return Unframed {
            text: text.to_owned(),
            origin: [0.0; 2],
            lines: std::iter::once(0..text.len()).collect(),
        };
    };
    let whole = Style {
        frame: Some([x, y, width, 0.0]),
        vertical: false,
        ..style.clone()
    };
    let lines = layout(text, &whole).lines;
    let shown = |r: &Range<usize>| r.start..r.start + text[r.clone()].trim_end().len();
    let parts: Vec<Range<usize>> = lines.iter().map(|l| shown(&l.text)).collect();
    let texts: Vec<&str> = parts.iter().map(|r| &text[r.clone()]).collect();
    let at = match style.justify.alone() {
        Justify::Center => x + width / 2.0,
        Justify::Right => x + width,
        _ => x,
    };
    let origin = [at, lines.first().map_or(0.0, |l| l.baseline)];
    Unframed {
        text: texts.join("\n"),
        origin: match style.seen_frame().filter(|_| down) {
            Some([x, y, w, _]) => [x + w - origin[1], y + origin[0]],
            None => origin,
        },
        lines: parts,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn places(text: &str, style: &Style, by: [f64; 2]) -> Vec<(u32, [f64; 2])> {
        let all = layout(text, style).glyphs.into_iter();
        // Spaces at the end of a line are not there without the box.
        all.map(|g| (g.glyph, [g.x + by[0], g.y + by[1]])).collect()
    }

    #[track_caller]
    fn assert_same(a: &[(u32, [f64; 2])], b: &[(u32, [f64; 2])]) {
        assert_eq!(a.len(), b.len());
        for ((g, p), (h, q)) in a.iter().zip(b) {
            assert_eq!(g, h);
            assert!((p[0] - q[0]).abs() < 1e-6, "{p:?} {q:?}");
            assert!((p[1] - q[1]).abs() < 1e-6, "{p:?} {q:?}");
        }
    }

    const TEXT: &str = "A title\nof three lines,\n\nand Привет";

    #[test]
    fn a_box_around_a_text_moves_nothing() {
        for justify in Justify::ALL {
            for indent in [[0.0; 3], [12.0, 7.5, 20.0], [0.0, 30.0, -9.0]] {
                let plain = Style {
                    justify,
                    indent,
                    tracking: 25.0,
                    space: [4.0, 6.0],
                    ..Style::default()
                };
                let frame = frame_around(TEXT, &plain);
                let framed = Style {
                    // The last lines are the only ones, except where all are stretched.
                    justify: justify.alone(),
                    frame: Some(frame),
                    ..plain.clone()
                };
                let laid = layout(TEXT, &framed);
                assert_eq!(laid.lines.len(), 4, "{justify:?}");
                assert_same(
                    &places(TEXT, &plain, [0.0; 2]),
                    &places(TEXT, &framed, [0.0; 2]),
                );
                // It is as high as the lines in it.
                let [_, y, _, h] = laid.frame.expect("a box");
                assert!(y < -40.0 && y + h > laid.lines[3].baseline);
            }
        }
        // Nothing to go around is no reason to fail.
        assert!(frame_around("", &Style::default())[2] > 0.0);
    }

    #[test]
    fn taking_the_box_away_keeps_the_lines() {
        let text = "The quick brown fox jumps over the lazy dog\nand runs away";
        for justify in [Justify::Left, Justify::Center, Justify::Right] {
            let framed = Style {
                size: 40.0,
                justify,
                frame: Some([30.0, 50.0, 300.0, 100.0]),
                ..Style::default()
            };
            let Unframed {
                text: lines,
                origin: at,
                lines: parts,
            } = unframed(text, &framed);
            // The same letters, line by line.
            let again: Vec<&str> = parts.iter().map(|r| &text[r.clone()]).collect();
            assert_eq!(again.join("\n"), lines);
            assert!(lines.lines().count() > 3, "{lines:?}");
            assert_eq!(lines.replace('\n', " "), text.replace('\n', " "));
            let plain = Style {
                frame: None,
                ..framed.clone()
            };
            let whole = Style {
                frame: Some([30.0, 50.0, 300.0, 0.0]),
                ..framed
            };
            assert_same(&places(text, &whole, [0.0; 2]), &places(&lines, &plain, at));
        }
        let plain = Style::default();
        let bare = unframed("a \nb", &plain);
        assert_eq!((&*bare.text, bare.origin), ("a \nb", [0.0; 2]));
    }
}
