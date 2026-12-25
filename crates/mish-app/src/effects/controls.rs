// SPDX-License-Identifier: GPL-3.0-only
//! The Effect Controls panel: the effects of the selected layer one below the other, in the
//! order they are applied, each with its parameters. They are selected here as they are in
//! the timeline, so that the same keys and menus copy, move and delete them.

use super::{Target, What};
use crate::actions::{Action, Keymap};
use crate::i18n::{tr, trf};
use crate::icons::{self, Icon};
use crate::items::{self, Set};
use crate::panels::Request;
use crate::timeline::{self, Edit, TimelineState};
use crate::widgets::{self, ROW};
use egui::{CornerRadius, FontId, Rect, Sense, Stroke, Ui, Vec2, pos2};
use mish_anim::drawing::{self, Item};
use mish_anim::layer_time;
use mish_core::effect::Effect;
use mish_core::project::{Comp, Project};
use mish_core::{Command, Id, Layer, LayerRef, Time};
use std::collections::{BTreeSet, HashSet};

/// Everything the panel needs for one draw.
pub struct Ctx<'a> {
    pub project: &'a Project,
    pub comp_id: Id,
    pub comp: &'a Comp,
    pub layer: Id,
    pub t: Time,
    pub st: &'a mut TimelineState,
    /// Effects whose parameters are hidden.
    pub closed: &'a mut HashSet<(Id, Id)>,
    pub edits: &'a mut Vec<Edit>,
    pub requests: &'a mut Vec<Request>,
    pub keymap: &'a Keymap,
    pub can_paste: bool,
    /// There is somewhere to keep presets.
    pub can_keep: bool,
}

/// An effect of a layer that is being dragged to another place among them.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Moving(Id, Item);

pub fn show(ui: &mut Ui, cx: &mut Ctx<'_>) {
    let Some(l) = cx.comp.layers.get(&cx.layer) else {
        return;
    };
    let at = LayerRef {
        comp: cx.comp_id,
        layer: cx.layer,
    };
    let area = ui.available_rect_before_wrap();
    let free = !l.switches.lock;
    let picture = timeline::has_picture(cx.project, l);
    let ready = free;
    toolbar(ui, cx, l, ready);
    // Where each effect is on screen, with its parameters.
    let mut blocks: Vec<Rect> = Vec::new();
    if l.effects.is_empty() {
        let hint = tr(match (free, picture) {
            (true, true) => "effects-none-hint",
            (true, false) => "effects-no-picture",
            (false, _) => "effects-locked",
        });
        widgets::empty(ui, Icon::Effect, tr("effects-none"), hint);
    } else {
        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                for e in &l.effects {
                    let block = ui.scope(|ui| effect(ui, cx, at, l, e, free));
                    blocks.push(block.response.rect);
                }
                crate::focus::follow(ui);
            });
    }
    drops(ui, cx, at, l, area, &blocks, ready);
}

/// The layer, a button with all effects, and one that keeps these as a preset.
fn toolbar(ui: &mut Ui, cx: &mut Ctx<'_>, l: &Layer, ready: bool) {
    let p = widgets::palette(ui);
    let inner = egui::Margin::symmetric(8, 4);
    let picture = timeline::has_picture(cx.project, l);
    egui::Frame::new().inner_margin(inner).show(ui, |ui| {
        ui.horizontal(|ui| {
            let room = (ui.available_width() - 56.0).max(20.0);
            let (r, resp) = ui.allocate_exact_size(Vec2::new(room, 20.0), Sense::hover());
            if widgets::text_in(ui, r, &l.name, FontId::proportional(12.0), p.text_dim) {
                resp.on_hover_text(&l.name);
            }
            ui.add_enabled_ui(cx.can_keep && !l.effects.is_empty(), |ui| {
                let tip = tr(Action::SavePreset.label_key());
                if widgets::icon_button_small(ui, Icon::Preset, tip).clicked() {
                    cx.requests.push(Request::Run(Action::SavePreset));
                }
            });
            ui.add_enabled_ui(ready, |ui| {
                let add = widgets::icon_button_small(ui, Icon::Plus, tr("effects-add"));
                egui::Popup::menu(&add).show(|ui| {
                    if let Some(n) = super::menu(ui, picture) {
                        let to = Target {
                            layer: cx.layer,
                            index: None,
                        };
                        let what = What::Effect(n.of.id);
                        cx.requests.push(Request::Effect(what, Some(to)));
                    }
                });
            });
        });
    });
}

