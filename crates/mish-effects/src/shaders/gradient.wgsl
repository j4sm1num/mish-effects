
@fragment
fn fs_gradient(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = place(pos);
    let here = apart(p, param.start);
    let whole = apart(param.end, param.start);
    let far = max(length(whole), 1e-3);
    var t = dot(here, whole / far) / far;
    if (param.shape == 1u) {
        t = length(here) / far;
    }
    t = clamp(t + grain(p) * param.scatter, 0.0, 1.0);
    let v = mix(to_screen(param.start_color.rgb), to_screen(param.end_color.rgb), t);
    return laid_over(at0(p), v);
}
