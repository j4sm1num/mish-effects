// SPDX-License-Identifier: GPL-3.0-only
//! The waveform of a layer's sound, where it is heard: stretched, reversed or remapped
//! with the layer.

use super::*;
use crate::waveforms::RATE;
use mish_core::LayerKind;

pub(super) fn wave_ui(ui: &Ui, geo: &Geo, cx: &mut Ctx<'_>, l: &Layer, channel: usize, row: Rect) {
    let LayerKind::Footage { item } = l.kind else {
        return;
    };
    let Some(wave) = cx.waves.get(cx.project, item) else {
        return;
    };
    let fr = cx.fr();
    let clip = row.intersect(geo.time);
    let ends = [l.in_point, l.out_point].map(|t| geo.x_of(fr.time_to_frame(t) as f64));
    let (left, right) = (ends[0].max(clip.left()), ends[1].min(clip.right()));
    let p = widgets::palette(ui);
    let color = if l.switches.audio {
        p.text_dim
    } else {
        p.text_faint
    };
    let painter = ui.painter().with_clip_rect(clip);
    let (cy, half) = (row.center().y, row.height() / 2.0 - 2.0);
    // Where the sound at this place comes from, in samples of the source.
    let one = fr.frame_to_time(1).0 as f64;
    let source = |x: f32| {
        let t = Time((geo.frame_at(x) * one).round() as i64);
        mish_anim::source_seconds(l, t) * f64::from(RATE)
    };
    let step = 1.0 / ui.pixels_per_point();
    let mut mesh = egui::Mesh::default();
    let mut x = left;
    let mut from = source(x);
    while x < right {
        let to = source(x + step);
        // A frozen or a very slow moment is still a sample wide.
        let (a, wide) = (from.min(to), (to - from).abs().max(1.0));
        if let Some(c) = wave.columns(a, wide, 1).first()
            && a + wide > 0.0
        {
            let [low, high] = [c[2 * channel], c[2 * channel + 1]].map(|v| v.clamp(-1.0, 1.0));
            let r = Rect::from_min_max(
                pos2(x, cy - half * high - 0.5 * step),
                pos2(x + step, cy - half * low + 0.5 * step),
            );
            mesh.add_colored_rect(r, color);
        }
        x += step;
        from = to;
    }
    painter.add(mesh);
}
