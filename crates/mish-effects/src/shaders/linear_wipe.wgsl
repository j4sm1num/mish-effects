// SPDX-License-Identifier: GPL-3.0-only
// `numbers.xy` is the way the edge goes, `numbers.z` how far along it the layer is gone, and
// `numbers.w` one by the width of the edge.

@fragment
fn fs_linear_wipe(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = place(pos);
    if (param.completion >= 1.0) {
        return finished(vec4<f32>(0.0));
    }
    let t = clamp((dot(p, fx.numbers.xy) - fx.numbers.z) * fx.numbers.w, 0.0, 1.0);
    return finished(at0(p) * (t * t * (3.0 - 2.0 * t)));
}
