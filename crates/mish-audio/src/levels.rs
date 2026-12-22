// SPDX-License-Identifier: GPL-3.0-only
//! Meters and waveforms.

use std::sync::atomic::{AtomicU32, Ordering};

/// Peak and RMS of the last block sent to the speakers, per channel. Written by the
/// audio thread, read by the interface without locks.
#[derive(Debug, Default)]
pub struct Meters {
    peak: [AtomicU32; 2],
    rms: [AtomicU32; 2],
}

impl Meters {
    /// Measure interleaved stereo.
    pub fn measure(&self, stereo: &[f32]) {
        let n = (stereo.len() / 2).max(1) as f32;
        for c in 0..2 {
            let (mut peak, mut sum) = (0.0f32, 0.0f32);
            for s in stereo.iter().skip(c).step_by(2) {
                peak = peak.max(s.abs());
                sum += s * s;
            }
            self.peak[c].store(peak.to_bits(), Ordering::Relaxed);
            self.rms[c].store((sum / n).sqrt().to_bits(), Ordering::Relaxed);
        }
    }

    /// Store measurements made elsewhere (the device callback, without allocating).
    pub fn store(&self, peak: [f32; 2], rms: [f32; 2]) {
        for c in 0..2 {
            self.peak[c].store(peak[c].to_bits(), Ordering::Relaxed);
            self.rms[c].store(rms[c].to_bits(), Ordering::Relaxed);
        }
    }

    /// Linear peak, left and right.
    pub fn peak(&self) -> [f32; 2] {
        [0, 1].map(|c| f32::from_bits(self.peak[c].load(Ordering::Relaxed)))
    }

    pub fn rms(&self) -> [f32; 2] {
        [0, 1].map(|c| f32::from_bits(self.rms[c].load(Ordering::Relaxed)))
    }

    /// Peak in dBFS (−∞ as `f32::NEG_INFINITY`).
    pub fn peak_db(&self) -> [f32; 2] {
        self.peak().map(|p| 20.0 * p.log10())
    }
}

/// Min/max summaries of a sound at several zoom levels, for drawing waveforms.
#[derive(Clone, Debug)]
pub struct Waveform {
    /// Samples per entry at level 0.
    bucket: usize,
    /// Level `i` has `bucket · 4^i` samples per entry: `[min L, max L, min R, max R]`.
    levels: Vec<Vec<[f32; 4]>>,
}

/// No samples yet: any sample is lower and higher.
const NONE: [f32; 4] = [
    f32::INFINITY,
    f32::NEG_INFINITY,
    f32::INFINITY,
    f32::NEG_INFINITY,
];

fn join(a: [f32; 4], e: &[f32; 4]) -> [f32; 4] {
    [
        a[0].min(e[0]),
        a[1].max(e[1]),
        a[2].min(e[2]),
        a[3].max(e[3]),
    ]
}

/// Makes a [`Waveform`] from a sound that comes in pieces, without keeping the sound.
#[derive(Clone, Debug)]
pub struct WaveformBuilder {
    bucket: usize,
    done: Vec<[f32; 4]>,
    /// The entry being filled, and how many samples it has.
    open: [f32; 4],
    filled: usize,
}

impl WaveformBuilder {
    /// `bucket` samples per entry at the finest level.
    pub fn new(bucket: usize) -> WaveformBuilder {
        WaveformBuilder {
            bucket: bucket.max(1),
            done: Vec::new(),
            open: NONE,
            filled: 0,
        }
    }

    /// The next piece: left and right samples in turn.
    pub fn push(&mut self, stereo: &[f32]) {
        for p in stereo.chunks_exact(2) {
            self.open = join(self.open, &[p[0], p[0], p[1], p[1]]);
            self.filled += 1;
            if self.filled == self.bucket {
                self.done.push(self.open);
                self.open = NONE;
                self.filled = 0;
            }
        }
    }

    /// The waveform of all pieces so far.
    pub fn waveform(&self) -> Waveform {
        let mut base = self.done.clone();
        if self.filled > 0 {
            base.push(self.open);
        }
        let mut levels = vec![base];
        while levels.last().is_some_and(|l| l.len() > 1) {
            let prev = levels.last().map(Vec::as_slice).unwrap_or(&[]);
            let next = prev.chunks(4).map(|c| c.iter().fold(NONE, join)).collect();
            levels.push(next);
        }
        Waveform {
            bucket: self.bucket,
            levels,
        }
    }
}

impl Waveform {
    pub fn build(stereo: &[f32], bucket: usize) -> Waveform {
        let mut b = WaveformBuilder::new(bucket);
        b.push(stereo);
        b.waveform()
    }

    /// `pixels` columns starting at sample `start`, `per_pixel` samples each.
    pub fn columns(&self, start: f64, per_pixel: f64, pixels: usize) -> Vec<[f32; 4]> {
        // The coarsest level whose entries are no wider than a column.
        let mut level = 0;
        while level + 1 < self.levels.len()
            && (self.bucket << (2 * (level + 1))) as f64 <= per_pixel
        {
            level += 1;
        }
        let width = (self.bucket << (2 * level)) as f64;
        let data = &self.levels[level];
        (0..pixels)
            .map(|x| {
                let a = ((start + x as f64 * per_pixel) / width).floor().max(0.0) as usize;
                let b = (((start + (x + 1) as f64 * per_pixel) / width).ceil() as usize).max(a + 1);
                data.get(a..b.min(data.len()))
                    .map_or([0.0; 4], |s| s.iter().fold(NONE, join))
            })
            .map(|e| if e[0].is_finite() { e } else { [0.0; 4] })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meters_read_full_scale_sine() {
        let m = Meters::default();
        let s: Vec<f32> = (0..4800)
            .flat_map(|i| {
                let v = (i as f32 * 0.1).sin();
                [v, 0.5 * v]
            })
            .collect();
        m.measure(&s);
        let p = m.peak();
        assert!((p[0] - 1.0).abs() < 1e-3 && (p[1] - 0.5).abs() < 1e-3);
        assert!((m.rms()[0] - std::f32::consts::FRAC_1_SQRT_2).abs() < 0.01);
        assert!((m.peak_db()[1] + 6.02).abs() < 0.02);
    }

    #[test]
    fn a_waveform_does_not_depend_on_the_pieces() {
        let sound: Vec<f32> = (0..2 * 1003).map(|i| (i as f32 * 0.37).sin()).collect();
        let whole = Waveform::build(&sound, 16);
        let mut b = WaveformBuilder::new(16);
        for piece in sound.chunks(2 * 7) {
            b.push(piece);
        }
        for per_pixel in [16.0, 100.0, 1003.0] {
            assert_eq!(
                b.waveform().columns(0.0, per_pixel, 20),
                whole.columns(0.0, per_pixel, 20)
            );
        }
    }

    #[test]
    fn waveform_keeps_peaks_at_every_zoom() {
        let mut s = vec![0.0f32; 2 * 100_000];
        s[2 * 54_321] = 0.9;
        s[2 * 77_777 + 1] = -0.8;
        let w = Waveform::build(&s, 64);
        for per_pixel in [1.0, 64.0, 1000.0, 100_000.0] {
            let cols = w.columns(0.0, per_pixel, (100_000.0 / per_pixel).ceil() as usize);
            let max_l = cols.iter().map(|c| c[1]).fold(f32::MIN, f32::max);
            let min_r = cols.iter().map(|c| c[2]).fold(f32::MAX, f32::min);
            assert_eq!(max_l, 0.9, "zoom {per_pixel}");
            assert_eq!(min_r, -0.8, "zoom {per_pixel}");
        }
    }
}
