// SPDX-License-Identifier: GPL-3.0-only
//! Pictures larger than one texture should be: which part of one a layer shows, how far it
//! can be made smaller first, and the parts it is brought together from.

use crate::plan::Sample;

/// Pictures and frames with a longer side are drawn in parts. Every graphics card has
/// textures of this size, so what is drawn does not depend on the card.
pub const LARGEST: u32 = 8192;

/// The part of a large picture that a layer needs, at a size that fits a texture.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Window {
    /// Size of the whole picture.
    pub whole: [u32; 2],
    /// The whole picture made smaller: what `rect` is a part of.
    pub size: [u32; 2],
    /// Left, top, width and height in it.
    pub rect: [u32; 4],
    /// How many times its sides were halved.
    level: u32,
}

/// A piece of a window: what it is of the smaller picture, and what of the whole one.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    pub to: [u32; 4],
    pub from: [u32; 4],
}

fn halved(whole: [u32; 2], level: u32) -> [u32; 2] {
    whole.map(|n| (n >> level).max(1))
}

impl Window {
    /// What `samples` show of a picture of `whole` pixels in a frame of `view` pixels.
    /// `None` if they show nothing of it.
    ///
    /// It is made smaller only as far as the layer does it anyway, unless even the part in
    /// sight does not fit: then the layer looks softer than it could.
    // TODO(TopNots): that is so for frames of more than about 4000 pixels, when the picture is
    // drawn at 50 to 70 percent or at an angle. The frame could be drawn in parts then.
    pub fn of(whole: [u32; 2], samples: &[Sample], view: [u32; 2], largest: u32) -> Option<Window> {
        let mut fits = 0;
        while halved(whole, fits).iter().any(|n| *n > largest) {
            fits += 1;
        }
        let all = Window {
            whole,
            size: halved(whole, fits),
            rect: {
                let [w, h] = halved(whole, fits);
                [0, 0, w, h]
            },
            level: fits,
        };
        let lods = samples.iter().map(|s| s.lod.max(0.0));
        let finest = lods.clone().fold(f64::INFINITY, f64::min);
        let coarsest = lods.fold(0.0, f64::max);
        if !finest.is_finite() || !coarsest.is_finite() {
            return Some(all);
        }
        // What is in sight, and what the filter reads around it.
        let mut seen = [f64::INFINITY, f64::INFINITY, -f64::INFINITY, -f64::INFINITY];
        for s in samples {
            for (x, y) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (x, y) = (f64::from(x * view[0]), f64::from(y * view[1]));
                for i in 0..2 {
                    let r = &s.inv[3 * i..];
                    let v = r[0] * x + r[1] * y + r[2];
                    seen[i] = seen[i].min(v);
                    seen[i + 2] = seen[i + 2].max(v);
                }
            }
        }
        if seen.iter().any(|v| !v.is_finite()) {
            return Some(all);
        }
        let around = 2.0 * (coarsest.ceil() + 1.0).exp2();
        let ends = |i: usize| {
            let n = f64::from(whole[i]);
            (
                (seen[i] - around).clamp(0.0, n),
                (seen[i + 2] + around).clamp(0.0, n),
            )
        };
        if (0..2).any(|i| ends(i).0 >= ends(i).1) {
            return None;
        }
        // On a grid, so that a layer that moves a little needs the same part.
        let grid = (largest / 8).max(1);
        let first = finest.floor().min(f64::from(fits)) as u32;
        for level in first..fits {
            let size = halved(whole, level);
            let [x, y] = [0, 1].map(|i| {
                let k = f64::from(size[i]) / f64::from(whole[i]);
                let (a, b) = ends(i);
                let a = (a * k).floor() as u32 / grid * grid;
                let b = ((b * k).ceil() as u32).next_multiple_of(grid).min(size[i]);
                (a, b - a)
            });
            if x.1 <= largest && y.1 <= largest {
                return Some(Window {
                    whole,
                    size,
                    rect: [x.0, y.0, x.1, y.1],
                    level,
                });
            }
        }
        Some(all)
    }

    /// From pixels of the whole picture to those of the window: a scale each way, and what
    /// is taken away after it.
    pub fn map(&self) -> ([f64; 2], [f64; 2]) {
        (
            [0, 1].map(|i| f64::from(self.size[i]) / f64::from(self.whole[i])),
            [f64::from(self.rect[0]), f64::from(self.rect[1])],
        )
    }

    /// The window in pieces of about `side` pixels of the whole picture. They lie on a grid
    /// of the picture, so other windows have the same ones.
    pub fn pieces(&self, side: u32) -> Vec<Piece> {
        let step = (side >> self.level).max(1);
        let along = |i: usize| -> Vec<(u32, u32)> {
            let (from, to) = (self.rect[i], self.rect[i] + self.rect[i + 2]);
            (from / step..to.div_ceil(step))
                .map(|k| ((k * step).max(from), ((k + 1) * step).min(to)))
                .collect()
        };
        // The pixels of the whole picture that some of the smaller one cover.
        let covered = |i: usize, (a, b): (u32, u32)| {
            let (n, m) = (u64::from(self.whole[i]), u64::from(self.size[i]));
            let first = (u64::from(a) * n / m) as u32;
            let last = (u64::from(b) * n).div_ceil(m) as u32;
            (first, last - first)
        };
        let mut all = Vec::new();
        for y in along(1) {
            for x in along(0) {
                let (fx, fy) = (covered(0, x), covered(1, y));
                all.push(Piece {
                    to: [x.0, y.0, x.1 - x.0, y.1 - y.0],
                    from: [fx.0, fy.0, fx.1, fy.1],
                });
            }
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A picture drawn `scale` large with its pixel `at` in the frame's corner.
    fn placed(scale: f64, at: [f64; 2]) -> Vec<Sample> {
        vec![Sample {
            inv: [1.0 / scale, 0.0, at[0], 0.0, 1.0 / scale, at[1]],
            opacity: 1.0,
            lod: (1.0 / scale).log2().max(0.0),
        }]
    }

    #[test]
    fn at_its_own_size_only_what_is_in_sight_is_taken() {
        let s = placed(1.0, [9000.0, 100.0]);
        let w = Window::of([20_000, 10_000], &s, [1920, 1080], 8192).expect("in sight");
        assert_eq!(w.size, [20_000, 10_000]);
        assert_eq!(w.rect, [8192, 0, 3072, 2048]);
        // A little further the same part does.
        let s = placed(1.0, [9010.5, 103.0]);
        assert_eq!(
            Window::of([20_000, 10_000], &s, [1920, 1080], 8192),
            Some(w)
        );
    }

    #[test]
    fn made_small_it_is_taken_whole() {
        let s = placed(0.09, [0.0, 0.0]);
        let w = Window::of([20_000, 10_000], &s, [1920, 1080], 8192).expect("in sight");
        assert_eq!((w.size, w.rect), ([5000, 2500], [0, 0, 5000, 2500]));
    }

    #[test]
    fn out_of_sight_nothing_is() {
        let s = placed(1.0, [30_000.0, 0.0]);
        assert_eq!(Window::of([20_000, 10_000], &s, [1920, 1080], 8192), None);
    }

    #[test]
    fn pieces_cover_the_window_once_and_all_they_are_made_of() {
        for (whole, scale, at) in [
            ([20_001, 9_999], 0.4, [500.0, 700.0]),
            ([20_001, 9_999], 0.05, [0.0, 0.0]),
            ([30_000, 11], 1.0, [100.0, -5.0]),
        ] {
            let w = Window::of(whole, &placed(scale, at), [1920, 1080], 8192).expect("in sight");
            let mut area = 0;
            for p in w.pieces(4096) {
                area += u64::from(p.to[2]) * u64::from(p.to[3]);
                for (i, n) in whole.iter().enumerate() {
                    let (n, m) = (u64::from(*n), u64::from(w.size[i]));
                    let (a, b) = (u64::from(p.to[i]), u64::from(p.to[i] + p.to[i + 2]));
                    let (c, d) = (u64::from(p.from[i]), u64::from(p.from[i] + p.from[i + 2]));
                    assert!(c * m <= a * n && d * m >= b * n && d <= n, "{p:?}");
                    assert!(p.from[i + 2] <= 4096 + 8, "{p:?}");
                }
            }
            assert_eq!(area, u64::from(w.rect[2]) * u64::from(w.rect[3]));
        }
    }
}
