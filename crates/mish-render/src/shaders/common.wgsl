// SPDX-License-Identifier: GPL-3.0-only
// Shared by every pass: one triangle that covers the target.

@vertex
fn vs_fullscreen(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

// 1 when the target keeps halves. Set by `pipeline`.
override STORE_HALF: u32 = 0u;

// What a pass returns, as its target will keep it: every pass ends with this.
// How a float becomes a half on the way into a texture is up to the driver. Some cut the
// rest off, Apple's among them: then every pass darkens the picture, and a 1.0 that came
// out one bit short loses a whole step. A value that already is a half has nothing to lose.
fn stored(v: vec4<f32>) -> vec4<f32> {
    if (STORE_HALF == 0u) {
        return v;
    }
    let bits = bitcast<vec4<u32>>(v);
    let sign = bits & vec4<u32>(0x80000000u);
    let size = bits ^ sign;
    // To the nearest, a tie to the even one, by the thirteen bits that a half does not have.
    let odd = (size >> vec4<u32>(13u)) & vec4<u32>(1u);
    let near = (size + 0x0fffu + odd) & vec4<u32>(0xffffe000u);
    // Below 2^-14 halves are evenly spaced, 2^-24 apart.
    let even = round(bitcast<vec4<f32>>(size) * 16777216.0) / 16777216.0;
    let kept = select(near, bitcast<vec4<u32>>(even), size < vec4<u32>(0x38800000u));
    // Infinities and what is no number stay as they are.
    return bitcast<vec4<f32>>(select(kept, size, size >= vec4<u32>(0x7f800000u)) | sign);
}
