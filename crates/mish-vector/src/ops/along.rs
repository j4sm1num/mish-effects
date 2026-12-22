// SPDX-License-Identifier: GPL-3.0-only
//! Operations that go along a path: keeping a part of it, rounding its corners, and waves.

use super::{
    Contour, MAX_POINTS, NOTHING, arrives, contours, count, heading, leaves, long, place, to_path,
    unit,
};
use crate::geometry::ARC;
use kurbo::{BezPath, CubicBez, Line, ParamCurve, PathSeg, Point, Vec2};

/// Which part of the paths is kept.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trim {
    /// Of the length, 0 to 1. The part between the two stays, whichever comes first.
    pub start: f64,
    pub end: f64,
    /// Moves both along, in turns.
    pub offset: f64,
    /// The paths are one after another, as if they were one, instead of each by itself.
    pub in_a_row: bool,
}

/// Keep a part of each path, or of all together. As many paths come back, some empty.
pub fn trim(paths: &[BezPath], by: &Trim) -> Vec<BezPath> {
    let of = |v: f64| {
        if v.is_finite() {
            v.clamp(0.0, 1.0)
        } else {
            0.0
        }
    };
    let (a, b) = (of(by.start), of(by.end));
    let (lo, hi) = (a.min(b), a.max(b));
    if hi - lo >= 1.0 {
        return paths.to_vec();
    }
    if hi - lo <= 0.0 {
        return vec![BezPath::new(); paths.len()];
    }
    let turns = if by.offset.is_finite() {
        by.offset
    } else {
        0.0
    };
    let from = (lo + turns).rem_euclid(1.0);
    let to = from + hi - lo;

    let all: Vec<Vec<(Contour, Vec<f64>)>> = paths
        .iter()
        .map(|p| {
            let each = contours(p).into_iter();
            each.map(|c| {
                let lengths = c.segs.iter().map(long).collect();
                (c, lengths)
            })
            .collect()
        })
        .collect();
    let total: f64 = all.iter().flatten().flat_map(|(_, l)| l).sum();
    let mut before = 0.0;
    let mut out = Vec::with_capacity(paths.len());
    for path in all {
        let mut kept = Vec::new();
        for (c, lengths) in path {
            let own: f64 = lengths.iter().sum();
            let (whole, begins) = if by.in_a_row {
                (total, before)
            } else {
                (own, 0.0)
            };
            before += own;
            // What is kept goes past the end and on from the beginning.
            let range = |turn: f64| {
                let a = ((from - turn) * whole - begins).max(0.0);
                let b = ((to - turn) * whole - begins).min(own);
                (b - a > NOTHING).then_some((a, b))
            };
            match (range(0.0), range(1.0)) {
                (Some((a, b)), _) | (None, Some((a, b))) if b - a >= own - NOTHING => {
                    kept.push(c);
                }
                (Some((a, b)), Some((c0, d))) if c.closed && b >= own && c0 <= 0.0 => {
                    let mut segs = cut(&c, &lengths, a, own);
                    segs.extend(cut(&c, &lengths, 0.0, d));
                    kept.extend(open(segs));
                }
                (late, early) => {
                    let parts = early.into_iter().chain(late);
                    kept.extend(parts.filter_map(|(a, b)| open(cut(&c, &lengths, a, b))));
                }
            }
        }
        out.push(to_path(kept));
    }
    out
}

fn open(segs: Vec<PathSeg>) -> Option<Contour> {
    let start = segs.first()?.start();
    Some(Contour {
        start,
        segs,
        closed: false,
    })
}

/// The segments between two lengths along a part of a path.
fn cut(c: &Contour, lengths: &[f64], from: f64, to: f64) -> Vec<PathSeg> {
    let mut out = Vec::new();
    let mut at = 0.0;
    for (seg, all) in c.segs.iter().zip(lengths) {
        let (a, b) = ((from - at).max(0.0), (to - at).min(*all));
        at += all;
        if b - a > NOTHING {
            out.push(seg.subsegment(place(seg, a, *all)..place(seg, b, *all)));
        }
    }
    out
}

/// Corners become arcs that begin `radius` before them and end as far behind, but not past
/// the middle of a segment. Places where the path is smooth stay.
pub fn round_corners(path: &BezPath, radius: f64) -> BezPath {
    if !(radius > 0.0 && radius.is_finite()) {
        return path.clone();
    }
    to_path(contours(path).into_iter().map(|c| rounded(&c, radius)))
}

