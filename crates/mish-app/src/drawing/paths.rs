// SPDX-License-Identifier: GPL-3.0-only
//! The paths of masks and shapes over the image: their outlines, vertices and tangents, and
//! moving them.

use super::*;
use crate::i18n::trf;
use crate::theme::ON_IMAGE;
use crate::timeline::{TimelineState, label_color};
use egui::Color32;
use mish_anim::drawing;
use mish_core::drawing::{Shape, ShapeKind, find};
use mish_core::{Comp, Time};
use mish_vector::geometry;
use mish_vector::kurbo::{BezPath, PathEl};
use std::collections::BTreeSet;

/// The outlines of shapes, and of masks without a colour of their own.
const OUTLINE: Color32 = Color32::from_rgb(0x6F, 0xC3, 0xE0);

/// With more vertices than this on the image only those of what is selected can be taken.
const MANY: usize = 600;

/// A path on the image.
#[derive(Clone, Debug)]
pub(super) struct Shown {
    pub layer: Id,
    pub item: Item,
    /// The path itself, if its vertices can be moved.
    pub path: Option<BezierPath>,
    /// From where it is kept to the composition.
    pub space: Affine,
    /// On the screen.
    outline: BezPath,
    color: Color32,
    /// What moves when the outline is dragged.
    whole: Option<Item>,
}

/// The paths of the selected layers: of the selected masks and shapes, or of all if none is.
/// Masks that are not selected are still seen.
pub(super) fn shown(h: &Handles<'_>) -> Vec<Shown> {
    let screen = h.to_screen();
    let mut out = Vec::new();
    for (id, l) in h.comp.layers_in_order() {
        if !h.st.selected.contains(&id) || l.masks.is_empty() && l.shapes.is_empty() {
            continue;
        }
        let tau = layer_time(l, h.t);
        let world = affine(&h.world(id));
        let chosen = h.st.items_of(id, l);
        for m in &l.masks {
            let item = Item::Mask(m.id);
            let Some((_, path)) = h.path(id, item) else {
                continue;
            };
            let free = !l.switches.lock && !m.locked;
            let active = free && (chosen.is_empty() || chosen.contains(&item));
            let color = label_color(m.label).unwrap_or(OUTLINE);
            out.push(Shown {
                layer: id,
                item,
                outline: screen * world * geometry::bezier(&path),
                path: active.then_some(path),
                space: world,
                color: if free { color } else { ON_IMAGE.text_faint },
                whole: free.then_some(item),
            });
        }
        let mut shape = |s: &Shape, whole: Option<Item>| {
            if !s.kind.is_path() {
                return;
            }
            let item = Item::Shape(s.id);
            let outline = mish_render::vector::shape_outline(l, s.id, tau);
            let space = h.space(id, l, item);
            let own = (s.kind == ShapeKind::Path).then(|| h.path(id, item));
            let path = own.flatten().map(|(_, p)| p);
            // A path of a single vertex has no outline yet.
            if let Some(space) = space
                && (outline.is_some() || path.is_some())
            {
                out.push(Shown {
                    layer: id,
                    item,
                    outline: screen * world * outline.unwrap_or_default(),
                    path: path.filter(|_| !l.switches.lock),
                    space,
                    color: OUTLINE,
                    whole: whole.filter(|_| !l.switches.lock),
                });
            }
        };
        if chosen.is_empty() {
            for s in l.shapes.iter().flat_map(Shape::walk) {
                shape(s, None);
            }
        }
        for top in drawing::tops(l, &chosen) {
            if let Item::Shape(s) = top {
                let all = find(&l.shapes, s).map(Shape::walk).unwrap_or_default();
                all.into_iter().for_each(|s| shape(s, Some(top)));
            }
        }
    }
    let count = |s: &Shown| s.path.as_ref().map_or(0, |p| p.vertices.len());
    if out.iter().map(count).sum::<usize>() > MANY {
        for s in &mut out {
            if s.whole.is_none_or(|w| !h.st.items.contains(&(s.layer, w))) {
                s.path = None;
            }
        }
    }
    out
}

/// Moving vertices, or masks and shapes as a whole.
#[derive(Clone, Debug)]
pub(super) struct Move {
    press: Pos2,
    parts: Vec<Part>,
    gesture: Gesture,
}

#[derive(Clone, Debug)]
struct Part {
    layer: Id,
    /// From the composition to where it is kept.
    back: Affine,
    what: What,
}

