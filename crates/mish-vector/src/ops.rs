// SPDX-License-Identifier: GPL-3.0-only
//! What the operations of a shape layer make of the paths above them. Every one of them
//! takes any path, also one without length, and gives one that is made of numbers.

mod along;
mod area;
mod bend;
mod copies;

pub use along::{Trim, ZigZag, round_corners, trim, zig_zag};
pub(crate) use area::{Patch, enclosed};
pub use area::{merge, offset};
pub use bend::{Wander, Wiggle, pucker, twist, wiggle};
pub use copies::{Repeater, Shake};

use kurbo::{BezPath, CubicBez, ParamCurve, ParamCurveArclen, PathEl, PathSeg, Point, Vec2};

/// How well lengths along a path are measured, in its units.
const ACCURACY: f64 = 1e-6;

/// Shorter than this is no length at all.
const NOTHING: f64 = 1e-9;

/// Longer than this is not measured: only a damaged project has it.
pub(crate) const ENORMOUS: f64 = 1e30;

/// How far the outline of something of this size may be from the exact one, whatever the
/// scale. Nothing for what a project has; what only a damaged one has is drawn more and more
/// roughly, or it would take minutes.
pub(crate) fn rough(size: f64) -> f64 {
    const HUGE: f64 = 1e5;
    if size > HUGE {
        size * (size * 1e-12).clamp(1e-7, 1e-5)
    } else {
        0.0
    }
}

/// A path gets no more points than this, whatever the numbers ask for.
const MAX_POINTS: usize = 100_000;

/// A part of a path: from where it starts, segment by segment. Segments have a length; a
/// part without any is a dot. The last segment of one that is closed ends at its start.
#[derive(Clone, Debug)]
pub(crate) struct Contour {
    pub start: Point,
    pub segs: Vec<PathSeg>,
    pub closed: bool,
}

/// The parts of a path.
pub(crate) fn contours(path: &BezPath) -> Vec<Contour> {
    let mut out: Vec<Contour> = Vec::new();
    let mut at = Point::ZERO;
    for el in path.elements() {
        // What goes on after a part was closed begins where that did.
        if !matches!(el, PathEl::MoveTo(_)) && out.last().is_none_or(|c| c.closed) {
            out.push(Contour {
                start: at,
                segs: Vec::new(),
                closed: false,
            });
        }
        let seg = match *el {
            PathEl::MoveTo(p) => {
                out.push(Contour {
                    start: p,
                    segs: Vec::new(),
                    closed: false,
                });
                at = p;
                continue;
            }
            PathEl::LineTo(p) => PathSeg::Line(kurbo::Line::new(at, p)),
            PathEl::QuadTo(a, p) => PathSeg::Cubic(kurbo::QuadBez::new(at, a, p).raise()),
            PathEl::CurveTo(a, b, p) => PathSeg::Cubic(CubicBez::new(at, a, b, p)),
            PathEl::ClosePath => {
                let start = out.last().map_or(at, |c| c.start);
                PathSeg::Line(kurbo::Line::new(at, start))
            }
        };
        let Some(last) = out.last_mut() else { continue };
        last.closed = matches!(el, PathEl::ClosePath);
        at = seg.end();
        if has_length(&seg) {
            last.segs.push(seg);
        }
    }
    out
}

fn has_length(seg: &PathSeg) -> bool {
    let c = cubic(seg);
    [c.p1, c.p2, c.p3]
        .iter()
        .any(|p| (*p - c.p0).hypot() > NOTHING)
}

/// A segment as a curve that goes along it evenly if it is a line.
fn cubic(seg: &PathSeg) -> CubicBez {
    match *seg {
        PathSeg::Line(l) => CubicBez::new(
            l.p0,
            l.p0.lerp(l.p1, 1.0 / 3.0),
            l.p0.lerp(l.p1, 2.0 / 3.0),
            l.p1,
        ),
        PathSeg::Quad(q) => q.raise(),
        PathSeg::Cubic(c) => c,
    }
}

