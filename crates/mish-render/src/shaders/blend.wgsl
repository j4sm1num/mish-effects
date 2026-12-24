// SPDX-License-Identifier: GPL-3.0-only
// Blending modes. The CPU reference with the formulas is src/blend.rs; keep both in step.
// Mode numbers follow BlendMode::ALL.

struct BlendU {
    mode: u32,
    seed: u32,
    // bit 0 preserve transparency, bit 1 clamp, bit 2 quantize to 8 bits, bit 3 matte,
    // bit 4 an adjustment layer
    flags: u32,
    matte_mode: u32,
    // the texture's corner in the whole frame, for the dissolve pattern
    origin: vec2<u32>,
    pad: vec2<u32>,
};

@group(0) @binding(0) var<uniform> bu: BlendU;
@group(0) @binding(1) var below: texture_2d<f32>;
@group(0) @binding(2) var layer: texture_2d<f32>;
@group(0) @binding(3) var matte: texture_2d<f32>;
// What an adjustment layer puts in place of what is below, as far as `layer` covers it.
@group(0) @binding(4) var instead: texture_2d<f32>;

const LUMA_709 = vec3<f32>(0.2126, 0.7152, 0.0722);
const LUMA_NS = vec3<f32>(0.3, 0.59, 0.11);

fn hash_u(x: u32, y: u32, seed: u32) -> u32 {
    var v = x * 0x9E3779B9u + y * 0x85EBCA6Bu + seed * 0xC2B2AE35u;
    v = v * 747796405u + 2891336453u;
    let w = ((v >> ((v >> 28u) + 4u)) ^ v) * 277803737u;
    return (w >> 22u) ^ w;
}

fn hash01(x: u32, y: u32, seed: u32) -> f32 {
    return f32(hash_u(x, y, seed) >> 8u) / 16777216.0;
}

fn unpremult(c: vec4<f32>) -> vec3<f32> {
    if (c.a > 0.0) {
        // WGSL division is accurate to 2.5 ulp, so white (c == a) may come out just under
        // 1 and land on the wrong side of a threshold. Make that case exact, as on the CPU.
        return select(c.rgb / c.a, vec3<f32>(1.0), c.rgb == vec3<f32>(c.a));
    }
    return vec3<f32>(0.0);
}

fn screen1(b: f32, s: f32) -> f32 { return b + s - b * s; }

fn color_burn(b: f32, s: f32) -> f32 {
    // WHITE_EPS in blend.rs: unpremultiplied white may come out a little under 1.
    if (b >= 1.0 - 1.0 / 1048576.0) { return 1.0; }
    if (s <= 0.0) { return 0.0; }
    return 1.0 - min((1.0 - b) / s, 1.0);
}

fn color_dodge(b: f32, s: f32) -> f32 {
    if (b <= 0.0) { return 0.0; }
    if (s >= 1.0) { return 1.0; }
    return min(b / (1.0 - s), 1.0);
}

fn hard_light(b: f32, s: f32) -> f32 {
    if (s <= 0.5) { return b * 2.0 * s; }
    return screen1(b, 2.0 * s - 1.0);
}

fn soft_light(b: f32, s: f32) -> f32 {
    if (s <= 0.5) { return b - (1.0 - 2.0 * s) * b * (1.0 - b); }
    var d: f32;
    if (b <= 0.25) {
        d = ((16.0 * b - 12.0) * b + 4.0) * b;
    } else {
        d = sqrt(max(b, 0.0));
    }
    return b + (2.0 * s - 1.0) * (d - b);
}

fn separable(mode: u32, b: f32, s: f32) -> f32 {
    switch mode {
        case 3u: { return min(b, s); }
        case 4u: { return b * s; }
        case 5u, 6u: { return color_burn(b, s); }
        case 7u: { return b + s - 1.0; }
        case 10u: { return max(b, s); }
        case 11u: { return screen1(b, s); }
        case 12u, 13u: { return color_dodge(b, s); }
        case 14u: { return b + s; }
        case 16u: { return hard_light(s, b); }
        case 17u: { return soft_light(b, s); }
        case 18u: { return hard_light(b, s); }
        case 19u: { return b + 2.0 * s - 1.0; }
        case 20u: {
            if (s <= 0.5) { return color_burn(b, 2.0 * s); }
            return color_dodge(b, 2.0 * s - 1.0);
        }
        case 21u: {
            if (s <= 0.5) { return min(b, 2.0 * s); }
            return max(b, 2.0 * s - 1.0);
        }
        case 22u: {
            if (b + s >= 1.0) { return 1.0; }
            return 0.0;
        }
        case 23u, 24u: { return abs(b - s); }
        case 25u: { return b + s - 2.0 * b * s; }
        case 26u: { return b - s; }
        case 27u: {
            if (s > 0.0) { return b / s; }
            if (b > 0.0) { return 1.0; }
            return 0.0;
        }
        default: { return s; }
    }
}

fn lum(c: vec3<f32>) -> f32 { return dot(c, LUMA_NS); }

fn clip_color(c0: vec3<f32>) -> vec3<f32> {
    var c = c0;
    let l = lum(c);
    let n = min(min(c.r, c.g), c.b);
    let x = max(max(c.r, c.g), c.b);
    // A grey has n = x = l: nothing to clip, and the formulas would divide 0 by 0.
    if (n < 0.0 && l > n) {
        c = l + (c - l) * l / (l - n);
    }
    if (x > 1.0 && x > l) {
        c = l + (c - l) * (1.0 - l) / (x - l);
    }
    return c;
}

