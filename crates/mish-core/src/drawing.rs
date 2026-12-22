// SPDX-License-Identifier: GPL-3.0-only
//! Masks and shapes: what is drawn on a layer with paths.
//!
//! A layer keeps the list of its masks and, if it is a shape layer, the tree of its shapes.
//! What can be animated is with the layer's other properties: `masks.<id>.<name>` and
//! `shapes.<id>.<name>`. So keyframes, copying and the timeline treat them like any other
//! property, and a mask or a shape that moves in its list takes its keyframes along.

use crate::Id;
use crate::layer::props;
use crate::property::{PropGroup, Property};
use crate::value::{BezierPath, Gradient, GradientStop, Value};
use imbl::Vector;
use serde::{Deserialize, Serialize};

/// Shapes nested deeper than this are refused.
pub const MAX_SHAPE_DEPTH: usize = 32;

/// How a mask joins those above it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MaskMode {
    /// It does nothing: a path to keep, or for something else to follow.
    None,
    #[default]
    Add,
    Subtract,
    Intersect,
    Lighten,
    Darken,
    Difference,
}

impl MaskMode {
    pub const ALL: [MaskMode; 7] = [
        MaskMode::None,
        MaskMode::Add,
        MaskMode::Subtract,
        MaskMode::Intersect,
        MaskMode::Lighten,
        MaskMode::Darken,
        MaskMode::Difference,
    ];
}

/// A mask of a layer. Its path, feather, opacity and expansion are properties.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Mask {
    /// Unique among the masks of the layer.
    pub id: Id,
    pub name: String,
    pub mode: MaskMode,
    pub inverted: bool,
    pub locked: bool,
    /// Colour of its outline in the viewer, an index like a layer's label.
    pub label: u8,
}

impl Mask {
    pub fn new(id: Id, name: impl Into<String>) -> Mask {
        Mask {
            id,
            name: name.into(),
            mode: MaskMode::Add,
            inverted: false,
            locked: false,
            label: 0,
        }
    }

    /// The path of one of the properties of mask `id` in its layer.
    pub fn prop(id: Id, name: &str) -> Vec<String> {
        vec![props::MASKS.to_owned(), id.0.to_string(), name.to_owned()]
    }

