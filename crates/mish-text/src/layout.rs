// SPDX-License-Identifier: GPL-3.0-only
//! Where every letter goes.
//!
//! Parley picks the fonts, shapes the letters, orders those that run from right to left and
//! finds where lines may break. What makes a paragraph is worked out here, as the module
//! documentation of the crate describes it, in f64 and from the sizes in the font: a line
//! keeps its proportions exactly while its size is animated.

use crate::abilities::small_capitals;
use crate::fonts::{Fonts, Resolved, fonts};
use crate::look::{Case, Look, SMALL, read_features};
use crate::written::{Small, Way, Written, write};
use crate::{Justify, Part, Style, auto_leading};
use parley::setting::{FontFeature, FontVariation, Tag};
use parley::{
    BreakReason, FontData, FontFamily, FontFamilyName, FontFeatures, FontVariations, IndentOptions,
    OverflowWrap, StyleProperty,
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
    /// 0, or one more than the index in [`Style::parts`] of the part it is in.
    pub part: usize,
    pub glyph: u32,
    pub x: f64,
    pub y: f64,
    /// Its size in parts of the size its letters are set in: small capitals and letters above
    /// the line are smaller.
    pub scale: f64,
    /// The bytes of the text it stands for; several glyphs may share them.
    pub text: Range<usize>,
}

/// Letters that a cursor goes around: one with its marks, or several drawn as one.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot {
    pub text: Range<usize>,
    pub left: f64,
    pub right: f64,
    /// They are read from the right to the left.
    pub rtl: bool,
}

/// A line of a laid out text.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub text: Range<usize>,
    pub left: f64,
    pub right: f64,
    pub baseline: f64,
    /// How far the fonts on it reach above the baseline, and below it.
    pub above: f64,
    pub below: f64,
    /// From the left to the right.
    pub spots: Vec<Spot>,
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
    rtl: bool,
    /// The [`Set`] it is in.
    set: usize,
}

/// How letters are set: those of a part, or its small capitals.
struct Set {
    /// As in [`Placed::part`].
    part: usize,
    /// As in [`Placed::scale`].
    scale: f64,
    font: Resolved,
    features: Vec<FontFeature>,
    axes: Vec<FontVariation>,
    /// Their em to the one that everything is laid out by, across.
    ratio: f64,
    /// From the numbers of the layout to pixels, down.
    ky: f64,
    /// Extra space after each letter, in the numbers of the layout.
    track: f64,
    shift: f64,
    size: f64,
    /// How far the font reaches above and below its baseline.
    above: f64,
    below: f64,
}

/// The letters that are in no part first, then the parts, then what small capitals ask for. How
/// the letters of each part are written, and the em they are laid out by.
fn sets(fonts: &mut Fonts, style: &Style) -> (Vec<Set>, Vec<Way>, f64) {
    let own = (
        &style.font,
        style.size,
        style.tracking,
        style.baseline_shift,
        style.stretch,
        &style.look,
    );
    let parts = style.parts.iter().map(|p| {
        let Part {
            font,
            size,
            tracking,
            baseline_shift,
            stretch,
            look,
            text: _,
        } = p;
        (font, *size, *tracking, *baseline_shift, *stretch, look)
    });
    let all: Vec<_> = std::iter::once(own).chain(parts).collect();
    let em = all.iter().map(|s| s.1 * s.4[0]).fold(0.0, f64::max);
    let mut set = |part: usize, smaller: f64, small: bool| {
        let (font, size, tracking, shift, [w, h], look) = all[part];
        let (scale, raised) = look.place.measures();
        let scale = scale * smaller;
        // Letters without a width are not drawn, but they are still in the text.
        let ratio = if em > 0.0 {
            (size * scale * w / em).max(1e-6)
        } else {
            1.0
        };
        // A line is as high as the size that is asked for.
        let (above, below) = reach(fonts, font);
        Set {
            part,
            scale,
            font: fonts.resolve(font),
            features: features_of(look, small, style.vertical),
            axes: axes_of(look),
            ratio,
            ky: size * scale * h / f64::from(EM) / ratio,
            track: tracking * ratio,
            shift: shift + raised * size * h,
            size,
            above: above * (size * h),
            below: below * (size * h),
        }
    };
    let mut sets: Vec<Set> = (0..all.len()).map(|i| set(i, 1.0, false)).collect();
    for (i, own) in all.iter().enumerate() {
        if own.5.case == Case::Small {
            sets.push(set(i, 1.0, true));
            sets.push(set(i, SMALL, false));
        }
    }
    let mut next = all.len();
    let ways = all.iter().map(|(font, .., look)| {
        let small = (look.case == Case::Small).then(|| {
            next += 2;
            Small {
                own: small_capitals(fonts, font),
                font: next - 2,
                made: next - 1,
            }
        });
        let case = look.case;
        Way { case, small }
    });
    let ways = ways.collect();
    (sets, ways, em)
}

