// SPDX-License-Identifier: GPL-3.0-only
//! What expressions do so often that it is worked out here: chance, noise and loops.

use mish_anim::value_at;
use mish_core::time::FLICKS_PER_SECOND;
use mish_core::{Property, Time, Value};

/// Well mixed bits of `v` (SplitMix64).
pub fn mix(v: u64) -> u64 {
    let v = v.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let v = (v ^ (v >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let v = (v ^ (v >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    v ^ (v >> 31)
}

pub fn mix_all(all: impl IntoIterator<Item = u64>) -> u64 {
    all.into_iter().fold(0x6D69_7368, |h, v| mix(h ^ v))
}

/// Evenly in 0..1.
pub fn unit(bits: u64) -> f64 {
    (bits >> 11) as f64 / (1u64 << 53) as f64
}

/// A smooth line that wanders between -1 and 1 and has a turn about once in 1.
fn wander(seed: u64, x: f64) -> f64 {
    let i = x.floor();
    let f = x - i;
    let at = |k: f64| unit(mix_all([seed, (i + k).to_bits()])) * 2.0 - 1.0;
    // Through random values, level at none of them: the slope is that of the neighbours.
    let [a, b, c, d] = [at(-1.0), at(0.0), at(1.0), at(2.0)];
    let v =
        b + 0.5 * f * (c - a + f * (2.0 * a - 5.0 * b + 4.0 * c - d + f * (3.0 * (b - c) + d - a)));
    v.clamp(-1.0, 1.0)
}

/// What `wiggle` adds: `octaves` lines, each twice as fast as the one before and `mult`
/// times as strong.
pub fn wiggle(seed: u64, freq: f64, octaves: f64, mult: f64, t: f64) -> f64 {
    let n = octaves.clamp(1.0, 16.0).ceil() as u64;
    let (mut sum, mut speed, mut strength) = (0.0, freq, 1.0);
    for k in 0..n {
        let s = mix_all([seed, k]);
        // Every line begins somewhere else, or all would turn at the same times.
        sum += strength * wander(s, t * speed + unit(mix(s)));
        speed *= 2.0;
        strength *= mult;
    }
    sum
}

/// Smooth noise in space, between -1 and 1, and 0 at whole numbers.
pub fn noise(p: [f64; 3]) -> f64 {
    let base = p.map(f64::floor);
    let f = [0, 1, 2].map(|i| p[i] - base[i]);
    let w = f.map(|v| v * v * v * (v * (v * 6.0 - 15.0) + 10.0));
    let mut sum = 0.0;
    for corner in 0..8u32 {
        let c = [0, 1, 2].map(|i| f64::from(corner >> i & 1));
        let at = [0, 1, 2].map(|i| (base[i] + c[i]).to_bits());
        let h = mix_all(at);
        // One of the twelve edges of a cube, as Ken Perlin has it.
        let d = [0, 1, 2].map(|i| f[i] - c[i]);
        let sign = |bit: u32, v: f64| if h >> bit & 1 == 0 { v } else { -v };
        let slope = match (h >> 8) % 3 {
            0 => sign(0, d[0]) + sign(1, d[1]),
            1 => sign(0, d[0]) + sign(1, d[2]),
            _ => sign(0, d[1]) + sign(1, d[2]),
        };
        let weight: f64 = (0..3)
            .map(|i| if c[i] == 0.0 { 1.0 - w[i] } else { w[i] })
            .product();
        sum += weight * slope;
    }
    sum.clamp(-1.0, 1.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LoopKind {
    Cycle,
    PingPong,
    Offset,
    Continue,
}

impl LoopKind {
    pub fn from_name(n: &str) -> Option<LoopKind> {
        Some(match n.to_ascii_lowercase().as_str() {
            "cycle" => LoopKind::Cycle,
            "pingpong" => LoopKind::PingPong,
            "offset" => LoopKind::Offset,
            "continue" => LoopKind::Continue,
            _ => return None,
        })
    }
}

/// How much of the animation is repeated.
#[derive(Clone, Copy, Debug)]
pub enum Part {
    /// So many keyframes from its end, 0 for all.
    Keys(usize),
    /// So much time from its end, 0 for all.
    For(Time),
}

/// The value at layer time `t` if the keys go on after the last one, or before the first.
pub fn looped(prop: &Property, t: Time, after: bool, kind: LoopKind, part: Part) -> Value {
    let plain = value_at(prop, t);
    let n = prop.keys.len();
    if n < 2 {
        return plain;
    }
    let (first, last) = (prop.keys[0].time.0, prop.keys[n - 1].time.0);
    // The part from its end that touches what is outside, and how far outside `t` is.
    let edge = if after { last } else { first };
    let out = i128::from(t.0) - i128::from(edge);
    if (after && out <= 0) || (!after && out >= 0) {
        return plain;
    }
    let far = match part {
        Part::Keys(k) if k > 0 && k < n => {
            if after {
                prop.keys[n - 1 - k].time.0
            } else {
                prop.keys[k].time.0
            }
        }
        Part::For(d) if d.0 > 0 => {
            if after {
                last.saturating_sub(d.0)
            } else {
                first.saturating_add(d.0)
            }
        }
        _ => {
            if after {
                first
            } else {
                last
            }
        }
    };
    let long = (i128::from(edge) - i128::from(far)).abs();
    if long == 0 {
        return plain;
    }
    if kind == LoopKind::Continue {
        // As fast as it is at its end.
        let h = (long / 2).min(i128::from(FLICKS_PER_SECOND / 1000)).max(1) as i64;
        let inside = Time(if after { edge - h } else { edge + h });
        let (a, b) = (
            value_at(prop, inside).components(),
            value_at(prop, Time(edge)).components(),
        );
        let k = (out.abs() as f64) / h as f64;
        let c: Vec<f64> = a.iter().zip(&b).map(|(a, b)| b + (b - a) * k).collect();
        return Value::from_components(prop.kind, &c).unwrap_or(plain);
    }
    let away = out.abs();
    let (turns, rest) = (away / long, away % long);
    // From the far end on in a cycle, back from the near end in a ping-pong.
    let back = kind == LoopKind::PingPong && turns % 2 == 0;
    let step = (if back { long - rest } else { rest }) as i64;
    let at = Time(if after { far + step } else { far - step });
    let v = value_at(prop, at);
    if kind != LoopKind::Offset {
        return v;
    }
    let (v, a, b) = (
        v.components(),
        value_at(prop, Time(far)).components(),
        value_at(prop, Time(edge)).components(),
    );
    let k = (turns + 1) as f64;
    let c: Vec<f64> = (0..v.len()).map(|i| v[i] + (b[i] - a[i]) * k).collect();
    Value::from_components(prop.kind, &c).unwrap_or(plain)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::Keyframe;

    const S: i64 = FLICKS_PER_SECOND;

    fn prop(keys: &[(f64, f64)]) -> Property {
        let mut p = Property::new(Value::Scalar(0.0));
        for (t, v) in keys {
            p.set_key(Keyframe::linear(
                Time((t * S as f64) as i64),
                Value::Scalar(*v),
                1,
            ));
        }
        p
    }

    fn at(p: &Property, t: f64, after: bool, kind: LoopKind, part: Part) -> f64 {
        match looped(p, Time((t * S as f64) as i64), after, kind, part) {
            Value::Scalar(v) => (v * 1e6).round() / 1e6,
            v => panic!("{v:?}"),
        }
    }

    #[test]
    fn loops_go_on_on_both_sides() {
        use LoopKind::*;
        let p = prop(&[(1.0, 0.0), (2.0, 10.0), (3.0, 30.0)]);
        let all = Part::Keys(0);
        for (t, kind, part, want) in [
            (2.5, Cycle, all, 20.0),
            (3.0, Cycle, all, 30.0),
            (3.5, Cycle, all, 5.0),
            (6.5, Cycle, all, 20.0),
            (3.5, Cycle, Part::Keys(1), 20.0),
            (3.5, Cycle, Part::For(Time(S / 2)), 20.0),
            (3.5, PingPong, all, 20.0),
            (5.5, PingPong, all, 5.0),
            (3.5, Offset, all, 35.0),
            (5.5, Offset, all, 65.0),
            (3.5, Continue, all, 40.0),
        ] {
            assert_eq!(at(&p, t, true, kind, part), want, "{t} {kind:?} {part:?}");
        }
        for (t, kind, part, want) in [
            (1.5, Cycle, all, 5.0),
            (0.5, Cycle, all, 20.0),
            (0.5, PingPong, all, 5.0),
            (0.5, Offset, all, -10.0),
            (0.5, Continue, all, -5.0),
            (0.5, Cycle, Part::Keys(1), 5.0),
        ] {
            assert_eq!(at(&p, t, false, kind, part), want, "{t} {kind:?} {part:?}");
        }
        assert_eq!(at(&prop(&[(1.0, 7.0)]), 9.0, true, Cycle, all), 7.0);
        looped(&p, Time(i64::MAX), true, Offset, all);
        looped(&p, Time(i64::MIN), false, PingPong, all);
    }

    #[test]
    fn a_wiggle_is_smooth_within_its_bounds_and_as_fast_as_asked() {
        for seed in 0..20 {
            let v: Vec<f64> = (0..20_000)
                .map(|i| wiggle(seed, 2.0, 1.0, 0.5, f64::from(i) / 1000.0))
                .collect();
            assert!(v.iter().all(|v| v.abs() <= 1.0));
            assert!(v.windows(2).all(|w| (w[0] - w[1]).abs() < 0.012));
            let far = v.iter().fold(0.0f64, |m, v| m.max(v.abs()));
            assert!(far > 0.6, "{far}");
            let turns = v
                .windows(3)
                .filter(|w| (w[1] > w[0]) != (w[2] > w[1]))
                .count();
            // Twice a second for 20 seconds.
            assert!((18..=45).contains(&turns), "{turns}");
        }
    }

    #[test]
    fn noise_is_smooth_and_bounded() {
        let mut far = 0.0f64;
        for i in 0..20_000 {
            let x = f64::from(i) * 0.013;
            let v = noise([x, x * 0.7, 3.3]);
            let next = noise([x + 1e-4, x * 0.7, 3.3]);
            assert!((v - next).abs() < 1e-3);
            far = far.max(v.abs());
        }
        assert!(far > 0.5 && far <= 1.0, "{far}");
        assert_eq!(noise([4.0, -2.0, 7.0]), 0.0);
        noise([f64::MAX, f64::MIN, 1e300]);
    }
}
