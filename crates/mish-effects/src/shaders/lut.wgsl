// SPDX-License-Identifier: GPL-3.0-only
// Before and after the table of the file.

@fragment
fn fs_before(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = at0(place(pos));
    if (c.a <= 0.0) {
        return finished(c);
    }
    return finished(vec4<f32>(to_screen(straight(c)), c.a));
}

@fragment
fn fs_after(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = place(pos);
    let c = at0(p);
    if (c.a <= 0.0) {
        return finished(c);
    }
    let made = covering(from_screen(at1(p).rgb), c.a);
    return finished(mix(c, made, param.amount));
}
