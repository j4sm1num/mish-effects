// SPDX-License-Identifier: GPL-3.0-only
// The passes of `blur.rs`. Each reads the first input.

// Half as large each way: every pixel is the mean of the four that it stands for.
@fragment
fn fs_half(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    return finished(at0(place(pos)));
}

// The pixel of the first input under this one, if both are of one size. Such pictures lie on
// one grid, so steps of whole pixels end in the middle of one: that is read four times faster
// than a place between them.
fn under(p: vec2<f32>) -> vec2<i32> {
    return vec2<i32>(floor(p * fx.inputs[0].xy + fx.inputs[0].zw));
}

// A bell curve along `numbers.xy`, `numbers.z` its deviation in pixels of this pass. It is
// lowered so far that it ends at three times that, without a step. `numbers.w` are the whole
// pixels between the places it looks at; with 0 it finds them itself, and they are not whole.
@fragment
fn fs_bell(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = place(pos);
    let wide = fx.numbers.z;
    if (wide < 0.05) {
        return finished(at0(p));
    }
    // However wide it is, the graphics card has to be done in time.
    let whole = fx.numbers.w >= 1.0;
    let gap = select(max(wide / 16.0, 1.0), fx.numbers.w, whole);
    let n = i32(ceil(3.0 * wide / gap));
    let k = under(p);
    let way = vec2<i32>(fx.numbers.xy) * i32(gap);
    var sum = vec4<f32>(0.0);
    var all = 0.0;
    for (var i = -n; i <= n; i = i + 1) {
        let x = f32(i) * gap;
        let v = x / wide;
        let w = max(exp(-0.5 * v * v) - 0.011109, 0.0);
        if (w > 0.0) {
            if (whole) {
                sum = sum + texel0(k + way * i) * w;
            } else {
                sum = sum + at0(p + fx.numbers.xy * x * fx.shrink) * w;
            }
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
    let k = under(p);
    let way = vec2<i32>(round(fx.numbers.xy)) * i32(gap);
    // Straight across or down.
    let whole = min(abs(fx.numbers.x), abs(fx.numbers.y)) < 1e-5 && fract(gap) == 0.0;
    var sum = vec4<f32>(0.0);
    var all = 0.0;
    for (var i = -n; i <= n; i = i + 1) {
        let w = clamp(r + 0.5 - abs(f32(i)), 0.0, 1.0);
        if (w > 0.0) {
            if (whole) {
                sum = sum + texel0(k + way * i) * w;
            } else {
                sum = sum + at0(p + fx.numbers.xy * f32(i) * gap * fx.shrink) * w;
            }
            all = all + w;
        }
    }
    return finished(sum / max(all, 1e-6));
}
