// SPDX-License-Identifier: GPL-3.0-only
//! The paths of masks and shapes, and the outlines of strokes.

use crate::ops::{ENORMOUS, length};
use crate::sweep::{Taper, Wave, is_tight, sweep};
use kurbo::{Affine, BezPath, Cap, Join, PathEl, Point, Stroke, StrokeOpts, Vec2};
use mish_core::drawing::{LineCap, LineJoin};
use mish_core::value::BezierPath;

/// How well arcs and strokes are drawn, in the units of their path.
pub(crate) const TOLERANCE: f64 = 1e-4;

/// More dashes than this are drawn as one line: they would be finer than any pixel.
const MAX_DASHES: f64 = 50_000.0;

/// Paths of more parts than this get a plain line, without what only [`sweep`] can do. It
/// joins every part of a line with all that it covers, and a zig zag of a hundred thousand
/// ridges under a wide line took minutes.
const MANY: usize = 20_000;

/// A path of the model as one that can be drawn. A closed one ends where it began.
pub fn bezier(p: &BezierPath) -> BezPath {
    let mut out = BezPath::new();
    let n = p.vertices.len();
    if n == 0 || !p.is_well_formed() {
        return out;
    }
    let at = |i: usize| Point::from((p.vertices[i][0], p.vertices[i][1]));
    let by = |v: [f64; 2]| Vec2::new(v[0], v[1]);
    out.move_to(at(0));
    let last = if p.closed { n } else { n - 1 };
    for i in 0..last {
        let j = (i + 1) % n;
        let (a, b) = (by(p.out_tangents[i]), by(p.in_tangents[j]));
        if a == Vec2::ZERO && b == Vec2::ZERO {
            out.line_to(at(j));
        } else {
            out.curve_to(at(i) + a, at(j) + b, at(j));
        }
    }
    if p.closed {
        out.close_path();
    }
    out
}

/// The model's form of a drawn path: one for each of its parts. Curves of the second degree
/// become ones of the third.
pub fn to_beziers(p: &BezPath) -> Vec<BezierPath> {
    let mut out: Vec<BezierPath> = Vec::new();
    let pair = |v: Vec2| [v.x, v.y];
    for el in p.iter() {
        let curve = |out: &mut Vec<BezierPath>, a: Option<Point>, b: Option<Point>, to: Point| {
            let Some(last) = out.last_mut() else { return };
            let from = last.vertices.last().map(|v| Point::from((v[0], v[1])));
            if let (Some(a), Some(from), Some(t)) = (a, from, last.out_tangents.last_mut()) {
                *t = pair(a - from);
            }
            last.vertices.push([to.x, to.y]);
            last.in_tangents.push(b.map_or([0.0; 2], |b| pair(b - to)));
            last.out_tangents.push([0.0; 2]);
        };
        match el {
            PathEl::MoveTo(p) => out.push(BezierPath {
                vertices: vec![[p.x, p.y]],
                in_tangents: vec![[0.0; 2]],
                out_tangents: vec![[0.0; 2]],
                closed: false,
                feather: Vec::new(),
            }),
            PathEl::LineTo(p) => curve(&mut out, None, None, p),
            PathEl::QuadTo(c, p) => {
                let last = out.last().and_then(|b| b.vertices.last());
                let from = last.map_or(p, |v| Point::from((v[0], v[1])));
                let toward = |a: Point| a + (c - a) * (2.0 / 3.0);
                curve(&mut out, Some(toward(from)), Some(toward(p)), p);
            }
            PathEl::CurveTo(a, b, p) => curve(&mut out, Some(a), Some(b), p),
            PathEl::ClosePath => {
                let Some(last) = out.last_mut() else { continue };
                last.closed = true;
                // Its end is its beginning: one vertex, with the tangents of both.
                let n = last.vertices.len();
                if n > 1 && last.vertices[0] == last.vertices[n - 1] {
                    last.in_tangents[0] = last.in_tangents[n - 1];
                    last.vertices.pop();
                    last.in_tangents.pop();
                    last.out_tangents.pop();
                }
            }
        }
    }
    out
}

