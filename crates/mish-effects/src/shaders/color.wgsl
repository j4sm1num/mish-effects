// SPDX-License-Identifier: GPL-3.0-only
// For effects on colours: the layer's own colour, and the two ways to count it. Curves, levels
// and hues are thought of in what a screen gets, where the middle grey is in the middle;
// exposure and filters are light. So the same values look the same in every project.

// Not multiplied by alpha. Only for a pixel that is not wholly transparent.
fn straight(c: vec4<f32>) -> vec3<f32> {
    return clamp(c.rgb / c.a, vec3<f32>(-65504.0), vec3<f32>(65504.0));
}

// The power of the size with the sign as it was, and never an infinity.
fn power(v: vec3<f32>, e: f32) -> vec3<f32> {
    let size = exp2(clamp(log2(max(abs(v), vec3<f32>(1e-20))) * e, vec3<f32>(-80.0), vec3<f32>(40.0)));
    return sign(v) * size;
}

fn screen_to_light(v: vec3<f32>) -> vec3<f32> {
    let a = abs(v);
    let high = power((a + 0.055) / 1.055, 2.4);
    return sign(v) * select(high, a / 12.92, a <= vec3<f32>(0.04045));
}

fn light_to_screen(v: vec3<f32>) -> vec3<f32> {
    let a = abs(v);
    let high = 1.055 * power(a, 1.0 / 2.4) - 0.055;
    return sign(v) * select(high, a * 12.92, a <= vec3<f32>(0.0031308));
}

// From the working space to what a screen gets, and back.
fn to_screen(v: vec3<f32>) -> vec3<f32> {
    if (fx.linear == 0.0) {
        return v;
    }
    return light_to_screen(v);
}

fn from_screen(v: vec3<f32>) -> vec3<f32> {
    if (fx.linear == 0.0) {
        return v;
    }
    return screen_to_light(v);
}

// From the working space to light, and back.
fn to_light(v: vec3<f32>) -> vec3<f32> {
    if (fx.linear == 0.0) {
        return screen_to_light(v);
    }
    return v;
}

fn from_light(v: vec3<f32>) -> vec3<f32> {
    if (fx.linear == 0.0) {
        return light_to_screen(v);
    }
    return v;
}

// How light a colour looks, or how much light it is.
fn lightness(v: vec3<f32>) -> f32 {
    return dot(v, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// The colour for a pixel with this alpha, as it is stored.
fn covering(v: vec3<f32>, alpha: f32) -> vec4<f32> {
    return finished(vec4<f32>(clamp(v, vec3<f32>(-65504.0), vec3<f32>(65504.0)) * alpha, alpha));
}
