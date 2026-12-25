// SPDX-License-Identifier: GPL-3.0-only
//! A text as a picture of its own, without the renderer, for lists and previews.

use crate::{Style, outlines};
use mish_vector::kurbo::{BezPath, PathEl, Point};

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

/// The letters as a path, at `scale` mask pixels per layer pixel.
fn path(letters: &BezPath, scale: f64) -> Option<tiny_skia::Path> {
    let at = |p: Point| ((p.x * scale) as f32, (p.y * scale) as f32);
    let mut out = tiny_skia::PathBuilder::new();
    for el in letters.elements() {
        match *el {
            PathEl::MoveTo(p) => {
                let (x, y) = at(p);
                out.move_to(x, y);
            }
            PathEl::LineTo(p) => {
                let (x, y) = at(p);
                out.line_to(x, y);
            }
            PathEl::QuadTo(a, p) => {
                let ((ax, ay), (x, y)) = (at(a), at(p));
                out.quad_to(ax, ay, x, y);
            }
            PathEl::CurveTo(a, b, p) => {
                let ((ax, ay), (bx, by), (x, y)) = (at(a), at(b), at(p));
                out.cubic_to(ax, ay, bx, by, x, y);
            }
            PathEl::ClosePath => out.close(),
        }
    }
    out.finish()
}

/// The outline's bounds in layer pixels: left, top, right, bottom. None for text without
/// visible glyphs.
pub fn bounds(text: &str, style: &Style) -> Option<[f64; 4]> {
    let all = outlines(text, style, &[], 1.0);
    let letters = all.iter().filter_map(|o| Some(o.letters.as_ref()?.bounds));
    let b = letters.reduce(|a, b| a.union(b))?;
    Some([b.x0, b.y0, b.x1, b.y1])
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
    let all = outlines(text, style, &[], 1.0);
    let mut letters = BezPath::new();
    for part in all.iter().filter_map(|o| o.letters.as_ref()) {
        letters.extend(part.path.iter());
    }
    let Some(mut drawn) = path(&letters, scale) else {
        return empty;
    };
    let b = drawn.bounds();
    let longest = f64::from(b.width().max(b.height()));
    if longest + 4.0 > f64::from(MAX_SIDE) {
        scale *= (f64::from(MAX_SIDE) - 4.0) / (longest + 4.0);
        let Some(smaller) = path(&letters, scale) else {
            return empty;
        };
        drawn = smaller;
    }
    let b = drawn.bounds();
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
        &drawn,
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
