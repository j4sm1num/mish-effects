// SPDX-License-Identifier: GPL-3.0-only
//! Blending modes: the CPU reference.
//!
//! `shaders/blend.wgsl` computes the same formulas on the GPU and the tests compare the two
//! pixel by pixel. Colors are premultiplied RGBA. The formulas, in the order of
//! [`BlendMode::ALL`]:
//!
//! - Most modes use the separable compositing equation
//!   `rgb = (1 − αb)·αs·cs + (1 − αs)·Cb + αs·αb·B(cb, cs)`, `α = αs + αb − αs·αb`,
//!   where `cs`, `cb` are the unpremultiplied colors and `B` is the mode's function.
//! - The *classic* modes evaluate `B` on the premultiplied colors instead, so they differ
//!   only at soft edges.
//! - Add sums the premultiplied colors. Alpha Add sums the alphas as well. Luminescent
//!   Premultiplied is an over that keeps light from pixels with zero alpha.
//! - Stencil and Silhouette multiply the result below by the layer's alpha or luma.
//! - Dissolve keeps each pixel of the layer with probability αs, using an integer hash so
//!   the CPU and every GPU pick the same pixels.
//! - Hue, Saturation, Color, Luminosity, Darker Color and Lighter Color use the
//!   non-separable definitions with the luma weights 0.3, 0.59, 0.11.
//!
//! In 8 and 16 bit modes every result is clamped to 0..1, as integer pixels would be, and
//! the 8 bit mode also rounds to 8-bit code values; in 32 bit mode values outside 0..1
//! survive.

pub use mish_core::layer::{BlendMode, MatteMode};

/// Rec. 709 luma weights, used by luma mattes and the luma stencils.
pub const LUMA_709: [f64; 3] = [0.2126, 0.7152, 0.0722];
/// Weights of the non-separable modes.
pub const LUMA_NS: [f64; 3] = [0.3, 0.59, 0.11];

pub type Rgba = [f64; 4];

/// Everything that decides one blended pixel besides the two colors.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlendParams {
    pub mode: BlendMode,
    /// Seed of the dissolve pattern (changes per frame for Dancing Dissolve).
    pub seed: u32,
    pub preserve_transparency: bool,
    /// Clamp every result to 0..1 (8 and 16 bit modes).
    pub clamp: bool,
    /// Round every result to 8-bit code values (8 bit mode).
    pub quantize8: bool,
    pub matte: Option<MatteMode>,
    /// Where the texture's corner is in the whole frame, in pixels: the dissolve pattern
    /// stays in place when only a region is rendered.
    pub origin: [u32; 2],
}

impl BlendParams {
    pub fn new(mode: BlendMode) -> BlendParams {
        BlendParams {
            mode,
            seed: 0,
            preserve_transparency: false,
            clamp: true,
            quantize8: false,
            matte: None,
            origin: [0; 2],
        }
    }
}

/// Integer hash shared with the shader (PCG output permutation).
pub fn hash(x: u32, y: u32, seed: u32) -> u32 {
    let mut v = x
        .wrapping_mul(0x9E37_79B9)
        .wrapping_add(y.wrapping_mul(0x85EB_CA6B))
        .wrapping_add(seed.wrapping_mul(0xC2B2_AE35));
    v = v.wrapping_mul(747_796_405).wrapping_add(2_891_336_453);
    let w = ((v >> ((v >> 28) + 4)) ^ v).wrapping_mul(277_803_737);
    (w >> 22) ^ w
}

/// Uniform number in [0, 1) with 24 bits, exact in f32.
pub fn hash01(x: u32, y: u32, seed: u32) -> f64 {
    f64::from(hash(x, y, seed) >> 8) / 16_777_216.0
}

