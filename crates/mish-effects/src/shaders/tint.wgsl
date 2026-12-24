// SPDX-License-Identifier: GPL-3.0-only
// On premultiplied colour throughout: the two colours are multiplied by the pixel's alpha, so
// nothing is divided by it.

@fragment
fn fs_tint(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = at0(place(pos));
    let light = dot(c.rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
    let tinted = param.black.rgb * (c.a - light) + param.white.rgb * light;
    return finished(vec4<f32>(mix(c.rgb, tinted, param.amount), c.a));
}
