// SPDX-License-Identifier: GPL-3.0-only
//! The Audio panel: level meters of what is playing, and the selected layer's levels.

use crate::i18n::tr;
use crate::properties::{property_row, section};
use crate::timeline::Edit;
use crate::widgets;
use egui::{Align2, CornerRadius, FontId, Rect, Sense, Ui, Vec2, pos2};
use mish_anim::time::layer_time;
use mish_core::command::LayerRef;
use mish_core::layer::props;
use mish_core::project::Comp;
use mish_core::property::path;
use mish_core::{Id, Time};

/// The bottom of the meters, in dBFS.
const FLOOR: f32 = -60.0;
/// How fast a bar falls, and how long its highest point stays marked.
const FALL: f32 = 24.0;
const HOLD: f64 = 1.5;

/// Meter readings that rise at once and fall slowly, so that a person can read them.
#[derive(Clone, Copy, Debug)]
pub struct Meter {
    level: [f32; 2],
    hold: [f32; 2],
    held_at: [f64; 2],
}

impl Default for Meter {
    fn default() -> Meter {
        Meter {
            level: [FLOOR; 2],
            hold: [FLOOR; 2],
            held_at: [0.0; 2],
        }
    }
}

impl Meter {
    /// Peaks in dBFS at time `now`, `dt` seconds after the last ones; none when nothing
    /// plays.
    pub fn feed(&mut self, peak_db: Option<[f32; 2]>, now: f64, dt: f32) {
        for c in 0..2 {
            let p = peak_db.map_or(FLOOR, |p| p[c].max(FLOOR));
            self.level[c] = p.max(self.level[c] - FALL * dt).max(FLOOR);
            if p >= self.hold[c] && p > FLOOR {
                self.hold[c] = p;
                self.held_at[c] = now;
            } else if now - self.held_at[c] > HOLD {
                self.hold[c] = self.level[c];
            }
        }
    }

    /// Something still moves.
    fn alive(&self) -> bool {
        self.level.iter().chain(&self.hold).any(|v| *v > FLOOR)
    }
}

/// A layer's sound to change: its id and the current time in the composition.
pub struct LayerSound<'a> {
    pub comp_id: Id,
    pub comp: &'a Comp,
    pub layer: Id,
    pub t: Time,
}

pub fn panel(ui: &mut Ui, meter: &Meter, sound: Option<LayerSound<'_>>, edits: &mut Vec<Edit>) {
    let p = widgets::palette(ui);
    section(ui, "audio-output");
    let left = 18.0;
    let right = 44.0;
    for (c, key) in ["audio-left", "audio-right"].into_iter().enumerate() {
        let (r, resp) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), 18.0), Sense::hover());
        let (db, hold) = (meter.level[c], meter.hold[c]);
        resp.widget_info(|| {
            let mut i = egui::WidgetInfo::labeled(egui::Role::ProgressIndicator, true, tr(key));
            i.value = Some(f64::from(db));
            i
        });
        let bar = Rect::from_min_max(
            pos2(r.left() + left, r.top() + 4.0),
            pos2(r.right() - right, r.bottom() - 4.0),
        );
        let x = |db: f32| bar.left() + bar.width() * ((db - FLOOR) / -FLOOR).clamp(0.0, 1.0);
        let painter = ui.painter();
        painter.text(
            r.left_center(),
            Align2::LEFT_CENTER,
            tr(key),
            FontId::proportional(12.0),
            p.text_dim,
        );
        painter.rect_filled(bar, CornerRadius::ZERO, p.base);
        // Up to -6 dB is ordinary, then loud; at 0 it clips.
        for (from, to, color) in [(FLOOR, -6.0, p.text_dim), (-6.0, 0.0, p.warn)] {
            if db > from {
                painter.rect_filled(
                    Rect::from_min_max(pos2(x(from), bar.top()), pos2(x(db.min(to)), bar.bottom())),
                    CornerRadius::ZERO,
                    color,
                );
            }
        }
        if hold > FLOOR {
            let color = if hold >= 0.0 { p.error } else { p.text };
            painter.line_segment(
                [pos2(x(hold), bar.top()), pos2(x(hold), bar.bottom())],
                egui::Stroke::new(2.0, color),
            );
        }
        let text = if hold > FLOOR {
            format!("{hold:.1}")
        } else {
            "–∞".to_owned()
        };
        painter.text(
            r.right_center(),
            Align2::RIGHT_CENTER,
            text,
            FontId::monospace(12.0),
            if hold >= 0.0 { p.error } else { p.text },
        );
    }
    // The scale.
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 12.0), Sense::hover());
    // As many numbers as there is room for, down from zero.
    let font = FontId::proportional(10.0);
    let widest = ui
        .painter()
        .layout_no_wrap("-60".to_owned(), font, p.text_faint);
    let apart = (r.width() - left - right) * 12.0 / -FLOOR;
    let every = [1, 2, 5].into_iter();
    let every = every
        .clone()
        .find(|n| *n as f32 * apart >= widest.size().x + 6.0);
    for n in (0..=5).step_by(every.unwrap_or(5)) {
        let db = -12 * n;
        let k = (db as f32 - FLOOR) / -FLOOR;
        let x = r.left() + left + (r.width() - left - right) * k;
        ui.painter().text(
            pos2(x, r.center().y),
            Align2::CENTER_CENTER,
            db.to_string(),
            FontId::proportional(10.0),
            p.text_faint,
        );
    }
    if meter.alive() {
        ui.ctx().request_repaint();
    }

    section(ui, "audio-layer");
    let levels = path(&[props::AUDIO, props::AUDIO_LEVELS]);
    let found = sound.as_ref().and_then(|s| {
        let l = s.comp.layers.get(&s.layer)?;
        Some((s, l, l.props.get(&levels)?))
    });
    let Some((s, l, prop)) = found else {
        ui.label(
            egui::RichText::new(tr("audio-no-layer"))
                .size(12.0)
                .color(p.text_faint),
        );
        return;
    };
    let at = LayerRef {
        comp: s.comp_id,
        layer: s.layer,
    };
    if let Some(e) = property_row(
        ui,
        ("audio", s.comp_id, s.layer),
        at,
        "prop-audio-levels",
        &levels,
        prop,
        false,
        layer_time(l, s.t),
    ) {
        edits.push(e);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meters_rise_at_once_fall_slowly_and_hold_the_peak() {
        let mut m = Meter::default();
        assert!(!m.alive());
        m.feed(Some([-6.0, f32::NEG_INFINITY]), 1.0, 0.1);
        assert_eq!(m.level, [-6.0, FLOOR]);
        m.feed(Some([-30.0, -30.0]), 1.5, 0.5);
        assert_eq!(m.level, [-18.0, -30.0]);
        assert_eq!(m.hold, [-6.0, -30.0], "the peak stays marked");
        m.feed(None, 3.0, 1.0);
        assert_eq!(m.hold[0], m.level[0], "for a while");
        m.feed(None, 10.0, 7.0);
        assert!(!m.alive());
    }
}
