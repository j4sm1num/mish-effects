// SPDX-License-Identifier: GPL-3.0-only
// Draws one layer into composition space: inverse transform per pixel, filtered sampling
// with mip levels, motion blur samples averaged, opacity applied. Premultiplied output.
// Filtering is computed here with textureLoad, so 32-bit float sources need no
// filterable-texture feature and every backend computes the same arithmetic.

struct LayerU {
    // 0 solid, 1 texture, 2 texture already in composition space
    kind: u32,
    n: u32,
    // bit 0: adjustment layer (color from below, coverage from the source)
    // bit 1: the coverage alone
    flags: u32,
    levels: u32,
    solid: vec4<f32>,
    size: vec4<f32>,
    // x: 0 no masks, 1 looked up by the pixel of the frame, 2 by the place in the source
    mask: vec4<u32>,
    m0: vec4<f32>,
    m1: vec4<f32>,
};

struct Sample {
    // a, b, c, opacity
    r0: vec4<f32>,
    // d, e, f, lod
    r1: vec4<f32>,
};

struct Samples {
    s: array<Sample, 128>,
};

@group(0) @binding(0) var<uniform> lu: LayerU;
@group(0) @binding(1) var<uniform> ss: Samples;
@group(0) @binding(2) var src: texture_2d<f32>;
@group(0) @binding(3) var below: texture_2d<f32>;
@group(0) @binding(4) var masks: texture_2d<f32>;

fn mask_texel(c: vec2<i32>) -> f32 {
    // Past the end what was at it goes on.
    let last = vec2<i32>(textureDimensions(masks)) - 1;
    return textureLoad(masks, clamp(c, vec2<i32>(0), last), 0).x;
}

// What the masks leave at pixel `p` of the frame, which is at `q` in the source.
fn left_by_masks(p: vec2<f32>, q: vec2<f32>) -> f32 {
    if (lu.mask.x == 0u) {
        return 1.0;
    }
    var at = p;
    if (lu.mask.x == 2u) {
        at = q;
    }
    let v = vec3<f32>(at, 1.0);
    let c = vec2<f32>(dot(lu.m0.xyz, v), dot(lu.m1.xyz, v)) - 0.5;
    if (lu.mask.x == 1u) {
        return mask_texel(vec2<i32>(round(c)));
    }
    let f = floor(c);
    let i = vec2<i32>(f);
    let t = c - f;
    let a = mix(mask_texel(i), mask_texel(i + vec2<i32>(1, 0)), t.x);
    let b = mix(mask_texel(i + vec2<i32>(0, 1)), mask_texel(i + vec2<i32>(1, 1)), t.x);
    return mix(a, b, t.y);
}

fn texel(c: vec2<i32>, dims: vec2<i32>, level: i32) -> vec4<f32> {
    if (c.x < 0 || c.y < 0 || c.x >= dims.x || c.y >= dims.y) {
        return vec4<f32>(0.0);
    }
    return textureLoad(src, c, level);
}

fn bilinear(q: vec2<f32>, level: i32) -> vec4<f32> {
    let dims = vec2<i32>(textureDimensions(src, level));
    // An odd side is not halved exactly, and one of a pixel stays: those go by the real
    // sizes. The others do not, for a division need not be exact even where it comes out
    // even (Direct3D), and a picture at its own size has to stay as sharp as it is.
    let whole = vec2<i32>(textureDimensions(src, 0));
    let halved = q / exp2(f32(level));
    let real = q * vec2<f32>(dims) / vec2<f32>(whole);
    let c = select(real, halved, dims * (1 << u32(level)) == whole) - 0.5;
    let f = floor(c);
    let i = vec2<i32>(f);
    let t = c - f;
    let a = mix(texel(i, dims, level), texel(i + vec2<i32>(1, 0), dims, level), t.x);
    let b = mix(texel(i + vec2<i32>(0, 1), dims, level), texel(i + vec2<i32>(1, 1), dims, level), t.x);
    return mix(a, b, t.y);
}

fn sample_texture(q: vec2<f32>, lod: f32) -> vec4<f32> {
    let top = f32(lu.levels - 1u);
    let l = clamp(lod, 0.0, top);
    let l0 = floor(l);
    let l1 = min(l0 + 1.0, top);
    let a = bilinear(q, i32(l0));
    if (l1 == l0 || l == l0) {
        return a;
    }
    return mix(a, bilinear(q, i32(l1)), l - l0);
}

fn sample_solid(q: vec2<f32>, s: Sample) -> vec4<f32> {
    // How much of the pixel's own box the rectangle 0..size covers: the same as bilinear
    // filtering of a texture of the solid with transparent surroundings. The box is as wide
    // in the layer's x and y as one pixel is there, but at least one texel.
    let fw = max(vec2<f32>(length(s.r0.xy), length(s.r1.xy)), vec2<f32>(1.0));
    let d = min(q, lu.size.xy - q);
    let edge = clamp(0.5 + d / fw, vec2<f32>(0.0), vec2<f32>(1.0));
    // A solid thinner than the box never fills it.
    let cov = min(edge, lu.size.xy / fw);
    return lu.solid * (cov.x * cov.y);
}

@fragment
fn fs_layer(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let ip = vec2<i32>(pos.xy);
    var acc = vec4<f32>(0.0);
    if (lu.kind == 2u) {
        acc = textureLoad(src, ip, 0) * (ss.s[0].r0.w * left_by_masks(pos.xy, pos.xy));
    } else {
        let p = vec3<f32>(pos.xy, 1.0);
        for (var i = 0u; i < lu.n; i = i + 1u) {
            let s = ss.s[i];
            let q = vec2<f32>(dot(s.r0.xyz, p), dot(s.r1.xyz, p));
            var v: vec4<f32>;
            if (lu.kind == 0u) {
                v = sample_solid(q, s);
            } else {
                v = sample_texture(q, s.r1.w);
            }
            acc = acc + v * (s.r0.w * left_by_masks(pos.xy, q));
        }
        acc = acc / f32(max(lu.n, 1u));
    }
    if ((lu.flags & 2u) != 0u) {
        return stored(vec4<f32>(acc.a));
    }
    if ((lu.flags & 1u) != 0u) {
        return stored(textureLoad(below, ip, 0) * acc.a);
    }
    return stored(acc);
}
