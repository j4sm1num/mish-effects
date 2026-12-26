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
use crate::timeline::{Edit, TimelineState, What, groups};
use crate::widgets;
use egui::{Align2, FontId, Sense, Ui, Vec2, pos2};
use mish_anim::time::layer_time;
use mish_core::command::{Command, LayerRef};
use mish_core::history::Gesture;
use mish_core::project::Comp;
use mish_core::property::{Keyframe, Property};
use mish_core::value::Value;
use mish_core::{Id, Layer, Time};

mod items;
mod vertices;

/// How each component of a property is shown and dragged.
pub fn format_of(key: &str) -> Format {
    if let Some(p) = crate::effects::param(key) {
        return crate::effects::format(p.param);
    }
    match key {
        "prop-scale" => Format::plain(0.5).suffix(" %"),
        "prop-rotation" => Format::plain(0.5).suffix("°"),
        "prop-opacity" => Format::plain(0.5).suffix(" %").range(0.0, 100.0),
        "prop-audio-levels" => Format::plain(0.1).suffix(" dB").range(-96.0, 48.0),
        "prop-time-remap" => Format::plain(0.02).suffix(tr("unit-seconds")),
        // A point is a pixel of the composition, as in other programs for motion.
        "prop-font-size" => {
            let [least, most] = text_panel::SIZES;
            Format::plain(0.5).suffix(" pt").range(least, most)
        }
        "prop-leading" => Format::plain(0.5).range(0.1, 5000.0),
        "prop-tracking" => Format::plain(1.0).range(-1000.0, 5000.0),
        "prop-baseline-shift" => Format::plain(0.5).suffix(" px").range(-5000.0, 5000.0),
        "prop-char-width" | "prop-char-height" => {
            Format::plain(0.5).suffix(" %").range(1.0, 1000.0)
        }
        "prop-indent-left" | "prop-indent-right" | "prop-indent-first" | "prop-space-before"
        | "prop-space-after" => Format::plain(0.5).suffix(" px").range(-10_000.0, 10_000.0),
        "prop-feather" | "prop-size" | "prop-box-size" | "prop-roundness" | "prop-outer-radius"
        | "prop-inner-radius" | "prop-dash" | "prop-gap" => {
            Format::plain(0.5).suffix(" px").range(0.0, 100_000.0)
        }
        "prop-range-start" | "prop-range-end" | "prop-range-offset" => {
            Format::plain(0.5).suffix(" %").range(-1000.0, 1000.0)
        }
        "prop-range-from" | "prop-range-to" | "prop-range-shift" => {
            Format::plain(0.1).range(-100_000.0, 100_000.0)
        }
        "prop-range-amount"
        | "prop-wiggle-most"
        | "prop-wiggle-least"
        | "prop-range-ease-high"
        | "prop-range-ease-low" => Format::plain(0.5).suffix(" %").range(-100.0, 100.0),
        "prop-range-smoothness" => Format::plain(0.5).suffix(" %").range(0.0, 100.0),
        "prop-more-stroke" => Format::plain(0.1).suffix(" px").range(-10_000.0, 10_000.0),
        "prop-axis-weight" => Format::plain(1.0).range(0.0, 1000.0),
        "prop-axis-width" => Format::plain(0.2).range(0.0, 1000.0),
        "prop-axis-optical-size" => Format::plain(0.1).range(0.0, 1000.0),
        "prop-axis-slant" | "prop-axis-italic" => Format::plain(0.05).range(-90.0, 90.0),
        "prop-first-margin" | "prop-last-margin" => Format::plain(1.0)
            .suffix(" px")
            .range(-100_000.0, 100_000.0),
        "prop-stroke-width" => Format::plain(0.1).suffix(" px").range(0.0, 10_000.0),
        "prop-expansion" | "prop-dash-offset" | "prop-box-position" => {
            Format::plain(0.5).suffix(" px")
        }
        "prop-points" => Format::plain(0.05).range(3.0, 100.0),
        "prop-outer-roundness" | "prop-inner-roundness" => Format::plain(0.5).suffix(" %"),
        "prop-skew" => Format::plain(0.5).suffix("°").range(-85.0, 85.0),
        "prop-skew-axis" => Format::plain(0.5).suffix("°"),
        "prop-miter-limit" => Format::plain(0.05).range(1.0, 100.0),
        "prop-trim-start"
        | "prop-trim-end"
        | "prop-start-opacity"
        | "prop-end-opacity"
        | "prop-correlation"
        | "prop-taper-start"
        | "prop-taper-start-width"
        | "prop-taper-start-ease"
        | "prop-taper-end"
        | "prop-taper-end-width"
        | "prop-taper-end-ease"
        | "prop-wave-amount" => Format::plain(0.5).suffix(" %").range(0.0, 100.0),
        "prop-trim-offset" | "prop-angle" | "prop-time-phase" | "prop-space-phase"
        | "prop-wave-phase" => Format::plain(1.0).suffix("°"),
        "prop-copies" => Format::plain(0.05).range(0.0, 10_000.0),
        "prop-copy-offset" => Format::plain(0.02),
        "prop-radius" | "prop-wave-length" => {
            Format::plain(0.5).suffix(" px").range(0.0, 100_000.0)
        }
        "prop-amount" | "prop-wave-size" => Format::plain(0.5).suffix(" px"),
        "prop-ridges" | "prop-detail" => Format::plain(0.05).range(0.0, 1000.0),
        "prop-pucker" => Format::plain(0.5).suffix(" %"),
        "prop-wiggles" => Format::plain(0.02).range(0.0, 1000.0),
        "prop-seed" => Format::plain(0.1).range(0.0, 1_000_000.0),
        _ => Format::plain(1.0),
    }
}

