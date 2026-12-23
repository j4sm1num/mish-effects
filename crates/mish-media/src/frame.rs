// SPDX-License-Identifier: GPL-3.0-only
//! Decoded frames as the helper hands them over, and their conversion to RGBA.
//!
//! The helper sends planar frames in one of a few canonical layouts (planar Y'CbCr, planar
//! G'B'R' or grey, with optional alpha, 8/16-bit integers or 32-bit float). Every other
//! decoder output is rearranged into one of these without changing values, so the planes
//! can be compared byte for byte with what the reference `ffmpeg` prints for the same
//! pixel format.
//!
//! Conversion to RGBA follows ITU-T H.273 for matrices and ranges, with bilinear chroma
//! upsampling that respects chroma siting.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Family {
    /// Planes Y, Cb, Cr, then alpha.
    Yuv,
    /// Planes G, B, R, then alpha (FFmpeg's planar RGB order).
    Gbr,
    /// Plane Y, then alpha.
    Gray,
}

/// Color description as coded in the file, using ITU-T H.273 code points.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ColorDesc {
    pub primaries: u8,
    pub transfer: u8,
    pub matrix: u8,
    /// 0 unspecified, 1 limited ("TV"), 2 full ("PC").
    pub range: u8,
    /// FFmpeg's AVChromaLocation: 0 unspecified, 1 left, 2 center, 3 top left, 4 top,
    /// 5 bottom left, 6 bottom.
    pub chroma_location: u8,
}

pub mod code {
    pub const RANGE_LIMITED: u8 = 1;
    pub const RANGE_FULL: u8 = 2;
    pub const MATRIX_IDENTITY: u8 = 0;
    pub const MATRIX_BT709: u8 = 1;
    pub const MATRIX_UNSPECIFIED: u8 = 2;
    pub const MATRIX_FCC: u8 = 4;
    pub const MATRIX_BT470BG: u8 = 5;
    pub const MATRIX_SMPTE170M: u8 = 6;
    pub const MATRIX_SMPTE240M: u8 = 7;
    pub const MATRIX_BT2020_NCL: u8 = 9;
    pub const MATRIX_BT2020_CL: u8 = 10;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlaneDesc {
    /// Byte offset of the first row in the payload.
    pub offset: u64,
    /// Bytes from one row to the next.
    pub stride: u64,
    pub width: u32,
    pub height: u32,
}

/// One decoded picture. The payload (planes) travels separately, in shared memory.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FrameDesc {
    pub width: u32,
    pub height: u32,
    /// FFmpeg's name of this layout, e.g. `yuv420p10le`; references are taken in it.
    pub pix_fmt: String,
    pub family: Family,
    /// Significant bits per sample: 1..=16 for integers, 32 for float.
    pub bits: u8,
    pub alpha: bool,
    /// log2 of chroma subsampling, horizontal and vertical.
    pub chroma_shift: [u8; 2],
    pub planes: Vec<PlaneDesc>,
    pub color: ColorDesc,
    /// Frame number in the file (presentation order).
    pub index: u64,
    /// Presentation time in seconds from the file's first frame.
    pub time: f64,
    /// Interlaced picture, and whether the top field comes first.
    pub interlaced: bool,
    pub top_field_first: bool,
}

#[derive(Debug, thiserror::Error, PartialEq)]
pub enum FrameError {
    #[error("frame layout is inconsistent: {0}")]
    Layout(&'static str),
    #[error("frame payload is {have} bytes, the layout needs {need}")]
    Short { have: usize, need: usize },
}

impl FrameDesc {
    pub fn bytes_per_sample(&self) -> usize {
        if self.bits > 16 {
            4
        } else if self.bits > 8 {
            2
        } else {
            1
        }
    }

    fn plane_count(&self) -> usize {
        match self.family {
            Family::Yuv | Family::Gbr => 3 + usize::from(self.alpha),
            Family::Gray => 1 + usize::from(self.alpha),
        }
    }

    /// Bytes the payload must hold.
    pub fn payload_len(&self) -> Result<usize, FrameError> {
        let mut end = 0usize;
        for p in &self.planes {
            if p.height == 0 {
                continue;
            }
            let row = p.width as usize * self.bytes_per_sample();
            if (p.stride as usize) < row {
                return Err(FrameError::Layout("stride shorter than a row"));
            }
            let last = (p.offset as usize)
                .checked_add(
                    (p.height as usize - 1)
                        .checked_mul(p.stride as usize)
                        .ok_or(FrameError::Layout("plane too large"))?,
                )
                .and_then(|v| v.checked_add(row))
                .ok_or(FrameError::Layout("plane too large"))?;
            end = end.max(last);
        }
        Ok(end)
    }

