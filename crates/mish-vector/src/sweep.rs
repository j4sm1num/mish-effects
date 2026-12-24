// SPDX-License-Identifier: GPL-3.0-only
//! Lines as what a stick leaves behind that is moved along a path, across it. It may get
//! longer and shorter on its way, and where the path bends within less than half of its
//! length nothing is lost, which the outline of a line gets wrong: there it goes back over
//! itself and leaves a hole.

use crate::geometry::{Line, TOLERANCE};
use crate::ops::{
    Contour, Patch, arrives, contours, enclosed, heading, leaves, long, place, rough,
};
use kurbo::{BezPath, ParamCurve, PathSeg, Point, Vec2};
use mish_core::drawing::{LineCap, LineJoin};
use std::f64::consts::{PI, TAU};

/// A line has no more dashes than this, and a segment no more steps.
const MAX_DASHES: f64 = 10_000.0;
const MAX_DEPTH: u32 = 12;

/// How a line gets thinner towards its ends.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Taper {
    pub start: End,
    pub end: End,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct End {
    /// How much of the path it takes, 0 to 1.
    pub length: f64,
    /// How wide the line is at the very end, 0 to 1 of its width.
    pub width: f64,
    /// 0 straight, 1 smooth.
    pub ease: f64,
}

impl End {
    /// The width at `t` of the path from this end.
    fn at(&self, t: f64) -> f64 {
        if t >= self.length {
            return 1.0;
        }
        let u = (t / self.length).clamp(0.0, 1.0);
        let smooth = u * u * (3.0 - 2.0 * u);
        self.width + (1.0 - self.width) * (u + (smooth - u) * self.ease)
    }
}

/// How the width of a line goes up and down along it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Wave {
    /// How much of the width is gone where it is thinnest, 0 to 1.
    pub amount: f64,
    /// From one of the widest places to the next.
    pub length: f64,
    /// Moves them along, in turns.
    pub phase: f64,
}

/// Does the path bend within less than half of the width of the line, or turn on the spot?
/// Or is there a curve that is straight? The usual outline is a little off there.
pub(crate) fn is_tight(path: &BezPath, half: f64) -> bool {
    path.segments().any(|s| {
        let c = match s {
            PathSeg::Line(_) => return false,
            PathSeg::Quad(q) => q.raise(),
            PathSeg::Cubic(c) => c,
        };
        let along = [c.p1 - c.p0, c.p2 - c.p0, c.p3 - c.p0];
        let far = along.into_iter().fold(
            Vec2::ZERO,
            |a, b| if b.hypot2() > a.hypot2() { b } else { a },
        );
        if along
            .iter()
            .all(|v| v.cross(far).abs() <= 1e-9 * far.hypot2())
        {
            return far != Vec2::ZERO;
        }
        let mut before = Vec2::ZERO;
        (0..=24).any(|i| {
            let t = f64::from(i) / 24.0;
            let u = 1.0 - t;
            let (a, b, d) = (c.p1 - c.p0, c.p2 - c.p1, c.p3 - c.p2);
            let one = 3.0 * (u * u * a + 2.0 * u * t * b + t * t * d);
            let two = 6.0 * (u * (b - a) + t * (d - b));
            let back = before.dot(one) < 0.0;
            // Where it stands still it has no direction.
            before = if one.hypot2() > 1e-18 { one } else { before };
            // The radius of the bend is the third power by this.
            back || one.cross(two).abs() * half * 1.02 > one.hypot().powi(3)
        })
    })
}

/// The area a line covers, as its outline.
pub(crate) fn sweep(path: &BezPath, line: &Line, scale: f64) -> BezPath {
    // All of this is lines in the end, and nothing else is added to how far they are off.
    let tolerance = 3.0 * TOLERANCE / scale.clamp(1e-3, 1e3);
    // A shape far larger than any picture would be cut into pieces without end.
    let size = path.control_box().size().max_side() + line.width;
    let tolerance = tolerance.max(rough(size));
    let mut pieces = Vec::new();
    for c in contours(path) {
        Sweep::new(&c, line, tolerance).draw(&mut pieces);
    }
    enclosed(&pieces)
}

struct Sweep<'a> {
    c: &'a Contour,
    line: &'a Line,
    lengths: Vec<f64>,
    total: f64,
    wave: Option<Wave>,
    tolerance: f64,
    /// Steps along the path are no longer and turn no further than this.
    step: f64,
    turn: f64,
}

