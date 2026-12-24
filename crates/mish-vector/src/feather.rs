// SPDX-License-Identifier: GPL-3.0-only
//! Edges that are soft by a different width at every vertex: from the path outwards, or
//! inwards, the area fades out until where its softness ends.
//!
//! Bands go along the path, from it to where the softness ends there. Every pixel in a band
//! knows how far across it is; where bands lie on each other the one counts in which it is
//! nearer to the path.

use crate::ops::length;
use crate::raster::Coverage;
use kurbo::{Affine, BezPath, CubicBez, ParamCurve, PathSeg, Point, Vec2};
use mish_core::value::BezierPath;

/// How far, in pixels, a band may be from where it should be: nobody sees that in something
/// that is soft.
const OFF: f64 = 0.05;

/// From one end of a band to the other it gets no wider than this, in pixels.
const WIDER: f64 = 0.1;

/// A band begins this many pixels before the path, so that no pixel at the edge is left out.
const BEFORE: f64 = 1.5;

/// A corner of a band in pixels: how far across it is, 0 at the path and 1 at the end, and
/// how much it counts. A band thinner than a pixel does not: there the edge itself is right.
#[derive(Clone, Copy, Debug)]
struct Corner {
    at: Point,
    across: f64,
    counts: f64,
}

/// What is in the bands of one side, 0 where there are none.
type Side = Vec<[Corner; 3]>;

/// The coverage of a mask whose edge is soft by its vertices. `hard` is what it covers with
/// a hard edge that has grown by `grown` units.
pub fn soften(
    path: &BezierPath,
    grown: f64,
    hard: Option<Coverage>,
    to_px: Affine,
    clip: [i32; 4],
) -> Option<Coverage> {
    let (out, inn) = bands(path, grown, to_px);
    if out.is_empty() && inn.is_empty() {
        return hard;
    }
    // All that it may reach.
    let mut area = hard.as_ref().map(|c| {
        let end = |a: i32, n: usize| a + n as i32;
        [c.x, c.y, end(c.x, c.width), end(c.y, c.height)]
    });
    for c in out.iter().flatten() {
        let near = |v: f64, lo: i32, hi: i32| v.clamp(f64::from(lo), f64::from(hi)) as i32;
        let (x0, x1) = (c.at.x.floor(), c.at.x.ceil());
        let (y0, y1) = (c.at.y.floor(), c.at.y.ceil());
        let own = [
            near(x0, clip[0], clip[2]),
            near(y0, clip[1], clip[3]),
            near(x1, clip[0], clip[2]),
            near(y1, clip[1], clip[3]),
        ];
        area = Some(area.map_or(own, |a| {
            [
                a[0].min(own[0]),
                a[1].min(own[1]),
                a[2].max(own[2]),
                a[3].max(own[3]),
            ]
        }));
    }
    let [x, y, x1, y1] = area?;
    if x >= x1 || y >= y1 {
        return None;
    }
    let (width, height) = ((x1 - x) as usize, (y1 - y) as usize);
    let mut data = vec![0f32; width * height];
    let draw = |first: usize, rows: &mut [f32]| {
        let mut far = vec![0f32; rows.len()];
        let top = y + first as i32;
        fill(&out, [x, top], width, &mut far);
        let mut deep = vec![0f32; if inn.is_empty() { 0 } else { rows.len() }];
        if !inn.is_empty() {
            fill(&inn, [x, top], width, &mut deep);
        }
        for (i, v) in rows.iter_mut().enumerate() {
            let (px, py) = (x + (i % width) as i32, top + (i / width) as i32);
            let own = hard.as_ref().map_or(0.0, |c| at(c, px, py));
            // Inside something may be missing, outside something is there.
            let missing = deep.get(i).copied().unwrap_or(0.0);
            *v = own * (1.0 - missing) + (1.0 - own) * far[i];
        }
    };
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    if width * height < 1 << 17 || threads == 1 {
        draw(0, &mut data);
    } else {
        let share = height.div_ceil(threads);
        std::thread::scope(|s| {
            for (i, rows) in data.chunks_mut(share * width).enumerate() {
                let draw = &draw;
                s.spawn(move || draw(i * share, rows));
            }
        });
    }
    Some(Coverage {
        x,
        y,
        width,
        height,
        data,
    })
}

