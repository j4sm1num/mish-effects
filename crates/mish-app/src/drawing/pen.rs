// SPDX-License-Identifier: GPL-3.0-only
//! The pen: click for a corner, drag for a smooth vertex, click on the first one to close
//! the path. On a path that is there it adds vertices, and Alt turns corners smooth and
//! smooth vertices into corners.

use super::figure::{self, Target};
use super::paths::{self, Shown};
use super::*;
use crate::items::Maker;
use mish_core::drawing::ShapeKind;
use mish_vector::kurbo::CubicBez;

/// What the pen is over.
enum Over {
    Vertex(Shown, BezierPath, usize),
    /// A path, the segment and how far along.
    Path(Shown, usize, f64),
    Nothing,
}

fn over(h: &Handles<'_>, all: Vec<Shown>, q: Pos2) -> Over {
    let screen = h.to_screen();
    let at = Point::new(q.x.into(), q.y.into());
    let near = f64::from(NEAR);
    let mut best: Option<(f64, &Shown, usize)> = None;
    let mut on: Option<(f64, &Shown, usize, f64)> = None;
    for s in &all {
        let Some(path) = &s.path else { continue };
        let to_screen = screen * s.space;
        for (i, v) in path.vertices.iter().enumerate() {
            let d = (to_screen * point(*v)).distance(at);
            // The first one counts where the last one is at the same place: it closes.
            if d <= near && best.as_ref().is_none_or(|(b, _, _)| d < *b) {
                best = Some((d, s, i));
            }
        }
        if let Some((i, t, d)) = edit::nearest(path, to_screen, at)
            && d <= near
            && on.as_ref().is_none_or(|(b, _, _, _)| d < *b)
        {
            on = Some((d, s, i, t));
        }
    }
    if let Some((_, s, i)) = best {
        return Over::Vertex(s.clone(), s.path.clone().unwrap_or_default(), i);
    }
    match on {
        Some((_, s, i, t)) => Over::Path(s.clone(), i, t),
        None => Over::Nothing,
    }
}

/// The path that is being drawn, if it is still there and open.
fn current(h: &Handles<'_>) -> Option<(Id, Item, BezierPath)> {
    let (id, item) = h.drawing.pen?;
    let path = h.path(id, item)?.1;
    (!path.closed && figure::there(h, id, item)).then_some((id, item, path))
}

pub(super) fn input(ui: &Ui, area: &Response, h: &mut Handles<'_>) -> bool {
    // The end of a path or of the tool. A path that was only just begun is not there yet.
    let (enter, escape) = finished(ui, h);
    if enter || escape {
        if h.drawing.pen.take().is_some() {
            h.st.vertices.clear();
        } else if escape {
            h.drawing.take(Tool::Select);
        }
        return true;
    }
    figure::cursor(ui, area, figure::target(h));
    let Some(q) = pressed(ui, area) else {
        return true;
    };
    let alt = ui.input(|i| i.modifiers.alt);
    let gesture = Gesture::fresh();
    let now = current(h);
    match over(h, paths::shown(h), q) {
        Over::Vertex(s, path, i) => {
            let (id, item) = (s.layer, s.item);
            let last = path.vertices.len() - 1;
            let ours = now.as_ref().is_some_and(|n| (n.0, n.1) == (id, item));
            if ours && i == 0 && last > 0 {
                close(h, id, item, path, gesture);
            } else if alt {
                paths::choose(h.st, (id, item, i), false);
                paths::convert(h, &s, &path, i);
                h.drawing.grab = Some(paths::new_tangents(id, item, i, gesture));
            } else if now.is_none() && !path.closed && (i == 0 || i == last) {
                // Go on from this end.
                if i == 0 && last > 0 {
                    h.reshape(id, item, gesture, edit::reverse);
                }
                h.drawing.pen = Some((id, item));
                h.st.vertices = [(id, item, last)].into();
            } else {
                paths::choose(h.st, (id, item, i), false);
                h.drawing.grab = paths::grab_vertices(h, q).map(Grab::Move);
            }
        }
        Over::Path(s, i, t) if now.is_none() => {
            h.reshape(s.layer, s.item, gesture, |p| {
                edit::insert(p, i, t);
            });
            paths::choose(h.st, (s.layer, s.item, i + 1), false);
        }
        _ => match now {
            Some((id, item, path)) => go_on(h, id, item, path, q, gesture),
            None => begin(h, q, gesture),
        },
    }
    true
}

fn close(h: &mut Handles<'_>, id: Id, item: Item, mut path: BezierPath, gesture: Gesture) {
    path.closed = true;
    h.set_path(id, item, path, gesture);
    h.drawing.pen = None;
    h.st.vertices = [(id, item, 0)].into();
    // Pulled on, the first vertex gets a tangent towards the last one. The side it was begun
    // with stays.
    h.drawing.grab = Some(Grab::Tangent(paths::Tangent {
        layer: id,
        item,
        index: 0,
        out: false,
        smooth: false,
        both: false,
        from: 4.0,
        gesture,
    }));
}

