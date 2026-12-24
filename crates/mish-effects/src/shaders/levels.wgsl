// SPDX-License-Identifier: GPL-3.0-only
// What is between the two input levels is spread between the two output levels.

fn level(x: vec3<f32>) -> vec3<f32> {
    let wide = param.white - param.black;
    // Both at one place: a hard edge there.
    let span = select(max(wide, 1e-4), min(wide, -1e-4), wide < 0.0);
    var v = (x - param.black) / span;
    if (param.clip_black != 0u) {
        v = max(v, vec3<f32>(0.0));
    }
    if (param.clip_white != 0u) {
        v = min(v, vec3<f32>(1.0));
    }
    return param.out_black + power(v, 1.0 / param.gamma) * (param.out_white - param.out_black);
}

@fragment
fn fs_levels(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = at0(place(pos));
    if (c.a <= 0.0) {
        return finished(c);
    }
    if (param.channel == 4u) {
        let a = clamp(level(vec3<f32>(c.a)).x, 0.0, 1.0);
        return finished(vec4<f32>(straight(c) * a, a));
    }
    let v = to_screen(straight(c));
    let made = level(v);
    let which = vec3<u32>(1u, 2u, 3u);
    let own = which == vec3<u32>(param.channel);
    let out = select(select(v, made, own), made, param.channel == 0u);
    return covering(from_screen(out), c.a);
}
