// SPDX-License-Identifier: GPL-3.0-only
//! Text layout and rasterisation for text layers.
//!
//! Lines are shaped with HarfRust (an implementation of HarfBuzz shaping: kerning,
//! ligatures, mark positioning), glyph outlines come from Skrifa, and the coverage mask is
//! filled with tiny-skia. The renderer colours the mask on the GPU.
//!
//! Layout follows the convention of motion graphics tools: the layer's origin is on the
//! baseline of the first line, at its left end, centre or right end depending on the
//! justification; lines below step down by the leading (120 % of the size by default).
//!
//! The fonts are the ones the program ships (IBM Plex), so a project renders the same on
//! every system. System fonts, wrapping in a box, text animators and per-character
//! styles come with the text phase (docs/ROADMAP.md).
#![forbid(unsafe_code)]

use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{GlyphId, MetadataProvider};
use std::sync::{Arc, OnceLock};

/// Fonts available to text layers: name and file.
pub const FONTS: &[(&str, &[u8])] = &[
    (
        "IBM Plex Sans",
        include_bytes!("../../../assets/fonts/IBMPlexSans-Regular.ttf"),
    ),
    (
        "IBM Plex Sans Medium",
        include_bytes!("../../../assets/fonts/IBMPlexSans-Medium.ttf"),
    ),
    (
        "IBM Plex Sans SemiBold",
        include_bytes!("../../../assets/fonts/IBMPlexSans-SemiBold.ttf"),
    ),
    (
        "IBM Plex Mono",
        include_bytes!("../../../assets/fonts/IBMPlexMono-Regular.ttf"),
    ),
];

/// The font used when a project names one that is not available.
pub const DEFAULT_FONT: &str = "IBM Plex Sans";

/// The index in [`FONTS`] of a font name, the default font if unknown.
pub fn font_index(name: &str) -> usize {
    FONTS.iter().position(|(n, _)| *n == name).unwrap_or(0)
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Justify {
    #[default]
    Left,
    Center,
    Right,
}

impl Justify {
    pub fn from_index(i: u32) -> Justify {
        match i {
            1 => Justify::Center,
            2 => Justify::Right,
            _ => Justify::Left,
        }
    }

    pub fn index(self) -> u32 {
        match self {
            Justify::Left => 0,
            Justify::Center => 1,
            Justify::Right => 2,
        }
    }
}

/// How a text is set.
#[derive(Clone, Debug, PartialEq)]
pub struct Style {
    /// Index in [`FONTS`].
    pub font: usize,
    /// Size in pixels (the em).
    pub size: f64,
    /// Extra space after each character, in thousandths of an em.
    pub tracking: f64,
    pub justify: Justify,
    /// Distance between baselines in pixels; 0 means 120 % of the size.
    pub leading: f64,
}

impl Default for Style {
    fn default() -> Style {
        Style {
            font: 0,
            size: 96.0,
            tracking: 0.0,
            justify: Justify::Left,
            leading: 0.0,
        }
    }
}

impl Style {
    fn line_step(&self) -> f64 {
        if self.leading > 0.0 {
            self.leading
        } else {
            self.size * 1.2
        }
    }
}

struct Face {
    shaper: harfrust::Font,
    data: &'static [u8],
}

fn faces() -> &'static [Option<Face>] {
    static FACES: OnceLock<Vec<Option<Face>>> = OnceLock::new();
    FACES.get_or_init(|| {
        FONTS
            .iter()
            .map(|(_, data)| {
                let blob = harfrust::font::Blob::from(
                    Arc::new(data.to_vec()) as Arc<dyn AsRef<[u8]> + Send + Sync>
                );
                harfrust::Font::new(blob, 0).map(|shaper| Face { shaper, data })
            })
            .collect()
    })
}

/// A glyph placed in layer space: id and pen position of its origin (y down).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed {
    pub glyph: u32,
    pub x: f64,
    pub y: f64,
}

/// Shape and place every line. Positions are in pixels, y down, origin as described in
/// the crate documentation.
pub fn layout(text: &str, style: &Style) -> Vec<Placed> {
    let Some(Some(face)) = faces().get(style.font.min(FONTS.len() - 1)) else {
        return Vec::new();
    };
    let Ok(font) = skrifa::FontRef::new(face.data) else {
        return Vec::new();
    };
    let upem = f64::from(
        font.metrics(Size::unscaled(), LocationRef::default())
            .units_per_em
            .max(1),
    );
    let k = style.size / upem;
    let track = style.tracking / 1000.0 * style.size;
    let mut out = Vec::new();
    for (i, line) in text.split('\n').enumerate() {
        let line = line.trim_end_matches('\r');
        let y = i as f64 * style.line_step();
        if line.is_empty() {
            continue;
        }
        let mut buffer = harfrust::Buffer::new();
        buffer.push_str(line);
        buffer.guess_segment_properties();
        let shaper = harfrust::ShaperFont::new(&face.shaper);
        if harfrust::shape(&shaper, &mut buffer, harfrust::ShapeOptions::new()).is_err() {
            continue;
        }
        let mut pen = 0.0;
        let mut glyphs = Vec::with_capacity(buffer.len());
        for (info, pos) in buffer.glyph_infos().iter().zip(buffer.glyph_positions()) {
            glyphs.push(Placed {
                glyph: info.glyph_id,
                x: pen + f64::from(pos.x_offset) * k,
                y: y - f64::from(pos.y_offset) * k,
            });
            pen += f64::from(pos.x_advance) * k + track;
        }
        // Tracking goes between characters, not after the last one.
        let width = if glyphs.is_empty() { 0.0 } else { pen - track };
        let shift = match style.justify {
            Justify::Left => 0.0,
            Justify::Center => -width / 2.0,
            Justify::Right => -width,
        };
        out.extend(glyphs.into_iter().map(|g| Placed {
            x: g.x + shift,
            ..g
        }));
    }
    out
}

