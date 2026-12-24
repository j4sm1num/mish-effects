// SPDX-License-Identifier: GPL-3.0-only
//! The text tool. A click makes a line of text, or picks the text under the pointer to write
//! in; a drag makes a text in a box. The box of a selected text has handles while the tool is
//! in use: they change its size, and the lines break anew.

// TODO(j4sm1num): write in the viewer itself, with a cursor among the letters. For now the text
// is written in the Properties panel, which gets the keyboard after a click or a drag.

use super::*;
use crate::text_panel::{set_text, write_next};
use mish_anim::time::is_active;
use mish_core::{LayerKind, Time};

/// A drag that draws a box.
#[derive(Clone, Debug)]
pub(super) struct Draw {
    from: Point,
    layer: Option<Id>,
    gesture: Gesture,
}

/// A handle of a box being dragged.
#[derive(Clone, Debug)]
pub(super) struct Pull {
    id: Id,
    layer: Layer,
    /// The box when the drag began, as high as it was seen.
    from: [f64; 4],
    /// The sides that go with the pointer: -1 is the left or the top one.
    sides: [i8; 2],
    /// From the composition to the layer.
    back: Affine,
    gesture: Gesture,
}

/// Clockwise from the top left.
const HANDLES: [([i8; 2], &str); 8] = [
    ([-1, -1], "viewer-handle-tl"),
    ([0, -1], "viewer-handle-t"),
    ([1, -1], "viewer-handle-tr"),
    ([1, 0], "viewer-handle-r"),
    ([1, 1], "viewer-handle-br"),
    ([0, 1], "viewer-handle-b"),
    ([-1, 1], "viewer-handle-bl"),
    ([-1, 0], "viewer-handle-l"),
];

/// The box of a text in its layer, as high as its lines if it has no height of its own.
fn frame_of(l: &Layer, tau: Time) -> Option<[f64; 4]> {
    let LayerKind::Text { text } = &l.kind else {
        return None;
    };
    let style = mish_render::text_style(l, tau);
    style.frame?;
    mish_text::layout(text, &style).frame
}

/// The topmost text at a point of the composition: on its letters or in its box.
fn text_at(h: &Handles<'_>, q: Point) -> Option<Id> {
    let over = |id: Id, l: &Layer| {
        let LayerKind::Text { text } = &l.kind else {
            return false;
        };
        let tau = layer_time(l, h.t);
        let style = mish_render::text_style(l, tau);
        let area = frame_of(l, tau).or_else(|| mish_text::bounds(text, &style));
        let back = inverse(&affine(&h.world(id)));
        let (Some([x0, y0, x1, y1]), Some(back)) = (area, back) else {
            return false;
        };
        // A box has a width and a height, letters have their right and lower edge.
        let (x1, y1) = match style.frame {
            Some(_) => (x0 + x1, y0 + y1),
            None => (x1, y1),
        };
        let p = back * q;
        (x0..=x1).contains(&p.x) && (y0..=y1).contains(&p.y)
    };
    h.comp
        .layers_in_order()
        .filter(|(_, l)| l.switches.visible && !l.switches.lock && is_active(l, h.t))
        .find(|(id, l)| over(*id, l))
        .map(|(id, _)| id)
}

/// Add a text to the composition and select it. Its box is `frame` around its position.
fn make(h: &mut Handles<'_>, at: Point, frame: Option<[f64; 2]>, gesture: Gesture) -> Id {
    let s = &h.comp.settings;
    // A line is a title; in a box there is more to read.
    let part = if frame.is_some() { 20.0 } else { 8.0 };
    let size = (f64::from(s.height) / part).round().max(8.0);
    let text = tr("text-default");
    let mut l = Layer::text(
        text,
        text,
        mish_text::DEFAULT_FONT,
        size,
        Time::ZERO,
        s.duration,
    );
    let name = |group, n| mish_core::property::path(&[group, n]);
    if let Some(p) = l.props.get_mut(&name(props::TRANSFORM, props::POSITION)) {
        p.value = Value::Vec3([at.x, at.y, 0.0]);
    }
    if let Some(size) = frame {
        for (n, v) in frame_values(size) {
            l.props.insert(&name(props::TEXT, n), Property::new(v));
        }
    }
    let id = h.project.peek_id();
    let top = h.comp.order.iter().position(|l| h.st.selected.contains(l));
    let add = Command::AddLayer {
        comp: h.comp_id,
        id,
        index: top.unwrap_or(0),
        layer: Box::new(l),
    };
    h.edits.push((add, Some(gesture)));
    h.st.choose([id]);
    id
}

