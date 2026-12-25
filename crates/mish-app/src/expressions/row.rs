// SPDX-License-Identifier: GPL-3.0-only
//! What the row of a property shows of its expression, in whatever panel the row is.

use super::whip::{self, Whip};
use super::{Now, Place, Shown, now, open};
use crate::effects;
use crate::i18n::{tr, trf};
use crate::icons::{self, Icon};
use crate::widgets;
use egui::{Align2, CornerRadius, FontId, Rect, Sense, Ui, Vec2, pos2};
use mish_core::{Gesture, LayerRef, Property, Value};
use mish_effects::ParamKind;

/// A property as its row knows it.
#[derive(Clone, Copy)]
pub struct Row<'a> {
    pub at: LayerRef,
    pub path: &'a [String],
    /// Of its name in the translations.
    pub key: &'a str,
    pub prop: &'a Property,
}

impl Row<'_> {
    fn shown(&self, now: &Now) -> Option<Shown> {
        self.prop.live_expression()?;
        let all = &now.seen.as_ref()?.all;
        all.get(&Place::new(self.at, self.path)).cloned()
    }

    /// The button: a click opens the expression, and it is dragged to what the property is to
    /// follow.
    pub fn button(&self, ui: &Ui, id: egui::Id, center: egui::Pos2) {
        let Some(now) = now(ui.ctx()) else {
            return;
        };
        let p = widgets::palette(ui);
        let r = Rect::from_center_size(center, Vec2::splat(20.0));
        let resp = ui.interact(r, id, Sense::click_and_drag());
        let problem = self.shown(&now).and_then(|s| s.problem);
        let has = self.prop.expression.is_some();
        let own = now.open.as_ref();
        let opened = own.is_some_and(|o| o.at == self.at && o.path == self.path);
        if opened {
            ui.painter()
                .rect_filled(r.shrink(1.0), CornerRadius::same(3), p.pressed);
        }
        let tint = if problem.is_some() {
            p.error
        } else if self.prop.live_expression().is_some() {
            p.accent
        } else if has || resp.hovered() {
            p.text
        } else {
            p.text_faint
        };
        icons::paint(ui, Icon::Expression, r.shrink(3.0), tint);
        resp.widget_info(|| {
            let label = trf("a11y-expression", &[("name", tr(self.key).into())]);
            egui::WidgetInfo::selected(egui::Role::Button, true, has, label)
        });
        if resp.drag_started_by(egui::PointerButton::Primary) {
            let c = now.project.comp(self.at.comp);
            let l = c.and_then(|c| c.layers.get(&self.at.layer));
            if l.is_some_and(|l| !l.switches.lock) {
                let from = Place::new(self.at, self.path);
                let start = r.center();
                let into_editor = false;
                whip::start(
                    ui.ctx(),
                    Whip {
                        from,
                        into_editor,
                        start,
                    },
                );
            }
        }
        if resp.clicked() {
            open(ui.ctx(), Place::new(self.at, self.path));
        }
        if egui::DragAndDrop::has_any_payload(ui.ctx()) {
            return;
        }
        match problem {
            Some(wrong) => resp.on_hover_text(wrong.message),
            None => resp.on_hover_text(tr("expression-button")),
        };
    }

    /// The controls of the value in the place that `ui` has. With an expression they show
    /// what it gives, until they are used: then the value it works with.
    pub fn value(
        &self,
        ui: &mut Ui,
        id: egui::Id,
        value: &Value,
        width: f32,
        encoded: bool,
    ) -> Option<(Value, Option<Gesture>)> {
        let area = ui.max_rect();
        let out = self.editor(ui, id, value, width, encoded);
        let Some(now) = now(ui.ctx()) else {
            return out;
        };
        let Some(given) = self.shown(&now).and_then(|s| s.value) else {
            return out;
        };
        let inside = |id: Option<egui::Id>| {
            let r = id.and_then(|id| ui.ctx().read_response(id));
            r.is_some_and(|r| area.intersects(r.rect) && r.layer_id == ui.layer_id())
        };
        let linking = egui::DragAndDrop::has_any_payload(ui.ctx());
        let used = !linking
            && (ui.rect_contains_pointer(area)
                || inside(ui.memory(|m| m.focused()))
                || inside(ui.ctx().dragged_id()));
        if !used {
            self.given(ui, id, area, &given, width, encoded);
        }
        out
    }

    /// The value an expression gives, over the controls.
    fn given(&self, ui: &Ui, id: egui::Id, area: Rect, v: &Value, width: f32, encoded: bool) {
        let p = widgets::palette(ui);
        // As high as the controls are, so that nothing moves when they come back.
        let height = ui.min_rect().height().max(20.0);
        let area = Rect::from_min_size(area.min, Vec2::new(width, height));
        let resp = ui.interact(area, id.with("given"), Sense::hover());
        let field = |r: Rect| {
            ui.painter().rect_filled(r, CornerRadius::same(3), p.raised);
        };
        let said = |text: String| {
            let label = trf(
                "a11y-expression-value",
                &[("name", tr(self.key).into()), ("value", text.into())],
            );
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &label));
        };
        let write = |r: Rect, text: &str| {
            ui.painter().with_clip_rect(r).text(
                pos2(r.left() + 4.0, r.center().y),
                Align2::LEFT_CENTER,
                text,
                FontId::monospace(12.0),
                p.accent,
            );
        };
        let numbers = crate::properties::components(v);
        if !numbers.is_empty() {
            let fmt = crate::properties::format_of(self.key);
            let gap = 4.0;
            let n = numbers.len() as f32;
            let w = (width - gap * (n - 1.0)) / n;
            let texts: Vec<String> = numbers.iter().map(|x| fmt.text(*x)).collect();
            for (i, text) in texts.iter().enumerate() {
                let left = area.left() + (w + gap) * i as f32;
                let r = Rect::from_min_size(pos2(left, area.top()), Vec2::new(w, height));
                field(r);
                write(r, text);
            }
            said(texts.join(", "));
            return;
        }
        match v {
            Value::Color(c) => {
                let r = Rect::from_min_size(area.min, Vec2::new(36.0, 18.0));
                crate::colour::chip(ui, r, *c, encoded);
                let [r, g, b, _] = crate::colour::on_screen(*c, encoded).to_srgba_unmultiplied();
                said(format!("#{r:02X}{g:02X}{b:02X}"));
            }
            Value::Enum(i) => {
                let text = self.choices(ui).get(*i as usize).cloned();
                let text = text.unwrap_or_else(|| (i + 1).to_string());
                field(area);
                write(area, &text);
                said(text);
            }
            Value::Layer(l) => {
                let text = self.layer_name(ui, *l);
                field(area);
                write(area, &text);
                said(text);
            }
            // Paths and texts have no controls that show them.
            _ => {}
        }
    }

    fn layer<'a>(&self, now: &'a Now) -> Option<&'a mish_core::Layer> {
        now.project.comp(self.at.comp)?.layers.get(&self.at.layer)
    }

    /// What the choices of the property are called.
    fn choices(&self, ui: &Ui) -> Vec<String> {
        let Some(p) = effects::param(self.key) else {
            return Vec::new();
        };
        match p.param.kind {
            ParamKind::Switch { .. } => ["effects-off", "effects-is-on"]
                .map(|k| tr(k).to_owned())
                .to_vec(),
            ParamKind::Choice { names, .. } => {
                let now = now(ui.ctx());
                let l = now.as_ref().and_then(|n| self.layer(n));
                let mut path = self.path.to_vec();
                if let Some(last) = path.last_mut() {
                    *last = names.to_owned();
                }
                match l.and_then(|l| l.props.get(&path)).map(|p| &p.value) {
                    Some(Value::Text(t)) => t.lines().map(str::to_owned).collect(),
                    _ => Vec::new(),
                }
            }
            _ => p.items.iter().map(|k| tr(k).to_owned()).collect(),
        }
    }

    fn layer_name(&self, ui: &Ui, l: Option<mish_core::Id>) -> String {
        let now = now(ui.ctx());
        let c = now.as_ref().and_then(|n| n.project.comp(self.at.comp));
        let own = l.and_then(|l| Some(c?.layers.get(&l)?.name.clone()));
        own.unwrap_or_else(|| tr("effects-no-layer").to_owned())
    }

    fn editor(
        &self,
        ui: &mut Ui,
        id: egui::Id,
        value: &Value,
        width: f32,
        encoded: bool,
    ) -> Option<(Value, Option<Gesture>)> {
        let kind = effects::param(self.key).map(|p| p.param.kind);
        match (kind, value) {
            (Some(ParamKind::Choice { .. }), Value::Enum(now)) => {
                let all = self.choices(ui);
                let all = (0..).zip(all).collect();
                Some((Value::Enum(self.pick(ui, id, all, *now, width)?), None))
            }
            (Some(ParamKind::Layer), Value::Layer(own)) => {
                let seen = now(ui.ctx());
                let c = seen.as_ref().and_then(|n| n.project.comp(self.at.comp));
                let mut all = vec![(None, tr("effects-no-layer").to_owned())];
                let layers = c.into_iter().flat_map(|c| c.layers_in_order()).enumerate();
                all.extend(layers.map(|(i, (id, l))| (Some(id), format!("{}. {}", i + 1, l.name))));
                Some((Value::Layer(self.pick(ui, id, all, *own, width)?), None))
            }
            (Some(ParamKind::Names { .. }), Value::Text(now)) => self.names(ui, id, now, width),
            _ => {
                let animated = self.prop.is_animated();
                crate::properties::value_editor(ui, id, self.key, value, animated, width, encoded)
            }
        }
    }

    /// One of a list.
    fn pick<T: PartialEq + Copy>(
        &self,
        ui: &mut Ui,
        id: egui::Id,
        all: Vec<(T, String)>,
        now: T,
        width: f32,
    ) -> Option<T> {
        let text = all.iter().find(|a| a.0 == now).map_or("", |a| &a.1);
        let mut chosen = None;
        crate::properties::in_row(ui, width, |ui| {
            let text = widgets::chosen(ui, text, width - 8.0);
            let list = egui::ComboBox::from_id_salt(id)
                .selected_text(text)
                .width(width - 8.0)
                .truncate()
                .show_ui(ui, |ui| {
                    for (one, name) in &all {
                        if ui.selectable_label(*one == now, name).clicked() && *one != now {
                            chosen = Some(*one);
                        }
                    }
                });
            crate::focus::name(&list.response, tr(self.key));
        });
        chosen
    }

    /// The names of a menu, one in a line. All that is typed until it is closed is one step
    /// to undo.
    fn names(
        &self,
        ui: &mut Ui,
        id: egui::Id,
        now: &str,
        width: f32,
    ) -> Option<(Value, Option<Gesture>)> {
        let text = now.lines().collect::<Vec<_>>().join(", ");
        let button = egui::Button::new(egui::RichText::new(text).size(12.0)).truncate();
        let resp = crate::properties::in_row(ui, width, |ui| {
            ui.add_sized([width, crate::fields::HEIGHT], button)
        });
        crate::focus::name(&resp, tr(self.key));
        let key = id.with("names-gesture");
        let mut out = None;
        let mut draft = now.to_owned();
        let shown = egui::Popup::menu(&resp)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                ui.label(tr("effects-names-hint"));
                let field = egui::TextEdit::multiline(&mut draft)
                    .desired_rows(5)
                    .desired_width(200.0);
                let r = ui.add(field);
                crate::focus::name(&r, tr(self.key));
                if r.changed() {
                    let kept: Option<Gesture> = ui.data(|d| d.get_temp(key));
                    let gesture = kept.unwrap_or_else(Gesture::fresh);
                    ui.data_mut(|d| d.insert_temp(key, gesture));
                    out = Some((Value::Text(draft.clone()), Some(gesture)));
                }
            });
        if shown.is_none() {
            ui.data_mut(|d| d.remove::<Gesture>(key));
        }
        out
    }
}

/// Whether [`mark`] shows something on the row of this layer.
pub fn marked(ui: &Ui, at: LayerRef) -> bool {
    let now = now(ui.ctx());
    let seen = now.as_ref().and_then(|n| n.seen.as_ref());
    seen.is_some_and(|s| s.wrong(at).is_some())
}

/// On the row of a layer: something is wrong with an expression of it. A click opens it.
pub fn mark(ui: &Ui, id: egui::Id, center: egui::Pos2, at: LayerRef) {
    let Some(seen) = now(ui.ctx()).and_then(|n| n.seen.clone()) else {
        return;
    };
    let Some((place, problem, n)) = seen.wrong(at) else {
        return;
    };
    let r = Rect::from_center_size(center, Vec2::splat(18.0));
    let resp = ui.interact(r, id, Sense::click());
    icons::paint(ui, Icon::Warning, r.shrink(2.0), widgets::palette(ui).error);
    let label = trf("expression-problems", &[("n", (n as i64).into())]);
    resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &label));
    if resp.clicked() {
        open(ui.ctx(), place.clone());
    }
    resp.on_hover_text(format!("{label}\n{}", problem.message));
}
