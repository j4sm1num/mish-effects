// SPDX-License-Identifier: GPL-3.0-only
// For gradients: colours are mixed as a screen gets them, as in the gradients of shapes, and
// places are pixels of the layer.

// From -0.5 to 0.5, another number for each pixel of the layer.
fn grain(p: vec2<f32>) -> f32 {
    let at = floor((p - fx.origin) / max(fx.scale, vec2<f32>(1e-6)));
    let c = bitcast<vec2<u32>>(vec2<i32>(clamp(at, vec2<f32>(-1e9), vec2<f32>(1e9))));
    var h = c.x * 747796405u + 2891336453u;
    h = (h ^ (h >> 16u) ^ c.y) * 2654435769u;
    h = (h ^ (h >> 15u)) * 2246822519u;
    h = h ^ (h >> 13u);
    return f32(h >> 8u) / 16777216.0 - 0.5;
}

// A distance in the layer.
fn apart(a: vec2<f32>, b: vec2<f32>) -> vec2<f32> {
    return (a - b) / max(fx.scale, vec2<f32>(1e-6));
}

fn laid_over(c: vec4<f32>, screen: vec3<f32>) -> vec4<f32> {
    return finished(vec4<f32>(mix(c.rgb, from_screen(screen) * c.a, param.amount), c.a));
}
