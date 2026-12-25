// SPDX-License-Identifier: GPL-3.0-only

@fragment
fn fs_mirror(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = place(pos);
    let scale = max(fx.scale, vec2<f32>(1e-6));
    let away = (p - param.center) / scale;
    let side = vec2<f32>(cos(param.angle), sin(param.angle));
    let far = max(dot(away, side), 0.0);
    return finished(at0(param.center + (away - 2.0 * far * side) * scale));
}
