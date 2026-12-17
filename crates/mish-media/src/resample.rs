// SPDX-License-Identifier: GPL-3.0-only
//! Sample rate conversion with exact positions.
//!
//! Output sample `j` at rate `to` sits at native position `j · from / to`, computed in
//! integers, and is the Kaiser-windowed sinc interpolation of the native samples around
//! it. Every output sample depends only on its own position, so a long stream converted
//! in independent pieces is identical to the stream converted at once: no drift and no
//! seams, which keeps audio in sync with video over any length.

/// Taps on each side of the kernel at full bandwidth.
const HALF: usize = 24;
/// Kernel table resolution: phases per native sample.
const PHASES: usize = 512;
const BETA: f64 = 9.0;

/// A conversion from one rate to another.
#[derive(Clone, Debug)]
pub struct Resampler {
    from: u32,
    to: u32,
    /// Taps on each side, in native samples.
    half: usize,
    /// `(PHASES + 1) × 2·half` kernel values; row `p` is the kernel at fractional offset
    /// `p / PHASES`.
    table: Vec<f32>,
}

fn bessel_i0(x: f64) -> f64 {
    let mut sum = 1.0;
    let mut term = 1.0;
    let q = x * x / 4.0;
    for k in 1..64 {
        term *= q / (k * k) as f64;
        sum += term;
        if term < sum * 1e-17 {
            break;
        }
    }
    sum
}

impl Resampler {
    pub fn new(from: u32, to: u32) -> Resampler {
        let from = from.max(1);
        let to = to.max(1);
        // Cut-off in units of the native Nyquist frequency.
        let fc = 0.97 * (f64::from(to) / f64::from(from)).min(1.0);
        let half = ((HALF as f64 / fc).ceil() as usize).max(1);
        let width = 2 * half;
        let mut table = vec![0.0f32; (PHASES + 1) * width];
        let i0b = bessel_i0(BETA);
        for p in 0..=PHASES {
            let frac = p as f64 / PHASES as f64;
            for k in 0..width {
                // Tap k reads native sample i - half + 1 + k for position i + frac.
                let t = frac + half as f64 - 1.0 - k as f64;
                let x = t / half as f64;
                let w = if x.abs() >= 1.0 {
                    0.0
                } else {
                    bessel_i0(BETA * (1.0 - x * x).sqrt()) / i0b
                };
                let arg = std::f64::consts::PI * fc * t;
                let sinc = if arg.abs() < 1e-12 {
                    1.0
                } else {
                    arg.sin() / arg
                };
                table[p * width + k] = (fc * sinc * w) as f32;
            }
        }
        Resampler {
            from,
            to,
            half,
            table,
        }
    }

    /// Source and target rates.
    pub fn rates(&self) -> (u32, u32) {
        (self.from, self.to)
    }

    pub fn is_identity(&self) -> bool {
        self.from == self.to
    }

    /// Native position of output sample `j`: integer part and fraction.
    fn position(&self, j: i64) -> (i64, f64) {
        let num = i128::from(j) * i128::from(self.from);
        let den = i128::from(self.to);
        let i = num.div_euclid(den);
        let r = num.rem_euclid(den);
        (i as i64, r as f64 / den as f64)
    }

    /// Native samples `[start, end)` needed for output samples `[out_start, out_start +
    /// count)`.
    pub fn span(&self, out_start: i64, count: usize) -> (i64, i64) {
        if self.is_identity() {
            return (out_start, out_start + count as i64);
        }
        let (a, _) = self.position(out_start);
        let (b, _) = self.position(out_start + count as i64);
        (a - self.half as i64 + 1, b + self.half as i64 + 1)
    }

    /// Converts interleaved stereo. `src` holds native samples from `src_start`; anything
    /// outside it counts as silence. `out` receives samples from `out_start`.
    pub fn run(&self, src: &[f32], src_start: i64, out: &mut [f32], out_start: i64) {
        let n_src = (src.len() / 2) as i64;
        let width = 2 * self.half;
        for (k, o) in out.chunks_exact_mut(2).enumerate() {
            let j = out_start + k as i64;
            if self.is_identity() {
                let i = j - src_start;
                if (0..n_src).contains(&i) {
                    o[0] = src[2 * i as usize];
                    o[1] = src[2 * i as usize + 1];
                } else {
                    o[0] = 0.0;
                    o[1] = 0.0;
                }
                continue;
            }
            let (i, frac) = self.position(j);
            let pf = frac * PHASES as f64;
            let p = (pf as usize).min(PHASES - 1);
            let t = (pf - p as f64) as f32;
            let r0 = &self.table[p * width..(p + 1) * width];
            let r1 = &self.table[(p + 1) * width..(p + 2) * width];
            let first = i - self.half as i64 + 1 - src_start;
            let (mut l, mut r) = (0.0f32, 0.0f32);
            for tap in 0..width {
                let s = first + tap as i64;
                if s < 0 || s >= n_src {
                    continue;
                }
                let h = r0[tap] + (r1[tap] - r0[tap]) * t;
                l += h * src[2 * s as usize];
                r += h * src[2 * s as usize + 1];
            }
            o[0] = l;
            o[1] = r;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(rate: u32, hz: f64, n: usize) -> Vec<f32> {
        (0..n)
            .flat_map(|i| {
                let v = (2.0 * std::f64::consts::PI * hz * i as f64 / f64::from(rate)).sin() as f32;
                [v, -v]
            })
            .collect()
    }

    #[test]
    fn pieces_equal_the_whole() {
        let r = Resampler::new(44_100, 48_000);
        let src = sine(44_100, 1000.0, 44_100);
        let mut whole = vec![0.0; 2 * 4800];
        r.run(&src, 0, &mut whole, 1000);
        let mut parts = vec![0.0; 2 * 4800];
        for (c, chunk) in parts.chunks_mut(2 * 1234).enumerate() {
            let start = 1000 + (c * 1234) as i64;
            // Each piece gets only the native samples it needs.
            let (a, b) = r.span(start, chunk.len() / 2);
            let slice = &src[2 * a as usize..2 * b as usize];
            r.run(slice, a, chunk, start);
        }
        assert_eq!(whole, parts);
    }

    #[test]
    fn a_tone_keeps_its_phase() {
        // 1 kHz at 44.1 kHz to 48 kHz: output must be the same tone, same phase.
        let r = Resampler::new(44_100, 48_000);
        let src = sine(44_100, 1000.0, 44_100 * 2);
        let mut out = vec![0.0; 2 * 48_000];
        r.run(&src, 0, &mut out, 24_000);
        let want = sine(48_000, 1000.0, 72_000);
        let err = out
            .iter()
            .zip(&want[2 * 24_000..])
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        assert!(err < 2e-3, "max error {err}");
    }

    #[test]
    fn downsampling_removes_what_cannot_be_kept() {
        // 30 kHz at 96 kHz is above the 24 kHz Nyquist of 48 kHz: it must vanish.
        let r = Resampler::new(96_000, 48_000);
        let src = sine(96_000, 30_000.0, 96_000);
        let mut out = vec![0.0; 2 * 24_000];
        r.run(&src, 0, &mut out, 12_000);
        let peak = out.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        assert!(peak < 1e-3, "alias peak {peak}");
    }
}
