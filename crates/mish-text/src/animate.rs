// SPDX-License-Identifier: GPL-3.0-only
//! Letters that are moved, turned, faded and painted one by one.
//!
//! The text is laid out as it is, and then every animator changes the letters by as much as it
//! selects them, one after another. Tracking moves the letters after it along their line, which
//! stays where its justification has it; lines are not broken anew.

use crate::on_path::stands;
use crate::outline::{Ink, Piece, pieces};
use crate::select::{Places, Selector, Unit, selected};
use crate::{Colored, Laid, Rails, Style, Track, layout};
use mish_vector::geometry::{Line, outline};
use mish_vector::kurbo::{Affine, BezPath, Vec2};
use mish_vector::scene::GroupTransform;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

/// How far above the line the middle of a sign of Chinese or Japanese is, in parts of its size:
/// its square reaches from 0.12 below to 0.88 above.
const MIDDLE: f64 = 0.38;

/// What is done to a letter that is wholly selected.
#[derive(Clone, Debug, PartialEq)]
pub struct Animator {
    pub selectors: Vec<Selector>,
    /// What turns and grows as one, around its middle on the line.
    pub around: Unit,
    pub anchor: [f64; 2],
    pub position: [f64; 2],
    /// In parts of its size.
    pub scale: [f64; 2],
    /// In degrees.
    pub rotation: f64,
    pub skew: f64,
    pub skew_axis: f64,
    /// 0 to 1.
    pub opacity: f64,
    pub fill: Option<[f64; 4]>,
    pub stroke: Option<[f64; 4]>,
    /// More of it than there is.
    pub stroke_width: f64,
    /// In thousandths of an em, after the letter.
    pub tracking: f64,
}

impl Default for Animator {
    fn default() -> Animator {
        Animator {
            selectors: Vec::new(),
            around: Unit::Letters,
            anchor: [0.0; 2],
            position: [0.0; 2],
            scale: [1.0; 2],
            rotation: 0.0,
            skew: 0.0,
            skew_axis: 0.0,
            opacity: 1.0,
            fill: None,
            stroke: None,
            stroke_width: 0.0,
            tracking: 0.0,
        }
    }
}

/// How a colour is changed: this much of what it was, and this added.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tint {
    pub keep: f64,
    pub add: [f64; 4],
}

impl Tint {
    const NONE: Tint = Tint {
        keep: 1.0,
        add: [0.0; 4],
    };

    fn towards(self, color: Option<[f64; 4]>, by: f64) -> Tint {
        let Some(color) = color else { return self };
        Tint {
            keep: self.keep * (1.0 - by),
            add: [0, 1, 2, 3].map(|i| self.add[i] * (1.0 - by) + color[i] * by),
        }
    }

    pub fn of(&self, color: [f64; 4]) -> [f64; 4] {
        [0, 1, 2, 3].map(|i| color[i] * self.keep + self.add[i])
    }
}

/// A letter after all animators.
#[derive(Clone, Debug)]
pub struct Moved {
    /// As in [`crate::Placed`].
    pub part: usize,
    /// Where the letter begins in the text. Several can be of the same.
    pub byte: usize,
    /// How wide the line along it is.
    pub width: f64,
    /// Its outline and the line along it. None for a letter with colours of its own.
    pub letter: Option<Arc<BezPath>>,
    pub line: Option<Arc<BezPath>>,
    pub colored: Option<Colored>,
    /// From those to the layer; for one in colours from where it stood.
    pub to_layer: Affine,
    pub opacity: f64,
    pub fill: Tint,
    pub stroke: Tint,
}

/// A text before its animators.
struct Still {
    laid: Laid,
    pieces: Vec<Piece>,
    places: Places,
}

/// Everything a text is laid out by, and the lines along it.
#[derive(Clone, PartialEq)]
struct Asked {
    text: String,
    font: String,
    numbers: Vec<u64>,
}

