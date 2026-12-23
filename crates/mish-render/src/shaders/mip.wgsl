// SPDX-License-Identifier: GPL-3.0-only
// One mip level from the level above it: the mean of what each pixel covers there, on
// premultiplied color. That is 2 pixels of an even side, 2 and a bit of an odd one, so
// nothing is lost at its end, and the one there is of a side of one pixel.

@group(0) @binding(0) var prev: texture_2d<f32>;

// How much of each of three pixels from `2 i` on pixel `i` of the smaller side covers.
fn parts(i: i32, side: i32) -> vec3<f32> {
    if (side == 1) {
        return vec3<f32>(1.0, 0.0, 0.0);
    }
    if ((side & 1) == 0) {
        return vec3<f32>(0.5, 0.5, 0.0);
    }
    let n = side / 2;
    return vec3<f32>(f32(n - i), f32(n), f32(i + 1)) / f32(side);
}

@fragment
fn fs_mip(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(prev));
    let p = vec2<i32>(pos.xy);
    let x = parts(p.x, size.x);
    let y = parts(p.y, size.y);
    var sum = vec4<f32>(0.0);
    for (var j = 0; j < 3; j = j + 1) {
        for (var i = 0; i < 3; i = i + 1) {
            let part = x[i] * y[j];
            // Past the end there is nothing to read.
            if (part > 0.0) {
                sum = sum + textureLoad(prev, p * 2 + vec2<i32>(i, j), 0) * part;
            }
        }
    }
    return stored(sum);
}
