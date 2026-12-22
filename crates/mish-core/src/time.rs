// SPDX-License-Identifier: GPL-3.0-only
//! Time in integer flicks.
//!
//! One flick is 1/705 600 000 of a second. 23.976, 29.97 and 59.94 fps and the
//! 44.1/48/96 kHz audio rates all divide it exactly, so frame boundaries never drift
//! (docs/ARCHITECTURE.md). `f64` time is allowed only inside expressions and time remapping.

use serde::{Deserialize, Serialize};
use std::fmt;

/// Flicks per second.
pub const FLICKS_PER_SECOND: i64 = 705_600_000;

/// A point in time or a duration, in flicks.
#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(transparent)]
pub struct Time(pub i64);

impl Time {
    pub const ZERO: Time = Time(0);
    /// The latest time a project may hold, about 51 years; the earliest is its negative.
    /// A few such times can be added without leaving `i64`.
    pub const MAX: Time = Time(1 << 60);

    pub const fn from_flicks(flicks: i64) -> Self {
        Time(flicks)
    }

    pub const fn flicks(self) -> i64 {
        self.0
    }

    /// Whole seconds, exact.
    pub const fn from_seconds(seconds: i64) -> Self {
        Time(seconds * FLICKS_PER_SECOND)
    }

    /// Lossy conversion, for display and expressions only.
    pub fn as_seconds_f64(self) -> f64 {
        self.0 as f64 / FLICKS_PER_SECOND as f64
    }

    pub fn checked_add(self, rhs: Time) -> Option<Time> {
        self.0.checked_add(rhs.0).map(Time)
    }

    pub fn checked_sub(self, rhs: Time) -> Option<Time> {
        self.0.checked_sub(rhs.0).map(Time)
    }
}

impl fmt::Display for Time {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.6}s", self.as_seconds_f64())
    }
}

/// A frame (or sample) rate as an exact fraction `num / den` per second.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "[u32; 2]", into = "[u32; 2]")]
pub struct FrameRate {
    num: u32,
    den: u32,
}

/// Error for a frame rate with a zero numerator or denominator.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ZeroRate;

impl fmt::Display for ZeroRate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("frame rate numerator and denominator must be non-zero")
    }
}

impl std::error::Error for ZeroRate {}

impl FrameRate {
    pub const FPS_23_976: FrameRate = FrameRate {
        num: 24_000,
        den: 1001,
    };
    pub const FPS_24: FrameRate = FrameRate { num: 24, den: 1 };
    pub const FPS_25: FrameRate = FrameRate { num: 25, den: 1 };
    pub const FPS_29_97: FrameRate = FrameRate {
        num: 30_000,
        den: 1001,
    };
    pub const FPS_30: FrameRate = FrameRate { num: 30, den: 1 };
    pub const FPS_50: FrameRate = FrameRate { num: 50, den: 1 };
    pub const FPS_59_94: FrameRate = FrameRate {
        num: 60_000,
        den: 1001,
    };
    pub const FPS_60: FrameRate = FrameRate { num: 60, den: 1 };
    pub const HZ_44100: FrameRate = FrameRate {
        num: 44_100,
        den: 1,
    };
    pub const HZ_48000: FrameRate = FrameRate {
        num: 48_000,
        den: 1,
    };
    pub const HZ_96000: FrameRate = FrameRate {
        num: 96_000,
        den: 1,
    };

    pub fn new(num: u32, den: u32) -> Result<Self, ZeroRate> {
        if num == 0 || den == 0 {
            return Err(ZeroRate);
        }
        Ok(FrameRate { num, den })
    }

    pub const fn num(self) -> u32 {
        self.num
    }

    pub const fn den(self) -> u32 {
        self.den
    }

    pub fn as_f64(self) -> f64 {
        f64::from(self.num) / f64::from(self.den)
    }

    /// True when every frame boundary is a whole number of flicks.
    pub fn is_exact(self) -> bool {
        (i128::from(FLICKS_PER_SECOND) * i128::from(self.den)) % i128::from(self.num) == 0
    }

