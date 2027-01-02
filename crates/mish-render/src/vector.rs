// SPDX-License-Identifier: GPL-3.0-only
//! Shapes and masks in the render graph: their properties at one moment, and on which grid
//! of pixels they are drawn.
//!
//! A layer that stands still while the shutter is open has its shapes and masks drawn right
//! on the pixels of the frame, so their edges are exact at any size and angle. With motion
//! blur one drawing is looked up by every sample; it is as fine as the layer is large.

use crate::plan::{Key, text_style, text_value};
use mish_anim::eval::value_at;
use mish_color::Conversion;
use mish_core::drawing::{LineJoin, Mask, MaskMode, PaintKind, Shape, ShapeKind};
use mish_core::layer::props;
use mish_core::value::{BezierPath, Gradient, Value};
use mish_core::{Id, Layer, LayerKind, Property, Time};
use mish_vector::geometry::{self, Line, Polygon};
use mish_vector::kurbo::{Affine, BezPath, PathEl, Rect, Shape as _};
use mish_vector::ops::{Repeater, Shake, Trim, Wander, Wiggle, ZigZag};
use mish_vector::scene::{self, GroupTransform, Node, Operation, Paint};
use mish_vector::{End, Taper, Wave};
use std::collections::HashMap;
use std::sync::Arc;

/// The widest soft edge drawn at full resolution, in pixels. What is softer has no detail
/// that would need it, and is drawn on a coarser grid.
const SOFTEST: f64 = 48.0;

/// No drawing is larger than this on a side.
const MAX_SIDE: f64 = 8192.0;

/// Properties of a mask or a shape at one moment. One that is missing has its default.
struct Values<'a> {
    layer: &'a Layer,
    group: &'static str,
    id: Id,
    defaults: Vec<(&'static str, Property)>,
    tau: Time,
}

impl Values<'_> {
    fn get(&self, name: &str) -> Option<Value> {
        let path = [
            self.group.to_owned(),
            self.id.0.to_string(),
            name.to_owned(),
        ];
        if let Some(p) = self.layer.props.get(&path) {
            return Some(value_at(p, self.tau));
        }
        let own = self.defaults.iter().find(|(n, _)| *n == name);
        own.map(|(_, p)| p.value.clone())
    }

    fn numbers(&self, name: &str) -> [f64; 2] {
        let c = self.get(name).map_or_else(Vec::new, |v| v.components());
        [0, 1].map(|i| c.get(i).copied().unwrap_or(0.0))
    }

    fn number(&self, name: &str) -> f64 {
        self.numbers(name)[0]
    }

    fn path(&self) -> BezierPath {
        match self.get(props::PATH) {
            Some(Value::Path(p)) => p,
            _ => BezierPath::default(),
        }
    }
}

/// The shapes of a layer with the values they have at layer time `tau`.
pub fn shape_nodes(layer: &Layer, tau: Time) -> Vec<Node> {
    layer
        .shapes
        .iter()
        .filter_map(|s| node(layer, s, tau))
        .collect()
}

fn shape_values<'a>(layer: &'a Layer, s: &Shape, tau: Time) -> Values<'a> {
    Values {
        layer,
        group: props::SHAPES,
        id: s.id,
        defaults: s.kind.defaults(),
        tau,
    }
}

fn group_transform(v: &Values<'_>) -> Affine {
    GroupTransform {
        anchor: v.numbers(props::ANCHOR),
        position: v.numbers(props::POSITION),
        scale: v.numbers(props::SCALE),
        rotation: v.number(props::ROTATION_Z),
        skew: v.number(props::SKEW),
        skew_axis: v.number(props::SKEW_AXIS),
    }
    .affine()
}

/// The map from the list that a shape is in to the space of its layer: the transforms of the
/// groups around it at layer time `tau`.
pub fn shape_space(layer: &Layer, shape: Id, tau: Time) -> Option<Affine> {
    let mut lists = vec![(&layer.shapes, Affine::IDENTITY)];
    while let Some((list, space)) = lists.pop() {
        for s in list {
            if s.id == shape {
                return Some(space);
            }
            if let Some(items) = s.items() {
                let own = group_transform(&shape_values(layer, s, tau));
                lists.push((items, space * own));
            }
        }
    }
    None
}

/// The map from what is in a group of shapes to the space of the layer.
pub fn group_space(layer: &Layer, group: Id, tau: Time) -> Option<Affine> {
    let s = mish_core::drawing::find(&layer.shapes, group)?;
    let own = group_transform(&shape_values(layer, s, tau));
    shape_space(layer, group, tau).map(|space| space * own)
}

/// The paths of a shape and of all in it, in the space of the layer. None if it has none or
/// is hidden.
pub fn shape_outline(layer: &Layer, shape: Id, tau: Time) -> Option<BezPath> {
    let s = mish_core::drawing::find(&layer.shapes, shape)?;
    let paths = scene::paths(&[node(layer, s, tau)?]);
    let space = shape_space(layer, shape, tau)?;
    (!paths.elements().is_empty()).then(|| space * paths)
}

/// The path that a figure makes at layer time `tau`, in the list it is in; also of one that
/// is hidden. None for what makes no path.
pub fn shape_path(layer: &Layer, shape: Id, tau: Time) -> Option<BezierPath> {
    let s = mish_core::drawing::find(&layer.shapes, shape).filter(|s| s.kind.is_path())?;
    let shown = Shape {
        visible: true,
        ..s.clone()
    };
    match node(layer, &shown, tau)? {
        Node::Path(p) => geometry::to_beziers(&p).into_iter().next(),
        _ => None,
    }
}

/// The box around all that a shape layer draws, in its own space.
pub fn shape_bounds(layer: &Layer, tau: Time) -> Option<Rect> {
    let drawn = scene::drawn(&shape_nodes(layer, tau), 1.0);
    let boxes = drawn.iter().map(|d| d.outline.bounding_box());
    boxes.filter(|b| b.is_finite()).reduce(|a, b| a.union(b))
}

