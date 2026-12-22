// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::geometry::{Polygon, bezier, ellipse, polygon, rectangle};
use crate::{Part, coverage};
use kurbo::{Affine, Shape};
use mish_core::drawing::{FillRule, LineJoin, MergeMode};
use mish_core::value::BezierPath;
use proptest::prelude::*;

const PI: f64 = std::f64::consts::PI;

fn square(size: f64, x: f64) -> BezPath {
    rectangle([size, size], [x, 0.0], 0.0)
}

fn line(points: &[[f64; 2]]) -> BezPath {
    let mut p = BezPath::new();
    p.move_to((points[0][0], points[0][1]));
    for q in &points[1..] {
        p.line_to((q[0], q[1]));
    }
    p
}

fn length(p: &BezPath) -> f64 {
    p.perimeter(1e-6)
}

fn area(p: &BezPath) -> f64 {
    p.area().abs()
}

fn ends(p: &BezPath) -> [[f64; 2]; 2] {
    let c = contours(p);
    let last = c.last().and_then(|c| c.segs.last()).expect("a segment");
    [c[0].start, last.end()].map(|p| [p.x, p.y].map(|v| (v * 1e6).round() / 1e6))
}

const TRIM: Trim = Trim {
    start: 0.0,
    end: 1.0,
    offset: 0.0,
    in_a_row: false,
};

#[test]
fn trimming_keeps_a_part_of_the_length() {
    let p = [line(&[[0.0, 0.0], [60.0, 0.0], [60.0, 40.0]])];
    let of = |t: Trim| trim(&p, &t).remove(0);
    let middle = Trim {
        start: 0.25,
        end: 0.75,
        ..TRIM
    };
    assert_eq!(ends(&of(middle)), [[25.0, 0.0], [60.0, 15.0]]);
    let turned = Trim {
        start: 0.75,
        end: 0.25,
        ..TRIM
    };
    assert_eq!(of(turned), of(middle), "whichever comes first");
    // An open path that is kept past its end is in two parts.
    let past = of(Trim {
        offset: 0.5,
        ..middle
    });
    assert_eq!(contours(&past).len(), 2);
    assert!((length(&past) - 50.0).abs() < 1e-6);
    assert_eq!(of(TRIM), p[0]);
    let none = Trim { end: 0.0, ..TRIM };
    assert!(of(none).is_empty());
}

#[test]
fn a_closed_path_goes_on_past_its_start() {
    let p = [ellipse([20.0, 20.0], [0.0, 0.0])];
    // Three quarters from a quarter before the top.
    let t = Trim {
        end: 0.75,
        offset: -0.25,
        ..TRIM
    };
    let part = trim(&p, &t).remove(0);
    assert_eq!(contours(&part).len(), 1, "one piece");
    let [a, b] = ends(&part);
    assert!((a[0] + 10.0).abs() < 1e-3 && a[1].abs() < 1e-3, "{a:?}");
    assert!(b[0].abs() < 1e-3 && (b[1] - 10.0).abs() < 1e-3, "{b:?}");
    let whole = Trim {
        offset: 0.3,
        ..TRIM
    };
    assert_eq!(trim(&p, &whole)[0], p[0], "still closed");
}

#[test]
fn paths_in_a_row_are_trimmed_as_one() {
    let p = [
        line(&[[0.0, 0.0], [30.0, 0.0]]),
        line(&[[0.0, 9.0], [10.0, 9.0]]),
    ];
    let half = Trim { end: 0.5, ..TRIM };
    let each: Vec<f64> = trim(&p, &half).iter().map(length).collect();
    assert_eq!(each, [15.0, 5.0]);
    let row = Trim {
        start: 0.5,
        in_a_row: true,
        ..TRIM
    };
    let each: Vec<f64> = trim(&p, &row).iter().map(length).collect();
    assert_eq!(each, [10.0, 10.0]);
}