/// A box of this size with the layer's origin in its middle.
fn frame_values(size: [f64; 2]) -> [(&'static str, Value); 2] {
    [
        (props::BOX_SIZE, Value::Vec2(size)),
        (props::BOX_POSITION, Value::Vec2(size.map(|v| -v / 2.0))),
    ]
}

pub(super) fn input(ui: &Ui, area: &Response, h: &mut Handles<'_>) -> bool {
    if area.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Text);
    }
    if h.drawing.grab.is_none() && finished(ui, h).1 {
        h.drawing.take(Tool::Select);
        return true;
    }
    if area.clicked()
        && let Some(q) = area.interact_pointer_pos()
    {
        let q = h.under(q);
        let id = match text_at(h, q) {
            Some(id) => {
                h.st.choose([id]);
                id
            }
            None => make(h, q, None, Gesture::fresh()),
        };
        write_next(ui.ctx(), id);
    }
    if area.drag_started_by(PointerButton::Primary)
        && let Some(q) = ui.input(|i| i.pointer.press_origin())
    {
        h.drawing.grab = Some(Grab::Text(Draw {
            from: h.under(q),
            layer: None,
            gesture: Gesture::fresh(),
        }));
    }
    true
}

/// Go on with a box that is being drawn; when the button is up, its text can be written.
pub(super) fn draw(ui: &Ui, h: &mut Handles<'_>, d: &mut Draw, q: Pos2, m: egui::Modifiers) {
    let (center, size) = figure::span(d.from, h.under(q), m.shift, m.alt);
    let size = size.map(|v| v.max(1.0));
    let released = ui.input(|i| i.pointer.primary_released());
    let Some(id) = d.layer else {
        let at = Point::new(center[0], center[1]);
        let id = make(h, at, Some(size), d.gesture);
        d.layer = Some(id);
        if released {
            write_next(ui.ctx(), id);
        }
        return;
    };
    let at = h.at(id);
    let place = mish_core::property::path(&[props::TRANSFORM, props::POSITION]);
    let mut commands = vec![Command::SetValue {
        at,
        path: place,
        value: Value::Vec3([center[0], center[1], 0.0]),
    }];
    commands.extend(frame_values(size).map(|(n, value)| Command::SetValue {
        at,
        path: mish_core::property::path(&[props::TEXT, n]),
        value,
    }));
    // The layer is there from the next frame on.
    if h.comp.layers.contains_key(&id) {
        let label = "cmd-text-box".into();
        h.edits
            .push((Command::Batch { label, commands }, Some(d.gesture)));
    }
    if released {
        write_next(ui.ctx(), id);
    }
}