fn node(layer: &Layer, s: &Shape, tau: Time) -> Option<Node> {
    if !s.visible {
        return None;
    }
    let v = shape_values(layer, s, tau);
    let opacity = v.number(props::OPACITY) / 100.0;
    let paint = |kind: PaintKind| {
        if kind == PaintKind::Color {
            return match v.get(props::COLOR) {
                Some(Value::Color(c)) => Paint::Color(c),
                _ => Paint::Color([0.0; 4]),
            };
        }
        let gradient = match v.get(props::GRADIENT) {
            Some(Value::Gradient(g)) => g,
            _ => Gradient::default(),
        };
        let (a, b) = (v.numbers(props::START), v.numbers(props::END));
        if kind == PaintKind::Linear {
            return Paint::Linear {
                gradient,
                from: a,
                to: b,
            };
        }
        Paint::Radial {
            gradient,
            center: a,
            edge: b,
        }
    };
    Some(match &s.kind {
        ShapeKind::Group { items } => Node::Group {
            items: items.iter().filter_map(|s| node(layer, s, tau)).collect(),
            transform: group_transform(&v),
            opacity,
        },
        ShapeKind::Rectangle => Node::Path(geometry::rectangle(
            v.numbers(props::SIZE),
            v.numbers(props::POSITION),
            v.number(props::ROUNDNESS),
        )),
        ShapeKind::Ellipse => Node::Path(geometry::ellipse(
            v.numbers(props::SIZE),
            v.numbers(props::POSITION),
        )),
        ShapeKind::Polygon { star } => Node::Path(geometry::polygon(&Polygon {
            points: v.number(props::POINTS),
            center: v.numbers(props::POSITION),
            rotation: v.number(props::ROTATION_Z),
            outer: v.number(props::OUTER_RADIUS),
            outer_roundness: v.number(props::OUTER_ROUNDNESS),
            inner: star.then(|| {
                [
                    v.number(props::INNER_RADIUS),
                    v.number(props::INNER_ROUNDNESS),
                ]
            }),
        })),
        ShapeKind::Path => Node::Path(geometry::bezier(&v.path())),
        ShapeKind::Fill { paint: kind, rule } => Node::Fill {
            rule: *rule,
            paint: paint(*kind),
            opacity,
        },
        ShapeKind::Stroke {
            paint: kind,
            cap,
            join,
            width,
        } => Node::Stroke {
            line: Line {
                width: v.number(props::STROKE_WIDTH),
                cap: *cap,
                join: *join,
                miter_limit: v.number(props::MITER_LIMIT),
                dash: v.number(props::DASH),
                gap: v.number(props::GAP),
                offset: v.number(props::DASH_OFFSET),
                taper: width.tapers().then(|| {
                    let end = |length: &str, width: &str, ease: &str| {
                        let [length, width, ease] = [length, width, ease]
                            .map(|name| (v.number(name) / 100.0).clamp(0.0, 1.0));
                        End {
                            length,
                            width,
                            ease,
                        }
                    };
                    Taper {
                        start: end(
                            props::TAPER_START,
                            props::TAPER_START_WIDTH,
                            props::TAPER_START_EASE,
                        ),
                        end: end(
                            props::TAPER_END,
                            props::TAPER_END_WIDTH,
                            props::TAPER_END_EASE,
                        ),
                    }
                }),
                wave: width.waves().then(|| Wave {
                    amount: v.number(props::WAVE_AMOUNT) / 100.0,
                    length: v.number(props::WAVE_LENGTH),
                    phase: v.number(props::WAVE_PHASE) / 360.0,
                }),
            },
            paint: paint(*kind),
            opacity,
        },
        kind => Node::Operation(operation(kind, &v)?),
    })
}

/// An operation with the numbers it has at this moment. None for what is none.
fn operation(kind: &ShapeKind, v: &Values<'_>) -> Option<Operation> {
    let n = |name: &str| v.number(name);
    let wander = || Wander {
        seed: n(props::SEED).round().max(0.0) as u64,
        time: v.tau.as_seconds_f64() * n(props::WIGGLES) + n(props::TIME_PHASE) / 360.0,
        space: n(props::SPACE_PHASE) / 360.0,
        correlation: n(props::CORRELATION) / 100.0,
    };
    Some(match kind {
        ShapeKind::Trim { in_a_row } => Operation::Trim(Trim {
            start: n(props::TRIM_START) / 100.0,
            end: n(props::TRIM_END) / 100.0,
            offset: n(props::TRIM_OFFSET) / 360.0,
            in_a_row: *in_a_row,
        }),
        ShapeKind::RoundCorners => Operation::RoundCorners {
            radius: n(props::RADIUS),
        },
        ShapeKind::Offset { join } => Operation::Offset {
            amount: n(props::AMOUNT),
            join: *join,
            miter_limit: n(props::MITER_LIMIT),
        },
        ShapeKind::ZigZag { smooth } => Operation::ZigZag(ZigZag {
            size: n(props::WAVE_SIZE),
            ridges: n(props::RIDGES),
            smooth: *smooth,
        }),
        ShapeKind::Pucker => Operation::Pucker {
            percent: n(props::PUCKER),
        },
        ShapeKind::Twist => Operation::Twist {
            degrees: n(props::ANGLE),
            center: v.numbers(props::CENTER),
        },
        ShapeKind::WigglePath { smooth } => Operation::Wiggle(Wiggle {
            size: n(props::WAVE_SIZE),
            detail: n(props::DETAIL),
            smooth: *smooth,
            wander: wander(),
        }),
        ShapeKind::Merge { mode } => Operation::Merge(*mode),
        ShapeKind::Repeat { above } => Operation::Repeat(Repeater {
            copies: n(props::COPIES),
            offset: n(props::COPY_OFFSET),
            above: *above,
            anchor: v.numbers(props::ANCHOR),
            position: v.numbers(props::POSITION),
            scale: v.numbers(props::SCALE),
            rotation: n(props::ROTATION_Z),
            start_opacity: n(props::START_OPACITY) / 100.0,
            end_opacity: n(props::END_OPACITY) / 100.0,
        }),
        ShapeKind::WiggleTransform => Operation::Shake(Shake {
            anchor: v.numbers(props::ANCHOR),
            position: v.numbers(props::POSITION),
            scale: v.numbers(props::SCALE),
            rotation: n(props::ROTATION_Z),
            wander: wander(),
        }),
        ShapeKind::Group { .. }
        | ShapeKind::Rectangle
        | ShapeKind::Ellipse
        | ShapeKind::Polygon { .. }
        | ShapeKind::Path
        | ShapeKind::Fill { .. }
        | ShapeKind::Stroke { .. } => return None,
    })
}

/// A grid of pixels and the map from the layer onto it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grid {
    pub to_px: Affine,
    pub width: u32,
    pub height: u32,
}

impl Grid {
    /// Pixels `scale` to a unit of the layer in x and y, over `area` of it.
    fn over(area: Rect, scale: [f64; 2]) -> Option<Grid> {
        let size = [area.width(), area.height()];
        let fits = |i: usize| scale[i].min(MAX_SIDE / size[i].max(1e-9));
        let scale = [fits(0), fits(1)];
        let px = |i: usize| (size[i] * scale[i]).ceil();
        let good = |v: f64| v.is_finite() && v >= 1.0;
        (good(px(0)) && good(px(1))).then(|| Grid {
            to_px: Affine::scale_non_uniform(scale[0], scale[1])
                * Affine::translate((-area.x0, -area.y0)),
            width: px(0) as u32,
            height: px(1) as u32,
        })
    }

    fn key(&self, k: &mut Key) {
        k.f64s(&self.to_px.as_coeffs());
        k.u64(self.width.into());
        k.u64(self.height.into());
    }
}

/// Where a layer is while the shutter is open, and how much of it can be seen.
pub(crate) struct Place {
    /// From the layer to render pixels, for each sample.
    pub to_render: Vec<Affine>,
    /// Size of the render target.
    pub view: [f64; 2],
}

impl Place {
    /// The map onto the frame, if there is only one.
    fn still(&self) -> Option<Affine> {
        match self.to_render[..] {
            [m] => Some(m),
            _ => None,
        }
    }

    /// The part of the layer that is on screen at any moment.
    pub fn seen(&self) -> Option<Rect> {
        let view = Rect::new(0.0, 0.0, self.view[0], self.view[1]);
        let maps = self
            .to_render
            .iter()
            .filter(|m| m.determinant().abs() > 1e-12);
        maps.map(|m| m.inverse().transform_rect_bbox(view))
            .reduce(|a, b| a.union(b))
    }

