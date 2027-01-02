// SPDX-License-Identifier: GPL-3.0-only
//! What a page draws, written down one thing after another.

use super::tree::{Kind, Tree, data, upright};
use super::{Left, Stop, note};
use crate::svg::{Error, MAX_BYTES, MAX_SHAPES, What};
use hayro_interpret::font::{Glyph, GlyphRun};
use hayro_interpret::hayro_cmap::BfString;
use hayro_interpret::hayro_syntax::object::{Dict, String as Text};
use hayro_interpret::{
    BlendMode, CacheKey, ClipPath, Device, DrawMode, DrawProps, FillRule, Image, ImageDrawProps,
    MaskType, SoftMask, StrokeProps,
};
use mish_vector::kurbo::{Affine, BezPath, Cap, Join, Rect, Shape, Vec2};
use std::collections::{BTreeMap, HashMap};
use std::fmt::Write;
use std::sync::Arc;
use std::time::Instant;

/// The drawing is read again as XML, which goes no deeper than 128.
const MAX_DEPTH: usize = 100;
/// A name made of a text is not longer than this, in letters.
const MAX_NAME: usize = 80;

/// Something to draw with its paint, kept until it is known what comes next: a fill and the
/// stroke around it are one shape, and the pieces of a line of text are one, too.
struct Figure {
    data: String,
    /// The space `data` is in: that of the page, unless a stroke leans in it.
    space: Affine,
    rule: FillRule,
    fill: Option<String>,
    stroke: Option<String>,
    wrap: String,
    words: Option<Words>,
    bounds: Rect,
}

/// The letters of a figure.
#[derive(Clone)]
struct Words {
    text: String,
    /// Where the first one stands, from a space with an em of 1000.
    first: Affine,
}

impl Words {
    /// Whether `next` stands on the same line in the same size.
    fn goes_on(&self, next: &Words) -> bool {
        let [a, b, c, d, x, y] = self.first.as_coeffs();
        let n = next.first.as_coeffs();
        let size = a.hypot(b).max(c.hypot(d));
        let same = [a, b, c, d]
            .iter()
            .zip(n)
            .all(|(p, q)| (p - q).abs() <= 1e-3 * size);
        let along = Vec2::new(a, b) / a.hypot(b).max(f64::MIN_POSITIVE);
        let off = along.cross(Vec2::new(n[4] - x, n[5] - y));
        same && off.abs() <= 10.0 * size
    }
}

/// The colours that are written for those of the file. What a mask makes of brightness or
/// transparency is turned round in its colours: one drawn over another gives the same then.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ink {
    Own,
    /// Bright for dark.
    Turned,
    /// Black whatever it was.
    Black,
}

pub struct Page {
    pub(super) ink: Ink,
    pub(super) tree: Tree,
    /// Clips, masks, gradients and patterns.
    pub(super) defs: String,
    /// All that can be seen of what is written now: the page, or a tile.
    pub(super) canvas: Rect,
    pub(super) pictures: Vec<Arc<Vec<u8>>>,
    pub(super) pixels: u64,
    /// Which picture or pattern became what.
    pub(super) known: HashMap<(u128, String), Option<String>>,
    clips: HashMap<String, usize>,
    masks: HashMap<u128, Option<String>>,
    pub(super) left: Left,
    pending: Option<Figure>,
    until: Instant,
    written: usize,
    drawn: usize,
    last: usize,
}

/// A name as an attribute can hold it.
fn escaped(name: &str) -> String {
    let mut out = String::new();
    for c in name.trim().chars().take(MAX_NAME) {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c if c.is_control() || matches!(c, '\u{fffe}' | '\u{ffff}') => out.push(' '),
            c => out.push(c),
        }
    }
    // Names of ours begin so.
    if out.starts_with("mish:") {
        out.insert(0, '_');
    }
    out
}

