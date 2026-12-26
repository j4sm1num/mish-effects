// SPDX-License-Identifier: GPL-3.0-only
//! Letters that are pictures, emoji, put on the grid of their text. Worked out on the CPU, like
//! the coverage of the others, so that every graphics card shows the same.

use crate::vector::Stamp;
use mish_color::{ColorEngine, Conversion};
use mish_text::Picture;
use mish_vector::kurbo::{Affine, Rect};

/// A picture on the pixels of a grid: premultiplied, in working space.
pub(super) struct Stamped {
    pub x: i32,
    pub y: i32,
    pub width: usize,
    pub height: usize,
    pub data: Vec<[f32; 4]>,
}

/// How the colours of pictures come into the working space.
pub(super) struct Into<'a> {
    pub engine: &'a dyn ColorEngine,
    pub conversion: Option<&'a Conversion>,
    pub linear: bool,
}

/// A picture that can be looked up.
struct Texels {
    width: i64,
    height: i64,
    /// How far it goes, which may end within the last pixels.
    size: [f64; 2],
    data: Vec<[f32; 4]>,
}

impl Texels {
    fn of(p: &Picture, to: &Into<'_>) -> Texels {
        let mut data: Vec<[f32; 4]> = p
            .rgba
            .chunks_exact(4)
            .map(|c| [c[0], c[1], c[2], c[3]].map(|v| f32::from(v) / 255.0))
            .collect();
        if to.linear || to.conversion.is_some() {
            // Colours are what they are without their alpha.
            for c in data.iter_mut().filter(|c| c[3] > 0.0) {
                let a = c[3];
                c[..3].iter_mut().for_each(|v| *v = (*v / a).min(1.0));
            }
            if let Some(conversion) = to.conversion {
                // One that fails leaves the colours as they are; footage says so by itself.
                let _ = to
                    .engine
                    .apply(conversion, bytemuck::cast_slice_mut(&mut data));
            } else {
                for v in data.iter_mut().flat_map(|c| &mut c[..3]) {
                    *v = mish_color::srgb_to_linear(f64::from(*v)) as f32;
                }
            }
            for (c, own) in data.iter_mut().zip(p.rgba.chunks_exact(4)) {
                c[3] = f32::from(own[3]) / 255.0;
                let a = c[3];
                c[..3].iter_mut().for_each(|v| *v *= a);
            }
        }
        Texels {
            width: p.width.into(),
            height: p.height.into(),
            size: [p.width, p.height].map(f64::from),
            data,
        }
    }

    /// Half as large, each pixel the mean of four.
    fn halved(&self) -> Texels {
        let (width, height) = ((self.width + 1) / 2, (self.height + 1) / 2);
        let mean = |x: i64, y: i64| {
            let four = [(0, 0), (1, 0), (0, 1), (1, 1)];
            let four = four.map(|(i, j)| self.at(2 * x + i, 2 * y + j));
            [0, 1, 2, 3].map(|c| four.iter().map(|p| p[c]).sum::<f32>() / 4.0)
        };
        let all = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
        Texels {
            width,
            height,
            size: self.size.map(|v| v / 2.0),
            data: all.map(|(x, y)| mean(x, y)).collect(),
        }
    }

    /// A pixel; those around the picture are like the last ones in it.
    fn at(&self, x: i64, y: i64) -> [f32; 4] {
        let (x, y) = (x.clamp(0, self.width - 1), y.clamp(0, self.height - 1));
        self.data[(y * self.width + x) as usize]
    }

    /// How much of a pixel of the grid is within the picture. `under` is how many of its own
    /// pixels are below that one.
    fn covers(&self, at: [f64; 2], under: [f64; 2]) -> f32 {
        let along = |i: usize| {
            let part = |from_edge: f64| (from_edge / under[i].max(1e-9) + 0.5).clamp(0.0, 1.0);
            part(at[i]) + part(self.size[i] - at[i]) - 1.0
        };
        (along(0).max(0.0) * along(1).max(0.0)) as f32
    }