fn at(c: &Coverage, x: i32, y: i32) -> f32 {
    let (i, j) = (x - c.x, y - c.y);
    if i < 0 || j < 0 || i >= c.width as i32 || j >= c.height as i32 {
        return 0.0;
    }
    c.data[j as usize * c.width + i as usize]
}

/// How much is left at a place that far across, 1 at the path and 0 where it ends.
fn left(across: f64) -> f64 {
    let t = across.clamp(0.0, 1.0);
    1.0 - t * t * (3.0 - 2.0 * t)
}

/// The most of the bands at every pixel of some rows.
fn fill(bands: &[[Corner; 3]], [left_px, top]: [i32; 2], width: usize, out: &mut [f32]) {
    /// Edges belong to the pieces on both sides, whatever is rounded: none of them may
    /// leave a gap.
    const BOTH: f64 = 1e-6;
    let bottom = top + (out.len() / width) as i32;
    let right = left_px + width as i32;
    let clip = |v: f64, lo: i32, hi: i32| v.clamp(f64::from(lo), f64::from(hi)) as i32;
    for t in bands {
        let [a, b, c] = t.map(|c| c.at);
        let area = (b - a).cross(c - a);
        if area.abs() < 1e-12 {
            continue;
        }
        let (low, high) = (a.y.min(b.y).min(c.y), a.y.max(b.y).max(c.y));
        let rows = clip((low - 0.5 - BOTH).ceil(), top, bottom)
            ..clip((high - 0.5 + BOTH).floor() + 1.0, top, bottom);
        // How the share of the first two corners changes from pixel to pixel.
        let (du, dv) = ((b.y - c.y) / area, (c.y - a.y) / area);
        for y in rows {
            let y_mid = f64::from(y) + 0.5;
            let (mut from, mut to) = (f64::INFINITY, f64::NEG_INFINITY);
            for (p, q) in [(a, b), (b, c), (c, a)] {
                let (p, q) = if p.y <= q.y { (p, q) } else { (q, p) };
                if y_mid < p.y - BOTH || y_mid > q.y + BOTH {
                    continue;
                }
                let high = q.y - p.y;
                if high < BOTH {
                    from = from.min(p.x.min(q.x));
                    to = to.max(p.x.max(q.x));
                    continue;
                }
                let x = p.x + (q.x - p.x) * ((y_mid - p.y) / high).clamp(0.0, 1.0);
                from = from.min(x);
                to = to.max(x);
            }
            if from > to {
                continue;
            }
            let x0 = clip((from - 0.5 - BOTH).ceil(), left_px, right);
            let x1 = clip((to - 0.5 + BOTH).floor() + 1.0, left_px, right);
            if x0 >= x1 {
                continue;
            }
            let p = Point::new(f64::from(x0) + 0.5, y_mid);
            let mut u = (b - p).cross(c - p) / area;
            let mut v = (c - p).cross(a - p) / area;
            let row = (y - top) as usize * width;
            let first = row + (x0 - left_px) as usize;
            for o in &mut out[first..first + (x1 - x0) as usize] {
                let w = 1.0 - u - v;
                let across = u * t[0].across + v * t[1].across + w * t[2].across;
                let counts = u * t[0].counts + v * t[1].counts + w * t[2].counts;
                let value = (left(across) * counts.clamp(0.0, 1.0)) as f32;
                if value > *o {
                    *o = value;
                }
                u += du;
                v += dv;
            }
        }
    }
}

/// One place on the path.
#[derive(Clone, Copy)]
struct Place {
    at: Point,
    /// Away from the area.
    out: Vec2,
    soft: f64,
}

