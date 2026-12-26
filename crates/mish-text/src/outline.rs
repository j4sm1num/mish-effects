// SPDX-License-Identifier: GPL-3.0-only
//! The outlines of a text: its letters, and a line along them.
//!
//! A letter that occurs many times is taken from its font once, and the line around it is
//! worked out once. What was made last is kept: a text that only moves, or whose colour
//! changes, is asked for again with every frame.

use crate::{Colored, Face, Laid, Style, colored, layout};
use mish_vector::geometry::{Line, outline};
use mish_vector::kurbo::{Affine, BezPath, Rect, Shape as _};
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::raw::TableProvider;
use skrifa::{GlyphId, MetadataProvider};
use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::sync::{Arc, Mutex, PoisonError};

/// A path in the space of a layer, y down, to be filled with the non-zero rule.
#[derive(Clone, Debug, PartialEq)]
pub struct Outline {
    pub path: Arc<BezPath>,
    pub bounds: Rect,
}

impl Outline {
    /// None if there is nothing to fill.
    fn of(path: BezPath) -> Option<Outline> {
        let bounds = path.bounding_box();
        let there = !path.elements().is_empty() && bounds.is_finite();
        there.then(|| Outline {
            path: Arc::new(path),
            bounds,
        })
    }
}

/// What there is to see of the letters of a part.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Outlines {
    pub letters: Option<Outline>,
    /// The line along the edges of the letters, half of it on each side.
    pub line: Option<Outline>,
    /// Those that have colours of their own. They are not among the others.
    pub colored: Vec<Colored>,
}

impl Outlines {
    fn parts(&self) -> usize {
        let of = |o: &Option<Outline>| o.as_ref().map_or(0, |o| o.path.elements().len());
        let colored: usize = self.colored.iter().map(Colored::weight).sum();
        of(&self.letters) + of(&self.line) + colored
    }

    /// The box around the letters, without the line along them.
    pub fn bounds(&self) -> Option<Rect> {
        let letters = self.letters.iter().map(|o| o.bounds);
        let all = letters.chain(self.colored.iter().map(|c| c.bounds));
        all.reduce(|a, b| a.union(b))
    }
}

fn weight(all: &[Outlines]) -> usize {
    all.iter().map(Outlines::parts).sum()
}

/// How many texts are kept, and how many parts their paths have together.
const KEEP: usize = 64;
const KEEP_PARTS: usize = 1 << 20;

/// Everything the outlines of a text depend on. The fonts stay the same while the program runs.
#[derive(Clone, PartialEq)]
struct Asked {
    text: String,
    font: String,
    numbers: Vec<u64>,
}

/// The one that was used last is the last.
static KNOWN: Mutex<Vec<(Asked, Arc<Vec<Outlines>>)>> = Mutex::new(Vec::new());

/// The outlines of a text set in `style`: of the letters that are in no part of it first, then
/// of every part. `lines` are the lines along them in the same order, where there are any.
/// `scale` is how many pixels a unit of the layer will be drawn at, so that they are smooth there.
pub fn outlines(
    text: &str,
    style: &Style,
    lines: &[Option<Line>],
    scale: f64,
) -> Arc<Vec<Outlines>> {
    let line = |part: usize| {
        let l = lines.get(part).and_then(Option::as_ref);
        l.filter(|l| l.width > 0.0)
    };
    let lines: Vec<Option<&Line>> = (0..=style.parts.len()).map(line).collect();
    let (font, numbers) = style.key();
    let mut numbers: Vec<u64> = numbers.iter().map(|n| n.to_bits()).collect();
    for (part, l) in lines.iter().enumerate() {
        if let Some(l) = l {
            numbers.push(part as u64);
            numbers.extend([l.width, l.miter_limit, scale].map(f64::to_bits));
            numbers.push(l.join as u64);
        }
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
    let made = Arc::new(draw(&layout(text, style), style, &lines, scale));
    let mut all = known();
    all.push((asked, made.clone()));
    let mut parts: usize = all.iter().map(|(_, o)| weight(o)).sum();
    while all.len() > KEEP || (all.len() > 1 && parts > KEEP_PARTS) {
        parts -= weight(&all.remove(0).1);
    }
    made
}

/// Takes a letter from its font, with its origin at the origin.
struct Pen {
    path: BezPath,
    kx: f64,
    ky: f64,
    skew: f64,
}

impl Pen {
    fn at(&self, x: f32, y: f32) -> (f64, f64) {
        let (x, y) = (f64::from(x), f64::from(y));
        ((x + y * self.skew) * self.kx, -y * self.ky)
    }
}

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.path.move_to(self.at(x, y));
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.path.line_to(self.at(x, y));
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.path.quad_to(self.at(cx0, cy0), self.at(x, y));
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let (a, b, c) = (self.at(cx0, cy0), self.at(cx1, cy1), self.at(x, y));
        self.path.curve_to(a, b, c);
    }
    fn close(&mut self) {
        self.path.close_path();
    }
}

