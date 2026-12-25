// SPDX-License-Identifier: GPL-3.0-only
// The mean of the picture turned around a point, `numbers.x` radians in `numbers.y` steps. Two
// of these one after the other are one with as many steps as both have multiplied.

@fragment
fn fs_spin(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    // Pixels of the layer: those of the picture may not be square.
    let scale = max(fx.scale, vec2<f32>(1e-6));
    let away = (place(pos) - param.center) / scale;
    let n = i32(fx.numbers.y);
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < n; i = i + 1) {
        let turn = fx.numbers.x * ((f32(i) + 0.5) / fx.numbers.y - 0.5);
        let s = sin(turn);
        let c = cos(turn);
        let there = vec2<f32>(away.x * c - away.y * s, away.x * s + away.y * c);
        sum = sum + at0(param.center + there * scale);
    }
    return finished(sum / fx.numbers.y);
}
