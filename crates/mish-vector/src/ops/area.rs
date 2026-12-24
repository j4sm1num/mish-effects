// SPDX-License-Identifier: GPL-3.0-only
//! Operations on the areas that paths enclose: joining them, and growing or shrinking them.
//!
//! What is inside is worked out in whole numbers by `i_overlay`, which nothing can confuse,
//! but which knows only straight lines. So curves are cut into lines, every end of a line
//! remembers its place on its curve, and what is left of a curve becomes a curve again.

use super::{ENORMOUS, contours, cubic, rough, to_path};
use crate::geometry::{Line, TOLERANCE, outline};
use i_overlay::core::fill_rule::FillRule;
use i_overlay::core::overlay::{IntOverlayOptions, Overlay};
use i_overlay::core::overlay_rule::OverlayRule;
use i_overlay::i_float::int::point::IntPoint;
use kurbo::{BezPath, ParamCurve, PathSeg, Point, Rect};
use mish_core::drawing::{LineCap, LineJoin, MergeMode};
use std::collections::HashMap;

/// Lines may be this much further from their curve than what is drawn: they only have to
/// find where curves cross.
const COARSER: f64 = 4.0;

/// A curve is cut into no more lines than this.
const MAX_LINES: f64 = 4096.0;

/// The largest whole number a coordinate becomes; the library takes twice as much.
const RANGE: f64 = (1 << 29) as f64;

type At = IntPoint<i32>;
type Outlines = Vec<Vec<At>>;

/// One path of all of them. `scale` is how many pixels one of their units is.
pub fn merge(paths: &[BezPath], mode: MergeMode, scale: f64) -> BezPath {
    let paths: Vec<&BezPath> = paths.iter().filter(|p| !p.is_empty()).collect();
    let together = || {
        let mut out = BezPath::new();
        out.extend(paths.iter().flat_map(|p| p.iter()));
        out
    };
    if mode == MergeMode::Merge {
        return together();
    }
    let Some(mut plan) = Plan::new(&paths, scale) else {
        return together();
    };
    let each: Vec<Outlines> = paths.iter().map(|p| plan.area(p)).collect();
    let Some((first, rest)) = each.split_first() else {
        return BezPath::new();
    };
    // Each by itself has nothing twice, so that together they count how many are where.
    let area = match mode {
        MergeMode::Merge | MergeMode::Add => {
            combine(&each.concat(), &[], OverlayRule::Subject, FillRule::NonZero)
        }
        MergeMode::Subtract => {
            let rest = rest.concat();
            combine(first, &rest, OverlayRule::Difference, FillRule::NonZero)
        }
        MergeMode::Intersect => rest.iter().fold(first.clone(), |a, b| {
            combine(&a, b, OverlayRule::Intersect, FillRule::NonZero)
        }),
        MergeMode::Exclude => combine(&each.concat(), &[], OverlayRule::Subject, FillRule::EvenOdd),
    };
    plan.path(&area)
}

/// Something with straight edges.
#[derive(Clone, Debug)]
pub(crate) struct Patch {
    pub points: Vec<Point>,
    /// Its edges cross, so that a part of it is the other way round.
    pub crosses: bool,
}

impl From<Vec<Point>> for Patch {
    fn from(points: Vec<Point>) -> Patch {
        Patch {
            points,
            crosses: false,
        }
    }
}

