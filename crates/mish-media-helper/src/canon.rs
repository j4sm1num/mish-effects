// SPDX-License-Identifier: GPL-3.0-only
//! Canonical frame layouts.
//!
//! Decoders produce dozens of pixel formats. The main process understands planar layouts
//! only (see `mish_media::frame`): Y'CbCr, G'B'R' or grey planes, little-endian, one
//! sample per element, 8/16-bit integers or 32-bit float. A frame in such a format is sent
//! as it is. Any other format (packed, semi-planar, big-endian, paletted, half float) is
//! rearranged with swscale into the nearest canonical one, which never changes a value:
//! only the order and width of samples change.

use ff::ffi;
use ff::format::Pixel;
use ff::software::scaling;
use ffmpeg_next as ff;
use mish_media::frame::{ColorDesc, Family, FrameDesc};

/// Layout of a canonical format.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub family: Family,
    pub bits: u8,
    pub alpha: bool,
    pub shift: [u8; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Plan {
    Direct(Pixel, Layout),
    Convert { to: Pixel, layout: Layout },
}

impl Plan {
    pub fn target(&self) -> (Pixel, Layout) {
        match *self {
            Plan::Direct(p, l) | Plan::Convert { to: p, layout: l } => (p, l),
        }
    }
}

struct Desc {
    nb: usize,
    log2w: u8,
    log2h: u8,
    flags: u64,
    comp: [ffi::AVComponentDescriptor; 4],
}

fn desc(p: Pixel) -> Option<Desc> {
    let d = p.descriptor()?;
    // SAFETY: `descriptor()` returned a pointer into FFmpeg's static descriptor table,
    // valid for the life of the program.
    #[allow(unsafe_code)]
    let raw = unsafe { &*d.as_ptr() };
    Some(Desc {
        nb: usize::from(raw.nb_components),
        log2w: raw.log2_chroma_w,
        log2h: raw.log2_chroma_h,
        flags: raw.flags,
        comp: raw.comp,
    })
}

fn has(d: &Desc, flag: i32) -> bool {
    d.flags & flag as u64 != 0
}

/// The canonical layout of `p` if `p` is already canonical.
fn direct(p: Pixel, d: &Desc) -> Option<Layout> {
    use ffi::*;
    // Single-component formats (grey) are planar without saying so.
    if !(has(d, AV_PIX_FMT_FLAG_PLANAR) || d.nb == 1)
        || has(d, AV_PIX_FMT_FLAG_BE)
        || has(d, AV_PIX_FMT_FLAG_PAL)
        || has(d, AV_PIX_FMT_FLAG_HWACCEL)
        || has(d, AV_PIX_FMT_FLAG_BAYER)
        || has(d, AV_PIX_FMT_FLAG_BITSTREAM)
        || has(d, AV_PIX_FMT_FLAG_XYZ)
        || cfg!(target_endian = "big")
    {
        return None;
    }
    let comps = &d.comp[..d.nb];
    let depth = comps.first()?.depth;
    let float = has(d, AV_PIX_FMT_FLAG_FLOAT);
    let bytes = if float {
        if depth != 32 {
            return None;
        }
        4
    } else if depth <= 8 {
        1
    } else if depth <= 16 {
        2
    } else {
        return None;
    };
    if comps
        .iter()
        .any(|c| c.depth != depth || c.step != bytes || c.offset != 0 || c.shift != 0)
    {
        return None;
    }
    let planes: Vec<i32> = comps.iter().map(|c| c.plane).collect();
    let rgb = has(d, AV_PIX_FMT_FLAG_RGB);
    let alpha = has(d, AV_PIX_FMT_FLAG_ALPHA);
    let family = match (rgb, d.nb) {
        // R in plane 2, G in plane 0, B in plane 1.
        (true, 3 | 4) if planes[..3] == [2, 0, 1] => Family::Gbr,
        (false, 1) => Family::Gray,
        (false, 3 | 4) if planes[..3] == [0, 1, 2] => Family::Yuv,
        _ => return None,
    };
    if alpha && (d.nb != 4 || planes[3] != 3) {
        return None;
    }
    if family == Family::Yuv && float {
        return None;
    }
    let _ = p;
    Some(Layout {
        family,
        bits: depth as u8,
        alpha,
        shift: [d.log2w, d.log2h],
    })
}

fn by_name(name: &str) -> Option<Pixel> {
    name.parse::<Pixel>().ok().filter(|p| *p != Pixel::None)
}

/// A canonical format for anything else, keeping depth, alpha and subsampling.
fn target(d: &Desc) -> Option<Pixel> {
    use ffi::*;
    let alpha = has(d, AV_PIX_FMT_FLAG_ALPHA) || has(d, AV_PIX_FMT_FLAG_PAL);
    let depth = d.comp[..d.nb.max(1)]
        .iter()
        .map(|c| c.depth)
        .max()
        .unwrap_or(8);
    let a = if alpha { "a" } else { "" };
    let suffix = |depth: i32| match depth {
        ..=8 => String::new(),
        9 | 10 | 12 | 14 => format!("{depth}le"),
        _ => "16le".to_owned(),
    };
    if has(d, AV_PIX_FMT_FLAG_FLOAT) {
        return by_name(if alpha { "gbrapf32le" } else { "gbrpf32le" });
    }
    let rgb = has(d, AV_PIX_FMT_FLAG_RGB)
        || has(d, AV_PIX_FMT_FLAG_PAL)
        || has(d, AV_PIX_FMT_FLAG_BAYER)
        || has(d, AV_PIX_FMT_FLAG_XYZ);
    let gray = !rgb && d.nb <= 2;
    let names: Vec<String> = if gray && !alpha {
        vec![format!("gray{}", suffix(depth)), "gray16le".into()]
    } else if rgb || gray {
        vec![format!("gbr{a}p{}", suffix(depth)), format!("gbr{a}p16le")]
    } else {
        let sub = match (d.log2w, d.log2h) {
            (0, 0) => "444",
            (1, 0) => "422",
            (1, 1) => "420",
            (0, 1) => "440",
            (2, 0) => "411",
            (2, 2) => "410",
            _ => "444",
        };
        vec![
            format!("yuv{a}{sub}p{}", suffix(depth)),
            format!("yuv{a}{sub}p16le"),
            format!("yuv{a}444p16le"),
        ]
    };
    names.iter().find_map(|n| by_name(n))
}

pub fn plan(p: Pixel) -> Option<Plan> {
    let d = desc(p)?;
    if let Some(l) = direct(p, &d) {
        return Some(Plan::Direct(p, l));
    }
    let to = target(&d)?;
    let dd = desc(to)?;
    let layout = direct(to, &dd)?;
    Some(Plan::Convert { to, layout })
}

/// Color description of a decoded frame in H.273 code points.
pub fn color_of(frame: &ff::frame::Video) -> ColorDesc {
    // SAFETY: `frame` wraps a valid AVFrame for the duration of the borrow.
    #[allow(unsafe_code)]
    let f = unsafe { &*frame.as_ptr() };
    ColorDesc {
        primaries: f.color_primaries as u8,
        transfer: f.color_trc as u8,
        matrix: f.colorspace as u8,
        range: f.color_range as u8,
        chroma_location: f.chroma_location as u8,
    }
}

/// Interlacing flags of a decoded frame: (interlaced, top field first).
pub fn interlace_of(frame: &ff::frame::Video) -> (bool, bool) {
    // SAFETY: as in `color_of`.
    #[allow(unsafe_code)]
    let flags = unsafe { (*frame.as_ptr()).flags };
    (
        flags & ffi::AV_FRAME_FLAG_INTERLACED != 0,
        flags & ffi::AV_FRAME_FLAG_TOP_FIELD_FIRST != 0,
    )
}

/// A frame converted to a canonical layout and packed tightly, ready to copy out.
pub struct Canonical {
    pub desc: FrameDesc,
    pub data: Vec<u8>,
}

/// Turns a decoded (software) frame into its canonical, tightly packed form.
pub fn canonicalize(
    frame: &ff::frame::Video,
    scaler: &mut Option<(Pixel, u32, u32, scaling::Context)>,
) -> Result<Canonical, String> {
    let fmt = frame.format();
    let plan = plan(fmt).ok_or_else(|| format!("pixel format {fmt:?} is not supported"))?;
    let (w, h) = (frame.width(), frame.height());
    let converted;
    let (src, (pix, layout)) = match plan {
        Plan::Direct(..) => (frame, plan.target()),
        Plan::Convert { to, .. } => {
            let reuse = matches!(scaler, Some((f, sw, sh, _)) if *f == fmt && *sw == w && *sh == h);
            if !reuse {
                let flags = scaling::Flags::POINT
                    | scaling::Flags::BITEXACT
                    | scaling::Flags::ACCURATE_RND
                    | scaling::Flags::FULL_CHR_H_INT
                    | scaling::Flags::FULL_CHR_H_INP;
                let ctx = scaling::Context::get(fmt, w, h, to, w, h, flags)
                    .map_err(|e| format!("no conversion from {fmt:?}: {e}"))?;
                *scaler = Some((fmt, w, h, ctx));
            }
            let mut out = ff::frame::Video::empty();
            if let Some((_, _, _, ctx)) = scaler.as_mut() {
                ctx.run(frame, &mut out).map_err(|e| e.to_string())?;
            }
            out.set_color_space(frame.color_space());
            out.set_color_range(frame.color_range());
            converted = out;
            (&converted, plan.target())
        }
    };
    let mut desc =
        mish_media::frame::packed(w, h, layout.family, layout.bits, layout.alpha, layout.shift);
    desc.pix_fmt = pix
        .descriptor()
        .map_or_else(String::new, |d| d.name().to_owned());
    desc.color = color_of(frame);
    let (il, tff) = interlace_of(frame);
    desc.interlaced = il;
    desc.top_field_first = tff;
    let total = desc.payload_len().map_err(|e| e.to_string())?;
    let mut data = vec![0u8; total];
    let bps = desc.bytes_per_sample();
    for (i, p) in desc.planes.iter().enumerate() {
        let row = p.width as usize * bps;
        let stride = src.stride(i);
        let plane = src.data(i);
        if stride < row || plane.len() < stride * (p.height as usize - 1) + row {
            return Err("decoder plane is smaller than its format".into());
        }
        for y in 0..p.height as usize {
            let d = p.offset as usize + y * row;
            data[d..d + row].copy_from_slice(&plane[y * stride..y * stride + row]);
        }
    }
    Ok(Canonical { desc, data })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name_of(p: Pixel) -> String {
        match plan(p).unwrap() {
            Plan::Direct(p, _) | Plan::Convert { to: p, .. } => {
                p.descriptor().unwrap().name().to_owned()
            }
        }
    }

    #[test]
    fn canonical_targets() {
        let cases = [
            ("yuv420p", "yuv420p"),
            ("yuvj422p", "yuvj422p"),
            ("yuv420p10le", "yuv420p10le"),
            ("yuva444p12le", "yuva444p12le"),
            ("nv12", "yuv420p"),
            ("p010le", "yuv420p10le"),
            ("yuyv422", "yuv422p"),
            ("uyvy422", "yuv422p"),
            ("rgb24", "gbrp"),
            ("rgba", "gbrap"),
            ("bgr0", "gbrp"),
            ("rgb48be", "gbrp16le"),
            ("rgba64be", "gbrap16le"),
            ("pal8", "gbrap"),
            ("gray", "gray"),
            ("gray16be", "gray16le"),
            ("ya8", "gbrap"),
            ("gbrp10le", "gbrp10le"),
            ("gbrapf32le", "gbrapf32le"),
            ("yuv420p10be", "yuv420p10le"),
        ];
        for (from, want) in cases {
            let p: Pixel = from.parse().unwrap();
            assert_eq!(name_of(p), want, "{from}");
        }
    }
}
