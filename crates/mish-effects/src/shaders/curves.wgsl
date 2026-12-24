// SPDX-License-Identifier: GPL-3.0-only
// The curve of a channel comes first, then the one for all three.

@fragment
fn fs_curves(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = at0(place(pos));
    if (c.a <= 0.0) {
        return finished(c);
    }
    let v = to_screen(straight(c));
    let own = vec3<f32>(along_red(v.r), along_green(v.g), along_blue(v.b));
    let all = vec3<f32>(along_all(own.r), along_all(own.g), along_all(own.b));
    return covering(from_screen(all), clamp(along_alpha(c.a), 0.0, 1.0));
}
