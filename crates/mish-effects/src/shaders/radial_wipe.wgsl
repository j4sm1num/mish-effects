// SPDX-License-Identifier: GPL-3.0-only

const TURN: f32 = 6.283185307179586;

@fragment
fn fs_radial_wipe(@builtin(position) pos: vec4<f32>) -> @location(0) vec4<f32> {
    let p = place(pos);
    if (param.completion >= 1.0) {
        return finished(vec4<f32>(0.0));
    }
    // In pixels of the layer: a clock on a stretched one is stretched with it.
    let away = (p - param.center) / max(fx.scale, vec2<f32>(1e-6));
    let far = length(away);
    var turn = 0.0;
    if (far > 1e-6) {
        turn = atan2(away.x, -away.y) - param.start;
    }
    if (param.way == 1u) {
        turn = -turn;
    }
    turn = turn - floor(turn / TURN) * TURN;
    // How far along its circle a place is from the part that is gone, and how long both parts
    // of the circle are.
    var apart = 0.0;
    let gone = param.completion * TURN;
    if (param.way == 2u) {
        apart = min(turn, TURN - turn) - 0.5 * gone;
    } else {
        apart = min(turn - gone, TURN - turn);
        if (turn < gone) {
            apart = max(turn - gone, -turn);
        }
    }
    // An edge is as soft as asked, but never wider than either part: it would show before
    // anything is gone, and leave something at the end.
    let one = 0.5 * (1.0 / max(fx.scale.x, 1e-6) + 1.0 / max(fx.scale.y, 1e-6));
    let feather = param.feather.x / max(fx.scale.x, 1e-6);
    let wide = max(min(max(feather, one), min(gone, TURN - gone) * far), 1e-5);
    let t = clamp(apart * far / wide + 0.5, 0.0, 1.0);
    return finished(at0(p) * (t * t * (3.0 - 2.0 * t)));
}