/// The components a 2D layer edits: x and y of vectors, the value of scalars.
pub fn components(v: &Value) -> Vec<f64> {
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
                if key == "prop-scale" && parts.len() == 2 {
                    let k = if *x != 0.0 { c.value / x } else { 1.0 };
                    let other = 1 - i;
                    let scaled = if *x != 0.0 { parts[other] * k } else { c.value };
                    next = with_component(&next, other, scaled);
                }
                out = Some((next, c.gesture));
            }
        }
    });
    out
}

/// Whatever a property is edited with in `width` points: fields for numbers, a colour, a
/// gradient. The new value and the drag's gesture. The vertices of a path are moved in the
/// viewer; here it says how many there are.
pub fn value_editor(
    ui: &mut Ui,
    id: egui::Id,
    key: &str,
    value: &Value,
    animated: bool,
    width: f32,
    encoded: bool,
) -> Option<(Value, Option<Gesture>)> {
    level(ui, width, |ui| {
        editor(ui, id, key, value, animated, width, encoded)
    })
}

/// What a value is changed with, `width` points wide and level with the name of its property.
pub fn level<R>(ui: &mut Ui, width: f32, add: impl FnOnce(&mut Ui) -> R) -> R {
    let size = Vec2::new(width, fields::HEIGHT);
    let row = egui::Layout::left_to_right(egui::Align::Center);
    let shown = ui.allocate_ui_with_layout(size, row, |ui| {
        // Rows and lists of the theme are higher than a field. What is higher than its row
        // is not in the middle of it but hangs out below.
        let space = ui.spacing_mut();
        space.interact_size.y = fields::HEIGHT;
        space.button_padding.y = 0.0;
        add(ui)
    });
    shown.inner
}

fn editor(
    ui: &mut Ui,
    id: egui::Id,
    key: &str,
    value: &Value,
    animated: bool,
    width: f32,
    encoded: bool,
) -> Option<(Value, Option<Gesture>)> {
    if let Value::Path(_) | Value::Text(_) = value
        && let Some(p) = crate::effects::param(key)
    {
        return crate::effects::special(ui, id, p, value, width);
    }
    match value {
        Value::Color(c) => {
            let c = colour_button(ui, *c, encoded)?;
            Some((Value::Color(c), Some(picker_gesture(ui, id))))
        }
        Value::Gradient(g) => {
            let (g, gesture) = crate::gradient::button(ui, id, g, width, encoded)?;
            Some((Value::Gradient(g), Some(gesture)))
        }
        Value::Path(p) => {
            let n = p.vertices.len() as i64;
            let text = crate::i18n::trf("prop-path-vertices", &[("n", n.into())]);
            let size = Vec2::new(width, fields::HEIGHT);
            let (r, resp) = ui.allocate_exact_size(size, Sense::hover());
            ui.painter().text(
                r.left_center() + Vec2::new(4.0, 0.0),
                Align2::LEFT_CENTER,
                &text,
                FontId::proportional(12.0),
                widgets::palette(ui).text_dim,
            );
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &text));
            None
        }
        // It is written in the picture and in the panel; here is how it begins.
        Value::Text(t) => {
            let first = t.lines().next().unwrap_or_default();
            let size = Vec2::new(width, fields::HEIGHT);
            let (r, resp) = ui.allocate_exact_size(size, Sense::hover());
            let color = widgets::palette(ui).text_dim;
            let room = r.with_min_x(r.left() + 4.0);
            widgets::text_in(ui, room, first, FontId::proportional(12.0), color);
            resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, first));
            if !t.is_empty() {
                resp.on_hover_text(t);
            }
            None
        }
        Value::Enum(now) => {
            let p = crate::effects::param(key)?;
            let v = crate::effects::choice(ui, id, p, *now, width)?;
            Some((v, None))
        }
        _ => value_fields(ui, id, key, value, animated, width),
    }
}