/// Where the softness ends, for the screen: along the path and around its corners. `scale`
/// is how many pixels a unit is there. Empty if the edge is hard.
pub fn boundary(path: &BezierPath, grown: f64, scale: f64) -> BezPath {
    let mut line = BezPath::new();
    let n = path.vertices.len();
    if n < 2 || path.feather.is_empty() || !path.closed || !path.is_well_formed() {
        return line;
    }
    let turned = way_around(path);
    let mut last: Option<Place> = None;
    let mut add = |p: &Place| {
        let at = p.at + p.out * (grown + p.soft);
        // `is_empty` is true for a path that has only begun.
        if line.elements().is_empty() {
            line.move_to(at);
        } else {
            line.line_to(at);
        }
    };
    let mut first = None;
    for i in 0..n {
        let places = along(path, i, &segment(path, i), turned, scale);
        if let (Some(a), Some(b)) = (&last, places.first()) {
            around_corner(a, b, grown, scale).iter().for_each(&mut add);
        }
        places.iter().for_each(&mut add);
        first = first.or(places.first().copied());
        last = places.last().copied().or(last);
    }
    if let (Some(a), Some(b)) = (&last, &first) {
        around_corner(a, b, grown, scale).iter().for_each(&mut add);
        line.close_path();
    }
    line
}

/// The direction out of the area at vertex `i`, halfway between its two sides.
pub fn outwards(path: &BezierPath, i: usize) -> Option<Vec2> {
    let n = path.vertices.len();
    if n < 2 || i >= n || !path.is_well_formed() {
        return None;
    }
    let turned = way_around(path);
    let out = |s: &CubicBez, t: f64| {
        let h = heading(s, t);
        Vec2::new(h.y, -h.x) * turned
    };
    let (before, after) = (segment(path, (i + n - 1) % n), segment(path, i));
    let both = out(&before, 1.0) + out(&after, 0.0);
    let long = both.hypot();
    Some(if long > 1e-6 {
        both / long
    } else {
        out(&after, 0.0)
    })
}

/// 1 for a path that goes around clockwise as seen on the screen, -1 for the other way.
fn way_around(path: &BezierPath) -> f64 {
    // Twice the area, with the sign of the way it goes around.
    let around: f64 = (0..path.vertices.len())
        .map(|i| {
            let s = segment(path, i);
            let points: Vec<Point> = (0..=8).map(|k| s.eval(f64::from(k) / 8.0)).collect();
            let two = points.windows(2);
            two.map(|w| w[0].to_vec2().cross(w[1].to_vec2()))
                .sum::<f64>()
        })
        .sum();
    if around >= 0.0 { 1.0 } else { -1.0 }
}

/// The bands outside of the path and those inside.
fn bands(path: &BezierPath, grown: f64, to_px: Affine) -> (Side, Side) {
    let n = path.vertices.len();
    let mut sides = (Vec::new(), Vec::new());
    if n < 2 || path.feather.is_empty() || !path.closed || !path.is_well_formed() {
        return sides;
    }
    let scale = crate::geometry::largest_scale(to_px);
    let segs: Vec<CubicBez> = (0..n).map(|i| segment(path, i)).collect();
    let turned = way_around(path);
    let mut before: Option<Place> = None;
    let mut first: Option<Place> = None;
    for (i, s) in segs.iter().enumerate() {
        let places = along(path, i, s, turned, scale);
        for w in places.windows(2) {
            band(&w[0], &w[1], grown, to_px, scale, &mut sides);
        }
        if let (Some(a), Some(b)) = (before, places.first()) {
            corner(&a, b, grown, to_px, scale, &mut sides);
        }
        first = first.or(places.first().copied());
        before = places.last().copied().or(before);
    }
    if let (Some(a), Some(b)) = (before, first) {
        corner(&a, &b, grown, to_px, scale, &mut sides);
    }
    sides
}

fn segment(p: &BezierPath, i: usize) -> CubicBez {
    let j = (i + 1) % p.vertices.len();
    let at = |v: [f64; 2], t: [f64; 2]| Point::new(v[0] + t[0], v[1] + t[1]);
    let (a, b) = (p.vertices[i], p.vertices[j]);
    let zero = [0.0; 2];
    if p.out_tangents[i] == zero && p.in_tangents[j] == zero {
        // Without tangents it would not be gone along evenly.
        let (a, b) = (at(a, zero), at(b, zero));
        return CubicBez::new(a, a.lerp(b, 1.0 / 3.0), a.lerp(b, 2.0 / 3.0), b);
    }
    CubicBez::new(
        at(a, zero),
        at(a, p.out_tangents[i]),
        at(b, p.in_tangents[j]),
        at(b, zero),
    )
}

