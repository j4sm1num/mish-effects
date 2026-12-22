// SPDX-License-Identifier: GPL-3.0-only
//! Property values at a time.
//!
//! Keyframe times are in layer time (see [`crate::time`]). Rules:
//! - before the first key: its value; after the last: its value;
//! - numeric non-spatial properties: one temporal curve per dimension;
//! - spatial properties (position, anchor point): one temporal curve along the motion path,
//!   measured by arc length, so the speed in the Graph Editor is the speed in space;
//! - roving keys (spatial only) take their time from that curve: the run of keys between two
//!   ordinary keys moves at one continuous speed;
//! - paths morph vertex by vertex when the vertex count matches, otherwise hold;
//! - text, menus and layer references always hold.

use crate::curve::{self, Side};
use crate::spatial::{Path, Segment, V3, len};
use mish_core::value::{BezierPath, Gradient, GradientStop};
use mish_core::{Ease, Interp, Keyframe, Property, Time, Value, ValueKind};

/// Influence used for auto-Bezier keys (one sixth of the segment).
const AUTO_INFLUENCE: f64 = 1.0 / 6.0;

pub fn value_at(prop: &Property, t: Time) -> Value {
    let keys = &prop.keys;
    let n = keys.len();
    if n == 0 {
        return prop.value.clone();
    }
    if n == 1 || t <= keys[0].time {
        return keys[0].value.clone();
    }
    if t >= keys[n - 1].time {
        return keys[n - 1].value.clone();
    }
    if prop.spatial
        && let Some((p, _)) = spatial_at(prop, t)
    {
        return match prop.kind {
            ValueKind::Vec2 => Value::Vec2([p[0], p[1]]),
            _ => Value::Vec3(p),
        };
    }
    // Segment i..i+1 holding t.
    let i = keys
        .iter()
        .rposition(|k| k.time <= t)
        .unwrap_or(0)
        .min(n - 2);
    let (k0, k1) = (&keys[i], &keys[i + 1]);
    let dur = secs(k1.time.0 - k0.time.0);
    let x = secs(t.0 - k0.time.0);
    match prop.kind {
        ValueKind::Scalar | ValueKind::Vec2 | ValueKind::Vec3 | ValueKind::Color => {
            let a = k0.value.components();
            let b = k1.value.components();
            let c: Vec<f64> = (0..a.len())
                .map(|d| {
                    let (out, inn) = sides(prop, i, d);
                    curve::segment(a[d], b[d], dur, x, out, inn)
                })
                .collect();
            Value::from_components(prop.kind, &c).unwrap_or_else(|| k0.value.clone())
        }
        ValueKind::Path => match (&k0.value, &k1.value) {
            (Value::Path(a), Value::Path(b)) if morphable(a, b) => {
                let (out, inn) = sides(prop, i, 0);
                let f = curve::segment(0.0, 1.0, dur, x, out, inn);
                Value::Path(lerp_path(a, b, f))
            }
            _ => k0.value.clone(),
        },
        ValueKind::Gradient => match (&k0.value, &k1.value) {
            (Value::Gradient(a), Value::Gradient(b)) => {
                let (out, inn) = sides(prop, i, 0);
                let f = curve::segment(0.0, 1.0, dur, x, out, inn);
                Value::Gradient(lerp_gradient(a, b, f))
            }
            _ => k0.value.clone(),
        },
        ValueKind::Text | ValueKind::Enum | ValueKind::Layer => k0.value.clone(),
    }
}

/// Scalar value, or 0 for non-numeric properties.
pub fn scalar_at(prop: &Property, t: Time) -> f64 {
    value_at(prop, t)
        .components()
        .first()
        .copied()
        .unwrap_or(0.0)
}

/// Up to three components, missing ones 0.
pub fn vec3_at(prop: &Property, t: Time) -> V3 {
    let c = value_at(prop, t).components();
    [0, 1, 2].map(|i| c.get(i).copied().unwrap_or(0.0))
}

fn secs(flicks: i64) -> f64 {
    Time(flicks).as_seconds_f64()
}