    /// Checks the description against itself and the payload size. Call before reading.
    pub fn validate(&self, payload: usize) -> Result<(), FrameError> {
        if self.width == 0 || self.height == 0 || self.width > 65_536 || self.height > 65_536 {
            return Err(FrameError::Layout("size"));
        }
        if !(1..=16).contains(&self.bits) && self.bits != 32 {
            return Err(FrameError::Layout("bit depth"));
        }
        if self.planes.len() != self.plane_count() {
            return Err(FrameError::Layout("plane count"));
        }
        if self.chroma_shift.iter().any(|s| *s > 2)
            || (self.family != Family::Yuv && self.chroma_shift != [0, 0])
        {
            return Err(FrameError::Layout("chroma subsampling"));
        }
        for (i, p) in self.planes.iter().enumerate() {
            let sub = self.family == Family::Yuv && (i == 1 || i == 2);
            let (w, h) = if sub {
                (
                    self.width.div_ceil(1 << self.chroma_shift[0]),
                    self.height.div_ceil(1 << self.chroma_shift[1]),
                )
            } else {
                (self.width, self.height)
            };
            if p.width != w || p.height != h {
                return Err(FrameError::Layout("plane size"));
            }
        }
        let need = self.payload_len()?;
        if need > payload {
            return Err(FrameError::Short {
                have: payload,
                need,
            });
        }
        Ok(())
    }
}

/// Reads plane samples as normalized floats.
struct Plane<'a> {
    data: &'a [u8],
    desc: PlaneDesc,
    bps: usize,
    scale: f32,
}

impl Plane<'_> {
    #[inline]
    fn raw(&self, x: u32, y: u32) -> f32 {
        let i = self.desc.offset as usize
            + y as usize * self.desc.stride as usize
            + x as usize * self.bps;
        match self.bps {
            1 => f32::from(self.data[i]),
            2 => f32::from(u16::from_le_bytes([self.data[i], self.data[i + 1]])),
            _ => f32::from_le_bytes([
                self.data[i],
                self.data[i + 1],
                self.data[i + 2],
                self.data[i + 3],
            ]),
        }
    }

    /// Value scaled to 0..1 for full-range integers, unchanged for float.
    #[inline]
    fn get(&self, x: u32, y: u32) -> f32 {
        self.raw(x, y) * self.scale
    }
}

/// Y'CbCr to R'G'B' constants (Kr, Kb) for a matrix code; `None` for identity.
fn kr_kb(matrix: u8, height: u32) -> Option<(f32, f32)> {
    use code::*;
    match matrix {
        MATRIX_IDENTITY => None,
        MATRIX_BT709 => Some((0.2126, 0.0722)),
        MATRIX_FCC => Some((0.30, 0.11)),
        MATRIX_BT470BG | MATRIX_SMPTE170M => Some((0.299, 0.114)),
        MATRIX_SMPTE240M => Some((0.212, 0.087)),
        MATRIX_BT2020_NCL | MATRIX_BT2020_CL => Some((0.2627, 0.0593)),
        // Unspecified or unsupported: the usual guess by picture height.
        _ if height >= 720 => Some((0.2126, 0.0722)),
        _ => Some((0.299, 0.114)),
    }
}

/// Chroma sample positions in luma units: offset of chroma sample 0, horizontal and
/// vertical, for the given subsampling.
fn chroma_offset(loc: u8, shift: [u8; 2]) -> (f32, f32) {
    let span = |s: u8| ((1u32 << s) - 1) as f32;
    let (sx, sy) = (span(shift[0]), span(shift[1]));
    // x: left-sited (0) or centered; y: centered, top or bottom.
    match loc {
        2 => (sx / 2.0, sy / 2.0),
        3 => (0.0, 0.0),
        4 => (sx / 2.0, 0.0),
        5 => (0.0, sy),
        6 => (sx / 2.0, sy),
        // Left (1) and unspecified: MPEG-2 / H.264 default.
        _ => (0.0, sy / 2.0),
    }
}

/// The numbers that turn the samples of a frame into R'G'B'. [`to_rgba`] uses them, and so
/// does the renderer, which does the same in a shader.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Decoding {
    /// Offset and gain of coded luma, to 0..1.
    pub luma: [f32; 2],
    /// Offset and gain of coded chroma, to -0.5..0.5.
    pub chroma: [f32; 2],
    /// Gain of samples that use every code: R'G'B' and alpha.
    pub full: f32,
    /// Kr and Kb of the matrix. `None` where the planes hold R'G'B' or grey.
    pub matrix: Option<[f32; 2]>,
    /// Where chroma sample 0 lies, in luma samples.
    pub chroma_offset: [f32; 2],
}

