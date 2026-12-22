// SPDX-License-Identifier: GPL-3.0-only
//! The Character and Paragraph panels: how the selected text layers are set. A change goes
//! to all of them as one undo step; the fields show the topmost one. The Properties panel
//! uses the same controls for its layer.

use crate::fields::{self, Format};
use crate::i18n::tr;
use crate::icons::Icon;
use crate::properties::{colour_button, picker_gesture, set_command};
use crate::timeline::Edit;
use crate::widgets;
use egui::{Ui, Vec2};
use mish_anim::eval::value_at;
use mish_anim::time::layer_time;
use mish_core::command::{Command, LayerRef};
use mish_core::history::Gesture;
use mish_core::layer::{LayerKind, props, text_default};
use mish_core::project::Comp;
use mish_core::property::{Property, path};
use mish_core::value::Value;
use mish_core::{Id, Layer, Time};

/// The text layers being set.
pub struct Texts<'a> {
    pub comp_id: Id,
    /// Top first, with the current time in each layer. Never empty.
    pub layers: Vec<(Id, &'a Layer, Time)>,
    /// Colours are display values, see [`colour_button`].
    pub encoded: bool,
}

impl<'a> Texts<'a> {
    /// The unlocked text layers of `comp` that are `wanted`; None if there are none.
    pub fn of(
        comp_id: Id,
        comp: &'a Comp,
        t: Time,
        encoded: bool,
        wanted: impl Fn(Id) -> bool,
    ) -> Option<Texts<'a>> {
        let layers: Vec<_> = comp
            .layers_in_order()
            .filter(|(id, l)| {
                wanted(*id) && !l.switches.lock && matches!(l.kind, LayerKind::Text { .. })
            })
            .map(|(id, l)| (id, l, layer_time(l, t)))
            .collect();
        (!layers.is_empty()).then_some(Texts {
            comp_id,
            layers,
            encoded,
        })
    }

    /// The topmost layer's value of a text property, and if it is animated.
    // TODO: when the selected layers differ, show that instead of the topmost value.
    fn value(&self, name: &str) -> Option<(Value, bool)> {
        let (_, l, tau) = self.layers.first()?;
        match l.props.get(&path(&[props::TEXT, name])) {
            Some(p) => Some((value_at(p, *tau), p.is_animated())),
            None if name == props::FONT => {
                Some((Value::Text(mish_text::DEFAULT_FONT.into()), false))
            }
            None => Some((text_default(name)?, false)),
        }
    }

    fn number(&self, name: &str) -> Option<(f64, bool)> {
        match self.value(name)? {
            (Value::Scalar(v), animated) => Some((v, animated)),
            _ => None,
        }
    }

    /// Give every layer `value`; one that does not store the property yet gets it.
    fn set(&self, name: &str, value: Value, gesture: Option<Gesture>, edits: &mut Vec<Edit>) {
        let path = path(&[props::TEXT, name]);
        let mut commands: Vec<Command> = self
            .layers
            .iter()
            .map(|(id, l, tau)| {
                let at = LayerRef {
                    comp: self.comp_id,
                    layer: *id,
                };
                match l.props.get(&path) {
                    Some(prop) => set_command(at, &path, prop, *tau, value.clone()),
                    None => Command::InsertProperty {
                        at,
                        path: path.clone(),
                        prop: Property::new(value.clone()),
                    },
                }
            })
            .collect();
        let command = if commands.len() == 1 {
            commands.remove(0)
        } else {
            Command::Batch {
                label: "cmd-text-style".into(),
                commands,
            }
        };
        edits.push((command, gesture));
    }
}

/// A control under its name, `width` points wide.
fn captioned(ui: &mut Ui, key: &str, width: f32, content: impl FnOnce(&mut Ui)) {
    ui.allocate_ui_with_layout(
        Vec2::new(width, 36.0),
        egui::Layout::top_down(egui::Align::Min),
        |ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing.y = 0.0;
            let dim = widgets::palette(ui).text_dim;
            ui.add(egui::Label::new(egui::RichText::new(tr(key)).size(11.0).color(dim)).truncate());
            content(ui);
        },
    );
}

const GAP: f32 = 8.0;

/// Number fields, three in a row.
fn numbers(
    ui: &mut Ui,
    salt: &str,
    texts: &Texts<'_>,
    set: &[(&str, &str, Format)],
    edits: &mut Vec<Edit>,
) {
    let width = ((ui.available_width() - 2.0 * GAP) / 3.0).clamp(48.0, 110.0);
    for line in set.chunks(3) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for (key, name, fmt) in line {
                let Some((v, animated)) = texts.number(name) else {
                    continue;
                };
                let id = egui::Id::unique((salt, texts.comp_id, texts.layers[0].0, *name));
                captioned(ui, key, width, |ui| {
                    if *name == props::LEADING {
                        leading(ui, id, texts, v, animated, *fmt, width, edits);
                    } else if let Some(c) =
                        fields::number(ui, id, v, *fmt, width, animated, tr(key))
                    {
                        texts.set(name, Value::Scalar(c.value), c.gesture, edits);
                    }
                });
            }
        });
    }
}