#[derive(Clone, Debug)]
enum What {
    /// A path as it was, and which of its vertices move.
    Path(Item, BezierPath, Option<BTreeSet<usize>>),
    /// The position of a figure or a group as it was.
    Place(Item, [f64; 2]),
}

/// Pulling a tangent out of a vertex.
#[derive(Clone, Debug)]
pub(super) struct Tangent {
    pub layer: Id,
    pub item: Item,
    pub index: usize,
    /// The one that goes out.
    pub out: bool,
    /// The other one turns along.
    pub smooth: bool,
    /// The other one is as long, too; for new vertices.
    pub both: bool,
    /// It only begins this far from the vertex, in points.
    pub from: f32,
    pub gesture: Gesture,
}

/// The path near the pointer that can be moved as a whole.
fn whole_near(all: &[Shown], q: Pos2) -> Option<(Id, Item)> {
    let q = Point::new(q.x.into(), q.y.into());
    let far = |s: &Shown| {
        use mish_vector::kurbo::ParamCurveNearest;
        let near = s.outline.segments().map(|x| x.nearest(q, 0.01).distance_sq);
        near.fold(f64::INFINITY, f64::min).sqrt()
    };
    let near = all.iter().filter_map(|s| Some((far(s), s.layer, s.whole?)));
    near.filter(|(d, _, _)| *d <= f64::from(NEAR))
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, layer, item)| (layer, item))
}

/// Clicks and drags on the outlines, while nothing is drawn.
pub(super) fn take(ui: &Ui, area: &Response, h: &mut Handles<'_>) -> bool {
    let m = ui.input(|i| i.modifiers);
    let dragged = area.drag_started_by(PointerButton::Primary);
    let q = if dragged {
        ui.input(|i| i.pointer.press_origin())
    } else if area.clicked() {
        area.interact_pointer_pos()
    } else if area.hovered() {
        area.hover_pos()
    } else {
        None
    };
    let Some(q) = q else { return false };
    let all = shown(h);
    let Some((layer, item)) = whole_near(&all, q) else {
        return false;
    };
    ui.ctx().set_cursor_icon(egui::CursorIcon::Move);
    let chosen = h.st.items.contains(&(layer, item));
    if area.clicked() {
        if m.shift || m.command {
            h.st.vertices.clear();
            if !h.st.items.remove(&(layer, item)) {
                h.st.items.insert((layer, item));
            }
        } else {
            select(h.st, layer, item);
        }
        return true;
    }
    if !dragged {
        return false;
    }
    if !chosen {
        select(h.st, layer, item);
    }
    let Some(l) = h.comp.layers.get(&layer) else {
        return true;
    };
    let items = drawing::tops(l, &h.st.items_of(layer, l));
    let parts = items.into_iter().filter(|i| drawing::is_free(l, *i));
    let parts: Vec<Part> = parts.filter_map(|i| part(h, layer, l, i)).collect();
    h.drawing.grab = Some(Grab::Move(Move {
        press: q,
        parts,
        gesture: Gesture::fresh(),
    }));
    true
}

/// Select a mask or a shape of a layer that is selected already.
fn select(st: &mut TimelineState, layer: Id, item: Item) {
    st.clear_parts();
    st.items.insert((layer, item));
}

/// A whole mask or shape to move.
fn part(h: &Handles<'_>, layer: Id, l: &Layer, item: Item) -> Option<Part> {
    let back = inverse(&h.space(layer, l, item)?)?;
    let what = match h.path(layer, item) {
        Some((_, path)) => What::Path(item, path, None),
        None => {
            let prop = l.props.get(&item.prop(props::POSITION))?;
            let v = mish_anim::value_at(prop, layer_time(l, h.t)).components();
            What::Place(item, [*v.first()?, *v.get(1)?])
        }
    };
    Some(Part { layer, back, what })
}

pub(super) fn drag(h: &mut Handles<'_>, g: &Move, q: Pos2, straight: bool) {
    let mut d = (q - g.press) / h.scale;
    if straight {
        if d.x.abs() > d.y.abs() {
            d.y = 0.0;
        } else {
            d.x = 0.0;
        }
    }
    let by = [f64::from(d.x), f64::from(d.y)];
    let mut commands = Vec::new();
    for part in &g.parts {
        let Some(l) = h.comp.layers.get(&part.layer) else {
            continue;
        };
        let by = along(&part.back, by);
        let (path, v) = match &part.what {
            What::Path(item, path, which) => {
                let mut path = path.clone();
                edit::shift(&mut path, which.as_ref(), by);
                (item.prop(props::PATH), Value::Path(path))
            }
            What::Place(item, at) => {
                let v = Value::Vec2([at[0] + by[0], at[1] + by[1]]);
                (item.prop(props::POSITION), v)
            }
        };
        if let Some(prop) = l.props.get(&path) {
            let tau = layer_time(l, h.t);
            let at = h.at(part.layer);
            commands.push(crate::properties::set_command(at, &path, prop, tau, v));
        }
    }
    if !commands.is_empty() {
        let label = "cmd-path".into();
        let all = Command::Batch { label, commands };
        h.edits.push((all, Some(g.gesture)));
    }
}

