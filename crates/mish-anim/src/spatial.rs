// SPDX-License-Identifier: GPL-3.0-only
//! Motion paths: cubic Bezier segments in space, measured by arc length.
//!
//! Spatial keyframes move at the speed set by their temporal ease *along the path*, so
//! the position at a time is found by arc length, not by the curve parameter.

/// A point or vector in 3D (2D properties use z = 0).
pub type V3 = [f64; 3];

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}

fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn scale(a: V3, s: f64) -> V3 {
    [a[0] * s, a[1] * s, a[2] * s]
}

pub fn len(a: V3) -> f64 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

/// One segment of a motion path: from `p0` with outgoing tangent `t0` to `p3` with
/// incoming tangent `t1` (tangents relative to their points, like keyframe handles).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Segment {
    pub c: [V3; 4],
}

/// Gauss-Legendre nodes and weights on [-1, 1], 8 points.
const GL: [(f64, f64); 8] = [
    (-0.960_289_856_497_536_3, 0.101_228_536_290_376_26),
    (-0.796_666_477_413_626_7, 0.222_381_034_453_374_47),
    (-0.525_532_409_916_329, 0.313_706_645_877_887_3),
    (-0.183_434_642_495_649_8, 0.362_683_783_378_362),
    (0.183_434_642_495_649_8, 0.362_683_783_378_362),
    (0.525_532_409_916_329, 0.313_706_645_877_887_3),
    (0.796_666_477_413_626_7, 0.222_381_034_453_374_47),
    (0.960_289_856_497_536_3, 0.101_228_536_290_376_26),
];

/// Pieces each segment is split into for length integration.
const PIECES: usize = 16;

impl Segment {
    pub fn new(p0: V3, t0: V3, t1: V3, p3: V3) -> Segment {
        Segment {
            c: [p0, add(p0, t0), add(p3, t1), p3],
        }
    }

    pub fn point(&self, u: f64) -> V3 {
        let m = 1.0 - u;
        let [a, b, c, d] = self.c;
        let w = [m * m * m, 3.0 * m * m * u, 3.0 * m * u * u, u * u * u];
        [0, 1, 2].map(|i| w[0] * a[i] + w[1] * b[i] + w[2] * c[i] + w[3] * d[i])
    }

    pub fn derivative(&self, u: f64) -> V3 {
        let m = 1.0 - u;
        let [a, b, c, d] = self.c;
        let d0 = sub(b, a);
        let d1 = sub(c, b);
        let d2 = sub(d, c);
        scale(
            add(
                add(scale(d0, m * m), scale(d1, 2.0 * m * u)),
                scale(d2, u * u),
            ),
            3.0,
        )
    }

    fn length_between(&self, a: f64, b: f64) -> f64 {
        let half = 0.5 * (b - a);
        let mid = 0.5 * (a + b);
        GL.iter()
            .map(|(x, w)| w * len(self.derivative(mid + half * x)))
            .sum::<f64>()
            * half
    }

    /// Cumulative lengths at u = i / PIECES.
    fn table(&self) -> [f64; PIECES + 1] {
        let mut t = [0.0; PIECES + 1];
        for i in 0..PIECES {
            t[i + 1] = t[i]
                + self.length_between(i as f64 / PIECES as f64, (i + 1) as f64 / PIECES as f64);
        }
        t
    }

    pub fn length(&self) -> f64 {
        self.table()[PIECES]
    }

    /// The curve parameter at arc length `s` from the start.
    pub fn u_at_length(&self, s: f64) -> f64 {
        let table = self.table();
        let total = table[PIECES];
        if total <= 0.0 || s <= 0.0 {
            return 0.0;
        }
        if s >= total {
            return 1.0;
        }
        let i = table
            .partition_point(|v| *v <= s)
            .saturating_sub(1)
            .min(PIECES - 1);
        let (mut lo, mut hi) = (i as f64 / PIECES as f64, (i + 1) as f64 / PIECES as f64);
        let base = table[i];
        let start = lo;
        let mut u = lo + (hi - lo) * ((s - base) / (table[i + 1] - base)).clamp(0.0, 1.0);
        for _ in 0..60 {
            let f = base + self.length_between(start, u) - s;
            if f.abs() <= total * 1e-12 {
                break;
            }
            if f < 0.0 {
                lo = u;
            } else {
                hi = u;
            }
            let d = len(self.derivative(u));
            let newton = u - f / d;
            u = if d > 1e-12 && newton > lo && newton < hi {
                newton
            } else {
                0.5 * (lo + hi)
            };
            if hi - lo < 1e-15 {
                break;
            }
        }
        u
    }
}

/// A chain of segments with cumulative lengths.
#[derive(Clone, Debug)]
pub struct Path {
    pub segments: Vec<Segment>,
    /// `cum[i]` is the length before segment `i`; the last entry is the total.
    pub cum: Vec<f64>,
}

impl Path {
    pub fn new(segments: Vec<Segment>) -> Path {
        let mut cum = Vec::with_capacity(segments.len() + 1);
        cum.push(0.0);
        for s in &segments {
            let last = cum.last().copied().unwrap_or(0.0);
            cum.push(last + s.length());
        }
        Path { segments, cum }
    }

    pub fn total(&self) -> f64 {
        self.cum.last().copied().unwrap_or(0.0)
    }

    /// The point at arc length `s`, and the tangent direction there.
    pub fn at_length(&self, s: f64) -> (V3, V3) {
        let n = self.segments.len();
        if n == 0 {
            return ([0.0; 3], [0.0; 3]);
        }
        let s = s.clamp(0.0, self.total());
        let i = self.cum[1..].partition_point(|v| *v < s).min(n - 1);
        let seg = &self.segments[i];
        let u = seg.u_at_length(s - self.cum[i]);
        (seg.point(u), seg.derivative(u))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn straight_segment_length() {
        let s = Segment::new([0.0; 3], [0.0; 3], [0.0; 3], [3.0, 4.0, 0.0]);
        assert!((s.length() - 5.0).abs() < 1e-9);
        let u = s.u_at_length(2.5);
        let p = s.point(u);
        assert!(
            (p[0] - 1.5).abs() < 1e-9 && (p[1] - 2.0).abs() < 1e-9,
            "{p:?}"
        );
    }

    #[test]
    fn quarter_circle_length() {
        // Standard cubic approximation of a unit quarter circle.
        let k = 0.552_284_749_830_793_4;
        let s = Segment::new(
            [1.0, 0.0, 0.0],
            [0.0, k, 0.0],
            [k, 0.0, 0.0],
            [0.0, 1.0, 0.0],
        );
        assert!((s.length() - std::f64::consts::FRAC_PI_2).abs() < 1e-3);
        // Equal steps in length are equal steps in angle (constant speed on the arc).
        for i in 1..10 {
            let p = s.point(s.u_at_length(s.length() * i as f64 / 10.0));
            let angle = p[1].atan2(p[0]);
            assert!(
                (angle - std::f64::consts::FRAC_PI_2 * i as f64 / 10.0).abs() < 2e-3,
                "i={i} angle={angle}"
            );
        }
    }
}
