// SPDX-License-Identifier: GPL-3.0-only
//! Letters with colours of their own, emoji above all.
//!
//! Fonts have them in two ways: as pictures of a few sizes (macOS, older fonts of Linux), or as
//! areas filled with colours and gradients one above the other (Windows, newer fonts of Linux).
//! Either way there is a picture in the end, somewhat larger than it will be seen, which the
//! renderer puts in its place. Colours are mixed in sRGB, as those who draw such fonts expect.

use crate::Face;
use crate::outline::letter;
use crate::raster::path;
use mish_vector::kurbo::{Affine, BezPath, Point, Rect, Shape as _};
use skrifa::bitmap::{BitmapData, BitmapGlyph, Origin};
use skrifa::color::{Brush, ColorPainter, CompositeMode, Extend, Transform};
use skrifa::instance::{LocationRef, Size};
use skrifa::raw::TableProvider;
use skrifa::raw::types::BoundingBox;
use skrifa::{FontRef, GlyphId, MetadataProvider, Tag};
use std::sync::{Arc, Mutex, PoisonError};
use tiny_skia as sk;

/// The longest side of a picture that is drawn. What is larger is seen a little soft.
const LONGEST: f64 = 2048.0;
/// The steps a letter can have. No font is near that.
const MOST_STEPS: usize = 20_000;
/// The number that stands for the colour of the text instead of one of the font.
const TEXT_COLOR: u16 = 0xFFFF;
/// Pictures are kept up to this many bytes.
const KEEP: usize = 64 << 20;

/// A letter as its font has it in colours.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    /// Red, green, blue and alpha of each pixel, premultiplied, in sRGB, from the top left.
    pub rgba: Vec<u8>,
    /// From its pixels to parts of an em, y down, from the origin of the letter.
    pub to_em: Affine,
}

/// A letter in colours where it stands in a text.
#[derive(Clone, Debug)]
pub struct Colored {
    face: Face,
    glyph: u32,
    source: Source,
    /// Its origin in the layer.
    pub at: [f64; 2],
    /// How large its em is, across and down.
    pub em: [f64; 2],
    /// The box it fills in the layer.
    pub bounds: Rect,
}

impl PartialEq for Colored {
    fn eq(&self, o: &Colored) -> bool {
        let own = |c: &Colored| (c.glyph, c.at, c.em);
        self.face == o.face && own(self) == own(o)
    }
}

/// Where the colours of a letter come from.
#[derive(Clone, Debug)]
pub(crate) enum Source {
    Drawn(Arc<Drawing>),
    /// A picture of the font, of another letter if it only turns that one around.
    Strike {
        glyph: u32,
        mirrored: bool,
    },
}

/// The steps that draw a letter, in units of its font, y down.
#[derive(Debug, Default)]
pub(crate) struct Drawing {
    steps: Vec<Step>,
    /// Something in it has the colour of the text.
    takes_color: bool,
    units: f64,
}

#[derive(Debug)]
enum Step {
    Clip(BezPath),
    Unclip,
    Fill(Paint, Affine),
    Layer,
    Merge(CompositeMode),
}

type Stops = Vec<(f32, [f32; 4], bool)>;

#[derive(Debug)]
enum Paint {
    /// A colour of the font, or the one of the text with this much of its alpha.
    Color([f32; 4], bool),
    Linear(Point, Point, Stops, Extend),
    Radial(Circle, Circle, Stops, Extend),
    Sweep(Point, [f32; 2], Stops, Extend),
}

/// What is found of a letter in colours: where it comes from, and the box it fills in parts of
/// an em, y down.
pub(crate) fn find(font: &FontRef<'_>, face: &Face, glyph: u32) -> Option<(Source, Rect)> {
    let id = GlyphId::new(glyph);
    if let Some(found) = font.color_glyphs().get(id) {
        let units = f64::from(font.head().ok()?.units_per_em().max(1));
        let at = LocationRef::new(&face.coords);
        let mut painter = Painter::new(font, face);
        // A letter that breaks off in the middle is not shown at all.
        found.paint(at, &mut painter).ok()?;
        let area = match found.bounding_box(at, Size::unscaled()) {
            Some(b) => rect(b),
            None => painter.area?,
        };
        let steps = painter.steps;
        let drawing = Drawing {
            steps,
            takes_color: painter.takes_color,
            units,
        };
        let area = area.scale_from_origin(1.0 / units);
        let there = area.is_finite() && area.area() > 0.0;
        return there.then(|| (Source::Drawn(Arc::new(drawing)), area));
    }
    let (glyph, mirrored) = strike_of(font, glyph);
    let picture = strike(font, glyph, f64::INFINITY)?;
    let mut area = area_of(font, &picture)?;
    if mirrored {
        area = turned(font, glyph)?.transform_rect_bbox(area);
    }
    Some((Source::Strike { glyph, mirrored }, area))
}

