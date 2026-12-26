// SPDX-License-Identifier: GPL-3.0-only
//! The selected vertices as one thing: the box around them, and scaling and turning them
//! with its handles in the viewer or by numbers in the Properties panel.

use super::*;
use crate::handles::{scale_factors, turn};
use crate::i18n::trf;
use crate::theme::ON_IMAGE;
use egui::Color32;
use mish_core::Time;
use mish_vector::kurbo::Rect as Box2;
use std::collections::BTreeSet;

/// The box stands this far from the vertices, in points, so that both can be taken.
const APART: f32 = 12.0;
/// Outside its corners the box is turned.
const TURN: f32 = 18.0;

/// The colour of the box: neither that of a layer nor of a path.
const COLOR: Color32 = Color32::from_rgb(0xF2, 0xF2, 0xEE);

/// The selected vertices of one path as it is now.
#[derive(Clone, Debug)]
pub struct Picked {
    item: Item,
    path: BezierPath,
    which: BTreeSet<usize>,
    /// From where the path is kept to its layer.
    space: Affine,
}

/// The selected vertices of a layer at layer time `tau`, by path: the paths of the layer as it
/// is written, where they are in the one that is `drawn`.
pub fn picked(
    id: Id,
    l: &Layer,
    drawn: &Layer,
    tau: Time,
    vertices: &BTreeSet<(Id, Item, usize)>,
) -> Vec<Picked> {
    let own = || vertices.iter().filter(|v| v.0 == id);
    let paths: BTreeSet<Item> = own().map(|v| v.1).collect();
    let one = |item: Item| {
        let prop = l.props.get(&item.prop(props::PATH))?;
        let Value::Path(path) = mish_anim::value_at(prop, tau) else {
            return None;
        };
        let space = match item {
            Item::Mask(_) => Affine::IDENTITY,
            Item::Shape(s) => mish_render::vector::shape_space(drawn, s, tau)?,
            Item::Effect(_) | Item::Animator(_) => return None,
        };
        let which = own().filter(|v| v.1 == item).map(|v| v.2);
        let which: BTreeSet<usize> = which.filter(|i| *i < path.vertices.len()).collect();
        let free = !l.switches.lock && mish_anim::drawing::is_free(l, item);
        (free && !which.is_empty()).then_some(Picked {
            item,
            path,
            which,
            space,
        })
    };
    paths.into_iter().filter_map(one).collect()
}

/// The box around them under `map`, which takes the layer somewhere. None for fewer than
/// two vertices: one has no size and no angle.
pub fn bounds<'a>(all: impl IntoIterator<Item = (&'a Picked, Affine)>) -> Option<Box2> {
    let all: Vec<_> = all.into_iter().collect();
    let count: usize = all.iter().map(|(p, _)| p.which.len()).sum();
    if count > 1 { around(all) } else { None }
}

/// The same also for a single one, where it is a point.
pub fn around<'a>(all: impl IntoIterator<Item = (&'a Picked, Affine)>) -> Option<Box2> {
    let points = all.into_iter().flat_map(|(p, map)| {
        let to = map * p.space;
        p.which.iter().map(move |i| to * point(p.path.vertices[*i]))
    });
    let points: Vec<Point> = points.collect();
    let (first, rest) = points.split_first()?;
    let whole = rest
        .iter()
        .fold(Box2::from_points(*first, *first), |b, p| b.union_pt(*p));
    Some(whole)
}

/// Commands that move them by a map of the layer, and their tangents along.
pub fn moved(at: LayerRef, l: &Layer, tau: Time, all: &[Picked], by: &Affine) -> Vec<Command> {
    let one = |p: &Picked| {
        let own = inverse(&p.space)? * *by * p.space;
        let mut path = p.path.clone();
        edit::transform(&mut path, &p.which, &own);
        let name = p.item.prop(props::PATH);
        let prop = l.props.get(&name)?;
        let v = Value::Path(path);
        Some(crate::properties::set_command(at, &name, prop, tau, v))
    };
    all.iter().filter_map(one).collect()
}

