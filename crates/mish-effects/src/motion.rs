// SPDX-License-Identifier: GPL-3.0-only
//! Effects that show the picture somewhere else: turned over at a line, or shifted around.

use crate::{Area, Category, Description, Param, ParamKind, Pass, Picture, Values, grown, same};

fn around(points: impl IntoIterator<Item = [f64; 2]>, and: Area) -> Area {
    points.into_iter().fold(and, |a, [x, y]| {
        [a[0].min(x), a[1].min(y), a[2].max(x), a[3].max(y)]
    })
}

fn corners([x0, y0, x1, y1]: Area) -> [[f64; 2]; 4] {
    [[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
}

/// The other side of the line through the centre. The angle is that of the side that is
/// covered: 0 shows the left half on the right.
fn mirrored(v: &Values, [x, y]: [f64; 2]) -> [f64; 2] {
    let ([cx, cy], [sx, sy]) = (v.pair("center"), v.scale());
    let (sin, cos) = v.number("angle").sin_cos();
    // In pixels of the layer, or a stretched one would not be turned over at a right angle.
    let (dx, dy) = ((x - cx) / sx, (y - cy) / sy);
    let far = 2.0 * (dx * cos + dy * sin);
    [cx + (dx - far * cos) * sx, cy + (dy - far * sin) * sy]
}

pub static MIRROR: Description = Description {
    id: "mirror",
    category: Category::Distort,
    params: &[
        Param::new("center", ParamKind::Point { default: [0.5; 2] }),
        Param::new("angle", ParamKind::Angle { default: 0.0 }),
    ],
    shader: include_str!("shaders/mirror.wgsl"),
    covers: same,
    reads: |v, area| {
        let other = corners(area).map(|p| mirrored(v, p));
        grown(around(other, area), [2.0; 2])
    },
    passes: |_, _: &Picture| vec![Pass::new("fs_mirror")],
};

/// What goes out at one edge comes in at the other.
pub static OFFSET: Description = Description {
    id: "offset",
    category: Category::Distort,
    params: &[
        Param::new("center", ParamKind::Point { default: [0.5; 2] }),
        Param::percent("original", 0.0),
    ],
    shader: concat!(
        include_str!("shaders/tiles.wgsl"),
        include_str!("shaders/offset.wgsl")
    ),
    covers: same,
    reads: |v, area| {
        let [[x, y], [ax, ay], [dx, dy]] = v.layer();
        let all = [
            [x, y],
            [x + ax, y + ay],
            [x + dx, y + dy],
            [x + ax + dx, y + ay + dy],
        ];
        grown(around(all, area), [2.0; 2])
    },
    passes: |v, _: &Picture| {
        let [corner, across, down] = v.layer();
        let middle = [0, 1].map(|i| corner[i] + (across[i] + down[i]) / 2.0);
        let center = v.pair("center");
        let still = (0..2).all(|i| (center[i] - middle[i]).abs() < 1e-6);
        if still || v.number("original") >= 1.0 {
            return Vec::new();
        }
        vec![Pass {
            work: 4.0,
            ..Pass::new("fs_offset")
        }]
    },
};
