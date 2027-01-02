// SPDX-License-Identifier: GPL-3.0-only
//! Paints, lines and geometry of an SVG file in the terms of a shape layer.

use super::draft::Reader;
use super::{Place, What};
use mish_core::drawing::{LineCap, LineJoin, PaintKind, ShapeKind, StrokeWidth};
use mish_core::layer::{BlendMode, props};
use mish_core::value::{BezierPath, Gradient, GradientStop, Value};
use mish_vector::kurbo::{Affine, BezPath, Point, Rect, Vec2};

/// A number of the file as one of ours, without the digits that an `f32` only seems to have:
/// 0.1 there is 0.1 here, not 0.10000000149.
pub(super) fn wide(x: f32) -> f64 {
    let x = f64::from(x);
    if !x.is_finite() || x == 0.0 {
        return 0.0;
    }
    // Seven digits are all an `f32` has.
    let decimals = 6 - x.abs().log10().floor() as i32;
    let unit = 10f64.powi(decimals.abs());
    if decimals >= 0 {
        (x * unit).round() / unit
    } else {
        (x / unit).round() * unit
    }
}

/// A transparency of the file, from 0 to 1.
pub(super) fn part(o: usvg::Opacity) -> f64 {
    wide(o.get())
}

/// Without the noise of a calculation: 99.99999999999999 is 100.
pub(super) fn tidy(x: f64) -> f64 {
    (x * 1e9).round() / 1e9 + 0.0
}

pub(super) fn affine(t: usvg::Transform) -> Affine {
    Affine::new([t.sx, t.ky, t.kx, t.sy, t.tx, t.ty].map(wide))
}

/// Whether a map can be undone. One that cannot presses everything flat.
pub(super) fn turns_back(by: Affine) -> bool {
    let d = by.determinant();
    d.is_finite() && d.abs() > 1e-18 && by.as_coeffs().iter().all(|c| c.is_finite())
}

pub(super) fn path(p: &usvg::tiny_skia_path::Path) -> BezPath {
    use usvg::tiny_skia_path::PathSegment as S;
    let at = |p: usvg::tiny_skia_path::Point| Point::new(wide(p.x), wide(p.y));
    let mut out = BezPath::new();
    for s in p.segments() {
        match s {
            S::MoveTo(p) => out.move_to(at(p)),
            S::LineTo(p) => out.line_to(at(p)),
            S::QuadTo(a, p) => out.quad_to(at(a), at(p)),
            S::CubicTo(a, b, p) => out.curve_to(at(a), at(b), at(p)),
            S::Close => out.close_path(),
        }
    }
    out
}

/// A path in the place that `by` takes it to.
pub(super) fn moved(p: &BezierPath, by: Affine) -> BezierPath {
    let [a, b, c, d, _, _] = by.as_coeffs();
    let at = |v: &[f64; 2]| {
        let q = by * Point::new(v[0], v[1]);
        [q.x, q.y]
    };
    let along = |v: &[f64; 2]| [a * v[0] + c * v[1], b * v[0] + d * v[1]];
    BezierPath {
        vertices: p.vertices.iter().map(at).collect(),
        in_tangents: p.in_tangents.iter().map(along).collect(),
        out_tangents: p.out_tangents.iter().map(along).collect(),
        closed: p.closed,
        feather: p.feather.clone(),
        round: p.round.clone(),
    }
}

/// An outline of a clip: closed, as all of them count, also those the file leaves open. None
/// if there is nothing inside it.
pub(super) fn closed(mut p: BezierPath) -> Option<BezierPath> {
    let n = p.vertices.len();
    if !p.closed && n > 1 && p.vertices[0] == p.vertices[n - 1] {
        p.in_tangents[0] = p.in_tangents[n - 1];
        p.vertices.pop();
        p.in_tangents.pop();
        p.out_tangents.pop();
    }
    p.closed = true;
    let straight = |t: &[f64; 2]| *t == [0.0; 2];
    let bent = !p.in_tangents.iter().chain(&p.out_tangents).all(straight);
    (bent || p.vertices.len() > 2).then_some(p)
}

/// A map as the values of a group of shapes: where it is, how large, turned and leaning. The
/// group turns, leans and grows around its anchor at zero, so these are all it takes.
pub(super) fn placed(by: Affine) -> Vec<(&'static str, Value)> {
    if by == Affine::IDENTITY {
        return Vec::new();
    }
    let [a, b, c, d, e, f] = by.as_coeffs();
    let mut out = vec![(props::POSITION, Value::Vec2([e, f]))];
    let wide = a.hypot(b);
    if wide <= 0.0 {
        return out;
    }
    // What is left of the second axis when the turn of the first is taken back: its lean and
    // its length.
    let (cos, sin) = (a / wide, b / wide);
    let (across, high) = (c * cos + d * sin, d * cos - c * sin);
    let lean = if high == 0.0 { 0.0 } else { -across / high };
    let scale = [wide, high].map(|s| tidy(s * 100.0));
    out.push((props::SCALE, Value::Vec2(scale)));
    let turn = tidy(b.atan2(a).to_degrees());
    out.push((props::ROTATION_Z, Value::Scalar(turn)));
    let lean = tidy(lean.atan().to_degrees());
    out.push((props::SKEW, Value::Scalar(lean)));
    out
}

