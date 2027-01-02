// SPDX-License-Identifier: GPL-3.0-only
//! Times, values and keyframes.

use super::{Reader, is_on, list, number};
use crate::svg::What;
use mish_anim::eval::value_at;
use mish_anim::spatial::Segment;
use mish_anim::time::layer_time;
use mish_core::time::FLICKS_PER_SECOND;
use mish_core::validate;
use mish_core::value::{BezierPath, Gradient, GradientStop};
use mish_core::{Ease, FrameRate, Interp, Keyframe, Layer, Property, Time, Value};
use serde_json::Value as Json;

/// How many keyframes one property gets at most where its way has to be followed frame by frame.
const MAX_BAKED: i64 = 5_000;

/// Frames as times.
#[derive(Clone, Copy, Debug)]
pub struct Clock {
    pub rate: FrameRate,
}

impl Clock {
    /// So many frames a second. What is called 29.97 is 30000/1001.
    pub fn new(per_second: f64) -> Clock {
        let close = |n: f64, d: u32| {
            let r = FrameRate::new(n.round() as u32, d).ok()?;
            ((r.as_f64() - per_second).abs() < 0.001).then_some(r)
        };
        let rate = close(per_second, 1)
            .or_else(|| close((per_second * 1.001).round() * 1000.0, 1001))
            .or_else(|| (2..=1000).find_map(|d| close(per_second * f64::from(d), d)))
            .unwrap_or(FrameRate::FPS_30);
        Clock { rate }
    }

    pub fn time(&self, frames: f64) -> Time {
        let whole = frames.round();
        // Files keep these numbers with a rest of what they were worked out from.
        let t = if (frames - whole).abs() < 1e-3 {
            self.rate.frame_to_time(whole as i64).0
        } else {
            (frames / self.rate.as_f64() * FLICKS_PER_SECOND as f64).round() as i64
        };
        // A few of them can be added.
        Time(t.clamp(-Time::MAX.0 / 4, Time::MAX.0 / 4))
    }
}

/// From the frames of a composition to the time of a layer, where its keyframes are.
#[derive(Clone, Debug)]
pub struct Times {
    pub clock: Clock,
    /// The frame that the composition begins with.
    pub first: f64,
    /// Its start and its stretch count.
    pub layer: Layer,
}

impl Times {
    pub fn at(&self, frame: f64) -> Time {
        layer_time(&self.layer, self.clock.time(frame - self.first))
    }

    /// One frame in the time of the layer.
    fn frame(&self) -> i64 {
        (self.at(self.first + 1.0).0 - self.at(self.first).0).max(1)
    }

    /// A property that at every frame from `first` to `last` has what `of` says: for a way that
    /// keyframes cannot go by themselves.
    pub fn baked(&self, like: &Property, of: impl Fn(Time) -> Value, keys: [Time; 2]) -> Property {
        let [first, last] = keys;
        let frames = (last.0 - first.0) / self.frame();
        // Further apart only if there would be too many.
        let step = self.frame() * (frames / MAX_BAKED + 1);
        let mut prop = like.clone();
        prop.keys = Default::default();
        let dims = like.temporal_dims();
        let mut t = first.0;
        while t < last.0 {
            prop.set_key(Keyframe::linear(Time(t), of(Time(t)), dims));
            t += step;
        }
        prop.set_key(Keyframe::linear(last, of(last), dims));
        prop.value = of(first);
        prop
    }
}

/// The first and the last keyframe of some properties, if there are any.
pub fn span<'a>(all: impl IntoIterator<Item = &'a Property>) -> Option<[Time; 2]> {
    let mut keys = all.into_iter().flat_map(|p| p.keys.iter().map(|k| k.time));
    let one = keys.next()?;
    let wide = |[a, b]: [Time; 2], t: Time| [a.min(t), b.max(t)];
    Some(keys.fold([one; 2], wide))
}

