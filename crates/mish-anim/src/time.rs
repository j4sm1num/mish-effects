// SPDX-License-Identifier: GPL-3.0-only
//! Composition time, layer time and source time.
//!
//! Layer time τ is what keyframes are stored in: comp time t = start_time + τ · stretch.
//! Moving or stretching a layer therefore moves and stretches its keys with it, and a
//! reversed layer (negative stretch) plays its keys backwards.
//! Source time is the time inside the footage or nested composition: layer time, or the
//! value of Time Remap (in seconds) when it is enabled. `f64` seconds are allowed here.

use mish_core::layer::props;
use mish_core::property::path;
use mish_core::{Layer, Time};

/// Layer time at composition time `t`. Rounds toward negative infinity.
pub fn layer_time(layer: &Layer, t: Time) -> Time {
    let s = layer.stretch;
    let num = (t.0 as i128 - layer.start_time.0 as i128) * s.den as i128;
    Time(clamp_i64(num.div_euclid(s.num as i128)))
}

/// Composition time at layer time `tau`.
pub fn comp_time(layer: &Layer, tau: Time) -> Time {
    let s = layer.stretch;
    let scaled = (tau.0 as i128 * s.num as i128).div_euclid(s.den as i128);
    Time(clamp_i64(layer.start_time.0 as i128 + scaled))
}

fn clamp_i64(v: i128) -> i64 {
    v.clamp(i64::MIN as i128, i64::MAX as i128) as i64
}

/// Source time in seconds at composition time `t`.
pub fn source_seconds(layer: &Layer, t: Time) -> f64 {
    let tau = layer_time(layer, t);
    match layer.props.get(&path(&[props::TIME_REMAP])) {
        Some(remap) => crate::eval::scalar_at(remap, tau),
        None => tau.as_seconds_f64(),
    }
}

/// True if the layer is visible at composition time `t` (in point inclusive, out exclusive).
pub fn is_active(layer: &Layer, t: Time) -> bool {
    layer.in_point <= t && t < layer.out_point
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::layer::{LayerKind, Stretch};

    const S: i64 = mish_core::time::FLICKS_PER_SECOND;

    #[test]
    fn stretch_and_reverse() {
        let mut l = Layer::new("a", LayerKind::Null, Time(S), Time(5 * S));
        assert_eq!(layer_time(&l, Time(3 * S)), Time(2 * S));
        l.stretch = Stretch { num: 2, den: 1 };
        assert_eq!(layer_time(&l, Time(3 * S)), Time(S));
        l.stretch = Stretch::REVERSED;
        assert_eq!(layer_time(&l, Time(3 * S)), Time(-2 * S));
        for t in [0, 1, S / 3, 7 * S] {
            let tau = layer_time(&l, Time(t));
            assert_eq!(comp_time(&l, tau), Time(t));
        }
    }
}
