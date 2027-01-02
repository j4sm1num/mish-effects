// SPDX-License-Identifier: GPL-3.0-only
//! Shapes, the other way round from how they are read.

use super::effects::scaled;
use super::keys::{gradient, plain, written};
use super::{Frames, Writer, each_value, number, of};
use crate::lottie::shapes::bend;
use mish_core::drawing::{FillRule, LineCap, LineJoin, PaintKind, Shape, ShapeKind, StrokeWidth};
use mish_core::layer::props;
use mish_core::{Layer, Property, Value};
use serde_json::{Map, Value as Json, json};

/// Whether players know all that is among some shapes, and draw it alike. Waves and offsets have
/// a place in the format, but corners come out of them in other ways.
pub(super) fn are_known<'s>(shapes: impl IntoIterator<Item = &'s Shape>) -> bool {
    shapes
        .into_iter()
        .filter(|s| s.visible)
        .all(|s| match &s.kind {
            ShapeKind::Group { items } => are_known(items),
            ShapeKind::Stroke { width, .. } => *width == StrokeWidth::Even,
            ShapeKind::Twist
            | ShapeKind::Offset { .. }
            | ShapeKind::ZigZag { .. }
            | ShapeKind::Merge { .. }
            | ShapeKind::WigglePath { .. }
            | ShapeKind::WiggleTransform => false,
            _ => true,
        })
}

fn join(j: LineJoin) -> u32 {
    match j {
        LineJoin::Miter => 1,
        LineJoin::Round => 2,
        LineJoin::Bevel => 3,
    }
}

/// The transform at the end of a group.
pub(super) fn still_transform() -> Json {
    json!({
        "ty": "tr",
        "a": { "a": 0, "k": [0, 0] },
        "p": { "a": 0, "k": [0, 0] },
        "s": { "a": 0, "k": [100, 100] },
        "r": { "a": 0, "k": 0 },
        "o": { "a": 0, "k": 100 },
        "sk": { "a": 0, "k": 0 },
        "sa": { "a": 0, "k": 0 },
    })
}