/// Another vertex at the end.
fn go_on(h: &mut Handles<'_>, id: Id, item: Item, mut path: BezierPath, q: Pos2, gesture: Gesture) {
    let l = h.comp.layers.get(&id);
    let back = l.and_then(|l| inverse(&h.space(id, l, item)?));
    let Some(back) = back else { return };
    let at = back * h.under(q);
    let n = path.vertices.len();
    edit::append(&mut path, [at.x, at.y]);
    h.set_path(id, item, path, gesture);
    h.st.vertices = [(id, item, n)].into();
    h.drawing.grab = Some(paths::new_tangents(id, item, n, gesture));
}

/// The first vertex of a new path.
fn begin(h: &mut Handles<'_>, q: Pos2, gesture: Gesture) {
    let Some(target) = figure::target(h) else {
        return;
    };
    let back = figure::target_space(h, target).and_then(|m| inverse(&m));
    let Some(back) = back else { return };
    let at = back * h.under(q);
    let mut path = BezierPath::default();
    let next = h.project.peek_id();
    let style = h.drawing.style;
    let (command, layer, item, chosen) = match target {
        Target::Mask(id) => {
            let Some(l) = h.comp.layers.get(&id) else {
                return;
            };
            edit::append(&mut path, [at.x, at.y]);
            let (add, item) = Maker::new(next, Some(l), style).mask(h.at(id), l, path);
            (add, id, item, Some(item))
        }
        Target::Shapes(id, into) => {
            let Some(l) = h.comp.layers.get(&id) else {
                return;
            };
            edit::append(&mut path, [at.x, at.y]);
            let values = [(props::PATH, Value::Path(path))];
            let mut maker = Maker::new(next, Some(l), style);
            let (shape, own) = match into {
                Some(_) => maker.shape(ShapeKind::Path, &values),
                None => maker.figure(ShapeKind::Path, &values),
            };
            let Some(item) = crate::items::path_of(&shape) else {
                return;
            };
            let top = Item::Shape(shape.id);
            let add = Command::AddShape {
                at: h.at(id),
                parent: into,
                index: 0,
                shape,
                props: own,
            };
            (add, id, Item::Shape(item), Some(top))
        }
        Target::New => {
            // Around the middle of the frame, so that it turns and grows about that.
            let s = &h.comp.settings;
            let middle = [f64::from(s.width) / 2.0, f64::from(s.height) / 2.0];
            edit::append(&mut path, [at.x - middle[0], at.y - middle[1]]);
            let values = [(props::PATH, Value::Path(path))];
            let mut maker = Maker::new(Id(next.0 + 1), None, style);
            let figure = maker.figure(ShapeKind::Path, &values);
            let Some(item) = crate::items::path_of(&figure.0) else {
                return;
            };
            let add = figure::new_layer(h, next, figure, middle);
            (add, next, Item::Shape(item), None)
        }
    };
    h.edits.push((command, Some(gesture)));
    match chosen {
        Some(top) => {
            h.st.choose_items(layer, [top]);
            h.drawing.fresh = Some((layer, top));
        }
        None => h.st.choose([layer]),
    }
    h.st.vertices = [(layer, item, 0)].into();
    h.drawing.pen = Some((layer, item));
    h.drawing.grab = Some(paths::new_tangents(layer, item, 0, gesture));
}

/// Where the path would go with a click here.
pub(super) fn preview(ui: &Ui, area: &Response, h: &Handles<'_>) {
    let Some((id, item, path)) = current(h) else {
        return;
    };
    let l = h.comp.layers.get(&id);
    let space = l.and_then(|l| h.space(id, l, item));
    let (Some(space), Some(q)) = (space, area.hover_pos()) else {
        return;
    };
    if h.drawing.grab.is_some() || path.vertices.is_empty() {
        return;
    }
    let to_screen = h.to_screen() * space;
    let last = path.vertices.len() - 1;
    let (v, t) = (path.vertices[last], path.out_tangents[last]);
    let first = to_screen * point(path.vertices[0]);
    let mut to = Point::new(q.x.into(), q.y.into());
    let mut before = to;
    // Near the first vertex it closes there.
    if last > 0 && first.distance(to) <= f64::from(NEAR) {
        let t = path.in_tangents[0];
        to = first;
        before = to_screen * point([path.vertices[0][0] + t[0], path.vertices[0][1] + t[1]]);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        let ring = Stroke::new(1.5, crate::theme::LEMON);
        ui.painter().circle_stroke(on_screen(first), 8.0, ring);
    }
    use mish_vector::kurbo::ParamCurve;
    let a = to_screen * point(v);
    let b = to_screen * point([v[0] + t[0], v[1] + t[1]]);
    let curve = CubicBez::new(a, b, before, to);
    let points = (0..=24).map(|i| on_screen(curve.eval(f64::from(i) / 24.0)));
    let color = crate::theme::ON_IMAGE.text_dim;
    paths::line(ui.painter(), points.collect(), color);
}