pub(super) fn pull(h: &mut Handles<'_>, g: &mut Tangent, q: Pos2) {
    // A path that was only just asked for comes with the next frame.
    let Some((_, mut path)) = h.path(g.layer, g.item) else {
        return;
    };
    let l = h.comp.layers.get(&g.layer);
    let space = l.and_then(|l| h.space(g.layer, l, g.item));
    let (Some(space), Some(v)) = (space, path.vertices.get(g.index).copied()) else {
        return;
    };
    let at = on_screen(h.to_screen() * space * point(v));
    if (q - at).length() < g.from {
        return;
    }
    g.from = 0.0;
    let Some(back) = inverse(&space) else { return };
    let to = back * h.under(q);
    let to = [to.x - v[0], to.y - v[1]];
    if g.both {
        edit::make_corner(&mut path, g.index);
    }
    edit::set_tangent(&mut path, g.index, g.out, to, g.smooth);
    h.set_path(g.layer, g.item, path, g.gesture);
}

/// The lines of a path for the painter.
pub(super) fn lines(path: &BezPath) -> Vec<Vec<Pos2>> {
    let mut out: Vec<Vec<Pos2>> = Vec::new();
    path.iter().flatten_into(&mut out);
    out
}

trait FlattenInto {
    fn flatten_into(self, out: &mut Vec<Vec<Pos2>>);
}

impl<I: Iterator<Item = PathEl>> FlattenInto for I {
    fn flatten_into(self, out: &mut Vec<Vec<Pos2>>) {
        mish_vector::kurbo::flatten(self, 0.2, |el| match el {
            PathEl::MoveTo(p) => out.push(vec![on_screen(p)]),
            PathEl::LineTo(p) => {
                if let Some(l) = out.last_mut() {
                    l.push(on_screen(p));
                }
            }
            PathEl::ClosePath => {
                if let Some(l) = out.last_mut() {
                    l.extend(l.first().copied());
                }
            }
            _ => {}
        });
    }
}

/// A line that is seen on any picture.
pub(super) fn line(painter: &egui::Painter, points: Vec<Pos2>, color: Color32) {
    let under = Color32::from_black_alpha(110);
    painter.add(egui::Shape::line(points.clone(), Stroke::new(3.0, under)));
    painter.add(egui::Shape::line(points, Stroke::new(1.25, color)));
}

fn square(painter: &egui::Painter, at: Pos2, color: Color32, full: bool) {
    let r = Rect::from_center_size(at, Vec2::splat(7.0));
    let fill = if full { color } else { ON_IMAGE.base };
    painter.rect_filled(r, CornerRadius::ZERO, fill);
    let edge = Stroke::new(1.0, if full { ON_IMAGE.base } else { color });
    painter.rect_stroke(r, CornerRadius::ZERO, edge, egui::StrokeKind::Inside);
}

/// Outlines, vertices, and the tangents of the selected ones.
pub(super) fn show(ui: &mut Ui, h: &mut Handles<'_>) {
    let all = shown(h);
    // Vertices of what is gone, or of a path that has fewer now, are not selected any more.
    let there = |v: &(Id, Item, usize)| {
        let path = all.iter().find(|s| (s.layer, s.item) == (v.0, v.1));
        let path = path.and_then(|s| s.path.as_ref());
        path.is_some_and(|p| v.2 < p.vertices.len())
    };
    let gone = h.st.vertices.iter().any(|v| !there(v));
    // One that was just asked for is there with the next frame.
    if gone && h.edits.is_empty() {
        h.st.vertices.retain(there);
    }
    let painter = ui.painter().with_clip_rect(ui.clip_rect());
    for s in &all {
        for l in lines(&s.outline) {
            line(&painter, l, s.color);
        }
        if let Some(path) = &s.path {
            soft::line(&painter, h, (s.layer, s.item), path, s.space, s.color);
        }
    }
    for s in &all {
        if s.path.is_some() {
            vertices(ui, h, &painter, s);
        }
    }
}