/// The numbers of a value: one or several.
pub fn numbers(v: &Json) -> Option<Vec<f64>> {
    match v {
        Json::Array(all) => all.iter().map(Json::as_f64).collect(),
        one => one.as_f64().map(|v| vec![v]),
    }
    .filter(|all| !all.is_empty())
}

pub fn scalar(v: &Json) -> Option<Value> {
    numbers(v).map(|n| Value::Scalar(n[0]))
}

pub fn pair(v: &Json) -> Option<Value> {
    let n = numbers(v)?;
    Some(Value::Vec2([n[0], *n.get(1)?]))
}

/// Three numbers, where the last one may be missing.
pub fn three(rest: f64) -> impl Fn(&Json) -> Option<Value> {
    move |v| {
        let n = numbers(v)?;
        Some(Value::Vec3([
            n[0],
            *n.get(1)?,
            n.get(2).copied().unwrap_or(rest),
        ]))
    }
}

pub fn color(v: &Json) -> Option<Value> {
    let n = numbers(v)?;
    let mut c = [n[0], *n.get(1)?, *n.get(2)?];
    // Old files have them up to 255.
    if c.iter().any(|v| *v > 1.0) {
        c = c.map(|v| v / 255.0);
    }
    Some(Value::Color([c[0], c[1], c[2], 1.0]))
}

/// A path; in keyframes it is in a list of one.
pub fn path(v: &Json) -> Option<Value> {
    let v = v.as_array().map_or(Some(v), |all| all.first())?;
    let points = |name: &str| -> Option<Vec<[f64; 2]>> {
        let all = list(v, name).iter();
        all.map(|p| Some([p.get(0)?.as_f64()?, p.get(1)?.as_f64()?]))
            .collect()
    };
    let p = BezierPath {
        vertices: points("v")?,
        in_tangents: points("i")?,
        out_tangents: points("o")?,
        closed: is_on(v, "c"),
        ..BezierPath::default()
    };
    p.is_well_formed().then_some(Value::Path(p))
}

/// The colours of a gradient, `count` of them with their places, and after them how opaque it is
/// at places of its own.
pub fn gradient(count: usize) -> impl Fn(&Json) -> Option<Value> {
    move |v| {
        let n = numbers(v)?;
        let (colors, alphas) = n.split_at(n.len().min(count.checked_mul(4)?));
        let mut colors: Vec<(f64, [f64; 3])> = colors
            .chunks_exact(4)
            .map(|c| (c[0], [c[1], c[2], c[3]]))
            .collect();
        let mut alphas: Vec<(f64, [f64; 3])> =
            alphas.chunks_exact(2).map(|a| (a[0], [a[1]; 3])).collect();
        colors.sort_by(|a, b| a.0.total_cmp(&b.0));
        alphas.sort_by(|a, b| a.0.total_cmp(&b.0));
        if colors.is_empty() {
            return None;
        }
        if alphas.is_empty() {
            alphas.push((0.0, [1.0; 3]));
        }
        let mut places: Vec<f64> = colors.iter().chain(&alphas).map(|c| c.0).collect();
        places.sort_by(f64::total_cmp);
        places.dedup();
        let mut stops = Vec::with_capacity(places.len());
        for at in places {
            // Where it jumps there is one stop for each side.
            let sides = [false, true].map(|after| {
                let [r, g, b] = mixed(&colors, at, after);
                [r, g, b, mixed(&alphas, at, after)[0]]
            });
            stops.push(GradientStop {
                at,
                color: sides[0],
            });
            if sides[0] != sides[1] {
                stops.push(GradientStop {
                    at,
                    color: sides[1],
                });
            }
        }
        Some(Value::Gradient(Gradient { stops }))
    }
}

/// What is at a place between others, coming from before it or from `after` it.
fn mixed(all: &[(f64, [f64; 3])], at: f64, after: bool) -> [f64; 3] {
    let next = match after {
        true => all.partition_point(|s| s.0 <= at),
        false => all.partition_point(|s| s.0 < at),
    };
    let before = next.checked_sub(1).and_then(|i| all.get(i));
    match (before, all.get(next)) {
        // Exactly it, and not nearly.
        (Some(_), Some(b)) if b.0 <= at => b.1,
        (Some(a), Some(b)) => {
            let f = (at - a.0) / (b.0 - a.0);
            [0, 1, 2].map(|i| a.1[i] + (b.1[i] - a.1[i]) * f)
        }
        (Some(one), None) | (None, Some(one)) => one.1,
        (None, None) => [0.0; 3],
    }
}

