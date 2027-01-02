// SPDX-License-Identifier: GPL-3.0-only
//! Times, values and keyframes.

use super::file::Node;
use super::path;
use mish_anim::eval::value_at;
use mish_anim::time::layer_time;
use mish_core::time::FLICKS_PER_SECOND;
use mish_core::{Ease, FrameRate, Interp, Keyframe, Layer, Property, Time, Value};
use serde_json::Value as Json;

/// A time that is no farther from a frame than this part of one is that of the frame.
const NEAR: f64 = 0.01;
/// How far a value between keyframes may be from what the other program has there: this part
/// of the way that the keyframes go, and always this much.
const SLACK: f64 = 0.005;
const LEAST: f64 = 0.01;

/// The simplest fraction that is as good as equal to a number above 0.
pub fn fraction(v: f64) -> [u32; 2] {
    const MOST: u32 = 10_000;
    let over = |d: u32| (v * f64::from(d)).round().max(1.0);
    let same = |d: &u32| (over(*d) / f64::from(*d) - v).abs() <= 3e-6 * v;
    let d = (1..=MOST).find(same).unwrap_or(MOST);
    [over(d) as u32, d]
}

/// So many frames a second. What is called 29.97 is 30000/1001.
pub fn rate(per_second: f64) -> FrameRate {
    let close = |n: u32, d: u32| {
        let r = FrameRate::new(n, d).ok()?;
        ((r.as_f64() - per_second).abs() < 0.001).then_some(r)
    };
    let whole = |v: f64| v.round().clamp(1.0, 1000.0) as u32;
    let [n, d] = fraction(per_second);
    close(whole(per_second), 1)
        .or_else(|| close(whole(per_second * 1.001) * 1000, 1001))
        .or(FrameRate::new(n, d).ok())
        .unwrap_or(FrameRate::FPS_30)
}

/// The time of a composition. After Effects takes 29.97 for just that, so its times in seconds
/// move away from those of 30000/1001, a frame in nine hours. Times of a frame there are the
/// times of the same frame here.
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    /// How long a frame is there.
    frame: f64,
    pub rate: FrameRate,
}

impl Clock {
    /// None if a frame has no length.
    pub fn new(frame: f64) -> Option<Clock> {
        (frame.is_finite() && frame > 0.0).then(|| Clock {
            frame,
            rate: rate(1.0 / frame),
        })
    }

    pub fn time(&self, seconds: f64) -> Time {
        let frames = seconds / self.frame;
        let whole = frames.round();
        let t = if (frames - whole).abs() < NEAR {
            self.rate.frame_to_time(whole as i64).0
        } else {
            (frames / self.rate.as_f64() * FLICKS_PER_SECOND as f64).round() as i64
        };
        Time(t.clamp(-Time::MAX.0, Time::MAX.0))
    }
}

/// From the time of the composition to that of a layer, where its keyframes are.
#[derive(Clone, Debug)]
pub struct Times {
    pub clock: Clock,
    /// Its start and its stretch count.
    pub layer: Layer,
}

impl Times {
    pub fn at(&self, seconds: f64) -> Time {
        layer_time(&self.layer, self.clock.time(seconds))
    }

    /// How long a second of the layer is, below 0 if it runs backwards.
    pub fn stretch(&self) -> f64 {
        let s = self.layer.stretch;
        f64::from(s.num) / f64::from(s.den)
    }
}

/// A value of the kind that `like` is. Numbers that are not given are those of `like`.
pub fn value(json: &Json, like: &Value) -> Option<Value> {
    if let Value::Path(_) = like {
        return path::read(json).map(Value::Path);
    }
    let given = match json {
        Json::Array(all) => all.iter().map(Json::as_f64).collect::<Option<Vec<_>>>()?,
        one => vec![one.as_f64()?],
    };
    let mut all = like.components();
    if given.is_empty() {
        return None;
    }
    all.iter_mut().zip(given).for_each(|(to, v)| *to = v);
    Value::from_components(like.kind(), &all)
}

/// A property with its keyframes.
#[derive(Debug)]
pub struct Made {
    pub prop: Property,
    /// Between its keyframes it goes another way than in the other program.
    pub apart: bool,
}

