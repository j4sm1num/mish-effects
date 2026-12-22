// SPDX-License-Identifier: GPL-3.0-only
//! The Info panel: what is under the pointer in the viewer, and the times of the selected
//! layer.

use crate::i18n::tr;
use crate::panels::timecode;
use crate::properties::{row, section};
use crate::widgets;
use egui::{Color32, CornerRadius, FontId, Sense, Ui, Vec2};
use mish_core::Layer;
use mish_core::project::Comp;

/// The pointer over the viewer, shared between the viewer and this panel.
#[derive(Clone, Copy, Debug, Default)]
pub struct Probe {
    /// The composition pixel under the pointer.
    pub at: Option<[i64; 2]>,
    /// Its colour on screen, straight alpha.
    pub color: Option<[u8; 4]>,
    /// The panel was drawn in the last frame, so a colour is worth fetching.
    pub wanted: bool,
    /// Set while drawing the panel; becomes `wanted` for the next frame.
    pub drawn: bool,
}

/// Premultiplied to straight 8-bit colour.
pub fn straight(c: [u8; 4]) -> [u8; 4] {
    let a = u32::from(c[3]);
    if a == 0 {
        return [0; 4];
    }
    let f = |v: u8| ((u32::from(v) * 255 + a / 2) / a).min(255) as u8;
    [f(c[0]), f(c[1]), f(c[2]), c[3]]
}

fn value(ui: &mut Ui, text: String) {
    let color = widgets::palette(ui).text;
    ui.label(
        egui::RichText::new(text)
            .font(FontId::monospace(12.0))
            .color(color),
    );
}

pub fn panel(ui: &mut Ui, probe: &mut Probe, comp: &Comp, layer: Option<&Layer>) {
    probe.drawn = true;
    let none = "–".to_owned();
    section(ui, "info-pointer");
    row(ui, "info-position", |ui| {
        value(
            ui,
            probe
                .at
                .map_or(none.clone(), |[x, y]| format!("X {x}  Y {y}")),
        );
    });
    let color = probe.color.filter(|_| probe.at.is_some());
    row(ui, "info-color", |ui| match color {
        Some([r, g, b, _]) => {
            let (rect, _) = ui.allocate_exact_size(Vec2::splat(14.0), Sense::hover());
            ui.painter()
                .rect_filled(rect, CornerRadius::same(2), Color32::from_rgb(r, g, b));
            value(ui, format!("#{r:02X}{g:02X}{b:02X}"));
        }
        None => value(ui, none.clone()),
    });
    row(ui, "info-channels", |ui| {
        value(
            ui,
            color.map_or(none.clone(), |[r, g, b, a]| {
                format!("R {r}  G {g}  B {b}  A {a}")
            }),
        );
    });
    section(ui, "info-layer");
    let Some(l) = layer else {
        let faint = widgets::palette(ui).text_faint;
        ui.label(
            egui::RichText::new(tr("empty-no-layer-selected"))
                .size(12.0)
                .color(faint),
        );
        return;
    };
    let fr = comp.settings.frame_rate;
    let (a, b) = (fr.time_to_frame(l.in_point), fr.time_to_frame(l.out_point));
    let rate = fr.as_f64();
    row(ui, "timeline-layer-name", |ui| value(ui, l.name.clone()));
    // The last frame the layer shows, as the timeline's bar ends after it.
    for (key, frames) in [
        ("info-in", a),
        ("info-out", (b - 1).max(a)),
        ("info-duration", b - a),
    ] {
        row(ui, key, |ui| value(ui, signed_timecode(frames, rate)));
    }
}

/// Layers can start before the composition does.
fn signed_timecode(frames: i64, rate: f64) -> String {
    if frames < 0 {
        format!("-{}", timecode(-frames, rate))
    } else {
        timecode(frames, rate)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_shown_without_their_alpha() {
        assert_eq!(straight([10, 20, 30, 255]), [10, 20, 30, 255]);
        assert_eq!(straight([64, 32, 0, 128]), [128, 64, 0, 128]);
        assert_eq!(straight([0, 0, 0, 0]), [0; 4]);
        assert_eq!(signed_timecode(-30, 25.0), "-0:00:01:05");
    }
}
