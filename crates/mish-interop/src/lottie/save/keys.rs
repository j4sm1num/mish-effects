// SPDX-License-Identifier: GPL-3.0-only
//! Properties with their keyframes.
//!
//! An ease is a speed and a part of the time here, and a point on a curve from 0 to 1 there. So
//! one that starts or ends at some speed between two equal values cannot be written: that part is
//! followed frame by frame, like the others that have no counterpart.

use super::{Frames, Writer, number, numbers, still};
use mish_anim::curve::Side;
use mish_anim::eval::{segment_length, segment_sides, value_at};
use mish_anim::keys::settle;
use mish_anim::time::{comp_time, layer_time};
use mish_core::value::{BezierPath, Gradient};
use mish_core::{Interp, Property, Time, Value};
use serde_json::{Map, Value as Json, json};

/// How many keyframes a property gets at most where it is followed.
const MAX_FOLLOWED: i64 = 20_000;

impl Frames<'_> {
    pub fn at(&self, tau: Time) -> Json {
        number(super::frames(comp_time(self.layer, tau), self.rate))
    }
}

/// How the values of a property are written.
type Form<'f> = &'f dyn Fn(&Value) -> Json;

pub(super) fn plain(v: &Value) -> Json {
    match v {
        Value::Path(p) => path(p),
        Value::Scalar(v) => number(*v),
        Value::Color([r, g, b, _]) => numbers(&[*r, *g, *b]),
        v => numbers(&v.components()),
    }
}

pub(super) fn path(p: &BezierPath) -> Json {
    let all = |v: &[[f64; 2]]| -> Json { v.iter().map(|p| numbers(p)).collect() };
    json!({
        "c": p.closed,
        "v": all(&p.vertices),
        "i": all(&p.in_tangents),
        "o": all(&p.out_tangents),
    })
}

/// The numbers of a gradient with `count` stops: places and colours, then places and how
/// opaque it is there, if it is not everywhere.
pub(super) fn gradient(g: &Gradient, count: usize, clear: bool) -> Json {
    let last = g.stops.last();
    let stops = || g.stops.iter().chain(last.into_iter().cycle()).take(count);
    let mut out = Vec::with_capacity(count * 6);
    for s in stops() {
        out.extend([s.at, s.color[0], s.color[1], s.color[2]]);
    }
    if clear {
        for s in stops() {
            out.extend([s.at, s.color[3]]);
        }
    }
    numbers(&out)
}

/// A handle of one side: how far along the time and along the way.
fn handle(s: Side, dur: f64, way: f64) -> Option<[f64; 2]> {
    if s.interp != Interp::Bezier {
        return Some([1.0 / 3.0; 2]);
    }
    let part = s.ease.clamped_influence();
    let up = s.ease.speed * part * dur;
    if up.abs() < 1e-9 {
        return Some([part, 0.0]);
    }
    // Nothing can be a part of no way.
    let up = up / way;
    (way.abs() > 1e-9 && up.abs() < 1e4).then_some([part, up])
}

/// The handles out of keyframe `i` and into the next, for each of its dimensions.
fn handles(p: &Property, i: usize) -> Option<Vec<[[f64; 2]; 2]>> {
    let (a, b) = (&p.keys[i], &p.keys[i + 1]);
    if a.roving || b.roving {
        return None;
    }
    let same = match (&a.value, &b.value) {
        (Value::Path(a), Value::Path(b)) => {
            a.vertices.len() == b.vertices.len() && a.closed == b.closed
        }
        (Value::Gradient(a), Value::Gradient(b)) => a.stops.len() == b.stops.len(),
        _ => true,
    };
    if !same {
        return None;
    }
    let dur = (b.time.0 - a.time.0) as f64 / mish_core::time::FLICKS_PER_SECOND as f64;
    let (from, to) = (a.value.components(), b.value.components());
    let one = |d: usize| {
        let (out, inn) = segment_sides(p, i, d);
        let way = match (from.get(d), to.get(d)) {
            _ if p.spatial => segment_length(p, i),
            (Some(a), Some(b)) => b - a,
            _ => 1.0,
        };
        let ([ox, oy], [ix, iy]) = (handle(out, dur, way)?, handle(inn, dur, way)?);
        Some([[ox, oy], [1.0 - ix, 1.0 - iy]])
    };
    (0..p.temporal_dims()).map(one).collect()
}

impl Writer<'_> {
    pub(super) fn property(&mut self, p: &Property, t: &Frames<'_>) -> Json {
        written(p, t, &plain)
    }
}