impl Writer<'_> {
    pub(super) fn shapes<'s>(
        &mut self,
        l: &Layer,
        all: impl IntoIterator<Item = &'s Shape>,
        t: &Frames<'_>,
    ) -> Vec<Json> {
        let seen = all.into_iter().filter(|s| s.visible);
        seen.filter_map(|s| self.shape(l, s, t)).collect()
    }

    fn shape(&mut self, l: &Layer, s: &Shape, t: &Frames<'_>) -> Option<Json> {
        let defaults = s.kind.defaults();
        let prop = |name: &str| {
            let like = defaults.iter().find(|(n, _)| *n == name);
            let like = like.map_or_else(|| Property::new(Value::Scalar(0.0)), |(_, p)| p.clone());
            of(l, &Shape::prop(s.id, name), like)
        };
        let one = |name: &str| written(&prop(name), t, &plain);
        let negative = |name: &str| written(&scaled(prop(name), -1.0), t, &plain);
        let transform = || {
            json!({
                "ty": "tr",
                "a": one(props::ANCHOR),
                "p": one(props::POSITION),
                "s": one(props::SCALE),
                "r": one(props::ROTATION_Z),
                "o": one(props::OPACITY),
                "sk": one(props::SKEW),
                "sa": negative(props::SKEW_AXIS),
            })
        };
        let mut out = match &s.kind {
            ShapeKind::Group { items } => {
                let mut items = self.shapes(l, items, t);
                items.push(transform());
                json!({ "ty": "gr", "it": items })
            }
            ShapeKind::Rectangle => json!({
                "ty": "rc", "d": 1,
                "p": one(props::POSITION),
                "s": one(props::SIZE),
                "r": one(props::ROUNDNESS),
            }),
            ShapeKind::Ellipse => json!({
                "ty": "el", "d": 1,
                "p": one(props::POSITION),
                "s": one(props::SIZE),
            }),
            ShapeKind::Polygon { star } => {
                let mut points = prop(props::POINTS);
                // Here they are rounded to the nearest, there down.
                let moves = points.is_animated();
                each_value(&mut points, |v| {
                    if let Value::Scalar(v) = v {
                        *v = if moves { *v + 0.5 } else { v.round() }.max(3.0);
                    }
                });
                let corners = match points.value {
                    Value::Scalar(v) => v.floor(),
                    _ => 5.0,
                };
                let round = |name: &str| {
                    let p = scaled(prop(name), 1.0 / bend(corners, *star));
                    written(&p, t, &plain)
                };
                let mut out = json!({
                    "ty": "sr", "d": 1,
                    "sy": if *star { 1 } else { 2 },
                    "pt": written(&points, t, &plain),
                    "p": one(props::POSITION),
                    "r": one(props::ROTATION_Z),
                    "or": one(props::OUTER_RADIUS),
                    "os": round(props::OUTER_ROUNDNESS),
                });
                if *star {
                    out["ir"] = one(props::INNER_RADIUS);
                    out["is"] = round(props::INNER_ROUNDNESS);
                }
                out
            }
            ShapeKind::Path => json!({ "ty": "sh", "ks": one(props::PATH) }),
            ShapeKind::Fill { paint, rule } => {
                let mut out = self.painted(*paint, ["fl", "gf"], t, &prop);
                let rule = if *rule == FillRule::EvenOdd { 2 } else { 1 };
                out.insert("r".into(), json!(rule));
                Json::Object(out)
            }
            ShapeKind::Stroke {
                paint,
                cap,
                join: corners,
                ..
            } => {
                let mut out = self.painted(*paint, ["st", "gs"], t, &prop);
                out.insert("w".into(), one(props::STROKE_WIDTH));
                let cap = match cap {
                    LineCap::Butt => 1,
                    LineCap::Round => 2,
                    LineCap::Square => 3,
                };
                out.insert("lc".into(), json!(cap));
                out.insert("lj".into(), json!(join(*corners)));
                let limit = prop(props::MITER_LIMIT);
                out.insert("ml".into(), plain(&limit.value));
                if limit.is_animated() {
                    out.insert("ml2".into(), written(&limit, t, &plain));
                }
                let none = |p: &Property| !p.is_animated() && p.value == Value::Scalar(0.0);
                let dash = prop(props::DASH);
                if !none(&dash) {
                    // A gap of 0 is as long as the dash.
                    let gap = prop(props::GAP);
                    let gap = if none(&gap) { &dash } else { &gap };
                    // Players look for the name of each.
                    let all = json!([
                        { "n": "d", "nm": "dash", "v": written(&dash, t, &plain) },
                        { "n": "g", "nm": "gap", "v": written(gap, t, &plain) },
                        { "n": "o", "nm": "offset", "v": one(props::DASH_OFFSET) },
                    ]);
                    out.insert("d".into(), all);
                }
                Json::Object(out)
            }
            ShapeKind::Trim { in_a_row } => json!({
                "ty": "tm",
                "s": one(props::TRIM_START),
                "e": one(props::TRIM_END),
                "o": one(props::TRIM_OFFSET),
                "m": if *in_a_row { 2 } else { 1 },
            }),
            ShapeKind::RoundCorners => json!({ "ty": "rd", "r": one(props::RADIUS) }),
            ShapeKind::Pucker => json!({ "ty": "pb", "a": one(props::PUCKER) }),
            ShapeKind::Repeat { above } => json!({
                "ty": "rp",
                "c": one(props::COPIES),
                "o": one(props::COPY_OFFSET),
                "m": if *above { 1 } else { 2 },
                "tr": {
                    "ty": "tr",
                    "a": one(props::ANCHOR),
                    "p": one(props::POSITION),
                    "s": one(props::SCALE),
                    "r": one(props::ROTATION_Z),
                    "so": one(props::START_OPACITY),
                    "eo": one(props::END_OPACITY),
                },
            }),
            ShapeKind::Twist
            | ShapeKind::Offset { .. }
            | ShapeKind::ZigZag { .. }
            | ShapeKind::Merge { .. }
            | ShapeKind::WigglePath { .. }
            | ShapeKind::WiggleTransform => return None,
        };
        out["nm"] = json!(s.name);
        Some(out)
    }

    fn painted(
        &mut self,
        paint: PaintKind,
        [color, ramp]: [&str; 2],
        t: &Frames<'_>,
        prop: &dyn Fn(&str) -> Property,
    ) -> Map<String, Json> {
        let mut out = Map::new();
        let mut opacity = prop(props::OPACITY);
        if paint == PaintKind::Color {
            let c = prop(props::COLOR);
            // A colour there is always opaque.
            if let Value::Color([.., a]) = c.value
                && a != 1.0
            {
                opacity = scaled(opacity, a);
            }
            out.insert("ty".into(), json!(color));
            out.insert("c".into(), written(&c, t, &plain));
        } else {
            let g = prop(props::GRADIENT);
            let values = || std::iter::once(&g.value).chain(g.keys.iter().map(|k| &k.value));
            let all = || {
                values().filter_map(|v| match v {
                    Value::Gradient(g) => Some(g),
                    _ => None,
                })
            };
            let count = all().map(|g| g.stops.len()).max().unwrap_or(0);
            let clear = all().any(|g| g.stops.iter().any(|s| s.color[3] != 1.0));
            // All keyframes have as many stops.
            let form = |v: &Value| match v {
                Value::Gradient(g) => gradient(g, count, clear),
                v => plain(v),
            };
            out.insert("ty".into(), json!(ramp));
            let radial = paint == PaintKind::Radial;
            out.insert("t".into(), json!(if radial { 2 } else { 1 }));
            out.insert("s".into(), written(&prop(props::START), t, &plain));
            out.insert("e".into(), written(&prop(props::END), t, &plain));
            out.insert(
                "g".into(),
                json!({ "p": count, "k": written(&g, t, &form) }),
            );
            if radial {
                out.insert("h".into(), json!({ "a": 0, "k": number(0.0) }));
                out.insert("a".into(), json!({ "a": 0, "k": number(0.0) }));
            }
        }
        out.insert("o".into(), written(&opacity, t, &plain));
        out
    }
}
