// SPDX-License-Identifier: GPL-3.0-only
// Color conversion pass: footage into the working space, the working space to output.
// The engine appends `fn mish_convert(px: vec4<f32>) -> vec4<f32>` (an OCIO function or
// the identity) after this text.

struct ConvU {
    // bit 0 input is straight alpha, bit 1 ignore input alpha, bit 2 decode sRGB,
    // bit 3 encode sRGB, bit 4 write straight alpha, bit 5 clamp to 0..1
    flags: u32,
    pad0: u32,
    pad1: u32,
    pad2: u32,
};

@group(0) @binding(0) var input: texture_2d<f32>;
@group(0) @binding(1) var<uniform> cu: ConvU;

fn srgb_to_linear(v: vec3<f32>) -> vec3<f32> {
    let a = abs(v);
    let lo = a / 12.92;
    let hi = pow((a + 0.055) / 1.055, vec3<f32>(2.4));
    return sign(v) * select(hi, lo, a <= vec3<f32>(0.04045));
}

fn linear_to_srgb(v: vec3<f32>) -> vec3<f32> {
    let a = abs(v);
    let lo = a * 12.92;
    let hi = 1.055 * pow(a, vec3<f32>(1.0 / 2.4)) - 0.055;
    return sign(v) * select(hi, lo, a <= vec3<f32>(0.0031308));
}

@fragment
fn fs_convert(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = textureLoad(input, vec2<i32>(pos.xy), 0);
    var a = c.a;
    var s: vec3<f32>;
    if ((cu.flags & 2u) != 0u) {
        a = 1.0;
        s = c.rgb;
    } else if ((cu.flags & 1u) != 0u) {
        s = c.rgb;
    } else if (a > 0.0) {
        s = c.rgb / a;
    } else {
        s = vec3<f32>(0.0);
    }
    if ((cu.flags & 4u) != 0u) {
        s = srgb_to_linear(s);
    }
    s = mish_convert(vec4<f32>(s, 1.0)).rgb;
    if ((cu.flags & 8u) != 0u) {
        s = linear_to_srgb(s);
    }
    var o: vec4<f32>;
    if ((cu.flags & 16u) != 0u) {
        o = vec4<f32>(s, a);
    } else {
        o = vec4<f32>(s * a, a);
    }
    if ((cu.flags & 32u) != 0u) {
        o = clamp(o, vec4<f32>(0.0), vec4<f32>(1.0));
    }
    return o;
}
