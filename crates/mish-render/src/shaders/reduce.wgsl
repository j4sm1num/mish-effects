// SPDX-License-Identifier: GPL-3.0-only
// A piece of a large picture made smaller and put in its place: each pixel is the mean of
// what it covers of the whole picture, on premultiplied color.

struct ReduceU {
    // of the picture, and of it made smaller
    whole: vec2<u32>,
    size: vec2<u32>,
    // the first pixel of the piece in the whole picture
    piece: vec2<u32>,
    // the first pixel of the target in the smaller one
    corner: vec2<u32>,
};

@group(0) @binding(0) var input: texture_2d<f32>;
@group(0) @binding(1) var<uniform> ru: ReduceU;

// How much of pixel `j` of the whole side `n` the span of pixel `i` of the side `m` takes,
// as a part of that span. Counted in whole numbers of 1/m.
fn part(i: u32, j: u32, n: u32, m: u32) -> f32 {
    let first = max(i * n, j * m);
    let last = min((i + 1u) * n, (j + 1u) * m);
    return f32(last - min(first, last)) / f32(n);
}

@fragment
fn fs_reduce(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let i = vec2<u32>(pos.xy) + ru.corner;
    if (all(ru.whole == ru.size)) {
        // As it is: a division would not be exact everywhere.
        return textureLoad(input, vec2<i32>(i - ru.piece), 0);
    }
    let first = i * ru.whole / ru.size;
    let last = ((i + 1u) * ru.whole + ru.size - 1u) / ru.size;
    var sum = vec4<f32>(0.0);
    for (var y = first.y; y < last.y; y = y + 1u) {
        let ky = part(i.y, y, ru.whole.y, ru.size.y);
        for (var x = first.x; x < last.x; x = x + 1u) {
            let k = ky * part(i.x, x, ru.whole.x, ru.size.x);
            sum = sum + textureLoad(input, vec2<i32>(vec2<u32>(x, y) - ru.piece), 0) * k;
        }
    }
    return stored(sum);
}