/// The boxes of the selected texts, with handles if the tool is in use.
pub(super) fn show(ui: &mut Ui, h: &mut Handles<'_>) {
    let chosen: Vec<Id> = h.st.selected.iter().copied().collect();
    let to = h.to_screen();
    for id in &chosen {
        let Some(l) = h.comp.layers.get(id) else {
            continue;
        };
        let Some(frame) = frame_of(l, layer_time(l, h.t)) else {
            continue;
        };
        let world = affine(&h.world(*id));
        let [x, y, w, height] = frame;
        let at = |[sx, sy]: [i8; 2]| {
            let part = |v: i8| (f64::from(v) + 1.0) / 2.0;
            on_screen(to * world * Point::new(x + w * part(sx), y + height * part(sy)))
        };
        let p = crate::theme::ON_IMAGE;
        let corners = [[-1, -1], [1, -1], [1, 1], [-1, 1]].map(at);
        let painter = ui.painter().with_clip_rect(h.img.expand(24.0));
        let line = Stroke::new(1.0, p.text_dim);
        painter.add(egui::Shape::closed_line(corners.to_vec(), line));
        let back = inverse(&world);
        let (Some(back), true) = (back, h.drawing.tool == Tool::Text && !l.switches.lock) else {
            continue;
        };
        for (i, (sides, place)) in HANDLES.into_iter().enumerate() {
            let square = Rect::from_center_size(at(sides), Vec2::splat(7.0));
            painter.rect_filled(square, CornerRadius::ZERO, p.base);
            painter.rect_stroke(
                square,
                CornerRadius::ZERO,
                Stroke::new(1.0, crate::theme::LEMON),
                egui::StrokeKind::Inside,
            );
            let cursor = match sides {
                [_, 0] => egui::CursorIcon::ResizeHorizontal,
                [0, _] => egui::CursorIcon::ResizeVertical,
                [a, b] if a == b => egui::CursorIcon::ResizeNwSe,
                _ => egui::CursorIcon::ResizeNeSw,
            };
            let area = Rect::from_center_size(square.center(), Vec2::splat(2.0 * NEAR));
            let handle = egui::Id::unique(("text_box", h.comp_id, *id, i));
            let resp = ui
                .interact(area, handle, Sense::DRAG)
                .on_hover_cursor(cursor);
            resp.widget_info(|| {
                let name = [("name", l.name.clone().into()), ("where", tr(place).into())];
                let name = crate::i18n::trf("a11y-resize-box", &name);
                egui::WidgetInfo::labeled(egui::Role::Button, true, name)
            });
            if resp.drag_started() {
                h.drawing.grab = Some(Grab::TextBox(Box::new(Pull {
                    id: *id,
                    layer: l.clone(),
                    from: frame,
                    sides,
                    back,
                    gesture: Gesture::fresh(),
                })));
            }
        }
    }
}

/// A box with some of its sides moved to a point. The others stay, and it does not turn over.
fn pulled([x, y, w, h]: [f64; 4], sides: [i8; 2], p: Point) -> [f64; 4] {
    let along = |from: f64, long: f64, side: i8, to: f64| match side {
        0 => (from, long),
        1 => (from, (to - from).max(1.0)),
        _ => {
            let end = from + long;
            let from = to.min(end - 1.0);
            (from, end - from)
        }
    };
    let ((x, w), (y, h)) = (along(x, w, sides[0], p.x), along(y, h, sides[1], p.y));
    [x, y, w, h]
}

pub(super) fn pull(h: &mut Handles<'_>, g: &Pull, q: Pos2) {
    let [x, y, w, height] = pulled(g.from, g.sides, g.back * h.under(q));
    let tau = layer_time(&g.layer, h.t);
    let own = mish_render::text_style(&g.layer, tau).frame;
    // A height that is left to the text stays so until the top or the bottom is moved.
    let height = match own {
        Some([_, _, _, kept]) if g.sides[1] == 0 => kept,
        _ => height,
    };
    let values = [
        (props::BOX_SIZE, [w, height]),
        (props::BOX_POSITION, [x, y]),
    ];
    let commands = values
        .into_iter()
        .map(|(n, v)| set_text(h.at(g.id), &g.layer, n, tau, Value::Vec2(v)))
        .collect();
    let label = "cmd-text-box".into();
    h.edits
        .push((Command::Batch { label, commands }, Some(g.gesture)));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_side_moves_and_the_others_stay() {
        let b = [10.0, 20.0, 100.0, 50.0];
        let to = Point::new(40.0, 30.0);
        assert_eq!(pulled(b, [-1, 0], to), [40.0, 20.0, 70.0, 50.0]);
        assert_eq!(pulled(b, [1, 0], to), [10.0, 20.0, 30.0, 50.0]);
        assert_eq!(pulled(b, [1, 1], to), [10.0, 20.0, 30.0, 10.0]);
        assert_eq!(pulled(b, [0, -1], to), [10.0, 30.0, 100.0, 40.0]);
        // Past the other side it stays a box.
        let far = Point::new(500.0, -90.0);
        assert_eq!(pulled(b, [-1, 1], far), [109.0, 20.0, 1.0, 1.0]);
    }
}