/// A property. Keyframes that say the same all the time are one value.
pub(super) fn written(p: &Property, t: &Frames<'_>, form: Form<'_>) -> Json {
    let n = p.keys.len();
    if n < 2 {
        let v = p.keys.front().map_or(&p.value, |k| &k.value);
        return still(form(v));
    }
    if t.layer.stretch.num < 0 {
        return followed(p, t, form);
    }
    let mut p = p.clone();
    for i in 0..n {
        settle(&mut p, i);
    }
    let value = |v: &Value| match form(v) {
        Json::Array(all) => Json::Array(all),
        one => json!([one]),
    };
    let times = mish_anim::eval::key_times(&p);
    let mut keys = Vec::with_capacity(n);
    for i in 0..n {
        let k = &p.keys[i];
        let mut key = Map::new();
        key.insert("t".into(), t.at(times[i]));
        key.insert("s".into(), value(&k.value));
        let holds = k.out_interp == Interp::Hold
            || matches!(k.value, Value::Enum(_) | Value::Text(_) | Value::Mask(_));
        if i + 1 == n {
            keys.push(Json::Object(key));
            break;
        }
        if holds {
            key.insert("h".into(), json!(1));
            keys.push(Json::Object(key));
            continue;
        }
        let Some(each) = handles(&p, i) else {
            follow(&p, t, &value, [times[i], times[i + 1]], &mut keys);
            continue;
        };
        // Places and paths have one curve, other values one for each of their numbers.
        let one = p.spatial || p.kind == mish_core::ValueKind::Path;
        // Nothing is said of how opaque a colour is.
        let each = &each[..each.len().min(if one { 1 } else { 3 })];
        let side = |side: usize| {
            let along = |axis: usize| {
                if one {
                    return number(each[0][side][axis]);
                }
                each.iter().map(|d| number(d[side][axis])).collect()
            };
            json!({ "x": along(0), "y": along(1) })
        };
        key.insert("o".into(), side(0));
        key.insert("i".into(), side(1));
        if p.spatial {
            let dims = k.value.components().len();
            let next = &p.keys[i + 1];
            let (out, inn) = (&k.spatial_out[..dims], &next.spatial_in[..dims]);
            if out.iter().chain(inn).any(|v| *v != 0.0) {
                key.insert("to".into(), numbers(out));
                key.insert("ti".into(), numbers(inn));
            }
        }
        keys.push(Json::Object(key));
    }
    json!({ "a": 1, "k": keys })
}

/// The whole property frame by frame.
fn followed(p: &Property, t: &Frames<'_>, form: Form<'_>) -> Json {
    let value = |v: &Value| match form(v) {
        Json::Array(all) => Json::Array(all),
        one => json!([one]),
    };
    let times = mish_anim::eval::key_times(p);
    let (first, last) = (times[0], times[times.len() - 1]);
    let mut keys = Vec::new();
    follow(p, t, &value, [first, last], &mut keys);
    let backwards = t.layer.stretch.num < 0;
    let end = if backwards { first } else { last };
    keys.push(json!({ "t": t.at(end), "s": value(&value_at(p, end)) }));
    json!({ "a": 1, "k": keys })
}

/// Keyframes at every frame between two times of the layer, without the last.
fn follow(p: &Property, t: &Frames<'_>, value: Form<'_>, span: [Time; 2], keys: &mut Vec<Json>) {
    let [mut a, mut b] = span.map(|tau| comp_time(t.layer, tau));
    if a > b {
        (a, b) = (b, a);
    }
    let first = t.rate.time_to_frame(a);
    let count = (t.rate.time_to_frame(b) - first).max(0);
    let step = count / MAX_FOLLOWED + 1;
    // Paths of more or fewer vertices have no way between them that a player knows.
    let jumps = matches!(p.value, Value::Path(_));
    let mut at = a;
    let mut frame = first;
    while at < b {
        let now = value(&value_at(p, layer_time(t.layer, at)));
        let mut key = Map::new();
        key.insert("t".into(), number(super::frames(at, t.rate)));
        key.insert("s".into(), now);
        if jumps {
            key.insert("h".into(), json!(1));
        } else {
            key.insert("o".into(), json!({ "x": 0.3333, "y": 0.3333 }));
            key.insert("i".into(), json!({ "x": 0.6667, "y": 0.6667 }));
        }
        keys.push(Json::Object(key));
        frame += step;
        at = t.rate.frame_to_time(frame);
    }
}
