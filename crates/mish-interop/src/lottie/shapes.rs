// SPDX-License-Identifier: GPL-3.0-only
//! What a shape layer holds. A player and this program go through it in the same order, and most
//! of its numbers mean the same. Two do not: the roundness of a star, whose corners bend by
//! another length here, and the number of its corners, which a player rounds down. A figure that
//! runs the other way round has no switch here; where that shows it becomes a path.

use super::keys::{Times, color, gradient, pair, scalar, span};
use super::{Reader, is_on, list, number, text};
use crate::svg::{Error, MAX_SHAPES, What, clean};
use mish_anim::eval::{scalar_at, value_at};
use mish_core::drawing::{
    FillRule, LineCap, LineJoin, MAX_SHAPE_DEPTH, MergeMode, PaintKind, Shape, ShapeKind,
    StrokeWidth,
};
use mish_core::layer::props;
use mish_core::{Layer, Property, Time, Value};
use mish_vector::geometry::{self, Polygon};
use mish_vector::kurbo::BezPath;
use serde_json::Value as Json;
use std::f64::consts::PI;

type Given = Vec<(&'static str, Property)>;

/// The layer that is made.
pub struct On<'t> {
    pub layer: &'t mut Layer,
    pub times: &'t Times,
}

/// How much longer the tangents of a corner are in a player than here for the same roundness.
/// Here at 100 they are those of an arc; there they are a part of the way around.
pub(super) fn bend(corners: f64, star: bool) -> f64 {
    let n = corners.clamp(3.0, 1000.0) * if star { 2.0 } else { 1.0 };
    let arc = 4.0 / 3.0 * (PI / (2.0 * n)).tan();
    PI / (if star { n } else { 2.0 * n }) / arc
}

fn multiplied(by: f64) -> impl Fn(&Json) -> Option<Value> {
    move |v| match scalar(v)? {
        Value::Scalar(v) => Some(Value::Scalar(v * by)),
        v => Some(v),
    }
}

fn join(v: Option<f64>) -> LineJoin {
    match v.map(|v| v as i64) {
        Some(2) => LineJoin::Round,
        Some(3) => LineJoin::Bevel,
        _ => LineJoin::Miter,
    }
}

/// Whether anything in the same layer tells which way round a figure runs.
fn tells_ways(items: &[Json]) -> bool {
    let figures = |i: &&Json| matches!(text(i, "ty"), "rc" | "el" | "sr" | "sh");
    items.iter().filter(figures).count() > 1
        || items.iter().any(|i| matches!(text(i, "ty"), "tm" | "zz"))
}

impl<'a> Reader<'a> {
    /// The shapes of a list, the topmost first, their properties put on the layer.
    pub fn shapes(
        &mut self,
        on: &mut On<'_>,
        items: &'a [Json],
        depth: usize,
        ways: bool,
    ) -> Result<Vec<Shape>, Error> {
        let ways = ways || tells_ways(items);
        let mut out = Vec::with_capacity(items.len());
        for i in items {
            if text(i, "ty") != "tr" {
                out.extend(self.shape(on, i, depth, ways)?);
            }
        }
        Ok(out)
    }

