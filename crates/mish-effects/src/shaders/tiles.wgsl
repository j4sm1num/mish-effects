// SPDX-License-Identifier: GPL-3.0-only
// The layer again and again, beside and below itself.

// The pixel of the layer with this number, counted over all copies.
fn tile_pixel(k: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    // In whole numbers: some graphics cards divide a little beside the mark, and what should be
    // the first pixel would be one behind the last.
    let n = vec2<i32>(max(round(size), vec2<f32>(1.0)));
    let own = ((vec2<i32>(k) % n) + n) % n;
    return at0(from_layer((vec2<f32>(own) + 0.5) / vec2<f32>(n)));
}

// A place counted in layers: from 0 to 1 is the first one. Between two copies the last pixels
// of one and the first of the next are mixed, so that no seam shows.
fn tiled(q: vec2<f32>) -> vec4<f32> {
    let size = vec2<f32>(length(fx.across), length(fx.down));
    let n = max(round(size), vec2<f32>(1.0));
    let c = q * n - 0.5;
    let f = floor(c);
    let t = c - f;
    let a = mix(tile_pixel(f, size), tile_pixel(f + vec2<f32>(1.0, 0.0), size), t.x);
    let b = mix(
        tile_pixel(f + vec2<f32>(0.0, 1.0), size),
        tile_pixel(f + vec2<f32>(1.0, 1.0), size),
        t.x,
    );
    return mix(a, b, t.y);
}
