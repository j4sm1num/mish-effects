// SPDX-License-Identifier: GPL-3.0-only
//! Masks and shapes in the Properties panel: a line that opens each, and what is chosen for
//! it besides its properties.

use crate::i18n::{tr, trf};
use crate::icons::{self, Icon};
use crate::items::{self, Set};
use crate::timeline::{Edit, TimelineState, label_color};
use crate::widgets::{self, ROW};
use egui::{Align2, FontId, Rect, Sense, Ui, Vec2, pos2};
use mish_anim::drawing::{self, Item};
use mish_core::Layer;
use mish_core::command::LayerRef;

/// The line of a mask or a shape, and below it what can be chosen if it is open.
pub(super) fn head(
    ui: &mut Ui,
    st: &mut TimelineState,
    edits: &mut Vec<Edit>,
    (at, l): (LayerRef, &Layer),
    item: Item,
    inset: f32,
) {
    let Some(name) = drawing::name(l, item) else {
        return;
    };
    let p = widgets::palette(ui);
    let one = (at.layer, item);
    let open = st.open.contains(&one);
    let size = Vec2::new(ui.available_width(), ROW);
    let (r, resp) = ui.allocate_exact_size(size, Sense::click());
    resp.widget_info(|| {
        let label = trf("a11y-expand", &[("name", name.into())]);
        egui::WidgetInfo::selected(egui::Role::CheckBox, true, open, label)
    });
    let cy = r.center().y;
    let left = r.left() + inset;
    let icon = if open {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    let hot = if resp.hovered() { p.text } else { p.text_dim };
    let place = |x: f32| Rect::from_center_size(pos2(left + x, cy), Vec2::splat(12.0));
    icons::paint(ui, icon, place(8.0), hot);
    let label = match item {
        Item::Mask(id) => drawing::mask(l, id).and_then(|m| label_color(m.label)),
        Item::Shape(_) => None,
    };
    icons::paint(
        ui,
        items::icon(l, item),
        place(24.0),
        label.unwrap_or(p.text_dim),
    );
    let names = r.with_min_x(left + 34.0);
    ui.painter().with_clip_rect(names).text(
        pos2(left + 36.0, cy),
        Align2::LEFT_CENTER,
        name,
        FontId::proportional(12.0),
        p.text,
    );
    if resp.clicked() && !st.open.remove(&one) {
        st.open.insert(one);
    }
    if !open {
        return;
    }
    let about = [item].into();
    let mut set = |s: Set| edits.extend(items::set(at, l, &about, s).map(|c| (c, None)));
    let free = drawing::is_free(l, item);
    let line = |ui: &mut Ui, content: &mut dyn FnMut(&mut Ui)| {
        ui.horizontal(|ui| {
            ui.set_min_height(ROW);
            ui.spacing_mut().item_spacing.x = 0.0;
            ui.add_space(inset + 38.0);
            content(ui);
        });
    };
    for c in items::choices(l, item) {
        line(ui, &mut |ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::new(98.0, ROW), Sense::hover());
            ui.painter().with_clip_rect(r).text(
                r.left_center(),
                Align2::LEFT_CENTER,
                tr(c.name),
                FontId::proportional(12.0),
                p.text_dim,
            );
            ui.add_enabled_ui(free, |ui| {
                let list = egui::ComboBox::from_id_salt(("props-choice", at.layer, item, c.name));
                let shown = list
                    .selected_text(c.text())
                    .width(150.0)
                    .truncate()
                    .show_ui(ui, |ui| {
                        for (key, s) in &c.options {
                            if ui.selectable_label(c.now == *s, tr(key)).clicked() {
                                set(*s);
                            }
                        }
                    });
                crate::focus::name(&shown.response, tr(c.name));
            });
        });
    }
    let switch = |ui: &mut Ui, key: &str, on: bool, free: bool| {
        let mut on = on;
        let text = egui::RichText::new(tr(key)).size(12.0);
        ui.add_enabled(free, egui::Checkbox::new(&mut on, text))
            .clicked()
    };
    match item {
        Item::Mask(id) => {
            let Some(m) = drawing::mask(l, id) else {
                return;
            };
            line(ui, &mut |ui| {
                if switch(ui, "mask-inverted", m.inverted, free) {
                    set(Set::Inverted(!m.inverted));
                }
                ui.add_space(12.0);
                if switch(ui, "switch-lock", m.locked, true) {
                    set(Set::Locked(!m.locked));
                }
            });
        }
        Item::Shape(id) => {
            let shape = mish_core::drawing::find(&l.shapes, id);
            let on = shape.is_some_and(|s| s.visible);
            line(ui, &mut |ui| {
                if switch(ui, "shape-visible", on, true) {
                    set(Set::Visible(!on));
                }
            });
        }
    }
}
