// SPDX-License-Identifier: GPL-3.0-only
//! What a shape layer draws at one moment: its tree of groups, paths and paints as a list
//! of outlines to fill, each with its paint.

use crate::geometry::{Line, largest_scale, outline};
use crate::ops::{self, Repeater, Shake, Trim, Wiggle, ZigZag};
use kurbo::{Affine, BezPath};
use mish_core::drawing::{FillRule, LineJoin, MergeMode};
use mish_core::value::Gradient;
use std::ops::Range;

/// Copies stop when all paths together have more parts than this.
const MAX_PARTS: usize = 1_000_000;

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
    Operation(Operation),
}

/// Something that changes every path above it in its group, also in the groups there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Operation {
    Trim(Trim),
    RoundCorners {
        radius: f64,
    },
    Offset {
        amount: f64,
        join: LineJoin,
        miter_limit: f64,
    },
    ZigZag(ZigZag),
    Pucker {
        percent: f64,
    },
    Twist {
        degrees: f64,
        center: [f64; 2],
    },
    Wiggle(Wiggle),
    Merge(MergeMode),
    /// These two take the paint along.
    Repeat(Repeater),
    Shake(Shake),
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
/// paints the paths above it in its group, with those of the groups among them, as they are
/// after every operation below them. `scale` is the number of pixels a unit of the layer
/// will be drawn at.
pub fn drawn(items: &[Node], scale: f64) -> Vec<Drawn> {
    let mut all = Collected::default();
    all.collect(items, scale);
    // Met from the top, drawn from the bottom.
    let brushes = all.brushes.iter().rev();
    brushes.filter_map(|b| b.draw(&all.pieces, scale)).collect()
}

/// The paths of the shapes, without paint: for outlines and bounds on screen.
pub fn paths(items: &[Node]) -> BezPath {
    let mut all = Collected::default();
    all.collect(items, 1.0);
    let mut out = BezPath::new();
    for p in &all.pieces {
        out.extend((p.to * &p.path).iter());
    }
    out
}

/// A path and the map from its space to that of the list being gone through.
#[derive(Clone, Debug)]
struct Piece {
    path: BezPath,
    to: Affine,
    /// Which of the copies of its group it is in.
    copy: usize,
}

/// A fill or a stroke and the paths it is for.
#[derive(Clone, Debug)]
struct Brush<'a> {
    pieces: Range<usize>,
    /// None for a fill.
    line: Option<Line>,
    rule: FillRule,
    paint: &'a Paint,
    /// From the space it is given in, like that of a piece.
    to: Affine,
    opacity: f64,
    /// None if it paints several copies at once.
    copy: Option<usize>,
}

impl Brush<'_> {
    fn draw(&self, pieces: &[Piece], scale: f64) -> Option<Drawn> {
        let opacity = self.opacity.clamp(0.0, 1.0);
        let pieces = &pieces[self.pieces.clone()];
        if opacity == 0.0 || pieces.iter().all(|p| p.path.is_empty()) {
            return None;
        }
        let mut all = BezPath::new();
        let outline = match &self.line {
            None => {
                for p in pieces {
                    all.extend((p.to * &p.path).iter());
                }
                all
            }
            Some(line) => {
                // The line is as wide as it says where it is given, so it is drawn there.
                let flat = self.to.determinant().abs() < 1e-18;
                for p in pieces {
                    if p.to == self.to {
                        all.extend(p.path.iter());
                    } else if !flat {
                        all.extend((self.to.inverse() * p.to * &p.path).iter());
                    }
                }
                self.to * outline(&all, line, scale * largest_scale(self.to))
            }
        };
        (!outline.is_empty()).then(|| Drawn {
            outline,
            rule: self.rule,
            paint: self.paint.clone(),
            space: self.to,
            opacity,
        })
    }
}

/// All paths and paints of the shapes gone through, from the top.
#[derive(Default)]
struct Collected<'a> {
    pieces: Vec<Piece>,
    brushes: Vec<Brush<'a>>,
}

