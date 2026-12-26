// SPDX-License-Identifier: GPL-3.0-only
//! The pictures of the themes for holidays, for pride and of the loud ones: a row of figures in the title
//! bar, where nothing else is, and a band along its lower edge. They are our own drawings,
//! `assets/themes/*.svg`, rasterised at the pixels of the screen like the icons.

use super::Theme;
use egui::{Color32, ColorImage, Painter, Rect, TextureHandle, TextureOptions, Vec2, pos2};
use std::collections::HashMap;

/// The figures are drawn in places of this many points, the ones that say most at the right:
/// with less room there are fewer of them, and none is cut.
const PLACE: f32 = 40.0;
/// How many places there are, and how high they are.
const PLACES: f32 = 6.0;
const HIGH: f32 = 32.0;
/// The height of the band. Menus and buttons are above it.
const BAND: f32 = 6.0;

/// The drawings of one theme.
#[derive(Clone, Copy, Debug)]
pub struct Decor {
    figures: &'static str,
    /// One piece of the band; they follow each other without a seam.
    band: &'static str,
}

macro_rules! decor {
    ($file:literal) => {
        Some(Decor {
            figures: include_str!(concat!("../../../../assets/themes/", $file, ".svg")),
            band: include_str!(concat!("../../../../assets/themes/", $file, "-band.svg")),
        })
    };
}

impl Theme {
    pub fn decor(self) -> Option<Decor> {
        match self {
            Theme::NewYear => decor!("new-year"),
            Theme::Valentine => decor!("valentine"),
            Theme::Mimosa => decor!("mimosa"),
            Theme::Halloween => decor!("halloween"),
            Theme::Serbia => decor!("serbia"),
            Theme::Pakistan => decor!("pakistan"),
            Theme::India => decor!("india"),
            Theme::Ukraine => decor!("ukraine"),
            Theme::Pride => decor!("pride"),
            Theme::Lesbian => decor!("lesbian"),
            Theme::Gay => decor!("gay"),
            Theme::Bisexual => decor!("bisexual"),
            Theme::Transgender => decor!("transgender"),
            Theme::Pansexual => decor!("pansexual"),
            Theme::Nonbinary => decor!("nonbinary"),
            Theme::Asexual => decor!("asexual"),
            Theme::Feminism => decor!("feminism"),
            Theme::LunarNewYear => decor!("lunar-new-year"),
            Theme::Zine => decor!("zine"),
            Theme::SafetyPin => decor!("safety-pin"),
            Theme::Acid => decor!("acid"),
            _ => None,
        }
    }
}

/// Textures by the drawing and its height in pixels.
#[derive(Clone, Default)]
struct Cache(HashMap<(&'static str, u32), TextureHandle>);

/// A drawing as high as `height` points, and how wide it is then.
fn texture(
    p: &Painter,
    svg: &'static str,
    height: f32,
    wrap: bool,
) -> Option<(TextureHandle, f32)> {
    let px = (height * p.pixels_per_point()).round().max(1.0) as u32;
    let slot = egui::Id::unique("mish-theme-decor");
    let ctx = p.ctx();
    let known = ctx.data_mut(|d| {
        let all = d.get_temp_mut_or_default::<Cache>(slot);
        all.0.get(&(svg, px)).cloned()
    });
    // Not inside `data_mut`: loading a texture locks the context again.
    let texture = match known {
        Some(t) => t,
        None => {
            let how = match wrap {
                true => TextureOptions::LINEAR_REPEAT,
                false => TextureOptions::LINEAR,
            };
            let t = ctx.load_texture("decor", rasterize(svg, px)?, how);
            let kept = t.clone();
            ctx.data_mut(|d| {
                let all = d.get_temp_mut_or_default::<Cache>(slot);
                all.0.insert((svg, px), kept);
            });
            t
        }
    };
    let [w, h] = texture.resolution().map(|v| v as f32);
    Some((texture, height * w / h))
}

fn rasterize(svg: &str, height: u32) -> Option<ColorImage> {
    use resvg::{tiny_skia, usvg};
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default(), &usvg::Resolvers::default());
    let tree = tree.ok()?;
    let scale = height as f32 / tree.size().height();
    // A piece of a band has to be whole pixels wide, or there would be seams.
    let width = (tree.size().width() * scale).round().max(1.0) as u32;
    let mut pixmap = tiny_skia::Pixmap::new(width, height)?;
    let across = width as f32 / tree.size().width();
    let to = tiny_skia::Transform::from_scale(across, scale);
    resvg::render(&tree, to, &mut pixmap.as_mut());
    let size = [width as usize, height as usize];
    Some(ColorImage::from_rgba_premultiplied(size, pixmap.data()))
}

impl Decor {
    /// The band along the lower edge of `bar`.
    pub fn band(&self, p: &Painter, bar: Rect) {
        self.band_of(p, bar, BAND);
    }

    fn band_of(&self, p: &Painter, bar: Rect, height: f32) {
        let Some((t, wide)) = texture(p, self.band, height, true) else {
            return;
        };
        let place = bar.with_min_y(bar.bottom() - height);
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(place.width() / wide, 1.0));
        p.image(t.id(), place, uv, Color32::WHITE);
    }

    /// As many of the figures as there is room for, at the right end of `room` and above the
    /// band.
    pub fn figures(&self, p: &Painter, room: Rect) {
        let above = room.with_max_y(room.bottom() - BAND);
        let n = (room.width() / PLACE).floor().min(PLACES);
        self.last(p, above, n, 1.0);
    }

    /// The last `n` places, drawn `scale` as large at the right end of `room`. One figure alone
    /// says nothing.
    fn last(&self, p: &Painter, room: Rect, n: f32, scale: f32) {
        if n < 2.0 {
            return;
        }
        let Some((t, _)) = texture(p, self.figures, HIGH * scale, false) else {
            return;
        };
        let size = Vec2::new(n * PLACE, HIGH) * scale;
        let left = room.right() - size.x;
        let place = Rect::from_min_size(pos2(left, room.center().y - size.y / 2.0), size);
        let uv = Rect::from_min_max(pos2(1.0 - n / PLACES, 0.0), pos2(1.0, 1.0));
        p.image(t.id(), place, uv, Color32::WHITE);
    }

    /// In the small picture of a theme.
    pub fn sample(&self, p: &Painter, panel: Rect) {
        self.band_of(p, panel, 4.0);
        let room = panel.with_max_y(panel.bottom() - 4.0).shrink(1.0);
        self.last(p, room, 2.0, 0.75);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every drawing can be read, is as large as the title bar expects and has something in
    /// each of its places.
    #[test]
    fn every_theme_with_drawings_has_them_whole() {
        let with = Theme::all().filter_map(|t| Some((t, t.decor()?)));
        let mut count = 0;
        for (t, d) in with {
            count += 1;
            let all = rasterize(d.figures, 32).unwrap_or_else(|| panic!("{t:?}"));
            assert_eq!(all.resolution(), [240, 32], "{t:?}");
            for place in 0..6 {
                let ink = (0..32 * 40).filter(|i| all[(place * 40 + i % 40, i / 40)].a() > 60);
                assert!(ink.count() > 40, "{t:?}, place {place}");
            }
            let band = rasterize(d.band, 6).unwrap_or_else(|| panic!("{t:?}"));
            assert_eq!(band.resolution()[1], 6, "{t:?}");
            assert!(band.pixels().iter().any(|c| c.a() > 200), "{t:?}");
        }
        let ours = [Theme::FESTIVE.len(), Theme::PROUD.len(), Theme::LOUD.len()];
        assert_eq!(count, ours.iter().sum::<usize>());
    }
}
