// SPDX-License-Identifier: GPL-3.0-only
// The layer's own shape, moved and soft, under it.

@fragment
fn fs_shadow(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = place(pos);
    let c = at0(p);
    let a = clamp(soft1(p - fx.numbers.xy).a, 0.0, 1.0) * param.opacity;
    let shadow = vec4<f32>(param.color.rgb * a, a);
    if (param.only != 0u) {
        return finished(shadow);
    }
    return finished(c + shadow * (1.0 - clamp(c.a, 0.0, 1.0)));
}
