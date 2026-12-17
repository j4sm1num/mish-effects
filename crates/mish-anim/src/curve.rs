// SPDX-License-Identifier: GPL-3.0-only
//! Temporal interpolation of one segment between two keyframes.
//!
//! The segment is a cubic Bezier in (time, value) space. Speed sets the slope of each
//! handle and influence its length as a fraction of the segment. Value at a time is
//! found by solving x(u) = t for the curve parameter u.

use mish_core::{Ease, Interp};

/// One side of a segment.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Side {
    pub interp: Interp,
    pub ease: Ease,
}

/// Value at `t` seconds into a segment of `dur` seconds going from `v0` to `v1`.
/// `out` is the first key's outgoing side, `inn` the second key's incoming side.
pub fn segment(v0: f64, v1: f64, dur: f64, t: f64, out: Side, inn: Side) -> f64 {
    if t >= dur {
        return v1;
    }
    if out.interp == Interp::Hold || t <= 0.0 {
        return v0;
    }
    let delta = v1 - v0;
    let lin_speed = delta / dur;
    // A linear side behaves like a Bezier handle that points along the straight line
    // with one third of the segment: with two linear sides the cubic is the line itself.
    let (i0, s0) = match out.interp {
        Interp::Bezier => (out.ease.clamped_influence(), out.ease.speed),
        _ => (1.0 / 3.0, lin_speed),
    };
    let (i1, s1) = match inn.interp {
        Interp::Bezier => (inn.ease.clamped_influence(), inn.ease.speed),
        _ => (1.0 / 3.0, lin_speed),
    };
    let x1 = i0 * dur;
    let y1 = v0 + s0 * x1;
    let x2 = dur - i1 * dur;
    let y2 = v1 - s1 * (i1 * dur);
    let u = solve_x(x1, x2, dur, t);
    bezier(v0, y1, y2, v1, u)
}

/// Derivative of `segment` with respect to time, in value units per second.
pub fn segment_speed(v0: f64, v1: f64, dur: f64, t: f64, out: Side, inn: Side) -> f64 {
    let h = (dur * 1e-6).max(1e-9);
    let a = (t - h).max(0.0);
    let b = (t + h).min(dur);
    if b <= a {
        return 0.0;
    }
    (segment(v0, v1, dur, b, out, inn) - segment(v0, v1, dur, a, out, inn)) / (b - a)
}

fn bezier(p0: f64, p1: f64, p2: f64, p3: f64, u: f64) -> f64 {
    let m = 1.0 - u;
    m * m * m * p0 + 3.0 * m * m * u * p1 + 3.0 * m * u * u * p2 + u * u * u * p3
}

fn bezier_d(p0: f64, p1: f64, p2: f64, p3: f64, u: f64) -> f64 {
    let m = 1.0 - u;
    3.0 * (m * m * (p1 - p0) + 2.0 * m * u * (p2 - p1) + u * u * (p3 - p2))
}

/// Solve x(u) = t for x(u) = Bezier(0, x1, x2, dur), with 0 <= x1, x2 <= dur.
///
/// Such an x(u) never decreases (its derivative is a non-negative quadratic), but it can
/// be flat at a point when both influences are 100 %, where plain Newton fails. Newton is
/// therefore kept inside a bisection bracket.
pub fn solve_x(x1: f64, x2: f64, dur: f64, t: f64) -> f64 {
    let (mut lo, mut hi) = (0.0f64, 1.0f64);
    let mut u = t / dur;
    let tol = dur * 1e-12;
    for _ in 0..100 {
        let x = bezier(0.0, x1, x2, dur, u) - t;
        if x.abs() <= tol {
            return u;
        }
        if x < 0.0 {
            lo = u;
        } else {
            hi = u;
        }
        let d = bezier_d(0.0, x1, x2, dur, u);
        let newton = u - x / d;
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

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    fn side(interp: Interp, speed: f64, influence: f64) -> Side {
        Side {
            interp,
            ease: Ease::new(speed, influence),
        }
    }

    #[test]
    fn linear_is_exact() {
        let l = side(Interp::Linear, 0.0, 0.0);
        for i in 0..=10 {
            let t = i as f64 / 10.0 * 2.0;
            let v = segment(10.0, 30.0, 2.0, t, l, l);
            assert!((v - (10.0 + 10.0 * t)).abs() < 1e-9, "t={t} v={v}");
        }
    }

    #[test]
    fn hold_keeps_the_first_value() {
        let h = side(Interp::Hold, 0.0, 0.0);
        let l = side(Interp::Linear, 0.0, 0.0);
        assert_eq!(segment(1.0, 9.0, 1.0, 0.99, h, l), 1.0);
        assert_eq!(segment(1.0, 9.0, 1.0, 1.0, h, l), 9.0);
    }

    #[test]
    fn ease_speed_is_the_handle_slope() {
        // Ease out of the first key at 50 units/s, influence 33 %; ease into the second at 0.
        let out = side(Interp::Bezier, 50.0, 0.33);
        let inn = side(Interp::Bezier, 0.0, 0.33);
        let s0 = segment_speed(0.0, 100.0, 1.0, 1e-7, out, inn);
        let s1 = segment_speed(0.0, 100.0, 1.0, 1.0 - 1e-7, out, inn);
        assert!((s0 - 50.0).abs() < 0.05, "start speed {s0}");
        assert!(s1.abs() < 0.05, "end speed {s1}");
    }

    #[test]
    fn extreme_influences_are_monotonic_and_exact_at_ends() {
        for (i0, i1) in [
            (0.0, 0.0),
            (1.0, 1.0),
            (0.001, 1.0),
            (1.0, 0.001),
            (0.5, 0.5),
        ] {
            let out = side(Interp::Bezier, 0.0, i0);
            let inn = side(Interp::Bezier, 0.0, i1);
            let mut prev = segment(0.0, 1.0, 1.0, 0.0, out, inn);
            assert_eq!(prev, 0.0);
            for n in 1..=1000 {
                let v = segment(0.0, 1.0, 1.0, n as f64 / 1000.0, out, inn);
                assert!(
                    v.is_finite() && v >= prev - 1e-12,
                    "i0={i0} i1={i1} n={n} v={v} prev={prev}"
                );
                prev = v;
            }
            assert_eq!(prev, 1.0);
        }
    }

    proptest! {
        #[test]
        fn solve_x_inverts(x1 in 0.0f64..=1.0, x2 in 0.0f64..=1.0, dur in 0.001f64..1000.0, f in 0.0f64..=1.0) {
            let t = f * dur;
            let u = solve_x(x1 * dur, x2 * dur, dur, t);
            prop_assert!((0.0..=1.0).contains(&u));
            let x = bezier(0.0, x1 * dur, x2 * dur, dur, u);
            prop_assert!((x - t).abs() <= dur * 1e-9, "x={x} t={t}");
        }

        #[test]
        fn segment_is_finite(v0 in -1e6f64..1e6, v1 in -1e6f64..1e6, s0 in -1e5f64..1e5, s1 in -1e5f64..1e5,
                             i0 in 0.0f64..=1.0, i1 in 0.0f64..=1.0, f in 0.0f64..=1.0) {
            let v = segment(v0, v1, 2.0, 2.0 * f, side(Interp::Bezier, s0, i0), side(Interp::Bezier, s1, i1));
            prop_assert!(v.is_finite());
        }
    }
}
