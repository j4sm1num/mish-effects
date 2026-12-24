// SPDX-License-Identifier: GPL-3.0-only
//! A curve as a small picture of itself, and the window under it where its points are placed.

use crate::fields::{self, Format};
use crate::i18n::{tr, trf};
use crate::properties::picker_gesture;
use crate::widgets;
use egui::{Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2, pos2};
use mish_core::Gesture;
use mish_core::value::{BezierPath, Value};
use mish_effects::{Description, POINTS, Values};

/// The side of the graph in the window.
const SIDE: f32 = 240.0;

/// How close to each other two points can be moved.
const GAP: f64 = 0.005;

fn path(vertices: Vec<[f64; 2]>) -> BezierPath {
    let n = vertices.len();
    BezierPath {
        vertices,
        in_tangents: vec![[0.0; 2]; n],
        out_tangents: vec![[0.0; 2]; n],
        ..BezierPath::default()
    }
}

/// The points in order, those that count.
fn points(p: &BezierPath) -> Vec<[f64; 2]> {
    let mut all: Vec<_> = p
        .vertices
        .iter()
        .map(|v| v.map(|v| v.clamp(0.0, 1.0)))
        .collect();
    if all.is_empty() {
        all = vec![[0.0; 2], [1.0; 2]];
    }
    all.sort_by(|a, b| a[0].total_cmp(&b[0]));
    all.truncate(POINTS);
    all
}

/// The curves that the effect makes of its values: what is drawn is what is rendered.
fn values(of: &'static Description, id: &str, p: &BezierPath) -> Values {
    let own = |name: &str| (name == id).then(|| Value::Path(p.clone()));
    Values::new(of, [1.0; 2], own, |c| c)
}

fn place(r: Rect, [x, y]: [f64; 2]) -> Pos2 {
    pos2(
        r.left() + r.width() * x as f32,
        r.bottom() - r.height() * y as f32,
    )
}

fn paint(ui: &Ui, r: Rect, id: &str, v: &Values, width: f32) {
    let steps = r.width().ceil().max(2.0) as usize;
    let line = (0..=steps).map(|i| {
        let x = i as f64 / steps as f64;
        place(r, [x, v.along(id, x)])
    });
    let p = widgets::palette(ui);
    let color = match id {
        "red" => Color32::from_rgb(0xe0, 0x6c, 0x60),
        "green" => Color32::from_rgb(0x6d, 0xb8, 0x6b),
        "blue" => Color32::from_rgb(0x6c, 0x9b, 0xe8),
        _ => p.text,
    };
    ui.painter().line(line.collect(), Stroke::new(width, color));
}

/// The curve as a button; the new one while it is changed in the window under it.
pub fn button(
    ui: &mut Ui,
    id: egui::Id,
    of: &'static Description,
    param: &'static str,
    name: &str,
    now: &BezierPath,
    width: f32,
) -> Option<(BezierPath, Gesture)> {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(width, 18.0), Sense::click());
    let p = widgets::palette(ui);
    let edge = if resp.hovered() { p.text_dim } else { p.line };
    ui.painter().rect_filled(r, CornerRadius::same(2), p.raised);
    paint(ui, r.shrink(3.0), param, &values(of, param, now), 1.5);
    let inside = egui::StrokeKind::Inside;
    ui.painter()
        .rect_stroke(r, CornerRadius::same(2), Stroke::new(1.0, edge), inside);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
    let shown = egui::Popup::menu(&resp)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| editor(ui, id, of, param, now));
    shown.and_then(|s| s.inner)
}

