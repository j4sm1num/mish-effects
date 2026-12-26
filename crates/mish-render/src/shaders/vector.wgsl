// SPDX-License-Identifier: GPL-3.0-only
// Shapes and masks. Coverage comes from the CPU, exact for every pixel; here it is painted,
// made soft and put together.

struct VectorU {
    // Paint: 0 colour, 1 linear gradient, 2 radial one, 3 pixels as they are. Masks: the mode.
    kind: u32,
    // Bit 0: there is something below or before. Bit 1: inverted. Bit 2: the mask is on
    // another grid than this one. Bit 3: along y.
    flags: u32,
    reach: u32,
    pad: u32,
    // Where the first pixel of the coverage, or of the pixels, is.
    origin: vec2<i32>,
    opacity: f32,
    base: f32,
    color: vec4<f32>,
    // From here to where the gradient or the mask is looked up.
    r0: vec4<f32>,
    r1: vec4<f32>,
    // Weights of a soft edge from the middle outwards.
    weights: array<vec4<f32>, 8>,
};

@group(0) @binding(0) var<uniform> u: VectorU;
@group(0) @binding(1) var cover: texture_2d<f32>;
@group(0) @binding(2) var before: texture_2d<f32>;
@group(0) @binding(3) var ramp: texture_2d<f32>;

fn covered(p: vec2<i32>) -> f32 {
    let q = p - u.origin;
    let d = vec2<i32>(textureDimensions(cover));
    if (q.x < 0 || q.y < 0 || q.x >= d.x || q.y >= d.y) {
        return 0.0;
    }
    return textureLoad(cover, q, 0).x;
}

fn moved(p: vec2<f32>) -> vec2<f32> {
    let v = vec3<f32>(p, 1.0);
    return vec2<f32>(dot(u.r0.xyz, v), dot(u.r1.xyz, v));
}

fn paint(p: vec2<f32>) -> vec4<f32> {
    if (u.kind == 0u) {
        return u.color;
    }
    let q = moved(p);
    var t = q.x;
    if (u.kind == 2u) {
        t = length(q);
    }
    let n = i32(textureDimensions(ramp).x);
    let at = clamp(t, 0.0, 1.0) * f32(n - 1);
    let i = min(i32(at), n - 1);
    let a = textureLoad(ramp, vec2<i32>(i, 0), 0);
    let b = textureLoad(ramp, vec2<i32>(min(i + 1, n - 1), 0), 0);
    return mix(a, b, at - f32(i));
}

@fragment
fn fs_paint(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let ip = vec2<i32>(pos.xy);
    var under = vec4<f32>(0.0);
    if ((u.flags & 1u) != 0u) {
        under = textureLoad(before, ip, 0);
    }
    var over = vec4<f32>(0.0);
    if (u.kind == 3u) {
        let q = ip - u.origin;
        let d = vec2<i32>(textureDimensions(ramp));
        if (q.x < 0 || q.y < 0 || q.x >= d.x || q.y >= d.y) {
            return under;
        }
        over = textureLoad(ramp, q, 0) * u.opacity;
    } else {
        let c = covered(ip) * u.opacity;
        if (c <= 0.0) {
            return under;
        }
        over = paint(pos.xy) * c;
    }
    return stored(over + under * (1.0 - over.a));
}

@fragment
fn fs_soften(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let ip = vec2<i32>(pos.xy);
    var step = vec2<i32>(1, 0);
    if ((u.flags & 8u) != 0u) {
        step = vec2<i32>(0, 1);
    }
    var sum = covered(ip) * u.weights[0].x;
    for (var i = 1; i < i32(u.reach); i = i + 1) {
        let w = u.weights[i / 4][i % 4];
        sum = sum + (covered(ip - step * i) + covered(ip + step * i)) * w;
    }
    return vec4<f32>(sum);
}

fn mask_at(pos: vec2<f32>) -> f32 {
    if ((u.flags & 4u) == 0u) {
        return covered(vec2<i32>(pos));
    }
    let c = moved(pos) - 0.5;
    let f = floor(c);
    let i = vec2<i32>(f);
    let t = c - f;
    let a = mix(covered(i), covered(i + vec2<i32>(1, 0)), t.x);
    let b = mix(covered(i + vec2<i32>(0, 1)), covered(i + vec2<i32>(1, 1)), t.x);
    return mix(a, b, t.y);
}

// The masks above and this one.
@fragment
fn fs_join(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    var a = u.base;
    if ((u.flags & 1u) != 0u) {
        a = textureLoad(before, vec2<i32>(pos.xy), 0).x;
    }
    var m = mask_at(pos.xy);
    if ((u.flags & 2u) != 0u) {
        m = 1.0 - m;
    }
    m = m * u.opacity;
    switch u.kind {
        case 1u: { a = a + m * (1.0 - a); }
        case 2u: { a = a * (1.0 - m); }
        case 3u: { a = a * m; }
        case 4u: { a = max(a, m); }
        case 5u: { a = min(a, m); }
        case 6u: { a = abs(a - m); }
        default: {}
    }
    return vec4<f32>(a);
}