fn features_of(look: &Look, small: bool, vertical: bool) -> Vec<FontFeature> {
    let own = read_features(&look.features).into_iter();
    let small = small.then_some((*b"smcp", 1));
    // Commas, brackets and long vowels look otherwise where lines go down.
    let vertical = vertical.then_some((*b"vert", 1));
    let all = own.chain(small).chain(vertical);
    all.map(|(tag, on)| FontFeature::new(Tag::from_bytes(tag), on))
        .collect()
}

fn axes_of(look: &Look) -> Vec<FontVariation> {
    let all = look.axes.iter().filter(|(_, at)| at.is_finite());
    all.map(|(tag, at)| FontVariation::new(Tag::from_bytes(*tag), *at as f32))
        .collect()
}

impl Set {
    /// It in the terms of Parley. `index` is its own.
    fn terms(&self, index: usize) -> [StyleProperty<'_, usize>; 8] {
        let families = vec![
            FontFamilyName::Named(Cow::Borrowed(&*self.font.family)),
            FontFamilyName::Named(Cow::Borrowed(crate::DEFAULT_FONT)),
        ];
        [
            StyleProperty::FontFamily(FontFamily::List(Cow::Owned(families))),
            StyleProperty::FontSize((f64::from(EM) * self.ratio) as f32),
            StyleProperty::FontWeight(self.font.attributes.weight),
            StyleProperty::FontWidth(self.font.attributes.width),
            StyleProperty::FontStyle(self.font.attributes.style),
            StyleProperty::FontFeatures(FontFeatures::List(Cow::Borrowed(&self.features))),
            StyleProperty::FontVariations(FontVariations::List(Cow::Borrowed(&self.axes))),
            StyleProperty::Brush(index),
        ]
    }
}

/// The part that the letter at a byte of the text is in.
fn part_at(style: &Style, byte: usize) -> usize {
    let i = style.parts.partition_point(|p| p.text.end <= byte);
    let there = style.parts.get(i).is_some_and(|p| p.text.start <= byte);
    if there { i + 1 } else { 0 }
}

/// The parts that the letters of a paragraph are in, all of them, in its own bytes. It starts at
/// `at` in the text and is `long`.
fn runs_of(style: &Style, at: usize, long: usize) -> Vec<(Range<usize>, usize)> {
    let mut out = Vec::new();
    let mut done = 0;
    for (i, p) in style.parts.iter().enumerate() {
        let from = p.text.start.clamp(at, at + long) - at;
        let to = p.text.end.clamp(at, at + long) - at;
        let from = from.max(done);
        if from >= to {
            continue;
        }
        if from > done {
            out.push((done..from, 0));
        }
        out.push((from..to, i + 1));
        done = to;
    }
    if done < long || out.is_empty() {
        out.push((done..long, 0));
    }
    out
}