impl<'a> Collected<'a> {
    fn collect(&mut self, items: &'a [Node], scale: f64) {
        // What is in this list.
        let (first, brush) = (self.pieces.len(), self.brushes.len());
        let mut copies = 1;
        for item in items {
            let (line, rule, paint, opacity) = match item {
                Node::Path(p) => {
                    self.pieces.push(Piece {
                        path: p.clone(),
                        to: Affine::IDENTITY,
                        copy: 0,
                    });
                    continue;
                }
                Node::Group {
                    items,
                    transform,
                    opacity,
                } => {
                    let (p, b) = (self.pieces.len(), self.brushes.len());
                    self.collect(items, scale * largest_scale(*transform));
                    for p in &mut self.pieces[p..] {
                        p.to = *transform * p.to;
                        p.copy = 0;
                    }
                    for b in &mut self.brushes[b..] {
                        b.to = *transform * b.to;
                        b.opacity *= opacity;
                        b.copy = Some(0);
                    }
                    continue;
                }
                Node::Operation(op) => {
                    match op {
                        Operation::Repeat(r) => {
                            let n = self.repeat(first, brush, copies, r);
                            copies = (copies * n).max(1);
                        }
                        Operation::Shake(s) => self.shake(first, brush, s),
                        op => change(&mut self.pieces[first..], op, scale),
                    }
                    continue;
                }
                Node::Fill {
                    rule,
                    paint,
                    opacity,
                } => (None, *rule, paint, *opacity),
                Node::Stroke {
                    line,
                    paint,
                    opacity,
                } => (Some(*line), FillRule::NonZero, paint, *opacity),
            };
            self.brushes.push(Brush {
                pieces: first..self.pieces.len(),
                line,
                rule,
                paint,
                to: Affine::IDENTITY,
                opacity,
                copy: (copies == 1).then_some(0),
            });
        }
    }

    /// Copy what there is since `first` and `brush`; gives how many there are then.
    fn repeat(&mut self, first: usize, brush: usize, copies: usize, r: &Repeater) -> usize {
        let pieces = self.pieces.split_off(first);
        let brushes = self.brushes.split_off(brush);
        let parts: usize = pieces.iter().map(|p| p.path.elements().len()).sum();
        let parts = parts + pieces.len() + brushes.len();
        let n = r.count().min(MAX_PARTS / parts.max(1));
        for i in 0..n {
            let by = r.affine(i);
            self.pieces.extend(pieces.iter().map(|p| Piece {
                to: by * p.to,
                copy: p.copy + i * copies,
                path: p.path.clone(),
            }));
        }
        for i in 0..n {
            // The uppermost comes first.
            let i = if r.above { n - 1 - i } else { i };
            let (by, opacity) = (r.affine(i), r.opacity(i));
            let on = i * pieces.len();
            self.brushes.extend(brushes.iter().map(|b| Brush {
                pieces: b.pieces.start + on..b.pieces.end + on,
                to: by * b.to,
                opacity: b.opacity * opacity,
                copy: b.copy.map(|c| c + i * copies),
                ..b.clone()
            }));
        }
        n
    }

    fn shake(&mut self, first: usize, brush: usize, s: &Shake) {
        for p in &mut self.pieces[first..] {
            p.to = s.affine(p.copy) * p.to;
        }
        for b in &mut self.brushes[brush..] {
            // Paint for several copies stays while they move.
            if let Some(copy) = b.copy {
                b.to = s.affine(copy) * b.to;
            }
        }
    }
}

