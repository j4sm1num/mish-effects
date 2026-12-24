// SPDX-License-Identifier: GPL-3.0-only
//! Where every letter goes.
//!
//! Parley picks the fonts, shapes the letters, orders those that run from right to left and
//! finds where lines may break. What makes a paragraph is worked out here, as the module
//! documentation of the crate describes it, in f64 and from the sizes in the font: a line
//! keeps its proportions exactly while its size is animated.

use crate::fonts::{Fonts, fonts};
use crate::{Justify, Style};
use parley::{
    BreakReason, FontData, FontFamily, FontFamilyName, IndentOptions, OverflowWrap, StyleProperty,
};
use skrifa::instance::NormalizedCoord;
use std::borrow::Cow;
use std::ops::Range;

/// The size everything is laid out at. Fonts have 1000 or 2048 units in an em, so their
/// numbers stay whole or exact at it, and tracking is counted in thousandths of an em.
const EM: f32 = 1000.0;

/// A font that some of the letters are drawn with.
#[derive(Clone)]
pub struct Face {
    pub(crate) data: FontData,
    /// Where on the axes of a variable font.
    pub(crate) coords: Vec<NormalizedCoord>,
    /// The tangent of the slant given to upright letters where the font has no italic.
    pub(crate) skew: f64,
}

impl std::fmt::Debug for Face {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Face")
            .field("font", &self.data.data.id())
            .field("index", &self.data.index)
            .field("coords", &self.coords)
            .field("skew", &self.skew)
            .finish()
    }
}

impl PartialEq for Face {
    fn eq(&self, o: &Face) -> bool {
        self.data.data.id() == o.data.data.id()
            && self.data.index == o.data.index
            && self.coords == o.coords
            && self.skew == o.skew
    }
}

/// A glyph in its place: the pen position of its origin in layer space, y down.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed {
    /// Index in [`Laid::faces`].
    pub face: usize,
    pub glyph: u32,
    pub x: f64,
    pub y: f64,
    /// The bytes of the text it stands for; several glyphs may share them.
    pub text: Range<usize>,
}

/// A line of a laid out text.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub text: Range<usize>,
    pub left: f64,
    pub right: f64,
    pub baseline: f64,
}

/// A text with everything in its place.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Laid {
    pub faces: Vec<Face>,
    pub glyphs: Vec<Placed>,
    pub lines: Vec<Line>,
    /// How many lines the box has no room for. They are not among the others.
    pub left_out: usize,
    /// The box, as high as it has to be if its height is left to the text.
    pub frame: Option<[f64; 4]>,
}

/// Letters that belong together: a letter with its marks, or a ligature.
struct Group {
    glyphs: Range<usize>,
    text: Range<usize>,
    /// With the tracking after it, which is `track`.
    advance: f64,
    track: f64,
    space: bool,
}

/// If a letter gets no tracking: those of cursive scripts are joined, and there is nothing to
/// see of the marks that only steer the writing.
fn is_untracked(c: char) -> bool {
    matches!(u32::from(c),
        // Arabic, Syriac, Mandaic, N'Ko, Mongolian, Phags-pa, Hanifi Rohingya, Adlam.
        0x0600..=0x077F | 0x07C0..=0x07FF | 0x0840..=0x08FF | 0xFB50..=0xFDFF
            | 0xFE70..=0xFEFE | 0x1800..=0x18AF | 0xA840..=0xA87F | 0x10D00..=0x10D3F
            | 0x1E900..=0x1E95F
            | 0x00AD | 0x200B..=0x200F | 0x202A..=0x202E | 0x2060..=0x206F | 0xFEFF)
}

/// A line before it is put in its place.
struct Raw {
    text: Range<usize>,
    /// In the order they are seen, left to right.
    groups: Vec<Group>,
    first: bool,
    last: bool,
    rtl: bool,
    paragraph: usize,
}

struct Glyph {
    face: usize,
    id: u32,
    x: f64,
    y: f64,
    advance: f64,
}

/// The faces and glyphs of a text as they are collected.
#[derive(Default)]
struct Parts {
    faces: Vec<Face>,
    glyphs: Vec<Glyph>,
}

impl Parts {
    fn face(&mut self, run: &parley::Run<'_, ()>) -> usize {
        let face = Face {
            data: run.font().clone(),
            coords: run
                .normalized_coords()
                .iter()
                .map(|c| NormalizedCoord::from_bits(c.to_bits()))
                .collect(),
            skew: run
                .synthesis()
                .skew()
                .map_or(0.0, |d| f64::from(d).to_radians().tan()),
        };
        match self.faces.iter().position(|f| *f == face) {
            Some(i) => i,
            None => {
                self.faces.push(face);
                self.faces.len() - 1
            }
        }
    }