/// If a font has letters in colours at all.
pub(crate) fn has_any(font: &FontRef<'_>) -> bool {
    let tables = [b"COLR", b"sbix", b"CBDT"];
    tables
        .iter()
        .any(|t| font.table_data(Tag::new(t)).is_some())
}

/// The letter whose picture is shown for this one, and if it is turned around: fonts of macOS
/// have people that look the other way by naming those they are made from.
fn strike_of(font: &FontRef<'_>, glyph: u32) -> (u32, bool) {
    let other = || {
        let strikes = font.sbix().ok()?;
        let last = strikes.strikes().iter().flatten().last()?;
        let data = last.glyph_data(GlyphId::new(glyph)).ok()??;
        let mirrored = match &data.graphic_type().to_be_bytes() {
            b"flip" => true,
            b"dupe" => false,
            _ => return None,
        };
        let [a, b] = *data.data().first_chunk::<2>()?;
        Some((u16::from_be_bytes([a, b]).into(), mirrored))
    };
    other().unwrap_or((glyph, false))
}

/// The picture for a size of so many pixels to an em: the next larger one there is.
fn strike<'a>(font: &FontRef<'a>, glyph: u32, px: f64) -> Option<BitmapGlyph<'a>> {
    let size = match px.is_finite() {
        true => Size::new(px as f32),
        false => Size::unscaled(),
    };
    let found = font
        .bitmap_strikes()
        .glyph_for_size(size, GlyphId::new(glyph))?;
    // Those in black and white are for screens of long ago; the outline is better.
    let colored = !matches!(found.data, BitmapData::Mask(_));
    let there = found.width > 0 && found.height > 0 && found.ppem_x > 0.0 && found.ppem_y > 0.0;
    (colored && there).then_some(found)
}

/// The box that a picture fills, in parts of an em, y down.
fn area_of(font: &FontRef<'_>, g: &BitmapGlyph<'_>) -> Option<Rect> {
    let units = f64::from(font.head().ok()?.units_per_em().max(1));
    let along = |outer: f32, inner: f32, ppem: f32| {
        f64::from(outer) / units + f64::from(inner) / f64::from(ppem)
    };
    let x = along(g.bearing_x, g.inner_bearing_x, g.ppem_x);
    let y = along(g.bearing_y, g.inner_bearing_y, g.ppem_y);
    let w = f64::from(g.width) / f64::from(g.ppem_x);
    let h = f64::from(g.height) / f64::from(g.ppem_y);
    let top = match g.placement_origin {
        Origin::TopLeft => -y,
        Origin::BottomLeft => -y - h,
    };
    Some(Rect::new(x, top, x + w, top + h))
}

/// Turns a letter around within the room that it takes.
fn turned(font: &FontRef<'_>, glyph: u32) -> Option<Affine> {
    let units = f64::from(font.head().ok()?.units_per_em().max(1));
    let metrics = font.glyph_metrics(Size::unscaled(), LocationRef::default());
    let wide = f64::from(metrics.advance_width(GlyphId::new(glyph))?) / units;
    Some(Affine::new([-1.0, 0.0, 0.0, 1.0, wide, 0.0]))
}

fn rect(b: BoundingBox<f32>) -> Rect {
    let [x0, y0, x1, y1] = [b.x_min, b.y_min, b.x_max, b.y_max].map(f64::from);
    Rect::new(x0, -y1, x1, -y0)
}

/// Writes down what a font says about a letter.
struct Painter<'a> {
    font: &'a FontRef<'a>,
    face: &'a Face,
    colors: Vec<[f32; 4]>,
    steps: Vec<Step>,
    maps: Vec<Affine>,
    /// The boxes of the areas that are painted in.
    clips: Vec<Rect>,
    area: Option<Rect>,
    layers: Vec<CompositeMode>,
    takes_color: bool,
}