impl Decoding {
    pub fn of(desc: &FrameDesc) -> Decoding {
        let limited = desc.color.range == code::RANGE_LIMITED
            || (desc.color.range == 0 && desc.family == Family::Yuv);
        let (lo, lg) = luma_range(desc.bits, limited);
        let (co, cg) = chroma_range(desc.bits, limited);
        let (ox, oy) = chroma_offset(desc.color.chroma_location, desc.chroma_shift);
        Decoding {
            luma: [lo, lg],
            chroma: [co, cg],
            full: if desc.bits == 32 {
                1.0
            } else {
                1.0 / ((1u32 << desc.bits) - 1) as f32
            },
            matrix: match desc.family {
                Family::Yuv => kr_kb(desc.color.matrix, desc.height).map(|(r, b)| [r, b]),
                _ => None,
            },
            chroma_offset: [ox, oy],
        }
    }
}

/// Fills `out` (`width × height × 4`, rows top to bottom) with straight RGBA in the
/// frame's own non-linear encoding. Alpha is 1 where the frame has none.
pub fn to_rgba(desc: &FrameDesc, payload: &[u8], out: &mut [f32]) -> Result<(), FrameError> {
    desc.validate(payload.len())?;
    let (w, h) = (desc.width, desc.height);
    if out.len() != w as usize * h as usize * 4 {
        return Err(FrameError::Layout("output size"));
    }
    let bps = desc.bytes_per_sample();
    let how = Decoding::of(desc);
    let full = how.full;
    let plane = |i: usize, scale: f32| Plane {
        data: payload,
        desc: desc.planes[i],
        bps,
        scale,
    };
    let rows_per = (h as usize).div_ceil(threads());
    let chunks: Vec<&mut [f32]> = out.chunks_mut(rows_per * w as usize * 4).collect();
    std::thread::scope(|s| {
        for (ci, chunk) in chunks.into_iter().enumerate() {
            let y0 = (ci * rows_per) as u32;
            let plane = &plane;
            s.spawn(move || match desc.family {
                Family::Gbr => {
                    let (g, b, r) = (plane(0, full), plane(1, full), plane(2, full));
                    let a = desc.alpha.then(|| plane(3, full));
                    for (k, px) in chunk.chunks_exact_mut(4).enumerate() {
                        let (x, y) = ((k as u32) % w, y0 + (k as u32) / w);
                        px[0] = r.get(x, y);
                        px[1] = g.get(x, y);
                        px[2] = b.get(x, y);
                        px[3] = a.as_ref().map_or(1.0, |a| a.get(x, y));
                    }
                }
                Family::Gray => {
                    let yp = plane(0, full);
                    let a = desc.alpha.then(|| plane(1, full));
                    let [off, gain] = how.luma;
                    for (k, px) in chunk.chunks_exact_mut(4).enumerate() {
                        let (x, y) = ((k as u32) % w, y0 + (k as u32) / w);
                        let v = (yp.raw(x, y) - off) * gain;
                        px[0] = v;
                        px[1] = v;
                        px[2] = v;
                        px[3] = a.as_ref().map_or(1.0, |a| a.get(x, y));
                    }
                }
                Family::Yuv => yuv_rows(desc, plane, how, chunk, y0),
            });
        }
    });
    Ok(())
}

/// Offset and gain that map a coded luma value to 0..1.
fn luma_range(bits: u8, limited: bool) -> (f32, f32) {
    if bits == 32 {
        return (0.0, 1.0);
    }
    if limited {
        let k = (1u32 << (bits.max(8) - 8)) as f32;
        (16.0 * k, 1.0 / (219.0 * k))
    } else {
        (0.0, 1.0 / ((1u32 << bits) - 1) as f32)
    }
}

fn chroma_range(bits: u8, limited: bool) -> (f32, f32) {
    if bits == 32 {
        return (0.5, 1.0);
    }
    let mid = (1u32 << (bits - 1)) as f32;
    if limited {
        let k = (1u32 << (bits.max(8) - 8)) as f32;
        (mid, 1.0 / (224.0 * k))
    } else {
        (mid, 1.0 / ((1u32 << bits) - 1) as f32)
    }
}