/// A text of a PDF outside of what it draws.
fn text(t: &[u8]) -> String {
    match t {
        [0xfe, 0xff, rest @ ..] => {
            let units: Vec<u16> = rest
                .chunks_exact(2)
                .map(|c| u16::from_be_bytes([c[0], c[1]]))
                .collect();
            String::from_utf16_lossy(&units)
        }
        [0xef, 0xbb, 0xbf, rest @ ..] => String::from_utf8_lossy(rest).into_owned(),
        // Its own set of letters is Latin 1 but for a few signs.
        t => t.iter().map(|b| char::from(*b)).collect(),
    }
}

fn blend(mode: BlendMode) -> Option<&'static str> {
    Some(match mode {
        BlendMode::Normal => return None,
        BlendMode::Multiply => "multiply",
        BlendMode::Screen => "screen",
        BlendMode::Overlay => "overlay",
        BlendMode::Darken => "darken",
        BlendMode::Lighten => "lighten",
        BlendMode::ColorDodge => "color-dodge",
        BlendMode::ColorBurn => "color-burn",
        BlendMode::HardLight => "hard-light",
        BlendMode::SoftLight => "soft-light",
        BlendMode::Difference => "difference",
        BlendMode::Exclusion => "exclusion",
        BlendMode::Hue => "hue",
        BlendMode::Saturation => "saturation",
        BlendMode::Color => "color",
        BlendMode::Luminosity => "luminosity",
    })
}

fn rule(fill: FillRule) -> &'static str {
    match fill {
        FillRule::NonZero => "nonzero",
        FillRule::EvenOdd => "evenodd",
    }
}

/// An affine map as an attribute.
pub(super) fn matrix(name: &str, by: Affine) -> String {
    let [a, b, c, d, e, f] = by.as_coeffs().map(|v| v as f32);
    format!(" {name}=\"matrix({a} {b} {c} {d} {e} {f})\"")
}

/// How much a map enlarges, if it does so evenly.
fn even(by: Affine) -> Option<f64> {
    let [a, b, c, d, _, _] = by.as_coeffs();
    let (across, down) = (a.hypot(b), c.hypot(d));
    let much = 1e-4 * across.max(down);
    ((across - down).abs() <= much && (a * c + b * d).abs() <= much * across.max(down))
        .then_some(across)
}

impl Page {
    pub fn new(canvas: Rect, until: Instant) -> Page {
        Page {
            ink: Ink::Own,
            tree: Tree::new(canvas),
            defs: String::new(),
            canvas,
            pictures: Vec::new(),
            pixels: 0,
            known: HashMap::new(),
            clips: HashMap::new(),
            masks: HashMap::new(),
            left: BTreeMap::new(),
            pending: None,
            until,
            written: 0,
            drawn: 0,
            last: 0,
        }
    }

