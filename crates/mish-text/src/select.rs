// SPDX-License-Identifier: GPL-3.0-only
//! How much of an animator each letter of a text gets.
//!
//! A selector looks at the text as a row of letters, words or lines, each as wide as the others,
//! and gives every one of them a number: 1 is all of the animator, 0 nothing of it, and below
//! that it is the other way round. Several selectors go together from the top.

use crate::Laid;
use mish_vector::ops::Wander;

/// What is counted as one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Unit {
    #[default]
    Letters,
    /// A space gets what the letter before it has.
    LettersWithoutSpaces,
    Words,
    Lines,
}

/// How a selector goes together with those above it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Join {
    #[default]
    Add,
    Subtract,
    Intersect,
    Min,
    Max,
    Difference,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Shape {
    #[default]
    Square,
    RampUp,
    RampDown,
    Triangle,
    Round,
    Smooth,
}

/// A selection from one place to another.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Range {
    /// In parts of the whole, or in units if `counted`.
    pub start: f64,
    pub end: f64,
    pub offset: f64,
    pub counted: bool,
    pub shape: Shape,
    /// How much a unit that a square selection cuts through is selected by its part, 0 to 1.
    /// At 0 it is in or out.
    pub smoothness: f64,
    /// How slowly the selection comes to 1 and to 0, or how fast below nothing: -1 to 1.
    pub ease: [f64; 2],
    /// The units come in an order drawn by lot.
    pub shuffled: Option<u64>,
    pub amount: f64,
}