/// Places along segment `i`, near enough to each other for straight bands.
fn along(path: &BezierPath, i: usize, s: &CubicBez, turned: f64, scale: f64) -> Vec<Place> {
    let j = (i + 1) % path.vertices.len();
    let long = length(&PathSeg::Cubic(*s), 1e-3);
    if long < 1e-9 {
        return Vec::new();
    }
    let widest = path.feather_at(i).abs().max(path.feather_at(j).abs());
    let legs = [s.p1 - s.p0, s.p2 - s.p1, s.p3 - s.p2];
    let legs: Vec<Vec2> = legs.into_iter().filter(|v| v.hypot() > 1e-9).collect();
    let bend: f64 = legs
        .windows(2)
        .map(|w| w[0].cross(w[1]).atan2(w[0].dot(w[1])).abs())
        .sum();
    // By how far a chord may be from the arc of the outer end of a band.
    let step = (8.0 * OFF / ((widest + long) * scale).max(1.0)).sqrt();
    // The last bit of a number must not decide whether there is one more band.
    let whole = |v: f64| (v - 1e-6).ceil();
    let mut n = whole(bend / step);
    // Where it gets wider each band is wider at one end: by so little that it cannot be seen.
    let change = (path.feather_at(i) - path.feather_at(j)).abs() * scale;
    n = n.max(whole(change / WIDER));
    let n = n.clamp(1.0, 512.0) as usize;
    let mut far = 0.0;
    let mut last = s.p0;
    let mut out = Vec::with_capacity(n + 1);
    for k in 0..=n {
        let t = k as f64 / n as f64;
        let at = s.eval(t);
        far += (at - last).hypot();
        last = at;
        let heading = heading(s, t);
        out.push((at, Vec2::new(heading.y, -heading.x) * turned, far));
    }
    let all = far.max(1e-12);
    let place = |(at, out, far): (Point, Vec2, f64)| Place {
        at,
        out,
        soft: path.feather_between(i, j, far / all),
    };
    out.into_iter().map(place).collect()
}

fn heading(s: &CubicBez, t: f64) -> Vec2 {
    let u = 1.0 - t;
    let (a, b, d) = (s.p1 - s.p0, s.p2 - s.p1, s.p3 - s.p2);
    let v = u * u * a + 2.0 * u * t * b + t * t * d;
    let unit = |v: Vec2| {
        let long = v.hypot();
        (long > 1e-9).then(|| v / long)
    };
    let chord = if t < 0.5 { s.p2 - s.p0 } else { s.p3 - s.p1 };
    unit(v)
        .or_else(|| unit(chord))
        .or_else(|| unit(s.p3 - s.p0))
        .unwrap_or(Vec2::new(1.0, 0.0))
}

/// The two ends of a band at a place, a little before the path and where the softness ends.
fn ends(p: &Place, inwards: bool, grown: f64, to_px: Affine, scale: f64) -> [Corner; 2] {
    let soft = if inwards { -p.soft } else { p.soft }.max(0.0);
    let way = if inwards { -p.out } else { p.out };
    let edge = p.at + p.out * grown;
    let before = BEFORE / scale.max(1e-9);
    let px = soft * scale;
    let counts = (px / 2.0).clamp(0.0, 1.0);
    let corner = |far: f64| Corner {
        at: to_px * (edge + way * far),
        across: if soft > 0.0 { far / soft } else { far.signum() },
        counts,
    };
    [corner(-before), corner(soft)]
}

fn band(a: &Place, b: &Place, grown: f64, to_px: Affine, scale: f64, sides: &mut (Side, Side)) {
    for inwards in [false, true] {
        let some = |p: &Place| if inwards { p.soft < 0.0 } else { p.soft > 0.0 };
        if !some(a) && !some(b) {
            continue;
        }
        let [a0, a1] = ends(a, inwards, grown, to_px, scale);
        let [b0, b1] = ends(b, inwards, grown, to_px, scale);
        let side = if inwards { &mut sides.1 } else { &mut sides.0 };
        side.push([a0, a1, b1]);
        side.push([a0, b1, b0]);
    }
}

/// Around a corner on the side where the bands leave a gap.
fn corner(a: &Place, b: &Place, grown: f64, to_px: Affine, scale: f64, sides: &mut (Side, Side)) {
    if a.soft == 0.0 {
        return;
    }
    let mut last = *a;
    for next in around_corner(a, b, grown, scale) {
        band(&last, &next, grown, to_px, scale, sides);
        last = next;
    }
}