/// A map as the place of a layer, and of one that it is tied to if that is not enough: a layer
/// turns and stretches, but it leans only when one that is stretched holds one that is turned.
pub(crate) fn laid(by: Affine) -> (Place, Option<Place>) {
    let [a, b, c, d, e, f] = by.as_coeffs();
    let position = [e, f].map(tidy);
    let (wide, tall) = (a.hypot(b), c.hypot(d));
    let straight = (a * c + b * d).abs() <= 1e-6 * wide * tall;
    let turn = |t: f64| tidy(t.to_degrees());
    if straight {
        let high = if a * d - b * c < 0.0 { -tall } else { tall };
        let place = Place {
            position,
            scale: [wide, high].map(|s| tidy(s * 100.0)),
            rotation: turn(b.atan2(a)),
        };
        return (place, None);
    }
    // Any map is a turn, a stretch along the axes and one more turn.
    let (p, q) = ((a + d) / 2.0, (a - d) / 2.0);
    let (r, s) = ((b + c) / 2.0, (b - c) / 2.0);
    let (sum, diff) = (p.hypot(s), q.hypot(r));
    let (one, two) = (r.atan2(q), s.atan2(p));
    let outer = Place {
        position,
        scale: [sum + diff, sum - diff].map(|s| tidy(s * 100.0)),
        rotation: turn((two + one) / 2.0),
    };
    let inner = Place {
        rotation: turn((two - one) / 2.0),
        ..Place::default()
    };
    (inner, Some(outer))
}

pub(super) fn blend(mode: usvg::BlendMode) -> BlendMode {
    use usvg::BlendMode as B;
    match mode {
        B::Normal => BlendMode::Normal,
        B::Multiply => BlendMode::Multiply,
        B::Screen => BlendMode::Screen,
        B::Overlay => BlendMode::Overlay,
        B::Darken => BlendMode::Darken,
        B::Lighten => BlendMode::Lighten,
        B::ColorDodge => BlendMode::ColorDodge,
        B::ColorBurn => BlendMode::ColorBurn,
        B::HardLight => BlendMode::HardLight,
        B::SoftLight => BlendMode::SoftLight,
        B::Difference => BlendMode::Difference,
        B::Exclusion => BlendMode::Exclusion,
        B::Hue => BlendMode::Hue,
        B::Saturation => BlendMode::Saturation,
        B::Color => BlendMode::Color,
        B::Luminosity => BlendMode::Luminosity,
        B::PlusLighter => BlendMode::Add,
    }
}