/// The Properties panel: the selected layer's masks, shapes and transform, with stopwatches
/// and fields. `encoded` says how the project keeps colours, see [`crate::colour`], and `next`
/// is its first free id.
#[allow(clippy::too_many_arguments)]
pub fn panel(
    ui: &mut Ui,
    comp_id: Id,
    comp: &Comp,
    layer: Id,
    frame: i64,
    encoded: bool,
    next: Id,
    st: &mut TimelineState,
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
    if l.switches.lock {
        // Everything can be read, and says why it cannot be changed.
        widgets::label(ui, tr("effects-locked"), 12.0, p.text_dim);
        ui.disable();
    }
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
        mish_core::LayerKind::Text { text, letters } => {
            let written = (text.as_str(), letters);
            text_section(ui, comp_id, layer, at, l, written, tau, encoded, edits)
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
    vertices::show(ui, st, edits, at, l, tau);
    // The text has its own controls above, the effects a panel of their own.
    let elsewhere = ["prop-text", "prop-effects"];
    let mut here = groups(l);
    here.retain(|g| !elsewhere.contains(&g.name));
    // Animators come last: most texts have none, and what they have keeps its place.
    here.sort_by_key(|g| g.name == "prop-animators");
    for g in here {
        section(ui, g.name);
        if g.name == "prop-animators" {
            let text = egui::RichText::new(tr("animator-add")).size(12.0);
            let button = egui::Button::new(text);
            let r = ui.add_enabled(!l.switches.lock, button);
            let new = egui::Popup::menu(&r).show(|ui| crate::animators::menu(ui, l, None));
            let new = new.and_then(|shown| shown.inner);
            let made = new.and_then(|n| crate::animators::add(next, at, l, None, n, tau));
            if let Some((command, item)) = made {
                edits.push((command, None));
                st.choose_items(layer, [item]);
                // It is seen in the timeline as well, with what it has.
                st.expanded.insert(layer);
                st.open.insert((layer, item));
            }
        }
        let open = st.open.clone();
        for line in g.shown(|item| open.contains(&(layer, item))) {
            let inset = 12.0 * line.depth as f32;
            match &line.what {
                What::Item(item) => {
                    items::head(ui, st, edits, (at, l), *item, inset);
                }
                What::Prop((key, path)) => {
                    let Some(prop) = l.props.get(path) else {
                        continue;
                    };
                    let owner = ("properties", comp_id, layer);
                    let row =
                        |ui: &mut Ui| property_row(ui, owner, at, key, path, prop, encoded, tau);
                    edits.extend(
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 0.0;
                            ui.add_space(inset);
                            row(ui)
                        })
                        .inner,
                    );
                }
            }
        }
    }
}

