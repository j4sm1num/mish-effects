// SPDX-License-Identifier: GPL-3.0-only
// After `turns.wgsl`. How far a place is from the middle is counted in sizes of the star: 1 on the
// edge of one whose points are a pixel of the layer away. `numbers.x` is how steep its sides are,
// `numbers.y` the size of the one where nothing is left, `numbers.z` one by the width of its edge,
// and `numbers.w` the way from one point to the next in whole turns.

@fragment
fn fs_iris(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = place(pos);
    if (param.completion >= 1.0) {
        return finished(vec4<f32>(0.0));
    }
    // In pixels of the layer: a star on a stretched one is stretched with it.
    let away = (p - param.center) / max(fx.scale, vec2<f32>(1e-6));
    // From the point that is up.
    let sector = fx.numbers.w;
    var turn = turns_of(away) + 0.25 - param.angle / 6.283185307179586;
    turn = abs(turn - round(turn / sector) * sector);
    let size = length(away) * (cosine(turn) + fx.numbers.x * sine(turn));
    var t = (size - fx.numbers.y) * fx.numbers.z;
    if (param.way == 1u) {
        t = -t;
    }
    t = clamp(t, 0.0, 1.0);
    return finished(at0(p) * (t * t * (3.0 - 2.0 * t)));
}