/// A rectangle around `center`; its corners are rounded by `roundness`, as far as it goes.
/// It begins at the right of the top and goes clockwise.
pub fn rectangle(size: [f64; 2], center: [f64; 2], roundness: f64) -> BezPath {
    let [w, h] = size.map(|v| v.abs() / 2.0);
    let r = roundness.clamp(0.0, w.min(h));
    // The part of the radius a tangent takes for a quarter of a circle.
    let t = r * (1.0 - ARC);
    let c = Point::from((center[0], center[1]));
    let p = |x: f64, y: f64| c + Vec2::new(x, y);
    let mut out = BezPath::new();
    if r <= 0.0 {
        out.move_to(p(w, -h));
        out.line_to(p(w, h));
        out.line_to(p(-w, h));
        out.line_to(p(-w, -h));
        out.close_path();
        return out;
    }
    out.move_to(p(w, -h + r));
    out.line_to(p(w, h - r));
    out.curve_to(p(w, h - t), p(w - t, h), p(w - r, h));
    out.line_to(p(-w + r, h));
    out.curve_to(p(-w + t, h), p(-w, h - t), p(-w, h - r));
    out.line_to(p(-w, -h + r));
    out.curve_to(p(-w, -h + t), p(-w + t, -h), p(-w + r, -h));
    out.line_to(p(w - r, -h));
    out.curve_to(p(w - t, -h), p(w, -h + t), p(w, -h + r));
    out.close_path();
    out
}

/// Length of the tangents of a quarter of a circle, for a radius of 1.
pub(crate) const ARC: f64 = 0.552_284_749_830_793_4;

/// An ellipse around `center`, from its top, clockwise.
pub fn ellipse(size: [f64; 2], center: [f64; 2]) -> BezPath {
    let [w, h] = size.map(|v| v.abs() / 2.0);
    let c = Point::from((center[0], center[1]));
    let p = |x: f64, y: f64| c + Vec2::new(x * w, y * h);
    let mut out = BezPath::new();
    out.move_to(p(0.0, -1.0));
    out.curve_to(p(ARC, -1.0), p(1.0, -ARC), p(1.0, 0.0));
    out.curve_to(p(1.0, ARC), p(ARC, 1.0), p(0.0, 1.0));
    out.curve_to(p(-ARC, 1.0), p(-1.0, ARC), p(-1.0, 0.0));
    out.curve_to(p(-1.0, -ARC), p(-ARC, -1.0), p(0.0, -1.0));
    out.close_path();
    out
}

/// The numbers of a polygon or a star. Roundness is in percent; at 100 the corners of a
/// polygon are those of a circle, and beyond and below that it bends further.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Polygon {
    pub points: f64,
    pub center: [f64; 2],
    /// Degrees; the first corner is at the top.
    pub rotation: f64,
    pub outer: f64,
    pub outer_roundness: f64,
    /// Radius and roundness of the corners between, for a star.
    pub inner: Option<[f64; 2]>,
}

/// A polygon or a star with a whole number of corners, at least three.
pub fn polygon(p: &Polygon) -> BezPath {
    let corners = p.points.round().clamp(3.0, 1000.0) as usize;
    let n = if p.inner.is_some() {
        2 * corners
    } else {
        corners
    };
    let turn = std::f64::consts::TAU / n as f64;
    let first = (p.rotation - 90.0).to_radians();
    let center = Point::from((p.center[0], p.center[1]));
    let corner = |i: usize| {
        let [radius, round] = match p.inner {
            Some(inner) if i % 2 == 1 => inner,
            _ => [p.outer, p.outer_roundness],
        };
        let (s, c) = (first + turn * i as f64).sin_cos();
        // As long as the tangents of an arc from this corner to the next.
        let long = radius * 4.0 / 3.0 * (turn / 4.0).tan() * round / 100.0;
        (center + Vec2::new(c, s) * radius, Vec2::new(-s, c) * long)
    };
    let mut out = BezPath::new();
    let (mut at, mut tangent) = corner(0);
    out.move_to(at);
    for i in 1..=n {
        let (to, t) = corner(i % n);
        if tangent == Vec2::ZERO && t == Vec2::ZERO {
            out.line_to(to);
        } else {
            out.curve_to(at + tangent, to - t, to);
        }
        (at, tangent) = (to, t);
    }
    out.close_path();
    out
}

