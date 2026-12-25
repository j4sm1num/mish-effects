// SPDX-License-Identifier: GPL-3.0-only
// `numbers` are the rows of the way back, from a length in this picture to one in the source.

fn back_from(d: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(dot(fx.numbers.xy, d), dot(fx.numbers.zw, d));
}

@fragment
fn fs_transform(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = place(pos);
    // How many pixels of the source come to one here. A few places in it stand for them.
    let wide = max(length(fx.numbers.xz), length(fx.numbers.yw));
    let n = i32(clamp(ceil(wide - 1e-3), 1.0, 5.0));
    var sum = vec4<f32>(0.0);
    for (var y = 0; y < n; y = y + 1) {
        for (var x = 0; x < n; x = x + 1) {
            let at = (vec2<f32>(f32(x), f32(y)) + 0.5) / f32(n) - 0.5;
            sum = sum + at0(param.anchor + back_from(p + at - param.position));
        }
    }
    return finished(sum / f32(n * n) * param.opacity);
}

// Scaled to nothing.
@fragment
fn fs_nothing(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    return finished(vec4<f32>(0.0));
}
