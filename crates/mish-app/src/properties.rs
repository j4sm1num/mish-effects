// SPDX-License-Identifier: GPL-3.0-only
//! Editing property values: the fields of one property, the command a new value makes,
//! and the Properties panel of the selected layer.
//!
//! A property without keys gets a new static value. An animated one gets a keyframe at
//! the current time: the existing key there is updated, or a new one added, as people
//! expect from animation tools.

use crate::fields::{self, Format};
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::theme::LEMON;
use crate::timeline::{Edit, transform_props};
use crate::widgets;
use egui::{Align2, FontId, Sense, Ui, Vec2, pos2};
use mish_anim::time::layer_time;
use mish_core::command::{Command, LayerRef};
use mish_core::history::Gesture;
use mish_core::project::Comp;
use mish_core::property::{Keyframe, Property};
use mish_core::value::Value;
use mish_core::{Id, Layer, Time};

/// How each component of a property is shown and dragged.
fn format_of(key: &str) -> Format {
    match key {
        "prop-scale" => Format::plain(0.5).suffix(" %"),
        "prop-rotation" => Format::plain(0.5).suffix("°"),
        "prop-opacity" => Format::plain(0.5).suffix(" %").range(0.0, 100.0),
        _ => Format::plain(1.0),
    }
}

/// The components a 2D layer edits: x and y of vectors, the value of scalars.
fn components(v: &Value) -> Vec<f64> {
    match v {
        Value::Scalar(a) => vec![*a],
        Value::Vec2(a) => a.to_vec(),
        Value::Vec3(a) => vec![a[0], a[1]],
        _ => Vec::new(),
    }
}

fn with_component(v: &Value, i: usize, x: f64) -> Value {
    let mut v = v.clone();
    match &mut v {
        Value::Scalar(a) => *a = x,
        Value::Vec2(a) => a[i.min(1)] = x,
        Value::Vec3(a) => a[i.min(2)] = x,
        _ => {}
    }
    v
}

/// The command that gives a property `value` at layer time `tau`.
pub fn set_command(
    at: LayerRef,
    path: &[String],
    prop: &Property,
    tau: Time,
    value: Value,
) -> Command {
    if !prop.is_animated() {
        return Command::SetValue {
            at,
            path: path.to_vec(),
            value,
        };
    }
    let key = match prop.key_at(tau) {
        Some(i) => Keyframe {
            value,
            ..prop.keys[i].clone()
        },
        None => Keyframe::linear(tau, value, prop.temporal_dims()),
    };
    Command::SetKey {
        at,
        path: path.to_vec(),
        key,
    }
}

/// Fields for one property in `width` points; the new value and the drag's gesture.
pub fn value_fields(
    ui: &mut Ui,
    id: egui::Id,
    key: &str,
    value: &Value,
    animated: bool,
    width: f32,
) -> Option<(Value, Option<Gesture>)> {
    let parts = components(value);
    if parts.is_empty() {
        return None;
    }
    let fmt = format_of(key);
    let gap = 4.0;
    let w = (width - gap * (parts.len() as f32 - 1.0)) / parts.len() as f32;
    let mut out = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = gap;
        for (i, x) in parts.iter().enumerate() {
            if let Some(c) = fields::number(ui, id.with(i), *x, fmt, w, animated) {
                let mut next = with_component(value, i, c.value);
                // Scale keeps its aspect: x and y move together.
                if key == "prop-scale"
                    && let Value::Vec3(a) = value
                {
                    let k = if *x != 0.0 { c.value / x } else { 1.0 };
                    let other = 1 - i;
                    let scaled = if *x != 0.0 { a[other] * k } else { c.value };
                    next = with_component(&next, other, scaled);
                }
                out = Some((next, c.gesture));
            }
        }
    });
    out
}

/// The Properties panel: the selected layer's transform, with stopwatches and fields.
pub fn panel(ui: &mut Ui, comp_id: Id, comp: &Comp, layer: Id, frame: i64, edits: &mut Vec<Edit>) {
    let p = widgets::palette(ui);
    let Some(l) = comp.layers.get(&layer) else {
        return;
    };
    let at = LayerRef {
        comp: comp_id,
        layer,
    };
    let tau = layer_time(l, comp.settings.frame_rate.frame_to_time(frame));
    // The layer's name, editable.
    let name_id = egui::Id::unique(("props-name", comp_id, layer));
    let mut name: String = ui
        .data(|d| d.get_temp(name_id))
        .unwrap_or_else(|| l.name.clone());
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
        match crate::panels::kind_lead(&l.kind) {
            widgets::Lead::Icon(icon) => icons::paint(ui, icon, r, p.text_dim),
            widgets::Lead::Swatch(c) => {
                ui.painter()
                    .rect_filled(r.shrink(2.0), egui::CornerRadius::same(2), c);
            }
        }
        let resp = ui.add(
            egui::TextEdit::singleline(&mut name)
                .font(FontId::proportional(14.0))
                .desired_width(ui.available_width()),
        );
        if resp.has_focus() {
            ui.data_mut(|d| d.insert_temp(name_id, name.clone()));
        }
        if resp.lost_focus() {
            ui.data_mut(|d| d.remove::<String>(name_id));
            let trimmed = name.trim();
            if !trimmed.is_empty() && trimmed != l.name {
                edits.push((
                    Command::RenameLayer {
                        at,
                        name: trimmed.to_owned(),
                    },
                    None,
                ));
            }
        }
    });
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new(tr("prop-transform").to_uppercase())
            .size(11.0)
            .color(p.text_faint),
    );
    ui.add_space(2.0);
    for (key, path) in transform_props(l) {
        let Some(prop) = l.props.get(&path) else {
            continue;
        };
        if let Some(e) = property_row(ui, (comp_id, layer), at, key, &path, prop, l, tau) {
            edits.push(e);
        }
    }
}

