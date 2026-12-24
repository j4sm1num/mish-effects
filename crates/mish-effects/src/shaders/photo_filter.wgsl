// SPDX-License-Identifier: GPL-3.0-only
// A coloured glass in front of the lens: it lets a part of the light through.

@fragment
fn fs_photo_filter(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = at0(place(pos));
    if (c.a <= 0.0) {
        return finished(c);
    }
    let v = to_light(straight(c));
    let glass = max(to_light(param.color.rgb), vec3<f32>(0.0));
    var out = mix(v, v * glass, param.density);
    if (param.keep_light != 0u) {
        let before = lightness(v);
        let after = lightness(out);
        if (before > 0.0 && after > 0.0) {
            out = out * min(before / max(after, 1e-9), 100.0);
        }
    }
    return covering(from_light(out), c.a);
}