/// How a line is drawn along a path.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub width: f64,
    pub cap: LineCap,
    pub join: LineJoin,
    /// A corner sharper than this, its length by the width, is cut off.
    pub miter_limit: f64,
    /// Length of dashes and of the gaps between them, and where along them the path begins.
    pub dash: f64,
    pub gap: f64,
    pub offset: f64,
    /// Neither is a line as wide as it says all along.
    pub taper: Option<Taper>,
    pub wave: Option<Wave>,
}

impl Default for Line {
    fn default() -> Line {
        Line {
            width: 1.0,
            cap: LineCap::Butt,
            join: LineJoin::Miter,
            miter_limit: 4.0,
            dash: 0.0,
            gap: 0.0,
            offset: 0.0,
            taper: None,
            wave: None,
        }
    }
}

/// The outline of a line along `path`, to be filled with the non-zero rule. `scale` is how
/// many pixels one of its units is, so that curves are smooth when they are drawn large.
pub fn outline(path: &BezPath, line: &Line, scale: f64) -> BezPath {
    if line.width <= 0.0 || !line.width.is_finite() || !path.is_finite() {
        return BezPath::new();
    }
    // Only a damaged project has them, and numbers of this size do not make an outline.
    let far = path.control_box().size().max_side();
    if far + line.width > ENORMOUS {
        return BezPath::new();
    }
    let simple = path.elements().len() > MANY;
    if !simple && (line.taper.is_some() || line.wave.is_some() || is_tight(path, line.width / 2.0))
    {
        return sweep(path, line, scale);
    }
    let cap = match line.cap {
        LineCap::Butt => Cap::Butt,
        LineCap::Round => Cap::Round,
        LineCap::Square => Cap::Square,
    };
    let join = match line.join {
        LineJoin::Miter => Join::Miter,
        LineJoin::Round => Join::Round,
        LineJoin::Bevel => Join::Bevel,
    };
    let mut style = Stroke::new(line.width)
        .with_caps(cap)
        .with_join(join)
        .with_miter_limit(line.miter_limit.max(1.0));
    let tolerance = TOLERANCE / scale.clamp(1e-3, 1e3);
    let (dash, gap) = (line.dash.max(0.0), line.gap.max(0.0));
    // A dash without a gap is a gap as long as itself, as with one number in other programs.
    let gap = if gap > 0.0 { gap } else { dash };
    if dash > 0.0 {
        let long: f64 = path.segments().map(|s| length(&s, 0.1)).sum();
        if long / (dash + gap) < MAX_DASHES {
            style = style.with_dashes(line.offset.rem_euclid(dash + gap), [dash, gap]);
        }
    }
    // FIXME: on a few bends that `is_tight` lets through, this one is off by up to 1.3 units.
    // M-10,-10 C8,-28 29,-8 20,10 with a width of 23.608866628 and round ends and joins does
    // not cover (-12.43, 0.29), which is 1.2 inside. `a_round_line_is_all_that_is_near_its_path`
    // finds one in about 15 000 cases, so it fails in one run of 250.
    kurbo::stroke(
        path.iter(),
        &style,
        &StrokeOpts::default(),
        tolerance.max(1e-6),
    )
}

/// The largest factor by which a map makes lengths longer.
pub fn largest_scale(a: Affine) -> f64 {
    let [a, b, c, d, _, _] = a.as_coeffs();
    let (e, f) = ((a + d) / 2.0, (a - d) / 2.0);
    let (g, h) = ((c + b) / 2.0, (b - c) / 2.0);
    e.hypot(h) + f.hypot(g)
}