/// Where letters are drawn as one although they are set in different ways.
fn torn(layout: &parley::Layout<usize>) -> Vec<usize> {
    let mut out = Vec::new();
    for run in layout.lines().flat_map(|l| l.runs().collect::<Vec<_>>()) {
        let mut set = 0;
        for c in run.clusters() {
            let own = c.style().brush;
            if c.is_ligature_continuation() && own != set {
                out.push(c.text_range().start);
            }
            set = own;
        }
    }
    out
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
    fn face(&mut self, run: &parley::Run<'_, usize>) -> usize {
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
        run: &parley::Run<'_, usize>,
        body: &Written<'_>,
        at: usize,
        sets: &[Set],
    ) -> Vec<Group> {
        let face = self.face(run);
        let mut groups: Vec<Group> = Vec::new();
        for c in run.clusters() {
            let letters = &body.text[c.text_range()];
            let text = body.back(c.text_range());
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
            let set = c.style().brush;
            let advance = self.glyphs[start..].iter().map(|g| g.advance).sum();
            // The second capital of a letter that became two.
            if text.is_empty()
                && let Some(g) = groups.last_mut()
            {
                g.glyphs.end = self.glyphs.len();
                g.advance += advance;
                continue;
            }
            groups.push(Group {
                track: match letters.chars().next() {
                    Some(c) if !is_untracked(c) => sets[set].track,
                    _ => 0.0,
                },
                set,
                rtl: run.is_rtl(),
                advance,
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
    (sets, ways): (&[Set], &[Way]),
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
    let body = write(body, runs_of(style, at, body.len()), ways);
    // The space after the last letter of a line counts when lines are broken, and is not there
    // for the eye.
    let after = if body.text.chars().any(is_untracked) {
        0.0
    } else {
        let parts = body.runs.iter().map(|(_, i)| sets[*i].track);
        parts.fold(sets[0].track, f64::min)
    };
    let room = room.map(|(first, others)| (first + after, others + after));
    let mut splits: Vec<usize> = Vec::new();
    let layout = loop {
        let mut b = fonts
            .layouts
            .ranged_builder(&mut fonts.fonts, &body.text, 1.0, false);
        for term in sets[0].terms(0) {
            b.push_default(term);
        }
        // A word that is wider than the box is broken anywhere rather than sticking out.
        b.push_default(StyleProperty::OverflowWrap(OverflowWrap::Anywhere));
        // Letters with space between them are not joined into ligatures.
        if sets[0].track != 0.0 {
            b.push_default(StyleProperty::LetterSpacing(sets[0].track as f32));
        }
        for (range, i) in body.runs.iter().filter(|(_, i)| *i > 0) {
            for term in sets[*i].terms(*i) {
                b.push(term, range.clone());
            }
            if sets[*i].track != sets[0].track {
                let track = StyleProperty::LetterSpacing(sets[*i].track as f32);
                b.push(track, range.clone());
            }
        }
        for at in &splits {
            b.push_shaping_split(*at);
        }
        let mut layout = b.build(&*body.text);
        if let Some((first, others)) = room {
            layout.set_text_indent((others - first) as f32, IndentOptions::default());
        }
        layout.break_all_lines(room.map(|(_, others)| others.max(1.0) as f32));
        // One picture for two letters cannot have two looks: there they are drawn apart.
        if body.runs.len() > 1 && splits.is_empty() {
            splits = torn(&layout);
            if !splits.is_empty() {
                continue;
            }
        }
        break layout;
    };
    let rtl = layout.is_rtl();
    let count = layout.len();
    let mut first = true;
    for (i, line) in layout.lines().enumerate() {
        let text = body.back(line.text_range());
        let mut groups = Vec::new();
        for run in line.runs() {
            groups.extend(parts.groups(&run, &body, at, sets));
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

/// How far a font reaches above and below its baseline, for a size of 1.
fn reach(fonts: &mut Fonts, name: &str) -> (f64, f64) {
    if let Some(r) = fonts.reaches.get(name) {
        return *r;
    }
    let font = fonts.resolve(name);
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
    let r = layout.root_span_metrics().map_or((0.8, 0.2), |m| {
        (
            f64::from(m.ascent) / f64::from(EM),
            f64::from(m.descent) / f64::from(EM),
        )
    });
    fonts.reaches.insert(name.to_owned(), r);
    r
}

/// Lay out a text. Positions are in pixels, y down, from the origin that the crate
/// documentation describes.
pub fn layout(text: &str, style: &Style) -> Laid {
    let level = Style {
        frame: style.level_frame(),
        ..style.clone()
    };
    let style = if style.vertical { &level } else { style };
    let mut guard = fonts();
    let (sets, ways, em) = sets(&mut guard, style);
    let kx = em / f64::from(EM);
    let [indent_left, indent_right, indent_first] = style.indent;
    let [_, box_y, box_w, box_h] = style.frame.unwrap_or_default();
    let room = style.frame.map(|_| {
        let others = (box_w - indent_left - indent_right).max(0.0);
        // Nothing fits letters without a width; they are not drawn either.
        let k = if kx > 0.0 { 1.0 / kx } else { 0.0 };
        ((others - indent_first).max(0.0) * k, others * k)
    });

    let mut parts = Parts::default();
    let mut raw = Vec::new();
    let mut at = 0;
    for (index, whole) in text.split('\n').enumerate() {
        let body = whole.trim_end_matches('\r');
        let p = Paragraph { body, at, index };
        let set = (&sets[..], &ways[..]);
        break_paragraph(&mut guard, &mut parts, &p, style, set, room, &mut raw);
        at += whole.len() + 1;
    }
    drop(guard);

    // The largest letters of a line say how far it reaches and how far below the last it is.
    let most = |line: &Raw| {
        let mut of: Vec<usize> = line.groups.iter().map(|g| g.set).collect();
        if of.is_empty() {
            of.push(part_at(style, line.text.start));
        }
        let max = |f: fn(&Set) -> f64| of.iter().map(|i| f(&sets[*i])).fold(0.0, f64::max);
        (max(|s| s.above), max(|s| s.below), max(|s| s.size))
    };
    let alike = style.parts.is_empty() || style.leading > 0.0;
    let space = style.space[0] + style.space[1];
    let mut top = 0.0;
    let mut down = 0.0;
    let mut out = Laid::default();
    for (i, line) in raw.iter().enumerate() {
        let (above, below, size) = most(line);
        let leading = if style.leading > 0.0 {
            style.leading
        } else {
            auto_leading(size)
        };
        if i == 0 && style.frame.is_some() {
            top = box_y + above;
        }
        if alike {
            down = i as f64 * leading;
        } else if i > 0 {
            down += leading;
        }
        let baseline = top + down + line.paragraph as f64 * space;
        // With a little to spare for rounding.
        if style.frame.is_some()
            && box_h > 0.0
            && baseline + below > box_y + box_h + 1e-6 * (above + below)
        {
            out.left_out = raw.len() - i;
            break;
        }
        place(&mut out, &parts, line, style, &sets, kx, baseline);
        if let Some(l) = out.lines.last_mut() {
            (l.above, l.below) = (above, below);
        }
    }
    out.faces = parts.faces;
    out.frame = style.frame.map(|[x, y, w, h]| {
        let end = out.lines.last().map_or(y, |l| l.baseline + l.below);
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
    sets: &[Set],
    kx: f64,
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
    let mut spots = Vec::with_capacity(groups.len());
    for g in groups {
        let set = &sets[g.set];
        let mut pen = 0.0;
        for glyph in &parts.glyphs[g.glyphs.clone()] {
            out.glyphs.push(Placed {
                face: glyph.face,
                part: set.part,
                scale: set.scale,
                glyph: glyph.id,
                x: x + (pen + glyph.x) * kx,
                y: baseline - set.shift + glyph.y * set.ky,
                text: g.text.clone(),
            });
            pen += glyph.advance;
        }
        let left = x;
        if g.space {
            x += wider;
        }
        x += g.advance * kx;
        spots.push(Spot {
            text: g.text.clone(),
            left,
            right: x,
            rtl: g.rtl,
        });
    }
    out.lines.push(Line {
        text: line.text.clone(),
        left: start,
        right: x - after * kx,
        baseline,
        above: 0.0,
        below: 0.0,
        spots,
    });
}
