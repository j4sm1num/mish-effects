// SPDX-License-Identifier: GPL-3.0-only
@fragment
fn fs_tritone(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = at0(place(pos));
    if (c.a <= 0.0) {
        return finished(c);
    }
    let v = to_screen(straight(c));
    let l = lightness(v);
    let dark = to_screen(param.shadows.rgb);
    let middle = to_screen(param.middle.rgb);
    let light = to_screen(param.highlights.rgb);
    var toned = mix(dark, middle, clamp(l * 2.0, 0.0, 1.0));
    if (l > 0.5) {
        // Brighter than white stays brighter.
        toned = mix(middle, light, min(l * 2.0 - 1.0, 1.0)) * max(l, 1.0);
    }
    return covering(from_screen(mix(v, toned, param.amount)), c.a);
}
