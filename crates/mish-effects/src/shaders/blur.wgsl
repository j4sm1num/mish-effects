// SPDX-License-Identifier: GPL-3.0-only
// The passes of `blur.rs`. Each reads the first input.

// Half as large each way: every pixel is the mean of the four that it stands for.
@fragment
fn fs_half(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    return finished(at0(place(pos)));
}

// A bell curve along `numbers.xy`, `numbers.z` its deviation in pixels of this pass. It is
// lowered so far that it ends at three times that, without a step.
@fragment
fn fs_bell(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = place(pos);
    let wide = fx.numbers.z;
    if (wide < 0.05) {
        return finished(at0(p));
    }
    // However wide it is, the graphics card has to be done in time.
    let gap = max(wide / 16.0, 1.0);
    let n = i32(ceil(3.0 * wide / gap));
    var sum = vec4<f32>(0.0);
    var all = 0.0;
    for (var i = -n; i <= n; i = i + 1) {
        let x = f32(i) * gap;
        let v = x / wide;
        let w = max(exp(-0.5 * v * v) - 0.011109, 0.0);
        if (w > 0.0) {
            sum = sum + at0(p + fx.numbers.xy * x * fx.shrink) * w;
            all = all + w;
        }
    }
    return finished(sum / all);
}

// Even along `numbers.xy`, `numbers.z` pixels to either side in steps of `numbers.w`. What lies
// between larger steps an earlier pass has brought together.
@fragment
fn fs_line(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = place(pos);
    let gap = fx.numbers.w;
    let r = fx.numbers.z / gap;
    let n = i32(ceil(r));
    var sum = vec4<f32>(0.0);
    var all = 0.0;
    for (var i = -n; i <= n; i = i + 1) {
        let w = clamp(r + 0.5 - abs(f32(i)), 0.0, 1.0);
        if (w > 0.0) {
            sum = sum + at0(p + fx.numbers.xy * f32(i) * gap * fx.shrink) * w;
            all = all + w;
        }
    }
    return finished(sum / max(all, 1e-6));
}