/// The map that makes `from` as large as `to` and puts it there. A side without a length
/// is only moved.
pub fn onto(from: Box2, to: Box2) -> Affine {
    let k = |a: f64, b: f64| if a.abs() > 1e-9 { b / a } else { 1.0 };
    let (sx, sy) = (k(from.width(), to.width()), k(from.height(), to.height()));
    Affine::translate(to.center().to_vec2())
        * Affine::scale_non_uniform(sx, sy)
        * Affine::translate(-from.center().to_vec2())
}

pub fn turned(around: Point, degrees: f64) -> Affine {
    Affine::translate(around.to_vec2())
        * Affine::rotate(degrees.to_radians())
        * Affine::translate(-around.to_vec2())
}

/// A drag of the box.
#[derive(Clone, Debug)]
pub(super) struct Frame {
    press: Pos2,
    how: How,
    /// In the composition, as it was.
    rect: Box2,
    layers: Layers,
    gesture: Gesture,
}

#[derive(Clone, Copy, Debug)]
enum How {
    Scale {
        handle: [f64; 2],
        axes: (bool, bool),
    },
    /// Where the pointer was last and how far it went around, so that it can go on past
    /// half a turn.
    Turn { last: Pos2, so_far: f64 },
}

/// Selected vertices by layer.
type Layers = Vec<(Id, Vec<Picked>)>;

/// The selected vertices of all layers, and the box around them in the composition.
fn all(h: &Handles<'_>) -> Option<(Box2, Layers)> {
    let ids: BTreeSet<Id> = h.st.vertices.iter().map(|v| v.0).collect();
    let mut layers = Vec::new();
    for id in ids {
        let l = h.comp.layers.get(&id)?;
        let drawn = h.drawn.layers.get(&id)?;
        let own = picked(id, l, drawn, layer_time(l, h.t), &h.st.vertices);
        layers.push((id, own));
    }
    let with = layers.iter().flat_map(|(id, all)| {
        let world = affine(&h.world(*id));
        all.iter().map(move |p| (p, world))
    });
    Some((bounds(with)?, layers))
}

/// Whether there is a box: then that of the layer stands back.
pub fn is_shown(h: &Handles<'_>) -> bool {
    h.drawing.tool == Tool::Select && h.st.vertices.len() > 1
}

