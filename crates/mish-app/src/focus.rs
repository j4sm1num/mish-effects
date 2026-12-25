// SPDX-License-Identifier: GPL-3.0-only
//! Keyboard focus: where it is, seen by everyone, and kept in view.
//!
//! Tab goes through the controls that do something from the keyboard; things that are only
//! dragged are left out (`Sense::DRAG` instead of `Sense::drag()`), and have commands or
//! number fields instead. The outline is drawn here once for every control, so none can be
//! without it, and only while the keyboard is used: a click takes it away.

use egui::{Context, CornerRadius, Id, Key, Stroke, StrokeKind, Ui};

fn slot(name: &str) -> Id {
    Id::unique(("focus", name))
}

/// Before the frame is drawn: is it the keyboard or the pointer that is used? The arrows
/// move the focus only if they are not `taken` by the program: left and right, and all of
/// them with a modifier.
pub fn begin(ctx: &Context, taken: bool) {
    let focused = ctx.memory(|m| m.focused().is_some());
    let (keys, pointer) = ctx.input(|i| {
        let moved = i.key_pressed(Key::Tab)
            || focused && (i.key_pressed(Key::ArrowUp) || i.key_pressed(Key::ArrowDown));
        (moved, i.pointer.any_pressed())
    });
    if keys || pointer {
        set_visible(ctx, keys && !pointer);
    }
    if taken && !ctx.text_edit_focused() {
        let filter = egui::EventFilter {
            horizontal_arrows: true,
            vertical_arrows: ctx.input(|i| i.modifiers.any()),
            ..Default::default()
        };
        ctx.memory_mut(|m| {
            if let Some(id) = m.focused() {
                m.set_focus_lock_filter(id, filter);
            }
        });
    }
}

pub fn set_visible(ctx: &Context, on: bool) {
    ctx.data_mut(|d| d.insert_temp(slot("visible"), on));
}

/// The keyboard moves the focus, so it is shown.
pub fn visible(ctx: &Context) -> bool {
    ctx.data(|d| d.get_temp(slot("visible"))).unwrap_or(false)
}

/// A control other than a text field has the focus from the keyboard: Space is for it.
pub fn on_control(ctx: &Context) -> bool {
    visible(ctx) && ctx.memory(|m| m.focused().is_some()) && !ctx.text_edit_focused()
}

/// After the frame: the outline around the focused control. Text fields show a cursor.
pub fn outline(ctx: &Context) {
    let shown = on_control(ctx)
        .then(|| ctx.memory(|m| m.focused()))
        .flatten()
        .and_then(|id| ctx.read_response(id))
        .filter(|r| r.interact_rect.is_positive());
    ctx.data_mut(|d| {
        d.remove::<egui::Rect>(slot("outline"));
        if let Some(r) = &shown {
            d.insert_temp(slot("outline"), r.rect);
        }
    });
    if let Some(r) = shown {
        ctx.layer_painter(r.layer_id)
            .with_clip_rect(r.interact_rect.expand(2.0))
            .rect_stroke(
                r.rect,
                CornerRadius::same(4),
                Stroke::new(1.5, crate::widgets::palette_of(ctx).accent),
                StrokeKind::Middle,
            );
    }
}

/// The control the outline is around, for tests.
#[cfg(test)]
pub fn outlined(ctx: &Context) -> Option<egui::Rect> {
    ctx.data(|d| d.get_temp(slot("outline")))
}

/// At the end of what scrolls: bring a control that just got the focus into view.
pub fn follow(ui: &Ui) {
    let ctx = ui.ctx();
    let Some(id) = ctx.memory(|m| m.focused()) else {
        return;
    };
    let last: Option<Id> = ctx.data(|d| d.get_temp(slot("followed")));
    if last == Some(id) {
        return;
    }
    // egui takes the focus away from a control that is asked about in the frame of a click
    // elsewhere, also when that click has just given it the focus. There is the next frame.
    if ctx.input(|i| i.pointer.any_click()) {
        return;
    }
    let Some(r) = ctx.read_response(id) else {
        return;
    };
    if r.layer_id == ui.layer_id() && ui.min_rect().expand(1.0).contains_rect(r.rect) {
        ctx.data_mut(|d| d.insert_temp(slot("followed"), id));
        if !ui.clip_rect().contains_rect(r.rect) {
            ui.scroll_to_rect(r.rect.expand(8.0), None);
        }
    }
}

/// Names the dividers between the panels for screen readers and the keyboard. The dock makes
/// them without a name, and does not say which they are.
#[derive(Debug)]
pub struct Dividers;

impl egui::Plugin for Dividers {
    fn debug_name(&self) -> &'static str {
        "dividers"
    }

    fn output_hook(&mut self, _: &Context, output: &mut egui::FullOutput) {
        let Some(tree) = &mut output.platform_output.accesskit_update else {
            return;
        };
        for (_, node) in &mut tree.nodes {
            if node.role() == egui::accesskit::Role::Splitter && node.label().is_none() {
                node.set_label(crate::i18n::tr("panel-divider"));
            }
        }
    }
}

/// Name a text field for screen readers; it has no text of its own to go by.
pub fn name(r: &egui::Response, name: &str) {
    r.ctx
        .accesskit_node_builder(r.id, |n| n.set_label(name.to_owned()));
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable as _;

    #[test]
    fn a_click_can_give_the_focus_to_another_control() {
        let mut h = Harness::builder().build_ui_state(
            |ui, text: &mut String| {
                let field = ui.text_edit_singleline(text);
                name(&field, "field");
                if ui.button("write").clicked() {
                    field.request_focus();
                }
                follow(ui);
            },
            String::new(),
        );
        h.run_steps(2);
        h.get_by_label("write").click();
        h.run_steps(3);
        assert!(h.get_by_label("field").is_focused());
        h.event(egui::Event::Text("here".into()));
        h.run_steps(2);
        assert_eq!(h.state(), "here");
    }
}
