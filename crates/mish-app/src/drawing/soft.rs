// SPDX-License-Identifier: GPL-3.0-only
//! How soft the edge of a mask is at each of its vertices: a handle beside the vertex, a line
//! where the softness ends, and the same as a number for the Properties panel.

use super::*;
use crate::i18n::trf;
use crate::theme::ON_IMAGE;
use egui::Color32;
use mish_core::Time;
use mish_vector::feather::{boundary, outwards};
use std::collections::BTreeSet;

/// The handle of a hard vertex stands this far from it, in points, so that it can be taken.
const APART: f32 = 20.0;
/// With the box around several vertices it stands outside of that and of its handles.
const APART_OF_BOX: f32 = 48.0;

/// Pulling the handle of a vertex.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pull {
    layer: Id,
    item: Item,
    index: usize,
    /// How much further out the handle was than the softness, in units of the layer.
    ahead: f64,
    gesture: Gesture,
}

/// Only what encloses something has an edge.
fn can(item: Item, path: &BezierPath) -> bool {
    matches!(item, Item::Mask(_)) && path.closed && path.vertices.len() > 1
}

/// How soft the selected vertices of masks are: that of the first one, and the command that
/// makes all of them as soft as it is told.
pub fn of_selected(
    at: LayerRef,
    l: &Layer,
    tau: Time,
    vertices: &BTreeSet<(Id, Item, usize)>,
) -> Option<(f64, impl Fn(f64) -> Vec<Command>)> {
    let own: Vec<(Item, usize)> = vertices
        .iter()
        .filter(|v| v.0 == at.layer && mish_anim::drawing::is_free(l, v.1))
        .map(|v| (v.1, v.2))
        .collect();
    let items: BTreeSet<Item> = own.iter().map(|v| v.0).collect();
    let paths: Vec<(Item, &Property, BezierPath)> = items
        .into_iter()
        .filter_map(|item| {
            let prop = l.props.get(&item.prop(props::PATH))?;
            match mish_anim::value_at(prop, tau) {
                Value::Path(p) if can(item, &p) => Some((item, prop, p)),
                _ => None,
            }
        })
        .collect();
    if l.switches.lock {
        return None;
    }
    let (item, _, path) = paths.first()?;
    let first = own.iter().find(|v| v.0 == *item)?.1;
    let now = path.feather_at(first);
    let set = move |to: f64| {
        let one = |(item, prop, path): &(Item, &Property, BezierPath)| {
            let mut path = path.clone();
            let mine = own.iter().filter(|v| v.0 == *item);
            mine.for_each(|v| path.set_feather(v.1, to));
            let name = item.prop(props::PATH);
            crate::properties::set_command(at, &name, prop, tau, Value::Path(path))
        };
        paths.iter().map(one).collect()
    };
    Some((now, set))
}

/// Where the softness of a mask ends.
pub(super) fn line(
    painter: &egui::Painter,
    h: &Handles<'_>,
    (layer, item): (Id, Item),
    path: &BezierPath,
    space: Affine,
    color: Color32,
) {
    if path.feather.is_empty() || !can(item, path) {
        return;
    }
    let l = h.comp.layers.get(&layer);
    let grown = l.and_then(|l| {
        let prop = l.props.get(&item.prop(props::EXPANSION))?;
        mish_anim::value_at(prop, layer_time(l, h.t))
            .components()
            .first()
            .copied()
    });
    let to = h.to_screen() * space;
    let scale = mish_vector::geometry::largest_scale(to);
    let ends = to * boundary(path, grown.unwrap_or(0.0), scale);
    for points in paths::lines(&ends) {
        let dashes = egui::Shape::dashed_line(&points, Stroke::new(1.0, color), 4.0, 3.0);
        painter.extend(dashes);
    }
}

/// The handle of a selected vertex.
pub(super) fn handle(
    ui: &Ui,
    h: &mut Handles<'_>,
    painter: &egui::Painter,
    (layer, item, index): (Id, Item, usize),
    (path, space): (&BezierPath, Affine),
    (name, color): (&str, Color32),
) {
    if !can(item, path) || h.drawing.tool != Tool::Select {
        return;
    }
    let Some(out) = outwards(path, index) else {
        return;
    };
    let v = point(path.vertices[index]);
    let to = h.to_screen() * space;
    let soft = path.feather_at(index);
    // How long a unit is on the screen in this direction.
    let unit = (to * (v + out) - to * v).hypot();
    if unit < 1e-9 {
        return;
    }
    let apart = if frame::is_shown(h) {
        APART_OF_BOX
    } else {
        APART
    };
    let near = f64::from(apart) / unit;
    // Beside the vertex as long as it would lie on it.
    let far = match soft {
        s if s.abs() >= near => s,
        s if s < 0.0 => -near,
        _ => near,
    };
    let (at, end) = (on_screen(to * v), on_screen(to * (v + out * far)));
    painter.line_segment([at, end], Stroke::new(1.0, color));
    let fill = if soft == 0.0 { ON_IMAGE.base } else { color };
    painter.circle_filled(end, 4.5, ON_IMAGE.base);
    painter.circle_filled(end, 3.0, fill);
    painter.circle_stroke(end, 4.0, Stroke::new(1.0, color));
    let r = Rect::from_center_size(end, Vec2::splat(2.0 * NEAR));
    let id = egui::Id::unique(("viewer_feather", h.comp_id, layer, item, index));
    let resp = ui.interact(r, id, Sense::DRAG);
    resp.widget_info(|| {
        let n = index as i64 + 1;
        let label = trf(
            "a11y-vertex-soft",
            &[("n", n.into()), ("name", name.into())],
        );
        egui::WidgetInfo::labeled(egui::Role::Button, true, label)
    });
    if resp.on_hover_text(tr("vertex-soft-tip")).drag_started() {
        h.drawing.grab = Some(Grab::Feather(Pull {
            layer,
            item,
            index,
            ahead: far - soft,
            gesture: Gesture::fresh(),
        }));
    }
}

pub(super) fn pull(h: &mut Handles<'_>, g: &Pull, q: Pos2) {
    let Some(l) = h.comp.layers.get(&g.layer) else {
        return;
    };
    let (Some((_, path)), Some(space)) = (h.path(g.layer, g.item), h.space(g.layer, l, g.item))
    else {
        return;
    };
    let (Some(out), Some(back)) = (outwards(&path, g.index), inverse(&space)) else {
        return;
    };
    let v = point(path.vertices[g.index]);
    let far = (back * h.under(q) - v).dot(out);
    // The stretch between the vertex and its handle is no softness, on either side.
    let soft = if g.ahead > 0.0 {
        if far >= 0.0 {
            (far - g.ahead).max(0.0)
        } else {
            far
        }
    } else if far <= 0.0 {
        (far - g.ahead).min(0.0)
    } else {
        far
    };
    let at = h.at(g.layer);
    let tau = layer_time(l, h.t);
    let Some((_, set)) = of_selected(at, l, tau, &h.st.vertices) else {
        return;
    };
    let commands = set((soft * 10.0).round() / 10.0);
    let label = "cmd-mask-soft".into();
    h.edits
        .push((Command::Batch { label, commands }, Some(g.gesture)));
}