#[test]
fn round_corners_are_arcs() {
    let p = round_corners(&square(40.0, 0.0), 8.0);
    assert!((area(&p) - area(&rectangle([40.0; 2], [0.0; 2], 8.0))).abs() < 1e-6);
    // No further than the middle of a side: a circle.
    let round = round_corners(&square(40.0, 0.0), 999.0);
    assert!((area(&round) - PI * 400.0).abs() < 1.0);
    // The ends of an open path are no corners, and a smooth one has none.
    let open = line(&[[0.0, 0.0], [20.0, 0.0], [20.0, 20.0]]);
    let r = round_corners(&open, 5.0);
    assert_eq!(ends(&r), ends(&open));
    assert_eq!(contours(&r)[0].segs.len(), 3);
    let circle = ellipse([20.0, 20.0], [0.0, 0.0]);
    assert_eq!(length(&round_corners(&circle, 5.0)), length(&circle));
}

#[test]
fn waves_go_to_both_sides() {
    let p = line(&[[0.0, 0.0], [40.0, 0.0]]);
    let z = ZigZag {
        size: 5.0,
        ridges: 3.0,
        smooth: false,
    };
    let of = |z: &ZigZag| {
        let c = contours(&zig_zag(&p, z)).remove(0);
        let mut all = vec![c.start];
        all.extend(c.segs.iter().map(|s| s.end()));
        all.iter()
            .map(|p| [p.x, p.y].map(f64::round))
            .collect::<Vec<_>>()
    };
    let want = [
        [0.0, -5.0],
        [10.0, 5.0],
        [20.0, -5.0],
        [30.0, 5.0],
        [40.0, -5.0],
    ];
    assert_eq!(of(&z), want);
    let smooth = ZigZag { smooth: true, ..z };
    assert_eq!(of(&smooth), want);
    // A wave is level at its crests.
    let c = contours(&zig_zag(&p, &smooth)).remove(0);
    assert_eq!(c.segs[1].eval(0.5).y.round(), 0.0);
    assert!(leaves(&c.segs[1]).y.abs() < 1e-9);
    // On a shape drawn clockwise the first goes out.
    let s = zig_zag(&square(40.0, 0.0), &ZigZag { ridges: 1.0, ..z });
    assert!(contours(&s)[0].start.x > 20.0);
}

#[test]
fn puckered_and_swollen() {
    let s = square(40.0, 0.0);
    let swollen = pucker(&s, 50.0);
    let corner = contours(&swollen)[0].start;
    assert_eq!([corner.x, corner.y], [10.0, -10.0], "halfway to the middle");
    // The middles of the sides are further out than the corners.
    let b = swollen.bounding_box();
    assert!(b.x1 > 20.0, "{b:?}");
    let drawn_in = pucker(&s, -50.0);
    let corner = contours(&drawn_in)[0].start;
    assert_eq!([corner.x, corner.y], [30.0, -30.0]);
    assert!(area(&drawn_in) < area(&s));
}

#[test]
fn a_twist_is_strongest_in_the_middle() {
    let p = [line(&[[0.0, 0.0], [100.0, 0.0]])];
    let t = twist(&p, 180.0, [0.0, 0.0]).remove(0);
    // Halfway out by half of the angle.
    let c = &contours(&t)[0];
    let exact = |r: f64| {
        let a = PI * (1.0 - r / 100.0);
        Point::new(r * a.cos(), r * a.sin())
    };
    let mut worst: f64 = 0.0;
    for s in &c.segs {
        for k in 0..=8 {
            let q = s.eval(f64::from(k) / 8.0);
            worst = worst.max((q - exact(q.to_vec2().hypot())).hypot());
        }
    }
    assert!(worst < 0.01, "{worst} from the true curve");
    let [a, b] = ends(&t);
    assert_eq!((a, b), ([0.0, 0.0], [100.0, 0.0]), "the furthest stays");
    let first = leaves(&c.segs[0]);
    assert!((first.x + 1.0).abs() < 1e-6, "half a turn at the centre");
}