    fn shape(
        &mut self,
        on: &mut On<'_>,
        item: &'a Json,
        depth: usize,
        ways: bool,
    ) -> Result<Option<Shape>, Error> {
        self.shapes += 1;
        if self.shapes > MAX_SHAPES {
            return Err(Error::TooManyShapes);
        }
        let t = on.times;
        let ty = text(item, "ty");
        let names = self.names;
        let (kind, given, name) = match ty {
            "gr" => {
                if depth >= MAX_SHAPE_DEPTH {
                    self.note(What::Unknown, &on.layer.name);
                    return Ok(None);
                }
                let all = list(item, "it");
                let given = all
                    .iter()
                    .rfind(|i| text(i, "ty") == "tr")
                    .map(|tr| self.group(tr, t))
                    .unwrap_or_default();
                let items = self.shapes(on, all, depth + 1, ways)?.into();
                (ShapeKind::Group { items }, given, names.group)
            }
            "rc" | "el" | "sr" => {
                let (kind, given) = self.figure(item, ty, t);
                // 3 is against the clock.
                if ways && number(item, "d") == Some(3.0) {
                    let path = backwards(&kind, &given, t);
                    (ShapeKind::Path, vec![(props::PATH, path)], names.path)
                } else {
                    (kind, given, names.shape)
                }
            }
            "sh" => {
                let like = Property::new(Value::Path(Default::default()));
                let path = self.property(item, "ks", &like, t, super::keys::path);
                (ShapeKind::Path, vec![(props::PATH, path)], names.path)
            }
            "fl" | "gf" => {
                let rule = match number(item, "r") {
                    Some(2.0) => FillRule::EvenOdd,
                    _ => FillRule::NonZero,
                };
                let (paint, given) = self.paint(item, ty == "gf", t);
                (ShapeKind::Fill { paint, rule }, given, names.fill)
            }
            "st" | "gs" => {
                let (kind, given) = self.stroke(item, ty == "gs", t);
                (kind, given, names.stroke)
            }
            _ => match self.operation(item, ty, t) {
                Some((kind, given)) => (kind, given, ""),
                None => {
                    self.note(What::Unknown, &on.layer.name);
                    return Ok(None);
                }
            },
        };
        let id = self.id();
        let own = clean(text(item, "nm"));
        let name = if own.is_empty() { name } else { &own };
        for (n, like) in kind.defaults() {
            let own = given.iter().find(|(g, _)| *g == n).map(|(_, p)| p);
            let path = Shape::prop(id, n);
            on.layer.props.insert(&path, own.cloned().unwrap_or(like));
        }
        let mut shape = Shape::new(id, name, kind);
        shape.visible = !is_on(item, "hd");
        Ok(Some(shape))
    }

    /// The transform of a group.
    fn group(&mut self, tr: &'a Json, t: &Times) -> Given {
        let n = |v: f64| Property::new(Value::Scalar(v));
        let place = Property::spatial(Value::Vec2([0.0; 2]));
        let whole = Property::new(Value::Vec2([100.0; 2]));
        vec![
            (props::ANCHOR, self.place(tr, "a", &place, t)),
            (props::POSITION, self.place(tr, "p", &place, t)),
            (props::SCALE, self.property(tr, "s", &whole, t, pair)),
            (
                props::ROTATION_Z,
                self.property(tr, "r", &n(0.0), t, scalar),
            ),
            (props::SKEW, self.property(tr, "sk", &n(0.0), t, scalar)),
            // The axis turns the other way there.
            (
                props::SKEW_AXIS,
                self.property(tr, "sa", &n(0.0), t, multiplied(-1.0)),
            ),
            (props::OPACITY, self.property(tr, "o", &n(100.0), t, scalar)),
        ]
    }

    /// The shape layer `on` leans: a group around all of its shapes does that for it.
    pub fn leaning(&mut self, on: &mut On<'_>, ks: &'a Json, items: Vec<Shape>) -> Shape {
        let mut given = self.group(ks, on.times);
        let id = self.id();
        for (name, p) in &mut given {
            match *name {
                // The layer itself does the rest.
                props::POSITION => *p = Property::spatial(Value::Vec2([0.0; 2])),
                props::ROTATION_Z => *p = Property::new(Value::Scalar(0.0)),
                props::OPACITY => *p = Property::new(Value::Scalar(100.0)),
                _ => {}
            }
            on.layer.props.insert(&Shape::prop(id, name), p.clone());
        }
        let items = items.into();
        Shape::new(id, self.names.group, ShapeKind::Group { items })
    }