/// A handle of the curve between two keyframes, for one of the dimensions.
fn handle(key: &Json, name: &str, dim: usize) -> Option<[f64; 2]> {
    let of = key.get(name)?;
    let one = |n: &str| match of.get(n)? {
        Json::Array(all) => all.get(dim).or(all.first())?.as_f64(),
        v => v.as_f64(),
    };
    Some([one("x")?, one("y")?])
}

fn vector(key: &Json, name: &str) -> [f64; 3] {
    let n = key.get(name).and_then(numbers).unwrap_or_default();
    [0, 1, 2].map(|i| n.get(i).copied().unwrap_or(0.0))
}

fn point(v: &Value) -> [f64; 3] {
    let c = v.components();
    [0, 1, 2].map(|i| c.get(i).copied().unwrap_or(0.0))
}

/// The keyframes of a property, if it has any.
fn keyed(node: &Json) -> Option<&[Json]> {
    let all = node.get("k")?.as_array()?;
    all.first()?.get("t").is_some().then_some(all)
}

/// A property like `like` with what `node` says.
fn made(
    node: &Json,
    like: &Property,
    times: &Times,
    read: &dyn Fn(&Json) -> Option<Value>,
) -> Option<Property> {
    let mut prop = like.clone();
    let Some(all) = keyed(node) else {
        // Some programs leave out the wrapping of a number that stays.
        prop.value = read(node.get("k").unwrap_or(node))?;
        return Some(prop);
    };
    let mut keys: Vec<(Time, Value, &Json)> = Vec::with_capacity(all.len());
    for (i, k) in all.iter().enumerate() {
        let before = || all.get(i.checked_sub(1)?)?.get("e");
        // The last one of an old file is only a time.
        let Some(value) = k.get("s").or_else(before).and_then(read) else {
            continue;
        };
        keys.push((times.at(number(k, "t")?), value, k));
    }
    keys.sort_by_key(|k| k.0);
    for i in (1..keys.len()).rev() {
        // Two at once are a jump.
        if keys[i - 1].0 >= keys[i].0 {
            keys[i - 1].0 = Time(keys[i].0.0 - 1);
        }
    }
    let first = keys.first()?;
    prop.value = first.1.clone();
    if keys.len() == 1 {
        return Some(prop);
    }
    // Where x and y go by curves of their own, they cannot go along one path.
    let apart = like.spatial
        && keys
            .iter()
            .any(|(_, _, k)| k.get("to").is_none() && differ(k));
    if apart {
        prop.spatial = false;
    }
    let dims = prop.temporal_dims();
    let mut out: Vec<Keyframe> = keys
        .iter()
        .map(|(t, v, _)| Keyframe::linear(*t, v.clone(), dims))
        .collect();
    for i in 0..keys.len() - 1 {
        let (from, k) = (&keys[i], keys[i].2);
        let to = &keys[i + 1];
        if is_on(k, "h") {
            out[i].out_interp = Interp::Hold;
            continue;
        }
        if prop.spatial {
            out[i].spatial_out = vector(k, "to");
            out[i + 1].spatial_in = vector(k, "ti");
        }
        let long = (to.0.0 - from.0.0) as f64 / FLICKS_PER_SECOND as f64;
        let way = |dim: usize| {
            if prop.spatial {
                let (a, b) = (point(&from.1), point(&to.1));
                Segment::new(a, vector(k, "to"), vector(k, "ti"), b).length()
            } else {
                let (a, b) = (from.1.components(), to.1.components());
                // Paths and gradients go from 0 to 1.
                match (a.get(dim), b.get(dim)) {
                    (Some(a), Some(b)) => b - a,
                    _ => 1.0,
                }
            }
        };
        let handles = (0..dims).map(|d| Some([handle(k, "o", d)?, handle(k, "i", d)?]));
        let Some(handles) = handles.collect::<Option<Vec<_>>>() else {
            continue;
        };
        let straight = |[x, y]: &[f64; 2]| (x - y).abs() < 1e-6;
        if handles.iter().flatten().all(straight) {
            continue;
        }
        let eased = handles.iter().enumerate().map(|(d, [a, b])| {
            let ease = |part: f64, up: f64| {
                let part = part.clamp(Ease::MIN_INFLUENCE, 1.0);
                Ease::new(up * way(d) / (part * long), part)
            };
            [ease(a[0], a[1]), ease(1.0 - b[0], 1.0 - b[1])]
        });
        let eased: Vec<[Ease; 2]> = eased.collect();
        if !eased.iter().flatten().all(Ease::is_valid) {
            continue;
        }
        out[i].out_interp = Interp::Bezier;
        out[i].out_ease = eased.iter().map(|e| e[0]).collect();
        out[i + 1].in_interp = Interp::Bezier;
        out[i + 1].in_ease = eased.iter().map(|e| e[1]).collect();
    }
    for k in out {
        prop.set_key(k);
    }
    if apart {
        let whole = span([&prop])?;
        return Some(times.baked(like, |t| value_at(&prop, t), whole));
    }
    Some(prop)
}