    /// What is at a place of the picture, seen through a window `wide` pixels large.
    fn look(&self, [u, v]: [f64; 2], wide: [f64; 2]) -> [f32; 4] {
        let along = |at: f64, wide: f64| {
            let reach = 2.0 * wide;
            // Pixels have their middle at a half.
            let first = (at - 0.5 - reach).ceil() as i64;
            let last = (at - 0.5 + reach).floor() as i64;
            let mut all = [0.0f32; 10];
            let mut sum = 0.0;
            let n = ((last - first + 1).max(0) as usize).min(all.len());
            for (i, w) in all[..n].iter_mut().enumerate() {
                *w = cubic(((first + i as i64) as f64 + 0.5 - at) / wide) as f32;
                sum += *w;
            }
            all.iter_mut().for_each(|w| *w /= sum.max(1e-6));
            (first, n, all)
        };
        let (x0, nx, wx) = along(u, wide[0]);
        let (y0, ny, wy) = along(v, wide[1]);
        let mut out = [0.0f32; 4];
        for (j, wy) in wy[..ny].iter().enumerate() {
            for (i, wx) in wx[..nx].iter().enumerate() {
                let c = self.at(x0 + i as i64, y0 + j as i64);
                let w = wx * wy;
                out.iter_mut().zip(c).for_each(|(o, c)| *o += w * c);
            }
        }
        // The window swings a little over the ends of what there is.
        out[3] = out[3].clamp(0.0, 1.0);
        out
    }
}

/// The window of Mitchell and Netravali, two to each side.
fn cubic(x: f64) -> f64 {
    let x = x.abs();
    if x < 1.0 {
        (7.0 * x * x * x - 12.0 * x * x + 16.0 / 3.0) / 6.0
    } else if x < 2.0 {
        (-7.0 / 3.0 * x * x * x + 12.0 * x * x - 20.0 * x + 32.0 / 3.0) / 6.0
    } else {
        0.0
    }
}

/// The pixels of a grid that a picture is on: from the first to before the last.
fn pixels(p: &Picture, to_px: Affine, [w, h]: [u32; 2]) -> Option<[i32; 4]> {
    let whole = Rect::new(0.0, 0.0, p.width.into(), p.height.into());
    let b = to_px.transform_rect_bbox(whole).inflate(1.0, 1.0);
    let [w, h] = [w, h].map(f64::from);
    let b = [
        b.x0.floor().clamp(0.0, w),
        b.y0.floor().clamp(0.0, h),
        b.x1.ceil().clamp(0.0, w),
        b.y1.ceil().clamp(0.0, h),
    ];
    (b[0] < b[2] && b[1] < b[3]).then(|| b.map(|v| v as i32))
}

