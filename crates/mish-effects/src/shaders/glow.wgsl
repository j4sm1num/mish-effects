// SPDX-License-Identifier: GPL-3.0-only
// What is bright gives off light.

// The pixels as bright as the threshold, and a part of those that nearly are.
@fragment
fn fs_bright(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = at0(place(pos));
    if (c.a <= 0.0) {
        return vec4<f32>(0.0);
    }
    let v = to_screen(straight(c));
    let bright = max(v.r, max(v.g, v.b));
    let t = param.threshold;
    return finished(max(c, vec4<f32>(0.0)) * smoothstep(t - 0.1, t, bright));
}

@fragment
fn fs_glow(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = place(pos);
    let c = at0(p);
    var glow = soft1(p) * param.intensity;
    if (param.colors == 1u) {
        glow = vec4<f32>(param.color.rgb * glow.a, glow.a);
    }
    glow.a = clamp(glow.a, 0.0, 1.0);
    if (param.only != 0u) {
        return finished(glow);
    }
    let alpha = c.a + glow.a * (1.0 - c.a);
    var rgb = c.rgb + glow.rgb;
    if (param.mode == 1u) {
        rgb = c.rgb + glow.rgb * (1.0 - clamp(c.rgb, vec3<f32>(0.0), vec3<f32>(1.0)));
    }
    return finished(vec4<f32>(rgb, alpha));
}