    /// The groups of a line's run as they are seen. `at` is where the paragraph starts.
    fn groups(
        &mut self,
        run: &parley::Run<'_, ()>,
        body: &str,
        at: usize,
        tracking: f64,
    ) -> Vec<Group> {
        let face = self.face(run);
        let mut groups: Vec<Group> = Vec::new();
        for c in run.clusters() {
            let text = c.text_range();
            // The end of a line has no width and draws nothing.
            if c.is_hard_line_break() {
                continue;
            }
            if c.is_ligature_continuation()
                && let Some(g) = groups.last_mut()
            {
                g.text.end = g.text.end.max(at + text.end);
                continue;
            }
            let start = self.glyphs.len();
            self.glyphs.extend(c.glyphs().map(|g| Glyph {
                face,
                id: g.id,
                x: f64::from(g.x),
                y: f64::from(g.y),
                advance: f64::from(g.advance),
            }));
            let letters = &body[text.clone()];
            groups.push(Group {
                track: match letters.chars().next() {
                    Some(c) if !is_untracked(c) => tracking,
                    _ => 0.0,
                },
                advance: self.glyphs[start..].iter().map(|g| g.advance).sum(),
                glyphs: start..self.glyphs.len(),
                space: letters.chars().all(char::is_whitespace),
                text: at + text.start..at + text.end,
            });
        }
        if run.is_rtl() {
            groups.reverse();
        }
        groups
    }
}

/// A paragraph of a text.
struct Paragraph<'a> {
    body: &'a str,
    /// Where it starts in the text.
    at: usize,
    index: usize,
}

/// Break a paragraph into lines no wider than `room`: the first one, and the others, in
/// thousandths of an em.
fn break_paragraph(
    fonts: &mut Fonts,
    parts: &mut Parts,
    p: &Paragraph<'_>,
    style: &Style,
    room: Option<(f64, f64)>,
    lines: &mut Vec<Raw>,
) {
    let Paragraph { body, at, index } = *p;
    if body.is_empty() {
        lines.push(Raw {
            text: at..at,
            groups: Vec::new(),
            first: true,
            last: true,
            rtl: false,
            paragraph: index,
        });
        return;
    }
    let font = fonts.resolve(&style.font);
    let families = [
        FontFamilyName::Named(Cow::Borrowed(&*font.family)),
        FontFamilyName::Named(Cow::Borrowed(crate::DEFAULT_FONT)),
    ];
    let mut b = fonts
        .layouts
        .ranged_builder(&mut fonts.fonts, body, 1.0, false);
    b.push_default(FontFamily::List(Cow::Borrowed(&families)));
    b.push_default(StyleProperty::FontSize(EM));
    b.push_default(StyleProperty::FontWeight(font.attributes.weight));
    b.push_default(StyleProperty::FontWidth(font.attributes.width));
    b.push_default(StyleProperty::FontStyle(font.attributes.style));
    // A word that is wider than the box is broken anywhere rather than sticking out.
    b.push_default(StyleProperty::OverflowWrap(OverflowWrap::Anywhere));
    if style.tracking != 0.0 {
        // Letters with space between them are not joined into ligatures.
        b.push_default(StyleProperty::LetterSpacing(style.tracking as f32));
    }
    let mut layout = b.build(body);
    // The space after the last letter of a line counts when lines are broken, and is not there
    // for the eye.
    let after = if body.chars().any(is_untracked) {
        0.0
    } else {
        style.tracking
    };
    let room = room.map(|(first, others)| (first + after, others + after));
    if let Some((first, others)) = room {
        layout.set_text_indent((others - first) as f32, IndentOptions::default());
    }
    layout.break_all_lines(room.map(|(_, others)| others.max(1.0) as f32));
    let rtl = layout.is_rtl();
    let count = layout.len();
    let mut first = true;
    for (i, line) in layout.lines().enumerate() {
        let text = line.text_range();
        let mut groups = Vec::new();
        for run in line.runs() {
            groups.extend(parts.groups(&run, body, at, style.tracking));
        }
        let last = i + 1 == count || line.break_reason() == BreakReason::Explicit;
        lines.push(Raw {
            text: at + text.start..at + text.end,
            groups,
            first,
            last,
            rtl,
            paragraph: index,
        });
        first = false;
    }
}

/// How far the font reaches above and below its baseline, for a size of 1.
fn reach(fonts: &mut Fonts, style: &Style) -> (f64, f64) {
    let font = fonts.resolve(&style.font);
    let mut b = fonts
        .layouts
        .ranged_builder(&mut fonts.fonts, " ", 1.0, false);
    b.push_default(FontFamily::Single(FontFamilyName::Named(Cow::Borrowed(
        &*font.family,
    ))));
    b.push_default(StyleProperty::FontSize(EM));
    b.push_default(StyleProperty::FontWeight(font.attributes.weight));
    b.push_default(StyleProperty::FontWidth(font.attributes.width));
    b.push_default(StyleProperty::FontStyle(font.attributes.style));
    let mut layout = b.build(" ");
    layout.break_all_lines(None);
    layout.root_span_metrics().map_or((0.8, 0.2), |m| {
        (
            f64::from(m.ascent) / f64::from(EM),
            f64::from(m.descent) / f64::from(EM),
        )
    })
}