/// The name of a section, and where it is.
pub fn section(ui: &mut Ui, key: &str) -> egui::Rect {
    ui.add_space(8.0);
    let r = ui.label(
        egui::RichText::new(tr(key).to_uppercase())
            .size(11.0)
            .color(widgets::palette(ui).text_faint),
    );
    ui.add_space(2.0);
    r.rect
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

pub use crate::colour::button as colour_button;

/// A labelled row with content on the right.
pub fn row<R>(ui: &mut Ui, key: &str, content: impl FnOnce(&mut Ui) -> R) -> R {
    let p = widgets::palette(ui);
    // In a narrow panel the content keeps its room, and the name ends with dots.
    let name = (ui.available_width() - 100.0).clamp(40.0, 96.0);
    ui.horizontal(|ui| {
        ui.set_min_height(widgets::ROW);
        ui.allocate_ui_with_layout(
            Vec2::new(name, widgets::ROW),
            egui::Layout::left_to_right(egui::Align::Center),
            |ui| {
                ui.set_min_width(name);
                widgets::label(ui, tr(key), 12.0, p.text_dim);
            },
        );
        content(ui)
    })
    .inner
}

#[allow(clippy::too_many_arguments)]
fn text_section(
    ui: &mut Ui,
    comp_id: Id,
    layer: Id,
    at: LayerRef,
    l: &Layer,
    (text, letters): (&str, &mish_core::letters::Letters),
    tau: Time,
    encoded: bool,
    edits: &mut Vec<Edit>,
) {
    let head = section(ui, "prop-text");
    let on = l.props.get(&mish_anim::text::source()).is_some();
    let name = tr("text-animate");
    // In the line of the name, so that nothing is moved down for it.
    let right = pos2(ui.max_rect().right() - 10.0, head.center().y);
    let place = egui::Rect::from_center_size(right, Vec2::splat(20.0));
    let mut own = ui.new_child(egui::UiBuilder::new().max_rect(place));
    if widgets::toggle_small(&mut own, Icon::Stopwatch, on, true, name).clicked() {
        let commands = mish_anim::text::toggle(at, l, tau);
        let label = "cmd-text-animate".into();
        edits.push((Command::Batch { label, commands }, None));
    }
    // The text itself. The picture changes with every letter; all that is written until the
    // field is left is one step to undo.
    let key = egui::Id::unique(("props-text", comp_id, layer));
    let mut draft = text.to_owned();
    let field = egui::TextEdit::multiline(&mut draft)
        .desired_rows(2)
        .desired_width(f32::INFINITY)
        .show(ui);
    let r = &field.response;
    crate::focus::name(r, tr("prop-text"));
    if r.changed() {
        draft.retain(|c| c != '\0');
        let gesture = ui.data_mut(|d| *d.get_temp_mut_or_insert_with(key, Gesture::fresh));
        if draft != text {
            let letters = letters.follow(text, &draft);
            let set = text_panel::written(at, l, tau, draft, letters);
            edits.push((set, Some(gesture)));
        }
    }
    if r.lost_focus() {
        ui.data_mut(|d| d.remove::<Gesture>(key));
    }
    let texts = Texts {
        comp_id,
        layers: vec![(layer, l, tau)],
        encoded,
        marked: None,
    }
    .marking(ui.ctx());
    text_panel::character(ui, "properties", &texts, edits);
    if texts.is_framed() {
        // There are more ways in a box than fit next to the name.
        ui.add_space(4.0);
        ui.horizontal(|ui| text_panel::justify(ui, &texts, edits));
    } else {
        row(ui, "prop-justify", |ui| {
            text_panel::justify(ui, &texts, edits)
        });
    }
    // Without a mask there is nothing to go along; the Paragraph panel says so.
    if !l.masks.is_empty() {
        text_panel::along_mask(ui, "properties", &texts, edits);
    }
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

/// Where the name of a property begins, behind its stopwatch.
const NAME: f32 = 26.0;
/// A panel with less room than this has the values under the names.
const NARROW: f32 = 250.0;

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
    encoded: bool,
    tau: Time,
) -> Option<Edit> {
    let p = widgets::palette(ui);
    let value = mish_anim::eval::value_at(prop, tau);
    let mut out = None;
    // In a narrow panel the value stands under the name. Beside it there would be no room for
    // more than the dots of the name.
    let width = ui.available_width();
    let below = width < NARROW;
    let height = if below { 2.0 } else { 1.0 } * widgets::ROW;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let [first, last] = [rect.top(), rect.bottom() - widgets::ROW]
        .map(|y| egui::Rect::from_x_y_ranges(rect.x_range(), y..=y + widgets::ROW));
    let cy = first.center().y;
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
    let fields_w = if below { width - NAME } else { width * 0.55 };
    let fields_w = fields_w.min(180.0);
    let row = crate::expressions::row::Row {
        at,
        path,
        key,
        prop,
    };
    let left = if below {
        rect.left() + NAME
    } else {
        rect.right() - fields_w
    };
    let expression = if below { rect.right() + 4.0 } else { left };
    let expression = pos2(expression - 14.0, cy);
    let uid = egui::Id::unique(("props-expression", owner, path.join("/")));
    row.button(ui, uid, expression);
    let fr = egui::Rect::from_min_max(
        pos2(left, last.top() + 2.0),
        pos2(left + fields_w, last.bottom() - 2.0),
    );
    let room = egui::Rect::from_min_max(
        pos2(rect.left() + NAME, first.top()),
        pos2(expression.x - 12.0, first.bottom()),
    );
    let id = egui::Id::unique(("props-name", owner, path.join("/")));
    widgets::name_in(ui, room, id, tr(key), 12.0, p.text_dim);
    let fields = Some((fr, components(&value).len()));
    crate::expressions::whip::target(ui, rect, at, Some(path), fields);
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(fr));
    let uid = egui::Id::unique(("props-val", owner, path.join("/")));
    if let Some((v, gesture)) = row.value(&mut child, uid, &value, fields_w, encoded) {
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