#[cfg(test)]
mod tests {
    use super::*;
    use kurbo::Shape;
    use proptest::prelude::*;

    fn area(p: &BezPath) -> f64 {
        p.area().abs()
    }

    #[test]
    fn shapes_have_their_areas() {
        let (r, pi) = (
            rectangle([40.0, 20.0], [5.0, 5.0], 0.0),
            std::f64::consts::PI,
        );
        assert!((area(&r) - 800.0).abs() < 1e-9);
        let round = rectangle([40.0, 20.0], [0.0, 0.0], 6.0);
        assert!((area(&round) - (800.0 - (4.0 - pi) * 36.0)).abs() < 0.05);
        // Rounder than it is wide: two half circles.
        let pill = rectangle([40.0, 20.0], [0.0, 0.0], 99.0);
        assert!((area(&pill) - (400.0 + pi * 100.0)).abs() < 0.1);
        assert!((area(&ellipse([40.0, 20.0], [1.0, 2.0])) - pi * 200.0).abs() < 0.2);
        let hexagon = Polygon {
            points: 6.0,
            center: [0.0; 2],
            rotation: 0.0,
            outer: 10.0,
            outer_roundness: 0.0,
            inner: None,
        };
        let want = 1.5 * 3f64.sqrt() * 100.0;
        assert!((area(&polygon(&hexagon)) - want).abs() < 1e-9);
        // Fully round it is a circle.
        let round = Polygon {
            outer_roundness: 100.0,
            ..hexagon
        };
        assert!((area(&polygon(&round)) - pi * 100.0).abs() < 0.01);
        let star = Polygon {
            points: 5.4,
            inner: Some([4.0, 0.0]),
            ..hexagon
        };
        let star = polygon(&star);
        assert_eq!(star.elements().len(), 12, "five corners, five between");
        let first = star.elements()[0];
        assert!(matches!(first, PathEl::MoveTo(p) if p.x.abs() < 1e-9 && p.y == -10.0));
    }

    #[test]
    fn a_wide_line_along_very_many_ridges_takes_no_minutes() {
        let mut p = BezPath::new();
        p.move_to((0.0, 0.0));
        for i in 1..100_000 {
            let (x, up) = (f64::from(i) * 0.003, f64::from(i % 2) * 10.0);
            p.curve_to((x + 1.0, 10.0 - up), (x - 1.0, up), (x, up));
        }
        let line = Line {
            width: 40.0,
            ..Line::default()
        };
        assert!(is_tight(&p, 20.0));
        let begun = std::time::Instant::now();
        let all = outline(&p, &line, 1.0).bounding_box();
        assert!(all.width() >= 299.0 && all.height() >= 49.0, "{all:?}");
        assert!(begun.elapsed().as_secs() < 10);
    }