/// While its animators move, a text itself stays the same. The one used last is the last.
static KNOWN: Mutex<Vec<(Asked, Arc<Still>)>> = Mutex::new(Vec::new());
const KEEP: usize = 16;

fn still(text: &str, style: &Style, lines: &[Line], scale: f64) -> Arc<Still> {
    let (font, numbers) = style.key();
    let mut numbers: Vec<u64> = numbers.iter().map(|n| n.to_bits()).collect();
    for l in lines {
        numbers.extend([l.width, l.miter_limit, scale].map(f64::to_bits));
        numbers.push(l.join as u64);
    }
    let asked = Asked {
        text: text.to_owned(),
        font,
        numbers,
    };
    let known = || KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    {
        let mut all = known();
        if let Some(i) = all.iter().position(|(a, _)| *a == asked) {
            let hit = all.remove(i);
            let made = hit.1.clone();
            all.push(hit);
            return made;
        }
    }
    let laid = layout(text, style);
    let there = |i: usize| lines.get(i).filter(|l| l.width > 0.0);
    let lines: Vec<Option<&Line>> = (0..=style.parts.len()).map(there).collect();
    let made = Arc::new(Still {
        pieces: pieces(&laid, style, &lines, scale),
        places: Places::of(text, &laid),
        laid,
    });
    let mut all = known();
    all.push((asked, made.clone()));
    if all.len() > KEEP {
        all.remove(0);
    }
    made
}