    /// Start time of `frame`. Exact for exact rates; otherwise the first whole flick
    /// inside the frame (ceiling), so that `time_to_frame` maps it back to `frame`.
    pub fn frame_to_time(self, frame: i64) -> Time {
        let n = i128::from(frame) * i128::from(FLICKS_PER_SECOND) * i128::from(self.den);
        let d = i128::from(self.num);
        Time(clamp_i64(-(-n).div_euclid(d)))
    }

    /// The frame that contains `time` (floor).
    pub fn time_to_frame(self, time: Time) -> i64 {
        let n = i128::from(time.0) * i128::from(self.num);
        let d = i128::from(FLICKS_PER_SECOND) * i128::from(self.den);
        clamp_i64(n.div_euclid(d))
    }
}

impl TryFrom<[u32; 2]> for FrameRate {
    type Error = ZeroRate;
    fn try_from([num, den]: [u32; 2]) -> Result<Self, ZeroRate> {
        FrameRate::new(num, den)
    }
}

impl From<FrameRate> for [u32; 2] {
    fn from(r: FrameRate) -> Self {
        [r.num, r.den]
    }
}

fn clamp_i64(v: i128) -> i64 {
    i64::try_from(v).unwrap_or(if v < 0 { i64::MIN } else { i64::MAX })
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const STANDARD: [FrameRate; 11] = [
        FrameRate::FPS_23_976,
        FrameRate::FPS_24,
        FrameRate::FPS_25,
        FrameRate::FPS_29_97,
        FrameRate::FPS_30,
        FrameRate::FPS_50,
        FrameRate::FPS_59_94,
        FrameRate::FPS_60,
        FrameRate::HZ_44100,
        FrameRate::HZ_48000,
        FrameRate::HZ_96000,
    ];

    #[test]
    fn standard_rates_are_exact() {
        for r in STANDARD {
            assert!(r.is_exact(), "{r:?} is not exact in flicks");
        }
    }

    #[test]
    fn known_frame_durations() {
        assert_eq!(FrameRate::FPS_23_976.frame_to_time(1), Time(29_429_400));
        assert_eq!(FrameRate::FPS_29_97.frame_to_time(1), Time(23_543_520));
        assert_eq!(FrameRate::FPS_59_94.frame_to_time(1), Time(11_771_760));
        assert_eq!(FrameRate::HZ_48000.frame_to_time(1), Time(14_700));
    }

    #[test]
    fn zero_rate_is_rejected() {
        assert_eq!(FrameRate::new(0, 1), Err(ZeroRate));
        assert_eq!(FrameRate::new(30, 0), Err(ZeroRate));
    }

    #[test]
    fn serde_roundtrip() {
        let json = serde_json::to_string(&FrameRate::FPS_29_97).unwrap();
        assert_eq!(json, "[30000,1001]");
        let back: FrameRate = serde_json::from_str(&json).unwrap();
        assert_eq!(back, FrameRate::FPS_29_97);
        assert!(serde_json::from_str::<FrameRate>("[0,1]").is_err());
    }

    proptest! {
        #[test]
        fn frame_roundtrip_is_exact(idx in 0usize..11, frame in -10_000_000i64..10_000_000) {
            let r = STANDARD[idx];
            prop_assert_eq!(r.time_to_frame(r.frame_to_time(frame)), frame);
        }

        #[test]
        fn any_time_falls_inside_its_frame(idx in 0usize..11, t in -1_000_000_000_000i64..1_000_000_000_000) {
            let r = STANDARD[idx];
            let f = r.time_to_frame(Time(t));
            prop_assert!(r.frame_to_time(f) <= Time(t));
            prop_assert!(Time(t) < r.frame_to_time(f + 1));
        }

        #[test]
        fn arbitrary_rates_roundtrip(num in 1u32..200_000, den in 1u32..2_000, frame in -100_000i64..100_000) {
            // Rounded rates must still map each frame start back to the same frame.
            let r = FrameRate::new(num, den).unwrap();
            prop_assume!(r.as_f64() <= 1_000_000.0);
            prop_assert_eq!(r.time_to_frame(r.frame_to_time(frame)), frame);
        }
    }
}