/// Whether the dimensions of a keyframe have curves of their own.
fn differ(key: &Json) -> bool {
    ["o", "i"].iter().any(|side| {
        let one = handle(key, side, 0);
        (1..3).any(|d| handle(key, side, d) != one)
    })
}

impl<'a> Reader<'a> {
    /// What a property has: in files with slots that may be written elsewhere.
    pub fn slot(&self, node: &'a Json) -> &'a Json {
        let named = node.get("sid").and_then(Json::as_str);
        let slot = named.and_then(|id| self.slots?.get(id)?.get("p"));
        slot.unwrap_or(node)
    }

    /// The property `name` of `of`, like `like` and as `like` if it is not there.
    pub fn property(
        &mut self,
        of: &'a Json,
        name: &str,
        like: &Property,
        times: &Times,
        read: impl Fn(&Json) -> Option<Value>,
    ) -> Property {
        let Some(node) = of.get(name) else {
            return like.clone();
        };
        self.node(node, like, times, read)
    }

    pub fn node(
        &mut self,
        node: &'a Json,
        like: &Property,
        times: &Times,
        read: impl Fn(&Json) -> Option<Value>,
    ) -> Property {
        let node = self.slot(node);
        if node.get("x").is_some_and(Json::is_string) {
            self.note(What::Expression, &times.layer.name);
        }
        made(node, like, times, &read)
            .filter(|p| validate::property(p).is_ok())
            .unwrap_or_else(|| like.clone())
    }

    /// A place, which may have a property for each of its numbers. Gives those then.
    pub fn apart(&mut self, of: &'a Json, name: &str, times: &Times) -> Option<[Property; 3]> {
        let node = of.get(name)?;
        if !is_on(node, "s") {
            return None;
        }
        let zero = Property::new(Value::Scalar(0.0));
        Some(["x", "y", "z"].map(|n| self.property(node, n, &zero, times, scalar)))
    }

    /// A place as one property.
    pub fn place(&mut self, of: &'a Json, name: &str, like: &Property, times: &Times) -> Property {
        let Some([x, y, _]) = self.apart(of, name, times) else {
            return self.property(of, name, like, times, pair);
        };
        let at = |t: Time| {
            let one = |p: &Property| mish_anim::eval::scalar_at(p, t);
            Value::Vec2([one(&x), one(&y)])
        };
        match span([&x, &y]) {
            Some(keys) => times.baked(like, at, keys),
            None => Property {
                value: at(Time::ZERO),
                ..like.clone()
            },
        }
    }
}