/// The outline of all that is in at least one of these pieces, whichever way round they are.
pub(crate) fn enclosed(pieces: &[Patch]) -> BezPath {
    let points = pieces.iter().flat_map(|p| &p.points);
    let all = points.fold(None, |r: Option<Rect>, p| {
        let own = Rect::from_points(*p, *p);
        Some(r.map_or(own, |r| r.union(own)))
    });
    let mut out = BezPath::new();
    let Some(grid) = all.and_then(Grid::new) else {
        return out;
    };
    let whole: Vec<Outlines> = pieces
        .iter()
        .map(|piece| {
            let mut p: Vec<At> = piece.points.iter().map(|p| grid.whole(*p)).collect();
            if piece.crosses {
                return overlay(&[p]);
            }
            let next = p.iter().cycle().skip(1);
            let twice: i128 = p
                .iter()
                .zip(next)
                .map(|(a, b)| i128::from(a.x) * i128::from(b.y) - i128::from(b.x) * i128::from(a.y))
                .sum();
            if twice < 0 {
                p.reverse();
            }
            if twice == 0 { Vec::new() } else { vec![p] }
        })
        .collect();
    let whole = whole.concat();
    for points in united(&whole).iter().filter(|p| p.len() > 2) {
        out.move_to(grid.point(points[0]));
        for p in &points[1..] {
            out.line_to(grid.point(*p));
        }
        out.close_path();
    }
    out
}

/// The outlines of what is in any of these, all the same way round.
fn overlay(pieces: &[Vec<At>]) -> Outlines {
    let options = IntOverlayOptions::default();
    let mut all = Overlay::from_subj_custom(pieces, options, Default::default());
    let area = all.overlay(OverlayRule::Subject, FillRule::NonZero);
    area.into_iter().flatten().collect()
}

/// Pieces that are next to each other in the list are likely to be so in the picture. Joined
/// a few at a time they have few edges left that others could cross.
fn united(pieces: &[Vec<At>]) -> Outlines {
    const FEW: usize = 32;
    if pieces.len() <= FEW {
        return overlay(pieces);
    }
    let (a, b) = pieces.split_at(pieces.len() / 2);
    let mut both = united(a);
    both.extend(united(b));
    overlay(&both)
}

/// Areas grow by `amount` on every side, or shrink if it is negative. A path that is open
/// becomes the outline of a line as far to both sides.
pub fn offset(path: &BezPath, amount: f64, join: LineJoin, miter: f64, scale: f64) -> BezPath {
    if amount == 0.0 || !amount.is_finite() {
        return path.clone();
    }
    let (whole, open): (Vec<_>, Vec<_>) = contours(path).into_iter().partition(|c| c.closed);
    let line = Line {
        width: 2.0 * amount.abs(),
        cap: LineCap::Butt,
        join,
        miter_limit: miter,
        ..Line::default()
    };
    // Lines within the area are no edges of it.
    let area = merge(&[to_path(whole)], MergeMode::Add, scale);
    let edge = outline(&area, &line, scale);
    let mode = if amount > 0.0 {
        MergeMode::Add
    } else {
        MergeMode::Subtract
    };
    let grown = merge(&[area, edge], mode, scale);
    if open.is_empty() {
        return grown;
    }
    let lines = outline(&to_path(open), &line, scale);
    merge(&[grown, lines], MergeMode::Add, scale)
}

/// The outlines of what is left of two areas: around it one way, around holes the other.
fn combine(a: &[Vec<At>], b: &[Vec<At>], rule: OverlayRule, fill: FillRule) -> Outlines {
    let options = IntOverlayOptions::keep_all_points();
    let mut all = Overlay::from_subj_and_clip_custom(a, b, options, Default::default());
    all.overlay(rule, fill).into_iter().flatten().collect()
}

/// Points with whole numbers.
#[derive(Clone, Copy)]
struct Grid {
    from: Point,
    /// Whole numbers to a unit.
    fine: f64,
}

impl Grid {
    /// None for a box that is not one.
    fn new(all: Rect) -> Option<Grid> {
        let half = all.width().max(all.height()) / 2.0;
        (half.is_finite() && all.center().is_finite()).then(|| Grid {
            from: all.center(),
            fine: RANGE / half.max(1e-3),
        })
    }

    fn whole(&self, p: Point) -> At {
        let v = (p - self.from) * self.fine;
        // Rounding may take the outermost points past the end.
        let of = |v: f64| v.round().clamp(-RANGE, RANGE) as i32;
        IntPoint::new(of(v.x), of(v.y))
    }

    fn point(&self, p: At) -> Point {
        self.from + kurbo::Vec2::new(f64::from(p.x), f64::from(p.y)) / self.fine
    }
}