/// What `node` is as a property like `like`, without its expression. None if one of its values
/// cannot be read.
pub fn property(
    node: &Node,
    like: &Property,
    times: &Times,
    read: impl Fn(&Json) -> Option<Value>,
) -> Option<Made> {
    let mut prop = like.clone();
    if node.keys.is_empty() {
        prop.value = read(&node.value)?;
        return Some(Made { prop, apart: false });
    }
    let values: Vec<Value> = node
        .keys
        .iter()
        .map(|k| read(&k.value))
        .collect::<Option<_>>()?;
    prop.value = values[0].clone();
    let dims = like.temporal_dims();
    let stretch = times.stretch();
    // Along a path there is no way back: its speed is never below 0.
    let speed = match like.spatial || like.kind.dims() == 0 {
        true => stretch.abs(),
        false => stretch,
    };
    for (i, (k, value)) in node.keys.iter().zip(&values).enumerate() {
        let into = eases(&k.ease_in, &way(&values, i.wrapping_sub(1), i), dims, speed);
        let out = eases(&k.ease_out, &way(&values, i, i + 1), dims, speed);
        let mut key = Keyframe::linear(times.at(k.time), value.clone(), dims);
        key.in_interp = interp(&k.incoming);
        key.out_interp = interp(&k.outgoing);
        (key.in_ease, key.out_ease) = (into, out);
        if like.spatial {
            key.spatial_in = three(&k.tangent_in);
            key.spatial_out = three(&k.tangent_out);
            key.roving = k.roving && i > 0 && i + 1 < values.len();
        }
        key.continuous = k.continuous;
        if stretch < 0.0 {
            // A layer that runs backwards has its last keyframe first.
            std::mem::swap(&mut key.in_interp, &mut key.out_interp);
            std::mem::swap(&mut key.in_ease, &mut key.out_ease);
            std::mem::swap(&mut key.spatial_in, &mut key.spatial_out);
        }
        prop.set_key(key);
    }
    let far = values.iter().map(|v| distance(&values[0], v));
    let slack = (far.fold(0.0, f64::max) * SLACK).max(LEAST);
    let apart = node.seen.iter().any(|(t, there)| {
        let here = value_at(&prop, times.at(*t));
        read(there).is_none_or(|there| distance(&here, &there) > slack)
    });
    Some(Made { prop, apart })
}

fn interp(name: &str) -> Interp {
    match name {
        "BEZIER" => Interp::Bezier,
        "HOLD" => Interp::Hold,
        _ => Interp::Linear,
    }
}

fn three(v: &[f64]) -> [f64; 3] {
    [0, 1, 2].map(|i| v.get(i).copied().unwrap_or(0.0))
}

/// How far each number goes from one value to another.
fn way(values: &[Value], from: usize, to: usize) -> Vec<f64> {
    match (values.get(from), values.get(to)) {
        (Some(a), Some(b)) => {
            let (a, b) = (a.components(), b.components());
            b.iter().zip(a).map(|(b, a)| b - a).collect()
        }
        _ => Vec::new(),
    }
}

/// Speed and influence for each dimension. Where that program has one ease for all of them, each
/// gets the part of its speed that it has in the way.
fn eases(given: &[[Option<f64>; 2]], way: &[f64], dims: usize, speed: f64) -> Vec<Ease> {
    let long = way.iter().map(|d| d * d).sum::<f64>().sqrt();
    let of = |d: usize| {
        let Some(own) = given.get(d).or(given.last()) else {
            return Ease::default();
        };
        let part = match way.get(d) {
            _ if given.len() > 1 || dims == 1 => 1.0,
            Some(own) if long > 0.0 => own / long,
            _ => 0.0,
        };
        let influence = own[1].unwrap_or(0.0) / 100.0;
        Ease::new(
            own[0].unwrap_or(0.0) * part * speed,
            influence.clamp(Ease::MIN_INFLUENCE, 1.0),
        )
    };
    (0..dims).map(of).collect()
}

/// How far two values are from each other in the number that differs most.
fn distance(a: &Value, b: &Value) -> f64 {
    let most = |a: &[f64], b: &[f64]| {
        let each = a.iter().zip(b).map(|(a, b)| (a - b).abs());
        each.fold(0.0, f64::max)
    };
    match (a, b) {
        (Value::Path(a), Value::Path(b)) if a.vertices.len() == b.vertices.len() => {
            let of = |a: &[[f64; 2]], b: &[[f64; 2]]| most(a.as_flattened(), b.as_flattened());
            of(&a.vertices, &b.vertices)
                .max(of(&a.in_tangents, &b.in_tangents))
                .max(of(&a.out_tangents, &b.out_tangents))
                .max(most(&a.feather, &b.feather))
        }
        _ if a == b => 0.0,
        _ => {
            let (a, b) = (a.components(), b.components());
            match a.len() == b.len() && !a.is_empty() {
                true => most(&a, &b),
                false => f64::INFINITY,
            }
        }
    }
}