/// The stick at one place.
#[derive(Clone, Copy, Debug)]
struct Stick {
    at: Point,
    heading: Vec2,
    half: f64,
}

impl Stick {
    /// Its end on the left, for `side` 1, or on the right, for -1.
    fn end(&self, side: f64) -> Point {
        self.at + Vec2::new(self.heading.y, -self.heading.x) * (self.half * side)
    }
}

impl<'a> Sweep<'a> {
    fn new(c: &'a Contour, line: &'a Line, tolerance: f64) -> Sweep<'a> {
        let lengths: Vec<f64> = c.segs.iter().map(long).collect();
        let total: f64 = lengths.iter().sum();
        let half = line.width / 2.0;
        let good = |w: &Wave| w.amount > 0.0 && w.length > 0.0;
        let wave = line.wave.filter(good).map(|mut w| {
            w.amount = w.amount.min(1.0);
            // On a path without ends the last one meets the first.
            if c.closed && line.taper.is_none() {
                w.length = total / (total / w.length).round().max(1.0);
            }
            w
        });
        let mut step = f64::INFINITY;
        if let Some(w) = wave {
            let high = (half * w.amount / 2.0).max(1e-9);
            step = w.length / TAU * (8.0 * tolerance / high).sqrt();
            step = step.min(w.length / 8.0);
        }
        if let Some(t) = &line.taper {
            for end in [t.start, t.end] {
                if end.length > 0.0 && end.ease > 0.0 {
                    let far = end.length * total;
                    step = step.min(far * (8.0 * tolerance / (6.0 * half).max(1e-9)).sqrt());
                }
            }
        }
        Sweep {
            c,
            line,
            total,
            lengths,
            wave,
            tolerance,
            step: step.max(total / 20_000.0),
            turn: (8.0 * tolerance / half.max(1e-9)).sqrt().clamp(2e-3, 0.3),
        }
    }

    fn half(&self, s: f64) -> f64 {
        let mut half = self.line.width / 2.0;
        if let Some(t) = &self.line.taper {
            let at = s / self.total;
            half *= t.start.at(at) * t.end.at(1.0 - at);
        }
        if let Some(w) = &self.wave {
            let up = (TAU * (s / w.length + w.phase)).cos();
            half *= 1.0 - w.amount * (1.0 - up) / 2.0;
        }
        half.max(0.0)
    }

    fn draw(&self, out: &mut Vec<Patch>) {
        if self.c.segs.is_empty() {
            return;
        }
        let (dash, gap) = (self.line.dash.max(0.0), self.line.gap.max(0.0));
        let gap = if gap > 0.0 { gap } else { dash };
        let period = dash + gap;
        if dash <= 0.0 || self.total / period > MAX_DASHES {
            let ends = !self.c.closed || self.line.taper.is_some();
            self.run(&[[0.0, self.total]], ends, out);
            return;
        }
        let mut from = -self.line.offset.rem_euclid(period);
        let mut all = Vec::new();
        while from < self.total {
            let (a, b) = (from.max(0.0), (from + dash).min(self.total));
            if b - a > 1e-9 {
                all.push([a, b]);
            }
            from += period;
        }
        // On a path without ends a dash may go on past its start.
        let around = self.c.closed
            && self.line.taper.is_none()
            && all.len() > 1
            && all[0][0] <= 0.0
            && all[all.len() - 1][1] >= self.total;
        if around && let Some(last) = all.pop() {
            let first = std::mem::replace(&mut all[0], last);
            self.run(&[last, first], true, out);
            all.remove(0);
        }
        for dash in all {
            self.run(&[dash], true, out);
        }
    }

    /// Parts of the path between two lengths, one after another. Without `ends` the last
    /// one meets the first.
    fn run(&self, parts: &[[f64; 2]], ends: bool, out: &mut Vec<Patch>) {
        let mut sticks = Vec::new();
        for part in parts {
            self.part(*part, &mut sticks, out);
        }
        let (Some(first), Some(last)) = (sticks.first(), sticks.last()) else {
            return;
        };
        if ends {
            self.cap(first, -1.0, out);
            self.cap(last, 1.0, out);
        } else {
            self.join(last, first, self.line.join, out);
        }
    }

    /// Goes on from the last of `ends`, and leaves the first and the last stick there.
    fn part(&self, [from, to]: [f64; 2], ends: &mut Vec<Stick>, out: &mut Vec<Patch>) {
        // Where the width begins or stops to change there is a step.
        let mut cuts = vec![from, to];
        if let Some(t) = &self.line.taper {
            cuts.extend([
                t.start.length * self.total,
                (1.0 - t.end.length) * self.total,
            ]);
        }
        cuts.retain(|s| *s >= from && *s <= to);
        cuts.sort_by(f64::total_cmp);
        let mut begins = 0.0;
        for (seg, all) in self.c.segs.iter().zip(&self.lengths) {
            let ends_at = begins + all;
            for w in cuts.windows(2) {
                let (a, b) = (w[0].max(begins), w[1].min(ends_at));
                if b - a <= 1e-9 {
                    continue;
                }
                let (t0, t1) = (place(seg, a - begins, *all), place(seg, b - begins, *all));
                let sticks = self.sticks(seg, [t0, t1], [a, b]);
                if let (Some(l), Some(n)) = (ends.last(), sticks.first()) {
                    self.join(l, n, self.line.join, out);
                }
                self.strips(&sticks, out);
                if ends.is_empty() {
                    ends.extend(sticks.first());
                }
                ends.truncate(1);
                ends.extend(sticks.last());
            }
            begins = ends_at;
        }
    }

    /// The stick along a part of a segment, close enough to go straight from one to the next.
    fn sticks(&self, seg: &PathSeg, [t0, t1]: [f64; 2], [s0, s1]: [f64; 2]) -> Vec<Stick> {
        let bent = !matches!(seg, PathSeg::Line(_));
        // Even where it is as at both ends in the middle of an S.
        let parts = if bent { 8 } else { 1 };
        let mut places = vec![t0];
        for k in 0..parts {
            let at = |k: i32| t0 + (t1 - t0) * f64::from(k) / f64::from(parts);
            self.split(seg, [at(k), at(k + 1)], 0, &mut places);
        }
        let points: Vec<Point> = places.iter().map(|t| seg.eval(*t)).collect();
        let mut far = vec![0.0];
        for p in points.windows(2) {
            far.push(far[far.len() - 1] + (p[1] - p[0]).hypot());
        }
        let all = far[far.len() - 1].max(1e-12);
        let n = places.len() - 1;
        (0..=n)
            .map(|i| Stick {
                at: points[i],
                heading: match i {
                    0 if t0 <= 0.0 => leaves(seg),
                    i if i == n && t1 >= 1.0 => arrives(seg),
                    i => heading(seg, places[i]),
                },
                half: self.half(s0 + (s1 - s0) * far[i] / all),
            })
            .collect()
    }

    fn split(&self, seg: &PathSeg, [a, b]: [f64; 2], depth: u32, out: &mut Vec<f64>) {
        let (p, q) = (seg.eval(a), seg.eval(b));
        let middle = (a + b) / 2.0;
        let long = (q - p).hypot();
        let bent = !matches!(seg, PathSeg::Line(_)) && {
            let (h, k) = (heading(seg, a), heading(seg, b));
            h.cross(k).atan2(h.dot(k)).abs() > self.turn
                || (seg.eval(middle) - p.midpoint(q)).hypot() > self.tolerance
        };
        if (bent || long > self.step) && (depth < MAX_DEPTH || long > self.step && depth < 20) {
            self.split(seg, [a, middle], depth + 1, out);
            self.split(seg, [middle, b], depth + 1, out);
        } else {
            out.push(b);
        }
    }

    /// What the stick covers on its way. As long as each of its ends goes on the same way,
    /// forwards or backwards, that is one piece, if need be with a crossing where the stick
    /// turns; at places where an end stands still or the path does, one for each step.
    fn strips(&self, sticks: &[Stick], out: &mut Vec<Patch>) {
        const LONG: usize = 512;
        let mut i = 0;
        while i + 1 < sticks.len() {
            let first = sticks[i];
            let ways = |k: usize| {
                let (a, b) = (&sticks[k], &sticks[k + 1]);
                let on = |side: f64| (b.end(side) - a.end(side)).dot(first.heading);
                let turned = a.heading.cross(b.heading).atan2(a.heading.dot(b.heading));
                let far = turned.abs() > 2.0 * self.turn || first.heading.dot(b.heading) < 0.7;
                [on(1.0), on(-1.0)].map(|v| if far || v == 0.0 { None } else { Some(v > 0.0) })
            };
            let way = ways(i);
            let mut n = 1;
            if way.iter().all(Option::is_some) && way != [Some(false); 2] {
                while n < LONG && i + n + 1 < sticks.len() && ways(i + n) == way {
                    n += 1;
                }
            }
            if n == 1 {
                self.between(&sticks[i], &sticks[i + 1], out);
            } else {
                let part = &sticks[i..=i + n];
                let there = part.iter().map(|s| s.end(1.0));
                let back = part.iter().rev().map(|s| s.end(-1.0));
                out.push(Patch {
                    points: there.chain(back).collect(),
                    crosses: way != [Some(true); 2],
                });
            }
            i += n;
        }
    }

    /// What the stick covers from one place to the next.
    fn between(&self, a: &Stick, b: &Stick, out: &mut Vec<Patch>) {
        let [al, ar, bl, br] = [a.end(1.0), a.end(-1.0), b.end(1.0), b.end(-1.0)];
        out.push(vec![al, bl, ar].into());
        out.push(vec![ar, bl, br].into());
        // A point where the path turns on the spot is one that is infinitely bent.
        let turned = a.heading.cross(b.heading).atan2(a.heading.dot(b.heading));
        if turned.abs() > 2.0 * self.turn {
            self.join(&Stick { at: b.at, ..*a }, b, LineJoin::Round, out);
        }
    }

    /// The corner on the outer side between two directions at one place.
    fn join(&self, a: &Stick, b: &Stick, join: LineJoin, out: &mut Vec<Patch>) {
        let turned = a.heading.cross(b.heading).atan2(a.heading.dot(b.heading));
        if turned.abs() < 1e-9 || b.half <= 0.0 {
            return;
        }
        let side = if turned > 0.0 { 1.0 } else { -1.0 };
        let a = Stick {
            at: b.at,
            half: b.half,
            ..*a
        };
        let mut corner = vec![b.at, a.end(side)];
        match join {
            LineJoin::Bevel => {}
            LineJoin::Round => self.arc(&a, turned, side, &mut corner),
            LineJoin::Miter => {
                // The length of the tip by the width.
                let sharp = 1.0 / (turned / 2.0).cos().abs().max(1e-9);
                if sharp <= self.line.miter_limit.max(1.0) {
                    let to = (a.end(side) - b.at) + (b.end(side) - b.at);
                    let long = to.hypot();
                    if long > 1e-12 {
                        corner.push(b.at + to / long * (b.half * sharp));
                    }
                }
            }
        }
        corner.push(b.end(side));
        out.push(corner.into());
    }

    /// Points on the circle around the stick from its end on, turned by up to `angle`.
    fn arc(&self, from: &Stick, angle: f64, side: f64, out: &mut Vec<Point>) {
        let steps = (angle.abs() / self.turn).ceil().clamp(1.0, 4096.0) as usize;
        let v = from.end(side) - from.at;
        out.extend((1..steps).map(|i| {
            let (s, c) = (angle * i as f64 / steps as f64).sin_cos();
            from.at + Vec2::new(v.x * c - v.y * s, v.x * s + v.y * c)
        }));
    }

    /// The end of a line, `out_of` it forwards or backwards.
    fn cap(&self, end: &Stick, out_of: f64, out: &mut Vec<Patch>) {
        if end.half <= 0.0 {
            return;
        }
        match self.line.cap {
            LineCap::Butt => {}
            LineCap::Square => {
                let on = end.heading * (end.half * out_of);
                let (l, r) = (end.end(1.0), end.end(-1.0));
                out.push(vec![l, l + on, r + on, r].into());
            }
            LineCap::Round => {
                let mut half = vec![end.end(out_of)];
                self.arc(end, PI, out_of, &mut half);
                half.push(end.end(-out_of));
                out.push(half.into());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{bezier, ellipse, outline, rectangle};
    use crate::ops::merge;
    use kurbo::{ParamCurveNearest, Shape};
    use mish_core::drawing::MergeMode;
    use mish_core::value::BezierPath;
    use proptest::prelude::*;

    fn area(p: &BezPath) -> f64 {
        p.area().abs()
    }

    fn straight(long: f64) -> BezPath {
        let mut p = BezPath::new();
        p.move_to((0.0, 0.0));
        p.line_to((long, 0.0));
        p
    }

    fn end(length: f64, width: f64, ease: f64) -> End {
        End {
            length,
            width,
            ease,
        }
    }

    /// A damaged project may say so. The first took for ever.
    #[test]
    fn enormous_shapes_are_outlined_in_time() {
        let circle = ellipse([9e18; 2], [0.0; 2]);
        let line = Line {
            width: 9e18,
            ..Line::default()
        };
        let begun = std::time::Instant::now();
        assert!(sweep(&circle, &line, 1.0).is_finite());
        let c = &contours(&circle)[0];
        for seg in &c.segs {
            let all = long(seg);
            assert!((place(seg, all / 2.0, all) - 0.5).abs() < 1e-3);
            assert_eq!(place(seg, f64::INFINITY / 2.0, f64::INFINITY), 1.0);
        }
        // So large that squares of it are no numbers.
        let circle = ellipse([1e300; 2], [0.0; 2]);
        assert!(
            crate::geometry::outline(&circle, &line, 1.0)
                .elements()
                .is_empty()
        );
        for seg in circle.segments() {
            let all = long(&seg);
            assert!(all.is_finite() && all > 0.0);
            assert_eq!(place(&seg, all / 4.0, all), 0.25);
        }
        // The ends of its tangents are far away, and its sides cross each other.
        for round in [1e6, 1e12, 1e20, 1e300] {
            let star = crate::geometry::polygon(&crate::geometry::Polygon {
                center: [0.0; 2],
                points: 9.0,
                rotation: 0.0,
                outer: 100.0,
                outer_roundness: round,
                inner: Some([50.0, 0.0]),
            });
            let _ = crate::ops::offset(&star, 4.0, LineJoin::Round, 4.0, 1.0);
        }
        assert!(begun.elapsed().as_secs() < 20);
    }

    const FULL: End = End {
        length: 0.0,
        width: 0.0,
        ease: 0.0,
    };

    #[test]
    fn a_line_wider_than_its_circle_has_no_hole() {
        for (d, w) in [(40.0, 10.0), (10.0, 20.0), (10.0, 12.0), (4.0, 30.0)] {
            let line = Line {
                width: w,
                ..Line::default()
            };
            let got = area(&outline(&ellipse([d, d], [3.0, 1.0]), &line, 1.0));
            let hole = f64::max((d - w) / 2.0, 0.0);
            let want = PI * (((d + w) / 2.0).powi(2) - hole.powi(2));
            assert!(
                (got - want).abs() < want * 1e-3,
                "{d}, {w}: {got}, not {want}"
            );
        }
    }

    #[test]
    fn a_line_gets_thinner_towards_its_ends() {
        let of = |start: End, end: End| {
            let line = Line {
                width: 10.0,
                taper: Some(Taper { start, end }),
                ..Line::default()
            };
            area(&outline(&straight(100.0), &line, 1.0))
        };
        assert!((of(FULL, FULL) - 1000.0).abs() < 1e-3);
        assert!(
            (of(end(1.0, 0.0, 0.0), FULL) - 500.0).abs() < 1e-3,
            "a wedge"
        );
        assert!((of(end(1.0, 0.5, 0.0), FULL) - 750.0).abs() < 1e-3);
        assert!((of(end(0.4, 0.0, 0.0), end(0.2, 0.0, 0.0)) - 700.0).abs() < 1e-3);
        // Smooth it has the same area and another form.
        assert!((of(end(1.0, 0.0, 1.0), FULL) - 500.0).abs() < 0.01);
        assert!((end(1.0, 0.0, 1.0).at(0.25) - 0.156_25).abs() < 1e-9);
    }

    #[test]
    fn a_line_goes_up_and_down() {
        let wave = |amount: f64, phase: f64| Line {
            width: 10.0,
            wave: Some(Wave {
                amount,
                length: 25.0,
                phase,
            }),
            ..Line::default()
        };
        let whole = outline(&straight(100.0), &wave(1.0, 0.0), 1.0);
        assert!((area(&whole) - 500.0).abs() < 0.05, "half on average");
        let some = outline(&straight(100.0), &wave(0.4, 0.3), 1.0);
        assert!((area(&some) - 800.0).abs() < 0.05);
        // On a closed path a whole number of waves: the same at any phase.
        let ring = ellipse([100.0, 100.0], [0.0, 0.0]);
        let [a, b] = [0.0, 0.37].map(|p| area(&outline(&ring, &wave(1.0, p), 1.0)));
        assert!((a - b).abs() < 0.2, "{a} {b}");
    }

    #[test]
    fn it_is_the_usual_line_where_that_is_right() {
        let mut open = BezPath::new();
        open.move_to((0.0, 0.0));
        open.line_to((60.0, 0.0));
        open.line_to((60.0, 40.0));
        open.curve_to((60.0, 80.0), (0.0, 80.0), (0.0, 40.0));
        for path in [open, rectangle([60.0, 40.0], [0.0, 0.0], 0.0)] {
            for (cap, join) in [
                (LineCap::Butt, LineJoin::Miter),
                (LineCap::Round, LineJoin::Round),
                (LineCap::Square, LineJoin::Bevel),
            ] {
                for dash in [0.0, 17.0] {
                    let line = Line {
                        width: 6.0,
                        cap,
                        join,
                        dash,
                        offset: 5.0,
                        ..Line::default()
                    };
                    // The usual one lies twice on the inside of a corner.
                    let usual = merge(&[outline(&path, &line, 1.0)], MergeMode::Add, 1.0);
                    let (a, b) = (sweep(&path, &line, 1.0), usual);
                    let far = (area(&a) - area(&b)).abs();
                    assert!(
                        far < 0.1,
                        "{cap:?} {join:?} {dash}: {} {}",
                        area(&a),
                        area(&b)
                    );
                }
            }
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig { cases: crate::ops::cases(60), failure_persistence: None, ..ProptestConfig::default() })]

        /// With round ends and corners a place is in the line if the path is near enough.
        #[test]
        fn a_round_line_is_all_that_is_near_its_path(
            v in proptest::collection::vec(([-3i32..4, -3i32..4], [-2i32..3, -2i32..3], [-2i32..3, -2i32..3]), 1..5),
            width in 1.0f64..40.0,
            closed in any::<bool>(),
        ) {
            let of = |p: [i32; 2], by: f64| p.map(|v| f64::from(v) * by);
            let path = bezier(&BezierPath {
                vertices: v.iter().map(|v| of(v.0, 10.0)).collect(),
                in_tangents: v.iter().map(|v| of(v.1, 9.0)).collect(),
                out_tangents: v.iter().map(|v| of(v.2, 9.0)).collect(),
                closed,
                feather: Vec::new(),
            });
            let line = Line { width, cap: LineCap::Round, join: LineJoin::Round, ..Line::default() };
            let drawn = sweep(&path, &line, 1.0);
            let usual = outline(&path, &line, 1.0);
            let segs: Vec<PathSeg> = path.segments().filter(|s| s.arclen_at_all()).collect();
            prop_assume!(!segs.is_empty());
            // Asked for a place exactly as high as a corner, `winding` may be wrong.
            let inside = |path: &BezPath, p: Point| {
                let near = [0.0, 1.3e-4, -1.7e-4].map(|d| Vec2::new(d, d));
                near.iter().filter(|d| path.winding(p + **d) != 0).count() > 1
            };
            for x in -9..10 {
                for y in -9..10 {
                    let p = Point::new(f64::from(x) * 6.3 + 0.17, f64::from(y) * 6.3 + 0.29);
                    let far = segs.iter().map(|s| s.nearest(p, 1e-9).distance_sq.sqrt()).fold(f64::MAX, f64::min);
                    let near = far - width / 2.0;
                    // Too close to the edge to tell. The usual outline is a little less exact.
                    if near.abs() > 0.01 {
                        prop_assert_eq!(inside(&drawn, p), near < 0.0, "{:?}: {} from the edge", p, near);
                    }
                    if near.abs() > 0.1 {
                        prop_assert_eq!(inside(&usual, p), near < 0.0, "the usual line, {:?}: {} from the edge", p, near);
                    }
                }
            }
        }
    }

    trait Any {
        fn arclen_at_all(&self) -> bool;
    }

    impl Any for PathSeg {
        fn arclen_at_all(&self) -> bool {
            long(self) > 1e-9
        }
    }
}
