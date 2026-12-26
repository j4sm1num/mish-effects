// SPDX-License-Identifier: GPL-3.0-only

// What is left of `c` where it is this bright.
fn left(c: vec4<f32>, bright: f32) -> vec4<f32> {
    if (param.completion >= 1.0) {
        return finished(vec4<f32>(0.0));
    }
    let light = select(bright, 1.0 - bright, param.invert == 1u);
    let soft = max(param.softness, 1e-3);
    let t = clamp((light - param.completion * (1.0 + soft)) / soft + 1.0, 0.0, 1.0);
    return finished(c * (t * t * (3.0 - 2.0 * t)));
}

// By the layer itself.
@fragment
fn fs_gradient_wipe(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = at0(place(pos));
    if (c.a <= 0.0) {
        return finished(vec4<f32>(0.0));
    }
    return left(c, brightness(vec4<f32>(c.rgb / c.a, 1.0)));
}

// By another one.
@fragment
fn fs_gradient_wipe_by(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = place(pos);
    return left(at0(p), brightness(map1(p)));
}
