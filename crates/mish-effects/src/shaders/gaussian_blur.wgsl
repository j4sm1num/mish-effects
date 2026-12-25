// SPDX-License-Identifier: GPL-3.0-only
// The end of a blur that was made on a smaller picture, or keeps the outline.

@fragment
fn fs_gaussian(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = place(pos);
    let soft = soft1(p);
    if (param.keep_shape == 0u) {
        return finished(soft);
    }
    let own = at0(p);
    if (own.a <= 0.0) {
        return vec4<f32>(0.0);
    }
    // What is transparent around it has no colour to give.
    if (soft.a <= 1e-5) {
        return finished(own);
    }
    return covering(straight(soft), own.a);
}