/// An effect with its parameters.
fn effect(ui: &mut Ui, cx: &mut Ctx<'_>, at: LayerRef, l: &Layer, e: &Effect, free: bool) {
    let one = (cx.layer, e.id);
    let open = !cx.closed.contains(&one);
    head(ui, cx, at, l, e, open, free);
    let Some(known) = super::find(&e.kind).filter(|_| open) else {
        return;
    };
    let tau = layer_time(l, cx.t);
    let encoded = cx.project.settings.working_space.is_none();
    let inner = egui::Margin {
        left: 14,
        right: 8,
        top: 2,
        bottom: 6,
    };
    egui::Frame::new().inner_margin(inner).show(ui, |ui| {
        ui.add_enabled_ui(free, |ui| {
            for n in &known.params {
                let path = Effect::prop(e.id, n.param.id);
                let Some(prop) = l.props.get(&path) else {
                    continue;
                };
                let owner = ("effects", cx.comp_id, cx.layer);
                let edit = crate::properties::property_row(
                    ui, owner, at, n.key, &path, prop, encoded, tau,
                );
                cx.edits.extend(edit);
            }
        });
    });
}

/// The line with the name: it opens and closes the effect, turns it on and off, and is what
/// is selected and dragged.
fn head(
    ui: &mut Ui,
    cx: &mut Ctx<'_>,
    at: LayerRef,
    l: &Layer,
    e: &Effect,
    open: bool,
    free: bool,
) {
    let p = widgets::palette(ui);
    let item = Item::Effect(e.id);
    let name = super::name(e);
    let selected = cx.st.items.contains(&(cx.layer, item));
    let size = Vec2::new(ui.available_width(), ROW + 2.0);
    let (r, _) = ui.allocate_exact_size(size, Sense::hover());
    let uid = |what: &str| egui::Id::unique(("effect_head", what, cx.comp_id, cx.layer, e.id));
    let cy = r.center().y;
    let square = |x: f32| Rect::from_center_size(pos2(x, cy), Vec2::splat(20.0));
    let named = |what: &str| {
        let args = [("what", tr(what).to_owned().into()), ("name", name.into())];
        trf("a11y-layer-control", &args)
    };

    let known = super::find(&e.kind).is_some();
    let last = if known { 24.0 } else { 0.0 };
    let label = Rect::from_min_max(
        pos2(r.left() + 48.0, r.top()),
        pos2((r.right() - last - 4.0).max(r.left() + 60.0), r.bottom()),
    );
    let resp = ui.interact(label, uid("name"), Sense::click() | Sense::DRAG);
    let bg = if selected {
        p.selected
    } else if resp.hovered() {
        p.hover
    } else {
        p.raised
    };
    ui.painter().rect_filled(r, CornerRadius::ZERO, bg);

    let chevron = ui.interact(square(r.left() + 14.0), uid("chevron"), Sense::click());
    let icon = if open {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    let tint = if chevron.hovered() {
        p.text
    } else {
        p.text_dim
    };
    icons::paint(ui, icon, chevron.rect.shrink(4.0), tint);
    chevron.widget_info(|| {
        let label = trf("a11y-expand", &[("name", name.into())]);
        egui::WidgetInfo::selected(egui::Role::CheckBox, true, open, label)
    });
    if chevron.clicked() && !cx.closed.remove(&(cx.layer, e.id)) {
        cx.closed.insert((cx.layer, e.id));
    }

    let sense = if free { Sense::click() } else { Sense::hover() };
    let eye = ui.interact(square(r.left() + 34.0), uid("eye"), sense);
    let icon = if e.enabled { Icon::Eye } else { Icon::EyeOff };
    let tint = if free && eye.hovered() {
        p.text
    } else {
        p.text_dim
    };
    icons::paint(ui, icon, eye.rect.shrink(4.0), tint);
    eye.widget_info(|| {
        let label = named("effects-on");
        egui::WidgetInfo::selected(egui::Role::CheckBox, free, e.enabled, label)
    });
    if eye.on_hover_text(tr("effects-on")).clicked() {
        let set = items::set(at, l, &about(cx, l, item), Set::Visible(!e.enabled));
        cx.edits.extend(set.map(|c| (c, None)));
    }

    if known {
        let back = ui.interact(square(r.right() - 14.0), uid("reset"), sense);
        let tint = if free && back.hovered() {
            p.text
        } else {
            p.text_dim
        };
        icons::paint(ui, Icon::Reset, back.rect.shrink(4.0), tint);
        back.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, free, named("effects-reset"))
        });
        if back.on_hover_text(tr("effects-reset")).clicked() {
            let tau = layer_time(l, cx.t);
            let drawn = crate::expressions::drawn(ui.ctx(), at.comp, cx.comp);
            let c = drawn.as_ref().unwrap_or(cx.comp);
            let now = c.layers.get(&at.layer).unwrap_or(l);
            let rect = crate::handles::source_rect(cx.project, c, now, tau);
            let reset = super::reset(at, l, e.id, rect.unwrap_or_default());
            cx.edits.extend(reset.map(|c| (c, None)));
        }
    }

    let color = if e.enabled { p.text } else { p.text_faint };
    if widgets::text_in(ui, label, name, FontId::proportional(12.0), color) {
        resp.clone().on_hover_text(name);
    }
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Row, true, selected, name));
    if resp.clicked() {
        timeline::pick_item(cx.st, cx.layer, item, ui.input(|i| i.modifiers));
    }
    let taken = resp.drag_started_by(egui::PointerButton::Primary) && free;
    if (taken || resp.secondary_clicked()) && !selected {
        timeline::pick_item(cx.st, cx.layer, item, egui::Modifiers::NONE);
    }
    if taken {
        egui::DragAndDrop::set_payload(ui.ctx(), Moving(cx.layer, item));
    }
    if resp.secondary_clicked() {
        // The menu is about effects, not about keyframes.
        cx.st.keys.clear();
    }
    let resp = if known {
        resp
    } else {
        resp.on_hover_text(tr("effects-unknown"))
    };
    resp.context_menu(|ui| menu(ui, cx, free));
}