/// What a fill or a stroke is painted with.
pub(super) struct Painted {
    pub kind: PaintKind,
    pub values: Vec<(&'static str, Value)>,
    /// Of a radial gradient that is not round: the map from the space in which it is.
    pub stretch: Option<Affine>,
}

fn rgb(c: usvg::Color, alpha: f64) -> [f64; 4] {
    let part = |v: u8| f64::from(v) / 255.0;
    [part(c.red), part(c.green), part(c.blue), alpha]
}

/// The paint of the fill, or of the stroke if `line`, of the thing called `at`. None for what
/// cannot be carried over.
pub(super) fn painted(
    r: &mut Reader<'_>,
    paint: &usvg::Paint,
    opacity: f64,
    at: &str,
    line: bool,
) -> Option<Painted> {
    let plain = |color: [f64; 4], opacity: f64| Painted {
        kind: PaintKind::Color,
        values: vec![
            (props::OPACITY, Value::Scalar(opacity * 100.0)),
            (props::COLOR, Value::Color(color)),
        ],
        stretch: None,
    };
    // A gradient without a length is all of its last colour.
    let last = |g: &usvg::BaseGradient| {
        let s = g.stops().last()?;
        Some(plain(rgb(s.color(), 1.0), opacity * part(s.opacity())))
    };
    let stops = |r: &mut Reader<'_>, g: &usvg::BaseGradient| {
        if g.spread_method() != usvg::SpreadMethod::Pad {
            r.note(What::Spread, at);
        }
        let stop = |s: &usvg::Stop| GradientStop {
            at: wide(s.offset().get()),
            color: rgb(s.color(), part(s.opacity())),
        };
        Gradient {
            stops: g.stops().iter().map(stop).collect(),
        }
    };
    let gradient = |kind, stops: Gradient, from: Point, to: Point, stretch| Painted {
        kind,
        values: vec![
            (props::OPACITY, Value::Scalar(opacity * 100.0)),
            (props::GRADIENT, Value::Gradient(stops)),
            (props::START, Value::Vec2([from.x, from.y])),
            (props::END, Value::Vec2([to.x, to.y])),
        ],
        stretch,
    };
    match paint {
        usvg::Paint::Color(c) => Some(plain(rgb(*c, 1.0), opacity)),
        usvg::Paint::LinearGradient(g) => {
            let by = affine(g.transform());
            let from = Point::new(wide(g.x1()), wide(g.y1()));
            let along = Point::new(wide(g.x2()), wide(g.y2())) - from;
            let Some((from, to)) = ends(by, from, along) else {
                return last(g);
            };
            let stops = stops(r, g);
            Some(gradient(PaintKind::Linear, stops, from, to, None))
        }
        usvg::Paint::RadialGradient(g) => {
            let by = affine(g.transform());
            let radius = wide(g.r().get());
            if !turns_back(by) || radius <= 0.0 {
                return last(g);
            }
            if g.fx() != g.cx() || g.fy() != g.cy() || g.fr().get() > 0.0 {
                r.note(What::FocalPoint, at);
            }
            let stops = stops(r, g);
            let center = Point::new(wide(g.cx()), wide(g.cy()));
            let edge = center + Vec2::new(radius, 0.0);
            // Turned, grown evenly or mirrored it is still round; anything else makes an
            // ellipse of it, which a gradient here is not.
            let [a, b, c, d, _, _] = by.as_coeffs();
            let size = a.hypot(b).max(c.hypot(d));
            let off = ((a - d).abs() + (b + c).abs()).min((a + d).abs() + (b - c).abs());
            let round = off <= 1e-6 * size;
            if round || line {
                if !round {
                    r.note(What::StretchedLine, at);
                }
                let (center, edge) = (by * center, by * edge);
                return Some(gradient(PaintKind::Radial, stops, center, edge, None));
            }
            Some(gradient(PaintKind::Radial, stops, center, edge, Some(by)))
        }
        // It is a layer of its own.
        usvg::Paint::Pattern(_) => None,
    }
}

/// Where a linear gradient begins and ends that goes from `from` by `along` in a space that
/// `by` maps. Under any map its colours still lie in straight bands, but across a line that
/// is not the moved one if the map leans or stretches. None if it has no length.
pub(super) fn ends(by: Affine, from: Point, along: Vec2) -> Option<(Point, Point)> {
    let [a, b, c, d, _, _] = by.as_coeffs();
    let length = along.hypot2();
    if !turns_back(by) || length <= 0.0 {
        return None;
    }
    // How fast the place in the gradient grows, as a direction: the map's transpose undone.
    let det = a * d - b * c;
    let grows = Vec2::new(d * along.x - b * along.y, a * along.y - c * along.x) / (det * length);
    let from = by * from;
    let step = grows.hypot2();
    (step.is_finite() && step > 0.0).then(|| (from, from + grows / step))
}