fn yuv_rows<'a>(
    desc: &FrameDesc,
    plane: &dyn Fn(usize, f32) -> Plane<'a>,
    how: Decoding,
    chunk: &mut [f32],
    y0: u32,
) {
    let w = desc.width;
    let (yp, up, vp) = (plane(0, 1.0), plane(1, 1.0), plane(2, 1.0));
    let full = how.full;
    let a = desc.alpha.then(|| plane(3, full));
    let ([yo, yg], [co, cg]) = (how.luma, how.chroma);
    let [sx, sy] = desc.chroma_shift;
    let [ox, oy] = how.chroma_offset;
    let (cw, ch) = (up.desc.width, up.desc.height);
    let (fx, fy) = ((1u32 << sx) as f32, (1u32 << sy) as f32);
    // Bilinear weights for one coordinate: (i0, i1, t).
    let tap = |p: u32, off: f32, f: f32, n: u32| -> (u32, u32, f32) {
        let c = ((p as f32 - off) / f).max(0.0);
        let i0 = (c.floor() as u32).min(n - 1);
        let i1 = (i0 + 1).min(n - 1);
        (i0, i1, c - c.floor())
    };
    let rows = chunk.len() / (w as usize * 4);
    for r in 0..rows as u32 {
        let y = y0 + r;
        let (j0, j1, ty) = if sy == 0 {
            (y, y, 0.0)
        } else {
            tap(y, oy, fy, ch)
        };
        let row = &mut chunk[(r * w * 4) as usize..((r + 1) * w * 4) as usize];
        for (x, px) in (0..w).zip(row.chunks_exact_mut(4)) {
            let (i0, i1, tx) = if sx == 0 {
                (x, x, 0.0)
            } else {
                tap(x, ox, fx, cw)
            };
            let bil = |p: &Plane<'_>| {
                let top = p.raw(i0, j0) * (1.0 - tx) + p.raw(i1, j0) * tx;
                let bot = p.raw(i0, j1) * (1.0 - tx) + p.raw(i1, j1) * tx;
                top * (1.0 - ty) + bot * ty
            };
            let yv = (yp.raw(x, y) - yo) * yg;
            let cb = (bil(&up) - co) * cg;
            let cr = (bil(&vp) - co) * cg;
            let (rr, gg, bb) = match how.matrix {
                Some([kr, kb]) => {
                    let kg = 1.0 - kr - kb;
                    let r = yv + 2.0 * (1.0 - kr) * cr;
                    let b = yv + 2.0 * (1.0 - kb) * cb;
                    (r, (yv - kr * r - kb * b) / kg, b)
                }
                // Identity matrix: the planes hold G, B, R in Y, Cb, Cr order.
                None => (bil(&vp) * full, yp.raw(x, y) * full, bil(&up) * full),
            };
            px[0] = rr;
            px[1] = gg;
            px[2] = bb;
            px[3] = a.as_ref().map_or(1.0, |a| a.get(x, y));
        }
    }
}

fn threads() -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(1, 16)
}