fn morphable(a: &BezierPath, b: &BezierPath) -> bool {
    a.closed == b.closed
        && a.vertices.is_empty() == b.vertices.is_empty()
        && a.is_well_formed()
        && b.is_well_formed()
}

/// The same path with more vertices, `n` in all: its longest segments are divided, which
/// does not change its form. A path of one vertex gets copies of it.
fn with_vertices(p: &BezierPath, n: usize) -> BezierPath {
    let mut p = p.clone();
    let add = |a: [f64; 2], b: [f64; 2]| [a[0] + b[0], a[1] + b[1]];
    let half = |a: [f64; 2], b: [f64; 2]| [(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0];
    let less = |a: [f64; 2], b: [f64; 2]| [a[0] - b[0], a[1] - b[1]];
    // The corners of segment `i`, which ends at the next vertex.
    let segment = |p: &BezierPath, i: usize| {
        let j = (i + 1) % p.vertices.len();
        let (a, d) = (p.vertices[i], p.vertices[j]);
        [a, add(a, p.out_tangents[i]), add(d, p.in_tangents[j]), d]
    };
    let long = |c: [[f64; 2]; 4]| -> f64 {
        let side = |w: &[[f64; 2]]| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        c.windows(2).map(side).sum()
    };
    while p.vertices.len() < n {
        let count = p.vertices.len() - usize::from(!p.closed);
        let longest = (0..count)
            .map(|i| (i, long(segment(&p, i))))
            .max_by(|a, b| a.1.total_cmp(&b.1).then(b.0.cmp(&a.0)));
        let Some((i, _)) = longest else {
            // One vertex of an open path.
            p.vertices.push(p.vertices[0]);
            p.in_tangents.push([0.0; 2]);
            p.out_tangents.push([0.0; 2]);
            if let Some(f) = p.feather.first().copied() {
                p.feather.push(f);
            }
            continue;
        };
        // De Casteljau in the middle.
        let [a, b, c, d] = segment(&p, i);
        let (ab, bc, cd) = (half(a, b), half(b, c), half(c, d));
        let (abc, bcd) = (half(ab, bc), half(bc, cd));
        let m = half(abc, bcd);
        let j = (i + 1) % p.vertices.len();
        if !p.feather.is_empty() {
            let f = p.feather_between(i, j, 0.5);
            p.feather.insert(i + 1, f);
        }
        p.out_tangents[i] = less(ab, a);
        p.in_tangents[j] = less(cd, d);
        p.vertices.insert(i + 1, m);
        p.in_tangents.insert(i + 1, less(abc, m));
        p.out_tangents.insert(i + 1, less(bcd, m));
    }
    p
}

/// Between two gradients: both have a stop wherever one of them has one.
fn lerp_gradient(a: &Gradient, b: &Gradient, f: f64) -> Gradient {
    if a.stops.len() == b.stops.len() {
        // The usual case: the stops themselves move and change colour.
        let mix = |x: f64, y: f64| x + (y - x) * f;
        let mut last = f64::NEG_INFINITY;
        let stops = a.stops.iter().zip(&b.stops).map(|(p, q)| {
            // An ease that overshoots must not carry one stop past another.
            last = last.max(mix(p.at, q.at));
            GradientStop {
                at: last,
                color: [0, 1, 2, 3].map(|i| mix(p.color[i], q.color[i])),
            }
        });
        return Gradient {
            stops: stops.collect(),
        };
    }
    let mut places: Vec<f64> = a.stops.iter().chain(&b.stops).map(|s| s.at).collect();
    places.sort_by(f64::total_cmp);
    places.dedup();
    let stops = places.into_iter().map(|at| {
        let (p, q) = (a.color_at(at), b.color_at(at));
        GradientStop {
            at,
            color: [0, 1, 2, 3].map(|i| p[i] + (q[i] - p[i]) * f),
        }
    });
    Gradient {
        stops: stops.collect(),
    }
}

fn lerp_path(a: &BezierPath, b: &BezierPath, f: f64) -> BezierPath {
    // Vertices may have been added or removed between the keyframes.
    let n = a.vertices.len().max(b.vertices.len());
    if a.vertices.len() != b.vertices.len() {
        return lerp_path(&with_vertices(a, n), &with_vertices(b, n), f);
    }
    let mix = |x: &[[f64; 2]], y: &[[f64; 2]]| -> Vec<[f64; 2]> {
        x.iter()
            .zip(y)
            .map(|(p, q)| [p[0] + (q[0] - p[0]) * f, p[1] + (q[1] - p[1]) * f])
            .collect()
    };
    BezierPath {
        vertices: mix(&a.vertices, &b.vertices),
        in_tangents: mix(&a.in_tangents, &b.in_tangents),
        out_tangents: mix(&a.out_tangents, &b.out_tangents),
        closed: a.closed,
        feather: match a.feather.is_empty() && b.feather.is_empty() {
            true => Vec::new(),
            false => (0..n)
                .map(|i| a.feather_at(i) + (b.feather_at(i) - a.feather_at(i)) * f)
                .collect(),
        },
    }
}

/// Temporal sides of segment `i..i+1` for dimension `d`, with auto-Bezier resolved.
fn sides(prop: &Property, i: usize, d: usize) -> (Side, Side) {
    let k0 = &prop.keys[i];
    let k1 = &prop.keys[i + 1];
    let out = side(k0, &k0.out_ease, k0.out_interp, d, || {
        auto_speed(prop, i, d)
    });
    let inn = side(k1, &k1.in_ease, k1.in_interp, d, || {
        auto_speed(prop, i + 1, d)
    });
    (out, inn)
}

fn side(k: &Keyframe, ease: &[Ease], interp: Interp, d: usize, auto: impl FnOnce() -> f64) -> Side {
    let ease = if k.auto_bezier && interp == Interp::Bezier {
        Ease::new(auto(), AUTO_INFLUENCE)
    } else {
        ease.get(d)
            .or_else(|| ease.first())
            .copied()
            .unwrap_or_default()
    };
    Side { interp, ease }
}

/// Auto-Bezier speed of key `i` in dimension `d`: the slope through its neighbours,
/// or the slope of the only neighbouring segment at the ends.
fn auto_speed(prop: &Property, i: usize, d: usize) -> f64 {
    let keys = &prop.keys;
    let n = keys.len();
    if n < 2 {
        return 0.0;
    }
    let (a, b) = (i.saturating_sub(1), (i + 1).min(n - 1));
    let dt = secs(keys[b].time.0 - keys[a].time.0);
    if dt <= 0.0 {
        return 0.0;
    }
    let comp = |k: &Keyframe| k.value.components().get(d).copied().unwrap_or(0.0);
    (comp(&keys[b]) - comp(&keys[a])) / dt
}

fn point(v: &Value) -> V3 {
    let c = v.components();
    [0, 1, 2].map(|i| c.get(i).copied().unwrap_or(0.0))
}

/// Spatial tangents of key `i`, with spatial auto-Bezier resolved (Catmull-Rom style).
fn tangents(prop: &Property, i: usize) -> (V3, V3) {
    let k = &prop.keys[i];
    if !k.spatial_auto {
        return (k.spatial_in, k.spatial_out);
    }
    let n = prop.keys.len();
    let prev = point(&prop.keys[i.saturating_sub(1)].value);
    let next = point(&prop.keys[(i + 1).min(n - 1)].value);
    let out = [0, 1, 2].map(|j| (next[j] - prev[j]) / 6.0);
    (out.map(|v| -v), out)
}

fn is_anchor(prop: &Property, i: usize) -> bool {
    i == 0 || i + 1 == prop.keys.len() || !prop.keys[i].roving
}

fn path_between(prop: &Property, a: usize, b: usize) -> Path {
    Path::new(
        (a..b)
            .map(|i| {
                let (_, out) = tangents(prop, i);
                let (inn, _) = tangents(prop, i + 1);
                Segment::new(
                    point(&prop.keys[i].value),
                    out,
                    inn,
                    point(&prop.keys[i + 1].value),
                )
            })
            .collect(),
    )
}

/// Anchors (non-roving keys) around key span holding `t`.
fn anchors_around(prop: &Property, t: Time) -> (usize, usize) {
    let n = prop.keys.len();
    let i = prop
        .keys
        .iter()
        .rposition(|k| k.time <= t)
        .unwrap_or(0)
        .min(n - 2);
    let a = (0..=i).rev().find(|j| is_anchor(prop, *j)).unwrap_or(0);
    let b = (i + 1..n).find(|j| is_anchor(prop, *j)).unwrap_or(n - 1);
    (a, b)
}

/// Arc-length speed of an auto-Bezier spatial key.
fn auto_path_speed(prop: &Property, i: usize) -> f64 {
    let n = prop.keys.len();
    let (a, b) = (i.saturating_sub(1), (i + 1).min(n - 1));
    let dt = secs(prop.keys[b].time.0 - prop.keys[a].time.0);
    if dt <= 0.0 {
        0.0
    } else {
        path_between(prop, a, b).total() / dt
    }
}

fn span_sides(prop: &Property, a: usize, b: usize) -> (Side, Side) {
    let ka = &prop.keys[a];
    let kb = &prop.keys[b];
    let out = side(ka, &ka.out_ease, ka.out_interp, 0, || {
        auto_path_speed(prop, a)
    });
    let inn = side(kb, &kb.in_ease, kb.in_interp, 0, || {
        auto_path_speed(prop, b)
    });
    (out, inn)
}

/// Position and path direction of a spatial property at `t` (inside its key range).
pub fn spatial_at(prop: &Property, t: Time) -> Option<(V3, V3)> {
    let n = prop.keys.len();
    if !prop.spatial || n < 2 {
        return None;
    }
    let t = t.clamp(prop.keys[0].time, prop.keys[n - 1].time);
    let (a, b) = anchors_around(prop, t);
    let path = path_between(prop, a, b);
    let (out, inn) = span_sides(prop, a, b);
    let dur = secs(prop.keys[b].time.0 - prop.keys[a].time.0);
    let s = curve::segment(
        0.0,
        path.total(),
        dur,
        secs(t.0 - prop.keys[a].time.0),
        out,
        inn,
    );
    let (p, dir) = path.at_length(s);
    // At the very ends of a span the direction comes from the path, even at rest.
    let dir = if len(dir) > 0.0 {
        dir
    } else {
        path.at_length(path.total() * 0.5).1
    };
    Some((p, dir))
}

/// The time at which each key is reached. Equal to the stored time except for roving keys.
pub fn key_times(prop: &Property) -> Vec<Time> {
    let n = prop.keys.len();
    let mut out: Vec<Time> = prop.keys.iter().map(|k| k.time).collect();
    if !prop.spatial || n < 3 {
        return out;
    }
    let mut a = 0;
    while a + 1 < n {
        let b = (a + 1..n).find(|j| is_anchor(prop, *j)).unwrap_or(n - 1);
        if b > a + 1 {
            let path = path_between(prop, a, b);
            let (so, si) = span_sides(prop, a, b);
            let (ta, tb) = (prop.keys[a].time.0, prop.keys[b].time.0);
            let dur = secs(tb - ta);
            for (j, slot) in out.iter_mut().enumerate().take(b).skip(a + 1) {
                let target = path.cum[j - a];
                // Bisection on time: the curve may overshoot, any crossing is acceptable.
                let (mut lo, mut hi) = (ta, tb);
                while hi - lo > 1 {
                    let mid = lo + (hi - lo) / 2;
                    if curve::segment(0.0, path.total(), dur, secs(mid - ta), so, si) < target {
                        lo = mid;
                    } else {
                        hi = mid;
                    }
                }
                *slot = Time(hi);
            }
            // Keep times strictly increasing even when lengths are zero.
            for j in a + 1..b {
                let min = out[j - 1].0 + 1;
                if out[j].0 < min {
                    out[j] = Time(min);
                }
            }
        }
        a = b;
    }
    out
}

/// The temporal sides of the segment from key `i` to key `i + 1`, auto Bezier resolved:
/// of dimension `d` for ordinary properties, along the path for spatial ones (where the
/// segment is taken on its own, as when neither key roves).
pub fn segment_sides(prop: &Property, i: usize, d: usize) -> (Side, Side) {
    if prop.spatial {
        span_sides(prop, i, i + 1)
    } else {
        sides(prop, i, d)
    }
}

/// Rate of change at layer time `t`, in value units per second of layer time: of
/// dimension `d`, or along the motion path for spatial properties. On a key, `after`
/// picks the segment that starts there, otherwise the one that ends there. Before the
/// first key and after the last nothing changes.
pub fn speed_at(prop: &Property, t: Time, d: usize, after: bool) -> f64 {
    let keys = &prop.keys;
    let n = keys.len();
    if n < 2 {
        return 0.0;
    }
    let i = if after {
        keys.iter().rposition(|k| k.time <= t)
    } else {
        keys.iter().rposition(|k| k.time < t)
    };
    let Some(i) = i.filter(|i| *i + 1 < n) else {
        return 0.0;
    };
    if prop.spatial && matches!(prop.kind, ValueKind::Vec2 | ValueKind::Vec3) {
        let a = (0..=i).rev().find(|j| is_anchor(prop, *j)).unwrap_or(0);
        let b = (i + 1..n).find(|j| is_anchor(prop, *j)).unwrap_or(n - 1);
        let path = path_between(prop, a, b);
        let (out, inn) = span_sides(prop, a, b);
        let dur = secs(keys[b].time.0 - keys[a].time.0);
        return curve::segment_speed(0.0, path.total(), dur, secs(t.0 - keys[a].time.0), out, inn);
    }
    let comp = |k: &Keyframe| k.value.components().get(d).copied().unwrap_or(0.0);
    let (out, inn) = sides(prop, i, d);
    let dur = secs(keys[i + 1].time.0 - keys[i].time.0);
    curve::segment_speed(
        comp(&keys[i]),
        comp(&keys[i + 1]),
        dur,
        secs(t.0 - keys[i].time.0),
        out,
        inn,
    )
}

/// Length of the motion path between spatial keys `i` and `i + 1`.
pub fn segment_length(prop: &Property, i: usize) -> f64 {
    if i + 1 >= prop.keys.len() {
        return 0.0;
    }
    path_between(prop, i, i + 1).total()
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::Keyframe;

    #[test]
    fn speed_follows_the_segments() {
        // Linear: the slope; eased into the second key: slows to zero there.
        let mut p = Property::new(Value::Scalar(0.0));
        p.set_key(key(0, Value::Scalar(0.0)));
        p.set_key(key(2 * S, Value::Scalar(100.0)));
        p.set_key(key(3 * S, Value::Scalar(100.0)));
        assert!((speed_at(&p, Time(S), 0, true) - 50.0).abs() < 1e-6);
        assert_eq!(speed_at(&p, Time(-S), 0, true), 0.0);
        assert_eq!(speed_at(&p, Time(9 * S), 0, true), 0.0);
        // On the middle key: 50 coming in, 0 going out.
        assert!((speed_at(&p, Time(2 * S), 0, false) - 50.0).abs() < 1e-3);
        assert!(speed_at(&p, Time(2 * S), 0, true).abs() < 1e-3);
        let mut k = p.keys[1].clone();
        k.in_interp = Interp::Bezier;
        k.in_ease = vec![Ease::new(0.0, 1.0 / 3.0)];
        p.set_key(k);
        assert!(speed_at(&p, Time(2 * S), 0, false).abs() < 1e-3);
        let (_, inn) = segment_sides(&p, 0, 0);
        assert_eq!(inn.ease, Ease::new(0.0, 1.0 / 3.0));
        // Spatial: speed along the path, 100 px in 2 s.
        let mut q = Property::spatial(Value::Vec2([0.0, 0.0]));
        q.set_key(key(0, Value::Vec2([0.0, 0.0])));
        q.set_key(key(2 * S, Value::Vec2([60.0, 80.0])));
        assert!((speed_at(&q, Time(S), 0, true) - 50.0).abs() < 1e-3);
        assert!((segment_length(&q, 0) - 100.0).abs() < 1e-6);
    }

    const S: i64 = mish_core::time::FLICKS_PER_SECOND;

    fn key(t: i64, v: Value) -> Keyframe {
        let dims = mish_core::property::temporal_dims(v.kind(), false);
        Keyframe::linear(Time(t), v, dims)
    }

    #[test]
    fn scalar_linear_and_clamped_ends() {
        let mut p = Property::new(Value::Scalar(5.0));
        assert_eq!(value_at(&p, Time(0)), Value::Scalar(5.0));
        p.set_key(key(S, Value::Scalar(0.0)));
        p.set_key(key(3 * S, Value::Scalar(100.0)));
        assert_eq!(scalar_at(&p, Time(0)), 0.0);
        assert!((scalar_at(&p, Time(2 * S)) - 50.0).abs() < 1e-9);
        assert_eq!(scalar_at(&p, Time(10 * S)), 100.0);
    }

    #[test]
    fn color_interpolates_per_channel() {
        let mut p = Property::new(Value::Color([0.0; 4]));
        p.set_key(key(0, Value::Color([0.0, 0.0, 0.0, 1.0])));
        p.set_key(key(S, Value::Color([1.0, 0.5, 0.0, 1.0])));
        assert_eq!(
            value_at(&p, Time(S / 2)),
            Value::Color([0.5, 0.25, 0.0, 1.0])
        );
    }

    #[test]
    fn text_holds() {
        let mut p = Property::new(Value::Text(String::new()));
        p.set_key(key(0, Value::Text("a".into())));
        p.set_key(key(S, Value::Text("b".into())));
        assert_eq!(value_at(&p, Time(S - 1)), Value::Text("a".into()));
        assert_eq!(value_at(&p, Time(S)), Value::Text("b".into()));
    }

    fn spatial_key(t: i64, p: V3) -> Keyframe {
        Keyframe::linear(Time(t), Value::Vec3(p), 1)
    }

    #[test]
    fn spatial_linear_is_constant_speed_on_a_curve() {
        let mut p = Property::spatial(Value::Vec3([0.0; 3]));
        let mut k0 = spatial_key(0, [0.0, 0.0, 0.0]);
        k0.spatial_out = [0.0, 300.0, 0.0];
        let mut k1 = spatial_key(S, [300.0, 0.0, 0.0]);
        k1.spatial_in = [0.0, 300.0, 0.0];
        p.set_key(k0);
        p.set_key(k1);
        let pts: Vec<V3> = (0..=20).map(|i| vec3_at(&p, Time(S * i / 20))).collect();
        let steps: Vec<f64> = pts
            .windows(2)
            .map(|w| len([w[1][0] - w[0][0], w[1][1] - w[0][1], w[1][2] - w[0][2]]))
            .collect();
        let (min, max) = steps
            .iter()
            .fold((f64::MAX, 0.0f64), |(a, b), s| (a.min(*s), b.max(*s)));
        // Chords of equal arcs differ a little where curvature changes; 1 % is plenty.
        assert!(max / min < 1.01, "steps {steps:?}");
    }

    #[test]
    fn roving_keys_get_times_by_distance() {
        let mut p = Property::spatial(Value::Vec3([0.0; 3]));
        p.set_key(spatial_key(0, [0.0, 0.0, 0.0]));
        let mut r = spatial_key(S / 10, [100.0, 0.0, 0.0]);
        r.roving = true;
        p.set_key(r);
        p.set_key(spatial_key(S, [400.0, 0.0, 0.0]));
        let times = key_times(&p);
        // 100 of 400 units along a linear span: a quarter of the time.
        assert!((times[1].0 - S / 4).abs() <= 2, "{:?}", times);
        assert!((vec3_at(&p, Time(S / 4))[0] - 100.0).abs() < 1e-3);
    }

    fn bezier(points: &[[f64; 2]], closed: bool) -> BezierPath {
        BezierPath {
            vertices: points.to_vec(),
            in_tangents: vec![[-5.0, 2.0]; points.len()],
            out_tangents: vec![[5.0, -2.0]; points.len()],
            closed,
            feather: Vec::new(),
        }
    }

    /// A point of the path at `u`, counted in segments.
    fn point(p: &BezierPath, u: f64) -> [f64; 2] {
        let n = p.vertices.len();
        let i = (u.floor() as usize).min(if p.closed { n - 1 } else { n - 2 });
        let (t, j) = (u - i as f64, (i + 1) % n);
        [0, 1].map(|d| {
            let (a, e) = (p.vertices[i][d], p.vertices[j][d]);
            let (b, c) = (a + p.out_tangents[i][d], e + p.in_tangents[j][d]);
            let s = 1.0 - t;
            s * s * s * a + 3.0 * s * s * t * b + 3.0 * s * t * t * c + t * t * t * e
        })
    }

    #[test]
    fn paths_morph_when_vertices_were_added() {
        let three = bezier(&[[0.0, 0.0], [100.0, 0.0], [50.0, 80.0]], true);
        let more = with_vertices(&three, 7);
        assert_eq!(more.vertices.len(), 7);
        assert!(more.is_well_formed());
        // Every place on the new one is on the old one.
        let near = |p: [f64; 2]| {
            let far = |u: usize| {
                let q = point(&three, u as f64 / 1000.0);
                (p[0] - q[0]).hypot(p[1] - q[1])
            };
            (0..3000).map(far).fold(f64::INFINITY, f64::min)
        };
        assert!((0..70).all(|i| near(point(&more, f64::from(i) / 10.0)) < 0.2));
        let s = mish_core::time::FLICKS_PER_SECOND;
        let square = bezier(&[[0.0, 0.0], [9.0, 0.0], [9.0, 9.0], [0.0, 9.0]], true);
        let mut p = Property::new(Value::Path(three.clone()));
        for (t, v) in [(0, three.clone()), (s, square)] {
            p.set_key(Keyframe::linear(Time(t), Value::Path(v), 1));
        }
        let Value::Path(mid) = value_at(&p, Time(s / 2)) else {
            panic!("a path");
        };
        assert_eq!(mid.vertices.len(), 4);
        // At the keyframes each has the vertices it was given.
        assert_eq!(value_at(&p, Time(0)), Value::Path(three));
        // One vertex, open and closed, and none.
        for closed in [true, false] {
            let one = with_vertices(&bezier(&[[3.0, 4.0]], closed), 3);
            assert_eq!(one.vertices.len(), 3);
        }
        let none = BezierPath::default();
        assert!(!morphable(&none, &bezier(&[[0.0; 2]], false)));
    }

    #[test]
    fn gradients_change_with_any_number_of_stops() {
        let g = |stops: &[(f64, f64)]| Gradient {
            stops: stops
                .iter()
                .map(|(at, v)| GradientStop {
                    at: *at,
                    color: [*v, *v, *v, 1.0],
                })
                .collect(),
        };
        let (two, three) = (
            g(&[(0.0, 0.0), (1.0, 1.0)]),
            g(&[(0.0, 1.0), (0.5, 0.0), (1.0, 1.0)]),
        );
        let mid = lerp_gradient(&two, &three, 0.5);
        assert_eq!(mid.stops.len(), 3);
        assert_eq!(mid.color_at(0.5)[0], 0.25);
        // Past its end an overshooting change keeps the stops in order.
        let close = g(&[(0.4, 0.0), (0.5, 1.0)]);
        assert!(lerp_gradient(&two, &close, 12.0).is_well_formed());
        assert_eq!(two.color_at(-3.0)[0], 0.0);
        assert_eq!(two.color_at(3.0)[0], 1.0);
        // Two stops at one place are a hard edge.
        let hard = g(&[(0.0, 0.0), (0.5, 0.0), (0.5, 1.0), (1.0, 1.0)]);
        assert_eq!((hard.color_at(0.49)[0], hard.color_at(0.5)[0]), (0.0, 1.0));
    }
}
