// SPDX-License-Identifier: GPL-3.0-only
// In light: a stop is twice as much of it.

@fragment
fn fs_exposure(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let c = at0(place(pos));
    if (c.a <= 0.0) {
        return finished(c);
    }
    let v = to_light(straight(c)) * exp2(param.stops) + param.offset;
    return covering(from_light(power(v, 1.0 / param.gamma)), c.a);
}