    fn figure(&mut self, item: &'a Json, ty: &str, t: &Times) -> (ShapeKind, Given) {
        let n = |v: f64| Property::new(Value::Scalar(v));
        let size = Property::new(Value::Vec2([0.0; 2]));
        let place = Property::spatial(Value::Vec2([0.0; 2]));
        let at = self.place(item, "p", &place, t);
        if ty != "sr" {
            let mut given = vec![
                (props::SIZE, self.property(item, "s", &size, t, pair)),
                (props::POSITION, at),
            ];
            if ty == "el" {
                return (ShapeKind::Ellipse, given);
            }
            given.push((
                props::ROUNDNESS,
                self.property(item, "r", &n(0.0), t, scalar),
            ));
            return (ShapeKind::Rectangle, given);
        }
        let star = number(item, "sy") != Some(2.0);
        let mut points = self.property(item, "pt", &n(5.0), t, scalar);
        let corners = match points.value {
            Value::Scalar(v) => v.floor(),
            _ => 5.0,
        };
        if points.is_animated() {
            // Here they are rounded to the nearest.
            points = self.property(item, "pt", &n(5.0), t, |v| match scalar(v)? {
                Value::Scalar(v) => Some(Value::Scalar(v - 0.5)),
                v => Some(v),
            });
        } else {
            points.value = Value::Scalar(corners);
        }
        let round = multiplied(bend(corners, star));
        let mut given = vec![
            (props::POINTS, points),
            (props::POSITION, at),
            (
                props::ROTATION_Z,
                self.property(item, "r", &n(0.0), t, scalar),
            ),
            (
                props::OUTER_RADIUS,
                self.property(item, "or", &n(0.0), t, scalar),
            ),
            (
                props::OUTER_ROUNDNESS,
                self.property(item, "os", &n(0.0), t, &round),
            ),
        ];
        if star {
            given.push((
                props::INNER_RADIUS,
                self.property(item, "ir", &n(0.0), t, scalar),
            ));
            let round = self.property(item, "is", &n(0.0), t, &round);
            given.push((props::INNER_ROUNDNESS, round));
        }
        (ShapeKind::Polygon { star }, given)
    }

    fn paint(&mut self, item: &'a Json, ramp: bool, t: &Times) -> (PaintKind, Given) {
        if number(item, "bm").is_some_and(|b| b != 0.0) {
            self.note(What::PaintBlend, &t.layer.name);
        }
        let all = Property::new(Value::Scalar(100.0));
        let mut given = vec![(props::OPACITY, self.property(item, "o", &all, t, scalar))];
        if !ramp {
            let black = Property::new(Value::Color([0.0, 0.0, 0.0, 1.0]));
            given.push((props::COLOR, self.property(item, "c", &black, t, color)));
            return (PaintKind::Color, given);
        }
        let paint = match number(item, "t") {
            Some(2.0) => PaintKind::Radial,
            _ => PaintKind::Linear,
        };
        if paint == PaintKind::Radial {
            let none = Property::new(Value::Scalar(0.0));
            let off = self.property(item, "h", &none, t, scalar);
            if off.is_animated() || off.value != none.value {
                self.note(What::FocalPoint, &t.layer.name);
            }
        }
        let kind = ShapeKind::Fill {
            paint,
            rule: FillRule::NonZero,
        };
        let like = kind.defaults();
        let like = |name: &str| {
            let p = like.iter().find(|(n, _)| *n == name);
            p.map_or_else(|| all.clone(), |(_, p)| p.clone())
        };
        let count = item.get("g").and_then(|g| number(g, "p")).unwrap_or(0.0) as usize;
        if let Some(g) = item.get("g") {
            let read = gradient(count);
            let ramp = self.property(g, "k", &like(props::GRADIENT), t, read);
            given.push((props::GRADIENT, ramp));
        }
        let place = Property::spatial(Value::Vec2([0.0; 2]));
        given.push((props::START, self.place(item, "s", &place, t)));
        given.push((props::END, self.place(item, "e", &place, t)));
        (paint, given)
    }