    pub fn finish(mut self) -> (String, Vec<Arc<Vec<u8>>>, Left) {
        self.flush();
        let (w, h) = (self.canvas.width() as f32, self.canvas.height() as f32);
        let body = self.tree.text();
        let defs = self.defs;
        let svg = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{w}\" height=\"{h}\">\n<defs>\n{defs}</defs>\n{body}</svg>\n"
        );
        (svg, self.pictures, self.left)
    }

    pub(super) fn note(&mut self, what: What, at: &str) {
        note(&mut self.left, what, at);
    }

    /// A number for a name of ours.
    pub(super) fn next(&mut self) -> usize {
        self.last += 1;
        self.last
    }

    /// Gives up once there is too much or it takes too long. Nothing else ends the library:
    /// it goes on with a page to its end.
    fn go_on(&mut self) {
        self.drawn += 1;
        let why = if Instant::now() > self.until {
            Error::TooLong
        } else if self.drawn > 4 * MAX_SHAPES {
            Error::TooManyShapes
        } else if self.written > MAX_BYTES / 2 {
            Error::TooLarge(super::MAX_BYTES)
        } else if self.tree.depth() > MAX_DEPTH {
            Error::NotPdf("groups in it lie too deep in each other".to_owned())
        } else {
            return;
        };
        // Not a fault, so it is not reported as one.
        std::panic::resume_unwind(Box::new(Stop(why)));
    }

    pub(super) fn define(&mut self, text: &str) {
        self.written += text.len();
        self.defs.push_str(text);
    }

    pub(super) fn leaf(&mut self, text: String, bounds: Rect) {
        self.written += text.len();
        self.tree.leaf(text, bounds);
    }

    /// What `draw` draws, as SVG, apart from the rest of the page.
    pub(super) fn apart(&mut self, canvas: Rect, draw: impl FnOnce(&mut Self)) -> String {
        // What waits belongs to the page, and is not written before this is done.
        let waits = self.pending.take();
        let page = std::mem::replace(&mut self.tree, Tree::new(canvas));
        let around = std::mem::replace(&mut self.canvas, canvas);
        draw(self);
        self.flush();
        self.pending = waits;
        self.canvas = around;
        let own = std::mem::replace(&mut self.tree, page).text();
        self.written += own.len();
        own
    }

    pub(super) fn flush(&mut self) {
        let Some(f) = self.pending.take() else { return };
        let mut out = String::from("<path");
        if let Some(w) = &f.words {
            let name = escaped(&w.text);
            self.note(What::Text, name.trim());
            if !name.is_empty() {
                let _ = write!(out, " id=\"{name}\"");
            }
        }
        if f.space != Affine::IDENTITY {
            out.push_str(&matrix("transform", f.space));
        }
        match &f.fill {
            Some(fill) => {
                out.push_str(fill);
                if f.rule == FillRule::EvenOdd {
                    out.push_str(" fill-rule=\"evenodd\"");
                }
            }
            None => out.push_str(" fill=\"none\""),
        }
        out.push_str(f.stroke.as_deref().unwrap_or_default());
        let _ = writeln!(out, " d=\"{}\"/>", f.data);
        if !f.wrap.is_empty() {
            out = format!("<g{}>{out}</g>\n", f.wrap);
        }
        self.leaf(out, f.bounds);
    }

    /// The attributes that cut something by a mask and blend it with what is under it.
    fn wrap(&mut self, mask: Option<&SoftMask<'_>>, mode: BlendMode) -> String
    where
        Self: Sized,
    {
        let mut out = String::new();
        if let Some(mask) = mask.and_then(|m| self.mask(m)) {
            let _ = write!(out, " mask=\"url(#{mask})\"");
        }
        if let Some(mode) = blend(mode) {
            let _ = write!(out, " style=\"mix-blend-mode:{mode}\"");
        }
        out
    }

    fn mask(&mut self, mask: &SoftMask<'_>) -> Option<String> {
        let key = mask.cache_key();
        if let Some(known) = self.masks.get(&key) {
            return known.clone();
        }
        // One that is cut by itself ends here.
        self.masks.insert(key, None);
        // What it gives may be made into something else, which SVG has no word for.
        let mut turned: Vec<u8> = (0..=255).collect();
        if let Some(by) = mask.transfer_function() {
            by.apply_to(&mut turned);
        }
        let near = |to: fn(u8) -> u8| {
            let mut both = turned.iter().zip(0..=255u8);
            both.all(|(a, b)| a.abs_diff(to(b)) <= 1)
        };
        let back = near(|v| 255 - v);
        if !back && !near(|v| v) {
            self.note(What::Mask, "");
            return None;
        }
        let bright = mask.mask_type() == MaskType::Luminosity;
        let ink = match (back, bright) {
            (false, _) => Ink::Own,
            (true, true) => Ink::Turned,
            // White, and black where there is something, is as bright as it was transparent.
            (true, false) => Ink::Black,
        };
        let canvas = self.canvas;
        let around = std::mem::replace(&mut self.ink, ink);
        let mut inside = self.apart(canvas, |page| mask.interpret(page));
        self.ink = around;
        let Rect { x0, y0, x1, y1 } = canvas;
        let place = format!(
            "x=\"{}\" y=\"{}\" width=\"{}\" height=\"{}\"",
            x0 as f32,
            y0 as f32,
            (x1 - x0) as f32,
            (y1 - y0) as f32
        );
        let kind = if bright || back {
            let under = match bright {
                true => mask.background_color().to_rgba().to_rgba8(),
                false => [0; 4],
            };
            let [r, g, b] = [under[0], under[1], under[2]].map(|v| if back { 255 - v } else { v });
            if [r, g, b] != [0; 3] {
                let under = format!("<rect {place} fill=\"#{r:02x}{g:02x}{b:02x}\"/>\n");
                inside.insert_str(0, &under);
            }
            "luminance"
        } else {
            "alpha"
        };
        let id = format!("mish:m{}", self.next());
        self.define(&format!(
            "<mask id=\"{id}\" maskUnits=\"userSpaceOnUse\" {place} style=\"mask-type:{kind}\">\n{inside}</mask>\n"
        ));
        self.masks.insert(key, Some(id.clone()));
        Some(id)
    }

    /// The attribute that clips by a path in the space of the page.
    pub(super) fn clip(&mut self, path: &BezPath, fill: FillRule) -> Option<String> {
        let mut text = data(path)?;
        if text.is_empty() {
            // Nothing is left of what it clips.
            text.push_str("M0 0 L0 0 Z");
        }
        let text = format!("<path clip-rule=\"{}\" d=\"{text}\"/>", rule(fill));
        let id = match self.clips.get(&text) {
            Some(id) => *id,
            None => {
                let id = self.next();
                self.define(&format!("<clipPath id=\"mish:c{id}\">{text}</clipPath>\n"));
                self.clips.insert(text, id);
                id
            }
        };
        Some(format!(" clip-path=\"url(#mish:c{id})\""))
    }

    /// Draw a path by its fill, or by its stroke if there is one.
    fn draw(
        &mut self,
        path: &BezPath,
        props: &DrawProps<'_>,
        fill: FillRule,
        stroke: Option<&StrokeProps>,
        words: Option<Words>,
    ) {
        let at = props.transform;
        if !at.is_finite() || at.determinant() == 0.0 {
            return;
        }
        // A pen that is not round in the space of the page needs the space it is round in.
        let pen = stroke.map(|s| (s, even(at)));
        let space = match pen {
            Some((_, None)) => at,
            _ => Affine::IDENTITY,
        };
        let own = space.inverse() * at;
        let baked = own * path;
        let Some(data) = data(&baked) else { return };
        if data.is_empty() {
            // Blanks are part of the line all the same.
            if let (Some(w), Some(f)) = (words, &mut self.pending)
                && let Some(had) = &mut f.words
            {
                had.text.push_str(&w.text);
            }
            return;
        }
        let mut bounds = baked.bounding_box();
        let line = pen.map(|(s, by)| {
            let by = by.unwrap_or(1.0);
            // No width is the thinnest line there is.
            let size = space.determinant().abs().sqrt();
            let width = (f64::from(s.line_width) * by).max(1.0 / size.max(1e-9) * 0.25);
            let corner = match s.line_join {
                Join::Miter => f64::from(s.miter_limit).max(1.5),
                _ => 1.5,
            };
            bounds = bounds.inflate(width / 2.0 * corner, width / 2.0 * corner);
            lined(s, width, by)
        });
        let bounds = space.transform_rect_bbox(bounds);
        let wrap = self.wrap(props.soft_mask.as_ref(), props.blend_mode);
        let clipped = |page: &mut Self| {
            let shape = match stroke {
                None => at * path,
                Some(s) => at * outline(path, s),
            };
            let rule = stroke.map_or(fill, |_| FillRule::NonZero);
            page.clip(&shape, rule)
        };
        let Some(paint) = self.paint(&props.paint, space, bounds, &wrap, clipped) else {
            return;
        };
        let paint = |name: &str| {
            let (css, opacity) = &paint;
            let mut out = format!(" {name}=\"{css}\"");
            if *opacity < 1.0 {
                let _ = write!(out, " {name}-opacity=\"{opacity}\"");
            }
            out
        };
        let (fill_with, stroke_with) = match line {
            None => (Some(paint("fill")), None),
            Some(line) => (None, Some(paint("stroke") + &line)),
        };
        if let Some(f) = &mut self.pending
            && f.space == space
            && f.wrap.is_empty()
            && wrap.is_empty()
        {
            if f.stroke.is_none() && stroke_with.is_some() && f.data == data {
                f.stroke = stroke_with;
                f.bounds = f.bounds.union(bounds);
                return;
            }
            if let (Some(had), Some(more)) = (&mut f.words, &words)
                && f.stroke.is_none()
                && f.fill == fill_with
                && had.text.chars().count() < MAX_NAME
                && had.goes_on(more)
            {
                f.data.push_str(&data);
                had.text.push_str(&more.text);
                f.bounds = f.bounds.union(bounds);
                return;
            }
        }
        self.flush();
        self.pending = Some(Figure {
            data,
            space,
            rule: fill,
            fill: fill_with,
            stroke: stroke_with,
            wrap,
            words,
            bounds,
        });
    }
}