    /// The properties a mask has, with the values of a new one.
    pub fn defaults() -> [(&'static str, Property); 4] {
        [
            (
                props::PATH,
                Property::new(Value::Path(BezierPath::default())),
            ),
            (props::FEATHER, Property::new(Value::Vec2([0.0; 2]))),
            (props::OPACITY, Property::new(Value::Scalar(100.0))),
            (props::EXPANSION, Property::new(Value::Scalar(0.0))),
        ]
    }

    /// The properties of a new mask with this path.
    pub fn props(path: BezierPath) -> PropGroup {
        let mut g = group(Mask::defaults());
        g.insert(&[props::PATH.to_owned()], Property::new(Value::Path(path)));
        g
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FillRule {
    #[default]
    NonZero,
    EvenOdd,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineCap {
    #[default]
    Butt,
    Round,
    Square,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LineJoin {
    #[default]
    Miter,
    Round,
    Bevel,
}

/// How wide a stroke is along its path.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrokeWidth {
    #[default]
    Even,
    /// Thinner towards its ends.
    Taper,
    /// Up and down.
    Wave,
    TaperAndWave,
}

impl StrokeWidth {
    pub fn is_even(&self) -> bool {
        *self == StrokeWidth::Even
    }

    pub fn tapers(self) -> bool {
        matches!(self, StrokeWidth::Taper | StrokeWidth::TaperAndWave)
    }

    pub fn waves(self) -> bool {
        matches!(self, StrokeWidth::Wave | StrokeWidth::TaperAndWave)
    }
}

/// What paints a fill or a stroke.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaintKind {
    #[default]
    Color,
    /// Along the line from its start to its end.
    Linear,
    /// Around its start, as far as its end.
    Radial,
}

/// What becomes of paths that are merged into one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MergeMode {
    /// All of them as they are: where they overlap is up to the fill.
    Merge,
    #[default]
    Add,
    /// The uppermost without the others.
    Subtract,
    Intersect,
    /// Where an odd number of them are.
    Exclude,
}

/// A part of a shape layer. Fills and strokes paint every path above them in their group.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Shape {
    /// Unique among the shapes of the layer.
    pub id: Id,
    pub name: String,
    pub visible: bool,
    pub kind: ShapeKind,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ShapeKind {
    /// Shapes with a transform of their own.
    Group {
        items: Vector<Shape>,
    },
    Rectangle,
    Ellipse,
    /// Corners on a circle, and with `star` others between them on an inner one.
    Polygon {
        star: bool,
    },
    Path,
    Fill {
        paint: PaintKind,
        rule: FillRule,
    },
    Stroke {
        paint: PaintKind,
        cap: LineCap,
        join: LineJoin,
        #[serde(default, skip_serializing_if = "StrokeWidth::is_even")]
        width: StrokeWidth,
    },
    // Operations change every path above them in their group, also in groups there. Paint
    // shows what becomes of its paths in the end, wherever it is in the list.
    /// Keeps a part of each path, or of all as if they were one.
    Trim {
        in_a_row: bool,
    },
    RoundCorners,
    /// Grows or shrinks what the paths enclose.
    Offset {
        join: LineJoin,
    },
    ZigZag {
        smooth: bool,
    },
    /// Draws the vertices to the middle while the sides swell, or the other way round.
    Pucker,
    Twist,
    /// The points wander about by themselves.
    WigglePath {
        smooth: bool,
    },
    Merge {
        mode: MergeMode,
    },
    /// Copies of all that is above, each `above` or below the one before.
    Repeat {
        above: bool,
    },
    /// Each copy wanders about, turns and grows by itself.
    WiggleTransform,
}

impl Shape {
    pub fn new(id: Id, name: impl Into<String>, kind: ShapeKind) -> Shape {
        Shape {
            id,
            name: name.into(),
            visible: true,
            kind,
        }
    }

    /// The path of one of the properties of shape `id` in its layer.
    pub fn prop(id: Id, name: &str) -> Vec<String> {
        vec![props::SHAPES.to_owned(), id.0.to_string(), name.to_owned()]
    }

    /// The shapes in this one; none if it is not a group.
    pub fn items(&self) -> Option<&Vector<Shape>> {
        match &self.kind {
            ShapeKind::Group { items } => Some(items),
            _ => None,
        }
    }

    /// This shape and all in it, each before those it has.
    pub fn walk(&self) -> Vec<&Shape> {
        let mut out = Vec::new();
        let mut todo = vec![self];
        while let Some(s) = todo.pop() {
            out.push(s);
            if let Some(items) = s.items() {
                todo.extend(items.iter().rev());
            }
        }
        out
    }

    /// Groups within groups, counting this one.
    pub fn depth(&self) -> usize {
        let mut deepest = 0;
        let mut todo = vec![(self, 1)];
        while let Some((s, d)) = todo.pop() {
            deepest = deepest.max(d);
            todo.extend(s.items().into_iter().flatten().map(|s| (s, d + 1)));
        }
        deepest
    }
}

impl ShapeKind {
    /// The properties such a shape has, with the values of a new one.
    pub fn defaults(&self) -> Vec<(&'static str, Property)> {
        let n = |v: f64| Property::new(Value::Scalar(v));
        let size = |v: [f64; 2]| Property::new(Value::Vec2(v));
        let place = || Property::spatial(Value::Vec2([0.0; 2]));
        let painted = |paint: PaintKind| {
            let mut v = vec![(props::OPACITY, n(100.0))];
            if paint == PaintKind::Color {
                let red = Value::Color([0.85, 0.32, 0.27, 1.0]);
                v.push((props::COLOR, Property::new(red)));
            } else {
                v.push((props::GRADIENT, Property::new(Value::Gradient(ramp()))));
                v.push((props::START, place()));
                let end = Value::Vec2([100.0, 0.0]);
                v.push((props::END, Property::spatial(end)));
            }
            v
        };
        match self {
            ShapeKind::Group { .. } => vec![
                (props::ANCHOR, place()),
                (props::POSITION, place()),
                (props::SCALE, size([100.0; 2])),
                (props::ROTATION_Z, n(0.0)),
                (props::SKEW, n(0.0)),
                (props::SKEW_AXIS, n(0.0)),
                (props::OPACITY, n(100.0)),
            ],
            ShapeKind::Rectangle => vec![
                (props::SIZE, size([100.0; 2])),
                (props::POSITION, place()),
                (props::ROUNDNESS, n(0.0)),
            ],
            ShapeKind::Ellipse => vec![(props::SIZE, size([100.0; 2])), (props::POSITION, place())],
            ShapeKind::Polygon { star } => {
                let mut v = vec![
                    (props::POINTS, n(5.0)),
                    (props::POSITION, place()),
                    (props::ROTATION_Z, n(0.0)),
                    (props::OUTER_RADIUS, n(100.0)),
                    (props::OUTER_ROUNDNESS, n(0.0)),
                ];
                if *star {
                    v.push((props::INNER_RADIUS, n(50.0)));
                    v.push((props::INNER_ROUNDNESS, n(0.0)));
                }
                v
            }
            ShapeKind::Path => vec![(
                props::PATH,
                Property::new(Value::Path(BezierPath::default())),
            )],
            ShapeKind::Fill { paint, .. } => painted(*paint),
            ShapeKind::Stroke { paint, width, .. } => {
                let mut v = painted(*paint);
                v.extend([
                    (props::STROKE_WIDTH, n(4.0)),
                    (props::MITER_LIMIT, n(4.0)),
                    (props::DASH, n(0.0)),
                    (props::GAP, n(0.0)),
                    (props::DASH_OFFSET, n(0.0)),
                ]);
                if width.tapers() {
                    v.extend([
                        (props::TAPER_START, n(50.0)),
                        (props::TAPER_START_WIDTH, n(0.0)),
                        (props::TAPER_START_EASE, n(0.0)),
                        (props::TAPER_END, n(50.0)),
                        (props::TAPER_END_WIDTH, n(0.0)),
                        (props::TAPER_END_EASE, n(0.0)),
                    ]);
                }
                if width.waves() {
                    v.extend([
                        (props::WAVE_AMOUNT, n(50.0)),
                        (props::WAVE_LENGTH, n(50.0)),
                        (props::WAVE_PHASE, n(0.0)),
                    ]);
                }
                v
            }
            ShapeKind::Trim { .. } => vec![
                (props::TRIM_START, n(0.0)),
                (props::TRIM_END, n(100.0)),
                (props::TRIM_OFFSET, n(0.0)),
            ],
            ShapeKind::RoundCorners => vec![(props::RADIUS, n(10.0))],
            ShapeKind::Offset { .. } => {
                vec![(props::AMOUNT, n(10.0)), (props::MITER_LIMIT, n(4.0))]
            }
            ShapeKind::ZigZag { .. } => {
                vec![(props::WAVE_SIZE, n(10.0)), (props::RIDGES, n(5.0))]
            }
            ShapeKind::Pucker => vec![(props::PUCKER, n(20.0))],
            ShapeKind::Twist => vec![(props::ANGLE, n(45.0)), (props::CENTER, place())],
            ShapeKind::WigglePath { .. } => {
                let mut v = vec![(props::WAVE_SIZE, n(10.0)), (props::DETAIL, n(2.0))];
                v.extend(wander());
                v
            }
            ShapeKind::Merge { .. } => Vec::new(),
            ShapeKind::Repeat { .. } => vec![
                (props::COPIES, n(3.0)),
                (props::COPY_OFFSET, n(0.0)),
                (props::ANCHOR, place()),
                (
                    props::POSITION,
                    Property::spatial(Value::Vec2([100.0, 0.0])),
                ),
                (props::SCALE, size([100.0; 2])),
                (props::ROTATION_Z, n(0.0)),
                (props::START_OPACITY, n(100.0)),
                (props::END_OPACITY, n(100.0)),
            ],
            ShapeKind::WiggleTransform => {
                let mut v = vec![
                    (props::ANCHOR, place()),
                    (props::POSITION, Property::spatial(Value::Vec2([10.0; 2]))),
                    (props::SCALE, size([0.0; 2])),
                    (props::ROTATION_Z, n(0.0)),
                ];
                v.extend(wander());
                v
            }
        }
    }

    /// The properties of a new shape of this kind.
    pub fn props(&self) -> PropGroup {
        group(self.defaults())
    }

    /// Kinds that make a path, as opposed to those that paint or group.
    pub fn is_path(&self) -> bool {
        matches!(
            self,
            ShapeKind::Rectangle | ShapeKind::Ellipse | ShapeKind::Polygon { .. } | ShapeKind::Path
        )
    }

    /// One of each operation, as it is when it is new.
    pub fn operations() -> [ShapeKind; 10] {
        [
            ShapeKind::Trim { in_a_row: false },
            ShapeKind::Repeat { above: false },
            ShapeKind::Merge {
                mode: MergeMode::Add,
            },
            ShapeKind::Offset {
                join: LineJoin::Miter,
            },
            ShapeKind::RoundCorners,
            ShapeKind::ZigZag { smooth: false },
            ShapeKind::Pucker,
            ShapeKind::Twist,
            ShapeKind::WigglePath { smooth: true },
            ShapeKind::WiggleTransform,
        ]
    }

    /// Kinds that change what is above them.
    pub fn is_operation(&self) -> bool {
        !self.is_path()
            && !matches!(
                self,
                ShapeKind::Group { .. } | ShapeKind::Fill { .. } | ShapeKind::Stroke { .. }
            )
    }
}

/// How fast something wanders about, and which of the ways it could.
fn wander() -> [(&'static str, Property); 5] {
    let n = |v: f64| Property::new(Value::Scalar(v));
    [
        (props::WIGGLES, n(2.0)),
        (props::CORRELATION, n(50.0)),
        (props::TIME_PHASE, n(0.0)),
        (props::SPACE_PHASE, n(0.0)),
        (props::SEED, n(0.0)),
    ]
}

fn group(all: impl IntoIterator<Item = (&'static str, Property)>) -> PropGroup {
    let mut g = PropGroup::default();
    for (name, p) in all {
        g.insert(&[name.to_owned()], p);
    }
    g
}

/// The gradient of a new paint, from white to black.
fn ramp() -> Gradient {
    let stop = |at: f64, v: f64| GradientStop {
        at,
        color: [v, v, v, 1.0],
    };
    Gradient {
        stops: vec![stop(0.0, 1.0), stop(1.0, 0.0)],
    }
}

/// The shape `id` in a list of shapes, wherever it is.
pub fn find(items: &Vector<Shape>, id: Id) -> Option<&Shape> {
    items.iter().find_map(|s| {
        if s.id == id {
            return Some(s);
        }
        s.items().and_then(|inner| find(inner, id))
    })
}

/// Do something with the list that the shape `id` is in, and its place there.
pub(crate) fn edit_list<R>(
    items: &mut Vector<Shape>,
    id: Id,
    f: &mut dyn FnMut(&mut Vector<Shape>, usize) -> R,
) -> Option<R> {
    if let Some(i) = items.iter().position(|s| s.id == id) {
        return Some(f(items, i));
    }
    for i in 0..items.len() {
        // Only the group it is in is written to: the others stay shared with the history.
        if items[i].walk().iter().any(|s| s.id == id)
            && let Some(ShapeKind::Group { items }) = items.get_mut(i).map(|s| &mut s.kind)
        {
            return edit_list(items, id, f);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree() -> Vector<Shape> {
        let s = |id: u64, kind| Shape::new(Id(id), "s", kind);
        let inner = ShapeKind::Group {
            items: [s(3, ShapeKind::Ellipse), s(4, ShapeKind::Path)]
                .into_iter()
                .collect(),
        };
        let outer = ShapeKind::Group {
            items: [s(2, inner), s(5, ShapeKind::Rectangle)]
                .into_iter()
                .collect(),
        };
        [s(1, outer), s(6, ShapeKind::Rectangle)]
            .into_iter()
            .collect()
    }

    #[test]
    fn shapes_are_found_in_groups() {
        let t = tree();
        let ids: Vec<u64> = t[0].walk().iter().map(|s| s.id.0).collect();
        assert_eq!(ids, [1, 2, 3, 4, 5], "top first, a group before its shapes");
        assert_eq!(t[0].depth(), 3);
        assert_eq!(
            find(&t, Id(4)).map(|s| s.kind.clone()),
            Some(ShapeKind::Path)
        );
        assert!(find(&t, Id(9)).is_none());
        let mut t = t;
        let gone = edit_list(&mut t, Id(4), &mut |list, i| list.remove(i));
        assert_eq!(gone.map(|s| s.id), Some(Id(4)));
        assert!(find(&t, Id(4)).is_none() && find(&t, Id(3)).is_some());
        assert!(edit_list(&mut t, Id(9), &mut |_, _| ()).is_none());
    }

    #[test]
    fn every_kind_has_its_own_properties() {
        for kind in [
            ShapeKind::Rectangle,
            ShapeKind::Polygon { star: true },
            ShapeKind::Fill {
                paint: PaintKind::Radial,
                rule: FillRule::EvenOdd,
            },
        ] {
            let n = kind.defaults().len();
            assert_eq!(kind.props().walk().len(), n, "{kind:?}: a name twice");
            assert!(!kind.is_operation());
        }
        for kind in ShapeKind::operations() {
            let n = kind.defaults().len();
            assert_eq!(kind.props().walk().len(), n, "{kind:?}: a name twice");
            assert!(kind.is_operation() && !kind.is_path());
        }
    }

    mod commands {
        use super::*;
        use crate::layer::{Layer, LayerKind};
        use crate::property::PropNode;
        use crate::{CmdError, Command, Keyframe, LayerRef, Project, Time};

        fn setup(kind: LayerKind) -> (Project, LayerRef) {
            let mut p = Project::new();
            let mut rng = crate::testgen::Rng::new(1);
            // Any composition will do.
            while p.comps().next().is_none() {
                let _ = crate::testgen::command(&p, &mut rng).apply(&mut p);
            }
            let comp = p.comps().next().expect("comp").0;
            let layer = p.peek_id();
            let l = Layer::new("l", kind, Time::ZERO, Time(1000));
            let add = Command::AddLayer {
                comp,
                id: layer,
                index: 0,
                layer: Box::new(l),
            };
            add.apply(&mut p).expect("layer");
            (p, LayerRef { comp, layer })
        }

        fn layer(p: &Project, at: LayerRef) -> &Layer {
            &p.comp(at.comp).expect("comp").layers[&at.layer]
        }

        #[test]
        fn a_layer_that_comes_with_shapes_keeps_their_ids() {
            let (mut p, at) = setup(LayerKind::Null);
            let first = p.peek_id().0;
            let items = [Shape::new(Id(first + 5), "s", ShapeKind::Ellipse)];
            let group = ShapeKind::Group {
                items: items.into_iter().collect(),
            };
            let mut l = Layer::new("l", LayerKind::Shape, Time::ZERO, Time(1000));
            l.shapes.push_back(Shape::new(Id(first + 1), "g", group));
            l.masks.push_back(Mask::new(Id(first + 2), "m"));
            let add = Command::AddLayer {
                comp: at.comp,
                id: Id(first),
                index: 0,
                layer: Box::new(l),
            };
            add.apply(&mut p).expect("layer");
            assert_eq!(p.peek_id(), Id(first + 6), "the next one is free");
        }

        #[test]
        fn a_mask_takes_its_keyframes_along_and_away() {
            let (mut p, at) = setup(LayerKind::Null);
            let ids = [0, 1].map(|_| {
                let mask = p.peek_id();
                let add = Command::AddMask {
                    at,
                    index: 0,
                    mask: Mask::new(mask, "m"),
                    props: Mask::props(BezierPath::default()),
                };
                add.apply(&mut p).expect("mask");
                mask
            });
            let feather = Mask::prop(ids[0], props::FEATHER);
            let key = Keyframe::linear(Time(5), Value::Vec2([3.0, 4.0]), 2);
            let set = Command::SetKey {
                at,
                path: feather.clone(),
                key,
            };
            set.apply(&mut p).expect("key");
            let up = Command::MoveMask {
                at,
                mask: ids[0],
                index: 0,
            };
            up.apply(&mut p).expect("moves");
            assert_eq!(layer(&p, at).masks[0].id, ids[0]);
            let animated = |p: &Project| layer(p, at).props.get(&feather).map(|p| p.keys.len());
            assert_eq!(animated(&p), Some(1));
            // The same id twice, and one that is not there.
            for bad in [
                Command::AddMask {
                    at,
                    index: 0,
                    mask: Mask::new(ids[0], "again"),
                    props: PropGroup::default(),
                },
                Command::RemoveMask { at, mask: Id(999) },
                Command::MoveMask {
                    at,
                    mask: ids[0],
                    index: 2,
                },
                Command::InsertProperty {
                    at,
                    path: Mask::prop(ids[0], "nonsense"),
                    prop: Property::new(Value::Scalar(0.0)),
                },
            ] {
                let before = p.clone();
                assert!(bad.apply(&mut p).is_err(), "{bad:?}");
                assert_eq!(p, before);
            }
            for mask in ids {
                Command::RemoveMask { at, mask }
                    .apply(&mut p)
                    .expect("gone");
            }
            assert_eq!(animated(&p), None);
            assert!(!layer(&p, at).props.0.contains_key(props::MASKS));
        }

        #[test]
        fn shapes_move_between_groups_with_what_is_theirs() {
            let (mut p, at) = setup(LayerKind::Shape);
            let first = p.peek_id().0;
            let ids: Vec<Id> = (first..first + 4).map(Id).collect();
            let empty = || ShapeKind::Group {
                items: Vector::new(),
            };
            let add = |parent: Option<Id>, id: Id, kind: ShapeKind| {
                let mut own = PropGroup::default();
                own.0
                    .insert(id.0.to_string(), PropNode::Group(kind.props()));
                Command::AddShape {
                    at,
                    parent,
                    index: 0,
                    shape: Shape::new(id, "s", kind),
                    props: own,
                }
            };
            let fill = ShapeKind::Fill {
                paint: PaintKind::Color,
                rule: FillRule::NonZero,
            };
            for c in [
                add(None, ids[0], empty()),
                add(Some(ids[0]), ids[1], empty()),
                add(Some(ids[1]), ids[2], ShapeKind::Ellipse),
                add(Some(ids[1]), ids[3], fill),
            ] {
                c.apply(&mut p).expect("adds");
            }
            let to = |shape: Id, parent: Option<Id>| Command::MoveShape {
                at,
                shape,
                parent,
                index: 0,
            };
            // A group cannot go into itself, nor anything into what is no group.
            for bad in [
                to(ids[0], Some(ids[1])),
                to(ids[0], Some(ids[0])),
                to(ids[3], Some(ids[2])),
            ] {
                let before = p.clone();
                assert!(matches!(bad.apply(&mut p), Err(CmdError::Invalid(_))));
                assert_eq!(p, before);
            }
            to(ids[2], None).apply(&mut p).expect("out");
            assert_eq!(layer(&p, at).shapes[0].id, ids[2]);
            assert!(
                layer(&p, at)
                    .props
                    .get(&Shape::prop(ids[2], props::SIZE))
                    .is_some()
            );
            // A fill becomes a gradient: opacity stays, the colour goes.
            let gradient = Shape::new(
                ids[3],
                "g",
                ShapeKind::Fill {
                    paint: PaintKind::Linear,
                    rule: FillRule::NonZero,
                },
            );
            let set = Command::SetShape {
                at,
                shape: gradient,
            };
            set.apply(&mut p).expect("sets");
            let has =
                |p: &Project, n: &str| layer(p, at).props.get(&Shape::prop(ids[3], n)).is_some();
            assert!(has(&p, props::GRADIENT) && has(&p, props::OPACITY) && !has(&p, props::COLOR));
            // A group goes with all that is in it.
            let gone = Command::RemoveShape { at, shape: ids[0] };
            gone.apply(&mut p).expect("removes");
            assert_eq!(layer(&p, at).shapes.len(), 1);
            assert!(!has(&p, props::GRADIENT));
            // Only shape layers have shapes.
            let (mut p, at) = setup(LayerKind::Null);
            let id = p.peek_id();
            let bad = Command::AddShape {
                at,
                parent: None,
                index: 0,
                shape: Shape::new(id, "s", ShapeKind::Path),
                props: PropGroup::default(),
            };
            assert!(bad.apply(&mut p).is_err());
        }
    }
}
