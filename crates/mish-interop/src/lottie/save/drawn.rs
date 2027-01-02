// SPDX-License-Identifier: GPL-3.0-only
//! What a layer draws, as outlines: one group for each of its forms, seen as long as it lasts.

use super::keys::{gradient, path};
use super::shapes::still_transform;
use super::{Frames, Lost, Writer, number, numbers, still};
use mish_anim::time::layer_time;
use mish_core::drawing::{FillRule, ShapeKind};
use mish_core::layer::props;
use mish_core::value::Gradient;
use mish_core::{Layer, LayerKind, Time};
use mish_vector::geometry::to_beziers;
use mish_vector::kurbo::Point;
use mish_vector::scene::{Drawn, Paint};
use serde_json::{Value as Json, json};

/// How many forms of a layer are written at most: each is as much as a layer of its own.
const MAX_FORMS: i64 = 300;

/// Whether what a layer draws can change with its time.
fn changes(l: &Layer) -> bool {
    let own = |p: &[String]| {
        p.first().is_some_and(|p| {
            [props::TEXT, props::SHAPES, props::ANIMATORS, props::MASKS].contains(&p.as_str())
        })
    };
    let wiggles =
        |k: &ShapeKind| matches!(k, ShapeKind::WigglePath { .. } | ShapeKind::WiggleTransform);
    // Some selectors go on by themselves.
    !l.animators.is_empty()
        || l.shapes
            .iter()
            .flat_map(|s| s.walk())
            .any(|s| wiggles(&s.kind))
        || l.props
            .walk()
            .iter()
            .any(|(p, v)| own(p) && v.is_animated())
}

impl Writer<'_> {
    pub(super) fn forms(&mut self, l: &Layer, t: &Frames<'_>) -> Vec<Json> {
        let first = t.rate.time_to_frame(l.in_point.max(Time::ZERO));
        let end = t.rate.time_to_frame(l.out_point.min(t.duration));
        let count = if changes(l) { (end - first).max(1) } else { 1 };
        // Every form with the frame it begins at.
        let mut forms: Vec<(i64, Vec<Drawn>)> = Vec::new();
        let mut step = 1;
        let mut whole = true;
        loop {
            forms.clear();
            let mut frame = first;
            while frame < first + count && forms.len() as i64 <= MAX_FORMS {
                let tau = layer_time(l, t.rate.frame_to_time(frame));
                let (drawn, all) = (self.help.drawn)(l, tau);
                whole &= all;
                if forms.last().is_none_or(|(_, last)| *last != drawn) {
                    forms.push((frame, drawn));
                }
                frame += step;
            }
            if forms.len() as i64 <= MAX_FORMS {
                break;
            }
            step = if step == 1 {
                count / MAX_FORMS + 1
            } else {
                step * 2
            };
        }
        if step > 1 {
            self.lose(Lost::Forms, l);
        }
        if !whole {
            self.lose(Lost::Emoji, l);
        }
        let alone = forms.len() == 1;
        let mut out = Vec::with_capacity(forms.len());
        for (i, (from, drawn)) in forms.iter().enumerate() {
            // The last is the topmost.
            let mut items: Vec<Json> = drawn.iter().rev().filter_map(one).collect();
            if items.is_empty() {
                continue;
            }
            if alone {
                return items;
            }
            let mut keys = Vec::new();
            if i > 0 {
                keys.push(json!({ "t": first.min(0), "s": [0], "h": 1 }));
            }
            keys.push(json!({ "t": from, "s": [100], "h": 1 }));
            if let Some((next, _)) = forms.get(i + 1) {
                keys.push(json!({ "t": next, "s": [0], "h": 1 }));
            }
            let mut transform = still_transform();
            if keys.len() > 1 {
                transform["o"] = json!({ "a": 1, "k": keys });
            }
            items.push(transform);
            out.push(json!({ "ty": "gr", "nm": form_name(l, i), "it": items }));
        }
        out
    }
}

fn form_name(l: &Layer, i: usize) -> String {
    match l.kind {
        LayerKind::Text { .. } => format!("text {}", i + 1),
        _ => format!("form {}", i + 1),
    }
}

/// An outline with its paint. None if there is nothing to see.
fn one(d: &Drawn) -> Option<Json> {
    if d.opacity <= 0.0 || d.outline.elements().is_empty() {
        return None;
    }
    let mut items: Vec<Json> = to_beziers(&d.outline)
        .iter()
        .map(|p| {
            let mut p = p.clone();
            // What fills is closed, also where it does not say so.
            p.closed = true;
            json!({ "ty": "sh", "nm": "path", "ks": still(path(&p)) })
        })
        .collect();
    let rule = if d.rule == FillRule::EvenOdd { 2 } else { 1 };
    let at = |p: [f64; 2]| {
        let p = d.space * Point::new(p[0], p[1]);
        still(numbers(&[p.x, p.y]))
    };
    let ramp = |g: &Gradient, t: u32, a: [f64; 2], b: [f64; 2]| {
        let clear = g.stops.iter().any(|s| s.color[3] != 1.0);
        json!({
            "ty": "gf", "nm": "fill", "t": t, "r": rule,
            "o": still(number(d.opacity * 100.0)),
            "s": at(a), "e": at(b),
            "h": still(json!(0)), "a": still(json!(0)),
            "g": { "p": g.stops.len(), "k": still(gradient(g, g.stops.len(), clear)) },
        })
    };
    items.push(match &d.paint {
        Paint::Color([r, g, b, a]) => json!({
            "ty": "fl", "nm": "fill", "r": rule,
            "c": still(numbers(&[*r, *g, *b])),
            "o": still(number(d.opacity * a * 100.0)),
        }),
        Paint::Linear { gradient, from, to } => ramp(gradient, 1, *from, *to),
        Paint::Radial {
            gradient,
            center,
            edge,
        } => ramp(gradient, 2, *center, *edge),
    });
    items.push(still_transform());
    Some(json!({ "ty": "gr", "nm": "form", "it": items }))
}
