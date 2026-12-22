// SPDX-License-Identifier: GPL-3.0-only
//! A gradient as a bar, and the window under it where its colours are placed and chosen.

use crate::colour;
use crate::fields::{self, Format};
use crate::i18n::{tr, trf};
use crate::properties::picker_gesture;
use crate::widgets;
use egui::{CornerRadius, Rect, Sense, Stroke, Ui, Vec2, pos2};
use mish_core::Gesture;
use mish_core::value::{Gradient, GradientStop};

/// Size of the bar in the window.
const BAR: Vec2 = Vec2::new(240.0, 22.0);

fn paint(ui: &Ui, r: Rect, g: &Gradient, encoded: bool) {
    colour::bar(ui, r, |at| g.color_at(at), encoded);
}

/// The gradient as a button; the new one while it is changed in the window under it.
pub fn button(
    ui: &mut Ui,
    id: egui::Id,
    g: &Gradient,
    width: f32,
    encoded: bool,
) -> Option<(Gradient, Gesture)> {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(width, 18.0), Sense::click());
    paint(ui, r, g, encoded);
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::ColorWell, true, tr("prop-gradient"))
    });
    let shown = egui::Popup::menu(&resp)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| editor(ui, id, g, encoded));
    shown.and_then(|s| s.inner)
}

fn editor(ui: &mut Ui, id: egui::Id, g: &Gradient, encoded: bool) -> Option<(Gradient, Gesture)> {
    let p = widgets::palette(ui);
    let mut next = g.clone();
    let mut by_field = None;
    ui.set_width(BAR.x);
    let slot = id.with("stop");
    let chosen: usize = ui.data(|d| d.get_temp(slot)).unwrap_or(0);
    let mut chosen = chosen.min(next.stops.len().saturating_sub(1));

    let (bar, resp) = ui.allocate_exact_size(BAR, Sense::click());
    paint(ui, bar, g, encoded);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr("gradient-add")));
    let place = |x: f32| f64::from(((x - bar.left()) / bar.width()).clamp(0.0, 1.0));
    if resp.clicked()
        && let Some(q) = resp.interact_pointer_pos()
    {
        // Where the colour is what it was: nothing changes yet.
        let at = place(q.x);
        chosen = next.stops.partition_point(|s| s.at <= at);
        let color = g.color_at(at);
        next.stops.insert(chosen, GradientStop { at, color });
    }
    resp.on_hover_text(tr("gradient-add"));
    let (track, _) = ui.allocate_exact_size(Vec2::new(BAR.x, 14.0), Sense::hover());
    for i in 0..g.stops.len() {
        let x = colour::on_bar(bar, g.stops[i].at).x;
        let r = Rect::from_center_size(pos2(x, track.center().y), Vec2::new(12.0, 14.0));
        let resp = ui.interact(r, id.with(("handle", i)), Sense::CLICK | Sense::DRAG);
        resp.widget_info(|| {
            let n = i as i64 + 1;
            let label = trf("gradient-stop", &[("n", n.into())]);
            egui::WidgetInfo::selected(egui::Role::RadioButton, true, i == chosen, label)
        });
        if resp.clicked() || resp.drag_started() {
            chosen = i;
        }
        if resp.dragged()
            && let Some(q) = resp.interact_pointer_pos()
        {
            next.stops[i].at = between(&next, i, place(q.x));
        }
        let edge = if i == chosen { p.accent } else { p.text_dim };
        let chip = Rect::from_center_size(r.center(), Vec2::splat(10.0));
        let color = colour::on_screen(g.stops[i].color, encoded).to_opaque();
        ui.painter().rect_filled(chip, CornerRadius::same(2), color);
        ui.painter().rect_stroke(
            chip,
            CornerRadius::same(2),
            Stroke::new(1.5, edge),
            egui::StrokeKind::Outside,
        );
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.label(tr("gradient-place"));
        if let Some(s) = next.stops.get(chosen).copied() {
            let fmt = Format::plain(0.2).suffix(" %").range(0.0, 100.0);
            let label = tr("gradient-place");
            let field = id.with("place");
            let v = s.at * 100.0;
            if let Some(c) = fields::number(ui, field, v, fmt, 64.0, false, label) {
                next.stops[chosen].at = between(&next, chosen, c.value / 100.0);
                by_field = Some(c.gesture.unwrap_or_else(Gesture::fresh));
            }
        }
        // Two are what makes a gradient.
        let enough = next.stops.len() > 2;
        let gone = ui.add_enabled(enough, egui::Button::new(tr("gradient-delete")));
        if gone.clicked() {
            next.stops.remove(chosen);
            chosen = chosen.saturating_sub(1);
        }
    });
    ui.add_space(4.0);
    if let Some(s) = next.stops.get_mut(chosen) {
        let slot = id.with(("hsva", chosen));
        if let Some(c) = colour::picker(ui, slot, s.color, encoded, true) {
            s.color = c;
        }
    }
    ui.data_mut(|d| d.insert_temp(slot, chosen));
    if next == *g {
        return None;
    }
    let gesture = by_field.unwrap_or_else(|| picker_gesture(ui, id));
    Some((next, gesture))
}

/// A place for colour `i` that is not beyond its neighbours.
fn between(g: &Gradient, i: usize, at: f64) -> f64 {
    let before = i.checked_sub(1).and_then(|i| g.stops.get(i));
    let lo = before.map_or(0.0, |s| s.at);
    let hi = g.stops.get(i + 1).map_or(1.0, |s| s.at);
    at.clamp(lo.min(hi), hi)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_keep_their_order() {
        let stop = |at| GradientStop {
            at,
            color: [at, 0.0, 0.0, 1.0],
        };
        let g = Gradient {
            stops: vec![stop(0.2), stop(0.5), stop(0.6)],
        };
        assert_eq!(between(&g, 1, 0.9), 0.6);
        assert_eq!(between(&g, 1, 0.1), 0.2);
        assert_eq!(between(&g, 0, -1.0), 0.0);
        assert_eq!(between(&g, 2, 2.0), 1.0);
    }
}