/// All of them on a grid of `size` pixels, one over the other. None if there is nothing to see.
pub(super) fn draw(
    stamps: &[Stamp],
    to_px: Affine,
    size: [u32; 2],
    to: &Into<'_>,
) -> Option<Stamped> {
    let there = stamps.iter().filter_map(|s| {
        let map = to_px * s.to_layer;
        let area = pixels(&s.picture, map, size)?;
        (map.determinant().abs() > 1e-12).then_some((s, map, area))
    });
    let there: Vec<_> = there.collect();
    let whole = there.iter().map(|(.., a)| *a).reduce(|a, b| {
        let (first, last) = (
            [a[0].min(b[0]), a[1].min(b[1])],
            [a[2].max(b[2]), a[3].max(b[3])],
        );
        [first[0], first[1], last[0], last[1]]
    })?;
    let (width, height) = (
        (whole[2] - whole[0]) as usize,
        (whole[3] - whole[1]) as usize,
    );
    let mut data = vec![[0.0f32; 4]; width * height];
    // A letter that is there many times is made ready once.
    let mut ready: Vec<(*const Picture, i32, Texels)> = Vec::new();
    for (s, map, area) in there {
        let back = map.inverse();
        let c = back.as_coeffs();
        // How many of its pixels are under one of the grid.
        let under = [c[0].hypot(c[2]), c[1].hypot(c[3])];
        let halves = under[0].min(under[1]).max(1.0).log2().floor() as i32;
        let same = std::sync::Arc::as_ptr(&s.picture);
        let known = ready
            .iter()
            .position(|(p, h, _)| *p == same && *h == halves);
        let i = known.unwrap_or_else(|| {
            let mut t = Texels::of(&s.picture, to);
            for _ in 0..halves {
                t = t.halved();
            }
            ready.push((same, halves, t));
            ready.len() - 1
        });
        let texels = &ready[i].2;
        let back = Affine::scale(f64::from(-halves).exp2()) * back;
        // No wider than there are weights for: a letter pressed flat is seen a little hard.
        let beneath = under.map(|v| v * f64::from(-halves).exp2());
        let wide = beneath.map(|v| v.clamp(1.0, 2.2));
        let row = |y: i32, out: &mut [[f32; 4]]| {
            for x in area[0]..area[2] {
                let p =
                    back * mish_vector::kurbo::Point::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
                let part = texels.covers([p.x, p.y], beneath);
                if part <= 0.0 {
                    continue;
                }
                let part = part * s.opacity as f32;
                let over = texels.look([p.x, p.y], wide).map(|v| v * part);
                let under = &mut out[(x - whole[0]) as usize];
                let rest = 1.0 - over[3];
                under
                    .iter_mut()
                    .zip(over)
                    .for_each(|(u, o)| *u = o + *u * rest);
            }
        };
        let first = (area[1] - whole[1]) as usize;
        let rows = &mut data[first * width..(area[3] - whole[1]) as usize * width];
        // Threads cost more than small letters do.
        let count = area[3] - area[1];
        let many = i64::from(area[2] - area[0]) * i64::from(count) > 128 * 128;
        let threads = if many { super::drawing::workers() } else { 1 };
        let share = (count as usize).div_ceil(threads).max(1);
        std::thread::scope(|scope| {
            for (n, some) in rows.chunks_mut(share * width).enumerate() {
                let row = &row;
                let mut work = move || {
                    for (j, out) in some.chunks_exact_mut(width).enumerate() {
                        row(area[1] + (n * share + j) as i32, out);
                    }
                };
                if many {
                    scope.spawn(work);
                } else {
                    work();
                }
            }
        });
    }
    Some(Stamped {
        x: whole[0],
        y: whole[1],
        width,
        height,
        data,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn plain() -> mish_color::Ocio {
        mish_color::Ocio::new()
    }

    /// A picture of one colour, `side` pixels wide and high, `size` units large in its layer.
    fn stamp(side: u32, color: [u8; 4], size: f64, at: [f64; 2]) -> Stamp {
        let picture = Picture {
            width: side,
            height: side,
            rgba: color.repeat((side * side) as usize),
            to_em: Affine::IDENTITY,
        };
        Stamp {
            picture: Arc::new(picture),
            to_layer: Affine::translate((at[0], at[1])) * Affine::scale(size / f64::from(side)),
            opacity: 1.0,
        }
    }

    fn drawn(all: &[Stamp], map: Affine, linear: bool) -> Stamped {
        let engine = plain();
        let to = Into {
            engine: &engine,
            conversion: None,
            linear,
        };
        draw(all, map, [64, 64], &to).expect("something to see")
    }

    impl Stamped {
        fn at(&self, x: i32, y: i32) -> [f32; 4] {
            let (x, y) = ((x - self.x) as usize, (y - self.y) as usize);
            self.data[y * self.width + x]
        }

        fn sum(&self) -> f64 {
            self.data.iter().map(|c| f64::from(c[3])).sum()
        }
    }

    /// Whatever the size of the picture, and however it is turned, it covers the same area.
    #[test]
    fn a_picture_covers_its_area_at_any_size() {
        for side in [3, 20, 47, 160] {
            for turn in [0.0, 0.4, 2.0] {
                let map = Affine::translate((32.3, 31.6)) * Affine::rotate(turn);
                let s = drawn(&[stamp(side, [255; 4], 20.0, [-10.0, -10.0])], map, false);
                let area = s.sum();
                assert!((area - 400.0).abs() < 1.0, "{side} {turn}: {area}");
                let middle = s.at(32, 31);
                assert!(middle.iter().all(|v| (v - 1.0).abs() < 0.02), "{middle:?}");
            }
        }
    }

    #[test]
    fn colours_come_into_the_working_space_without_their_alpha() {
        // Half of a middle grey.
        let half = stamp(20, [64, 64, 64, 128], 20.0, [10.0, 10.0]);
        let encoded = drawn(std::slice::from_ref(&half), Affine::IDENTITY, false).at(20, 20);
        assert!((encoded[0] - 64.0 / 255.0).abs() < 1e-3);
        let linear = drawn(&[half], Affine::IDENTITY, true).at(20, 20);
        let want = mish_color::srgb_to_linear(0.5) * 128.0 / 255.0;
        assert!((f64::from(linear[0]) - want).abs() < 1e-3, "{linear:?}");
        assert!((linear[3] - 128.0 / 255.0).abs() < 1e-3);
    }

    #[test]
    fn the_later_one_is_above() {
        let all = [
            stamp(16, [255, 0, 0, 255], 20.0, [10.0, 10.0]),
            stamp(16, [0, 0, 255, 255], 20.0, [20.0, 10.0]),
        ];
        let s = drawn(&all, Affine::IDENTITY, false);
        assert!(s.at(14, 20)[0] > 0.98 && s.at(25, 20)[2] > 0.98 && s.at(25, 20)[0] < 0.02);
        let far = Affine::translate((900.0, 0.0));
        let engine = plain();
        let to = Into {
            engine: &engine,
            conversion: None,
            linear: false,
        };
        assert!(draw(&all, far, [64, 64], &to).is_none());
    }
}