fn vertices(ui: &mut Ui, h: &mut Handles<'_>, painter: &egui::Painter, s: &Shown) {
    let (Some(path), Some(l)) = (&s.path, h.comp.layers.get(&s.layer)) else {
        return;
    };
    let name = drawing::name(l, s.item).unwrap_or_default().to_owned();
    let to_screen = h.to_screen() * s.space;
    // The pen finds what it is over by itself.
    let selecting = h.drawing.tool == Tool::Select;
    let m = ui.input(|i| i.modifiers);
    let comp_id = h.comp_id;
    let uid =
        |what: &str, i: usize| egui::Id::unique(("viewer_path", what, comp_id, s.layer, s.item, i));
    for (i, v) in path.vertices.iter().enumerate() {
        let one = (s.layer, s.item, i);
        let on = h.st.vertices.contains(&one);
        let at = on_screen(to_screen * point(*v));
        if on {
            for out in [false, true] {
                let t = if out {
                    path.out_tangents[i]
                } else {
                    path.in_tangents[i]
                };
                if t == [0.0; 2] {
                    continue;
                }
                let end = on_screen(to_screen * point([v[0] + t[0], v[1] + t[1]]));
                painter.line_segment([at, end], Stroke::new(1.0, s.color));
                painter.circle_filled(end, 3.5, ON_IMAGE.base);
                painter.circle_filled(end, 2.5, s.color);
                let r = Rect::from_center_size(end, Vec2::splat(2.0 * NEAR));
                let sense = if selecting {
                    Sense::DRAG
                } else {
                    Sense::hover()
                };
                let what = if out { "out" } else { "in" };
                let resp = ui.interact(r, uid(what, i), sense);
                let key = if out {
                    "a11y-vertex-out"
                } else {
                    "a11y-vertex-in"
                };
                label(&resp, key, i, &name, None);
                if resp.drag_started() {
                    h.drawing.grab = Some(Grab::Tangent(Tangent {
                        layer: s.layer,
                        item: s.item,
                        index: i,
                        out,
                        smooth: edit::is_smooth(path, i) && !m.alt,
                        both: false,
                        from: 0.0,
                        gesture: Gesture::fresh(),
                    }));
                }
            }
        }
        if on {
            soft::handle(ui, h, painter, one, (path, s.space), (&name, s.color));
        }
        square(painter, at, s.color, on);
        let r = Rect::from_center_size(at, Vec2::splat(2.0 * NEAR));
        let sense = if selecting {
            Sense::CLICK | Sense::DRAG
        } else {
            Sense::hover()
        };
        let resp = ui.interact(r, uid("vertex", i), sense);
        label(&resp, "a11y-vertex", i, &name, Some(on));
        if !selecting {
            continue;
        }
        if resp.clicked() && m.alt {
            convert(h, s, path, i);
        } else if resp.clicked() {
            choose(h.st, one, m.shift || m.command);
        }
        if resp.secondary_clicked() && !on {
            choose(h.st, one, false);
        }
        resp.context_menu(|ui| menu(ui, h, s, path, i));
        if resp.drag_started_by(PointerButton::Primary)
            && let Some(press) = ui.input(|i| i.pointer.press_origin())
        {
            if m.alt {
                choose(h.st, one, false);
                h.drawing.grab = Some(new_tangents(s.layer, s.item, i, Gesture::fresh()));
            } else {
                if !on {
                    choose(h.st, one, m.shift || m.command);
                }
                h.drawing.grab = grab_vertices(h, press).map(Grab::Move);
            }
        }
    }
}

fn label(resp: &Response, key: &str, i: usize, name: &str, on: Option<bool>) {
    resp.widget_info(|| {
        let n = i as i64 + 1;
        let label = trf(key, &[("n", n.into()), ("name", name.into())]);
        match on {
            Some(on) => egui::WidgetInfo::selected(egui::Role::ListItem, true, on, label),
            None => egui::WidgetInfo::labeled(egui::Role::Button, true, label),
        }
    });
}

/// Pull tangents out of both sides of a vertex.
pub(super) fn new_tangents(layer: Id, item: Item, index: usize, gesture: Gesture) -> Grab {
    Grab::Tangent(Tangent {
        layer,
        item,
        index,
        out: true,
        smooth: true,
        both: true,
        from: 4.0,
        gesture,
    })
}

