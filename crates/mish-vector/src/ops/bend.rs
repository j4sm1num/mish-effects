// SPDX-License-Identifier: GPL-3.0-only
//! Operations that move the points of a path: towards its middle, around a centre, or about.

use super::along::{Knot, join, places};
use super::{MAX_POINTS, contours, count, cubic, slope, to_path};
use kurbo::{BezPath, CubicBez, ParamCurve, PathSeg, Point, Vec2};

/// Draw the vertices of each part of a path towards its middle and let the curves between
/// them swell, by `amount` percent; below nothing the other way round.
pub fn pucker(path: &BezPath, amount: f64) -> BezPath {
    if amount == 0.0 || !amount.is_finite() {
        return path.clone();
    }
    let by = amount / 100.0;
    to_path(contours(path).into_iter().map(|mut c| {
        let mut all: Vec<Point> = c.segs.iter().map(|s| s.start()).collect();
        all.extend(c.segs.last().filter(|_| !c.closed).map(|s| s.end()));
        let n = all.len().max(1) as f64;
        let sum = all.iter().fold(Vec2::ZERO, |a, p| a + p.to_vec2());
        let middle = (sum / n).to_point();
        let near = |p: Point| p + (middle - p) * by;
        let far = |p: Point| p - (middle - p) * by;
        for s in &mut c.segs {
            // The tangents of a line have no length: they begin at its ends.
            let b = match *s {
                PathSeg::Line(l) => CubicBez::new(l.p0, l.p0, l.p1, l.p1),
                ref s => cubic(s),
            };
            *s = PathSeg::Cubic(CubicBez::new(near(b.p0), far(b.p1), far(b.p2), near(b.p3)));
        }
        c.start = c.segs.first().map_or(c.start, |s| s.start());
        c
    }))
}

/// Turn the paths around `center`: there by `degrees`, further out by less, and not at all
/// at the point that is furthest from it.
pub fn twist(paths: &[BezPath], degrees: f64, center: [f64; 2]) -> Vec<BezPath> {
    let center = Point::new(center[0], center[1]);
    if degrees == 0.0 || !degrees.is_finite() || !center.is_finite() {
        return paths.to_vec();
    }
    let all: Vec<_> = paths.iter().map(contours).collect();
    let points = all.iter().flatten().flat_map(|c| &c.segs);
    let furthest = points
        .flat_map(|s| [0.0, 0.25, 0.5, 0.75, 1.0].map(|t| (s.eval(t) - center).hypot()))
        .fold(0.0, f64::max);
    if furthest <= super::NOTHING {
        return paths.to_vec();
    }
    // Ten turns are more than anyone can tell from more.
    let most = degrees.to_radians().clamp(-20.0 * PI, 20.0 * PI);
    let turned = |p: Point, along: Vec2| {
        let v = p - center;
        let r = v.hypot();
        let (s, c) = (most * (1.0 - r / furthest)).sin_cos();
        let turn = |v: Vec2| Vec2::new(c * v.x - s * v.y, s * v.x + c * v.y);
        // The angle changes on the way out, and that bends the direction too.
        let outwards = if r > super::NOTHING {
            v.dot(along) / r
        } else {
            0.0
        };
        let around = Vec2::new(-v.y, v.x) * (-most / furthest * outwards);
        (center + turn(v), turn(along + around))
    };
    let segs: usize = all.iter().flatten().map(|c| c.segs.len()).sum();
    let parts = (most.abs() * 5.0).ceil() as usize + 3;
    let parts = parts.min(MAX_POINTS / segs.max(1)).max(1);
    let one = |mut c: super::Contour| {
        let mut out = Vec::with_capacity(c.segs.len() * parts);
        for s in &c.segs {
            let b = cubic(s);
            let step = 1.0 / parts as f64;
            let at = |k: usize| {
                let t = k as f64 * step;
                turned(b.eval(t), slope(&b, t) * (step / 3.0))
            };
            let mut from = at(0);
            for k in 1..=parts {
                let to = at(k);
                let bent = CubicBez::new(from.0, from.0 + from.1, to.0 - to.1, to.0);
                out.push(PathSeg::Cubic(bent));
                from = to;
            }
        }
        c.start = out.first().map_or(c.start, |s| s.start());
        c.segs = out;
        c
    };
    let turn = |path: Vec<super::Contour>| to_path(path.into_iter().map(one));
    all.into_iter().map(turn).collect()
}