impl Default for Range {
    fn default() -> Range {
        Range {
            start: 0.0,
            end: 1.0,
            offset: 0.0,
            counted: false,
            shape: Shape::Square,
            smoothness: 1.0,
            ease: [0.0; 2],
            shuffled: None,
            amount: 1.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Source {
    Range(Range),
    /// Every unit wanders between two amounts, along each of two directions by itself unless
    /// it is `locked`.
    Wiggle {
        wander: Wander,
        between: [f64; 2],
        locked: bool,
    },
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Selector {
    pub source: Source,
    pub unit: Unit,
    pub join: Join,
}

/// Which letter, word and line everything in a text belongs to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Places {
    /// The bytes where letters begin, in the order of the text, with the number of each among
    /// the letters without spaces, the words and the lines.
    letters: Vec<(usize, [usize; 3])>,
    /// How many of these there are.
    counts: [usize; 3],
}

impl Places {
    /// The places in a text that is laid out. Letters that are drawn as one count as one.
    pub fn of(text: &str, laid: &Laid) -> Places {
        let mut all: Vec<(usize, usize, bool)> = Vec::new();
        for (i, line) in laid.lines.iter().enumerate() {
            let spots = line.spots.iter();
            all.extend(spots.map(|s| {
                let space = text[s.text.clone()].chars().all(char::is_whitespace);
                (s.text.start, i, space)
            }));
        }
        all.sort_unstable();
        let (mut letters, mut words) = (0usize, 0usize);
        // A word begins with a letter after a space, or at the start of a paragraph.
        let mut apart = true;
        let mut before = 0;
        let each = all.into_iter().map(|(at, line, space)| {
            apart |= text[before..at].contains('\n');
            before = at;
            if !space {
                letters += 1;
                words += usize::from(std::mem::take(&mut apart));
            } else {
                apart = true;
            }
            // Spaces go with what is before them.
            (at, [letters.max(1) - 1, words.max(1) - 1, line])
        });
        let letters_: Vec<_> = each.collect();
        Places {
            counts: [letters, words, laid.lines.len()],
            letters: letters_,
        }
    }

    pub fn len(&self) -> usize {
        self.letters.len()
    }

    pub fn is_empty(&self) -> bool {
        self.letters.is_empty()
    }

    /// The number of the letter that a byte of the text is in.
    pub fn letter(&self, byte: usize) -> usize {
        let after = self.letters.partition_point(|(at, _)| *at <= byte);
        after.saturating_sub(1)
    }

    /// The number of the unit that a letter is in.
    pub fn unit(&self, letter: usize, unit: Unit) -> usize {
        let own = self.letters.get(letter).map_or([0; 3], |(_, own)| *own);
        match unit {
            Unit::Letters => letter,
            Unit::LettersWithoutSpaces => own[0],
            Unit::Words => own[1],
            Unit::Lines => own[2],
        }
    }

    pub fn count(&self, unit: Unit) -> usize {
        match unit {
            Unit::Letters => self.letters.len(),
            Unit::LettersWithoutSpaces => self.counts[0],
            Unit::Words => self.counts[1],
            Unit::Lines => self.counts[2],
        }
    }
}

/// How much each letter of a text is selected, in two directions, which differ only where a
/// selection wanders. Without selectors everything is.
pub fn selected(selectors: &[Selector], places: &Places) -> Vec<[f64; 2]> {
    let mut out: Option<Vec<[f64; 2]>> = None;
    for s in selectors {
        let units = amounts(&s.source, places.count(s.unit));
        let own = (0..places.len()).map(|i| {
            let unit = places.unit(i, s.unit);
            units.get(unit).copied().unwrap_or_default()
        });
        out = Some(match out {
            None if s.join == Join::Subtract => own.map(|v| v.map(|v| 1.0 - v)).collect(),
            None => own.collect(),
            Some(all) => {
                let both = all.into_iter().zip(own);
                both.map(|(a, b)| [0, 1].map(|i| join(s.join, a[i], b[i])))
                    .collect()
            }
        });
    }
    out.unwrap_or_else(|| vec![[1.0; 2]; places.len()])
}

fn join(how: Join, a: f64, b: f64) -> f64 {
    let v = match how {
        Join::Add => a + b,
        Join::Subtract => a - b,
        Join::Intersect => a * b,
        Join::Min => a.min(b),
        Join::Max => a.max(b),
        Join::Difference => (a - b).abs(),
    };
    v.clamp(-1.0, 1.0)
}

/// What each of `n` units in a row gets.
fn amounts(source: &Source, n: usize) -> Vec<[f64; 2]> {
    match source {
        Source::Range(r) => {
            let order = r.shuffled.map(|seed| drawn_by_lot(n, seed));
            let place = |i: usize| order.as_ref().map_or(i, |o| o[i]);
            (0..n).map(|i| [r.at(place(i), n); 2]).collect()
        }
        Source::Wiggle {
            wander,
            between: [low, high],
            locked,
        } => {
            let at = |channel, i| {
                let part = (wander.at(channel, i) + 1.0) / 2.0;
                (low + (high - low) * part).clamp(-1.0, 1.0)
            };
            let both = |i| {
                let x = at(0, i);
                [x, if *locked { x } else { at(1, i) }]
            };
            (0..n).map(both).collect()
        }
    }
}

impl Range {
    /// How much unit `i` of `n` is selected.
    fn at(&self, i: usize, n: usize) -> f64 {
        let whole = if self.counted { n as f64 } else { 1.0 };
        let place = |v: f64| {
            let v = (v + self.offset) / whole;
            if v.is_finite() { v } else { 0.0 }
        };
        let (a, b) = (place(self.start), place(self.end));
        let (from, to) = (a.min(b), a.max(b));
        let wide = 1.0 / n as f64;
        let middle = (i as f64 + 0.5) * wide;
        // How far along the range the middle of the unit is.
        let along = if to > from {
            ((middle - from) / (to - from)).clamp(0.0, 1.0)
        } else {
            f64::from(u8::from(middle > from))
        };
        let outwards = 2.0 * along - 1.0;
        let v = match self.shape {
            Shape::Square => {
                // The part of the unit, narrowed around its middle, that is within.
                let half = wide * self.smoothness.clamp(0.0, 1.0) / 2.0;
                if half <= 1e-9 * wide {
                    f64::from(u8::from(middle >= from && middle < to))
                } else {
                    let part = to.min(middle + half) - from.max(middle - half);
                    (part / (2.0 * half)).clamp(0.0, 1.0)
                }
            }
            Shape::RampUp => along,
            Shape::RampDown => 1.0 - along,
            Shape::Triangle => 1.0 - outwards.abs(),
            Shape::Round => (1.0 - outwards * outwards).max(0.0).sqrt(),
            Shape::Smooth => (1.0 + (std::f64::consts::PI * outwards).cos()) / 2.0,
        };
        eased(v, self.ease) * self.amount.clamp(-1.0, 1.0)
    }
}

/// A number from 0 to 1 that takes its time near 1 by `high` and near 0 by `low`; below nothing
/// it hurries there.
fn eased(v: f64, [high, low]: [f64; 2]) -> f64 {
    if (high == 0.0 && low == 0.0) || v <= 0.0 || v >= 1.0 {
        return v;
    }
    let (high, low) = (high.clamp(-1.0, 1.0), low.clamp(-1.0, 1.0));
    let first = [low.max(0.0), (-low).max(0.0)];
    let second = [1.0 - high.max(0.0), 1.0 - (-high).max(0.0)];
    let at = |t: f64, i: usize| {
        let u = 1.0 - t;
        3.0 * u * u * t * first[i] + 3.0 * u * t * t * second[i] + t * t * t
    };
    // Along the curve x only grows.
    let (mut from, mut to) = (0.0, 1.0);
    for _ in 0..40 {
        let t = (from + to) / 2.0;
        if at(t, 0) < v { from = t } else { to = t }
    }
    at((from + to) / 2.0, 1)
}

/// The numbers below `n` in an order that depends on nothing but the seed.
fn drawn_by_lot(n: usize, seed: u64) -> Vec<usize> {
    let mut out: Vec<usize> = (0..n).collect();
    let mut state = seed ^ 0x6d69_7368;
    for i in (1..n).rev() {
        state = state.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = state;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        out.swap(i, ((z ^ (z >> 31)) % (i as u64 + 1)) as usize);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Style, layout};

    fn places(text: &str) -> Places {
        Places::of(text, &layout(text, &Style::default()))
    }

    fn range(r: Range) -> Selector {
        Selector {
            source: Source::Range(r),
            unit: Unit::Letters,
            join: Join::Add,
        }
    }

    #[track_caller]
    fn assert_row(selectors: &[Selector], text: &str, want: &[f64]) {
        let got: Vec<f64> = selected(selectors, &places(text))
            .iter()
            .map(|v| v[0])
            .collect();
        let far = got
            .iter()
            .zip(want)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f64::max);
        assert!(
            got.len() == want.len() && far < 1e-6,
            "{got:?}, not {want:?}"
        );
    }

    #[test]
    fn letters_words_and_lines_are_counted() {
        let text = "One two\nthree  Ж";
        let p = places(text);
        let of = |unit| -> Vec<usize> { (0..p.len()).map(|i| p.unit(i, unit)).collect() };
        assert_eq!(p.len(), 7 + 8);
        assert_eq!(
            of(Unit::Words),
            [0, 0, 0, 0, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 3]
        );
        assert_eq!(
            of(Unit::Lines),
            [0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 1, 1, 1, 1]
        );
        let bare = [0, 1, 2, 2, 3, 4, 5, 6, 7, 8, 9, 10, 10, 10, 11];
        assert_eq!(of(Unit::LettersWithoutSpaces), bare);
        let counts = [
            Unit::Letters,
            Unit::LettersWithoutSpaces,
            Unit::Words,
            Unit::Lines,
        ];
        assert_eq!(counts.map(|u| p.count(u)), [15, 12, 4, 2]);
        assert_eq!(
            [0, 4, 8, text.len() - 2].map(|b| p.letter(b)),
            [0, 4, 7, 14]
        );
        // From right to left the first letter is the first that is read.
        let p = places("אב ab");
        assert_eq!((p.letter(0), p.letter(2), p.letter(5)), (0, 1, 3));
        assert_eq!(
            selected(&[range(Range::default())], &places("")),
            [[0.0; 2]; 0]
        );
    }

    #[test]
    fn a_range_goes_over_the_letters() {
        let part = |start: f64, end: f64| Range {
            start,
            end,
            ..Range::default()
        };
        assert_row(&[], "abcd", &[1.0; 4]);
        assert_row(&[range(part(0.0, 1.0))], "abcd", &[1.0; 4]);
        assert_row(&[range(part(0.25, 0.625))], "abcd", &[0.0, 1.0, 0.5, 0.0]);
        // The wrong way round is the same, and nothing is nothing.
        assert_row(&[range(part(0.625, 0.25))], "abcd", &[0.0, 1.0, 0.5, 0.0]);
        assert_row(&[range(part(0.5, 0.5))], "abcd", &[0.0; 4]);
        // A letter that is cut is in as far as its middle is, without smoothness.
        let hard = |end| Range {
            smoothness: 0.0,
            ..part(0.0, end)
        };
        assert_row(&[range(hard(0.36))], "abcd", &[1.0, 0.0, 0.0, 0.0]);
        assert_row(&[range(hard(0.39))], "abcd", &[1.0, 1.0, 0.0, 0.0]);
        let moved = Range {
            offset: 0.5,
            ..part(0.0, 0.25)
        };
        assert_row(&[range(moved)], "abcd", &[0.0, 0.0, 1.0, 0.0]);
        let counted = Range {
            counted: true,
            amount: -0.5,
            ..part(1.0, 2.5)
        };
        assert_row(&[range(counted)], "abcd", &[0.0, -0.5, -0.25, 0.0]);
        let words = Selector {
            unit: Unit::Words,
            ..range(part(0.0, 0.5))
        };
        assert_row(&[words], "ab cd", &[1.0, 1.0, 1.0, 0.0, 0.0]);
    }

    #[test]
    fn shapes_rise_and_fall_along_the_range() {
        let shaped = |shape| {
            range(Range {
                shape,
                ..Range::default()
            })
        };
        let e = |v: f64| (1.0 - v * v).sqrt();
        let c = |v: f64| (1.0 + (std::f64::consts::PI * v).cos()) / 2.0;
        for (shape, want) in [
            (Shape::RampUp, [0.125, 0.375, 0.625, 0.875]),
            (Shape::RampDown, [0.875, 0.625, 0.375, 0.125]),
            (Shape::Triangle, [0.25, 0.75, 0.75, 0.25]),
            (Shape::Round, [e(0.75), e(0.25), e(0.25), e(0.75)]),
            (Shape::Smooth, [c(0.75), c(0.25), c(0.25), c(0.75)]),
        ] {
            assert_row(&[shaped(shape)], "abcd", &want);
        }
        // Before and after a ramp it stays as it was there.
        let short = Range {
            start: 0.25,
            end: 0.75,
            shape: Shape::RampUp,
            ..Range::default()
        };
        assert_row(&[range(short)], "abcd", &[0.0, 0.25, 0.75, 1.0]);
    }

    #[test]
    fn easing_bends_what_is_between() {
        assert_eq!(eased(0.3, [0.0; 2]), 0.3);
        for ends in [[1.0, 1.0], [-1.0, 0.5], [0.3, -0.7]] {
            assert_eq!((eased(0.0, ends), eased(1.0, ends)), (0.0, 1.0));
            let all: Vec<f64> = (0..=50).map(|i| eased(f64::from(i) / 50.0, ends)).collect();
            assert!(all.windows(2).all(|w| w[0] <= w[1]), "{ends:?}: {all:?}");
        }
        // Slow at both ends is even around the middle.
        assert!((eased(0.5, [0.9, 0.9]) - 0.5).abs() < 1e-6);
        assert!(eased(0.2, [0.0, 1.0]) < 0.2 && eased(0.2, [0.0, -1.0]) > 0.2);
        assert!(eased(0.8, [1.0, 0.0]) > 0.8 && eased(0.8, [-1.0, 0.0]) < 0.8);
    }

    #[test]
    fn selectors_go_together() {
        let part = |start: f64, end: f64, join| Selector {
            join,
            ..range(Range {
                start,
                end,
                ..Range::default()
            })
        };
        let first = part(0.0, 0.5, Join::Add);
        let with = |join| [first, part(0.25, 0.75, join)];
        for (join, want) in [
            (Join::Add, [1.0, 1.0, 1.0, 0.0]),
            (Join::Subtract, [1.0, 0.0, -1.0, 0.0]),
            (Join::Intersect, [0.0, 1.0, 0.0, 0.0]),
            (Join::Min, [0.0, 1.0, 0.0, 0.0]),
            (Join::Max, [1.0, 1.0, 1.0, 0.0]),
            (Join::Difference, [1.0, 0.0, 1.0, 0.0]),
        ] {
            assert_row(&with(join), "abcd", &want);
        }
        // The first one is taken from the whole.
        assert_row(
            &[part(0.0, 0.5, Join::Subtract)],
            "abcd",
            &[0.0, 0.0, 1.0, 1.0],
        );
    }

    #[test]
    fn the_order_by_lot_has_everybody_once() {
        let shuffled = |seed, end| {
            range(Range {
                end,
                shuffled: Some(seed),
                ..Range::default()
            })
        };
        let text = "abcdefghij";
        let row = |seed, end| -> Vec<f64> {
            let all = selected(&[shuffled(seed, end)], &places(text));
            all.iter().map(|v| v[0]).collect()
        };
        let sum: f64 = row(3, 0.35).iter().sum();
        assert!((sum - 3.5).abs() < 1e-9);
        assert_eq!(row(3, 0.35), row(3, 0.35));
        assert_ne!(row(3, 0.35), row(4, 0.35));
        // Whoever is in stays in while the range grows.
        let (some, more) = (row(3, 0.3), row(3, 0.7));
        assert!(some.iter().zip(&more).all(|(a, b)| a <= b));
    }

    #[test]
    fn a_wiggle_stays_between_its_ends() {
        let at = |time: f64, locked| Selector {
            source: Source::Wiggle {
                wander: Wander {
                    seed: 5,
                    time,
                    space: 0.0,
                    correlation: 0.2,
                },
                between: [-0.25, 0.75],
                locked,
            },
            unit: Unit::Letters,
            join: Join::Intersect,
        };
        let p = places("abcdefgh");
        let mut seen = [1.0f64, -1.0];
        for i in 0..200 {
            for v in selected(&[at(f64::from(i) * 0.37, false)], &p) {
                assert!(v.iter().all(|v| (-0.25..=0.75).contains(v)), "{v:?}");
                seen = [seen[0].min(v[0]), seen[1].max(v[1])];
            }
        }
        assert!(seen[0] < -0.1 && seen[1] > 0.6, "{seen:?}");
        let locked = selected(&[at(1.3, true)], &p);
        assert!(locked.iter().all(|v| v[0] == v[1]));
        assert!(selected(&[at(1.3, false)], &p).iter().any(|v| v[0] != v[1]));
        // It goes by the range above it.
        let half = range(Range {
            end: 0.5,
            ..Range::default()
        });
        let both = selected(&[half, at(1.3, true)], &p);
        assert_eq!(both[..4], locked[..4]);
        assert!(both[4..].iter().all(|v| *v == [0.0; 2]));
    }
}