/// Do what an operation does to paths, in the space of its list.
fn change(pieces: &mut [Piece], op: &Operation, scale: f64) {
    for p in &mut *pieces {
        if p.to != Affine::IDENTITY {
            p.path = p.to * &p.path;
            p.to = Affine::IDENTITY;
        }
        // Nothing can be made of what is not made of numbers.
        if !p.path.is_finite() {
            p.path = BezPath::new();
        }
    }
    let all = |pieces: &mut [Piece], f: &dyn Fn(&[BezPath]) -> Vec<BezPath>| {
        let paths: Vec<BezPath> = pieces
            .iter_mut()
            .map(|p| std::mem::take(&mut p.path))
            .collect();
        for (p, new) in pieces.iter_mut().zip(f(&paths)) {
            p.path = new;
        }
    };
    let each = |pieces: &mut [Piece], f: &dyn Fn(&BezPath) -> BezPath| {
        for p in pieces {
            p.path = f(&p.path);
        }
    };
    match *op {
        Operation::Trim(t) => all(pieces, &|p| ops::trim(p, &t)),
        Operation::RoundCorners { radius } => each(pieces, &|p| ops::round_corners(p, radius)),
        Operation::Offset {
            amount,
            join,
            miter_limit,
        } => each(pieces, &|p| {
            ops::offset(p, amount, join, miter_limit, scale)
        }),
        Operation::ZigZag(z) => each(pieces, &|p| ops::zig_zag(p, &z)),
        Operation::Pucker { percent } => each(pieces, &|p| ops::pucker(p, percent)),
        Operation::Twist { degrees, center } => all(pieces, &|p| ops::twist(p, degrees, center)),
        Operation::Wiggle(w) => all(pieces, &|p| ops::wiggle(p, &w)),
        // The first one becomes all of them: paint for it shows them, paint for others nothing.
        Operation::Merge(mode) => all(pieces, &|p| vec_of(ops::merge(p, mode, scale), p)),
        // They change where things are, not what they are.
        Operation::Repeat(_) | Operation::Shake(_) => {}
    }
}