#[test]
fn wandering_is_the_same_every_time_and_smooth() {
    let w = |time: f64, correlation: f64| Wander {
        seed: 5,
        time,
        space: 0.0,
        correlation,
    };
    let mut most: f64 = 0.0;
    let mut sum = 0.0;
    for i in 0..4000 {
        let t = f64::from(i) * 0.037;
        let (a, b) = (w(t, 0.5).at(0, 3), w(t + 1e-4, 0.5).at(0, 3));
        assert_eq!(a, w(t, 0.5).at(0, 3));
        assert!((a - b).abs() < 1e-3, "a jump at {t}");
        assert!((-1.0..=1.0).contains(&a));
        most = most.max(a.abs());
        sum += a;
    }
    assert!(most > 0.8 && (sum / 4000.0).abs() < 0.1, "{most} {sum}");
    // Alike in full they are the same, and other channels are not.
    assert_eq!(w(0.3, 1.0).at(0, 0), w(0.3, 1.0).at(0, 9));
    assert_ne!(w(0.3, 0.0).at(0, 0), w(0.3, 0.0).at(0, 9));
    assert_ne!(w(0.3, 0.0).at(0, 0), w(0.3, 0.0).at(1, 0));
}

#[test]
fn wiggled_points_stay_near() {
    let w = Wiggle {
        size: 4.0,
        detail: 3.0,
        smooth: false,
        wander: Wander {
            seed: 1,
            time: 2.4,
            space: 0.0,
            correlation: 0.2,
        },
    };
    let s = [square(40.0, 0.0)];
    let p = wiggle(&s, &w).remove(0);
    let c = &contours(&p)[0];
    assert_eq!((c.segs.len(), c.closed), (16, true));
    let b = p.bounding_box();
    assert!(b.width() < 48.0 && b.width() > 32.0 && p != s[0]);
    let smooth = wiggle(&s, &Wiggle { smooth: true, ..w }).remove(0);
    let c = &contours(&smooth)[0];
    for (a, b) in c.segs.iter().zip(&c.segs[1..]) {
        assert!(arrives(a).dot(leaves(b)) > 0.9999, "a corner");
    }
}

#[test]
fn copies_go_further_and_grow() {
    let r = Repeater {
        copies: 4.0,
        offset: 0.0,
        above: false,
        anchor: [0.0; 2],
        position: [10.0, 0.0],
        scale: [50.0, -100.0],
        rotation: 90.0,
        start_opacity: 1.0,
        end_opacity: 0.25,
    };
    assert_eq!(r.count(), 4);
    assert_eq!(r.affine(0), Affine::IDENTITY);
    let at = |i: usize| {
        let p = r.affine(i) * Point::new(8.0, 8.0);
        [p.x, p.y].map(|v| (v * 1e9).round() / 1e9)
    };
    // Half as wide, turned over, a quarter of a turn, ten along.
    assert_eq!(at(1), [18.0, 4.0]);
    assert_eq!(at(2), [18.0, -8.0], "twice turned over is not");
    let shown: Vec<f64> = (0..4).map(|i| r.opacity(i)).collect();
    assert_eq!(shown, [1.0, 0.75, 0.5, 0.25]);
    // Between two steps too, and with nonsense nothing breaks.
    let half = Repeater { offset: 0.5, ..r };
    assert_eq!(half.affine(0) * Point::ZERO, Point::new(5.0, 0.0));
    let wild = Repeater {
        scale: [0.0, 1e300],
        offset: -7.5,
        ..r
    };
    assert!((0..4).all(|i| wild.affine(i).is_finite()));
}

#[test]
fn areas_are_joined() {
    let two = [square(20.0, 0.0), square(20.0, 10.0)];
    let of = |m: MergeMode| merge(&two, m, 1.0);
    assert!((area(&of(MergeMode::Add)) - 600.0).abs() < 0.01);
    assert!((area(&of(MergeMode::Intersect)) - 200.0).abs() < 0.01);
    assert!((area(&of(MergeMode::Exclude)) - 400.0).abs() < 0.01);
    let less = of(MergeMode::Subtract);
    assert!((area(&less) - 200.0).abs() < 0.01);
    assert!(less.bounding_box().x1 < 0.01, "the first one stays");
    assert_eq!(of(MergeMode::Merge).elements().len(), 10);
    // A hole is one.
    let ring = [square(20.0, 0.0), square(10.0, 0.0)];
    let ring = merge(&ring, MergeMode::Subtract, 1.0);
    assert!((ring.area().abs() - 300.0).abs() < 0.01);
    assert_eq!(ring.winding(Point::ZERO), 0);
    // Curves stay curves.
    let round = [
        ellipse([20.0; 2], [0.0; 2]),
        ellipse([20.0; 2], [10.0, 0.0]),
    ];
    let round = merge(&round, MergeMode::Add, 1.0);
    assert!(round.elements().len() < 40, "{}", round.elements().len());
    assert!(merge(&[], MergeMode::Add, 1.0).is_empty());
}