/// A coverage mask of a text: `alpha` is `width × height`, rows top to bottom. Its top
/// left corner is at `origin` in layer space (pixels at scale 1).
#[derive(Clone, Debug, PartialEq)]
pub struct Raster {
    pub width: u32,
    pub height: u32,
    pub alpha: Vec<u8>,
    pub origin: [f64; 2],
    /// Mask pixels per layer pixel.
    pub scale: f64,
}

/// Largest side of a mask; texts that would be bigger are drawn at a lower scale.
pub const MAX_SIDE: u32 = 8192;

struct Pen {
    b: tiny_skia::PathBuilder,
    x: f32,
    y: f32,
    k: f32,
}

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        self.b.move_to(self.x + x * self.k, self.y - y * self.k);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        self.b.line_to(self.x + x * self.k, self.y - y * self.k);
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        self.b.quad_to(
            self.x + cx0 * self.k,
            self.y - cy0 * self.k,
            self.x + x * self.k,
            self.y - y * self.k,
        );
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        self.b.cubic_to(
            self.x + cx0 * self.k,
            self.y - cy0 * self.k,
            self.x + cx1 * self.k,
            self.y - cy1 * self.k,
            self.x + x * self.k,
            self.y - y * self.k,
        );
    }
    fn close(&mut self) {
        self.b.close();
    }
}

/// The text's outlines as one path, at `scale` mask pixels per layer pixel.
fn outline(text: &str, style: &Style, scale: f64) -> Option<tiny_skia::Path> {
    let face = faces().get(style.font.min(FONTS.len() - 1))?.as_ref()?;
    let font = skrifa::FontRef::new(face.data).ok()?;
    let glyphs = font.outline_glyphs();
    let px = (style.size * scale) as f32;
    let mut pen = Pen {
        b: tiny_skia::PathBuilder::new(),
        x: 0.0,
        y: 0.0,
        k: 1.0,
    };
    for g in layout(text, style) {
        let Some(glyph) = glyphs.get(GlyphId::new(g.glyph)) else {
            continue;
        };
        pen.x = (g.x * scale) as f32;
        pen.y = (g.y * scale) as f32;
        let settings = DrawSettings::unhinted(Size::new(px), LocationRef::default());
        let _ = glyph.draw(settings, &mut pen);
    }
    pen.b.finish()
}

/// The outline's bounds in layer pixels: left, top, right, bottom. None for text without
/// visible glyphs.
pub fn bounds(text: &str, style: &Style) -> Option<[f64; 4]> {
    let b = outline(text, style, 1.0)?.bounds();
    Some([
        f64::from(b.left()),
        f64::from(b.top()),
        f64::from(b.right()),
        f64::from(b.bottom()),
    ])
}