/// The outline of a letter in the units of its font, y down, with its origin at the origin.
pub(crate) fn letter(font: &skrifa::FontRef<'_>, face: &Face, glyph: u32) -> BezPath {
    let mut pen = Pen {
        path: BezPath::new(),
        kx: 1.0,
        ky: 1.0,
        skew: 0.0,
    };
    if let Some(glyph) = font.outline_glyphs().get(GlyphId::new(glyph)) {
        let at = LocationRef::new(&face.coords);
        let _ = glyph.draw(DrawSettings::unhinted(Size::unscaled(), at), &mut pen);
    }
    pen.path
}

/// A letter of a text at its place.
#[derive(Clone, Debug)]
pub(crate) struct Piece {
    /// As in [`crate::Placed`].
    pub part: usize,
    pub byte: usize,
    pub at: [f64; 2],
    pub ink: Ink,
}

/// What there is of a letter, with its origin at the origin.
#[derive(Clone, Debug)]
pub(crate) enum Ink {
    /// Its outline and the line along it.
    Path(Arc<BezPath>, Option<Arc<BezPath>>),
    /// One in colours, already in its place.
    Colored(Colored),
}

/// The letters of a text one by one. Those that are the same share what is drawn.
pub(crate) fn pieces(
    laid: &Laid,
    style: &Style,
    lines: &[Option<&Line>],
    scale: f64,
) -> Vec<Piece> {
    // The size and the stretch of the letters of each part.
    let own = std::iter::once((style.size, style.stretch));
    let sizes: Vec<_> = own
        .chain(style.parts.iter().map(|p| (p.size, p.stretch)))
        .collect();
    let faces: Vec<_> = laid
        .faces
        .iter()
        .map(|f| {
            let font = skrifa::FontRef::from_index(f.data.data.as_ref(), f.data.index).ok()?;
            // Fonts are drawn in whole units, so nothing is lost before the size comes in.
            let em = f64::from(font.head().ok()?.units_per_em().max(1));
            let in_colors = colored::has_any(&font).then(|| font.clone());
            Some((font.outline_glyphs(), f, em, in_colors))
        })
        .collect();
    // The letter and the line, by the part, the font, the number there and the size.
    type Drawn = (Arc<BezPath>, Option<Arc<BezPath>>);
    let mut known: HashMap<(usize, usize, u32, u64), Drawn> = HashMap::new();
    let mut in_colors: HashMap<(usize, u32), Option<(colored::Source, Rect)>> = HashMap::new();
    let mut out = Vec::with_capacity(laid.glyphs.len());
    for g in &laid.glyphs {
        let (size, [w, h]) = sizes[g.part];
        let size = size * g.scale;
        let piece = |ink| Piece {
            part: g.part,
            byte: g.text.start,
            at: [g.x, g.y],
            ink,
        };
        if let Some(Some((_, face, _, Some(font)))) = faces.get(g.face) {
            let found = in_colors.entry((g.face, g.glyph));
            let found = found.or_insert_with(|| colored::find(font, face, g.glyph));
            if let Some(found) = found {
                let em = [size * w, size * h];
                if em[0] > 0.0 && em[1] > 0.0 {
                    let one = Colored::new(face, g.glyph, found, [g.x, g.y], em);
                    out.push(piece(Ink::Colored(one)));
                }
                continue;
            }
        }
        let (letter, line) = match known.entry((g.part, g.face, g.glyph, g.scale.to_bits())) {
            Entry::Occupied(e) => e.into_mut(),
            Entry::Vacant(e) => {
                let mut letters = BezPath::new();
                if let Some(Some((glyphs, face, em, _))) = faces.get(g.face)
                    && let Some(glyph) = glyphs.get(GlyphId::new(g.glyph))
                {
                    let mut pen = Pen {
                        path: letters,
                        kx: size / em * w,
                        ky: size / em * h,
                        skew: face.skew,
                    };
                    let at = LocationRef::new(&face.coords);
                    let _ = glyph.draw(DrawSettings::unhinted(Size::unscaled(), at), &mut pen);
                    letters = pen.path;
                }
                let line = lines[g.part].map(|l| Arc::new(outline(&letters, l, scale)));
                e.insert((Arc::new(letters), line))
            }
        };
        out.push(piece(Ink::Path(letter.clone(), line.clone())));
    }
    out
}