    fn stroke(&mut self, item: &'a Json, ramp: bool, t: &Times) -> (ShapeKind, Given) {
        let n = |v: f64| Property::new(Value::Scalar(v));
        let (paint, mut given) = self.paint(item, ramp, t);
        given.push((
            props::STROKE_WIDTH,
            self.property(item, "w", &n(0.0), t, scalar),
        ));
        let limit = n(number(item, "ml").unwrap_or(4.0));
        given.push((
            props::MITER_LIMIT,
            self.property(item, "ml2", &limit, t, scalar),
        ));
        let mut lengths = 0;
        let first = given.len();
        for d in list(item, "d") {
            let name = match (text(d, "n"), lengths) {
                ("o", _) => props::DASH_OFFSET,
                (_, 0) => props::DASH,
                (_, 1) => props::GAP,
                (_, 2) => {
                    self.note(What::Dashes, &t.layer.name);
                    lengths += 1;
                    continue;
                }
                _ => continue,
            };
            lengths += i32::from(name != props::DASH_OFFSET);
            given.push((name, self.property(d, "v", &n(0.0), t, scalar)));
        }
        lasting(&mut given, first);
        let cap = match number(item, "lc") {
            Some(2.0) => LineCap::Round,
            Some(3.0) => LineCap::Square,
            _ => LineCap::Butt,
        };
        let kind = ShapeKind::Stroke {
            paint,
            cap,
            join: join(number(item, "lj")),
            width: StrokeWidth::Even,
        };
        (kind, given)
    }

    fn operation(&mut self, item: &'a Json, ty: &str, t: &Times) -> Option<(ShapeKind, Given)> {
        let n = |v: f64| Property::new(Value::Scalar(v));
        let place = Property::spatial(Value::Vec2([0.0; 2]));
        Some(match ty {
            "tm" => {
                let in_a_row = number(item, "m") == Some(2.0);
                let given = vec![
                    (
                        props::TRIM_START,
                        self.property(item, "s", &n(0.0), t, scalar),
                    ),
                    (
                        props::TRIM_END,
                        self.property(item, "e", &n(100.0), t, scalar),
                    ),
                    (
                        props::TRIM_OFFSET,
                        self.property(item, "o", &n(0.0), t, scalar),
                    ),
                ];
                (ShapeKind::Trim { in_a_row }, given)
            }
            "rd" => {
                let radius = self.property(item, "r", &n(0.0), t, scalar);
                (ShapeKind::RoundCorners, vec![(props::RADIUS, radius)])
            }
            "pb" => {
                let amount = self.property(item, "a", &n(0.0), t, scalar);
                (ShapeKind::Pucker, vec![(props::PUCKER, amount)])
            }
            "tw" => {
                let given = vec![
                    (props::ANGLE, self.property(item, "a", &n(0.0), t, scalar)),
                    (props::CENTER, self.place(item, "c", &place, t)),
                ];
                (ShapeKind::Twist, given)
            }
            "op" => {
                let join = join(number(item, "lj"));
                let given = vec![
                    (props::AMOUNT, self.property(item, "a", &n(0.0), t, scalar)),
                    (
                        props::MITER_LIMIT,
                        self.property(item, "ml", &n(4.0), t, scalar),
                    ),
                ];
                (ShapeKind::Offset { join }, given)
            }
            "zz" => {
                let points = item.get("pt").map(|p| self.slot(p));
                let points = points.and_then(|p| p.as_f64().or_else(|| number(p, "k")));
                let smooth = points == Some(2.0);
                let given = vec![
                    // The first point goes in there, out here.
                    (
                        props::WAVE_SIZE,
                        self.property(item, "s", &n(0.0), t, multiplied(-1.0)),
                    ),
                    (props::RIDGES, self.property(item, "r", &n(0.0), t, scalar)),
                ];
                (ShapeKind::ZigZag { smooth }, given)
            }
            "mm" => {
                let mode = match number(item, "mm").map(|m| m as i64) {
                    Some(2) => MergeMode::Add,
                    Some(3) => MergeMode::Subtract,
                    Some(4) => MergeMode::Intersect,
                    Some(5) => MergeMode::Exclude,
                    _ => MergeMode::Merge,
                };
                (ShapeKind::Merge { mode }, Vec::new())
            }
            "rp" => {
                let above = number(item, "m") != Some(2.0);
                let mut given = vec![
                    (props::COPIES, self.property(item, "c", &n(1.0), t, scalar)),
                    (
                        props::COPY_OFFSET,
                        self.property(item, "o", &n(0.0), t, scalar),
                    ),
                ];
                if let Some(tr) = item.get("tr") {
                    let whole = n(100.0);
                    given.extend([
                        (
                            props::START_OPACITY,
                            self.property(tr, "so", &whole, t, scalar),
                        ),
                        (
                            props::END_OPACITY,
                            self.property(tr, "eo", &whole, t, scalar),
                        ),
                    ]);
                    given.extend(self.group(tr, t));
                }
                (ShapeKind::Repeat { above }, given)
            }
            _ => return None,
        })
    }
}