const PI: f64 = std::f64::consts::PI;

/// Numbers that wander about between -1 and 1, the same ones every time they are asked for.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wander {
    pub seed: u64,
    /// They go from one random value to another while this grows by 1.
    pub time: f64,
    /// Moves along the row of those who wander.
    pub space: f64,
    /// How much neighbours in the row are alike: 0 not at all, 1 the same.
    pub correlation: f64,
}

impl Wander {
    /// Where number `index` of the row is; each `channel` has values of its own.
    pub fn at(&self, channel: u64, index: usize) -> f64 {
        let apart = 1.0 - self.correlation.clamp(0.0, 1.0);
        let good = |v: f64| if v.is_finite() { v } else { 0.0 };
        let (x, y) = (good(self.time), good(self.space) + index as f64 * apart);
        let (x0, y0) = (x.floor(), y.floor());
        let value = |dx: f64, dy: f64| {
            let mut h = self.seed ^ channel.wrapping_mul(0x9e37_79b9_7f4a_7c15);
            for v in [x0 + dx, y0 + dy] {
                h = mix(h ^ (v as i64 as u64));
            }
            (h >> 11) as f64 / (1u64 << 52) as f64 - 1.0
        };
        let ease = |t: f64| t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
        let (u, v) = (ease(x - x0), ease(y - y0));
        let top = value(0.0, 0.0) * (1.0 - u) + value(1.0, 0.0) * u;
        let low = value(0.0, 1.0) * (1.0 - u) + value(1.0, 1.0) * u;
        top * (1.0 - v) + low * v
    }
}

/// SplitMix64.
fn mix(h: u64) -> u64 {
    let mut z = h.wrapping_add(0x9e37_79b9_7f4a_7c15);
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// A path whose points wander about.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wiggle {
    /// How far they go, at most, in x and y.
    pub size: f64,
    /// How many points each segment gets between its ends.
    pub detail: f64,
    pub smooth: bool,
    pub wander: Wander,
}

/// Move the points of the paths about. A size of nothing leaves them as they are.
pub fn wiggle(paths: &[BezPath], w: &Wiggle) -> Vec<BezPath> {
    if w.size == 0.0 || !w.size.is_finite() {
        return paths.to_vec();
    }
    let all: Vec<_> = paths.iter().map(contours).collect();
    let segs: usize = all.iter().flatten().map(|c| c.segs.len()).sum();
    let parts = 1 + count(w.detail, MAX_POINTS / segs.max(1));
    let mut index = 0;
    let mut one = |c: super::Contour| {
        let moved: Vec<Point> = places(&c, parts)
            .iter()
            .map(|p| {
                let by = [0, 1].map(|channel| w.wander.at(channel, index) * w.size);
                index += 1;
                p.at + Vec2::new(by[0], by[1])
            })
            .collect();
        let n = moved.len();
        // A curve through all of them, by the points on either side of each.
        let tangent = |i: usize| {
            let end = !c.closed && (i == 0 || i + 1 == n);
            if !w.smooth || end {
                return Vec2::ZERO;
            }
            (moved[(i + 1) % n] - moved[(i + n - 1) % n]) / 6.0
        };
        let knots: Vec<Knot> = (0..n)
            .map(|i| Knot {
                at: moved[i],
                before: tangent(i),
                after: tangent(i),
            })
            .collect();
        join(&knots, &c)
    };
    let mut out = Vec::with_capacity(all.len());
    for path in all {
        let each: Vec<_> = path.into_iter().map(&mut one).collect();
        out.push(to_path(each));
    }
    out
}