    /// Pixels to a unit of the layer in x and y, at its largest. Steps of a quarter of an
    /// octave, so that a layer that grows does not have everything drawn anew each frame.
    pub fn scale(&self) -> [f64; 2] {
        let of = |i: usize| {
            let long = |m: &Affine| {
                let c = m.as_coeffs();
                c[2 * i].hypot(c[2 * i + 1])
            };
            let most = self.to_render.iter().map(long).fold(0.0, f64::max);
            let step = (most.max(1e-9).log2() * 4.0).ceil() / 4.0;
            step.exp2().clamp(1.0 / 64.0, 64.0)
        };
        [of(0), of(1)]
    }

    /// The pixels of the frame that `area` of the layer covers: left, top, right, bottom.
    fn pixels(&self, m: Affine, area: Rect) -> Option<[f64; 4]> {
        let b = m.transform_rect_bbox(area);
        let [w, h] = self.view;
        let p = [
            b.x0.floor().clamp(0.0, w),
            b.y0.floor().clamp(0.0, h),
            b.x1.ceil().clamp(0.0, w),
            b.y1.ceil().clamp(0.0, h),
        ];
        (p[0] < p[2] && p[1] < p[3]).then_some(p)
    }

    /// A grid for `area` of the layer, on the pixels of the frame if it can be. Then also
    /// the first of those pixels.
    fn grid(&self, area: Rect) -> Option<(Grid, Option<[f64; 2]>)> {
        let Some(m) = self.still() else {
            let seen = self.seen()?.intersect(area);
            return Some((Grid::over(seen, self.scale())?, None));
        };
        let [x0, y0, x1, y1] = self.pixels(m, area)?;
        let grid = Grid {
            to_px: Affine::translate((-x0, -y0)) * m,
            width: (x1 - x0) as u32,
            height: (y1 - y0) as u32,
        };
        Some((grid, Some([x0, y0])))
    }
}

/// The shapes of a layer, or its text, drawn into one picture.
#[derive(Clone, Debug, PartialEq)]
pub struct ShapePlan {
    pub key: u64,
    pub grid: Grid,
    /// They are letters: what they look like depends on the fonts there are.
    pub text: bool,
    /// The lowest first.
    pub items: Vec<Filled>,
}