/// How much of the layer a matte lets through, from the matte layer's premultiplied pixel.
/// Clamped to 0..1: an HDR matte in 32 bit mode is brighter than 1 and would otherwise
/// make the layer's alpha negative through an inverted matte.
pub fn matte_factor(mode: MatteMode, m: Rgba) -> f64 {
    let luma = LUMA_709[0] * m[0] + LUMA_709[1] * m[1] + LUMA_709[2] * m[2];
    let f = match mode {
        MatteMode::Alpha => m[3],
        MatteMode::AlphaInverted => 1.0 - m[3],
        MatteMode::Luma => luma,
        MatteMode::LumaInverted => 1.0 - luma,
    };
    f.clamp(0.0, 1.0)
}

fn unpremult(c: Rgba) -> [f64; 3] {
    if c[3] > 0.0 {
        [c[0] / c[3], c[1] / c[3], c[2] / c[3]]
    } else {
        [0.0; 3]
    }
}

fn screen(b: f64, s: f64) -> f64 {
    b + s - b * s
}

/// Unpremultiplying white (`c / a` with `c == a`) is not exactly 1 on every GPU: WGSL
/// division is accurate to 2.5 ulp. Color Burn jumps from 1 to 0 at `cb = 1`, so it treats
/// anything this close to 1 as 1, the same here and in the shader.
pub const WHITE_EPS: f64 = 1.0 / 1_048_576.0;

fn color_burn(b: f64, s: f64) -> f64 {
    if b >= 1.0 - WHITE_EPS {
        1.0
    } else if s <= 0.0 {
        0.0
    } else {
        1.0 - ((1.0 - b) / s).min(1.0)
    }
}

fn color_dodge(b: f64, s: f64) -> f64 {
    if b <= 0.0 {
        0.0
    } else if s >= 1.0 {
        1.0
    } else {
        (b / (1.0 - s)).min(1.0)
    }
}

fn hard_light(b: f64, s: f64) -> f64 {
    if s <= 0.5 {
        b * 2.0 * s
    } else {
        screen(b, 2.0 * s - 1.0)
    }
}

fn soft_light(b: f64, s: f64) -> f64 {
    if s <= 0.5 {
        b - (1.0 - 2.0 * s) * b * (1.0 - b)
    } else {
        let d = if b <= 0.25 {
            ((16.0 * b - 12.0) * b + 4.0) * b
        } else {
            b.max(0.0).sqrt()
        };
        b + (2.0 * s - 1.0) * (d - b)
    }
}

/// The separable function `B(cb, cs)` of a mode, if it has one.
pub fn separable(mode: BlendMode, b: f64, s: f64) -> Option<f64> {
    use BlendMode::*;
    Some(match mode {
        Normal => s,
        Darken => b.min(s),
        Multiply => b * s,
        ColorBurn | ClassicColorBurn => color_burn(b, s),
        LinearBurn => b + s - 1.0,
        Lighten => b.max(s),
        Screen => screen(b, s),
        ColorDodge | ClassicColorDodge => color_dodge(b, s),
        LinearDodge => b + s,
        Overlay => hard_light(s, b),
        SoftLight => soft_light(b, s),
        HardLight => hard_light(b, s),
        LinearLight => b + 2.0 * s - 1.0,
        VividLight => {
            if s <= 0.5 {
                color_burn(b, 2.0 * s)
            } else {
                color_dodge(b, 2.0 * s - 1.0)
            }
        }
        PinLight => {
            if s <= 0.5 {
                b.min(2.0 * s)
            } else {
                b.max(2.0 * s - 1.0)
            }
        }
        HardMix => {
            if b + s >= 1.0 {
                1.0
            } else {
                0.0
            }
        }
        Difference | ClassicDifference => (b - s).abs(),
        Exclusion => b + s - 2.0 * b * s,
        Subtract => b - s,
        Divide => {
            if s > 0.0 {
                b / s
            } else if b > 0.0 {
                1.0
            } else {
                0.0
            }
        }
        _ => return None,
    })
}

fn lum(c: [f64; 3]) -> f64 {
    LUMA_NS[0] * c[0] + LUMA_NS[1] * c[1] + LUMA_NS[2] * c[2]
}

