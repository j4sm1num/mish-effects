// SPDX-License-Identifier: GPL-3.0-only

// A number for every corner of the cells, the same on every graphics card.
fn scrambled(k: vec3<i32>, seed: u32) -> u32 {
    let c = bitcast<vec3<u32>>(k);
    var h = seed * 747796405u + 2891336453u;
    h = (h ^ (h >> 16u) ^ c.x) * 2654435769u;
    h = (h ^ (h >> 15u) ^ c.y) * 2246822519u;
    h = (h ^ (h >> 13u) ^ c.z) * 3266489917u;
    h = (h ^ (h >> 16u)) * 668265263u;
    return h ^ (h >> 15u);
}

// How much a corner adds at `d` from it: the slope there goes to one of the twelve edges of a
// cube.
fn slope(h: u32, d: vec3<f32>) -> f32 {
    let one = select(1.0, -1.0, (h & 1u) == 1u);
    let two = select(1.0, -1.0, (h & 2u) == 2u);
    let way = (h >> 2u) % 3u;
    if (way == 0u) {
        return one * d.x + two * d.y;
    }
    if (way == 1u) {
        return one * d.y + two * d.z;
    }
    return one * d.z + two * d.x;
}

// Smooth random numbers from about -1 to 1. Over the third axis they come again after `cycle`
// cells, if it is not 0.
fn smooth_noise(p: vec3<f32>, seed: u32, cycle: i32) -> f32 {
    let f = floor(p);
    let t = p - f;
    let k = vec3<i32>(f);
    let u = t * t * t * (t * (t * 6.0 - 15.0) + 10.0);
    var sum = 0.0;
    for (var i = 0; i < 8; i = i + 1) {
        let c = vec3<i32>(i & 1, (i >> 1u) & 1, (i >> 2u) & 1);
        var own = k + c;
        if (cycle > 0) {
            own.z = own.z - i32(floor(f32(own.z) / f32(cycle))) * cycle;
        }
        let e = vec3<f32>(c);
        let share = mix(1.0 - u, u, e);
        sum = sum + share.x * share.y * share.z * slope(scrambled(own, seed), t - e);
    }
    return sum;
}

@fragment
fn fs_fractal_noise(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = place(pos);
    let own = at0(p);
    if (own.a <= 0.0) {
        return finished(own);
    }
    let scale = max(fx.scale, vec2<f32>(1e-6));
    let away = (p - param.offset) / scale;
    let s = sin(param.rotation);
    let c = cos(param.rotation);
    let turned = vec2<f32>(c * away.x + s * away.y, c * away.y - s * away.x);
    var q = turned / (param.size * vec2<f32>(param.stretch, 1.0));
    let evolution = param.evolution / 360.0;
    let cycle = i32(round(param.cycle));
    // Of the cells of this layer in pixels of the picture.
    var cell = param.size * min(param.stretch, 1.0) * min(scale.x, scale.y);
    var sum = 0.0;
    var all = 0.0;
    var weight = 1.0;
    let layers = i32(ceil(param.complexity));
    for (var i = 0; i < layers; i = i + 1) {
        // The last one comes in slowly. What is finer than the pixels is left out.
        let part = weight * min(param.complexity - f32(i), 1.0);
        let seen = clamp(cell - 1.0, 0.0, 1.0);
        all = all + part;
        var v = 0.0;
        if (seen > 0.0) {
            let seed = u32(param.seed) * 16u + u32(i);
            // Each lies somewhere else, or all would be nothing in the same places.
            v = smooth_noise(vec3<f32>(q + 0.37 * f32(i), evolution), seed, cycle);
        }
        if (param.kind == 0u) {
            sum = sum + part * seen * v;
        } else {
            // Folded at nothing. Far away it is as bright as it is on average.
            sum = sum + part * mix(0.25, abs(v), seen);
        }
        weight = weight * param.influence;
        q = q / param.detail;
        cell = cell * param.detail;
    }
    sum = sum / max(all, 1e-6);
    var v = 0.5 + 0.5 * sum;
    if (param.kind == 1u) {
        v = sum;
    }
    if (param.kind == 2u) {
        v = 1.0 - sum;
    }
    v = clamp((v - 0.5) * param.contrast + 0.5 + param.brightness, 0.0, 1.0);
    if (param.invert == 1u) {
        v = 1.0 - v;
    }
    let grey = from_screen(vec3<f32>(v)) * own.a;
    return finished(vec4<f32>(mix(own.rgb, grey, param.amount), own.a));
}
