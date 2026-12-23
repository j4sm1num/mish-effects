// SPDX-License-Identifier: GPL-3.0-only
// The pixels of a decoded frame from its planes: `to_rgba` of mish-media, for the convert
// pass. Samples come as the integers they are coded in, floats as their bits, so nothing
// on the way depends on how a graphics card scales or filters them.

struct PlanesU {
    // of the frame as decoded, before it is turned
    size: vec2<u32>,
    // log2 of the chroma subsampling
    shift: vec2<u32>,
    // offset and gain
    luma: vec2<f32>,
    chroma: vec2<f32>,
    // where chroma sample 0 lies, in luma samples
    chroma_at: vec2<f32>,
    // Kr, Kb
    matrix: vec2<f32>,
    // gain of R'G'B' and alpha samples
    full: f32,
    // 0 G, B and R; 1 grey; 2 luma, Cb and Cr
    kind: u32,
    // bit 0 there is an alpha plane, bit 1 the samples are floats
    flags: u32,
    // clockwise, in quarters
    turn: u32,
    // 0 whole frames, 1 only the lines of the top field, 2 of the bottom one
    field: u32,
    pad0: u32,
    pad1: u32,
    pad2: u32,
};

@group(0) @binding(0) var plane0: texture_2d<u32>;
@group(0) @binding(2) var plane1: texture_2d<u32>;
@group(0) @binding(3) var plane2: texture_2d<u32>;
@group(0) @binding(4) var plane_a: texture_2d<u32>;
@group(0) @binding(5) var<uniform> pu: PlanesU;

fn sample_of(v: u32) -> f32 {
    if ((pu.flags & 2u) != 0u) {
        return bitcast<f32>(v);
    }
    return f32(v);
}

// The two samples around a place on one axis, and how far it is from the first.
struct Tap {
    i0: i32,
    i1: i32,
    t: f32,
};

fn tap(p: i32, at: f32, shift: u32, n: u32) -> Tap {
    if (shift == 0u) {
        return Tap(p, p, 0.0);
    }
    let c = max((f32(p) - at) / f32(1u << shift), 0.0);
    let last = i32(n) - 1;
    let i0 = min(i32(floor(c)), last);
    return Tap(i0, min(i0 + 1, last), c - floor(c));
}

fn mixed(a: vec2<f32>, b: vec2<f32>, t: f32) -> vec2<f32> {
    return a * (1.0 - t) + b * t;
}

fn chroma_pair(x: i32, y: i32) -> vec2<f32> {
    let p = vec2<i32>(x, y);
    return vec2<f32>(
        sample_of(textureLoad(plane1, p, 0).r),
        sample_of(textureLoad(plane2, p, 0).r),
    );
}

// Planes 1 and 2 at a pixel, bilinear where they are smaller.
fn chroma_at_pixel(p: vec2<i32>) -> vec2<f32> {
    let n = textureDimensions(plane1);
    let x = tap(p.x, pu.chroma_at.x, pu.shift.x, n.x);
    let y = tap(p.y, pu.chroma_at.y, pu.shift.y, n.y);
    let top = mixed(chroma_pair(x.i0, y.i0), chroma_pair(x.i1, y.i0), x.t);
    let bottom = mixed(chroma_pair(x.i0, y.i1), chroma_pair(x.i1, y.i1), x.t);
    return mixed(top, bottom, y.t);
}

fn decoded(p: vec2<i32>) -> vec4<f32> {
    let first = sample_of(textureLoad(plane0, p, 0).r);
    var c: vec3<f32>;
    if (pu.kind == 1u) {
        c = vec3<f32>((first - pu.luma.x) * pu.luma.y);
    } else {
        let two = chroma_at_pixel(p);
        if (pu.kind == 0u) {
            c = vec3<f32>(two.y, first, two.x) * pu.full;
        } else {
            let y = (first - pu.luma.x) * pu.luma.y;
            let k = (two - pu.chroma.x) * pu.chroma.y;
            let kr = pu.matrix.x;
            let kb = pu.matrix.y;
            let r = y + 2.0 * (1.0 - kr) * k.y;
            let b = y + 2.0 * (1.0 - kb) * k.x;
            c = vec3<f32>(r, (y - kr * r - kb * b) / (1.0 - kr - kb), b);
        }
    }
    var a = 1.0;
    if ((pu.flags & 1u) != 0u) {
        a = sample_of(textureLoad(plane_a, p, 0).r) * pu.full;
    }
    return vec4<f32>(c, a);
}

// Lines of the other field come from the lines around them.
fn of_field(p: vec2<i32>) -> vec4<f32> {
    let h = i32(pu.size.y);
    if (pu.field == 0u || h < 2 || u32(p.y & 1) == pu.field - 1u) {
        return decoded(p);
    }
    if (p.y == 0) {
        return decoded(p + vec2<i32>(0, 1));
    }
    let above = decoded(p - vec2<i32>(0, 1));
    if (p.y + 1 >= h) {
        return above;
    }
    return 0.5 * (above + decoded(p + vec2<i32>(0, 1)));
}

fn source_pixel(p: vec2<i32>) -> vec4<f32> {
    let last = vec2<i32>(pu.size) - 1;
    if (pu.turn == 1u) {
        return of_field(vec2<i32>(p.y, last.y - p.x));
    }
    if (pu.turn == 2u) {
        return of_field(last - p);
    }
    if (pu.turn == 3u) {
        return of_field(vec2<i32>(last.x - p.y, p.x));
    }
    return of_field(p);
}
