// SPDX-License-Identifier: GPL-3.0-only
// Shadows, middle tones and highlights overlap smoothly and add up to one, so the same shift in
// all three moves every colour alike.

@fragment
fn fs_color_balance(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = at0(place(pos));
    if (c.a <= 0.0) {
        return finished(c);
    }
    let v = to_screen(straight(c));
    let l = clamp(lightness(v), 0.0, 1.0);
    let dark = (1.0 - l) * (1.0 - l);
    let light = l * l;
    let shadows = vec3<f32>(param.shadow_red, param.shadow_green, param.shadow_blue);
    let middle = vec3<f32>(param.middle_red, param.middle_green, param.middle_blue);
    let highlights = vec3<f32>(param.light_red, param.light_green, param.light_blue);
    var shift = 0.5 * (shadows * dark + middle * (1.0 - dark - light) + highlights * light);
    if (param.keep_light != 0u) {
        shift = shift - lightness(shift);
    }
    return covering(from_screen(v + shift), c.a);
}