/// How a stroke is drawn, as attributes. `width` is that in the space of the path, which is
/// `by` times as large as the one of the file.
fn lined(s: &StrokeProps, width: f64, by: f64) -> String {
    let mut out = format!(" stroke-width=\"{}\"", width as f32);
    match s.line_cap {
        Cap::Butt => {}
        Cap::Round => out.push_str(" stroke-linecap=\"round\""),
        Cap::Square => out.push_str(" stroke-linecap=\"square\""),
    }
    match s.line_join {
        Join::Miter => {
            let _ = write!(out, " stroke-miterlimit=\"{}\"", s.miter_limit.max(1.0));
        }
        Join::Round => out.push_str(" stroke-linejoin=\"round\""),
        Join::Bevel => out.push_str(" stroke-linejoin=\"bevel\""),
    }
    let by = by as f32;
    let fine = s.dash_array.iter().all(|d| d.is_finite() && *d >= 0.0);
    if fine && s.dash_array.iter().sum::<f32>() > 0.0 {
        let all: Vec<String> = s.dash_array.iter().map(|d| (d * by).to_string()).collect();
        let _ = write!(out, " stroke-dasharray=\"{}\"", all.join(" "));
        if s.dash_offset.is_finite() && s.dash_offset != 0.0 {
            let _ = write!(out, " stroke-dashoffset=\"{}\"", s.dash_offset * by);
        }
    }
    out
}

