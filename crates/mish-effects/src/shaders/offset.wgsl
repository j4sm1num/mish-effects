// SPDX-License-Identifier: GPL-3.0-only

@fragment
fn fs_offset(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = place(pos);
    let own = at0(p);
    let q = on_layer(p);
    // What an earlier effect made around the layer stays there.
    if (any(q < vec2<f32>(0.0)) || any(q > vec2<f32>(1.0))) {
        return finished(own);
    }
    let shift = on_layer(param.center) - 0.5;
    return finished(mix(tiled(q - shift), own, param.original));
}
