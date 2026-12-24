// SPDX-License-Identifier: GPL-3.0-only

// The mean of the pixels that one of a smaller picture stands for.
fn near(p: vec2<f32>) -> vec4<f32> {
    let d = fx.shrink / 4.0;
    if (fx.numbers.z == 0.0 || fx.shrink == 1.0) {
        return at0(p);
    }
    let a = at0(p + vec2<f32>(-d, -d)) + at0(p + vec2<f32>(d, -d));
    let b = at0(p + vec2<f32>(-d, d)) + at0(p + vec2<f32>(d, d));
    return (a + b) / 4.0;
}

@fragment
fn fs_along(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = place(pos);
    let whole = dot(param.radius, fx.numbers.xy) / fx.shrink;
    // However wide it is, the graphics card has to be done in time: then with gaps.
    let gap = max(whole / 32.0, 1.0);
    let r = whole / gap;
    var sum = vec4<f32>(0.0);
    var all = 0.0;
    let n = i32(ceil(r));
    for (var i = -n; i <= n; i = i + 1) {
        let w = clamp(r + 0.5 - abs(f32(i)), 0.0, 1.0);
        sum = sum + near(p + fx.numbers.xy * f32(i) * gap * fx.shrink) * w;
        all = all + w;
    }
    return finished(sum / max(all, 1e-6));
}

@fragment
fn fs_edge(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = place(pos);
    if (p.x < param.edge.x) {
        return finished(at0(p));
    }
    return finished(at1(p));
}