/// Makes a tightly packed description, for tests and for frames built in this process.
pub fn packed(
    width: u32,
    height: u32,
    family: Family,
    bits: u8,
    alpha: bool,
    chroma_shift: [u8; 2],
) -> FrameDesc {
    let mut d = FrameDesc {
        width,
        height,
        pix_fmt: String::new(),
        family,
        bits,
        alpha,
        chroma_shift,
        planes: Vec::new(),
        color: ColorDesc::default(),
        index: 0,
        time: 0.0,
        interlaced: false,
        top_field_first: false,
    };
    let bps = d.bytes_per_sample() as u64;
    let mut offset = 0u64;
    for i in 0..d.plane_count() {
        let sub = family == Family::Yuv && (i == 1 || i == 2);
        let (w, h) = if sub {
            (
                width.div_ceil(1 << chroma_shift[0]),
                height.div_ceil(1 << chroma_shift[1]),
            )
        } else {
            (width, height)
        };
        d.planes.push(PlaneDesc {
            offset,
            stride: u64::from(w) * bps,
            width: w,
            height: h,
        });
        offset += u64::from(w) * bps * u64::from(h);
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fill(desc: &FrameDesc, vals: &[u16]) -> Vec<u8> {
        let mut buf = vec![0u8; desc.payload_len().unwrap()];
        for (p, v) in desc.planes.iter().zip(vals) {
            for y in 0..p.height {
                for x in 0..p.width {
                    let i = (p.offset + u64::from(y) * p.stride) as usize
                        + x as usize * desc.bytes_per_sample();
                    if desc.bytes_per_sample() == 1 {
                        buf[i] = *v as u8;
                    } else {
                        buf[i..i + 2].copy_from_slice(&v.to_le_bytes());
                    }
                }
            }
        }
        buf
    }

    fn one(desc: &FrameDesc, vals: &[u16]) -> [f32; 4] {
        let buf = fill(desc, vals);
        let mut out = vec![0.0; (desc.width * desc.height * 4) as usize];
        to_rgba(desc, &buf, &mut out).unwrap();
        [out[0], out[1], out[2], out[3]]
    }

    fn close(a: [f32; 4], b: [f32; 4], tol: f32) {
        for i in 0..4 {
            assert!((a[i] - b[i]).abs() <= tol, "{a:?} vs {b:?}");
        }
    }

    #[test]
    fn limited_range_bt709_primaries() {
        let mut d = packed(4, 4, Family::Yuv, 8, false, [1, 1]);
        d.color.matrix = code::MATRIX_BT709;
        d.color.range = code::RANGE_LIMITED;
        // Black, white and 75 % red from the BT.709 limited-range tables.
        close(one(&d, &[16, 128, 128]), [0.0, 0.0, 0.0, 1.0], 1e-6);
        close(one(&d, &[235, 128, 128]), [1.0, 1.0, 1.0, 1.0], 1e-6);
        // R'G'B' = (1, 0, 0) in BT.709: Y' = 0.2126, Cb = -0.1146, Cr = 0.5.
        let y: f64 = 16.0 + 219.0 * 0.2126;
        let cb: f64 = 128.0 + 224.0 * (-0.2126 / (2.0 * (1.0 - 0.0722)));
        let cr: f64 = 128.0 + 224.0 * 0.5;
        let got = one(
            &d,
            &[y.round() as u16, cb.round() as u16, cr.round() as u16],
        );
        close(got, [1.0, 0.0, 0.0, 1.0], 0.01);
    }

    #[test]
    fn full_range_ten_bit_and_alpha() {
        let mut d = packed(2, 2, Family::Yuv, 10, true, [0, 0]);
        d.color.matrix = code::MATRIX_BT2020_NCL;
        d.color.range = code::RANGE_FULL;
        close(one(&d, &[1023, 512, 512, 1023]), [1.0, 1.0, 1.0, 1.0], 1e-3);
        close(one(&d, &[0, 512, 512, 0]), [0.0, 0.0, 0.0, 0.0], 1e-3);
    }

    #[test]
    fn gbr_planes_are_reordered() {
        let d = packed(1, 1, Family::Gbr, 16, true, [0, 0]);
        let got = one(&d, &[65535, 0, 32768, 65535]);
        close(got, [32768.0 / 65535.0, 1.0, 0.0, 1.0], 1e-6);
    }

    #[test]
    fn chroma_is_interpolated_between_left_sited_samples() {
        // 4 × 1 picture, 4:2:2 left-sited: chroma samples at x = 0 and x = 2.
        let mut d = packed(4, 1, Family::Yuv, 8, false, [1, 0]);
        d.color.matrix = code::MATRIX_BT709;
        d.color.range = code::RANGE_FULL;
        let mut buf = fill(&d, &[128, 128, 128]);
        let cr = d.planes[2].offset as usize;
        buf[cr] = 128;
        buf[cr + 1] = 228;
        let mut out = vec![0.0; 16];
        to_rgba(&d, &buf, &mut out).unwrap();
        let red: Vec<f32> = out.chunks(4).map(|p| p[0]).collect();
        // x = 1 lies halfway between the samples, x = 3 is clamped to the last.
        assert!((red[0] - 128.0 / 255.0).abs() < 1e-4);
        assert!((red[1] - red[0] - (red[2] - red[0]) / 2.0).abs() < 1e-4);
        assert!((red[3] - red[2]).abs() < 1e-6);
    }

    #[test]
    fn rejects_lying_descriptions() {
        let d = packed(64, 64, Family::Yuv, 8, false, [1, 1]);
        let buf = vec![0u8; d.payload_len().unwrap() - 1];
        let mut out = vec![0.0; 64 * 64 * 4];
        assert!(matches!(
            to_rgba(&d, &buf, &mut out),
            Err(FrameError::Short { .. })
        ));
        let mut bad = d.clone();
        bad.planes[1].width = 64;
        assert!(bad.validate(1 << 20).is_err());
        let mut huge = d.clone();
        huge.planes[0].stride = u64::MAX / 2;
        assert!(huge.validate(1 << 20).is_err());
    }
}
