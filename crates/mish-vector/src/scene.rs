// SPDX-License-Identifier: GPL-3.0-only
//! What a shape layer draws at one moment: its tree of groups, paths and paints as a list
//! of outlines to fill, each with its paint.

use crate::geometry::{Line, largest_scale, outline};
use kurbo::{Affine, BezPath};
use mish_core::drawing::FillRule;
use mish_core::value::Gradient;

/// A shape with the values it has at this moment.
#[derive(Clone, Debug, PartialEq)]
pub enum Node {
    Path(BezPath),
    Fill {
        rule: FillRule,
        paint: Paint,
        opacity: f64,
    },
    Stroke {
        line: Line,
        paint: Paint,
        opacity: f64,
    },
    Group {
        items: Vec<Node>,
        transform: Affine,
        opacity: f64,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Paint {
    Color([f64; 4]),
    Linear {
        gradient: Gradient,
        from: [f64; 2],
        to: [f64; 2],
    },
    Radial {
        gradient: Gradient,
        center: [f64; 2],
        edge: [f64; 2],
    },
}

/// An outline with its paint, in the space of the layer.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    pub outline: BezPath,
    pub rule: FillRule,
    pub paint: Paint,
    /// From the space the paint is given in to that of the layer.
    pub space: Affine,
    pub opacity: f64,
}

/// What the shapes draw, in the order it is drawn in: the lowest first. A fill or a stroke
/// paints the paths above it in its group, with those of the groups among them. `scale` is
/// the number of pixels a unit of the layer will be drawn at.
pub fn drawn(items: &[Node], scale: f64) -> Vec<Drawn> {
    let mut out = Vec::new();
    collect(items, Affine::IDENTITY, 1.0, scale, &mut out);
    // Met from the top, drawn from the bottom.
    out.reverse();
    out
}

/// The paths of the shapes, without paint: for outlines and bounds on screen.
pub fn paths(items: &[Node]) -> BezPath {
    collect(items, Affine::IDENTITY, 1.0, 1.0, &mut Vec::new())
}

/// Adds what `items` draw to `out` and gives their paths, in their own space.
fn collect(
    items: &[Node],
    space: Affine,
    opacity: f64,
    scale: f64,
    out: &mut Vec<Drawn>,
) -> BezPath {
    let mut above = BezPath::new();
    for item in items {
        let (shape, rule, paint, own) = match item {
            Node::Path(p) => {
                above.extend(p.iter());
                continue;
            }
            Node::Group {
                items,
                transform,
                opacity: own,
            } => {
                let inner = collect(items, space * *transform, opacity * own, scale, out);
                above.extend((*transform * inner).iter());
                continue;
            }
            Node::Fill {
                rule,
                paint,
                opacity,
            } => (above.clone(), *rule, paint, *opacity),
            Node::Stroke {
                line,
                paint,
                opacity,
            } => (
                outline(&above, line, scale * largest_scale(space)),
                FillRule::NonZero,
                paint,
                *opacity,
            ),
        };
        let opacity = (opacity * own).clamp(0.0, 1.0);
        if opacity > 0.0 && !shape.elements().is_empty() {
            out.push(Drawn {
                outline: space * shape,
                rule,
                paint: paint.clone(),
                space,
                opacity,
            });
        }
    }
    above
}

/// The transform of a group of shapes. Angles are in degrees, the scale in percent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GroupTransform {
    pub anchor: [f64; 2],
    pub position: [f64; 2],
    pub scale: [f64; 2],
    pub rotation: f64,
    /// How far things lean, and along which direction.
    pub skew: f64,
    pub skew_axis: f64,
}

impl GroupTransform {
    pub fn affine(&self) -> Affine {
        let axis = self.skew_axis.to_radians();
        // Short of lying down flat, where nothing would be left.
        let lean = self.skew.clamp(-89.0, 89.0).to_radians().tan();
        Affine::translate((self.position[0], self.position[1]))
            * Affine::rotate(self.rotation.to_radians())
            * Affine::rotate(axis)
            * Affine::skew(-lean, 0.0)
            * Affine::rotate(-axis)
            * Affine::scale_non_uniform(self.scale[0] / 100.0, self.scale[1] / 100.0)
            * Affine::translate((-self.anchor[0], -self.anchor[1]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::rectangle;
    use kurbo::Shape;

    fn color(v: f64) -> Paint {
        Paint::Color([v, 0.0, 0.0, 1.0])
    }

    fn fill(v: f64) -> Node {
        Node::Fill {
            rule: FillRule::NonZero,
            paint: color(v),
            opacity: 1.0,
        }
    }

    fn square(size: f64) -> Node {
        Node::Path(rectangle([size, size], [0.0, 0.0], 0.0))
    }

    #[test]
    fn paints_take_the_paths_above_them() {
        let group = Node::Group {
            items: vec![square(2.0), fill(0.3)],
            transform: Affine::translate((10.0, 0.0)) * Affine::scale(2.0),
            opacity: 0.5,
        };
        let items = [square(4.0), fill(0.1), group, fill(0.2), square(100.0)];
        let d = drawn(&items, 1.0);
        let what: Vec<(f64, f64)> = d
            .iter()
            .map(|d| {
                let Paint::Color(c) = d.paint else {
                    panic!("a colour");
                };
                (c[0], d.outline.area().abs())
            })
            .collect();
        // The lowest first. It paints the square and the group's one; the last square is
        // below every paint and is not drawn.
        assert_eq!(what, [(0.2, 32.0), (0.3, 16.0), (0.1, 16.0)]);
        assert_eq!(
            d.iter().map(|d| d.opacity).collect::<Vec<_>>(),
            [1.0, 0.5, 1.0]
        );
        assert_eq!(d[1].outline.bounding_box().center().x, 10.0);
        assert_eq!(paths(&items).bounding_box().width(), 100.0);
    }

    #[test]
    fn a_stroke_is_scaled_with_its_group() {
        let line = Line {
            width: 2.0,
            ..Line::default()
        };
        let stroke = Node::Stroke {
            line,
            paint: color(1.0),
            opacity: 1.0,
        };
        let group = Node::Group {
            items: vec![square(10.0), stroke],
            transform: Affine::scale_non_uniform(3.0, 1.0),
            opacity: 1.0,
        };
        let b = drawn(&[group], 1.0)[0].outline.bounding_box();
        assert!((b.width() - 36.0).abs() < 1e-6 && (b.height() - 12.0).abs() < 1e-6);
    }

    #[test]
    fn groups_turn_around_their_anchor_and_lean() {
        let t = GroupTransform {
            anchor: [5.0, 5.0],
            position: [20.0, 0.0],
            scale: [200.0, 100.0],
            rotation: 90.0,
            skew: 0.0,
            skew_axis: 0.0,
        };
        let at = |t: &GroupTransform, x: f64, y: f64| {
            let p = t.affine() * kurbo::Point::new(x, y);
            [p.x, p.y].map(|v| (v * 1e9).round() / 1e9)
        };
        assert_eq!(at(&t, 5.0, 5.0), [20.0, 0.0]);
        assert_eq!(at(&t, 6.0, 5.0), [20.0, 2.0], "clockwise, twice as far");
        let lean = GroupTransform {
            anchor: [0.0; 2],
            position: [0.0; 2],
            scale: [100.0; 2],
            rotation: 0.0,
            skew: 45.0,
            skew_axis: 0.0,
        };
        // What is above leans to the right.
        assert_eq!(at(&lean, 0.0, -10.0), [10.0, -10.0]);
        let flat = GroupTransform { skew: 90.0, ..lean };
        assert!(flat.affine().is_finite());
    }
}
