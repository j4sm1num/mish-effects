// SPDX-License-Identifier: GPL-3.0-only
//! Linking with the mouse: from the button of a property, or from the editor, to a property
//! or a layer anywhere in the window. The expression for it is written by the program.

use super::{Place, now};
use crate::widgets;
use egui::{Context, CornerRadius, FontId, Pos2, Rect, Stroke, Ui, vec2};
use mish_core::value::ValueKind;
use mish_core::{Command, Expression, LayerRef};
use mish_expr::refer;

/// What is being dragged.
#[derive(Clone, Debug, PartialEq)]
pub struct Whip {
    /// The property that will have the expression.
    pub from: Place,
    /// Its name goes into the text of the editor. Otherwise it is the whole expression.
    pub into_editor: bool,
    pub start: Pos2,
}

/// What is under the pointer, as it would be written.
#[derive(Clone, Debug)]
struct Target {
    text: String,
    rect: Rect,
}

fn key() -> egui::Id {
    egui::Id::unique("expressions-target")
}

pub fn start(ctx: &Context, whip: Whip) {
    egui::DragAndDrop::set_payload(ctx, whip);
}

/// `rect` is a layer, or its property `path`: what is dragged can be let go here. `fields`
/// are those of the numbers of the value, one beside the other.
pub fn target(
    ui: &Ui,
    rect: Rect,
    at: LayerRef,
    path: Option<&[String]>,
    fields: Option<(Rect, usize)>,
) {
    let Some(whip) = egui::DragAndDrop::payload::<Whip>(ui.ctx()) else {
        return;
    };
    let pointer = ui.input(|i| i.pointer.interact_pos());
    let Some((q, now)) = pointer
        .filter(|_| ui.rect_contains_pointer(rect))
        .zip(now(ui.ctx()))
    else {
        return;
    };
    let p = &now.project;
    let from = &whip.from;
    let mut rect = rect;
    let mut part = None;
    if let Some((r, n)) = fields.filter(|(r, n)| *n > 1 && r.contains(q)) {
        let width = r.width() / n as f32;
        let i = (((q.x - r.left()) / width) as usize).min(n - 1);
        part = Some(i);
        rect = Rect::from_min_size(r.min + vec2(width * i as f32, 0.0), vec2(width, r.height()));
    }
    let text = match path {
        Some(path) if whip.into_editor => {
            let name = refer::property(p, from.at, at, path);
            name.filter(|_| *from != Place::new(at, path))
                .map(|n| part.map_or(n.clone(), |i| format!("{n}[{i}]")))
        }
        Some(path) => refer::link(p, (from.at, &from.path), (at, path), part),
        None => {
            let named = from.of(p).is_some_and(|p| p.kind == ValueKind::Layer);
            (named || whip.into_editor)
                .then(|| refer::layer(p, from.at, at))
                .flatten()
        }
    };
    let Some(text) = text else {
        ui.ctx().set_cursor_icon(egui::CursorIcon::NotAllowed);
        return;
    };
    ui.ctx()
        .data_mut(|d| d.insert_temp(key(), Target { text, rect }));
}

/// After the panels: draws the line to the pointer. When it is let go over something, what
/// was dragged and what is to be written.
pub fn finish(ctx: &Context) -> Option<(Whip, String)> {
    let target = ctx.data_mut(|d| {
        let t = d.get_temp::<Target>(key());
        d.remove::<Target>(key());
        t
    });
    let whip = egui::DragAndDrop::payload::<Whip>(ctx)?;
    let q = ctx.input(|i| i.pointer.interact_pos())?;
    if ctx.input(|i| i.pointer.primary_released()) {
        egui::DragAndDrop::clear_payload(ctx);
        return target.map(|t| ((*whip).clone(), t.text));
    }
    draw(ctx, whip.start, q, target.as_ref());
    ctx.request_repaint();
    None
}

fn draw(ctx: &Context, start: Pos2, q: Pos2, target: Option<&Target>) {
    let p = widgets::palette_of(ctx);
    let layer = egui::LayerId::new(egui::Order::Tooltip, egui::Id::unique("whip"));
    let painter = ctx.layer_painter(layer);
    let line = Stroke::new(1.5, p.accent);
    painter.line_segment([start, q], line);
    painter.circle_filled(start, 3.0, p.accent);
    let Some(t) = target else {
        return;
    };
    let kind = egui::StrokeKind::Inside;
    painter.rect_stroke(t.rect, CornerRadius::same(3), line, kind);
    let text = t.text.replace('\n', " ");
    let galley = painter.layout_no_wrap(text, FontId::monospace(12.0), p.text);
    // It stays in the window.
    let screen = ctx.content_rect();
    let size = galley.size() + vec2(12.0, 6.0);
    let mut at = q + vec2(14.0, 18.0);
    at.x = at.x.min(screen.right() - size.x - 4.0).max(4.0);
    if at.y + size.y > screen.bottom() - 4.0 {
        at.y = q.y - size.y - 10.0;
    }
    let r = Rect::from_min_size(at, size);
    painter.rect_filled(r, CornerRadius::same(3), p.base);
    painter.rect_stroke(r, CornerRadius::same(3), Stroke::new(1.0, p.line), kind);
    painter.galley(at + vec2(6.0, 3.0), galley, p.text);
    ctx.set_cursor_icon(egui::CursorIcon::Alias);
}

/// The command that links the two.
pub fn command(from: &Place, text: String) -> Command {
    Command::SetExpression {
        at: from.at,
        path: from.path.clone(),
        expression: Some(Expression::new(text)),
    }
}