/// Select a vertex; its mask or shape is selected with it.
pub(super) fn choose(st: &mut TimelineState, one: (Id, Item, usize), more: bool) {
    let (layer, item, _) = one;
    st.keys.clear();
    st.props.clear();
    if more {
        if !st.vertices.remove(&one) {
            st.vertices.insert(one);
        }
    } else {
        st.vertices = [one].into();
    }
    // A group that it is in stays selected, or its other paths would go out of reach.
    let masks = matches!(item, Item::Mask(_));
    if masks && !st.items.contains(&(layer, item)) {
        if !more {
            st.items.clear();
        }
        st.items.insert((layer, item));
    }
}

/// The selected vertices, to be moved together.
pub(super) fn grab_vertices(h: &Handles<'_>, press: Pos2) -> Option<Move> {
    let paths: BTreeSet<(Id, Item)> = h.st.vertices.iter().map(|v| (v.0, v.1)).collect();
    let part = |(layer, item): (Id, Item)| {
        let l = h.comp.layers.get(&layer)?;
        let back = inverse(&h.space(layer, l, item)?)?;
        let (_, path) = h.path(layer, item)?;
        let own = h.st.vertices.iter().filter(|v| (v.0, v.1) == (layer, item));
        let which = Some(own.map(|v| v.2).collect());
        let what = What::Path(item, path, which);
        Some(Part { layer, back, what })
    };
    let parts: Vec<Part> = paths.into_iter().filter_map(part).collect();
    (!parts.is_empty()).then(|| Move {
        press,
        parts,
        gesture: Gesture::fresh(),
    })
}

/// A corner becomes smooth, a smooth vertex a corner.
pub(super) fn convert(h: &mut Handles<'_>, s: &Shown, path: &BezierPath, i: usize) {
    let mut path = path.clone();
    if edit::has_tangents(&path, i) {
        edit::make_corner(&mut path, i);
    } else {
        edit::make_smooth(&mut path, i);
    }
    h.set_path(s.layer, s.item, path, Gesture::fresh());
}

/// What can be done with the selected vertices of a path.
fn menu(ui: &mut Ui, h: &mut Handles<'_>, s: &Shown, path: &BezierPath, i: usize) {
    widgets::menu_frame(ui, 200.0);
    let own =
        h.st.vertices
            .iter()
            .filter(|v| (v.0, v.1) == (s.layer, s.item));
    let mut which: BTreeSet<usize> = own.map(|v| v.2).collect();
    which.insert(i);
    let mut change = None;
    if widgets::menu_item(ui, tr("part-corner"), None, true).clicked() {
        change = Some(edit::make_corner as fn(&mut BezierPath, usize));
    }
    if widgets::menu_item(ui, tr("part-smooth"), None, true).clicked() {
        change = Some(edit::make_smooth);
    }
    if let Some(f) = change {
        let mut path = path.clone();
        which.iter().for_each(|i| f(&mut path, *i));
        h.set_path(s.layer, s.item, path, Gesture::fresh());
        ui.close();
    }
    ui.separator();
    if widgets::menu_item(ui, tr("part-delete-vertices"), None, true).clicked() {
        let all = which.into_iter().map(|i| (s.layer, s.item, i)).collect();
        let commands = delete_vertices(h.comp_id, h.comp, h.t, &all);
        let label = "cmd-delete-vertices".into();
        h.edits.push((Command::Batch { label, commands }, None));
        h.st.vertices.clear();
        ui.close();
    }
}

/// Commands that take vertices out of their paths at the current time. A path without any
/// goes with its mask or shape.
pub fn delete_vertices(
    comp_id: Id,
    comp: &Comp,
    t: Time,
    vertices: &BTreeSet<(Id, Item, usize)>,
) -> Vec<Command> {
    let paths: BTreeSet<(Id, Item)> = vertices.iter().map(|v| (v.0, v.1)).collect();
    let mut out = Vec::new();
    for (layer, item) in paths {
        let at = LayerRef {
            comp: comp_id,
            layer,
        };
        let path = item.prop(props::PATH);
        let l = comp.layers.get(&layer).filter(|l| !l.switches.lock);
        let Some((l, prop)) = l.and_then(|l| Some((l, l.props.get(&path)?))) else {
            continue;
        };
        let Value::Path(now) = mish_anim::value_at(prop, layer_time(l, t)) else {
            continue;
        };
        let own = vertices.iter().filter(|v| (v.0, v.1) == (layer, item));
        let which: BTreeSet<usize> = own.map(|v| v.2).collect();
        if (0..now.vertices.len()).all(|i| which.contains(&i)) {
            out.extend(drawing::remove(at, l, &[item].into()));
        } else {
            let prop = edit::vertices_everywhere(prop, &now, |p| edit::remove(p, &which));
            out.push(Command::SetProperty { at, path, prop });
        }
    }
    out
}