/// The letters of a text with its animators, on its path if it has one: what an animator does
/// goes by the path then. `lines` are the lines along those of each part,
/// the letters that are in none first; one without a width can get it from an animator. `scale`
/// is how many pixels a unit of the layer will be drawn at.
pub fn animated(
    text: &str,
    style: &Style,
    lines: &[Line],
    scale: f64,
    animators: &[Animator],
    track: Option<&Track>,
) -> Vec<Moved> {
    let still = still(text, style, lines, scale);
    let rails = track.and_then(|t| Rails::new(t, &still.laid, style.justify));
    let rails = rails.or_else(|| Rails::down(style));
    let down = matches!(rails, Some(Rails::Down(_)));
    // The line each letter is on and its middle there, before any tracking.
    let own_middles = rails.is_some().then(|| middles(&still, Unit::Letters, &[]));
    let places = &still.places;
    let how: Vec<Vec<[f64; 2]>> = animators
        .iter()
        .map(|a| selected(&a.selectors, places))
        .collect();
    let along = tracked(&still, style, animators, &how);
    let middles: Vec<Vec<f64>> = animators
        .iter()
        .map(|a| middles(&still, a.around, &along))
        .collect();
    // Lines of the same letter that are as wide are worked out once.
    let mut wider: HashMap<(*const BezPath, u64), Arc<BezPath>> = HashMap::new();
    let mut out = Vec::with_capacity(still.pieces.len());
    for p in &still.pieces {
        let i = places.letter(p.byte);
        let on = still.laid.lines.get(places.unit(i, Unit::Lines));
        let baseline = on.map_or(0.0, |l| l.baseline);
        let mut map = Affine::IDENTITY;
        if down
            && let Some(x) = own_middles.as_ref().and_then(|own| own.get(i))
            && text[p.byte..].chars().next().is_some_and(stands)
        {
            // It is turned back around the middle of its square, before anything else.
            let part = style.parts.iter().find(|q| q.text.contains(&p.byte));
            let size = part.map_or(style.size * style.stretch[1], |q| q.size * q.stretch[1]);
            let middle = Vec2::new(*x, baseline - MIDDLE * size);
            map = Affine::translate(middle)
                * Affine::new([0.0, -1.0, 1.0, 0.0, 0.0, 0.0])
                * Affine::translate(-middle);
        }
        map = Affine::translate((along.get(i).copied().unwrap_or(0.0), 0.0)) * map;
        let (mut opacity, mut fill, mut stroke) = (1.0, Tint::NONE, Tint::NONE);
        let own = lines.get(p.part).copied().unwrap_or_default();
        let mut width = own.width.max(0.0);
        for ((a, how), middles) in animators.iter().zip(&how).zip(&middles) {
            let [x, y] = how.get(i).copied().unwrap_or_default();
            if x == 0.0 && y == 0.0 {
                continue;
            }
            let pivot = [middles.get(i).copied().unwrap_or(0.0), baseline];
            let part = |v: [f64; 2]| [pivot[0] + v[0] * x, pivot[1] + v[1] * y];
            let turn = GroupTransform {
                anchor: part(a.anchor),
                position: part(a.position),
                scale: [
                    100.0 * (1.0 + (a.scale[0] - 1.0) * x),
                    100.0 * (1.0 + (a.scale[1] - 1.0) * y),
                ],
                rotation: a.rotation * x,
                skew: a.skew * x,
                skew_axis: a.skew_axis,
            };
            map = turn.affine() * map;
            opacity *= (1.0 + (a.opacity - 1.0) * x).clamp(0.0, 1.0);
            // Colours are not turned into their opposites.
            fill = fill.towards(a.fill, x.abs());
            stroke = stroke.towards(a.stroke, x.abs());
            width += a.stroke_width * x;
        }
        if let (Some(rails), Some(own)) = (&rails, &own_middles) {
            let further = along.get(i).copied().unwrap_or(0.0);
            let x = own.get(i).copied().unwrap_or(0.0);
            // Where the letter would stand without tracking, moved along the path by it.
            let line = places.unit(i, Unit::Lines);
            map = rails.place_further(line, x, further) * map;
        }
        let mut one = Moved {
            part: p.part,
            byte: p.byte,
            width: width.max(0.0),
            letter: None,
            line: None,
            colored: None,
            to_layer: map,
            opacity,
            fill,
            stroke,
        };
        match &p.ink {
            Ink::Path(letter, line) => {
                one.to_layer = map * Affine::translate((p.at[0], p.at[1]));
                one.line = if width == own.width.max(0.0) {
                    line.clone()
                } else if width > 0.0 {
                    let known = wider.entry((Arc::as_ptr(letter), width.to_bits()));
                    let line = Line { width, ..own };
                    let made = known.or_insert_with(|| Arc::new(outline(letter, &line, scale)));
                    Some(made.clone())
                } else {
                    None
                };
                one.letter = Some(letter.clone());
            }
            Ink::Colored(c) => one.colored = Some(c.clone()),
        }
        out.push(one);
    }
    out
}

/// How far each letter is moved along its line by the tracking of the animators.
fn tracked(
    still: &Still,
    style: &Style,
    animators: &[Animator],
    how: &[Vec<[f64; 2]>],
) -> Vec<f64> {
    let mut out = vec![0.0; still.places.len()];
    let with: Vec<_> = animators
        .iter()
        .zip(how)
        .filter(|(a, _)| a.tracking != 0.0)
        .collect();
    if with.is_empty() {
        return out;
    }
    let em = |byte: usize| {
        let own = style.parts.iter().find(|p| p.text.contains(&byte));
        own.map_or(style.size * style.stretch[0], |p| p.size * p.stretch[0])
    };
    for line in &still.laid.lines {
        let mut sum = 0.0;
        let mut last = 0.0;
        for s in &line.spots {
            let i = still.places.letter(s.text.start);
            out[i] = sum;
            let more = with.iter().map(|(a, how)| a.tracking * how[i][0]);
            last = more.sum::<f64>() / 1000.0 * em(s.text.start);
            sum += last;
        }
        // As with the tracking of the text, there is none after the last letter.
        let wider = sum - last;
        let back = match style.justify.alone() {
            crate::Justify::Center => wider / 2.0,
            crate::Justify::Right => wider,
            _ => 0.0,
        };
        for s in &line.spots {
            out[still.places.letter(s.text.start)] -= back;
        }
    }
    out
}