/// The text's coverage at `scale` mask pixels per layer pixel. An empty raster for text
/// without visible glyphs.
pub fn rasterize(text: &str, style: &Style, scale: f64) -> Raster {
    let empty = Raster {
        width: 0,
        height: 0,
        alpha: Vec::new(),
        origin: [0.0, 0.0],
        scale,
    };
    let mut scale = scale.max(1e-3);
    let mut path = match outline(text, style, scale) {
        Some(p) => p,
        None => return empty,
    };
    let b = path.bounds();
    let longest = f64::from(b.width().max(b.height()));
    if longest + 4.0 > f64::from(MAX_SIDE) {
        scale *= (f64::from(MAX_SIDE) - 4.0) / (longest + 4.0);
        path = match outline(text, style, scale) {
            Some(p) => p,
            None => return empty,
        };
    }
    let b = path.bounds();
    // A pixel of margin on every side, aligned to whole mask pixels.
    let x0 = (b.left() - 1.0).floor();
    let y0 = (b.top() - 1.0).floor();
    let w = ((b.right() + 1.0).ceil() - x0).max(1.0) as u32;
    let h = ((b.bottom() + 1.0).ceil() - y0).max(1.0) as u32;
    let Some(mut pixmap) = tiny_skia::Pixmap::new(w, h) else {
        return empty;
    };
    let mut paint = tiny_skia::Paint::default();
    paint.set_color_rgba8(255, 255, 255, 255);
    paint.anti_alias = true;
    pixmap.fill_path(
        &path,
        &paint,
        tiny_skia::FillRule::Winding,
        tiny_skia::Transform::from_translate(-x0, -y0),
        None,
    );
    Raster {
        width: w,
        height: h,
        alpha: pixmap.data().chunks_exact(4).map(|p| p[3]).collect(),
        origin: [f64::from(x0) / scale, f64::from(y0) / scale],
        scale,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounds_hold_the_raster() {
        let style = Style::default();
        let b = bounds("Hi there", &style).expect("glyphs");
        let r = rasterize("Hi there", &style, 1.0);
        // The raster adds a pixel of margin around the outline, on whole pixels.
        assert!(
            r.origin[0] <= b[0] && b[0] - r.origin[0] <= 2.0,
            "{b:?} {:?}",
            r.origin
        );
        assert!(r.origin[1] <= b[1] && b[1] - r.origin[1] <= 2.0);
        assert!(r.origin[0] + f64::from(r.width) >= b[2]);
        assert!(r.origin[1] + f64::from(r.height) >= b[3]);
        assert!(bounds("   ", &style).is_none());
        for j in [Justify::Left, Justify::Center, Justify::Right] {
            assert_eq!(Justify::from_index(j.index()), j);
        }
    }

    #[test]
    fn every_font_loads() {
        for (i, (name, _)) in FONTS.iter().enumerate() {
            assert!(faces()[i].is_some(), "{name}");
            assert_eq!(font_index(name), i);
        }
        assert_eq!(font_index("No Such Font"), 0);
    }

    #[test]
    fn lines_and_justification() {
        let mut s = Style {
            size: 100.0,
            ..Style::default()
        };
        let left = layout("AV", &s);
        assert_eq!(left.len(), 2);
        assert_eq!(left[0].x, 0.0);
        assert_eq!(left[0].y, 0.0);
        // Kerning pulls V towards A: the pair is narrower than the two letters apart.
        let a = layout("A", &s);
        let v_alone_x = layout("AA", &s)[1].x;
        assert!(
            left[1].x < v_alone_x,
            "kerning {} vs {}",
            left[1].x,
            v_alone_x
        );
        assert_eq!(a[0].x, 0.0);
        // Second line one leading down.
        let two = layout("A\nB", &s);
        assert_eq!(two[1].y, 120.0);
        // Centred and right: the line ends around the origin.
        s.justify = Justify::Right;
        let right = layout("AV", &s);
        assert!(right[0].x < 0.0);
        s.justify = Justify::Center;
        let mid = layout("AV", &s);
        assert!((mid[0].x - right[0].x / 2.0).abs() < 1e-9);
        // Tracking adds space between characters.
        let tracked = layout(
            "AA",
            &Style {
                tracking: 100.0,
                size: 100.0,
                ..Style::default()
            },
        );
        assert!((tracked[1].x - v_alone_x - 10.0).abs() < 1e-9);
    }

    #[test]
    fn the_mask_covers_the_glyphs() {
        let s = Style {
            size: 80.0,
            ..Style::default()
        };
        let r = rasterize("Hi", &s, 1.0);
        assert!(r.width > 40 && r.height > 50, "{}×{}", r.width, r.height);
        // The text sits above the baseline: the mask starts at the cap height.
        assert!(r.origin[1] < -50.0 && r.origin[1] > -70.0, "{:?}", r.origin);
        let solid = r.alpha.iter().filter(|a| **a == 255).count();
        let edge = r.alpha.iter().filter(|a| **a > 0 && **a < 255).count();
        assert!(solid > 500 && edge > 50, "solid {solid}, edge {edge}");
        // Twice the scale: twice the size, the same place.
        let r2 = rasterize("Hi", &s, 2.0);
        assert!((f64::from(r2.width) / f64::from(r.width) - 2.0).abs() < 0.1);
        // The same place, up to the one-mask-pixel margin, which shrinks with the scale.
        assert!((r2.origin[1] - r.origin[1]).abs() <= 1.0 + 0.5);
        assert_eq!(rasterize("", &s, 1.0).width, 0);
        assert_eq!(rasterize("   ", &s, 1.0).width, 0);
    }

    #[test]
    fn huge_text_is_drawn_smaller_rather_than_not_at_all() {
        let s = Style {
            size: 4000.0,
            ..Style::default()
        };
        let r = rasterize("WWWW", &s, 4.0);
        assert!(r.width <= MAX_SIDE && r.height <= MAX_SIDE);
        assert!(r.scale < 4.0);
    }

    #[test]
    fn cyrillic_is_set() {
        let r = rasterize("Привет", &Style::default(), 1.0);
        assert!(r.width > 200, "{}", r.width);
    }
}