fn draw(laid: &Laid, style: &Style, lines: &[Option<&Line>], scale: f64) -> Vec<Outlines> {
    let mut out = vec![[BezPath::new(), BezPath::new()]; style.parts.len() + 1];
    let mut all_colored = vec![Vec::new(); out.len()];
    for p in pieces(laid, style, lines, scale) {
        match p.ink {
            Ink::Path(letter, line) => {
                let to = Affine::translate((p.at[0], p.at[1]));
                let [letters, along] = &mut out[p.part];
                letters.extend((to * &*letter).iter());
                if let Some(line) = line {
                    along.extend((to * &*line).iter());
                }
            }
            Ink::Colored(c) => all_colored[p.part].push(c),
        }
    }
    let parts = out.into_iter().zip(all_colored).map(|(part, colored)| {
        let [letters, line] = part.map(Outline::of);
        Outlines {
            letters,
            line,
            colored,
        }
    });
    parts.collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::drawing::{FillRule, LineJoin};
    use mish_vector::{Part, coverage};

    fn area(path: &BezPath) -> f64 {
        let part = Part {
            path,
            rule: FillRule::NonZero,
        };
        let clip = [-2000, -2000, 4000, 2000];
        let c = coverage(&[part], Affine::IDENTITY, clip, |i| i[0]);
        c.map_or(0.0, |c| c.data.iter().map(|v| f64::from(*v)).sum())
    }

    /// A text that is of one look, with a line along it.
    fn plain(text: &str, style: &Style, line: Option<&Line>) -> Outlines {
        let all = outlines(text, style, &[line.copied()], 1.0);
        assert_eq!(all.len(), 1);
        all[0].clone()
    }

    fn style() -> Style {
        Style {
            size: 100.0,
            ..Style::default()
        }
    }

    #[test]
    fn a_line_goes_along_the_edge_of_every_letter() {
        // This one is a rectangle.
        let line = Line {
            width: 4.0,
            join: LineJoin::Miter,
            ..Line::default()
        };
        let o = plain("|", &style(), Some(&line));
        let letter = o.letters.as_ref().expect("a letter");
        let b = letter.bounds;
        assert!((area(&letter.path) - b.width() * b.height()).abs() < 1e-2);
        let drawn = o.line.as_ref().expect("a line");
        let around = drawn.bounds;
        for (a, b) in [
            (around.x0, b.x0 - 2.0),
            (around.y0, b.y0 - 2.0),
            (around.x1, b.x1 + 2.0),
            (around.y1, b.y1 + 2.0),
        ] {
            assert!((a - b).abs() < 1e-9, "{a} {b}");
        }
        let want = (b.width() + 4.0) * (b.height() + 4.0) - (b.width() - 4.0) * (b.height() - 4.0);
        assert!((area(&drawn.path) - want).abs() < 1e-2, "{want}");
        // Every one has its own, at its own place.
        let two = plain("| |", &style(), Some(&line));
        let both = two.line.as_ref().expect("two lines");
        assert!((area(&both.path) - 2.0 * want).abs() < 2e-2);
    }

    #[test]
    fn without_a_line_there_is_none() {
        for line in [
            None,
            Some(Line {
                width: 0.0,
                ..Line::default()
            }),
        ] {
            let o = plain("Hi", &style(), line.as_ref());
            assert!(o.line.is_none() && o.letters.is_some());
        }
        let nothing = plain("  \n ", &style(), Some(&Line::default()));
        assert_eq!(nothing, Outlines::default());
    }

    /// What is kept is found again, and not for anything else.
    #[test]
    fn outlines_are_kept_for_what_was_asked() {
        let line = Line {
            width: 3.0,
            ..Line::default()
        };
        let a = outlines("Kept", &style(), &[Some(line)], 1.0);
        let same = outlines("Kept", &style(), &[Some(line)], 1.0);
        assert!(Arc::ptr_eq(&a, &same));
        let wider = Line { width: 5.0, ..line };
        let round = Line {
            join: LineJoin::Round,
            ..line
        };
        let larger = Style {
            size: 101.0,
            ..style()
        };
        assert_ne!(a, outlines("Kept", &style(), &[Some(wider)], 1.0));
        assert_ne!(a, outlines("Kept", &style(), &[Some(round)], 1.0));
        assert_ne!(a, outlines("Kept", &larger, &[Some(line)], 1.0));
        assert_ne!(a, outlines("Kept", &style(), &[], 1.0));
        assert_ne!(a, outlines("Kepl", &style(), &[Some(line)], 1.0));
        for i in 0..200 {
            outlines(&format!("{i}"), &style(), &[], 1.0);
        }
        assert!(KNOWN.lock().expect("a list").len() <= KEEP);
        assert_eq!(a, outlines("Kept", &style(), &[Some(line)], 1.0));
    }

    fn part(text: std::ops::Range<usize>, size: f64) -> crate::Part {
        crate::Part {
            text,
            font: style().font,
            size,
            tracking: 0.0,
            baseline_shift: 0.0,
            stretch: [1.0; 2],
            look: crate::Look::default(),
        }
    }

    /// Parts that differ in nothing change nothing, and each has the outlines of its letters.
    #[test]
    fn parts_have_outlines_of_their_own() {
        let whole = plain("AVA", &style(), None);
        let same = Style {
            parts: vec![part(1..2, 100.0)],
            ..style()
        };
        let line = Line {
            width: 2.0,
            ..Line::default()
        };
        let all = outlines("AVA", &same, &[None, Some(line)], 1.0);
        assert_eq!(all.len(), 2);
        assert!(all[0].line.is_none() && all[1].line.is_some());
        let of = |i: usize| all[i].letters.as_ref().expect("letters");
        let both = area(&of(0).path) + area(&of(1).path);
        let want = whole.letters.as_ref().expect("letters");
        assert!((both - area(&want.path)).abs() < 1e-2);
        // The V stands where it did, also with its kerning.
        assert!(of(0).bounds.x0 < of(1).bounds.x0 && of(1).bounds.x1 < of(0).bounds.x1);
        assert!((of(0).bounds.x1 - want.bounds.x1).abs() < 1e-3);

        let larger = Style {
            parts: vec![part(1..2, 200.0)],
            ..style()
        };
        let all = outlines("AVA", &larger, &[], 1.0);
        let v = all[1].letters.as_ref().expect("a letter").bounds;
        assert!((v.height() / of(1).bounds.height() - 2.0).abs() < 1e-6);
    }
}