/// The middle of what each letter turns with, along the line.
fn middles(still: &Still, around: Unit, along: &[f64]) -> Vec<f64> {
    let mut ends: HashMap<(usize, usize), [f64; 2]> = HashMap::new();
    let mut own = vec![(0, 0); still.places.len()];
    for (n, line) in still.laid.lines.iter().enumerate() {
        for s in &line.spots {
            let i = still.places.letter(s.text.start);
            // A word that is broken turns in two parts, each on its line.
            let unit = match around {
                Unit::LettersWithoutSpaces => i,
                u => still.places.unit(i, u),
            };
            own[i] = (n, unit);
            let space = s.text.start != line.text.start
                && around == Unit::Words
                && still.places.unit(i, Unit::LettersWithoutSpaces)
                    == still
                        .places
                        .unit(i.saturating_sub(1), Unit::LettersWithoutSpaces);
            // The space after a word does not move its middle.
            if space && ends.contains_key(&(n, unit)) {
                continue;
            }
            let by = along.get(i).copied().unwrap_or(0.0);
            let (a, b) = (s.left + by, s.right + by);
            let e = ends.entry((n, unit)).or_insert([a, b]);
            *e = [e[0].min(a), e[1].max(b)];
        }
    }
    let middle = |o: &(usize, usize)| ends.get(o).map_or(0.0, |[a, b]| (a + b) / 2.0);
    own.iter().map(middle).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::select::{Join, Range, Source};
    use crate::{Justify, outlines};
    use mish_vector::kurbo::{Rect, Shape as _};

    fn style() -> Style {
        Style {
            size: 100.0,
            ..Style::default()
        }
    }

    fn range(start: f64, end: f64) -> Selector {
        Selector {
            source: Source::Range(Range {
                start,
                end,
                ..Range::default()
            }),
            unit: Unit::Letters,
            join: Join::Add,
        }
    }

    fn boxes(text: &str, style: &Style, a: &[Animator]) -> Vec<Rect> {
        let all = animated(
            text,
            style,
            &[Line {
                width: 0.0,
                ..Line::default()
            }],
            1.0,
            a,
            None,
        );
        let seen = all.iter().filter_map(|m| {
            let path = m.to_layer * &**m.letter.as_ref()?;
            (!path.elements().is_empty()).then(|| path.bounding_box())
        });
        seen.collect()
    }

    #[track_caller]
    fn near(a: Rect, b: Rect) {
        let far = [a.x0 - b.x0, a.y0 - b.y0, a.x1 - b.x1, a.y1 - b.y1];
        assert!(far.iter().all(|d| d.abs() < 1e-6), "{a:?}, not {b:?}");
    }

    /// Without animators, and with one that does nothing, the letters are where they are drawn.
    #[test]
    fn nothing_moves_by_itself() {
        let text = "Two words\nand more";
        let whole = outlines(text, &style(), &[], 1.0)[0]
            .letters
            .clone()
            .expect("letters");
        for a in [vec![], vec![Animator::default()]] {
            let all = boxes(text, &style(), &a)
                .into_iter()
                .reduce(|a, b| a.union(b));
            near(all.expect("letters"), whole.bounds);
        }
    }

    #[test]
    fn selected_letters_move_by_as_much_as_they_are() {
        let still = boxes("AAAA", &style(), &[]);
        let a = Animator {
            selectors: vec![range(0.0, 0.375)],
            position: [10.0, -40.0],
            ..Animator::default()
        };
        let moved = boxes("AAAA", &style(), std::slice::from_ref(&a));
        for (i, by) in [1.0, 0.5, 0.0, 0.0].into_iter().enumerate() {
            let want = still[i] + mish_vector::kurbo::Vec2::new(10.0 * by, -40.0 * by);
            near(moved[i], want);
        }
        // One after another.
        let twice = boxes("AAAA", &style(), &[a.clone(), a]);
        near(
            twice[0],
            still[0] + mish_vector::kurbo::Vec2::new(20.0, -80.0),
        );
    }

    /// Letters grow from their middle on the line, a word from its own.
    #[test]
    fn what_grows_and_turns_does_so_around_its_middle() {
        let text = "HH HH";
        let still = boxes(text, &style(), &[]);
        let grown = |around| {
            let a = Animator {
                around,
                scale: [2.0; 2],
                ..Animator::default()
            };
            boxes(text, &style(), &[a])
        };
        let letters = grown(Unit::Letters);
        for (a, b) in letters.iter().zip(&still) {
            assert!(
                (a.center().x - b.center().x).abs() < 0.5,
                "a letter is about even"
            );
            assert!((a.height() - 2.0 * b.height()).abs() < 1e-6 && a.y1.abs() < 1e-6);
        }
        let words = grown(Unit::Words);
        for w in 0..2 {
            let of = |all: &[Rect]| all[2 * w].union(all[2 * w + 1]);
            let (a, b) = (of(&words), of(&still));
            assert!((a.center().x - b.center().x).abs() < 0.5);
            assert!((a.width() - 2.0 * b.width()).abs() < 1e-6);
        }
        let turned = Animator {
            around: Unit::Lines,
            rotation: 180.0,
            ..Animator::default()
        };
        let line = boxes(text, &style(), &[turned]);
        let of = |all: &[Rect]| {
            all.iter()
                .copied()
                .reduce(|a, b| a.union(b))
                .expect("letters")
        };
        assert!((of(&line).center().x - of(&still).center().x).abs() < 0.5);
        assert!((of(&line).y0 - 0.0).abs() < 1e-6, "below the line now");
    }

    #[test]
    fn tracking_moves_what_comes_after() {
        for (justify, back) in [
            (Justify::Left, 0.0),
            (Justify::Center, 0.5),
            (Justify::Right, 1.0),
        ] {
            let s = Style { justify, ..style() };
            let still = boxes("AAAA", &s, &[]);
            let a = Animator {
                selectors: vec![range(0.0, 0.5)],
                tracking: 300.0,
                ..Animator::default()
            };
            let wide = boxes("AAAA", &s, &[a]);
            for (i, by) in [0.0, 30.0, 60.0, 60.0].into_iter().enumerate() {
                let x = wide[i].x0 - still[i].x0;
                assert!(
                    (x - (by - 60.0 * back)).abs() < 1e-6,
                    "{justify:?} {i}: {x}"
                );
            }
        }
    }

    #[test]
    fn letters_fade_and_take_colours_and_lines() {
        let red = [1.0, 0.0, 0.0, 1.0];
        let a = Animator {
            selectors: vec![range(0.0, 0.75)],
            opacity: 0.2,
            fill: Some(red),
            stroke_width: 6.0,
            ..Animator::default()
        };
        let line = Line {
            width: 2.0,
            ..Line::default()
        };
        let all = animated("HH", &style(), &[line], 1.0, &[a], None);
        assert!((all[0].opacity - 0.2).abs() < 1e-9 && (all[1].opacity - 0.6).abs() < 1e-9);
        let white = [1.0; 4];
        assert_eq!(all[0].fill.of(white), red);
        assert_eq!(all[1].fill.of(white), [1.0, 0.5, 0.5, 1.0]);
        assert_eq!(all[0].stroke.of(white), white);
        let wide = |m: &Moved| {
            let own = m.letter.as_ref().expect("a letter").bounding_box();
            m.line.as_ref().expect("a line").bounding_box().width() - own.width()
        };
        assert!((wide(&all[0]) - 8.0).abs() < 1e-6 && (wide(&all[1]) - 5.0).abs() < 1e-6);
    }
}
