// SPDX-License-Identifier: GPL-3.0-only
//! The colours of a file as those of a screen.

use super::file::{File, Mode};
use super::pixels::Plane;
use super::values::Val;
use moxcms::{ColorProfile, DataColorSpace, Layout, Transform16BitExecutor, TransformOptions};
use std::sync::Arc;

/// Pixels that go through a profile at once.
const AT_ONCE: usize = 1 << 14;

pub(super) struct Colors<'a> {
    pub mode: Mode,
    palette: &'a [u8],
    by: Option<Arc<Transform16BitExecutor>>,
}

impl<'a> Colors<'a> {
    pub fn of(f: &File<'a>) -> Colors<'a> {
        let wanted = match f.header.mode {
            // Light has been made screen colours already, with the same colours as before.
            Mode::Rgb => Some((DataColorSpace::Rgb, Layout::Rgb)),
            Mode::Cmyk => Some((DataColorSpace::Cmyk, Layout::Rgba)),
            _ => None,
        };
        let deep = f.header.depth == 32;
        let by = wanted.filter(|_| !deep).and_then(|(space, layout)| {
            let own = ColorProfile::new_from_slice(f.profile?).ok()?;
            if own.color_space != space {
                return None;
            }
            let screen = ColorProfile::new_srgb();
            let options = TransformOptions::default();
            own.create_transform_16bit(layout, &screen, Layout::Rgb, options)
                .ok()
        });
        Colors {
            mode: f.header.mode,
            palette: f.palette,
            by,
        }
    }

    /// Red, green and blue of every pixel.
    pub fn rgb(&self, planes: &[Plane]) -> Option<Vec<u16>> {
        let n = planes.first()?.len();
        let count = self.mode.colors();
        if planes.len() < count || planes.iter().any(|p| p.len() != n) {
            return None;
        }
        let at = |c: usize, i: usize| planes[c][i];
        let mut out = vec![0; n.checked_mul(3)?];
        if let Some(by) = &self.by {
            // Inks are kept as what they leave of the light.
            let ink = self.mode == Mode::Cmyk;
            let mut from = vec![0; AT_ONCE * count];
            for (k, to) in out.chunks_mut(AT_ONCE * 3).enumerate() {
                let some = to.len() / 3;
                for (j, v) in from[..some * count].iter_mut().enumerate() {
                    let v0 = at(j % count, k * AT_ONCE + j / count);
                    *v = if ink { u16::MAX - v0 } else { v0 };
                }
                by.transform(&from[..some * count], to).ok()?;
            }
            return Some(out);
        }
        for (i, to) in out.chunks_exact_mut(3).enumerate() {
            let rgb = match self.mode {
                Mode::Rgb => [at(0, i), at(1, i), at(2, i)],
                Mode::Cmyk => {
                    let k = u32::from(at(3, i));
                    [0, 1, 2].map(|c| (u32::from(at(c, i)) * k / 65535) as u16)
                }
                Mode::Lab => {
                    let part = |c: usize| f64::from(at(c, i)) / 65535.0;
                    // Zero is at 128 of 255, or at the middle of 16 bits.
                    let side = |c: usize| part(c) * 255.0 - 128.0;
                    lab([part(0) * 100.0, side(1), side(2)])
                }
                Mode::Indexed => {
                    let n = usize::from(at(0, i) / 257);
                    let one = |c: usize| self.palette.get(c * 256 + n).copied();
                    [0, 1, 2].map(|c| u16::from(one(c).unwrap_or(0)) * 257)
                }
                Mode::Bitmap | Mode::Gray | Mode::Multichannel | Mode::Duotone => [at(0, i); 3],
            };
            to.copy_from_slice(&rgb);
        }
        Some(out)
    }

    /// Red, green and blue of the file, from 0 to 1, as those of a screen.
    pub fn screen(&self, rgb: [f64; 3]) -> [f64; 3] {
        let rgb = rgb.map(|v| v.clamp(0.0, 1.0));
        if self.mode != Mode::Rgb {
            return rgb;
        }
        let planes = rgb.map(|v| vec![(v * 65535.0).round() as u16]);
        match self.rgb(&planes) {
            Some(out) => [0, 1, 2].map(|i| f64::from(out[i]) / 65535.0),
            None => rgb,
        }
    }

    /// A colour in a descriptor, from 0 to 1.
    pub fn described(&self, c: &Val) -> Option<[f64; 3]> {
        let n = |k: &str| c.num(&[k]);
        if let (Some(r), Some(g), Some(b)) = (n("Rd"), n("Grn"), n("Bl")) {
            return Some(self.screen([r, g, b].map(|v| v / 255.0)));
        }
        if let (Some(c), Some(m), Some(y), Some(k)) = (n("Cyn"), n("Mgnt"), n("Ylw"), n("Blck")) {
            let left = |v: f64| 1.0 - v.clamp(0.0, 100.0) / 100.0;
            if self.mode == Mode::Cmyk {
                let plane = |v: f64| vec![(left(v) * 65535.0).round() as u16];
                let out = self.rgb(&[plane(c), plane(m), plane(y), plane(k)])?;
                return Some([0, 1, 2].map(|i| f64::from(out[i]) / 65535.0));
            }
            return Some([c, m, y].map(|v| left(v) * left(k)));
        }
        if let (Some(l), Some(a), Some(b)) = (n("Lmnc"), n("A"), n("B")) {
            return Some(lab([l, a, b]).map(|v| f64::from(v) / 65535.0));
        }
        if let (Some(h), Some(s), Some(v)) = (n("H"), n("Strt"), n("Brgh")) {
            let (s, v) = (s.clamp(0.0, 100.0) / 100.0, v.clamp(0.0, 100.0) / 100.0);
            return Some([5.0, 3.0, 1.0].map(|n| {
                let k = (n + h / 60.0).rem_euclid(6.0);
                v - v * s * k.min(4.0 - k).clamp(0.0, 1.0)
            }));
        }
        let gray = 1.0 - n("Gry")?.clamp(0.0, 100.0) / 100.0;
        Some([gray; 3])
    }
}

/// Lab colours are seen in the light of D50, those of a screen in that of D65.
fn lab([l, a, b]: [f64; 3]) -> [u16; 3] {
    let y = (l + 16.0) / 116.0;
    let back = |t: f64| {
        if t > 6.0 / 29.0 {
            t.powi(3)
        } else {
            (t - 4.0 / 29.0) * 108.0 / 841.0
        }
    };
    let x = 0.9642 * back(y + a / 500.0);
    let z = 0.8249 * back(y - b / 200.0);
    let y = back(y);
    let light = [
        3.1338561 * x - 1.6168667 * y - 0.4906146 * z,
        -0.9787684 * x + 1.9161415 * y + 0.0334540 * z,
        0.0719453 * x - 0.2289914 * y + 1.4052427 * z,
    ];
    light.map(|v| {
        let v = v.clamp(0.0, 1.0);
        let v = if v <= 0.0031308 {
            12.92 * v
        } else {
            1.055 * v.powf(1.0 / 2.4) - 0.055
        };
        (v * 65535.0).round() as u16
    })
}