#[test]
fn areas_grow_and_shrink() {
    let s = square(20.0, 0.0);
    let of = |v: f64, j: LineJoin| area(&offset(&s, v, j, 4.0, 1.0));
    assert!((of(5.0, LineJoin::Miter) - 900.0).abs() < 0.01);
    assert!((of(5.0, LineJoin::Round) - (800.0 + PI * 25.0)).abs() < 0.05);
    assert!((of(5.0, LineJoin::Bevel) - 850.0).abs() < 0.01);
    assert!((of(-5.0, LineJoin::Miter) - 100.0).abs() < 0.01);
    assert!(of(-10.5, LineJoin::Miter) < 1e-6, "nothing is left");
    // A hole gets smaller when its shape grows.
    let ring = merge(
        &[square(40.0, 0.0), square(20.0, 0.0)],
        MergeMode::Subtract,
        1.0,
    );
    let grown = offset(&ring, 2.0, LineJoin::Miter, 4.0, 1.0);
    assert!((area(&grown) - (44.0 * 44.0 - 16.0 * 16.0)).abs() < 0.01);
    // An open one becomes a band.
    let band = offset(
        &line(&[[0.0, 0.0], [30.0, 0.0]]),
        2.0,
        LineJoin::Miter,
        4.0,
        1.0,
    );
    assert!((area(&band) - 120.0).abs() < 0.01);
}

/// Paths of every kind of trouble: points on top of each other, lines there and back,
/// crossings, loops, parts without length, open and closed.
fn trouble() -> impl Strategy<Value = BezPath> {
    let point = [-3i32..4, -3i32..4].prop_map(|p| p.map(|v| f64::from(v) * 10.0));
    let tangent = [-1i32..2, -1i32..2].prop_map(|p| p.map(|v| f64::from(v) * 15.0));
    let contour = (
        proptest::collection::vec((point, tangent.clone(), tangent), 0..6),
        any::<bool>(),
        any::<bool>(),
    );
    proptest::collection::vec(contour, 0..3).prop_map(|all| {
        let mut out = BezPath::new();
        for (points, closed, straight) in all {
            let t = |v: [f64; 2]| if straight { [0.0; 2] } else { v };
            out.extend(bezier(&BezierPath {
                vertices: points.iter().map(|p| p.0).collect(),
                in_tangents: points.iter().map(|p| t(p.1)).collect(),
                out_tangents: points.iter().map(|p| t(p.2)).collect(),
                closed,
            }));
        }
        out
    })
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 400, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn any_path_goes_through_any_operation(
        a in trouble(),
        b in trouble(),
        [u, v, w] in [-1.5f64..1.5, -1.5f64..1.5, -1.5f64..1.5],
        flag in any::<bool>(),
    ) {
        let both = [a.clone(), b];
        let good = |p: &BezPath| p.is_finite() && p.elements().first().is_none_or(|e| matches!(e, PathEl::MoveTo(_)));
        let long: f64 = both.iter().map(length).sum();
        let t = Trim { start: u, end: v, offset: w, in_a_row: flag };
        let kept = trim(&both, &t);
        prop_assert!(kept.iter().all(good));
        // As much of the length is left as was asked for.
        let share = (u.clamp(0.0, 1.0) - v.clamp(0.0, 1.0)).abs();
        let left: f64 = kept.iter().map(length).sum();
        prop_assert!((left - share * long).abs() < 1e-3 * (1.0 + long), "{left} of {long} by {share}");

        prop_assert!(good(&round_corners(&a, u * 20.0)));
        let waves = ZigZag { size: u * 10.0, ridges: v * 5.0, smooth: flag };
        prop_assert!(good(&zig_zag(&a, &waves)));
        prop_assert!(good(&pucker(&a, u * 100.0)));
        prop_assert!(twist(&both, u * 400.0, [v * 20.0, w * 20.0]).iter().all(good));
        let wander = Wander { seed: 3, time: v, space: w, correlation: u };
        let w = Wiggle { size: u * 10.0, detail: v * 5.0, smooth: flag, wander };
        prop_assert!(wiggle(&both, &w).iter().all(good));
    }
}