/// What a stroke covers, in the space of its path.
fn outline(path: &BezPath, s: &StrokeProps) -> BezPath {
    use mish_vector::kurbo::{Stroke, StrokeOpts, stroke};
    let mut style = Stroke::new(f64::from(s.line_width))
        .with_caps(s.line_cap)
        .with_join(s.line_join)
        .with_miter_limit(f64::from(s.miter_limit));
    if s.dash_array.iter().sum::<f32>() > 0.0 {
        let dashes = s.dash_array.iter().map(|d| f64::from(*d));
        style = style.with_dashes(f64::from(s.dash_offset), dashes);
    }
    let fine = f64::from(s.line_width).max(1e-3) * 0.01;
    stroke(path, &style, &StrokeOpts::default(), fine)
}

impl<'a> Device<'a> for Page {
    fn draw_path(&mut self, path: &BezPath, props: DrawProps<'a>, mode: &DrawMode) {
        self.go_on();
        match mode {
            DrawMode::Fill(rule) => self.draw(path, &props, *rule, None, None),
            DrawMode::Stroke(s) => self.draw(path, &props, FillRule::NonZero, Some(s), None),
            DrawMode::FillAndStroke(rule, s) => {
                self.draw(path, &props, *rule, None, None);
                self.draw(path, &props, *rule, Some(s), None);
            }
            DrawMode::Invisible => {}
        }
    }