/// Places at a corner that turn from one side to the other.
fn around_corner(a: &Place, b: &Place, grown: f64, scale: f64) -> Vec<Place> {
    let turn = a.out.cross(b.out).atan2(a.out.dot(b.out));
    if turn.abs() < 1e-6 {
        return Vec::new();
    }
    let widest = (a.soft.abs() + grown.abs()) * scale;
    let step = (8.0 * OFF / widest.max(1.0)).sqrt();
    let n = (turn.abs() / step - 1e-6).ceil().clamp(1.0, 256.0) as usize;
    let place = |k: usize| {
        let (s, c) = (turn * k as f64 / n as f64).sin_cos();
        Place {
            out: Vec2::new(c * a.out.x - s * a.out.y, s * a.out.x + c * a.out.y),
            ..*a
        }
    };
    (1..=n).map(place).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::raster::{Part, coverage};
    use mish_core::drawing::FillRule;
    use proptest::prelude::*;

    fn square(feather: [f64; 4]) -> BezierPath {
        let v = [[20.0, 20.0], [60.0, 20.0], [60.0, 60.0], [20.0, 60.0]];
        BezierPath {
            vertices: v.to_vec(),
            in_tangents: vec![[0.0; 2]; 4],
            out_tangents: vec![[0.0; 2]; 4],
            closed: true,
            feather: feather.to_vec(),
        }
    }

    const CLIP: [i32; 4] = [0, 0, 200, 200];

    fn drawn(p: &BezierPath, grown: f64, to_px: Affine) -> Coverage {
        let path = crate::geometry::bezier(p);
        let part = Part {
            path: &path,
            rule: FillRule::NonZero,
        };
        let hard = coverage(&[part], to_px, CLIP, |i| i[0]);
        soften(p, grown, hard, to_px, CLIP).expect("something")
    }

    fn near(got: f32, want: f64) {
        assert!((f64::from(got) - want).abs() < 0.01, "{got}, not {want}");
    }

    #[test]
    fn it_fades_out_by_the_distance_from_the_path() {
        let turned = BezierPath {
            vertices: square([0.0; 4]).vertices.into_iter().rev().collect(),
            ..square([10.0; 4])
        };
        // Whichever way around it was drawn.
        for p in [square([10.0; 4]), turned] {
            let c = drawn(&p, 0.0, Affine::IDENTITY);
            for d in 0..12 {
                let far = f64::from(d) + 0.5;
                near(at(&c, 40, 19 - d), left(far / 10.0));
                near(at(&c, 60 + d, 40), left(far / 10.0));
            }
            assert_eq!(at(&c, 40, 20), 1.0);
            // Around a corner by the distance from it.
            let far = 5.5f64.hypot(3.5);
            near(at(&c, 65, 16), left(far / 10.0));
            assert_eq!(at(&c, 69, 11), 0.0, "further than ten from the corner");
        }
        // The same when it is drawn at twice the size.
        let c = drawn(&square([10.0; 4]), 0.0, Affine::scale(2.0));
        near(at(&c, 80, 29), left(5.25 / 10.0));
    }

    #[test]
    fn inwards_it_begins_with_nothing_at_the_path() {
        let c = drawn(&square([-10.0; 4]), 0.0, Affine::IDENTITY);
        for d in 0..12 {
            let far = f64::from(d) + 0.5;
            near(at(&c, 40, 20 + d), 1.0 - left(far / 10.0));
        }
        assert_eq!(at(&c, 40, 19), 0.0);
        assert_eq!(at(&c, 40, 40), 1.0);
    }

    #[test]
    fn each_vertex_has_its_own() {
        let c = drawn(&square([0.0, 0.0, 20.0, 0.0]), 0.0, Affine::IDENTITY);
        // The upper side is hard, the right one is soft towards the bottom.
        assert_eq!(at(&c, 40, 19), 0.0);
        assert_eq!(at(&c, 60, 21), 0.0);
        near(at(&c, 65, 58), left(5.5 / 20.0));
        assert!(at(&c, 65, 40) < at(&c, 65, 50) && at(&c, 65, 50) < at(&c, 65, 58));
        // Without any it is the hard edge, to the last bit.
        let hard = drawn(&square([0.0; 4]), 0.0, Affine::translate((0.3, 0.7)));
        let none = BezierPath {
            feather: Vec::new(),
            ..square([0.0; 4])
        };
        assert_eq!(hard, drawn(&none, 0.0, Affine::translate((0.3, 0.7))));
    }

    #[test]
    fn it_gets_wider_without_steps() {
        // The lower side, from 30 on its right to nothing on its left.
        let mut p = square([0.0, 0.0, 30.0, 0.0]);
        p.vertices = vec![[20.0, 20.0], [160.0, 20.0], [160.0, 60.0], [20.0, 60.0]];
        let c = drawn(&p, 0.0, Affine::IDENTITY);
        let mut worst: f64 = 0.0;
        for x in 25..155 {
            let soft = p.feather_between(2, 3, (160.0 - f64::from(x) - 0.5) / 140.0);
            for d in 0..32 {
                if soft > 3.0 {
                    let want = left((f64::from(d) + 0.5) / soft);
                    worst = worst.max((f64::from(at(&c, x, 60 + d)) - want).abs());
                }
            }
        }
        assert!(worst < 0.02, "{worst}");
    }

    #[test]
    fn its_end_is_shown_where_it_is() {
        use kurbo::Shape;
        let b = boundary(&square([10.0; 4]), 0.0, 1.0).bounding_box();
        assert!(
            (b.x0 - 10.0).abs() < 1e-6 && (b.y1 - 70.0).abs() < 1e-6,
            "{b:?}"
        );
        // Inwards, from where it has grown to: across the middle of the square it is met on
        // both sides.
        let b = boundary(&square([-5.0; 4]), 2.0, 1.0);
        let middle = kurbo::Line::new((0.0, 40.0), (100.0, 40.0));
        let met = b.segments().flat_map(|s| s.intersect_line(middle));
        let mut at: Vec<f64> = met.map(|i| (i.line_t * 100.0).round()).collect();
        at.sort_by(f64::total_cmp);
        assert_eq!(at, [23.0, 57.0]);
        let none = BezierPath::default();
        assert!(boundary(&none, 0.0, 1.0).is_empty() && outwards(&none, 0).is_none());
        let out = outwards(&square([0.0; 4]), 0).expect("a corner");
        assert!((out.x + 0.5f64.sqrt()).abs() < 1e-9 && (out.y + 0.5f64.sqrt()).abs() < 1e-9);
    }

    #[test]
    fn a_hair_of_softness_changes_a_hair() {
        // Off the grid, so that the edge covers parts of pixels.
        let by = Affine::translate((0.4, 0.4));
        let mut before = drawn(&square([0.0; 4]), 0.0, by);
        for k in 1..=60 {
            let c = drawn(&square([f64::from(k) * 0.05; 4]), 0.0, by);
            let step = (at(&c, 40, 20) - at(&before, 40, 20)).abs();
            assert!(step < 0.05, "a jump of {step} at {k}");
            before = c;
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: crate::ops::cases(150), failure_persistence: None, ..ProptestConfig::default() })]

        #[test]
        fn any_path_stays_between_nothing_and_all(
            v in proptest::collection::vec(([-20i32..80, -20i32..80], [-2i32..3, -2i32..3], -40.0f64..40.0), 0..7),
            grown in -10.0f64..10.0,
            zoom in 0.1f64..3.0,
        ) {
            let p = BezierPath {
                vertices: v.iter().map(|v| v.0.map(f64::from)).collect(),
                in_tangents: v.iter().map(|v| v.1.map(|t| f64::from(-t) * 12.0)).collect(),
                out_tangents: v.iter().map(|v| v.1.map(|t| f64::from(t) * 12.0)).collect(),
                closed: true,
                feather: v.iter().map(|v| v.2).collect(),
            };
            let to_px = Affine::scale(zoom);
            let path = crate::geometry::bezier(&p);
            let part = Part { path: &path, rule: FillRule::NonZero };
            let hard = coverage(&[part], to_px, CLIP, |i| i[0]);
            if let Some(c) = soften(&p, grown, hard, to_px, CLIP) {
                prop_assert!(c.data.iter().all(|v| (0.0..=1.0).contains(v)));
                prop_assert_eq!(c.data.len(), c.width * c.height);
            }
        }
    }
}