impl<'a> Painter<'a> {
    fn new(font: &'a FontRef<'a>, face: &'a Face) -> Painter<'a> {
        let all = font.color_palettes();
        let first = all.get(0);
        let colors = first.iter().flat_map(|p| p.colors());
        let colors =
            colors.map(|c| [c.red(), c.green(), c.blue(), c.alpha()].map(|v| f32::from(v) / 255.0));
        Painter {
            font,
            face,
            colors: colors.collect(),
            steps: Vec::new(),
            maps: vec![Affine::IDENTITY],
            clips: Vec::new(),
            area: None,
            layers: Vec::new(),
            takes_color: false,
        }
    }

    fn map(&self) -> Affine {
        self.maps.last().copied().unwrap_or_default()
    }

    fn step(&mut self, step: Step) {
        if self.steps.len() < MOST_STEPS {
            self.steps.push(step);
        }
    }

    fn clip(&mut self, path: BezPath) {
        let own = path.bounding_box();
        let within = self.clips.last().map_or(own, |c| c.intersect(own));
        self.clips.push(within);
        self.step(Step::Clip(path));
    }

    /// The colour with this number, and if it is the one of the text.
    fn color(&mut self, index: u16, alpha: f32) -> ([f32; 4], bool) {
        if index == TEXT_COLOR {
            self.takes_color = true;
            return ([1.0, 1.0, 1.0, alpha], true);
        }
        let [r, g, b, a] = self
            .colors
            .get(usize::from(index))
            .copied()
            .unwrap_or_default();
        ([r, g, b, a * alpha], false)
    }
}

/// y down, as everything here.
fn point(p: skrifa::raw::types::Point<f32>) -> Point {
    Point::new(p.x.into(), (-p.y).into())
}

impl ColorPainter for Painter<'_> {
    fn push_transform(&mut self, t: Transform) {
        let [xx, yx, xy, yy, dx, dy] = [t.xx, t.yx, t.xy, t.yy, t.dx, t.dy].map(f64::from);
        let own = Affine::new([xx, -yx, -xy, yy, dx, -dy]);
        self.maps.push(self.map() * own);
    }

    fn pop_transform(&mut self) {
        self.maps.pop();
    }

    fn push_clip_glyph(&mut self, glyph: GlyphId) {
        let path = letter(self.font, self.face, glyph.to_u32());
        self.clip(self.map() * path);
    }

    fn push_clip_box(&mut self, b: BoundingBox<f32>) {
        self.clip(self.map() * rect(b).to_path(0.1));
    }

    fn pop_clip(&mut self) {
        self.clips.pop();
        self.step(Step::Unclip);
    }

    fn fill(&mut self, brush: Brush<'_>) {
        let mut stops = |all: &[skrifa::color::ColorStop]| -> Stops {
            let each = all.iter().map(|s| {
                let (color, text) = self.color(s.palette_index, s.alpha);
                (s.offset, color, text)
            });
            each.collect()
        };
        let paint = match brush {
            Brush::Solid {
                palette_index,
                alpha,
            } => {
                let (color, text) = self.color(palette_index, alpha);
                Paint::Color(color, text)
            }
            Brush::LinearGradient {
                p0,
                p1,
                color_stops,
                extend,
            } => Paint::Linear(point(p0), point(p1), stops(color_stops), extend),
            Brush::RadialGradient {
                c0,
                r0,
                c1,
                r1,
                color_stops,
                extend,
            } => Paint::Radial(
                (point(c0), r0.into()),
                (point(c1), r1.into()),
                stops(color_stops),
                extend,
            ),
            Brush::SweepGradient {
                c0,
                start_angle,
                end_angle,
                color_stops,
                extend,
            } => Paint::Sweep(
                point(c0),
                [start_angle, end_angle],
                stops(color_stops),
                extend,
            ),
        };
        if let Some(clip) = self.clips.last().filter(|c| c.area() > 0.0) {
            self.area = Some(self.area.map_or(*clip, |a| a.union(*clip)));
        }
        let map = self.map();
        self.step(Step::Fill(paint, map));
    }

    fn push_layer(&mut self, mode: CompositeMode) {
        self.layers.push(mode);
        self.step(Step::Layer);
    }

    fn pop_layer(&mut self) {
        let mode = self.layers.pop().unwrap_or_default();
        self.step(Step::Merge(mode));
    }
}

