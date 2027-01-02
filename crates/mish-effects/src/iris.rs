// SPDX-License-Identifier: GPL-3.0-only
//! A transition: a hole with any number of points opens, or what is left closes to one.

use crate::wipes::{COMPLETION, FEATHER, begun};
use crate::{Category, Description, Param, ParamKind, Pass, Picture, same};
use std::f64::consts::{PI, TAU};

/// A star with `points` points. Where its edge is goes by sizes: that of a place is how far the
/// points are from the middle of the star whose edge goes through it.
struct Star {
    sector: f64,
    /// A side goes along `x + steep * y = size`, with a point on the axis.
    steep: f64,
    turn: f64,
}

impl Star {
    /// The corners between the points are `deep` of the way from a straight side to the middle.
    fn new(points: f64, deep: f64, turn: f64) -> Star {
        let sector = TAU / points.round().max(3.0);
        let (sin, cos) = (sector / 2.0).sin_cos();
        let inner = cos * (1.0 - deep);
        Star {
            sector,
            steep: (1.0 - inner * cos) / (inner * sin),
            turn,
        }
    }

    fn size_at(&self, [x, y]: [f64; 2]) -> f64 {
        let turn = x.atan2(-y) - self.turn;
        let turn = (turn - (turn / self.sector).round() * self.sector).abs();
        x.hypot(y) * (turn.cos() + self.steep * turn.sin())
    }

    /// The largest size along a straight line. It goes evenly between the directions of the points
    /// and the corners, so only there and at the ends it can be.
    fn largest(&self, a: [f64; 2], b: [f64; 2]) -> f64 {
        let way = [b[0] - a[0], b[1] - a[1]];
        let half = self.sector / 2.0;
        let many = (PI / half).round() as u32;
        let meets = (0..many).filter_map(|i| {
            let (sin, cos) = (self.turn + f64::from(i) * half).sin_cos();
            // The line through the middle in this direction, both ways.
            let across = way[0] * cos + way[1] * sin;
            let t = -(a[0] * cos + a[1] * sin) / across;
            (0.0..=1.0).contains(&t).then(|| {
                let at = [a[0] + way[0] * t, a[1] + way[1] * t];
                self.size_at(at)
            })
        });
        meets.fold(self.size_at(a).max(self.size_at(b)), f64::max)
    }
}

pub static IRIS: Description = Description {
    id: "iris",
    category: Category::Transition,
    params: &[
        COMPLETION,
        Param::new(
            "way",
            ParamKind::Menu {
                default: 0,
                items: &["opens", "closes"],
            },
        ),
        Param::new("center", ParamKind::Point { default: [0.5; 2] }),
        Param::number("points", 6.0, [3.0, 100.0], [3.0, 24.0]),
        Param::of("star", crate::Unit::Percent, 0.0, [0.0, 95.0], [0.0, 95.0]),
        Param::new("angle", ParamKind::Angle { default: 0.0 }),
        FEATHER,
    ],
    shader: concat!(
        include_str!("shaders/turns.wgsl"),
        include_str!("shaders/iris.wgsl")
    ),
    covers: same,
    reads: same,
    passes: |v, _: &Picture| {
        begun(v, |done| {
            let star = Star::new(v.number("points"), v.number("star"), v.number("angle"));
            let scale = v.scale().map(|s| s.max(1e-6));
            let center = v.pair("center");
            let [corner, across, down] = v.layer();
            let at = |x: f64, y: f64| {
                [0, 1].map(|i| (corner[i] + across[i] * x + down[i] * y - center[i]) / scale[i])
            };
            let corners = [at(0.0, 0.0), at(1.0, 0.0), at(1.0, 1.0), at(0.0, 1.0)];
            let sides = (0..4).map(|i| star.largest(corners[i], corners[(i + 1) % 4]));
            let last = sides.fold(0.0, f64::max);
            // An edge is never harder than a pixel.
            let one = 0.5 * (1.0 / scale[0] + 1.0 / scale[1]);
            let soft = (v.pair("feather")[0] / scale[0]).max(one) * 1f64.hypot(star.steep);
            let edge = if v.choice("way") == 1 {
                (last + soft) * (1.0 - done)
            } else {
                (last + soft) * done - soft
            };
            Pass {
                numbers: [star.steep, edge, 1.0 / soft, star.sector / TAU].map(|n| n as f32),
                ..Pass::new("fs_iris")
            }
        })
    },
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_edge_of_a_star_goes_through_its_points_and_corners() {
        for points in [3.0, 5.0, 12.0] {
            for deep in [0.0, 0.5, 0.9] {
                let star = Star::new(points, deep, 0.3);
                let to = |turn: f64, far: f64| [far * turn.sin(), -far * turn.cos()];
                let half = PI / points;
                let inner = half.cos() * (1.0 - deep);
                for i in 0..points as u32 {
                    let turn = 0.3 + f64::from(i) * TAU / points;
                    assert!((star.size_at(to(turn, 7.0)) - 7.0).abs() < 1e-9);
                    let corner = star.size_at(to(turn + half, 7.0 * inner));
                    assert!((corner - 7.0).abs() < 1e-9, "{points} {deep}: {corner}");
                }
            }
        }
    }

    /// Where nothing is left is found by more places than the corners.
    #[test]
    fn the_largest_size_is_on_the_edge_of_the_layer() {
        for (points, deep, turn) in [(4.0, 0.8, 0.0), (5.0, 0.6, 0.4), (3.0, 0.0, 2.0)] {
            let star = Star::new(points, deep, turn);
            let (a, b) = ([-90.0, 50.0], [110.0, 50.0]);
            let found = star.largest(a, b);
            let steps = (0..=20_000).map(|i| star.size_at([-90.0 + f64::from(i) * 0.01, 50.0]));
            let seen = steps.fold(0.0, f64::max);
            assert!(
                found >= seen - 1e-9 && found - seen < 0.2,
                "{found}, {seen}"
            );
        }
    }
}