/// Lay out a text. Positions are in pixels, y down, from the origin that the crate
/// documentation describes.
pub fn layout(text: &str, style: &Style) -> Laid {
    let kx = style.size * style.stretch[0] / f64::from(EM);
    let ky = style.size * style.stretch[1] / f64::from(EM);
    let [indent_left, indent_right, indent_first] = style.indent;
    let [_, box_y, box_w, box_h] = style.frame.unwrap_or_default();
    let room = style.frame.map(|_| {
        let others = (box_w - indent_left - indent_right).max(0.0);
        // Nothing fits letters without a width; they are not drawn either.
        let k = if kx > 0.0 { 1.0 / kx } else { 0.0 };
        ((others - indent_first).max(0.0) * k, others * k)
    });

    let mut guard = fonts();
    let mut parts = Parts::default();
    let mut raw = Vec::new();
    let mut at = 0;
    for (index, whole) in text.split('\n').enumerate() {
        let body = whole.trim_end_matches('\r');
        let p = Paragraph { body, at, index };
        break_paragraph(&mut guard, &mut parts, &p, style, room, &mut raw);
        at += whole.len() + 1;
    }
    let (above, below) = match style.frame {
        Some(_) => reach(&mut guard, style),
        None => (0.0, 0.0),
    };
    drop(guard);

    let leading = style.line_leading();
    let space = style.space[0] + style.space[1];
    let tall = style.size * style.stretch[1];
    let top = box_y + above * tall;
    let mut out = Laid::default();
    for (i, line) in raw.iter().enumerate() {
        let baseline = top + i as f64 * leading + line.paragraph as f64 * space;
        if style.frame.is_some()
            && box_h > 0.0
            && baseline + below * tall > box_y + box_h + 1e-6 * tall
        {
            out.left_out = raw.len() - i;
            break;
        }
        place(&mut out, &parts, line, style, (kx, ky), baseline);
    }
    out.faces = parts.faces;
    out.frame = style.frame.map(|[x, y, w, h]| {
        let end = out.lines.last().map_or(y, |l| l.baseline + below * tall);
        [x, y, w, if h > 0.0 { h } else { (end - y).max(0.0) }]
    });
    out
}

/// Put a line where its paragraph is set.
fn place(
    out: &mut Laid,
    parts: &Parts,
    line: &Raw,
    style: &Style,
    (kx, ky): (f64, f64),
    baseline: f64,
) {
    let [left, right, first] = style.indent;
    // The first line is indented where it starts being read.
    let (left, right) = match (line.first, line.rtl) {
        (false, _) => (left, right),
        (true, false) => (left + first, right),
        (true, true) => (left, right + first),
    };
    // In a box the spaces at the end of a line are not there for the eye.
    let mut shown = 0..line.groups.len();
    if style.frame.is_some() {
        let end = line
            .groups
            .iter()
            .filter(|g| !g.space)
            .map(|g| g.text.end)
            .max()
            .unwrap_or(line.text.start);
        let trailing = |g: &Group| g.text.start >= end;
        while shown.end > shown.start && trailing(&line.groups[shown.end - 1]) {
            shown.end -= 1;
        }
        while shown.start < shown.end && trailing(&line.groups[shown.start]) {
            shown.start += 1;
        }
    }
    let groups = &line.groups[shown];
    // Tracking goes between the letters, not after the last one.
    let after = groups.last().map_or(0.0, |g| g.track);
    let width = (groups.iter().map(|g| g.advance).sum::<f64>() - after) * kx;
    let justify = match style.justify {
        j if !line.last || j == Justify::All => j,
        j => j.alone(),
    };
    let [from, to] = match style.frame {
        Some([x, _, w, _]) => [x + left, x + w - right],
        None => [left, -right],
    };
    // What the spaces of a justified line have to make up for.
    let spaces = groups.iter().filter(|g| g.space).count();
    let (mut x, wider) = match justify {
        Justify::Left => (from, 0.0),
        Justify::Center => ((from + to - width) / 2.0, 0.0),
        Justify::Right => (to - width, 0.0),
        _ if style.frame.is_none() || spaces == 0 || to - from < width => {
            // Nothing to widen: from the side that the text is read from.
            (if line.rtl { to - width } else { from }, 0.0)
        }
        _ => (from, (to - from - width) / spaces as f64),
    };
    let start = x;
    for g in groups {
        let mut pen = 0.0;
        for glyph in &parts.glyphs[g.glyphs.clone()] {
            out.glyphs.push(Placed {
                face: glyph.face,
                glyph: glyph.id,
                x: x + (pen + glyph.x) * kx,
                y: baseline - style.baseline_shift + glyph.y * ky,
                text: g.text.clone(),
            });
            pen += glyph.advance;
        }
        if g.space {
            x += wider;
        }
        x += g.advance * kx;
    }
    out.lines.push(Line {
        text: line.text.clone(),
        left: start,
        right: x - after * kx,
        baseline,
    });
}
