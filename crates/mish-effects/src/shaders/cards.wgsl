// SPDX-License-Identifier: GPL-3.0-only
// After `smooth_noise.wgsl` and `turns.wgsl`. `numbers.x` is 1 if the cards have another layer on
// their back.

// How a card stands.
struct Card {
    // How much of its turn it has made, from 0 to 1.
    done: f32,
    // The cosine and the sine of its angle. The sine is above 0 if its right or lower edge comes
    // to the front.
    cos_: f32,
    sin_: f32,
    // It turns about its level middle line, not about its upright one.
    level: bool,
};

// What there is of a card at a place.
struct Seen {
    color: vec4<f32>,
    // How much of the pixel it covers.
    part: f32,
    // How far in front of the layer.
    near: f32,
};

fn card_of(c: vec2<i32>, grid: vec2<i32>) -> Card {
    let h = scrambled(vec3<i32>(c, 0), u32(param.seed));
    let q = vec2<f32>(c) / vec2<f32>(max(grid - 1, vec2<i32>(1)));
    var turn_ = q.x;
    switch param.order {
        case 1u: { turn_ = 1.0 - q.x; }
        case 2u: { turn_ = q.y; }
        case 3u: { turn_ = 1.0 - q.y; }
        case 4u: { turn_ = f32(h >> 8u) / 16777215.0; }
        default: {}
    }
    let long = max(param.together, 1e-2);
    var t = clamp((param.completion - turn_ * (1.0 - long)) / long, 0.0, 1.0);
    if (param.completion >= 1.0) {
        t = 1.0;
    }
    // Without a back it is gone when only its edge is to be seen.
    let s = select(0.5 * t, t, fx.numbers.x > 0.5);
    let turned = 0.5 * s * s * (3.0 - 2.0 * s);
    var way = param.turn;
    if (way == 4u) {
        way = h & 3u;
    }
    let sign_ = select(1.0, -1.0, (way & 1u) == 1u);
    return Card(t, cosine(turned), sine(turned) * sign_, way >= 2u);
}

// A place in cards, on the side that is to be seen.
fn side(at: vec2<f32>, grid: vec2<f32>, back: bool) -> vec4<f32> {
    let p = from_layer(at / grid);
    if (back) {
        return map1(p);
    }
    return at0(p);
}

// The card `c` at `at`, both counted in cards of `size` pixels.
fn seen(c: vec2<i32>, at: vec2<f32>, size: vec2<f32>, grid: vec2<f32>, card: Card) -> Seen {
    let nothing = Seen(vec4<f32>(0.0), 0.0, 0.0);
    // From its middle in pixels: across the line it turns about, and along it.
    var d = (at - vec2<f32>(c) - 0.5) * size;
    var half = 0.5 * size;
    if (card.level) {
        d = d.yx;
        half = half.yx;
    }
    // The eye is twice half its width away, or farther.
    let bent = card.sin_ * 0.5 * param.perspective / max(half.x, 1e-6);
    let under = card.cos_ + d.x * bent;
    // Behind the eye, or only its edge.
    if (abs(under) < 1e-6 || under * card.cos_ <= 0.0) {
        return nothing;
    }
    let x = d.x / under;
    let closer = 1.0 - x * bent;
    if (closer <= 0.0) {
        return nothing;
    }
    let y = d.y * closer;
    // How far that goes on the card from one pixel to the next.
    let step_x = abs(card.cos_) / (under * under);
    let step_y = length(vec2<f32>(closer, d.y * bent * step_x));
    let cover_x = clamp((half.x - x) / step_x + 0.5, 0.0, 1.0)
        + clamp((half.x + x) / step_x + 0.5, 0.0, 1.0) - 1.0;
    let cover_y = clamp((half.y - y) / step_y + 0.5, 0.0, 1.0)
        + clamp((half.y + y) / step_y + 0.5, 0.0, 1.0) - 1.0;
    let part = max(cover_x, 0.0) * max(cover_y, 0.0);
    if (part <= 0.0) {
        return nothing;
    }
    // Seen from the side many of its pixels lie in one.
    let back = card.cos_ < 0.0;
    let n = clamp(i32(ceil(step_x - 0.01)), 1, 16);
    // Not between its last pixels and what lies beside it.
    let last = max(half - 0.5, vec2<f32>(0.0));
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < n; i = i + 1) {
        let off = ((f32(i) + 0.5) / f32(n) - 0.5) * step_x;
        var on = clamp(vec2<f32>(x + off, y), -last, last);
        if (back) {
            on.x = -on.x;
        }
        if (card.level) {
            on = on.yx;
        }
        sum = sum + side(vec2<f32>(c) + 0.5 + on / size, grid, back);
    }
    let light = 1.0 - param.shade * (1.0 - abs(card.cos_));
    let color = sum / f32(n);
    return Seen(vec4<f32>(color.rgb * light, color.a), part, x * card.sin_);
}

@fragment
fn fs_cards(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = place(pos);
    let has_back = fx.numbers.x > 0.5;
    if (param.completion >= 1.0 && !has_back) {
        return finished(vec4<f32>(0.0));
    }
    let grid = max(vec2<i32>(round(vec2<f32>(param.columns, param.rows))), vec2<i32>(1));
    let many = vec2<f32>(grid);
    let size = max(vec2<f32>(length(fx.across), length(fx.down)), vec2<f32>(1e-3)) / many;
    let q = on_layer(p);
    let at = q * many;
    let own = clamp(vec2<i32>(floor(at)), vec2<i32>(0), grid - 1);
    // The cards that reach here, the nearest one first.
    var found: array<Seen, 9>;
    var count = 0;
    for (var i = 0; i < 9; i = i + 1) {
        let c = own + vec2<i32>(i % 3 - 1, i / 3 - 1);
        if (any(c < vec2<i32>(0)) || any(c >= grid)) {
            continue;
        }
        let card = card_of(c, grid);
        var one = Seen(vec4<f32>(0.0), 0.0, 0.0);
        if (card.done <= 0.0 || card.done >= 1.0) {
            // It lies still, and is the picture as it was: nothing to see between two of them.
            let inside = all(q >= vec2<f32>(0.0)) && all(q <= vec2<f32>(1.0));
            if (any(c != own)) {
                continue;
            }
            if (card.done <= 0.0) {
                one = Seen(at0(p), 1.0, 0.0);
            } else if (has_back && inside) {
                one = Seen(map1(p), 1.0, 0.0);
            }
        } else {
            one = seen(c, at, size, many, card);
        }
        if (one.part <= 0.0) {
            continue;
        }
        var k = count;
        while (k > 0 && found[k - 1].near < one.near) {
            found[k] = found[k - 1];
            k = k - 1;
        }
        found[k] = one;
        count = count + 1;
    }
    // What no card covers yet, and what shows through those that do. Two that meet in a pixel
    // share it, so that no line is left between them.
    var open = 1.0;
    var glass = 0.0;
    var sum = vec4<f32>(0.0);
    for (var i = 0; i < count; i = i + 1) {
        let one = found[i];
        let take = min(one.part, open);
        let clear = clamp(1.0 - one.color.a, 0.0, 1.0);
        sum = sum + one.color * (take + glass * one.part);
        glass = glass * (1.0 - one.part * (1.0 - clear)) + take * clear;
        open = open - take;
    }
    return finished(sum);
}