fn blend(mode: CompositeMode) -> sk::BlendMode {
    use sk::BlendMode as B;
    match mode {
        CompositeMode::Clear => B::Clear,
        CompositeMode::Src => B::Source,
        CompositeMode::Dest => B::Destination,
        CompositeMode::DestOver => B::DestinationOver,
        CompositeMode::SrcIn => B::SourceIn,
        CompositeMode::DestIn => B::DestinationIn,
        CompositeMode::SrcOut => B::SourceOut,
        CompositeMode::DestOut => B::DestinationOut,
        CompositeMode::SrcAtop => B::SourceAtop,
        CompositeMode::DestAtop => B::DestinationAtop,
        CompositeMode::Xor => B::Xor,
        CompositeMode::Plus => B::Plus,
        CompositeMode::Screen => B::Screen,
        CompositeMode::Overlay => B::Overlay,
        CompositeMode::Darken => B::Darken,
        CompositeMode::Lighten => B::Lighten,
        CompositeMode::ColorDodge => B::ColorDodge,
        CompositeMode::ColorBurn => B::ColorBurn,
        CompositeMode::HardLight => B::HardLight,
        CompositeMode::SoftLight => B::SoftLight,
        CompositeMode::Difference => B::Difference,
        CompositeMode::Exclusion => B::Exclusion,
        CompositeMode::Multiply => B::Multiply,
        CompositeMode::HslHue => B::Hue,
        CompositeMode::HslSaturation => B::Saturation,
        CompositeMode::HslColor => B::Color,
        CompositeMode::HslLuminosity => B::Luminosity,
        _ => B::SourceOver,
    }
}

fn spread(extend: Extend) -> sk::SpreadMode {
    match extend {
        Extend::Repeat => sk::SpreadMode::Repeat,
        Extend::Reflect => sk::SpreadMode::Reflect,
        _ => sk::SpreadMode::Pad,
    }
}

fn affine(m: Affine) -> sk::Transform {
    let [a, b, c, d, e, f] = m.as_coeffs().map(|v| v as f32);
    sk::Transform::from_row(a, b, c, d, e, f)
}

/// Between two colours at `t` of the way.
fn mix(a: [f32; 4], b: [f32; 4], t: f32) -> [f32; 4] {
    [0, 1, 2, 3].map(|i| a[i] + (b[i] - a[i]) * t)
}

/// A circle that a gradient begins or ends at.
type Circle = (Point, f64);

/// The colours of a gradient by their places.
type Colors = Vec<(f32, [f32; 4])>;

/// A gradient between two circles, begun where the first one has no size if it would be less
/// than nothing before that.
fn from_nothing(
    mut a: Circle,
    mut b: Circle,
    mut stops: Colors,
) -> Option<(Circle, Circle, Colors)> {
    let turned = b.1 < 0.0;
    if turned {
        (a, b) = (b, a);
        stops.reverse();
        stops.iter_mut().for_each(|s| s.0 = 1.0 - s.0);
    }
    if b.1 < 0.0 {
        return None;
    }
    if a.1 < 0.0 {
        let start = (-a.1 / (b.1 - a.1)) as f32;
        let i = stops.partition_point(|s| s.0 <= start);
        let first = match (i.checked_sub(1).map(|i| stops[i]), stops.get(i)) {
            (Some(p), Some(n)) => mix(p.1, n.1, (start - p.0) / (n.0 - p.0)),
            (Some(p), None) => p.1,
            (None, Some(n)) => n.1,
            (None, None) => return None,
        };
        stops.drain(..i);
        stops.insert(0, (start, first));
        let rest = (1.0 - start).max(1e-6);
        stops.iter_mut().for_each(|s| s.0 = (s.0 - start) / rest);
        a = (a.0.lerp(b.0, start.into()), 0.0);
    }
    if turned {
        // It is drawn from the first to the second either way.
        (a, b) = (b, a);
        stops.reverse();
        stops.iter_mut().for_each(|s| s.0 = 1.0 - s.0);
    }
    Some((a, b, stops))
}

