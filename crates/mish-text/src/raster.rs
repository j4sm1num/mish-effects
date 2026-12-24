// SPDX-License-Identifier: GPL-3.0-only
//! The coverage of a text: its outlines from the fonts, filled with tiny-skia.

use crate::{Laid, Style, layout};
use skrifa::instance::{LocationRef, Size};
use skrifa::outline::{DrawSettings, OutlinePen};
use skrifa::{GlyphId, MetadataProvider};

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

/// Draws a glyph with its origin at `x`, `y`, `y` down.
struct Pen {
    b: tiny_skia::PathBuilder,
    x: f32,
    y: f32,
    kx: f32,
    ky: f32,
    skew: f32,
}

impl Pen {
    fn at(&self, x: f32, y: f32) -> (f32, f32) {
        (self.x + (x + y * self.skew) * self.kx, self.y - y * self.ky)
    }
}

impl OutlinePen for Pen {
    fn move_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.at(x, y);
        self.b.move_to(x, y);
    }
    fn line_to(&mut self, x: f32, y: f32) {
        let (x, y) = self.at(x, y);
        self.b.line_to(x, y);
    }
    fn quad_to(&mut self, cx0: f32, cy0: f32, x: f32, y: f32) {
        let ((ax, ay), (x, y)) = (self.at(cx0, cy0), self.at(x, y));
        self.b.quad_to(ax, ay, x, y);
    }
    fn curve_to(&mut self, cx0: f32, cy0: f32, cx1: f32, cy1: f32, x: f32, y: f32) {
        let ((ax, ay), (bx, by), (x, y)) = (self.at(cx0, cy0), self.at(cx1, cy1), self.at(x, y));
        self.b.cubic_to(ax, ay, bx, by, x, y);
    }
    fn close(&mut self) {
        self.b.close();
    }
}

/// The text's outlines as one path, at `scale` mask pixels per layer pixel.
fn outline(laid: &Laid, style: &Style, scale: f64) -> Option<tiny_skia::Path> {
    let faces: Vec<_> = laid
        .faces
        .iter()
        .map(|f| {
            let font = skrifa::FontRef::from_index(f.data.data.as_ref(), f.data.index).ok()?;
            Some((font.outline_glyphs(), f))
        })
        .collect();
    let px = (style.size * scale) as f32;
    let mut pen = Pen {
        b: tiny_skia::PathBuilder::new(),
        x: 0.0,
        y: 0.0,
        kx: style.stretch[0] as f32,
        ky: style.stretch[1] as f32,
        skew: 0.0,
    };
    for g in &laid.glyphs {
        let Some(Some((glyphs, face))) = faces.get(g.face) else {
            continue;
        };
        let Some(glyph) = glyphs.get(GlyphId::new(g.glyph)) else {
            continue;
        };
        pen.x = (g.x * scale) as f32;
        pen.y = (g.y * scale) as f32;
        pen.skew = face.skew as f32;
        let settings = DrawSettings::unhinted(Size::new(px), LocationRef::new(&face.coords));
        let _ = glyph.draw(settings, &mut pen);
    }
    pen.b.finish()
}

/// The outline's bounds in layer pixels: left, top, right, bottom. None for text without
/// visible glyphs.
pub fn bounds(text: &str, style: &Style) -> Option<[f64; 4]> {
    let b = outline(&layout(text, style), style, 1.0)?.bounds();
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
    let laid = layout(text, style);
    let mut path = match outline(&laid, style, scale) {
        Some(p) => p,
        None => return empty,
    };
    let b = path.bounds();
    let longest = f64::from(b.width().max(b.height()));
    if longest + 4.0 > f64::from(MAX_SIDE) {
        scale *= (f64::from(MAX_SIDE) - 4.0) / (longest + 4.0);
        path = match outline(&laid, style, scale) {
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