/// Curves as lines between such points.
struct Plan {
    grid: Grid,
    /// How far a line may be from its curve.
    tolerance: f64,
    curves: Vec<Curve>,
    /// The places on curves that a point is.
    places: HashMap<At, Vec<Spot>>,
}

struct Curve {
    seg: PathSeg,
    /// The ends of its lines.
    points: Vec<At>,
}

/// The end of line `at`, and the beginning of the next, on a curve.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Spot {
    curve: usize,
    at: usize,
}

/// A piece of a curve, in the direction it is gone along.
#[derive(Clone, Copy, Debug)]
struct Piece {
    curve: usize,
    from: f64,
    to: f64,
}

impl Plan {
    /// None if there is no box around the paths, or one of a size that no project has.
    fn new(paths: &[&BezPath], scale: f64) -> Option<Plan> {
        let boxes = paths.iter().map(|p| p.control_box());
        let all: Rect = boxes.reduce(|a, b| a.union(b))?;
        let size = all.size().max_side();
        if size > ENORMOUS {
            return None;
        }
        let grid = Grid::new(all)?;
        let tolerance = COARSER * TOLERANCE / scale.clamp(1e-3, 1e3);
        Some(Plan {
            grid,
            tolerance: tolerance.max(4.0 / grid.fine).max(rough(size)),
            curves: Vec::new(),
            places: HashMap::new(),
        })
    }

    /// What a path encloses, all of it closed.
    fn area(&mut self, path: &BezPath) -> Outlines {
        let mut all = Vec::new();
        for mut c in contours(path) {
            let Some(last) = c.segs.last().map(|s| s.end()) else {
                continue;
            };
            if last != c.start {
                c.segs.push(PathSeg::Line(kurbo::Line::new(last, c.start)));
            }
            let mut points = Vec::new();
            for seg in c.segs {
                points.extend(self.lines(seg));
            }
            all.push(points);
        }
        combine(&all, &[], OverlayRule::Subject, FillRule::NonZero)
    }

    /// The ends of the lines that a segment becomes, but for the last one: there the next
    /// segment begins.
    fn lines(&mut self, seg: PathSeg) -> Vec<At> {
        let n = match seg {
            PathSeg::Line(_) => 1.0,
            ref s => {
                let c = cubic(s);
                // The second derivative says how far a chord may be from the curve.
                let a = (c.p0.to_vec2() - 2.0 * c.p1.to_vec2() + c.p2.to_vec2()).hypot();
                let b = (c.p1.to_vec2() - 2.0 * c.p2.to_vec2() + c.p3.to_vec2()).hypot();
                let n = (0.75 * a.max(b) / self.tolerance).sqrt().ceil();
                n.clamp(1.0, MAX_LINES)
            }
        };
        let last = n as usize;
        let points: Vec<At> = (0..=last)
            .map(|k| self.grid.whole(seg.eval(k as f64 / n)))
            .collect();
        let curve = self.curves.len();
        for (at, p) in points.iter().enumerate() {
            self.places.entry(*p).or_default().push(Spot { curve, at });
        }
        let out = points[..last].to_vec();
        self.curves.push(Curve { seg, points });
        out
    }

    /// The outlines with their curves.
    fn path(&self, area: &[Vec<At>]) -> BezPath {
        let mut out = BezPath::new();
        for points in area.iter().filter(|p| p.len() > 2) {
            self.outline(points, &mut out);
        }
        out
    }

