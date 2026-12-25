// SPDX-License-Identifier: GPL-3.0-only
// `numbers.xy` is how many places each way stand for a pixel, `numbers.zw` the size of the
// layer in pixels of the picture.

// The layer at a place counted in tiles.
fn tile_at(r: vec2<f32>) -> vec4<f32> {
    var c = r;
    let turn = fract(param.phase / 6.283185307179586);
    // Every other column, or row, is shifted.
    if (param.rows == 1u) {
        c.x = c.x + turn * abs(floor(c.y) - 2.0 * floor(floor(c.y) * 0.5));
    } else {
        c.y = c.y + turn * abs(floor(c.x) - 2.0 * floor(floor(c.x) * 0.5));
    }
    let k = floor(c);
    var q = c - k;
    if (param.mirror == 1u) {
        let odd = k - 2.0 * floor(k * 0.5);
        q = mix(q, 1.0 - q, odd);
    }
    // Not between its last pixels and the nothing around it.
    let half = 0.5 / max(fx.numbers.zw, vec2<f32>(1.0));
    return at0(from_layer(clamp(q, half, 1.0 - half)));
}

@fragment
fn fs_motion_tile(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let q = on_layer(place(pos));
    let size = max(fx.numbers.zw, vec2<f32>(1.0));
    let out = 0.5 * vec2<f32>(param.output_width, param.output_height);
    let inside = clamp((out - abs(q - 0.5)) * size + 0.5, vec2<f32>(0.0), vec2<f32>(1.0));
    let part = inside.x * inside.y;
    if (part <= 0.0) {
        return finished(vec4<f32>(0.0));
    }
    let tile = max(vec2<f32>(param.tile_width, param.tile_height), vec2<f32>(1e-3));
    let r = (q - on_layer(param.center)) / tile + 0.5;
    let n = vec2<i32>(fx.numbers.xy);
    var sum = vec4<f32>(0.0);
    for (var y = 0; y < n.y; y = y + 1) {
        for (var x = 0; x < n.x; x = x + 1) {
            let at = (vec2<f32>(f32(x), f32(y)) + 0.5) / fx.numbers.xy - 0.5;
            sum = sum + tile_at(r + at / (size * tile));
        }
    }
    return finished(sum / (fx.numbers.x * fx.numbers.y) * part);
}