/// What a control of one effect is about: all that are selected, if it is one of them.
fn about(cx: &Ctx<'_>, l: &Layer, item: Item) -> BTreeSet<Item> {
    let chosen = cx.st.items_of(cx.layer, l);
    if chosen.contains(&item) {
        chosen
    } else {
        [item].into()
    }
}

fn menu(ui: &mut Ui, cx: &mut Ctx<'_>, free: bool) {
    widgets::menu_frame(ui, 260.0);
    let groups: [&[(Action, &str, bool)]; 3] = [
        &[
            (Action::RenameLayer, "part-rename", free),
            (Action::Duplicate, "action-duplicate", free),
            (Action::Cut, "action-cut", free),
            (Action::Copy, "action-copy", true),
            (Action::Paste, "action-paste", free && cx.can_paste),
            (Action::Delete, "action-delete", free),
        ],
        &[
            (Action::LayerUp, "part-up", free),
            (Action::LayerDown, "part-down", free),
            (Action::LayerTop, "part-top", free),
            (Action::LayerBottom, "part-bottom", free),
        ],
        &[(Action::SavePreset, "action-save-preset", cx.can_keep)],
    ];
    for (i, group) in groups.iter().enumerate() {
        if i > 0 {
            ui.separator();
        }
        for (a, key, ready) in *group {
            if widgets::menu_item(ui, tr(key), cx.keymap.first(*a), *ready).clicked() {
                cx.requests.push(Request::Run(*a));
                ui.close();
            }
        }
    }
}

/// Effects dragged here from the other panel, and those of the layer to another place.
fn drops(
    ui: &Ui,
    cx: &mut Ctx<'_>,
    at: LayerRef,
    l: &Layer,
    area: Rect,
    blocks: &[Rect],
    ready: bool,
) {
    let accent = widgets::palette(ui).accent;
    let painter = ui.painter().with_clip_rect(area);
    // The place among the effects that `y` is at, and its line.
    let place = |y: f32| {
        let index = blocks.iter().filter(|r| r.center().y < y).count();
        let line = match blocks.get(index) {
            Some(r) => Some(r.top()),
            None => blocks.last().map(|r| r.bottom()),
        };
        (index, line)
    };
    let mark = |line: Option<f32>| match line {
        Some(y) => {
            let y = y.clamp(area.top() + 1.0, area.bottom() - 1.0);
            painter.hline(area.x_range(), y, Stroke::new(2.0, accent));
        }
        None => {
            let kind = egui::StrokeKind::Inside;
            let r = area.shrink(2.0);
            painter.rect_stroke(r, CornerRadius::same(3), Stroke::new(2.0, accent), kind);
        }
    };
    if let Some((what, q, dropped)) = super::dragged_over(ui, area).filter(|_| ready) {
        let (index, line) = place(q.y);
        mark(line);
        if dropped {
            let to = Target {
                layer: cx.layer,
                index: Some(index),
            };
            cx.requests.push(Request::Effect(what, Some(to)));
        }
    }
    let Some(moving) = egui::DragAndDrop::payload::<Moving>(ui.ctx()) else {
        return;
    };
    let Some(q) = ui.input(|i| i.pointer.interact_pos()) else {
        return;
    };
    if moving.0 != cx.layer || !ui.rect_contains_pointer(area) {
        return;
    }
    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    let (index, line) = place(q.y);
    let moves = drawing::move_effects(at, l, &about(cx, l, moving.1), index);
    // Where they are already.
    if moves.is_empty() {
        return;
    }
    mark(line);
    if ui.input(|i| i.pointer.primary_released()) {
        let label = "cmd-effect".into();
        let commands = moves;
        cx.edits.push((Command::Batch { label, commands }, None));
    }
}
