// SPDX-License-Identifier: GPL-3.0-only
// One mip level from the level above it: a 2×2 box filter on premultiplied color.

@group(0) @binding(0) var prev: texture_2d<f32>;

@fragment
fn fs_mip(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let i = vec2<i32>(pos.xy) * 2;
    let a = textureLoad(prev, i, 0) + textureLoad(prev, i + vec2<i32>(1, 0), 0);
    let b = textureLoad(prev, i + vec2<i32>(0, 1), 0) + textureLoad(prev, i + vec2<i32>(1, 1), 0);
    return (a + b) * 0.25;
}
