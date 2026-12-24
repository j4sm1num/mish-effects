// SPDX-License-Identifier: GPL-3.0-only
//! Curves: a smooth line through a few points that never goes beyond them.

/// How many points of a curve count.
pub const POINTS: usize = 16;

/// Points closer to each other than this are one.
const NEAR: f64 = 1e-4;

/// The points of a curve as the shader gets them: place, value and slope, by their places and
/// the last one repeated. None if there are none.
///
/// The slopes are those of a monotone cubic (Fritsch and Carlson): between two points the line
/// stays between their values, so that a curve that rises everywhere gives no darker bands.
pub(crate) fn line(points: &[[f64; 2]]) -> Option<[[f64; 4]; POINTS]> {
    let mut all: Vec<[f64; 2]> = points
        .iter()
        .take(4 * POINTS)
        .map(|p| p.map(|v| v.clamp(0.0, 1.0)))
        .collect();
    all.sort_by(|a, b| a[0].total_cmp(&b[0]));
    all.dedup_by(|b, a| b[0] - a[0] < NEAR);
    all.truncate(POINTS);
    let last = all.len().checked_sub(1)?;
    let wide = |i: usize| all[i + 1][0] - all[i][0];
    let steep = |i: usize| (all[i + 1][1] - all[i][1]) / wide(i);
    // At an end: that of the parabola through three points, if it does not turn around.
    let end = |i: usize, j: usize| {
        let ((h, k), (a, b)) = ((wide(i), wide(j)), (steep(i), steep(j)));
        let s = ((2.0 * h + k) * a - h * b) / (h + k);
        if s * a <= 0.0 {
            0.0
        } else if a * b <= 0.0 && s.abs() > 3.0 * a.abs() {
            3.0 * a
        } else {
            s
        }
    };
    let slope = |i: usize| match (i, last) {
        (_, 0) => 0.0,
        (_, 1) => steep(0),
        (0, _) => end(0, 1),
        _ if i == last => end(last - 1, last - 2),
        _ => {
            let ((h, k), (a, b)) = ((wide(i - 1), wide(i)), (steep(i - 1), steep(i)));
            if a * b <= 0.0 {
                0.0
            } else {
                let (v, w) = (2.0 * k + h, k + 2.0 * h);
                (v + w) / (v / a + w / b)
            }
        }
    };
    Some(std::array::from_fn(|i| {
        let i = i.min(last);
        [all[i][0], all[i][1], slope(i), 0.0]
    }))
}

/// The curve changes nothing.
pub(crate) fn is_straight(line: &[[f64; 4]]) -> bool {
    let ends = line.first().zip(line.last());
    ends.is_some_and(|(a, b)| a[0] == 0.0 && b[0] == 1.0) && line.iter().all(|p| p[0] == p[1])
}

/// The value at `x`, as the shader works it out. Beyond 0 and 1 the line goes on straight if
/// its end is there: colours can be brighter than white.
pub fn along(line: &[[f64; 4]], x: f64) -> f64 {
    let (Some(first), Some(last)) = (line.first(), line.last()) else {
        return x;
    };
    if x <= first[0] {
        let on = if first[0] <= 0.0 { first[2] } else { 0.0 };
        return first[1] + (x - first[0]) * on;
    }
    if x >= last[0] {
        let on = if last[0] >= 1.0 { last[2] } else { 0.0 };
        return last[1] + (x - last[0]) * on;
    }
    let i = line.partition_point(|p| p[0] < x).clamp(1, line.len() - 1);
    let (a, b) = (line[i - 1], line[i]);
    let h = b[0] - a[0];
    let t = (x - a[0]) / h;
    let (u, v) = (t * t, t * t * t);
    (2.0 * v - 3.0 * u + 1.0) * a[1]
        + (v - 2.0 * u + t) * h * a[2]
        + (3.0 * u - 2.0 * v) * b[1]
        + (v - u) * h * b[2]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_straight_line_changes_nothing() {
        for points in [
            &[[0.0, 0.0], [1.0, 1.0]][..],
            &[[1.0, 1.0], [0.25, 0.25], [0.0, 0.0]],
        ] {
            let l = line(points).expect("points");
            assert!(is_straight(&l));
            for i in -20..=40 {
                let x = f64::from(i) / 20.0;
                assert!((along(&l, x) - x).abs() < 1e-12, "{x}");
            }
        }
        // It ends before white: all that is brighter stays there.
        let l = line(&[[0.0, 0.0], [0.5, 0.5]]).expect("points");
        assert!(!is_straight(&l));
        assert_eq!(along(&l, 3.0), 0.5);
        assert!(line(&[]).is_none());
        assert_eq!(along(&line(&[[0.3, 0.7]]).expect("one"), 0.9), 0.7);
    }

    #[test]
    fn it_goes_through_its_points_and_never_beyond_them() {
        let mut seed = 7u64;
        let mut next = || {
            seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
            (seed >> 40) as f64 / f64::from(1 << 24)
        };
        for n in 2..=POINTS {
            for _ in 0..200 {
                let points: Vec<_> = (0..n).map(|_| [next(), next()]).collect();
                let l = line(&points).expect("points");
                for w in l.windows(2).filter(|w| w[0][0] < w[1][0]) {
                    assert!((along(&l, w[0][0]) - w[0][1]).abs() < 1e-9);
                    let [low, high] = [w[0][1].min(w[1][1]), w[0][1].max(w[1][1])];
                    for i in 0..=16 {
                        let x = w[0][0] + (w[1][0] - w[0][0]) * f64::from(i) / 16.0;
                        let y = along(&l, x);
                        assert!((low - 1e-9..=high + 1e-9).contains(&y), "{l:?} at {x}");
                    }
                }
            }
        }
    }
}