    fn outline(&self, points: &[At], out: &mut BezPath) {
        let n = points.len();
        let mut pieces: Vec<Option<Piece>> = Vec::with_capacity(n);
        for i in 0..n {
            let before = pieces.last().copied().flatten();
            pieces.push(self.piece(points[i], points[(i + 1) % n], before));
        }
        let goes_on = |i: usize| match (pieces[(i + n - 1) % n], pieces[i]) {
            (Some(a), Some(b)) => {
                a.curve == b.curve && a.to == b.from && (a.to > a.from) == (b.to > b.from)
            }
            _ => false,
        };
        let first = (0..n).find(|i| !goes_on(*i)).unwrap_or(0);
        out.move_to(self.exact(points[first]));
        let mut i = 0;
        while i < n {
            let start = i;
            i += 1;
            while i < n && goes_on((first + i) % n) {
                i += 1;
            }
            let (a, b) = (
                points[(first + start) % n],
                self.exact(points[(first + i) % n]),
            );
            let from = pieces[(first + start) % n];
            let to = pieces[(first + i - 1) % n];
            let (Some(from), Some(to)) = (from, to) else {
                out.line_to(b);
                continue;
            };
            let seg = &self.curves[from.curve].seg;
            let part = if to.to > from.from {
                seg.subsegment(from.from..to.to)
            } else {
                seg.subsegment(to.to..from.from).reverse()
            };
            match part {
                PathSeg::Line(_) => out.line_to(b),
                ref s => {
                    let c = cubic(s);
                    // Its ends are where its neighbours begin.
                    let a = self.exact(a);
                    out.curve_to(c.p1 + (a - c.p0), c.p2 + (b - c.p3), b);
                }
            }
        }
        out.close_path();
    }

    /// Where a point is: exactly, if a segment ends there.
    fn exact(&self, p: At) -> Point {
        let ends = |s: &Spot| {
            let c = &self.curves[s.curve];
            if s.at == 0 {
                Some(c.seg.start())
            } else if s.at + 1 == c.points.len() {
                Some(c.seg.end())
            } else {
                None
            }
        };
        let own = self
            .places
            .get(&p)
            .and_then(|all| all.iter().find_map(ends));
        own.unwrap_or_else(|| self.grid.point(p))
    }

    /// The piece of a curve that the line from `p` to `q` is of. One that goes on from the
    /// piece before it is preferred: curves may lie on each other.
    fn piece(&self, p: At, q: At, before: Option<Piece>) -> Option<Piece> {
        let mut found = None;
        let near = |p: &At| self.places.get(p).map_or(&[][..], Vec::as_slice);
        let mut consider = |piece: Piece| {
            let on = before.is_some_and(|b| b.curve == piece.curve && b.to == piece.from);
            if on || found.is_none() {
                found = Some(piece);
            }
            on
        };
        for (ends, other, turned) in [(near(&p), q, false), (near(&q), p, true)] {
            for s in ends {
                let c = &self.curves[s.curve];
                let last = c.points.len() - 1;
                let next = [s.at.checked_sub(1), (s.at < last).then_some(s.at + 1)];
                for to in next.into_iter().flatten() {
                    let Some(t) = along(c.points[s.at], c.points[to], other) else {
                        continue;
                    };
                    let place = |v: f64| v / last as f64;
                    let here = place(s.at as f64);
                    // The end of a line is that end, whichever way it was found.
                    let there = if t == 1.0 {
                        place(to as f64)
                    } else {
                        place(s.at as f64 + (to as f64 - s.at as f64) * t)
                    };
                    let (from, to) = if turned { (there, here) } else { (here, there) };
                    let curve = s.curve;
                    if from != to && consider(Piece { curve, from, to }) {
                        return found;
                    }
                }
            }
        }
        found
    }
}

/// How far along the line from `a` to `b` the point `p` is, 0 to 1. None if it is not on it.
fn along(a: At, b: At, p: At) -> Option<f64> {
    if p == b {
        return Some(1.0);
    }
    let v = |p: At| {
        kurbo::Vec2::new(
            f64::from(p.x) - f64::from(a.x),
            f64::from(p.y) - f64::from(a.y),
        )
    };
    let (line, p) = (v(b), v(p));
    let long = line.hypot2();
    let t = line.dot(p) / long;
    // Crossings are at whole numbers too, and may be moved by a few.
    let off = line.cross(p).abs() / long.sqrt();
    (t > 0.0 && t < 1.0 && off <= 2.0).then_some(t)
}
