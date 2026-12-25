// SPDX-License-Identifier: GPL-3.0-only
// The mean of the picture made larger and smaller around a point: by `numbers.x` in all, as a
// power of e, in `numbers.y` steps. Two of these are one with as many as both multiplied.

@fragment
fn fs_zoom(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let away = place(pos) - param.center;
    let n = i32(fx.numbers.y);
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < n; i = i + 1) {
        let by = exp(fx.numbers.x * ((f32(i) + 0.5) / fx.numbers.y - 0.5));
        sum = sum + at0(param.center + away * by);
    }
    return finished(sum / fx.numbers.y);
}