/// The merged path in the place of the first that was not empty.
fn vec_of(merged: BezPath, of: &[BezPath]) -> Vec<BezPath> {
    let mut out = vec![BezPath::new(); of.len()];
    let first = of.iter().position(|p| !p.is_empty());
    if let Some(out) = first.and_then(|i| out.get_mut(i)) {
        *out = merged;
    }
    out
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

    const HALF: Operation = Operation::Trim(Trim {
        start: 0.0,
        end: 0.5,
        offset: 0.0,
        in_a_row: false,
    });

    fn row(copies: f64) -> Repeater {
        Repeater {
            copies,
            offset: 0.0,
            above: false,
            anchor: [0.0; 2],
            position: [10.0, 0.0],
            scale: [100.0; 2],
            rotation: 0.0,
            start_opacity: 1.0,
            end_opacity: 0.5,
        }
    }

    fn stroke(width: f64) -> Node {
        Node::Stroke {
            line: Line {
                width,
                ..Line::default()
            },
            paint: color(0.5),
            opacity: 1.0,
        }
    }

    /// The area of everything drawn, and where its middle is in x.
    fn seen(items: &[Node]) -> Vec<[f64; 2]> {
        let round = |v: f64| (v * 1e3).round() / 1e3;
        let all = drawn(items, 1.0);
        let one = |d: &Drawn| [d.outline.area().abs(), d.outline.bounding_box().center().x];
        all.iter().map(|d| one(d).map(round)).collect()
    }

    #[test]
    fn paint_shows_what_operations_below_it_make() {
        let op = |o: Operation| Node::Operation(o);
        // Two sides of the square with a line of 1, one corner of which is cut off once.
        let above = seen(&[square(4.0), stroke(1.0), op(HALF)]);
        let below = seen(&[square(4.0), op(HALF), stroke(1.0)]);
        assert_eq!(above, below);
        assert!((above[0][0] - 8.0).abs() < 0.3, "{above:?}");
        // Also in groups above it, in the space of its own list.
        let group = Node::Group {
            items: vec![square(2.0), stroke(0.5)],
            transform: Affine::scale(2.0),
            opacity: 1.0,
        };
        let inner = seen(&[group.clone(), op(HALF)]);
        assert_eq!(inner, above, "the line is as wide as the group makes it");
        // Paths that come later are left alone.
        let later = seen(&[op(HALF), square(4.0), fill(1.0)]);
        assert_eq!(later, [[16.0, 0.0]]);
        // Outlines on screen are the final ones too.
        let p = paths(&[square(4.0), op(HALF)]);
        assert!((p.perimeter(1e-6) - 8.0).abs() < 1e-6);
    }

    #[test]
    fn copies_take_their_paint_along() {
        let repeat = Node::Operation(Operation::Repeat(row(3.0)));
        let items = [square(4.0), fill(0.1), repeat.clone()];
        let d = drawn(&items, 1.0);
        let what = |d: &[Drawn]| -> Vec<(f64, f64)> {
            let x = |d: &Drawn| d.outline.bounding_box().center().x;
            d.iter().map(|d| (x(d), d.opacity)).collect()
        };
        // The last one is the lowest.
        assert_eq!(what(&d), [(20.0, 0.5), (10.0, 0.75), (0.0, 1.0)]);
        let over = Node::Operation(Operation::Repeat(Repeater {
            above: true,
            ..row(3.0)
        }));
        let d = drawn(&[square(4.0), fill(0.1), over], 1.0);
        assert_eq!(what(&d), [(0.0, 1.0), (10.0, 0.75), (20.0, 0.5)]);
        // Paint below it is one for all copies, and an operation below that changes each.
        let one = seen(&[square(4.0), repeat.clone(), fill(0.1)]);
        assert_eq!(one, [[48.0, 10.0]]);
        // Copies of copies.
        let up = Node::Operation(Operation::Repeat(Repeater {
            position: [0.0, 10.0],
            ..row(2.0)
        }));
        assert_eq!(seen(&[square(4.0), fill(0.1), repeat, up]).len(), 6);
        assert!(
            seen(&[
                square(4.0),
                fill(0.1),
                Node::Operation(Operation::Repeat(row(0.0)))
            ])
            .is_empty()
        );
    }

    #[test]
    fn copies_without_end_stop_in_time() {
        let many = || Node::Operation(Operation::Repeat(row(1e9)));
        let items = [square(4.0), fill(0.1), many(), many(), many()];
        let d = drawn(&items, 1.0);
        assert!(!d.is_empty() && d.len() < MAX_PARTS, "{}", d.len());
    }

    #[test]
    fn each_copy_shakes_by_itself() {
        let shake = Shake {
            anchor: [0.0; 2],
            position: [0.0, 5.0],
            scale: [0.0; 2],
            rotation: 0.0,
            wander: ops::Wander {
                seed: 2,
                time: 0.4,
                space: 0.0,
                correlation: 0.0,
            },
        };
        let y = |d: &Drawn| d.outline.bounding_box().center().y;
        let items = |paint_last: bool| {
            let mut v = vec![square(4.0), Node::Operation(Operation::Repeat(row(4.0)))];
            v.insert(if paint_last { 2 } else { 1 }, fill(0.1));
            v.push(Node::Operation(Operation::Shake(shake)));
            v
        };
        let apart: Vec<f64> = drawn(&items(false), 1.0).iter().map(y).collect();
        assert_eq!(apart.len(), 4);
        assert!(
            apart.windows(2).all(|w| (w[0] - w[1]).abs() > 1e-3),
            "{apart:?}"
        );
        assert!(apart.iter().all(|v| v.abs() <= 5.0));
        // With one paint for all the paths still move, each as before.
        let one = drawn(&items(true), 1.0);
        assert_eq!(one.len(), 1);
        let b = one[0].outline.bounding_box();
        let (lo, hi) = apart
            .iter()
            .fold((9.0f64, -9.0f64), |(a, b), v| (a.min(*v), b.max(*v)));
        assert!((b.y0 - (lo - 2.0)).abs() < 1e-9 && (b.y1 - (hi + 2.0)).abs() < 1e-9);
    }

    #[test]
    fn merged_paths_are_painted_by_the_first_paint() {
        let merge = Node::Operation(Operation::Merge(MergeMode::Subtract));
        let hole = Node::Path(rectangle([2.0, 2.0], [0.0, 0.0], 0.0));
        let items = [square(4.0), hole.clone(), merge.clone(), fill(0.1)];
        assert_eq!(seen(&items), [[12.0, 0.0]]);
        let groups = |v: f64, n: Node| Node::Group {
            items: vec![n, fill(v)],
            transform: Affine::IDENTITY,
            opacity: 1.0,
        };
        let d = drawn(&[groups(0.7, square(4.0)), groups(0.2, hole), merge], 1.0);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].paint, color(0.7));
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
