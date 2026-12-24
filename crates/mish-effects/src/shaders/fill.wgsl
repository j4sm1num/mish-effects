// SPDX-License-Identifier: GPL-3.0-only

@fragment
fn fs_fill(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = at0(place(pos));
    return finished(vec4<f32>(mix(c.rgb, param.color.rgb * c.a, param.amount), c.a));
}
