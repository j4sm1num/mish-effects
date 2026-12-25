// SPDX-License-Identifier: GPL-3.0-only
// The difference to a blur, once more. Counted in what a screen gets, where a step looks as
// large in the dark as in the light. The outline stays.

@fragment
fn fs_sharpen(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = place(pos);
    let c = at0(p);
    let soft = soft1(p);
    if (c.a <= 0.0) {
        return vec4<f32>(0.0);
    }
    if (soft.a <= 1e-5) {
        return finished(c);
    }
    let own = to_screen(straight(c));
    let gone = own - to_screen(straight(soft));
    let most = max(abs(gone.r), max(abs(gone.g), abs(gone.b)));
    let t = param.threshold;
    let much = select(smoothstep(t, t * 1.5, most), 1.0, t <= 0.0);
    // Darker than black it gets only where it was.
    let v = max(own + gone * param.amount * much, min(own, vec3<f32>(0.0)));
    return covering(from_screen(v), c.a);
}
