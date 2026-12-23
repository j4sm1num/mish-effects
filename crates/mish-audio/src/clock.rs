// SPDX-License-Identifier: GPL-3.0-only
//! The master clock: the sound card decides what time it is.
//!
//! The device asks for buffers; each callback says which mix sample its buffer starts with
//! and when that buffer reaches the speakers (callback time plus output latency). Between
//! callbacks the clock extrapolates at the nominal rate, and every callback snaps it back
//! to what the device really consumed. Video asks the clock which composition time is
//! being heard and shows that frame, so picture follows sound and a sound card whose
//! crystal runs 0.1 % fast cannot pull them apart over any length of playback.

use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

/// Where "now" comes from. Tests drive it by hand.
pub trait TimeSource: Send + Sync {
    fn now(&self) -> Duration;
}

/// Monotonic system time since the clock was made.
#[derive(Debug)]
pub struct SystemTime(Instant);

impl Default for SystemTime {
    fn default() -> SystemTime {
        SystemTime(Instant::now())
    }
}

impl TimeSource for SystemTime {
    fn now(&self) -> Duration {
        self.0.elapsed()
    }
}

#[derive(Clone, Copy, Debug)]
struct Anchor {
    /// Mix sample that starts the buffer most recently handed to the device.
    first: i64,
    /// Samples in that buffer.
    len: u64,
    /// When that first sample is heard.
    heard_at: Duration,
}

pub struct Clock {
    rate: u32,
    time: Box<dyn TimeSource>,
    anchor: Mutex<Option<Anchor>>,
    running: AtomicBool,
}

impl std::fmt::Debug for Clock {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Clock")
            .field("rate", &self.rate)
            .field("running", &self.running.load(Ordering::Relaxed))
            .finish()
    }
}

impl Clock {
    pub fn new(rate: u32, time: Box<dyn TimeSource>) -> Clock {
        Clock {
            rate,
            time,
            anchor: Mutex::new(None),
            running: AtomicBool::new(false),
        }
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn now(&self) -> Duration {
        self.time.now()
    }

    /// Called by the device callback: the buffer it is filling starts with mix sample
    /// `first`, holds `len` samples and will be heard `latency` from now.
    pub fn buffer(&self, first: i64, len: u64, latency: Duration) {
        let heard_at = self.time.now() + latency;
        if let Ok(mut a) = self.anchor.lock() {
            *a = Some(Anchor {
                first,
                len,
                heard_at,
            });
        }
        self.running.store(true, Ordering::Release);
    }

    pub fn stop(&self) {
        self.running.store(false, Ordering::Release);
        if let Ok(mut a) = self.anchor.lock() {
            *a = None;
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::Acquire)
    }

    /// How long ago the device should have asked for more: it plays what it has and then
    /// asks again. Zero while it keeps up, and before the first callback.
    pub fn silent_for(&self) -> Duration {
        let Some(a) = self.anchor.lock().ok().and_then(|a| *a) else {
            return Duration::ZERO;
        };
        let played = Duration::from_secs_f64(a.len as f64 / f64::from(self.rate.max(1)));
        self.time.now().saturating_sub(a.heard_at + played)
    }

    /// The mix sample being heard now, in fractions of a sample. `None` before the first
    /// callback.
    pub fn heard(&self) -> Option<f64> {
        let a = (*self.anchor.lock().ok()?)?;
        let now = self.time.now();
        let dt = now.as_secs_f64() - a.heard_at.as_secs_f64();
        // Never run ahead of what the device was given (a stalled device stops the clock).
        let ahead = (dt * f64::from(self.rate)).min(a.len as f64);
        Some(a.first as f64 + ahead)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::AtomicU64;

    /// Time set by hand, in nanoseconds.
    #[derive(Clone, Default)]
    struct Manual(Arc<AtomicU64>);

    impl TimeSource for Manual {
        fn now(&self) -> Duration {
            Duration::from_nanos(self.0.load(Ordering::SeqCst))
        }
    }

    impl Manual {
        fn set(&self, secs: f64) {
            self.0.store((secs * 1e9) as u64, Ordering::SeqCst);
        }
    }

    /// Ten minutes against a sound card whose crystal runs 0.1 % fast, with callback
    /// jitter. The frame the clock picks must match the sound being heard within half a
    /// frame at 60 fps; a clock that trusts the wall clock instead drifts by 0.6 s.
    #[test]
    fn video_follows_the_device_for_ten_minutes() {
        let nominal = 48_000.0;
        let device = nominal * 1.001;
        let buffer = 512u64;
        let latency = 0.020;
        let fps = 60.0;
        let t = Manual::default();
        let clock = Clock::new(48_000, Box::new(t.clone()));
        let mut rng = 0x1234_5678u64;
        let mut jitter = || {
            rng ^= rng << 13;
            rng ^= rng >> 7;
            rng ^= rng << 17;
            (rng % 2000) as f64 * 1e-6
        };
        let start = 1.0;
        let mut worst: f64 = 0.0;
        let mut worst_naive: f64 = 0.0;
        let mut k = 0u64;
        // Truth: sample s is heard at start + latency + s / device.
        loop {
            let ideal = start + (k * buffer) as f64 / device;
            if ideal > start + 600.0 {
                break;
            }
            let cb = ideal + jitter();
            t.set(cb);
            // The callback measures latency from its own (late) wake-up to the DAC time.
            let dac = start + latency + (k * buffer) as f64 / device;
            clock.buffer(
                (k * buffer) as i64,
                buffer,
                Duration::from_secs_f64(dac - cb),
            );
            // Video asks a few times per buffer.
            for q in 0..3 {
                let now = cb + f64::from(q) * 0.003;
                t.set(now);
                let truth = (now - start - latency) * device;
                let shown = clock.heard().unwrap();
                worst = worst.max((shown - truth).abs() / nominal);
                let naive = (now - start - latency) * nominal;
                worst_naive = worst_naive.max((naive - truth).abs() / nominal);
            }
            k += 1;
        }
        let half_frame = 0.5 / fps;
        assert!(worst < half_frame, "clock error {worst} s");
        assert!(
            worst_naive > half_frame,
            "the wall clock would have drifted"
        );
        println!(
            "10 min, device 0.1 % fast: video vs sound off by at most {:.3} ms (wall clock would be {:.0} ms)",
            worst * 1000.0,
            worst_naive * 1000.0
        );
    }

    #[test]
    fn a_stalled_device_stops_the_clock() {
        let t = Manual::default();
        let c = Clock::new(48_000, Box::new(t.clone()));
        assert!(c.heard().is_none());
        t.set(1.0);
        c.buffer(48_000, 480, Duration::from_millis(10));
        t.set(5.0);
        assert_eq!(c.heard(), Some(48_480.0));
        // Ten milliseconds until it is heard, and ten of sound.
        assert_eq!(c.silent_for(), Duration::from_millis(3980));
        c.buffer(48_480, 480, Duration::from_millis(10));
        assert_eq!(c.silent_for(), Duration::ZERO);
    }
}