fn set_lum(c: vec3<f32>, l: f32) -> vec3<f32> {
    let d = l - lum(c);
    return clip_color(c + d);
}

fn sat(c: vec3<f32>) -> f32 {
    return max(max(c.r, c.g), c.b) - min(min(c.r, c.g), c.b);
}

fn set_sat(c: vec3<f32>, s: f32) -> vec3<f32> {
    let n = min(min(c.r, c.g), c.b);
    let x = max(max(c.r, c.g), c.b);
    if (x > n) {
        return (c - n) * s / (x - n);
    }
    return vec3<f32>(0.0);
}

fn non_separable(mode: u32, b: vec3<f32>, s: vec3<f32>) -> vec3<f32> {
    switch mode {
        case 8u: {
            if (lum(s) < lum(b)) { return s; }
            return b;
        }
        case 15u: {
            if (lum(s) > lum(b)) { return s; }
            return b;
        }
        case 28u: { return set_lum(set_sat(s, sat(b)), lum(b)); }
        case 29u: { return set_lum(set_sat(b, sat(s)), lum(b)); }
        case 30u: { return set_lum(s, lum(b)); }
        default: { return set_lum(b, lum(s)); }
    }
}

fn matte_factor(mode: u32, m: vec4<f32>) -> f32 {
    // Clamped to 0..1 like matte_factor in blend.rs (HDR mattes in 32 bit mode).
    let luma = dot(m.rgb, LUMA_709);
    var f: f32;
    switch mode {
        case 0u: { f = m.a; }
        case 1u: { f = 1.0 - m.a; }
        case 2u: { f = luma; }
        default: { f = 1.0 - luma; }
    }
    return clamp(f, 0.0, 1.0);
}

fn blend_px(dst: vec4<f32>, src0: vec4<f32>, mt: vec4<f32>, px: vec2<u32>) -> vec4<f32> {
    let mode = bu.mode;
    var s = src0;
    if ((bu.flags & 8u) != 0u) {
        s = s * matte_factor(bu.matte_mode, mt);
    }
    let preserve = (bu.flags & 1u) != 0u;
    if (preserve) {
        s = s * dst.a;
    }
    let sa = s.a;
    let da = dst.a;
    let uni = sa + da - sa * da;
    var o: vec4<f32>;
    switch mode {
        case 9u: { o = vec4<f32>(s.rgb + dst.rgb, uni); }
        case 36u: { o = vec4<f32>(s.rgb + dst.rgb, min(sa + da, 1.0)); }
        case 37u: { o = vec4<f32>(s.rgb + (1.0 - sa) * dst.rgb, uni); }
        case 32u, 33u, 34u, 35u: {
            let luma = dot(s.rgb, LUMA_709);
            var f: f32;
            if (mode == 32u) { f = sa; }
            else if (mode == 33u) { f = luma; }
            else if (mode == 34u) { f = 1.0 - sa; }
            else { f = 1.0 - luma; }
            o = dst * f;
        }
        case 1u, 2u: {
            if (hash01(px.x, px.y, bu.seed) < sa) {
                o = vec4<f32>(unpremult(s), 1.0);
            } else {
                o = dst;
            }
        }
        default: {
            let classic = mode == 6u || mode == 13u || mode == 24u;
            var cb: vec3<f32>;
            var cs: vec3<f32>;
            if (classic) {
                cb = dst.rgb;
                cs = s.rgb;
            } else {
                cb = unpremult(dst);
                cs = unpremult(s);
            }
            var bm: vec3<f32>;
            if (mode == 8u || mode == 15u || (mode >= 28u && mode <= 31u)) {
                bm = non_separable(mode, cb, cs);
            } else {
                bm = vec3<f32>(separable(mode, cb.r, cs.r), separable(mode, cb.g, cs.g), separable(mode, cb.b, cs.b));
            }
            let us = unpremult(s);
            o = vec4<f32>((1.0 - da) * sa * us + (1.0 - sa) * dst.rgb + sa * da * bm, uni);
        }
    }
    if (preserve) {
        o.a = da;
    }
    if ((bu.flags & 2u) != 0u) {
        o = clamp(o, vec4<f32>(0.0), vec4<f32>(1.0));
    }
    if ((bu.flags & 4u) != 0u) {
        o = floor(o * 255.0 + 0.5) / 255.0;
    }
    return o;
}

fn adjusted(d: vec4<f32>, s: vec4<f32>, cover: f32) -> vec4<f32> {
    var o = mix(d, s, cover);
    if ((bu.flags & 1u) != 0u) {
        o = vec4<f32>(unpremult(o) * d.a, d.a);
    }
    if ((bu.flags & 2u) != 0u) {
        o = clamp(o, vec4<f32>(0.0), vec4<f32>(1.0));
    }
    if ((bu.flags & 4u) != 0u) {
        o = floor(o * 255.0 + 0.5) / 255.0;
    }
    return o;
}

@fragment
fn fs_blend(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = vec2<i32>(pos.xy);
    let d = textureLoad(below, p, 0);
    let s = textureLoad(layer, p, 0);
    var m = vec4<f32>(0.0);
    if ((bu.flags & 8u) != 0u) {
        m = textureLoad(matte, p, 0);
    }
    if ((bu.flags & 16u) != 0u) {
        var cover = s.a;
        if ((bu.flags & 8u) != 0u) {
            cover = cover * matte_factor(bu.matte_mode, m);
        }
        return stored(adjusted(d, textureLoad(instead, p, 0), cover));
    }
    return stored(blend_px(d, s, m, vec2<u32>(p) + bu.origin));
}
