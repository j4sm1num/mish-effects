// SPDX-License-Identifier: GPL-3.0-only
// Phase 0 shaders: a fullscreen triangle, a solid fill and the 8-bit output pass.

struct FillParams {
    color: vec4<f32>,
};

@group(0) @binding(0) var<uniform> fill: FillParams;
@group(0) @binding(0) var working: texture_2d<f32>;

@vertex
fn vs_fullscreen(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}

@fragment
fn fs_fill() -> @location(0) vec4<f32> {
    // Premultiplied: rgb already carries alpha.
    return vec4<f32>(fill.color.rgb * fill.color.a, fill.color.a);
}

@fragment
fn fs_output(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    // 8-bit output: clamp, then let the unorm target round to the nearest code value.
    let c = textureLoad(working, vec2<i32>(pos.xy), 0);
    return clamp(c, vec4<f32>(0.0), vec4<f32>(1.0));
}