/// The area where `inside` holds, by the pixels that it covers.
fn covered(parts: &[&BezPath], inside: impl Fn(&[bool]) -> bool + Sync) -> f64 {
    let parts: Vec<Part<'_>> = parts
        .iter()
        .map(|path| Part {
            path,
            rule: FillRule::NonZero,
        })
        .collect();
    let all = [-200, -200, 200, 200];
    let c = coverage(&parts, Affine::IDENTITY, all, inside);
    c.map_or(0.0, |c| c.data.iter().map(|v| f64::from(*v)).sum())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: std::env::var("PROPTEST_CASES").ok().and_then(|v| v.parse().ok()).unwrap_or(300), failure_persistence: None, ..ProptestConfig::default() })]

    /// The areas are those that drawing the paths themselves gives, which is worked out in
    /// another way, and they do not overlap themselves.
    #[test]
    fn joined_areas_are_the_ones_that_are_drawn(a in trouble(), b in trouble(), grow in -6.0f64..6.0) {
        let both = [a.clone(), b.clone()];
        type Inside = fn(&[bool]) -> bool;
        let modes: [(MergeMode, Inside); 4] = [
            (MergeMode::Add, |i| i[0] || i[1]),
            (MergeMode::Subtract, |i| i[0] && !i[1]),
            (MergeMode::Intersect, |i| i[0] && i[1]),
            (MergeMode::Exclude, |i| i[0] != i[1]),
        ];
        // An empty path is no operand.
        if !a.is_empty() && !b.is_empty() {
            for (mode, inside) in modes {
                let m = merge(&both, mode, 1.0);
                let (got, want) = (covered(&[&m], |i| i[0]), covered(&[&a, &b], inside));
                prop_assert!((got - want).abs() < 0.1, "{mode:?}: {got}, not {want}");
                prop_assert!((area(&m) - want).abs() < 0.1, "{mode:?}: it overlaps itself");
            }
        }
        let o = offset(&a, grow, LineJoin::Round, 4.0, 1.0);
        prop_assert!(o.is_finite());
        let closed = contours(&a).iter().all(|c| c.closed);
        if closed {
            let edge = crate::geometry::outline(
                &merge(&both[..1], MergeMode::Add, 1.0),
                &crate::geometry::Line { width: 2.0 * grow.abs(), join: LineJoin::Round, ..Default::default() },
                1.0,
            );
            let want = if grow > 0.0 {
                covered(&[&a, &edge], |i| i[0] || i[1])
            } else {
                covered(&[&a, &edge], |i| i[0] && !i[1])
            };
            let got = covered(&[&o], |i| i[0]);
            prop_assert!((got - want).abs() < 0.2, "grown by {grow}: {got}, not {want}");
        }
    }
}

#[test]
fn a_star_with_many_copies_is_joined_in_time() {
    let star = polygon(&Polygon {
        points: 5.0,
        center: [0.0; 2],
        rotation: 0.0,
        outer: 30.0,
        outer_roundness: 20.0,
        inner: Some([14.0, 0.0]),
    });
    let many: Vec<BezPath> = (0..200)
        .map(|i| Affine::translate((f64::from(i % 20) * 23.0, f64::from(i / 20) * 23.0)) * &star)
        .collect();
    let at = std::time::Instant::now();
    let one = merge(&many, MergeMode::Add, 1.0);
    let took = at.elapsed();
    eprintln!("200 stars in {took:?}, {} elements", one.elements().len());
    assert!(one.winding(Point::new(230.0, 0.0)) != 0);
    assert!(took.as_secs() < 5);
}
