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
use crate::text_panel::{self, Texts};
use crate::timeline::{Edit, groups};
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
pub fn format_of(key: &str) -> Format {
    match key {
        "prop-scale" => Format::plain(0.5).suffix(" %"),
        "prop-rotation" => Format::plain(0.5).suffix("°"),
        "prop-opacity" => Format::plain(0.5).suffix(" %").range(0.0, 100.0),
        "prop-audio-levels" => Format::plain(0.1).suffix(" dB").range(-96.0, 48.0),
        "prop-time-remap" => Format::plain(0.02).suffix(tr("unit-seconds")),
        "prop-font-size" => Format::plain(0.5).suffix(" px").range(1.0, 2000.0),
        "prop-leading" => Format::plain(0.5).range(0.1, 5000.0),
        "prop-tracking" => Format::plain(1.0).range(-1000.0, 5000.0),
        "prop-baseline-shift" => Format::plain(0.5).suffix(" px").range(-5000.0, 5000.0),
        "prop-char-width" | "prop-char-height" => {
            Format::plain(0.5).suffix(" %").range(1.0, 1000.0)
        }
        "prop-indent-left" | "prop-indent-right" | "prop-indent-first" | "prop-space-before"
        | "prop-space-after" => Format::plain(0.5).suffix(" px").range(-10_000.0, 10_000.0),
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
        let axes = if key == "prop-audio-levels" {
            [tr("audio-left"), tr("audio-right"), ""]
        } else {
            ["X", "Y", "Z"]
        };
        for (i, x) in parts.iter().enumerate() {
            let label = if parts.len() > 1 {
                format!("{} {}", tr(key), axes[i.min(2)])
            } else {
                tr(key).to_owned()
            };
            if let Some(c) = fields::number(ui, id.with(i), *x, fmt, w, animated, &label) {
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
/// `encoded` says how the project keeps colours, see [`to_picker`].
pub fn panel(
    ui: &mut Ui,
    comp_id: Id,
    comp: &Comp,
    layer: Id,
    frame: i64,
    encoded: bool,
    edits: &mut Vec<Edit>,
) {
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
        crate::focus::name(&resp, tr("prop-layer-name"));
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
    match &l.kind {
        mish_core::LayerKind::Text { text } => {
            text_section(ui, comp_id, layer, at, l, text, tau, encoded, edits)
        }
        mish_core::LayerKind::Solid {
            color,
            width,
            height,
        } => solid_section(
            ui, comp_id, layer, at, *color, *width, *height, encoded, edits,
        ),
        _ => {}
    }
    // The text has its own controls above.
    for g in groups(l).into_iter().filter(|g| g.name != "prop-text") {
        section(ui, g.name);
        for (key, path) in g.props {
            let Some(prop) = l.props.get(&path) else {
                continue;
            };
            if let Some(e) = property_row(
                ui,
                ("properties", comp_id, layer),
                at,
                key,
                &path,
                prop,
                l,
                tau,
            ) {
                edits.push(e);
            }
        }
    }
}

pub fn section(ui: &mut Ui, key: &str) {
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new(tr(key).to_uppercase())
            .size(11.0)
            .color(widgets::palette(ui).text_faint),
    );
    ui.add_space(2.0);
}

/// A gesture for a colour picker drag: kept while the pointer is down, so one drag across
/// the picker is one undo step.
pub fn picker_gesture(ui: &Ui, id: egui::Id) -> Gesture {
    let key = id.with("picker-gesture");
    let down = ui.input(|i| i.pointer.any_down());
    let kept: Option<Gesture> = ui.data(|d| d.get_temp(key));
    match (kept, down) {
        (Some(g), true) => g,
        _ => {
            let g = Gesture::fresh();
            if down {
                ui.data_mut(|d| d.insert_temp(key, g));
            } else {
                ui.data_mut(|d| d.remove::<Gesture>(key));
            }
            g
        }
    }
}

/// A stored colour as the linear one the picker works in, and back. Projects without
/// colour management keep display values (`encoded`), the others linear ones.
fn to_picker(c: [f64; 4], encoded: bool) -> [f32; 4] {
    let f = |v: f64| if encoded { mish_color::srgb_to_linear(v) } else { v } as f32;
    [f(c[0]), f(c[1]), f(c[2]), c[3] as f32]
}

fn from_picker(c: [f32; 4], encoded: bool) -> [f64; 4] {
    let c = c.map(f64::from);
    let f = |v: f64| {
        if encoded {
            mish_color::linear_to_srgb(v)
        } else {
            v
        }
    };
    [f(c[0]), f(c[1]), f(c[2]), c[3]]
}

/// A colour's button with its picker; the new colour while it changes.
pub fn colour_button(ui: &mut Ui, c: [f64; 4], encoded: bool) -> Option<[f64; 4]> {
    let mut rgba = to_picker(c, encoded);
    ui.color_edit_button_rgba_unmultiplied(&mut rgba)
        .changed()
        .then(|| from_picker(rgba, encoded))
}

/// A labelled row with content on the right.
pub fn row(ui: &mut Ui, key: &str, content: impl FnOnce(&mut Ui)) {
    let p = widgets::palette(ui);
    ui.horizontal(|ui| {
        ui.set_min_height(widgets::ROW);
        ui.allocate_ui_with_layout(
            Vec2::new(96.0, widgets::ROW),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_width(96.0);
                ui.add(
                    egui::Label::new(egui::RichText::new(tr(key)).size(12.0).color(p.text_dim))
                        .truncate(),
                );
            },
        );
        content(ui);
    });
}

#[allow(clippy::too_many_arguments)]
fn text_section(
    ui: &mut Ui,
    comp_id: Id,
    layer: Id,
    at: LayerRef,
    l: &Layer,
    text: &str,
    tau: Time,
    encoded: bool,
    edits: &mut Vec<Edit>,
) {
    section(ui, "prop-text");
    // The text itself; it changes when the field is left.
    let key = egui::Id::unique(("props-text", comp_id, layer));
    let mut draft: String = ui
        .data(|d| d.get_temp(key))
        .unwrap_or_else(|| text.to_owned());
    let r = ui.add(
        egui::TextEdit::multiline(&mut draft)
            .desired_rows(2)
            .desired_width(f32::INFINITY),
    );
    crate::focus::name(&r, tr("prop-text"));
    if r.has_focus() {
        ui.data_mut(|d| d.insert_temp(key, draft.clone()));
    }
    if r.lost_focus() {
        ui.data_mut(|d| d.remove::<String>(key));
        if draft != text {
            edits.push((
                Command::SetLayerKind {
                    at,
                    kind: mish_core::LayerKind::Text { text: draft },
                },
                None,
            ));
        }
    }
    let texts = Texts {
        comp_id,
        layers: vec![(layer, l, tau)],
        encoded,
    };
    text_panel::character(ui, "properties", &texts, edits);
    row(ui, "prop-justify", |ui| {
        text_panel::justify(ui, &texts, edits)
    });
}

#[allow(clippy::too_many_arguments)]
fn solid_section(
    ui: &mut Ui,
    comp_id: Id,
    layer: Id,
    at: LayerRef,
    color: [f64; 4],
    width: u32,
    height: u32,
    encoded: bool,
    edits: &mut Vec<Edit>,
) {
    section(ui, "prop-solid");
    row(ui, "prop-color", |ui| {
        let id = egui::Id::unique(("props-solid", comp_id, layer));
        if let Some(color) = colour_button(ui, color, encoded) {
            let g = picker_gesture(ui, id);
            edits.push((
                Command::SetLayerKind {
                    at,
                    kind: mish_core::LayerKind::Solid {
                        color,
                        width,
                        height,
                    },
                },
                Some(g),
            ));
        }
    });
}

/// One property: stopwatch, name, fields. The same property may be in two panels at once:
/// `owner` has the panel, the composition and the layer.
#[allow(clippy::too_many_arguments)]
pub fn property_row(
    ui: &mut Ui,
    owner: (&str, Id, Id),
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
    resp.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::CheckBox,
            true,
            prop.is_animated(),
            crate::i18n::trf("a11y-stopwatch", &[("name", tr(key).into())]),
        )
    });
    icons::paint(
        ui,
        Icon::Stopwatch,
        sw.shrink(3.0),
        if prop.is_animated() {
            p.accent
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
    fn the_picker_shows_the_colour_the_layer_has() {
        // The egui picker takes linear values and shows them encoded.
        let shown = |c: [f64; 4], encoded| {
            let [r, g, b, a] = to_picker(c, encoded);
            egui::Color32::from(egui::Rgba::from_rgba_unmultiplied(r, g, b, a)).to_array()
        };
        let c = [59.0 / 255.0, 156.0 / 255.0, 142.0 / 255.0, 1.0];
        assert_eq!(shown(c, true), [59, 156, 142, 255]);
        assert_eq!(shown([0.215_861, 0.0, 1.0, 1.0], false), [128, 0, 255, 255]);
        for encoded in [true, false] {
            let back = from_picker(to_picker(c, encoded), encoded);
            assert!(back.iter().zip(c).all(|(a, b)| (a - b).abs() < 1e-6));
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