fn clip_color(c: [f64; 3]) -> [f64; 3] {
    let l = lum(c);
    let n = c[0].min(c[1]).min(c[2]);
    let x = c[0].max(c[1]).max(c[2]);
    let mut c = c;
    // A grey has n = x = l: nothing to clip, and the W3C formulas would divide 0 by 0.
    if n < 0.0 && l > n {
        c = c.map(|v| l + (v - l) * l / (l - n));
    }
    if x > 1.0 && x > l {
        c = c.map(|v| l + (v - l) * (1.0 - l) / (x - l));
    }
    c
}

fn set_lum(c: [f64; 3], l: f64) -> [f64; 3] {
    let d = l - lum(c);
    clip_color(c.map(|v| v + d))
}

fn sat(c: [f64; 3]) -> f64 {
    c[0].max(c[1]).max(c[2]) - c[0].min(c[1]).min(c[2])
}

fn set_sat(c: [f64; 3], s: f64) -> [f64; 3] {
    let n = c[0].min(c[1]).min(c[2]);
    let x = c[0].max(c[1]).max(c[2]);
    if x > n {
        c.map(|v| (v - n) * s / (x - n))
    } else {
        [0.0; 3]
    }
}

/// The non-separable function of a mode, if it has one.
pub fn non_separable(mode: BlendMode, b: [f64; 3], s: [f64; 3]) -> Option<[f64; 3]> {
    use BlendMode::*;
    Some(match mode {
        Hue => set_lum(set_sat(s, sat(b)), lum(b)),
        Saturation => set_lum(set_sat(b, sat(s)), lum(b)),
        Color => set_lum(s, lum(b)),
        Luminosity => set_lum(b, lum(s)),
        DarkerColor => {
            if lum(s) < lum(b) {
                s
            } else {
                b
            }
        }
        LighterColor => {
            if lum(s) > lum(b) {
                s
            } else {
                b
            }
        }
        _ => return None,
    })
}

fn is_classic(mode: BlendMode) -> bool {
    matches!(
        mode,
        BlendMode::ClassicColorBurn | BlendMode::ClassicColorDodge | BlendMode::ClassicDifference
    )
}