fn editor(
    ui: &mut Ui,
    id: egui::Id,
    of: &'static Description,
    param: &'static str,
    now: &BezierPath,
) -> Option<(BezierPath, Gesture)> {
    let p = widgets::palette(ui);
    ui.set_width(SIDE + 12.0);
    let before = points(now);
    let mut next = before.clone();
    let mut by_field = None;
    let slot = id.with("point");
    let chosen: usize = ui.data(|d| d.get_temp(slot)).unwrap_or(0);
    let mut chosen = chosen.min(next.len() - 1);

    // Room around it, so that the points at the ends can be taken.
    let (all, resp) = ui.allocate_exact_size(Vec2::splat(SIDE + 12.0), Sense::click());
    let r = all.shrink(6.0);
    ui.painter().rect_filled(r, CornerRadius::ZERO, p.base);
    let thin = Stroke::new(1.0, p.line);
    for i in 0..=4 {
        let at = i as f32 / 4.0;
        ui.painter()
            .vline(r.left() + r.width() * at, r.y_range(), thin);
        ui.painter()
            .hline(r.x_range(), r.top() + r.height() * at, thin);
    }
    ui.painter()
        .line_segment([r.left_bottom(), r.right_top()], thin);
    paint(ui, r, param, &values(of, param, now), 2.0);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tr("curve-add")));
    let from = |q: Pos2| {
        [
            f64::from(((q.x - r.left()) / r.width()).clamp(0.0, 1.0)),
            f64::from(((r.bottom() - q.y) / r.height()).clamp(0.0, 1.0)),
        ]
    };
    if resp.clicked() && next.len() < POINTS {
        // With the keyboard: on the line, where most room is.
        let at = resp.interact_pointer_pos().map(from).unwrap_or_else(|| {
            let x = widest(&next);
            [x, values(of, param, now).along(param, x).clamp(0.0, 1.0)]
        });
        let i = next.partition_point(|v| v[0] <= at[0]);
        next.insert(i, at);
        next[i] = between(&next, i, at);
        chosen = i;
    }
    for (i, v) in before.iter().enumerate() {
        let c = place(r, *v);
        let r = Rect::from_center_size(c, Vec2::splat(14.0));
        let resp = ui.interact(r, id.with(("handle", i)), Sense::CLICK | Sense::DRAG);
        resp.widget_info(|| {
            let n = i as i64 + 1;
            let label = trf("curve-point", &[("n", n.into())]);
            egui::WidgetInfo::selected(egui::Role::RadioButton, true, i == chosen, label)
        });
        if resp.clicked() || resp.drag_started() {
            chosen = i;
        }
        if resp.dragged()
            && let Some(q) = resp.interact_pointer_pos()
        {
            next[i] = between(&next, i, from(q));
        }
        if resp.double_clicked() && next.len() > 2 {
            next.remove(i);
            chosen = i.saturating_sub(1);
        }
        let fill = if i == chosen { p.accent } else { p.panel };
        let edge = if resp.hovered() { p.text } else { p.text_dim };
        ui.painter().circle(c, 4.0, fill, Stroke::new(1.5, edge));
    }
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let fmt = Format::plain(0.2).suffix(" %").range(0.0, 100.0);
        for (axis, key) in ["curve-input", "curve-output"].into_iter().enumerate() {
            let Some(own) = next.get(chosen).copied() else {
                continue;
            };
            ui.label(tr(key));
            let v = own[axis] * 100.0;
            let field = id.with(key);
            if let Some(c) = fields::number(ui, field, v, fmt, 60.0, false, tr(key)) {
                let mut to = own;
                to[axis] = c.value / 100.0;
                next[chosen] = between(&next, chosen, to);
                by_field = Some(c.gesture.unwrap_or_else(Gesture::fresh));
            }
        }
    });
    ui.horizontal(|ui| {
        // Two are what makes a line.
        let enough = next.len() > 2;
        let gone = ui.add_enabled(enough, egui::Button::new(tr("curve-delete")));
        if gone.clicked() {
            next.remove(chosen);
            chosen = chosen.saturating_sub(1);
        }
        let usual = vec![[0.0; 2], [1.0; 2]];
        let bent = next != usual;
        let back = ui.add_enabled(bent, egui::Button::new(tr("curve-straight")));
        if back.clicked() {
            next = usual;
            chosen = 0;
        }
    });
    ui.data_mut(|d| d.insert_temp(slot, chosen));
    if next == before {
        return None;
    }
    let gesture = by_field.unwrap_or_else(|| picker_gesture(ui, id));
    Some((path(next), gesture))
}