impl Paint {
    /// `text` is the colour of the text.
    fn shader(&self, text: [f32; 4], map: Affine) -> Option<sk::Shader<'static>> {
        let color = |(c, own): (&[f32; 4], bool)| match own {
            true => [text[0], text[1], text[2], text[3] * c[3]],
            false => *c,
        };
        let sk_color = |[r, g, b, a]: [f32; 4]| {
            let [r, g, b, a] = [r, g, b, a].map(|v| v.clamp(0.0, 1.0));
            sk::Color::from_rgba(r, g, b, a).unwrap_or(sk::Color::TRANSPARENT)
        };
        let plain = |all: &Stops| -> Colors {
            let each = all.iter().map(|(at, c, own)| (*at, color((c, *own))));
            each.collect()
        };
        let stops = |all: Colors| {
            let each = all.into_iter();
            let each = each.map(|(at, c)| sk::GradientStop::new(at, sk_color(c)));
            each.collect::<Vec<_>>()
        };
        let at = |p: Point| sk::Point::from_xy(p.x as f32, p.y as f32);
        let map = affine(map);
        match self {
            Paint::Color(c, own) => Some(sk::Shader::SolidColor(sk_color(color((c, *own))))),
            Paint::Linear(a, b, all, extend) => {
                let all = stops(plain(all));
                sk::LinearGradient::new(at(*a), at(*b), all, spread(*extend), map)
            }
            Paint::Radial(a, b, all, extend) => {
                let (a, b, all) = from_nothing(*a, *b, plain(all))?;
                let (r0, r1) = (a.1 as f32, b.1 as f32);
                let mode = spread(*extend);
                sk::RadialGradient::new(at(a.0), r0, at(b.0), r1, stops(all), mode, map)
            }
            Paint::Sweep(center, [from, to], all, extend) => {
                let mut all = plain(all);
                let (mut from, mut to) = (*from, *to);
                if from > to {
                    (from, to) = (to, from);
                    all.reverse();
                    all.iter_mut().for_each(|s| s.0 = 1.0 - s.0);
                }
                sk::SweepGradient::new(at(*center), from, to, stops(all), spread(*extend), map)
            }
        }
    }
}

/// Areas to paint in, each within the one before.
struct Clips {
    size: [u32; 2],
    all: Vec<sk::Path>,
}

impl Clips {
    /// What is within the first `n` of them; None for everything.
    fn mask(&self, n: usize) -> Option<sk::Mask> {
        let (first, rest) = self.all.get(..n)?.split_first()?;
        let mut mask = sk::Mask::new(self.size[0], self.size[1])?;
        let (rule, still) = (sk::FillRule::Winding, sk::Transform::identity());
        mask.fill_path(first, rule, true, still);
        for path in rest {
            mask.intersect_path(path, rule, true, still);
        }
        Some(mask)
    }
}

impl Drawing {
    /// The letter with `px` pixels to an em; `area` of the em is seen.
    fn picture(&self, area: Rect, px: f64, text: [f32; 4]) -> Option<Picture> {
        // A pixel around it for the soft edge.
        let fits = (LONGEST - 2.0) / area.width().max(area.height());
        let px = px.min(fits);
        let [w, h] = [area.width(), area.height()].map(|v| (v * px).ceil() as u32 + 2);
        let from_em =
            Affine::translate((1.0 - area.x0 * px, 1.0 - area.y0 * px)) * Affine::scale(px);
        let map = from_em * Affine::scale(1.0 / self.units);
        let whole = sk::Rect::from_xywh(0.0, 0.0, w as f32, h as f32)?;
        let whole = sk::PathBuilder::from_rect(whole);
        let nowhere = sk::PathBuilder::from_rect(sk::Rect::from_xywh(-9.0, -9.0, 1.0, 1.0)?);
        let mut clips = Clips {
            size: [w, h],
            all: Vec::new(),
        };
        let mut layers = vec![sk::Pixmap::new(w, h)?];
        for step in &self.steps {
            match step {
                Step::Clip(own) => {
                    let own = path(&(map * own), 1.0);
                    // One without an area lets nothing through.
                    clips.all.push(own.unwrap_or(nowhere.clone()));
                }
                Step::Unclip => {
                    clips.all.pop();
                }
                Step::Fill(paint, own) => {
                    let Some(shader) = paint.shader(text, map * *own) else {
                        continue;
                    };
                    let paint = sk::Paint {
                        shader,
                        anti_alias: true,
                        ..sk::Paint::default()
                    };
                    let area = clips.all.last().unwrap_or(&whole);
                    let within = clips.mask(clips.all.len().saturating_sub(1));
                    let still = sk::Transform::identity();
                    let rule = sk::FillRule::Winding;
                    let on = layers.last_mut()?;
                    on.fill_path(area, &paint, rule, still, within.as_ref());
                }
                Step::Layer => layers.push(sk::Pixmap::new(w, h)?),
                Step::Merge(mode) => {
                    if layers.len() < 2 {
                        continue;
                    }
                    let top = layers.pop()?;
                    let paint = sk::PixmapPaint {
                        blend_mode: blend(*mode),
                        ..sk::PixmapPaint::default()
                    };
                    let within = clips.mask(clips.all.len());
                    let still = sk::Transform::identity();
                    let on = layers.last_mut()?;
                    on.draw_pixmap(0, 0, top.as_ref(), &paint, still, within.as_ref());
                }
            }
        }
        Some(Picture {
            width: w,
            height: h,
            rgba: layers.into_iter().next()?.take(),
            to_em: from_em.inverse(),
        })
    }
}