fn rounded(c: &Contour, radius: f64) -> Contour {
    let n = c.segs.len();
    let lengths: Vec<f64> = c.segs.iter().map(long).collect();
    // How much is taken from the start and from the end of each segment.
    let mut taken = vec![[0.0; 2]; n];
    for i in 0..n {
        let next = (i + 1) % n;
        if !c.closed && next == 0 {
            break;
        }
        let (a, b) = (arrives(&c.segs[i]), leaves(&c.segs[next]));
        // Less than half a degree is smooth.
        if a.dot(b) < 0.99996 {
            taken[i][1] = radius.min(lengths[i] / 2.0);
            taken[next][0] = radius.min(lengths[next] / 2.0);
        }
    }
    if taken.iter().all(|t| *t == [0.0; 2]) {
        return c.clone();
    }
    let ends: Vec<[f64; 2]> = (0..n)
        .map(|i| {
            let [a, b] = taken[i];
            let t = place(&c.segs[i], a, lengths[i]);
            [t, place(&c.segs[i], lengths[i] - b, lengths[i]).max(t)]
        })
        .collect();
    let mut segs = Vec::with_capacity(2 * n);
    for i in 0..n {
        let (seg, [t0, t1]) = (&c.segs[i], ends[i]);
        if lengths[i] - taken[i][0] - taken[i][1] > NOTHING {
            segs.push(seg.subsegment(t0..t1));
        }
        if taken[i][1] > 0.0 {
            let next = (i + 1) % n;
            let (p, q) = (seg.eval(t1), c.segs[next].eval(ends[next][0]));
            let a = heading(seg, t1) * (taken[i][1] * ARC);
            let b = heading(&c.segs[next], ends[next][0]) * (taken[next][0] * ARC);
            segs.push(PathSeg::Cubic(CubicBez::new(p, p + a, q - b, q)));
        }
    }
    let start = segs.first().map_or(c.start, |s: &PathSeg| s.start());
    Contour {
        start,
        segs,
        closed: c.closed,
    }
}

/// Waves along a path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ZigZag {
    /// How far they go to either side.
    pub size: f64,
    /// How many points each segment gets between its ends.
    pub ridges: f64,
    pub smooth: bool,
}

/// Points along the path, corners among them, go to one side and the other by turns.
pub fn zig_zag(path: &BezPath, z: &ZigZag) -> BezPath {
    if z.size == 0.0 || !z.size.is_finite() {
        return path.clone();
    }
    let all = contours(path);
    let segs: usize = all.iter().map(|c| c.segs.len()).sum();
    let parts = 1 + count(z.ridges, MAX_POINTS / segs.max(1));
    to_path(all.into_iter().map(|c| {
        let places = places(&c, parts);
        let mut side = 1.0;
        let points: Vec<Knot> = places
            .iter()
            .map(|p| {
                // To the left of where the path goes, seen from above: out of a shape that
                // is drawn clockwise.
                let out = Vec2::new(p.heading.y, -p.heading.x) * (z.size * side);
                side = -side;
                let long = |v: f64| {
                    if z.smooth {
                        p.heading * (v / 2.0)
                    } else {
                        Vec2::ZERO
                    }
                };
                Knot {
                    at: p.at + out,
                    before: long(p.before),
                    after: long(p.after),
                }
            })
            .collect();
        join(&points, &c)
    }))
}

/// A place on a path, with how far it is to the ones before and after it.
pub(super) struct Place {
    pub at: Point,
    pub heading: Vec2,
    pub before: f64,
    pub after: f64,
}

/// The ends of every segment and places between that cut it in `parts` as long as each other.
pub(super) fn places(c: &Contour, parts: usize) -> Vec<Place> {
    let n = c.segs.len();
    let mut out: Vec<Place> = Vec::with_capacity(n * parts + 1);
    let mut before = 0.0;
    for (i, seg) in c.segs.iter().enumerate() {
        let all = long(seg);
        let step = all / parts as f64;
        for k in 0..parts {
            let t = place(seg, step * k as f64, all);
            let mut to = heading(seg, t);
            if k == 0 && (i > 0 || c.closed) {
                // At a corner halfway between the two directions.
                let both = unit(to + arrives(&c.segs[(i + n - 1) % n]));
                to = if both == Vec2::ZERO { to } else { both };
            }
            out.push(Place {
                at: seg.eval(t),
                heading: to,
                before: if k == 0 { before } else { step },
                after: step,
            });
        }
        before = step;
    }
    match (out.first_mut(), c.segs.last()) {
        (Some(first), _) if c.closed => first.before = before,
        (_, Some(last)) => out.push(Place {
            at: last.end(),
            heading: arrives(last),
            before,
            after: 0.0,
        }),
        _ => {}
    }
    out
}

/// A point of a new path and its tangents, both along the path.
pub(super) struct Knot {
    pub at: Point,
    pub before: Vec2,
    pub after: Vec2,
}

/// A path through these points, closed like the one they come from.
pub(super) fn join(points: &[Knot], like: &Contour) -> Contour {
    let mut segs = Vec::with_capacity(points.len());
    let next = points.iter().skip(1);
    let around = points.first().filter(|_| like.closed);
    for (a, b) in points.iter().zip(next.chain(around)) {
        segs.push(if a.after == Vec2::ZERO && b.before == Vec2::ZERO {
            PathSeg::Line(Line::new(a.at, b.at))
        } else {
            PathSeg::Cubic(CubicBez::new(a.at, a.at + a.after, b.at - b.before, b.at))
        });
    }
    Contour {
        start: points.first().map_or(like.start, |p| p.at),
        segs,
        closed: like.closed,
    }
}