/// The leading: a number, or following the size.
#[allow(clippy::too_many_arguments)]
fn leading(
    ui: &mut Ui,
    id: egui::Id,
    texts: &Texts<'_>,
    value: f64,
    animated: bool,
    fmt: Format,
    width: f32,
    edits: &mut Vec<Edit>,
) {
    let auto = value <= 0.0;
    let size = texts.number(props::FONT_SIZE).map_or(0.0, |(v, _)| v);
    let shown = if auto {
        mish_text::auto_leading(size)
    } else {
        value
    };
    let row = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(Vec2::new(width, 20.0), row, |ui| {
        // As tall as the fields next to it, and within the column.
        let space = ui.spacing_mut();
        space.item_spacing.x = 4.0;
        space.interact_size.y = 20.0;
        space.button_padding = Vec2::new(3.0, 0.0);
        let button = 34.0;
        if let Some(c) = fields::number(
            ui,
            id,
            shown,
            fmt,
            width - button - 4.0,
            animated,
            tr("prop-leading"),
        ) {
            texts.set(props::LEADING, Value::Scalar(c.value), c.gesture, edits);
        }
        let name = egui::RichText::new(tr("prop-leading-auto")).size(11.0);
        let b = egui::Button::selectable(auto, name).min_size(Vec2::new(button, 20.0));
        if ui.add(b).clicked() {
            let next = if auto { shown.max(fmt.min) } else { 0.0 };
            texts.set(props::LEADING, Value::Scalar(next), None, edits);
        }
    });
}

/// Font, colour and the measures of the characters.
pub fn character(ui: &mut Ui, salt: &str, texts: &Texts<'_>, edits: &mut Vec<Edit>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        if let Some((Value::Text(font), _)) = texts.value(props::FONT) {
            egui::ComboBox::from_id_salt((salt, "font"))
                .selected_text(font.as_str())
                .width((ui.available_width() - 56.0).clamp(80.0, 220.0))
                .show_ui(ui, |ui| {
                    for (name, _) in mish_text::FONTS {
                        if ui.selectable_label(font == *name, *name).clicked() {
                            texts.set(props::FONT, Value::Text((*name).to_owned()), None, edits);
                        }
                    }
                });
        }
        if let Some((Value::Color(c), _)) = texts.value(props::FILL_COLOR)
            && let Some(c) = colour_button(ui, c, texts.encoded)
        {
            let g = picker_gesture(ui, egui::Id::unique((salt, "fill")));
            texts.set(props::FILL_COLOR, Value::Color(c), Some(g), edits);
        }
    });
    ui.add_space(4.0);
    let percent = Format::plain(0.5).suffix(" %").range(1.0, 1000.0);
    let set = [
        (
            "prop-font-size",
            props::FONT_SIZE,
            Format::plain(0.5).suffix(" px").range(1.0, 2000.0),
        ),
        (
            "prop-leading",
            props::LEADING,
            Format::plain(0.5).range(0.1, 5000.0),
        ),
        (
            "prop-tracking",
            props::TRACKING,
            Format::plain(1.0).range(-1000.0, 5000.0),
        ),
        (
            "prop-baseline-shift",
            props::BASELINE_SHIFT,
            Format::plain(0.5).suffix(" px").range(-5000.0, 5000.0),
        ),
        ("prop-char-width", props::CHAR_WIDTH, percent),
        ("prop-char-height", props::CHAR_HEIGHT, percent),
    ];
    numbers(ui, salt, texts, &set, edits);
}

/// Left, centre or right.
pub fn justify(ui: &mut Ui, texts: &Texts<'_>, edits: &mut Vec<Edit>) {
    let Some((Value::Enum(now), _)) = texts.value(props::JUSTIFY) else {
        return;
    };
    ui.spacing_mut().item_spacing.x = 2.0;
    for (i, icon, key) in [
        (0, Icon::AlignLeft, "justify-left"),
        (1, Icon::AlignCenter, "justify-center"),
        (2, Icon::AlignRight, "justify-right"),
    ] {
        if widgets::toggle(ui, icon, now == i, tr(key)).clicked() && now != i {
            texts.set(props::JUSTIFY, Value::Enum(i), None, edits);
        }
    }
}

fn paragraph(ui: &mut Ui, salt: &str, texts: &Texts<'_>, edits: &mut Vec<Edit>) {
    ui.horizontal(|ui| justify(ui, texts, edits));
    ui.add_space(4.0);
    let px = Format::plain(0.5).suffix(" px").range(-10_000.0, 10_000.0);
    let set = [
        ("prop-indent-left", props::INDENT_LEFT, px),
        ("prop-indent-right", props::INDENT_RIGHT, px),
        ("prop-indent-first", props::INDENT_FIRST, px),
        ("prop-space-before", props::SPACE_BEFORE, px),
        ("prop-space-after", props::SPACE_AFTER, px),
    ];
    numbers(ui, salt, texts, &set, edits);
}

/// The Paragraph panel if `paragraphs`, the Character panel otherwise.
pub fn show(ui: &mut Ui, paragraphs: bool, texts: &Texts<'_>, edits: &mut Vec<Edit>) {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::new().inner_margin(8).show(ui, |ui| {
                if paragraphs {
                    paragraph(ui, "paragraph", texts, edits);
                } else {
                    character(ui, "character", texts, edits);
                }
            });
            crate::focus::follow(ui);
        });
}