    fn push_clip_path(&mut self, clip: &ClipPath) {
        self.go_on();
        self.flush();
        let tag = self.clip(&clip.path, clip.fill);
        self.tree.push(Kind::Clip, tag, upright(&clip.path));
    }

    fn pop_clip(&mut self) {
        self.flush();
        self.tree.pop(Kind::Clip);
    }

    fn push_transparency_group(
        &mut self,
        opacity: f32,
        mask: Option<SoftMask<'a>>,
        mode: BlendMode,
        isolated: bool,
        knockout: bool,
    ) {
        self.go_on();
        self.flush();
        let mut tag = self.wrap(mask.as_ref(), mode);
        if opacity < 1.0 {
            let _ = write!(tag, " opacity=\"{}\"", opacity.max(0.0));
        }
        if tag.is_empty() && isolated {
            tag.push_str(" style=\"isolation:isolate\"");
        }
        if knockout {
            self.note(What::Knockout, "");
        }
        self.tree
            .push(Kind::Group, (!tag.is_empty()).then_some(tag), None);
    }

    fn pop_transparency_group(&mut self) {
        self.flush();
        self.tree.pop(Kind::Group);
    }

    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, mode: &DrawMode) {
        self.go_on();
        if matches!(mode, DrawMode::Invisible) {
            return;
        }
        let mut path = BezPath::new();
        let mut words: Option<Words> = None;
        for g in run.glyphs() {
            let text = match g.as_unicode() {
                Some(BfString::Char(c)) => c.to_string(),
                Some(BfString::String(s)) => s,
                None => String::new(),
            };
            match &**g {
                Glyph::Outline(o) => {
                    path.extend(g.transform() * o.outline());
                    let first = props.transform * g.transform();
                    let words = words.get_or_insert_with(|| Words {
                        text: String::new(),
                        first,
                    });
                    words.text.push_str(&text);
                }
                // Letters that the file draws by itself.
                Glyph::Type3(own) => {
                    self.flush();
                    let wrap = self.wrap(props.soft_mask.as_ref(), props.blend_mode);
                    let tag = (!wrap.is_empty()).then_some(wrap);
                    self.tree.push(Kind::Group, tag, None);
                    own.interpret(self, props.transform, g.transform(), &props.paint);
                    self.flush();
                    self.tree.pop(Kind::Group);
                }
            }
        }
        if words.is_none() {
            return;
        }
        match mode {
            DrawMode::Fill(rule) => self.draw(&path, &props, *rule, None, words),
            DrawMode::Stroke(s) => self.draw(&path, &props, FillRule::NonZero, Some(s), words),
            DrawMode::FillAndStroke(rule, s) => {
                self.draw(&path, &props, *rule, None, words.clone());
                self.draw(&path, &props, *rule, Some(s), words);
            }
            DrawMode::Invisible => {}
        }
    }

    fn draw_image(&mut self, image: Image<'a, '_>, props: ImageDrawProps<'a>) {
        self.go_on();
        self.flush();
        let wrap = self.wrap(props.soft_mask.as_ref(), props.blend_mode);
        self.picture(&image, props.transform, &wrap);
    }

    fn begin_marked_content(&mut self, tag: &[u8], about: Option<&Dict<'_>>) {
        self.go_on();
        self.flush();
        // Layers are marked so; the other marks are about paragraphs and headings.
        let name = (tag == b"OC")
            .then(|| about?.get::<Text<'_>>("Name"))
            .flatten();
        let name = name.map(|n| escaped(&text(n.as_bytes())));
        let tag = name
            .filter(|n| !n.is_empty())
            .map(|n| format!(" id=\"{n}\""));
        self.tree.push(Kind::Mark, tag, None);
    }

    fn end_marked_content(&mut self) {
        self.flush();
        self.tree.pop(Kind::Mark);
    }
}