/// The middle of the widest room between two points.
fn widest(all: &[[f64; 2]]) -> f64 {
    let room = |w: &&[[f64; 2]]| w[1][0] - w[0][0];
    let pairs = all.windows(2);
    let w = pairs.max_by(|a, b| room(a).total_cmp(&room(b)));
    w.map_or(0.5, |w| (w[0][0] + w[1][0]) / 2.0)
}

/// A place for point `i` that is not beyond its neighbours.
fn between(all: &[[f64; 2]], i: usize, at: [f64; 2]) -> [f64; 2] {
    let before = i.checked_sub(1).and_then(|i| all.get(i));
    let low = before.map_or(0.0, |v| v[0] + GAP);
    let high = all.get(i + 1).map_or(1.0, |v| v[0] - GAP);
    // No room between them: in the middle.
    let x = if low > high {
        (low + high) / 2.0
    } else {
        at[0].clamp(low, high)
    };
    [x, at[1].clamp(0.0, 1.0)]
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::{Harness, kittest::Queryable as _};

    #[test]
    fn points_keep_their_order() {
        let all = [[0.0, 0.0], [0.5, 0.5], [1.0, 1.0]];
        assert_eq!(between(&all, 1, [2.0, 2.0]), [1.0 - GAP, 1.0]);
        assert_eq!(between(&all, 1, [-1.0, 0.3]), [GAP, 0.3]);
        assert_eq!(between(&all, 0, [0.2, -1.0]), [0.2, 0.0]);
        let tight = [[0.5, 0.0], [0.5, 0.1], [0.5, 0.2]];
        assert_eq!(between(&tight, 1, [0.0, 0.1]), [0.5, 0.1]);
    }

    #[test]
    fn a_curve_is_bent_with_the_mouse_and_by_typing() {
        let of = mish_effects::find("curves").expect("built in");
        let mut h = Harness::builder()
            .with_size(Vec2::new(400.0, 420.0))
            .build_ui_state(
                move |ui, now: &mut BezierPath| {
                    let id = egui::Id::unique("c");
                    if let Some((v, _)) = button(ui, id, of, "red", "Red", now, 120.0) {
                        *now = v;
                    }
                },
                path(vec![[0.0; 2], [1.0; 2]]),
            );
        h.get_by_label("Red").click();
        h.run_steps(3);
        // A click in the graph is a new point there.
        let graph = h.get_by_label(tr("curve-add")).rect().shrink(6.0);
        let at = place(graph, [0.25, 0.5]);
        h.hover_at(at);
        h.run_steps(1);
        h.drag_at(at);
        h.drop_at(at);
        h.run_steps(2);
        let now = h.state().vertices.clone();
        assert_eq!(now.len(), 3);
        assert!((now[1][0] - 0.25).abs() < 0.01 && (now[1][1] - 0.5).abs() < 0.01);
        // It is dragged, but not past the end.
        h.drag_at(at);
        h.run_steps(1);
        h.hover_at(place(graph, [1.0, 0.75]));
        h.run_steps(2);
        h.drop_at(place(graph, [1.0, 0.75]));
        h.run_steps(2);
        let now = h.state().vertices.clone();
        assert!(now[1][0] < 1.0 && now[1][0] > 0.9, "{now:?}");
        assert!((now[1][1] - 0.75).abs() < 0.01, "{now:?}");
        // By numbers.
        // The caption comes first, then its field.
        let named = h.query_all_by_label(tr("curve-output"));
        named.last().expect("a field").click();
        h.run_steps(2);
        h.event(egui::Event::Text("10".into()));
        h.run_steps(1);
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
        assert_eq!(h.state().vertices[1][1], 0.1);
        h.get_by_label(tr("curve-delete")).click();
        h.run_steps(2);
        assert_eq!(h.state().vertices, [[0.0, 0.0], [1.0, 1.0]]);
        // With the keyboard alone.
        h.get_by_label(tr("curve-add")).focus();
        h.run_steps(1);
        h.key_press(egui::Key::Enter);
        h.run_steps(2);
        assert_eq!(h.state().vertices, [[0.0, 0.0], [0.5, 0.5], [1.0, 1.0]]);
        h.get_by_label(tr("curve-straight")).click();
        h.run_steps(2);
        assert_eq!(h.state().vertices, [[0.0, 0.0], [1.0, 1.0]]);
    }
}