/// An outline and what fills it.
#[derive(Clone, Debug, PartialEq)]
pub struct Filled {
    /// In the space of the layer.
    pub outline: Arc<BezPath>,
    pub even_odd: bool,
    pub fill: Fill,
    pub opacity: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Fill {
    /// Premultiplied, in working space.
    Color([f64; 4]),
    Gradient {
        radial: bool,
        /// Colours of the project; they are mixed as they are and converted then.
        stops: Gradient,
        /// Colours become linear on their way into the working space.
        linear: bool,
        /// From the grid to where the gradient begins at (0, 0) and ends at (1, 0).
        to_unit: Affine,
    },
    /// Letters with colours of their own; there is no outline for them.
    Pictures(Pictures),
    /// Letters that each have a colour and a place of their own, the lowest first.
    Letters(Vec<Letter>),
}

/// A letter, or the line along one.
#[derive(Clone, Debug, PartialEq)]
pub struct Letter {
    pub path: Arc<BezPath>,
    pub to_layer: Affine,
    /// Premultiplied, in working space.
    pub color: [f64; 4],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pictures {
    pub stamps: Vec<Stamp>,
    /// From sRGB, which they are in, into the working space.
    pub conversion: Option<Conversion>,
    /// Colours become linear, where there is no conversion.
    pub linear: bool,
}

/// A letter that is a picture, and its place in the layer.
#[derive(Clone, Debug, PartialEq)]
pub struct Stamp {
    pub picture: Arc<mish_text::Picture>,
    /// From the pixels of the picture.
    pub to_layer: Affine,
    pub opacity: f64,
}

/// A colour of the project, premultiplied and in working space.
fn working([r, g, b, a]: [f64; 4], linear: bool) -> [f64; 4] {
    let a = a.clamp(0.0, 1.0);
    let of = |v: f64| if linear { mish_color::srgb_to_linear(v) } else { v } * a;
    [of(r), of(g), of(b), a]
}

/// From render pixels onto a picture, for each sample; `first` is the pixel of the frame that
/// the picture begins at, if it is on them.
fn maps_onto(grid: &Grid, first: Option<[f64; 2]>, place: &Place) -> Vec<Affine> {
    match first {
        // Exactly pixel on pixel.
        Some([x, y]) => vec![Affine::translate((-x, -y))],
        None => {
            let each = place.to_render.iter();
            each.map(|m| grid.to_px * m.inverse()).collect()
        }
    }
}

/// A value of the letters of a text: those with none of their own have the one of the layer
/// and are the first, then come the parts that have some, in the order of `text_style`.
fn values_of(layer: &Layer, name: &str, tau: Time) -> Vec<Option<Value>> {
    let whole = text_value(layer, name, tau);
    let LayerKind::Text { letters, .. } = &layer.kind else {
        return vec![whole];
    };
    let own = letters.spans().iter().map(|s| s.own.get(name));
    let own = own
        .map(|v| v.or(whole.as_ref()).cloned())
        .collect::<Vec<_>>();
    std::iter::once(whole).chain(own).collect()
}

/// The corners of the lines along the letters of a text.
fn join_of(layer: &Layer, tau: Time) -> LineJoin {
    match text_value(layer, props::STROKE_JOIN, tau) {
        Some(Value::Enum(1)) => LineJoin::Round,
        Some(Value::Enum(2)) => LineJoin::Bevel,
        _ => LineJoin::Miter,
    }
}

/// The lines along the letters of a text, where there are any.
fn text_lines(layer: &Layer, tau: Time) -> Vec<Option<Line>> {
    let join = join_of(layer, tau);
    let widths = values_of(layer, props::STROKE_WIDTH, tau).into_iter();
    let line = |v| match v {
        Some(Value::Scalar(width)) if width > 0.0 => Some(Line {
            width,
            join,
            ..Line::default()
        }),
        _ => None,
    };
    widths.map(line).collect()
}

/// The animators of a text that are on, with their values at layer time `tau`.
fn animators_of(layer: &Layer, tau: Time) -> Vec<mish_text::Animator> {
    use mish_core::animator as model;
    let values = |id: Id, defaults: Vec<(&'static str, Property)>| Values {
        layer,
        group: props::ANIMATORS,
        id,
        defaults,
        tau,
    };
    let unit = |u: model::Unit| match u {
        model::Unit::Letters => mish_text::Unit::Letters,
        model::Unit::LettersWithoutSpaces => mish_text::Unit::LettersWithoutSpaces,
        model::Unit::Words => mish_text::Unit::Words,
        model::Unit::Lines => mish_text::Unit::Lines,
    };
    let selector = |s: &model::Selector| {
        let v = values(s.id, s.kind.defaults());
        let n = |name: &str| v.number(name);
        let part = |name: &str| v.number(name) / 100.0;
        let source = match s.kind {
            model::SelectorKind::Range {
                shape,
                counted,
                shuffled,
            } => {
                let place = |name: &str| if counted { n(name) } else { part(name) };
                mish_text::Source::Range(mish_text::SelectedRange {
                    start: place(props::START),
                    end: place(props::END),
                    offset: place(props::OFFSET),
                    counted,
                    shape: match shape {
                        model::RangeShape::Square => mish_text::Shape::Square,
                        model::RangeShape::RampUp => mish_text::Shape::RampUp,
                        model::RangeShape::RampDown => mish_text::Shape::RampDown,
                        model::RangeShape::Triangle => mish_text::Shape::Triangle,
                        model::RangeShape::Round => mish_text::Shape::Round,
                        model::RangeShape::Smooth => mish_text::Shape::Smooth,
                    },
                    smoothness: part(props::SMOOTHNESS),
                    ease: [part(props::EASE_HIGH), part(props::EASE_LOW)],
                    shuffled: shuffled.then(|| n(props::SEED).round().max(0.0) as u64),
                    amount: part(props::AMOUNT),
                })
            }
            model::SelectorKind::Wiggle { locked } => mish_text::Source::Wiggle {
                wander: Wander {
                    seed: n(props::SEED).round().max(0.0) as u64,
                    time: tau.as_seconds_f64() * n(props::WIGGLES) + n(props::TIME_PHASE) / 360.0,
                    space: n(props::SPACE_PHASE) / 360.0,
                    correlation: part(props::CORRELATION),
                },
                between: [part(props::MIN_AMOUNT), part(props::MAX_AMOUNT)],
                locked,
            },
        };
        mish_text::Selector {
            source,
            unit: unit(s.unit),
            join: match s.join {
                model::Join::Add => mish_text::Join::Add,
                model::Join::Subtract => mish_text::Join::Subtract,
                model::Join::Intersect => mish_text::Join::Intersect,
                model::Join::Min => mish_text::Join::Min,
                model::Join::Max => mish_text::Join::Max,
                model::Join::Difference => mish_text::Join::Difference,
            },
        }
    };
    let one = |a: &model::Animator| {
        let v = values(a.id, model::Animator::defaults());
        // A colour that it does not have is not the default one: there is none.
        let color = |name: &str| {
            let there = layer.props.get(&model::Animator::prop(a.id, name));
            match there.map(|p| value_at(p, tau)) {
                Some(Value::Color(c)) => Some(c),
                _ => None,
            }
        };
        mish_text::Animator {
            selectors: a
                .selectors
                .iter()
                .filter(|s| s.enabled)
                .map(selector)
                .collect(),
            around: unit(a.around),
            anchor: v.numbers(props::ANCHOR),
            position: v.numbers(props::POSITION),
            scale: v.numbers(props::SCALE).map(|s| s / 100.0),
            rotation: v.number(props::ROTATION_Z),
            skew: v.number(props::SKEW),
            skew_axis: v.number(props::SKEW_AXIS),
            opacity: v.number(props::OPACITY) / 100.0,
            fill: color(props::FILL_COLOR),
            stroke: color(props::STROKE_COLOR),
            stroke_width: v.number(props::STROKE_WIDTH),
            tracking: v.number(props::TRACKING),
        }
    };
    layer
        .animators
        .iter()
        .filter(|a| a.enabled)
        .map(one)
        .collect()
}

/// The letters of a text with its animators and on its path, none if it has neither.
fn moved(layer: &Layer, text: &str, tau: Time, scale: f64) -> Option<Vec<mish_text::Moved>> {
    let animators = animators_of(layer, tau);
    let track = track_of(layer, tau);
    let down = text_value(layer, props::WRITING, tau) == Some(Value::Enum(1));
    if animators.is_empty() && track.is_none() && !down {
        return None;
    }
    Some(moved_by(
        layer,
        text,
        tau,
        scale,
        &animators,
        track.as_ref(),
    ))
}

/// A letter of a text as a figure: what it is made of and painted with.
#[derive(Clone, Debug)]
pub struct LetterShape {
    /// Where it begins in the text.
    pub byte: usize,
    /// In the space of the layer.
    pub path: BezPath,
    pub fill: [f64; 4],
    pub stroke: [f64; 4],
    /// 0 without a line along it.
    pub width: f64,
}

/// The letters of a text one by one as they are at layer time `tau`, in the order of the text.
/// Those with colours of their own have no path and are not among them.
pub fn letter_shapes(layer: &Layer, text: &str, tau: Time) -> Vec<LetterShape> {
    let (animators, track) = (animators_of(layer, tau), track_of(layer, tau));
    let all = moved_by(layer, text, tau, 1.0, &animators, track.as_ref());
    let colors = |name: &str| -> Vec<[f64; 4]> {
        let each = values_of(layer, name, tau).into_iter().map(|v| match v {
            Some(Value::Color(c)) => c,
            _ => [0.0; 4],
        });
        each.collect()
    };
    let (fill, stroke) = (colors(props::FILL_COLOR), colors(props::STROKE_COLOR));
    let mut out: Vec<LetterShape> = Vec::new();
    for m in &all {
        let path = m.letter.as_ref().filter(|p| !p.elements().is_empty());
        let Some(path) = path.map(|p| m.to_layer * &**p) else {
            continue;
        };
        let paint = |own: [f64; 4]| [own[0], own[1], own[2], own[3].clamp(0.0, 1.0) * m.opacity];
        let of = |all: &[[f64; 4]]| all.get(m.part).copied().unwrap_or_default();
        match out.last_mut().filter(|l| l.byte == m.byte) {
            // A mark belongs to its letter.
            Some(l) => l.path.extend(path.iter()),
            None => out.push(LetterShape {
                byte: m.byte,
                path,
                fill: paint(m.fill.of(of(&fill))),
                stroke: paint(m.stroke.of(of(&stroke))),
                width: m.width * m.to_layer.determinant().abs().sqrt(),
            }),
        }
    }
    out.sort_by_key(|l| l.byte);
    out
}

fn moved_by(
    layer: &Layer,
    text: &str,
    tau: Time,
    scale: f64,
    animators: &[mish_text::Animator],
    track: Option<&mish_text::Track>,
) -> Vec<mish_text::Moved> {
    let join = join_of(layer, tau);
    let widths = values_of(layer, props::STROKE_WIDTH, tau).into_iter();
    let lines = widths.map(|v| Line {
        width: match v {
            Some(Value::Scalar(w)) => w.max(0.0),
            _ => 0.0,
        },
        join,
        ..Line::default()
    });
    let lines: Vec<Line> = lines.collect();
    let style = text_style(layer, tau);
    mish_text::animated(text, &style, &lines, scale, animators, track)
}

/// The paths of the masks of a layer at layer time `tau`, open ones and those that cut nothing too:
/// that of `one`, if it is there, or all.
pub(crate) fn mask_paths(layer: &Layer, tau: Time, one: Option<Id>) -> Vec<BezPath> {
    let all = layer
        .masks
        .iter()
        .filter(|m| one.is_none_or(|id| m.id == id));
    let path = |m: &Mask| {
        let v = Values {
            layer,
            group: props::MASKS,
            id: m.id,
            defaults: Mask::defaults().into(),
            tau,
        };
        geometry::bezier(&v.path())
    };
    all.map(path).collect()
}

/// The path that a text goes along at layer time `tau`, if it has one.
fn track_of(layer: &Layer, tau: Time) -> Option<mish_text::Track> {
    let on = layer.text_path?;
    let path = mask_paths(layer, tau, Some(on.mask)).pop()?;
    let margin = |name: &str| match text_value(layer, name, tau) {
        Some(Value::Scalar(v)) => v,
        _ => 0.0,
    };
    Some(mish_text::Track {
        path: match on.reversed {
            true => path.reverse_subpaths(),
            false => path,
        },
        margins: [margin(props::FIRST_MARGIN), margin(props::LAST_MARGIN)],
        upright: on.upright,
        spread: on.spread,
    })
}

/// The way from a text as it is `laid` out, on level lines, to its places in the layer at layer
/// time `tau`: along its path, or down. None if it is where it is laid out.
pub fn rails_of(layer: &Layer, laid: &mish_text::Laid, tau: Time) -> Option<mish_text::Rails> {
    let style = text_style(layer, tau);
    let on = track_of(layer, tau).and_then(|t| mish_text::Rails::new(&t, laid, style.justify));
    on.or_else(|| mish_text::Rails::down(&style))
}

/// The box around the letters of a text where they are, without its animators and the lines along
/// them: left, top, right and bottom.
pub fn still_bounds(layer: &Layer, text: &str, tau: Time) -> Option<[f64; 4]> {
    let style = text_style(layer, tau);
    let track = track_of(layer, tau);
    if track.is_none() && !style.vertical {
        return mish_text::bounds(text, &style);
    }
    let bare = Line {
        width: 0.0,
        ..Line::default()
    };
    let lines = vec![bare; style.parts.len() + 1];
    let all = mish_text::animated(text, &style, &lines, 1.0, &[], track.as_ref());
    let b = all.iter().filter_map(box_of).reduce(|a, b| a.union(b))?;
    Some([b.x0, b.y0, b.x1, b.y1])
}

/// The box around a letter and the line along it.
fn box_of(m: &mish_text::Moved) -> Option<Rect> {
    let paths = m.letter.iter().chain(&m.line);
    let paths = paths
        .filter(|p| !p.elements().is_empty())
        .map(|p| p.bounding_box());
    let all = paths.chain(m.colored.iter().map(|c| c.bounds));
    let all = all.map(|b| m.to_layer.transform_rect_bbox(b));
    all.filter(|b| b.is_finite()).reduce(|a, b| a.union(b))
}

/// The box around all that a text draws, in the space of its layer.
pub fn text_bounds(layer: &Layer, text: &str, tau: Time) -> Option<Rect> {
    if let Some(all) = moved(layer, text, tau, 1.0) {
        return all.iter().filter_map(box_of).reduce(|a, b| a.union(b));
    }
    let lines = text_lines(layer, tau);
    let all = mish_text::outlines(text, &text_style(layer, tau), &lines, 1.0);
    let lines = all.iter().filter_map(|o| Some(o.line.as_ref()?.bounds));
    let boxes = all.iter().filter_map(|o| o.bounds()).chain(lines);
    boxes.reduce(|a, b| a.union(b))
}

/// Plan letters that were moved and painted one by one. `fill` and `stroke` are the colours that
/// each part of the text has without its animators, and lines are `above` the letters or below.
fn plan_moved(
    all: &[mish_text::Moved],
    [fill, stroke]: [&[[f64; 4]]; 2],
    above: bool,
    place: &Place,
    linear: bool,
    conversion: Option<Conversion>,
) -> Option<(ShapePlan, Vec<Affine>)> {
    let [sx, sy] = place.scale();
    let bounds = all.iter().filter(|m| m.opacity > 0.0).filter_map(box_of);
    let bounds = bounds.reduce(|a, b| a.union(b))?;
    let (grid, first) = place.grid(bounds.inflate(1.0 / sx, 1.0 / sy))?;
    let mut k = Key::new();
    k.str("letters");
    grid.key(&mut k);
    k.u64(u64::from(above));
    let one = |path: &Option<Arc<BezPath>>, m: &mish_text::Moved, color: [f64; 4]| {
        let [r, g, b, a] = color;
        let color = working([r, g, b, a.clamp(0.0, 1.0) * m.opacity], linear);
        let path = path.as_ref().filter(|p| !p.elements().is_empty())?;
        (color[3] > 0.0).then(|| Letter {
            path: path.clone(),
            to_layer: m.to_layer,
            color,
        })
    };
    let color = |of: &[[f64; 4]], m: &mish_text::Moved| of.get(m.part).copied().unwrap_or_default();
    let lines = all
        .iter()
        .filter_map(|m| one(&m.line, m, m.stroke.of(color(stroke, m))));
    let lines: Vec<Letter> = lines.collect();
    let letters = all
        .iter()
        .filter_map(|m| one(&m.letter, m, m.fill.of(color(fill, m))));
    let letters: Vec<Letter> = letters.collect();
    let mut stamps = Vec::new();
    for m in all {
        let Some(c) = &m.colored else { continue };
        let [r, g, b, a] = m.fill.of(color(fill, m));
        let opacity = a.clamp(0.0, 1.0) * m.opacity;
        let grown = m.to_layer.as_coeffs();
        let grown = grown[0].hypot(grown[1]).max(grown[2].hypot(grown[3]));
        let px = (c.em[0] * sx).max(c.em[1] * sy) * grown;
        if opacity <= 0.0 {
            continue;
        }
        let Some(picture) = c.picture(px, [r, g, b, 1.0]) else {
            continue;
        };
        k.f64s(&[r, g, b]);
        stamps.push(Stamp {
            to_layer: m.to_layer * c.place(&picture),
            picture,
            opacity,
        });
    }
    // The same letter has the same outline while the text is the same, but not the next time
    // the program runs: what it looks like goes into the key once for each.
    let mut known: HashMap<*const BezPath, u64> = HashMap::new();
    let ordered = if above {
        [letters, lines]
    } else {
        [lines, letters]
    };
    let mut items = Vec::new();
    for some in ordered.into_iter().filter(|some| !some.is_empty()) {
        for l in &some {
            let next = known.len() as u64;
            let n = *known.entry(Arc::as_ptr(&l.path)).or_insert(next);
            if n == next {
                path_key(&l.path, &mut k);
            }
            k.u64(n);
            k.f64s(&l.to_layer.as_coeffs());
            k.f64s(&l.color);
        }
        k.str("next");
        items.push(Fill::Letters(some));
    }
    if !stamps.is_empty() {
        for s in &stamps {
            k.f64s(&s.to_layer.as_coeffs());
            k.f64s(&[s.opacity]);
            // Which picture it is: its size and what is in it.
            k.u64(u64::from(s.picture.width) << 32 | u64::from(s.picture.height));
            k.bytes(&s.picture.rgba);
        }
        k.str(&format!("{conversion:?}"));
        items.push(Fill::Pictures(Pictures {
            stamps,
            conversion,
            linear,
        }));
    }
    let items = items.into_iter().map(|fill| Filled {
        outline: Arc::default(),
        even_odd: false,
        fill,
        opacity: 1.0,
    });
    let maps = maps_onto(&grid, first, place);
    let plan = ShapePlan {
        key: k.finish(),
        grid,
        text: true,
        items: items.collect(),
    };
    Some((plan, maps))
}

/// Plan the letters of a text and the line along them, like shapes. None if there is nothing
/// to see. No letter covers the line of another: all lines are below all letters, or above.
pub(crate) fn plan_text(
    layer: &Layer,
    text: &str,
    tau: Time,
    place: &Place,
    linear: bool,
    conversion: Option<Conversion>,
) -> Option<(ShapePlan, Vec<Affine>)> {
    let own = |name: &str| {
        let each = values_of(layer, name, tau).into_iter().map(|v| match v {
            Some(Value::Color(c)) => c,
            _ => [0.0; 4],
        });
        each.collect::<Vec<_>>()
    };
    let colors =
        |own: &[[f64; 4]]| -> Vec<[f64; 4]> { own.iter().map(|c| working(*c, linear)).collect() };
    let written = own(props::FILL_COLOR);
    let [sx, sy] = place.scale();
    if let Some(all) = moved(layer, text, tau, sx.max(sy)) {
        let colors = [&written[..], &own(props::STROKE_COLOR)[..]];
        let above = text_value(layer, props::STROKE_ORDER, tau) == Some(Value::Enum(1));
        return plan_moved(&all, colors, above, place, linear, conversion);
    }
    let (fill, stroke) = (colors(&written), colors(&own(props::STROKE_COLOR)));
    let mut lines = text_lines(layer, tau);
    for (line, c) in lines.iter_mut().zip(&stroke) {
        // One that cannot be seen is not worked out.
        if c[3] <= 0.0 {
            *line = None;
        }
    }
    let style = text_style(layer, tau);
    let all = mish_text::outlines(text, &style, &lines, sx.max(sy));
    let drawn = all.iter().zip(&stroke);
    let mut parts: Vec<_> = drawn.map(|(o, c)| (o.line.as_ref(), *c)).collect();
    let letters = all.iter().zip(&fill).map(|(o, c)| (o.letters.as_ref(), *c));
    if text_value(layer, props::STROKE_ORDER, tau) == Some(Value::Enum(1)) {
        parts.splice(0..0, letters);
    } else {
        parts.extend(letters);
    }
    let seen = |(o, c): (Option<_>, [f64; 4])| Some((o.filter(|_| c[3] > 0.0)?, c));
    let parts: Vec<(&mish_text::Outline, _)> = parts.into_iter().filter_map(seen).collect();
    // Letters with their own colours are as clear as the fill of the others.
    let colored = all.iter().zip(&written);
    let colored = colored.filter(|(o, c)| !o.colored.is_empty() && c[3] > 0.0);
    let colored: Vec<_> = colored.collect();
    let boxes = parts.iter().map(|(o, _)| o.bounds);
    let boxes = boxes.chain(
        colored
            .iter()
            .flat_map(|(o, _)| &o.colored)
            .map(|c| c.bounds),
    );
    let bounds = boxes.reduce(|a, b| a.union(b))?;
    // Room for the edge of the outermost pixels.
    let (grid, first) = place.grid(bounds.inflate(1.0 / sx, 1.0 / sy))?;
    let mut k = Key::new();
    k.str("text");
    grid.key(&mut k);
    k.str(text);
    let (font, numbers) = style.key();
    k.str(&font);
    k.f64s(&numbers);
    for (i, l) in lines.iter().enumerate() {
        if let Some(l) = l {
            k.u64(i as u64);
            // How smooth its curves are goes by the scale.
            k.f64s(&[l.width, sx.max(sy)]);
            k.u64(l.join as u64);
        }
    }
    let items = parts.into_iter().map(|(o, c)| {
        k.f64s(&c);
        Filled {
            outline: o.path.clone(),
            even_odd: false,
            fill: Fill::Color(c),
            opacity: 1.0,
        }
    });
    let mut items: Vec<Filled> = items.collect();
    for (o, color) in colored {
        let opaque = [color[0], color[1], color[2], 1.0];
        k.str("pictures");
        // Some have parts in the colour of the text.
        k.f64s(color);
        if let Some(c) = &conversion {
            k.str(&format!("{c:?}"));
        }
        let stamps = o.colored.iter().filter_map(|c| {
            let px = (c.em[0] * sx).max(c.em[1] * sy);
            let picture = c.picture(px, opaque)?;
            Some(Stamp {
                to_layer: c.place(&picture),
                picture,
                opacity: 1.0,
            })
        });
        items.push(Filled {
            outline: Arc::default(),
            even_odd: false,
            fill: Fill::Pictures(Pictures {
                stamps: stamps.collect(),
                conversion: conversion.clone(),
                linear,
            }),
            opacity: color[3].clamp(0.0, 1.0),
        });
    }
    let maps = maps_onto(&grid, first, place);
    let plan = ShapePlan {
        key: k.finish(),
        grid,
        text: true,
        items,
    };
    Some((plan, maps))
}

/// What a text or a shape layer draws, as outlines with their paint, the lowest first, and
/// whether that is all: letters that are pictures have no outlines. For other programs, in the
/// colours of the project.
pub fn drawn(layer: &Layer, tau: Time) -> (Vec<scene::Drawn>, bool) {
    /// So much larger than life do curves stay smooth.
    const SCALE: f64 = 4.0;
    let layer = &*mish_anim::text::shown(layer, tau);
    let LayerKind::Text { text, .. } = &layer.kind else {
        return (scene::drawn(&shape_nodes(layer, tau), SCALE), true);
    };
    let colors = |name: &str| -> Vec<[f64; 4]> {
        let each = values_of(layer, name, tau).into_iter().map(|v| match v {
            Some(Value::Color(c)) => c,
            _ => [0.0; 4],
        });
        each.collect()
    };
    let (fill, stroke) = (colors(props::FILL_COLOR), colors(props::STROKE_COLOR));
    let one = |path: &BezPath, color: [f64; 4], opacity: f64| {
        let seen = color[3] * opacity > 0.0 && !path.elements().is_empty();
        seen.then(|| scene::Drawn {
            outline: path.clone(),
            rule: mish_core::drawing::FillRule::NonZero,
            paint: Paint::Color(color),
            space: Affine::IDENTITY,
            opacity,
        })
    };
    let (mut lines, mut letters, mut whole) = (Vec::new(), Vec::new(), true);
    if let Some(all) = moved(layer, text, tau, SCALE) {
        for m in &all {
            let color = |of: &[[f64; 4]]| of.get(m.part).copied().unwrap_or_default();
            whole &= m.colored.is_none();
            for (path, paint, own, to) in [
                (&m.line, &m.stroke, color(&stroke), &mut lines),
                (&m.letter, &m.fill, color(&fill), &mut letters),
            ] {
                if let Some(path) = path {
                    to.extend(one(&(m.to_layer * &**path), paint.of(own), m.opacity));
                }
            }
        }
    } else {
        let style = text_style(layer, tau);
        let all = mish_text::outlines(text, &style, &text_lines(layer, tau), SCALE);
        for (i, o) in all.iter().enumerate() {
            let color = |of: &[[f64; 4]]| of.get(i).copied().unwrap_or_default();
            whole &= o.colored.is_empty();
            let line = o.line.as_ref();
            lines.extend(line.and_then(|l| one(&l.path, color(&stroke), 1.0)));
            let own = o.letters.as_ref();
            letters.extend(own.and_then(|l| one(&l.path, color(&fill), 1.0)));
        }
    }
    let above = text_value(layer, props::STROKE_ORDER, tau) == Some(Value::Enum(1));
    let [mut below, mut above] = if above {
        [letters, lines]
    } else {
        [lines, letters]
    };
    below.append(&mut above);
    (below, whole)
}

/// Plan the shapes of a layer; also gives the map from render pixels onto their picture for
/// each sample. None if there is nothing to see.
pub(crate) fn plan_shapes(
    layer: &Layer,
    tau: Time,
    place: &Place,
    linear: bool,
) -> Option<(ShapePlan, Vec<Affine>)> {
    let nodes = shape_nodes(layer, tau);
    let [sx, sy] = place.scale();
    let drawn = scene::drawn(&nodes, sx.max(sy));
    let bounds = drawn
        .iter()
        .map(|d| d.outline.bounding_box())
        .filter(|b| b.is_finite())
        .reduce(|a, b| a.union(b))?;
    // Room for the edge of the outermost pixels.
    let (grid, first) = place.grid(bounds.inflate(1.0 / sx, 1.0 / sy))?;
    let mut items = Vec::new();
    for d in drawn {
        let gradient = |stops: Gradient, radial: bool, a: [f64; 2], b: [f64; 2]| {
            let along = mish_vector::kurbo::Vec2::new(b[0] - a[0], b[1] - a[1]);
            // Without a length everything is past its end.
            let long = along.hypot().max(1e-6);
            let to_layer = d.space
                * Affine::translate((a[0], a[1]))
                * Affine::rotate(along.atan2())
                * Affine::scale(long);
            let to_grid = grid.to_px * to_layer;
            (to_grid.determinant().abs() > 1e-18).then(|| Fill::Gradient {
                radial,
                stops,
                linear,
                to_unit: to_grid.inverse(),
            })
        };
        let fill = match d.paint {
            Paint::Color(c) => Some(Fill::Color(working(c, linear))),
            Paint::Linear {
                gradient: g,
                from,
                to,
            } => gradient(g, false, from, to),
            Paint::Radial {
                gradient: g,
                center,
                edge,
            } => gradient(g, true, center, edge),
        };
        if let Some(fill) = fill {
            items.push(Filled {
                outline: Arc::new(d.outline),
                even_odd: d.rule == mish_core::drawing::FillRule::EvenOdd,
                fill,
                opacity: d.opacity,
            });
        }
    }
    let mut k = Key::new();
    k.str("shapes");
    grid.key(&mut k);
    for i in &items {
        path_key(&i.outline, &mut k);
        k.u64(u64::from(i.even_odd));
        k.f64s(&[i.opacity]);
        match &i.fill {
            Fill::Color(c) => k.f64s(c),
            // Shapes have none.
            Fill::Pictures(_) | Fill::Letters(_) => {}
            Fill::Gradient {
                radial,
                stops,
                linear,
                to_unit,
            } => {
                k.u64(2 | u64::from(*radial) | u64::from(*linear) << 2);
                k.f64s(&to_unit.as_coeffs());
                for s in &stops.stops {
                    k.f64s(&[s.at]);
                    k.f64s(&s.color);
                }
            }
        }
    }
    let maps = maps_onto(&grid, first, place);
    let plan = ShapePlan {
        key: k.finish(),
        grid,
        text: false,
        items,
    };
    Some((plan, maps))
}

/// All masks of a layer as one picture of how much of it is left.
#[derive(Clone, Debug, PartialEq)]
pub struct MaskPlan {
    pub key: u64,
    pub grid: Grid,
    /// What there is before the first mask.
    pub base: f64,
    pub items: Vec<MaskItem>,
    pub lookup: Lookup,
}

/// How the layer finds its place in the picture of its masks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lookup {
    /// By the pixel of the frame: this one is the picture's first.
    Pixel([f64; 2]),
    /// By the place in the layer's own source.
    Source(Affine),
}

#[derive(Clone, Debug, PartialEq)]
pub struct MaskItem {
    /// In the space of the layer.
    pub path: BezPath,
    pub mode: MaskMode,
    pub inverted: bool,
    pub opacity: f64,
    /// Units of the layer.
    pub expansion: f64,
    /// The path once more if its edge is soft by its vertices.
    pub edge: Option<BezierPath>,
    /// A soft edge: a grid of its own, and the width of the edge there.
    pub soft: Option<(Grid, [f64; 2])>,
}

/// Plan the masks of a layer at layer time `tau`. `area` is where the layer has a picture,
/// if that is known; `source` maps the source it is drawn from into the layer, none for a
/// source in render pixels. None if no mask does anything.
pub(crate) fn plan_masks(
    layer: &Layer,
    tau: Time,
    place: &Place,
    area: Option<Rect>,
    source: Option<Affine>,
) -> Option<MaskPlan> {
    let used: Vec<(&Mask, Values<'_>, BezierPath)> = layer
        .masks
        .iter()
        .filter(|m| m.mode != MaskMode::None)
        .filter_map(|m| {
            let v = Values {
                layer,
                group: props::MASKS,
                id: m.id,
                defaults: Mask::defaults().into(),
                tau,
            };
            let path = v.path();
            // An open path encloses nothing yet.
            (path.closed && !path.vertices.is_empty()).then_some((m, v, path))
        })
        .collect();
    let first = used.first()?.0;
    let base = match first.mode {
        MaskMode::Subtract | MaskMode::Intersect | MaskMode::Darken => 1.0,
        _ => 0.0,
    };
    let seen = place.seen()?;
    let area = area.map_or(seen, |a| a.intersect(seen));
    let (grid, at) = place.grid(area)?;
    let scale = place.scale();
    let lookup = match (at, source) {
        (Some(p), _) => Lookup::Pixel(p),
        (None, Some(to_layer)) => Lookup::Source(grid.to_px * to_layer),
        // Drawn on the frame although it moves: where it is halfway.
        (None, None) => {
            let m = place.to_render[place.to_render.len() / 2];
            if m.determinant().abs() < 1e-12 {
                return None;
            }
            Lookup::Source(grid.to_px * m.inverse())
        }
    };
    let items = used.into_iter().map(|(m, v, own)| {
        let path = geometry::bezier(&own);
        let by_vertex = own.feather.iter().fold(0.0, |a: f64, v| a.max(*v));
        let expansion = v.number(props::EXPANSION);
        let feather = v.numbers(props::FEATHER).map(|f| f.max(0.0));
        let soft = (feather != [0.0; 2]).then(|| {
            let px = [0, 1].map(|i| scale[i] * (SOFTEST / (feather[i] * scale[i])).min(1.0));
            // All of the edge that is on screen, and a pixel where there is nothing.
            let out = expansion.max(0.0) + by_vertex;
            let grow = |i: usize| feather[i] / 2.0 + out + 2.0 / px[i];
            let all = path.bounding_box().inflate(grow(0), grow(1));
            let near = area.inflate(feather[0] + 2.0 / px[0], feather[1] + 2.0 / px[1]);
            let grid = Grid::over(all.intersect(near), px)?;
            let c = grid.to_px.as_coeffs();
            Some((grid, [feather[0] * c[0], feather[1] * c[3]]))
        });
        MaskItem {
            // Out of sight altogether: nothing of it is left to be soft.
            path: if soft == Some(None) {
                BezPath::new()
            } else {
                path
            },
            mode: m.mode,
            inverted: m.inverted,
            opacity: (v.number(props::OPACITY) / 100.0).clamp(0.0, 1.0),
            expansion,
            edge: (!own.feather.is_empty()).then_some(own),
            soft: soft.flatten(),
        }
    });
    let items: Vec<MaskItem> = items.collect();
    let mut k = Key::new();
    k.str("masks");
    grid.key(&mut k);
    k.f64s(&[base]);
    for i in &items {
        path_key(&i.path, &mut k);
        k.u64(i.mode as u64 | u64::from(i.inverted) << 8);
        k.f64s(&[i.opacity, i.expansion]);
        if let Some(e) = &i.edge {
            k.str("edge");
            k.f64s(&e.feather);
        }
        if let Some((g, w)) = &i.soft {
            g.key(&mut k);
            k.f64s(w);
        }
    }
    Some(MaskPlan {
        key: k.finish(),
        grid,
        base,
        items,
        lookup,
    })
}

impl MaskPlan {
    /// Everything the picture of the layer depends on.
    pub(crate) fn full_key(&self) -> u64 {
        let mut k = Key::new();
        k.u64(self.key);
        match self.lookup {
            Lookup::Pixel(p) => k.f64s(&p),
            Lookup::Source(a) => k.f64s(&a.as_coeffs()),
        }
        k.finish()
    }
}

fn path_key(p: &BezPath, k: &mut Key) {
    k.u64(p.elements().len() as u64);
    for el in p.elements() {
        let (n, points) = match *el {
            PathEl::MoveTo(a) => (1, vec![a]),
            PathEl::LineTo(a) => (2, vec![a]),
            PathEl::QuadTo(a, b) => (3, vec![a, b]),
            PathEl::CurveTo(a, b, c) => (4, vec![a, b, c]),
            PathEl::ClosePath => (5, Vec::new()),
        };
        k.u64(n);
        for p in points {
            k.f64s(&[p.x, p.y]);
        }
    }
}

/// Weights of the pixels from the middle outwards that make an edge soft over `width`
/// pixels: a bell that is nothing beyond half of that on each side.
pub fn feather_weights(width: f64) -> Vec<f32> {
    // The integral of a cubic B-spline over [-2, 2].
    let sum = |x: f64| {
        let part = |k: i32, c: f64| c * (x + 2.0 - f64::from(k)).max(0.0).powi(4);
        let all = part(0, 1.0) - part(1, 4.0) + part(2, 6.0) - part(3, 4.0) + part(4, 1.0);
        (all / 24.0).clamp(0.0, 1.0)
    };
    let knot = width / 4.0;
    if knot < 1e-6 {
        return vec![1.0];
    }
    let reach = (width / 2.0 + 0.5).ceil() as i32;
    let w = |i: i32| {
        let edge = |e: f64| sum(((f64::from(i) + e) / knot).clamp(-2.0, 2.0));
        (edge(0.5) - edge(-0.5)) as f32
    };
    let mut out: Vec<f32> = (0..reach).map(w).collect();
    while out.len() > 1 && out.last() == Some(&0.0) {
        out.pop();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn soft_edges_are_as_wide_as_asked_and_lose_nothing() {
        for width in [0.0, 0.3, 1.0, 7.5, 20.0, SOFTEST] {
            let w = feather_weights(width);
            let sum = w[0] + 2.0 * w[1..].iter().sum::<f32>();
            assert!((sum - 1.0).abs() < 1e-5, "{width}: {sum}");
            assert!(w.windows(2).all(|p| p[0] >= p[1]), "{width}: a bell");
            assert!(w.len() as f64 <= width / 2.0 + 1.5, "{width}: {}", w.len());
        }
        assert_eq!(feather_weights(0.0), [1.0]);
    }

    /// A rectangle in a group in a group, with a stroke around it.
    #[test]
    fn shapes_know_where_they_are_in_their_layer() {
        use mish_core::LayerKind;
        let shape = |id, kind| Shape::new(Id(id), "s", kind);
        let line = ShapeKind::Stroke {
            paint: PaintKind::Color,
            cap: Default::default(),
            join: Default::default(),
            width: Default::default(),
        };
        let inner = ShapeKind::Group {
            items: [shape(3, ShapeKind::Rectangle), shape(4, line)]
                .into_iter()
                .collect(),
        };
        let outer = ShapeKind::Group {
            items: [shape(2, inner)].into_iter().collect(),
        };
        let mut l = Layer::new("l", LayerKind::Shape, Time::ZERO, Time(1));
        l.shapes.push_back(shape(1, outer));
        for (id, name, v) in [
            (1, props::SCALE, Value::Vec2([200.0, 100.0])),
            (2, props::POSITION, Value::Vec2([10.0, 20.0])),
            (3, props::SIZE, Value::Vec2([4.0, 6.0])),
            (4, props::STROKE_WIDTH, Value::Scalar(2.0)),
        ] {
            l.props.insert(&Shape::prop(Id(id), name), Property::new(v));
        }
        let at = |id| shape_space(&l, Id(id), Time::ZERO).map(|m| m.as_coeffs());
        assert_eq!(at(1), Some([1.0, 0.0, 0.0, 1.0, 0.0, 0.0]));
        assert_eq!(at(2), Some([2.0, 0.0, 0.0, 1.0, 0.0, 0.0]));
        assert_eq!(at(3), Some([2.0, 0.0, 0.0, 1.0, 20.0, 20.0]));
        assert_eq!(at(9), None);
        assert_eq!(
            group_space(&l, Id(2), Time::ZERO),
            shape_space(&l, Id(3), Time::ZERO)
        );
        let around = |id| shape_outline(&l, Id(id), Time::ZERO).map(|p| p.bounding_box());
        let rect = Some(Rect::new(16.0, 17.0, 24.0, 23.0));
        assert_eq!([around(1), around(2), around(3)], [rect; 3]);
        assert_eq!(around(4), None, "a stroke has no path of its own");
        let b = shape_bounds(&l, Time::ZERO).expect("drawn");
        assert_eq!(b, Rect::new(14.0, 16.0, 26.0, 24.0), "with the stroke");
        l.shapes[0].visible = false;
        assert_eq!(shape_bounds(&l, Time::ZERO), None);
        assert_eq!(shape_outline(&l, Id(1), Time::ZERO), None);
    }

    #[test]
    fn a_still_layer_is_drawn_on_the_pixels_of_the_frame() {
        let m = Affine::rotate(0.4) * Affine::scale(1.7);
        let area = Rect::new(-10.0, -10.0, 400.0, 300.0);
        let still = Place {
            to_render: vec![m],
            view: [200.0, 100.0],
        };
        let (g, first) = still.grid(area).expect("seen");
        assert_eq!((g.width, g.height), (200, 100));
        assert_eq!(first, Some([0.0, 0.0]));
        assert_eq!(g.to_px, m);
        // In motion it gets a grid of its own, over what is seen of it.
        let moving = Place {
            to_render: vec![m, Affine::translate((5.0, 0.0)) * m],
            view: [200.0, 100.0],
        };
        let (g, first) = moving.grid(area).expect("seen");
        assert_eq!(first, None);
        let [sx, _, _, sy, _, _] = g.to_px.as_coeffs();
        assert!((1.7..1.7 * 1.2).contains(&sx) && sx == sy);
        // Out of sight there is nothing to draw.
        assert!(still.grid(Rect::new(900.0, 900.0, 990.0, 990.0)).is_none());
        let flat = Place {
            to_render: vec![Affine::scale(0.0)],
            view: [200.0, 100.0],
        };
        assert!(flat.seen().is_none());
    }
}