/// One property: stopwatch, name, fields. Also used by the timeline.
#[allow(clippy::too_many_arguments)]
pub fn property_row(
    ui: &mut Ui,
    owner: (Id, Id),
    at: LayerRef,
    key: &str,
    path: &[String],
    prop: &Property,
    _layer: &Layer,
    tau: Time,
) -> Option<Edit> {
    let p = widgets::palette(ui);
    let value = mish_anim::eval::value_at(prop, tau);
    let mut out = None;
    let (rect, _) = ui.allocate_exact_size(
        Vec2::new(ui.available_width(), widgets::ROW),
        Sense::hover(),
    );
    let cy = rect.center().y;
    let sw = egui::Rect::from_center_size(pos2(rect.left() + 10.0, cy), Vec2::splat(20.0));
    let resp = ui
        .interact(
            sw,
            egui::Id::unique(("props-sw", owner, path.join("/"))),
            Sense::click(),
        )
        .on_hover_text(tr("timeline-stopwatch"));
    icons::paint(
        ui,
        Icon::Stopwatch,
        sw.shrink(3.0),
        if prop.is_animated() {
            LEMON
        } else if resp.hovered() {
            p.text
        } else {
            p.text_faint
        },
    );
    if resp.clicked() {
        out = Some((stopwatch(at, path, prop, tau, value.clone()), None));
    }
    ui.painter().text(
        pos2(rect.left() + 26.0, cy),
        Align2::LEFT_CENTER,
        tr(key),
        FontId::proportional(12.0),
        p.text_dim,
    );
    let fields_w = (rect.width() * 0.55).min(180.0);
    let fr = egui::Rect::from_min_max(
        pos2(rect.right() - fields_w, rect.top() + 2.0),
        pos2(rect.right(), rect.bottom() - 2.0),
    );
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(fr));
    if let Some((v, gesture)) = value_fields(
        &mut child,
        egui::Id::unique(("props-val", owner, path.join("/"))),
        key,
        &value,
        prop.is_animated(),
        fields_w,
    ) {
        out = Some((set_command(at, path, prop, tau, v), gesture));
    }
    out
}

/// Start animating with a key at `tau`, or stop animating and keep the value there.
pub fn stopwatch(
    at: LayerRef,
    path: &[String],
    prop: &Property,
    tau: Time,
    value: Value,
) -> Command {
    if prop.is_animated() {
        let mut still = prop.clone();
        still.keys.clear();
        still.value = value;
        Command::SetProperty {
            at,
            path: path.to_vec(),
            prop: still,
        }
    } else {
        Command::SetKey {
            at,
            path: path.to_vec(),
            key: Keyframe::linear(tau, value, prop.temporal_dims()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::property::path;

    fn at() -> LayerRef {
        LayerRef {
            comp: Id(1),
            layer: Id(2),
        }
    }

    #[test]
    fn static_values_are_set_and_animated_ones_keyed() {
        let p = path(&["transform", "opacity"]);
        let still = Property::new(Value::Scalar(100.0));
        assert!(matches!(
            set_command(at(), &p, &still, Time(5), Value::Scalar(50.0)),
            Command::SetValue { .. }
        ));
        let mut anim = still.clone();
        let mut k = Keyframe::linear(Time(5), Value::Scalar(0.0), 1);
        k.in_interp = mish_core::property::Interp::Hold;
        anim.set_key(k);
        // A key already there keeps its interpolation and gets the new value.
        match set_command(at(), &p, &anim, Time(5), Value::Scalar(50.0)) {
            Command::SetKey { key, .. } => {
                assert_eq!(key.value, Value::Scalar(50.0));
                assert_eq!(key.in_interp, mish_core::property::Interp::Hold);
            }
            other => panic!("{other:?}"),
        }
        // Elsewhere a new key appears.
        match set_command(at(), &p, &anim, Time(9), Value::Scalar(20.0)) {
            Command::SetKey { key, .. } => assert_eq!(key.time, Time(9)),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn components_round_trip() {
        let v = Value::Vec3([1.0, 2.0, 3.0]);
        assert_eq!(components(&v), vec![1.0, 2.0]);
        assert_eq!(with_component(&v, 1, 9.0), Value::Vec3([1.0, 9.0, 3.0]));
        assert_eq!(components(&Value::Scalar(4.0)), vec![4.0]);
    }
}
