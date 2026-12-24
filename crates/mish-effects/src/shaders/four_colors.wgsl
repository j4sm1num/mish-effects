
// How much a colour counts here: the nearer, the more. `near` is the nearest of the four.
fn share(d: f32, near: f32) -> f32 {
    return pow(near / d, mix(8.0, 1.5, param.softness));
}

@fragment
fn fs_four_colors(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = place(pos);
    // The grain moves the place, by so much of the way between the points.
    let wide = length(apart(param.point_4, param.point_1));
    let push = vec2<f32>(grain(p), grain(p + 4096.0 * fx.scale)) * param.scatter * wide;
    let d = max(
        vec4<f32>(
            length(apart(p, param.point_1) + push),
            length(apart(p, param.point_2) + push),
            length(apart(p, param.point_3) + push),
            length(apart(p, param.point_4) + push),
        ),
        vec4<f32>(0.5),
    );
    let near = min(min(d.x, d.y), min(d.z, d.w));
    let w = vec4<f32>(share(d.x, near), share(d.y, near), share(d.z, near), share(d.w, near));
    let sum = to_screen(param.color_1.rgb) * w.x + to_screen(param.color_2.rgb) * w.y
        + to_screen(param.color_3.rgb) * w.z + to_screen(param.color_4.rgb) * w.w;
    return laid_over(at0(p), sum / (w.x + w.y + w.z + w.w));
}