    #[test]
    fn paths_of_the_model_go_there_and_back() {
        for closed in [true, false] {
            let p = BezierPath {
                vertices: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]],
                in_tangents: vec![[-2.0, 1.0], [0.0, 0.0], [3.0, 3.0]],
                out_tangents: vec![
                    [2.0, -1.0],
                    [0.0, 0.0],
                    if closed { [1.0, 4.0] } else { [0.0; 2] },
                ],
                closed,
                feather: Vec::new(),
            };
            let mut back = to_beziers(&bezier(&p));
            assert_eq!(back.len(), 1);
            let mut back = back.remove(0);
            if !closed {
                // An open path has nothing before its first vertex.
                back.in_tangents[0] = p.in_tangents[0];
            }
            assert_eq!(back, p);
        }
        assert!(to_beziers(&bezier(&BezierPath::default())).is_empty());
    }

    #[test]
    fn lines_have_width_ends_and_corners() {
        let mut p = BezPath::new();
        p.move_to((0.0, 0.0));
        p.line_to((30.0, 0.0));
        let of = |line: Line| area(&outline(&p, &line, 1.0));
        let line = Line {
            width: 4.0,
            ..Line::default()
        };
        assert!((of(line) - 120.0).abs() < 1e-6);
        let square = Line {
            cap: LineCap::Square,
            ..line
        };
        assert!((of(square) - 136.0).abs() < 1e-6);
        let round = Line {
            cap: LineCap::Round,
            ..line
        };
        let circle = std::f64::consts::PI * 4.0;
        assert!((of(round) - 120.0 - circle).abs() < 0.01);
        // Three dashes of 6 with gaps of 6, then the beginning of a gap.
        let dashed = Line { dash: 6.0, ..line };
        assert!((of(dashed) - 72.0).abs() < 1e-6);
        let moved = Line {
            offset: 6.0,
            ..dashed
        };
        assert!((of(moved) - 48.0).abs() < 1e-6, "it begins with a gap");
        // Dashes too fine to be drawn do not hang the program.
        let dust = Line {
            dash: 1e-7,
            gap: 1e-7,
            ..line
        };
        assert!((of(dust) - 120.0).abs() < 1e-6);
        let none = Line { width: 0.0, ..line };
        assert!(outline(&p, &none, 1.0).elements().is_empty());
    }

    #[test]
    fn paths_without_length() {
        let mut dot = BezPath::new();
        dot.move_to((5.0, 5.0));
        dot.line_to((5.0, 5.0));
        let mut closed = dot.clone();
        closed.close_path();
        let one = bezier(&BezierPath {
            vertices: vec![[1.0, 2.0]],
            in_tangents: vec![[0.0; 2]],
            out_tangents: vec![[0.0; 2]],
            closed: true,
            feather: Vec::new(),
        });
        for p in [dot, closed, one, BezPath::new()] {
            for cap in [LineCap::Butt, LineCap::Round, LineCap::Square] {
                let line = Line {
                    width: 4.0,
                    cap,
                    dash: 1.0,
                    ..Line::default()
                };
                let o = outline(&p, &line, 1.0);
                assert!(o.is_finite(), "{p:?}");
                assert!(area(&o) <= 16.0 + 1e-6);
            }
        }
        assert_eq!(rectangle([0.0, 0.0], [1.0, 1.0], 5.0).area(), 0.0);
        assert_eq!(ellipse([0.0, 9.0], [1.0, 1.0]).area(), 0.0);
    }

    #[test]
    fn scales_of_maps() {
        let a = Affine::rotate(0.7) * Affine::scale_non_uniform(3.0, 0.5) * Affine::rotate(1.1);
        assert!((largest_scale(a) - 3.0).abs() < 1e-9);
        assert!((largest_scale(Affine::scale_non_uniform(-2.0, 2.0)) - 2.0).abs() < 1e-9);
    }

    proptest! {
        /// Whatever a line is drawn along, its outline is made of numbers.
        #[test]
        fn outlines_are_finite(
            v in proptest::collection::vec([-50.0f64..50.0, -50.0f64..50.0], 0..7),
            t in proptest::collection::vec([-1.0f64..1.0, -1.0f64..1.0], 7),
            width in 0.0f64..30.0,
            dash in 0.0f64..5.0,
            closed in any::<bool>(),
        ) {
            let tangents: Vec<[f64; 2]> = t.iter().take(v.len()).map(|t| t.map(|x| (x * 3.0).round() * 20.0)).collect();
            let p = bezier(&BezierPath {
                in_tangents: tangents.clone(),
                out_tangents: tangents,
                vertices: v.iter().map(|v| v.map(|x| (x / 25.0).round() * 25.0)).collect(),
                closed,
                feather: Vec::new(),
            });
            for join in [LineJoin::Miter, LineJoin::Round, LineJoin::Bevel] {
                let line = Line { width, dash, join, cap: LineCap::Round, ..Line::default() };
                prop_assert!(outline(&p, &line, 1.0).is_finite());
            }
        }
    }
}