/// What a picture is kept for.
#[derive(Clone, PartialEq)]
struct Asked {
    face: Face,
    glyph: u32,
    px: u64,
    color: Option<[u32; 4]>,
}

/// The one that was used last is the last.
static KNOWN: Mutex<Vec<(Asked, Arc<Picture>)>> = Mutex::new(Vec::new());

impl Colored {
    pub(crate) fn new(
        face: &Face,
        glyph: u32,
        (source, area): &(Source, Rect),
        at: [f64; 2],
        em: [f64; 2],
    ) -> Colored {
        let place = Affine::translate((at[0], at[1])) * Affine::scale_non_uniform(em[0], em[1]);
        Colored {
            face: face.clone(),
            glyph,
            source: source.clone(),
            at,
            em,
            bounds: place.transform_rect_bbox(*area),
        }
    }

    /// The letter as a picture that is not smaller than `px` pixels to an em, if the font has
    /// one so large. `color` is the colour of the text, red, green, blue and alpha as in a
    /// project, which some letters have parts in.
    pub fn picture(&self, px: f64, color: [f64; 4]) -> Option<Arc<Picture>> {
        // In steps, so that a letter that grows is not drawn anew with every frame.
        let px = px.clamp(1.0, LONGEST).log2().ceil().exp2();
        let takes = matches!(&self.source, Source::Drawn(d) if d.takes_color);
        let color = color.map(|v| v as f32);
        let asked = Asked {
            face: self.face.clone(),
            glyph: self.glyph,
            px: px.to_bits(),
            color: takes.then(|| color.map(f32::to_bits)),
        };
        let known = || KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
        {
            let mut all = known();
            if let Some(i) = all.iter().position(|(a, _)| *a == asked) {
                let hit = all.remove(i);
                let made = hit.1.clone();
                all.push(hit);
                return Some(made);
            }
        }
        let made = Arc::new(self.make(px, color)?);
        let mut all = known();
        all.push((asked, made.clone()));
        let mut bytes: usize = all.iter().map(|(_, p)| p.rgba.len()).sum();
        while all.len() > 1 && bytes > KEEP {
            bytes -= all.remove(0).1.rgba.len();
        }
        Some(made)
    }

    fn make(&self, px: f64, color: [f32; 4]) -> Option<Picture> {
        let place = Affine::translate((self.at[0], self.at[1]))
            * Affine::scale_non_uniform(self.em[0], self.em[1]);
        let (glyph, mirrored) = match &self.source {
            Source::Drawn(d) => {
                let area = place.inverse().transform_rect_bbox(self.bounds);
                // Twice as large as it is seen: its edges are only drawn in quarters.
                return d.picture(area, 2.0 * px, color);
            }
            Source::Strike { glyph, mirrored } => (*glyph, *mirrored),
        };
        let data = &self.face.data;
        let font = FontRef::from_index(data.data.as_ref(), data.index).ok()?;
        let g = strike(&font, glyph, px)?;
        let area = area_of(&font, &g)?;
        let (width, height, rgba) = match g.data {
            BitmapData::Png(png) => {
                let p = sk::Pixmap::decode_png(png).ok()?;
                (p.width(), p.height(), p.take())
            }
            BitmapData::Bgra(all) => {
                let long = 4 * g.width as usize * g.height as usize;
                let mut all = all.get(..long)?.to_vec();
                all.chunks_exact_mut(4).for_each(|p| p.swap(0, 2));
                (g.width, g.height, all)
            }
            BitmapData::Mask(_) => return None,
        };
        let size = (
            area.width() / f64::from(width),
            area.height() / f64::from(height),
        );
        let mut to_em =
            Affine::translate((area.x0, area.y0)) * Affine::scale_non_uniform(size.0, size.1);
        if mirrored {
            to_em = turned(&font, glyph)? * to_em;
        }
        Some(Picture {
            width,
            height,
            rgba,
            to_em,
        })
    }

    /// From the pixels of its picture to the layer.
    pub fn place(&self, p: &Picture) -> Affine {
        Affine::translate((self.at[0], self.at[1]))
            * Affine::scale_non_uniform(self.em[0], self.em[1])
            * p.to_em
    }

    pub(crate) fn weight(&self) -> usize {
        match &self.source {
            Source::Drawn(d) => 1 + d.steps.len(),
            Source::Strike { .. } => 1,
        }
    }
}