fn to_path(all: impl IntoIterator<Item = Contour>) -> BezPath {
    let mut out = BezPath::new();
    for c in all {
        out.move_to(c.start);
        let last = c.segs.len().saturating_sub(1);
        for (i, s) in c.segs.iter().enumerate() {
            // Closing draws the last line.
            if !(c.closed && i == last && matches!(s, PathSeg::Line(_))) {
                out.push(s.as_path_el());
            }
        }
        if c.closed {
            out.close_path();
        }
    }
    out
}

pub(crate) fn long(seg: &PathSeg) -> f64 {
    length(seg, ACCURACY)
}

/// The length of a segment. Of a very long one it is as exact as numbers go, and of one so
/// long that squares of it are no numbers any more it is that of its legs: a search for more
/// would not end.
pub(crate) fn length(seg: &PathSeg, accuracy: f64) -> f64 {
    let c = seg.to_cubic();
    let leg = |a: Point, b: Point| (b.x - a.x).hypot(b.y - a.y);
    let legs = leg(c.p0, c.p1) + leg(c.p1, c.p2) + leg(c.p2, c.p3);
    if legs < ENORMOUS {
        seg.arclen(accuracy.max(legs * 1e-12))
    } else {
        legs
    }
}

/// The place on a segment that is `s` from its start, of its `all`.
pub(crate) fn place(seg: &PathSeg, s: f64, all: f64) -> f64 {
    // Lengths that were added up are not exact, and at an end only the end itself is sure to
    // have a direction.
    if s <= NOTHING {
        0.0
    } else if s >= all - NOTHING {
        1.0
    } else if all < ENORMOUS {
        seg.inv_arclen(s, ACCURACY.max(all * 1e-12))
    } else if all.is_finite() {
        s / all
    } else {
        0.0
    }
}

fn unit(v: Vec2) -> Vec2 {
    let long = v.hypot();
    if long > NOTHING { v / long } else { Vec2::ZERO }
}

/// The direction in which a segment leaves the point it starts at.
pub(crate) fn leaves(seg: &PathSeg) -> Vec2 {
    let c = cubic(seg);
    let all = [c.p1 - c.p0, c.p2 - c.p0, c.p3 - c.p0];
    let first = all.into_iter().map(unit).find(|v| *v != Vec2::ZERO);
    first.unwrap_or(Vec2::ZERO)
}

/// The direction in which it arrives at its end.
pub(crate) fn arrives(seg: &PathSeg) -> Vec2 {
    -leaves(&seg.reverse())
}

/// The direction at any place on it.
pub(crate) fn heading(seg: &PathSeg, t: f64) -> Vec2 {
    if t <= 0.0 {
        return leaves(seg);
    }
    if t >= 1.0 {
        return arrives(seg);
    }
    let d = unit(slope(&cubic(seg), t));
    if d == Vec2::ZERO {
        // A cusp: as it goes on.
        let on = leaves(&seg.subsegment(t..1.0));
        return if on == Vec2::ZERO { arrives(seg) } else { on };
    }
    d
}

/// The derivative of a curve.
fn slope(c: &CubicBez, t: f64) -> Vec2 {
    let u = 1.0 - t;
    let (a, b, d) = (c.p1 - c.p0, c.p2 - c.p1, c.p3 - c.p2);
    3.0 * (u * u * a + 2.0 * u * t * b + t * t * d)
}

/// A number of the model as a count.
fn count(v: f64, most: usize) -> usize {
    if v.is_finite() {
        v.round().clamp(0.0, most as f64) as usize
    } else {
        0
    }
}

/// How many random cases a test looks at: `usual`, or what `PROPTEST_CASES` says.
#[cfg(test)]
pub(crate) fn cases(usual: u32) -> u32 {
    let asked = std::env::var("PROPTEST_CASES").ok();
    asked.and_then(|v| v.parse().ok()).unwrap_or(usual)
}

#[cfg(test)]
mod tests;