/// How a stroke is drawn, apart from its paint.
pub(super) struct Lined {
    cap: LineCap,
    join: LineJoin,
    /// For each stroke it takes: one has dashes of one length only.
    pub strokes: Vec<Vec<(&'static str, Value)>>,
}

impl Lined {
    pub fn kind(&self, paint: PaintKind) -> ShapeKind {
        ShapeKind::Stroke {
            paint,
            cap: self.cap,
            join: self.join,
            width: StrokeWidth::Even,
        }
    }
}

/// Dashes of more lengths than this are not kept: each of them is a stroke.
const MAX_DASHES: usize = 16;

pub(super) fn line(r: &mut Reader<'_>, s: &usvg::Stroke, at: &str) -> Lined {
    let n = |name, v: f32| (name, Value::Scalar(wide(v)));
    let values = vec![
        n(props::STROKE_WIDTH, s.width().get()),
        n(props::MITER_LIMIT, s.miterlimit().get()),
    ];
    let mut strokes = Vec::new();
    if let Some(list) = s.dasharray() {
        let mut pairs: Vec<[f64; 2]> = list
            .chunks(2)
            .map(|p| [wide(p[0]), wide(p.get(1).copied().unwrap_or(0.0))])
            .collect();
        if pairs.iter().all(|p| *p == pairs[0]) {
            pairs.truncate(1);
        }
        if pairs.len() > MAX_DASHES {
            r.note(What::Dashes, at);
            pairs.truncate(1);
        }
        let all: f64 = pairs.iter().flatten().sum();
        let gaps = pairs.iter().any(|[_, gap]| *gap > 0.0);
        let mut begins = 0.0;
        // Without a gap it is one line, here as there. Without a dash it is dots under round
        // ends, and a dash here has to have a length. Of several dashes each is a stroke of
        // its own, which waits while the others are drawn.
        for [dash, gap] in pairs.into_iter().filter(|_| gaps) {
            let mut one = values.clone();
            let offset = wide(s.dashoffset()) - begins;
            one.extend([
                (props::DASH, Value::Scalar(dash.max(1e-3))),
                (props::GAP, Value::Scalar(tidy(all - dash))),
                (props::DASH_OFFSET, Value::Scalar(tidy(offset))),
            ]);
            strokes.push(one);
            begins += dash + gap;
        }
    }
    if strokes.is_empty() {
        strokes.push(values);
    }
    Lined {
        cap: match s.linecap() {
            usvg::LineCap::Butt => LineCap::Butt,
            usvg::LineCap::Round => LineCap::Round,
            usvg::LineCap::Square => LineCap::Square,
        },
        join: match s.linejoin() {
            usvg::LineJoin::Miter | usvg::LineJoin::MiterClip => LineJoin::Miter,
            usvg::LineJoin::Round => LineJoin::Round,
            usvg::LineJoin::Bevel => LineJoin::Bevel,
        },
        strokes,
    }
}

fn bounds(p: &BezierPath) -> Option<Rect> {
    let mut points = p.vertices.iter().map(|v| Point::new(v[0], v[1]));
    let first = points.next()?;
    Some(points.fold(Rect::from_points(first, first), |r, p| r.union_pt(p)))
}

/// Whether one of the outlines may lie in or over another.
pub(super) fn overlap(outlines: &[BezierPath]) -> bool {
    let boxes: Vec<Rect> = outlines.iter().filter_map(bounds).collect();
    let meet = |a: &Rect, b: &Rect| a.x0 < b.x1 && b.x0 < a.x1 && a.y0 < b.y1 && b.y0 < a.y1;
    (0..boxes.len()).any(|i| boxes[..i].iter().any(|b| meet(&boxes[i], b)))
}

/// Whether the outlines of a clip are one rectangle that lies straight and has all of `canvas`
/// in it, once `by` has taken it to where the canvas is. Such a clip cuts nothing.
pub(super) fn covers(set: &[BezierPath], by: Affine, canvas: Rect) -> bool {
    let [one] = set else { return false };
    let straight = one
        .in_tangents
        .iter()
        .chain(&one.out_tangents)
        .all(|t| *t == [0.0; 2]);
    if !one.closed || !straight || one.vertices.len() != 4 {
        return false;
    }
    let at: Vec<Point> = one
        .vertices
        .iter()
        .map(|v| by * Point::new(v[0], v[1]))
        .collect();
    let near = 1e-5 * (canvas.width() + canvas.height());
    // Each side goes along one axis only.
    let sides = (0..4).all(|i| {
        let d = at[(i + 1) % 4] - at[i];
        (d.x.abs() <= near) != (d.y.abs() <= near)
    });
    let all = at[1..]
        .iter()
        .fold(Rect::from_points(at[0], at[0]), |r, p| r.union_pt(*p));
    sides
        && all.x0 <= canvas.x0 + near
        && all.y0 <= canvas.y0 + near
        && all.x1 >= canvas.x1 - near
        && all.y1 >= canvas.y1 - near
}

/// A rectangle of the file where `by` takes it, as an outline.
pub(super) fn boxed(r: Rect, by: Affine) -> BezierPath {
    let corners = [(r.x0, r.y0), (r.x1, r.y0), (r.x1, r.y1), (r.x0, r.y1)];
    let at = |(x, y)| {
        let p = by * Point::new(x, y);
        [p.x, p.y]
    };
    BezierPath {
        vertices: corners.into_iter().map(at).collect(),
        in_tangents: vec![[0.0; 2]; 4],
        out_tangents: vec![[0.0; 2]; 4],
        closed: true,
        ..BezierPath::default()
    }
}

pub(super) fn rect(r: usvg::Rect) -> Rect {
    Rect::new(
        wide(r.left()),
        wide(r.top()),
        wide(r.right()),
        wide(r.bottom()),
    )
}

/// Whether `a` holds all of `b`, but for the noise of a calculation.
pub(super) fn holds(a: Rect, b: Rect) -> bool {
    let near = 1e-3 * (a.width() + a.height());
    b.x0 >= a.x0 - near && b.y0 >= a.y0 - near && b.x1 <= a.x1 + near && b.y1 <= a.y1 + near
}

/// One straight colour with its alpha above another one.
pub(super) fn above(top: [f64; 4], under: [f64; 4]) -> [f64; 4] {
    let rest = under[3] * (1.0 - top[3]);
    let alpha = top[3] + rest;
    if alpha <= 0.0 {
        return [0.0; 4];
    }
    let mix = |i: usize| (top[i] * top[3] + under[i] * rest) / alpha;
    [mix(0), mix(1), mix(2), alpha]
}