/// Nothing between the dashes is a whole line in a file, and dashes of no length are dots. Here
/// a gap of 0 is as long as the dash, and a dash of 0 is a whole line.
fn lasting(given: &mut Given, first: usize) {
    /// Too short to be seen.
    const SHORT: f64 = 0.01;
    let still = |p: &Property| !p.is_animated() && p.value == Value::Scalar(0.0);
    let nothing = |given: &Given, name| {
        let mut own = given[first..].iter().filter(|(n, _)| *n == name);
        own.any(|(_, p)| still(p))
    };
    if nothing(given, props::GAP) {
        given.truncate(first);
        return;
    }
    let long = |v: &mut Value| {
        if let Value::Scalar(v) = v {
            *v = v.max(SHORT);
        }
    };
    for (name, p) in &mut given[first..] {
        if *name != props::DASH_OFFSET {
            long(&mut p.value);
            p.keys.iter_mut().for_each(|k| long(&mut k.value));
        }
    }
}

/// A figure from its start against the clock, as a path.
fn backwards(kind: &ShapeKind, given: &Given, t: &Times) -> Property {
    let find = |name: &str| given.iter().find(|(n, _)| *n == name).map(|(_, p)| p);
    let one = |name: &str, at: Time| find(name).map_or(0.0, |p| scalar_at(p, at));
    let two = |name: &str, at: Time| match find(name).map(|p| value_at(p, at)) {
        Some(Value::Vec2(v)) => v,
        _ => [0.0; 2],
    };
    let drawn = |at: Time| -> BezPath {
        let center = two(props::POSITION, at);
        match kind {
            ShapeKind::Rectangle => {
                geometry::rectangle(two(props::SIZE, at), center, one(props::ROUNDNESS, at))
            }
            ShapeKind::Polygon { star } => geometry::polygon(&Polygon {
                points: one(props::POINTS, at),
                center,
                rotation: one(props::ROTATION_Z, at),
                outer: one(props::OUTER_RADIUS, at),
                outer_roundness: one(props::OUTER_ROUNDNESS, at),
                inner: star
                    .then(|| [props::INNER_RADIUS, props::INNER_ROUNDNESS].map(|n| one(n, at))),
            }),
            _ => geometry::ellipse(two(props::SIZE, at), center),
        }
    };
    let path = |at: Time| {
        let back = drawn(at).reverse_subpaths();
        let back = geometry::to_beziers(&back).into_iter().next();
        Value::Path(back.unwrap_or_default())
    };
    let like = Property::new(Value::Path(Default::default()));
    match span(given.iter().map(|(_, p)| p)) {
        Some(keys) => t.baked(&like, path, keys),
        None => Property::new(path(Time::ZERO)),
    }
}
