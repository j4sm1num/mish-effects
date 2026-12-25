// SPDX-License-Identifier: GPL-3.0-only

@fragment
fn fs_gradient_wipe(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = at0(place(pos));
    if (param.completion >= 1.0 || c.a <= 0.0) {
        return finished(vec4<f32>(0.0));
    }
    // As bright as it looks on a screen.
    let seen = clamp(to_screen(c.rgb / c.a), vec3<f32>(0.0), vec3<f32>(1.0));
    var light = dot(seen, vec3<f32>(0.2126, 0.7152, 0.0722));
    if (param.invert == 1u) {
        light = 1.0 - light;
    }
    let soft = max(param.softness, 1e-3);
    let t = clamp((light - param.completion * (1.0 + soft)) / soft + 1.0, 0.0, 1.0);
    return finished(c * (t * t * (3.0 - 2.0 * t)));
}