pub(super) fn show(ui: &mut Ui, h: &mut Handles<'_>) {
    if !is_shown(h) {
        return;
    }
    let Some((rect, layers)) = all(h) else { return };
    let to = h.to_screen();
    let r = Rect::from_two_pos(
        on_screen(to * Point::new(rect.x0, rect.y0)),
        on_screen(to * Point::new(rect.x1, rect.y1)),
    )
    .expand(APART);
    let painter = ui.painter().with_clip_rect(ui.clip_rect());
    let under = Stroke::new(3.0, Color32::from_black_alpha(90));
    let kind = egui::StrokeKind::Middle;
    painter.rect_stroke(r, CornerRadius::ZERO, under, kind);
    painter.rect_stroke(r, CornerRadius::ZERO, Stroke::new(1.0, COLOR), kind);
    let (x, y) = (rect.center().x, rect.center().y);
    // Clockwise from the top left, like those of a layer.
    let handles = [
        (
            [rect.x0, rect.y0],
            (true, true),
            r.left_top(),
            "viewer-handle-tl",
        ),
        (
            [x, rect.y0],
            (false, true),
            r.center_top(),
            "viewer-handle-t",
        ),
        (
            [rect.x1, rect.y0],
            (true, true),
            r.right_top(),
            "viewer-handle-tr",
        ),
        (
            [rect.x1, y],
            (true, false),
            r.right_center(),
            "viewer-handle-r",
        ),
        (
            [rect.x1, rect.y1],
            (true, true),
            r.right_bottom(),
            "viewer-handle-br",
        ),
        (
            [x, rect.y1],
            (false, true),
            r.center_bottom(),
            "viewer-handle-b",
        ),
        (
            [rect.x0, rect.y1],
            (true, true),
            r.left_bottom(),
            "viewer-handle-bl",
        ),
        (
            [rect.x0, y],
            (true, false),
            r.left_center(),
            "viewer-handle-l",
        ),
    ];
    let name = tr("vertices-selected");
    let mut take = |ui: &Ui, how: How| {
        if let Some(press) = ui.input(|i| i.pointer.press_origin()) {
            h.drawing.grab = Some(Grab::Frame(Frame {
                press,
                how,
                rect,
                layers: layers.clone(),
                gesture: Gesture::fresh(),
            }));
        }
    };
    let part = |ui: &Ui, at: Pos2, size: f32, what: &str, key: &str, i: usize, place: &str| {
        let r = Rect::from_center_size(at, Vec2::splat(size));
        let resp = ui.interact(r, egui::Id::unique(("viewer_frame", what, i)), Sense::DRAG);
        resp.widget_info(|| {
            let args = [("name", name.into()), ("where", tr(place).into())];
            egui::WidgetInfo::labeled(egui::Role::Button, true, trf(key, &args))
        });
        resp
    };
    for (i, (_, axes, s, place)) in handles.iter().enumerate() {
        if !(axes.0 && axes.1) {
            continue;
        }
        let at = *s + (*s - r.center()).normalized() * (TURN * 0.7);
        let resp = part(ui, at, TURN, "turn", "a11y-rotate", i, place);
        if resp.on_hover_cursor(egui::CursorIcon::Alias).drag_started() {
            let last = ui.input(|i| i.pointer.press_origin()).unwrap_or(at);
            take(ui, How::Turn { last, so_far: 0.0 });
        }
    }
    for (i, (handle, axes, s, place)) in handles.iter().enumerate() {
        let sq = Rect::from_center_size(*s, Vec2::splat(7.0));
        painter.rect_filled(sq, CornerRadius::ZERO, ON_IMAGE.base);
        let edge = Stroke::new(1.0, COLOR);
        painter.rect_stroke(sq, CornerRadius::ZERO, edge, egui::StrokeKind::Inside);
        let cursor = match (axes, i) {
            ((true, false), _) => egui::CursorIcon::ResizeHorizontal,
            ((false, true), _) => egui::CursorIcon::ResizeVertical,
            (_, 0 | 4) => egui::CursorIcon::ResizeNwSe,
            _ => egui::CursorIcon::ResizeNeSw,
        };
        let resp = part(ui, *s, 2.0 * NEAR, "scale", "a11y-resize", i, place);
        if resp.on_hover_cursor(cursor).drag_started() {
            let (handle, axes) = (*handle, *axes);
            take(ui, How::Scale { handle, axes });
        }
    }
}

/// Shift keeps the form, or turns by eighths; Alt scales around the middle.
pub(super) fn drag(h: &mut Handles<'_>, f: &mut Frame, q: Pos2, m: egui::Modifiers) {
    let middle = f.rect.center();
    let by = match &mut f.how {
        How::Scale { handle, axes } => {
            // The handle stands apart from the vertices: how far it went counts.
            let d = (q - f.press) / h.scale;
            let p = [handle[0] + f64::from(d.x), handle[1] + f64::from(d.y)];
            let around = if m.alt {
                [middle.x, middle.y]
            } else {
                [2.0 * middle.x - handle[0], 2.0 * middle.y - handle[1]]
            };
            let [sx, sy] = scale_factors(around, *handle, p, *axes, m.shift);
            let around = point(around).to_vec2();
            Affine::translate(around)
                * Affine::scale_non_uniform(sx, sy)
                * Affine::translate(-around)
        }
        How::Turn { last, so_far } => {
            let at = |q: Pos2| {
                let p = h.under(q);
                [p.x, p.y]
            };
            *so_far += turn([middle.x, middle.y], at(*last), at(q));
            *last = q;
            let step = if m.shift { 45.0 } else { 0.0 };
            let degrees = if step > 0.0 {
                (*so_far / step).round() * step
            } else {
                *so_far
            };
            turned(middle, degrees)
        }
    };
    let mut commands = Vec::new();
    for (id, all) in &f.layers {
        let world = affine(&h.world(*id));
        let (Some(l), Some(back)) = (h.comp.layers.get(id), inverse(&world)) else {
            continue;
        };
        let own = back * by * world;
        commands.extend(moved(h.at(*id), l, layer_time(l, h.t), all, &own));
    }
    if !commands.is_empty() {
        let label = "cmd-path".into();
        let all = Command::Batch { label, commands };
        h.edits.push((all, Some(f.gesture)));
    }
}