/// Blend the layer pixel `src` (already multiplied by opacity) over `dst`.
///
/// `matte` is the matte layer's pixel; it is read only when `p.matte` is set. `x`, `y` are
/// the pixel coordinates for Dissolve.
pub fn blend(p: &BlendParams, dst: Rgba, src: Rgba, matte: Rgba, x: u32, y: u32) -> Rgba {
    use BlendMode::*;
    let mut s = src;
    if let Some(m) = p.matte {
        let f = matte_factor(m, matte);
        s = s.map(|v| v * f);
    }
    if p.preserve_transparency {
        s = s.map(|v| v * dst[3]);
    }
    let (sa, da) = (s[3], dst[3]);
    let union = sa + da - sa * da;
    let mut out = match p.mode {
        Add => [s[0] + dst[0], s[1] + dst[1], s[2] + dst[2], union],
        AlphaAdd => [
            s[0] + dst[0],
            s[1] + dst[1],
            s[2] + dst[2],
            (sa + da).min(1.0),
        ],
        LuminescentPremul => [
            s[0] + (1.0 - sa) * dst[0],
            s[1] + (1.0 - sa) * dst[1],
            s[2] + (1.0 - sa) * dst[2],
            union,
        ],
        StencilAlpha | StencilLuma | SilhouetteAlpha | SilhouetteLuma => {
            let luma = LUMA_709[0] * s[0] + LUMA_709[1] * s[1] + LUMA_709[2] * s[2];
            let f = match p.mode {
                StencilAlpha => sa,
                StencilLuma => luma,
                SilhouetteAlpha => 1.0 - sa,
                _ => 1.0 - luma,
            };
            dst.map(|v| v * f)
        }
        Dissolve | DancingDissolve => {
            if hash01(x, y, p.seed) < sa {
                let c = unpremult(s);
                [c[0], c[1], c[2], 1.0]
            } else {
                dst
            }
        }
        mode => {
            let (cb, cs) = if is_classic(mode) {
                ([dst[0], dst[1], dst[2]], [s[0], s[1], s[2]])
            } else {
                (unpremult(dst), unpremult(s))
            };
            let bm = match non_separable(mode, cb, cs) {
                Some(v) => v,
                None => [0, 1, 2].map(|i| separable(mode, cb[i], cs[i]).unwrap_or(cs[i])),
            };
            let us = unpremult(s);
            let mut o = [0.0; 4];
            for i in 0..3 {
                o[i] = (1.0 - da) * sa * us[i] + (1.0 - sa) * dst[i] + sa * da * bm[i];
            }
            o[3] = union;
            o
        }
    };
    if p.preserve_transparency {
        out[3] = da;
    }
    if p.clamp {
        out = out.map(|v| v.clamp(0.0, 1.0));
    }
    if p.quantize8 {
        out = out.map(|v| (v * 255.0 + 0.5).floor() / 255.0);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normal_over_is_the_porter_duff_over() {
        let p = BlendParams::new(BlendMode::Normal);
        let d = [0.2, 0.4, 0.6, 1.0];
        let s = [0.25, 0.0, 0.0, 0.5];
        let o = blend(&p, d, s, [0.0; 4], 0, 0);
        for i in 0..4 {
            assert!((o[i] - (s[i] + d[i] * 0.5)).abs() < 1e-12, "{o:?}");
        }
    }

    #[test]
    fn luminescent_keeps_light_with_zero_alpha() {
        let d = [0.1, 0.1, 0.1, 1.0];
        let s = [0.5, 0.5, 0.5, 0.0];
        let n = blend(&BlendParams::new(BlendMode::Normal), d, s, [0.0; 4], 0, 0);
        let l = blend(
            &BlendParams::new(BlendMode::LuminescentPremul),
            d,
            s,
            [0.0; 4],
            0,
            0,
        );
        assert_eq!(n, d);
        assert!((l[0] - 0.6).abs() < 1e-12);
    }

    #[test]
    fn non_separable_modes_over_a_bright_grey_are_finite() {
        // A grey a little above 1 (white unpremultiplied on some GPUs, or HDR in 32 bit)
        // used to divide 0 by 0 in ClipColor.
        for b in [1.000_000_1, 1.5, -0.25] {
            for mode in [
                BlendMode::Hue,
                BlendMode::Saturation,
                BlendMode::Color,
                BlendMode::Luminosity,
            ] {
                let mut p = BlendParams::new(mode);
                p.clamp = false;
                let o = blend(&p, [b, b, b, 1.0], [0.2, 0.9, 0.8, 1.0], [0.0; 4], 0, 0);
                assert!(o.iter().all(|v| v.is_finite()), "{mode:?} over {b}: {o:?}");
            }
        }
    }

    #[test]
    fn dissolve_follows_alpha() {
        let p = BlendParams::new(BlendMode::Dissolve);
        let mut kept = 0;
        for y in 0..200 {
            for x in 0..200 {
                let o = blend(&p, [0.0; 4], [0.3, 0.3, 0.3, 0.3], [0.0; 4], x, y);
                kept += usize::from(o[3] == 1.0);
            }
        }
        let share = kept as f64 / 40_000.0;
        assert!((share - 0.3).abs() < 0.01, "{share}");
    }

    #[test]
    fn every_mode_is_identity_over_nothing_but_the_stencils() {
        // Over a fully transparent background every drawing mode shows the layer itself.
        let s = [0.3, 0.2, 0.1, 0.6];
        for mode in BlendMode::ALL {
            if matches!(
                mode,
                BlendMode::StencilAlpha
                    | BlendMode::StencilLuma
                    | BlendMode::SilhouetteAlpha
                    | BlendMode::SilhouetteLuma
                    | BlendMode::Dissolve
                    | BlendMode::DancingDissolve
            ) {
                continue;
            }
            let o = blend(&BlendParams::new(mode), [0.0; 4], s, [0.0; 4], 0, 0);
            for i in 0..4 {
                assert!((o[i] - s[i]).abs() < 1e-12, "{mode:?}: {o:?}");
            }
        }
    }
}
