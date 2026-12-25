// SPDX-License-Identifier: GPL-3.0-only
//! The Character and Paragraph panels: how the selected text layers are set. A change goes
//! to all of them as one undo step; the fields show the topmost one. Letters that are marked in
//! the viewer are changed instead, as far as letters can differ. The Properties panel uses the
//! same controls for its layer.

use crate::fields::{self, Format};
use crate::font_picker;
use crate::i18n::{tr, trf};
use crate::icons::Icon;
use crate::properties::{colour_button, format_of, picker_gesture, set_command};
use crate::timeline::Edit;
use crate::widgets;
use egui::{Ui, Vec2};
use mish_anim::eval::value_at;
use mish_anim::time::layer_time;
use mish_core::command::{Command, LayerRef};
use mish_core::drawing::Mask;
use mish_core::history::Gesture;
use mish_core::layer::{LayerKind, props, text_default};
use mish_core::letters;
use mish_core::project::Comp;
use mish_core::property::{Property, path};
use mish_core::value::Value;
use mish_core::{Id, Layer, Time};
use std::ops::Range;

/// The text layers being set.
pub struct Texts<'a> {
    pub comp_id: Id,
    /// Top first, with the current time in each layer. Never empty.
    pub layers: Vec<(Id, &'a Layer, Time)>,
    /// Colours are display values, see [`colour_button`].
    pub encoded: bool,
    /// The letters that are marked in one of them, by the bytes of its text.
    pub marked: Option<(Id, Range<usize>)>,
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
            marked: None,
        })
    }

    /// What is set is for the letters that are marked in the viewer, if there are any.
    pub fn marking(mut self, ctx: &egui::Context) -> Self {
        let marked: Option<(Id, Range<usize>)> = ctx.data(|d| d.get_temp(marked_slot()));
        self.marked = marked.filter(|(id, r)| {
            let mut own = self.layers.iter().filter(|(l, ..)| l == id);
            own.any(
                |(_, l, _)| matches!(&l.kind, LayerKind::Text { text, .. } if r.end <= text.len()),
            )
        });
        self
    }

    /// The marked letters of a layer, if the property is one that letters can have.
    fn marked_in(&self, id: Id, name: &str) -> Option<Range<usize>> {
        let (layer, range) = self.marked.as_ref()?;
        (*layer == id && letters::NAMES.contains(&name)).then(|| range.clone())
    }

    /// The value of a text property, and if it is animated: of the first letter that is marked,
    /// or else of the topmost layer.
    // TODO: when the selected layers or the marked letters differ, show that instead.
    fn value(&self, name: &str) -> Option<(Value, bool)> {
        let marked = self.layers.iter().find_map(|(id, l, tau)| {
            let range = self.marked_in(*id, name)?;
            Some((l, tau, range.start))
        });
        if let Some((l, _, at)) = marked
            && let LayerKind::Text { letters, .. } = &l.kind
            && let Some(v) = letters.at(at).and_then(|own| own.get(name))
        {
            return Some((v.clone(), false));
        }
        let first = self.layers.first().map(|(_, l, tau)| (l, tau));
        let (l, tau) = marked.map(|(l, tau, _)| (l, tau)).or(first)?;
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

    /// Give the marked letters `value`, or else every layer: one that does not store the property
    /// yet gets it, and no letter of it has another one any more.
    fn set(&self, name: &str, value: Value, gesture: Option<Gesture>, edits: &mut Vec<Edit>) {
        if let Some((id, _)) = &self.marked
            && let Some(range) = self.marked_in(*id, name)
        {
            self.change("cmd-text-style", gesture, edits, |at, l, _| {
                let some = (at.layer == *id).then(|| range.clone());
                let set = some.and_then(|r| set_letters(at, l, r, name, Some(&value)));
                set.into_iter().collect()
            });
            return;
        }
        self.change("cmd-text-style", gesture, edits, |at, l, tau| {
            let all = set_letters(at, l, 0..usize::MAX, name, None);
            let mut out = vec![set_text(at, l, name, tau, value.clone())];
            out.extend(all);
            out
        });
    }

    /// What `f` does to each layer, as one step.
    fn change(
        &self,
        label: &str,
        gesture: Option<Gesture>,
        edits: &mut Vec<Edit>,
        f: impl Fn(LayerRef, &Layer, Time) -> Vec<Command>,
    ) {
        let own = self.layers.iter().flat_map(|(id, l, tau)| {
            let at = LayerRef {
                comp: self.comp_id,
                layer: *id,
            };
            f(at, l, *tau)
        });
        let mut commands: Vec<Command> = own.collect();
        let command = match commands.len() {
            0 => return,
            1 => commands.remove(0),
            _ => Command::Batch {
                label: label.into(),
                commands,
            },
        };
        edits.push((command, gesture));
    }

    /// The topmost text is in a box.
    pub fn is_framed(&self) -> bool {
        let first = self.layers.first();
        first.is_some_and(|(_, l, tau)| mish_render::text_style(l, *tau).frame.is_some())
    }

    /// The topmost text with everything in its place.
    fn laid(&self) -> Option<mish_text::Laid> {
        let (_, l, tau) = self.layers.first()?;
        let LayerKind::Text { text, .. } = &l.kind else {
            return None;
        };
        let style = mish_render::text_style(l, *tau);
        Some(mish_text::layout(text, &style))
    }
}

/// The command that gives letters of a text a value of their own, or takes it away. None if
/// that changes nothing.
fn set_letters(
    at: LayerRef,
    l: &Layer,
    range: Range<usize>,
    name: &str,
    value: Option<&Value>,
) -> Option<Command> {
    let LayerKind::Text { text, letters } = &l.kind else {
        return None;
    };
    let mut new = letters.clone();
    new.set(range.start..range.end.min(text.len()), name, value);
    (new != *letters).then(|| Command::SetLayerKind {
        at,
        kind: LayerKind::Text {
            text: text.clone(),
            letters: new,
        },
    })
}

/// The command that sets a property of a text at the time `tau` of its layer. One that the
/// layer does not store yet is added.
pub fn set_text(at: LayerRef, l: &Layer, name: &str, tau: Time, value: Value) -> Command {
    let path = path(&[props::TEXT, name]);
    match l.props.get(&path) {
        Some(prop) => set_command(at, &path, prop, tau, value),
        None => Command::InsertProperty {
            at,
            path,
            prop: Property::new(value),
        },
    }
}

fn marked_slot() -> egui::Id {
    egui::Id::unique("letters_marked")
}

/// Letters of a layer that are marked in the viewer: what is set in the panels is for them.
pub fn set_marked(ctx: &egui::Context, marked: Option<(Id, Range<usize>)>) {
    ctx.data_mut(|d| match marked {
        Some(m) => {
            d.insert_temp(marked_slot(), m);
        }
        None => {
            d.remove::<(Id, Range<usize>)>(marked_slot());
        }
    });
}

/// A property with everything in it moved.
fn moved(prop: &Property, by: [f64; 2]) -> Property {
    let each = |v: &mut Value| match v {
        Value::Vec2([x, y]) | Value::Vec3([x, y, _]) => {
            *x += by[0];
            *y += by[1];
        }
        Value::Path(p) => {
            for [x, y] in &mut p.vertices {
                *x += by[0];
                *y += by[1];
            }
        }
        _ => {}
    };
    let mut prop = prop.clone();
    each(&mut prop.value);
    prop.keys.iter_mut().for_each(|k| each(&mut k.value));
    prop
}

/// Put a text into a box that fits around it, or take it out of its box, line by line as it
/// was. The letters stay where they are: without a box the origin of a text is on its first
/// line, so the anchor point and the masks go with them.
fn framed(at: LayerRef, l: &Layer, tau: Time, on: bool) -> Vec<Command> {
    let LayerKind::Text { text, letters } = &l.kind else {
        return Vec::new();
    };
    let style = mish_render::text_style(l, tau);
    if style.frame.is_some() == on {
        return Vec::new();
    }
    if on {
        let [x, y, w, h] = mish_text::frame_around(text, &style);
        return vec![
            set_text(at, l, props::BOX_POSITION, tau, Value::Vec2([x, y])),
            set_text(at, l, props::BOX_SIZE, tau, Value::Vec2([w, h])),
        ];
    }
    let mish_text::Unframed {
        text,
        origin,
        lines,
    } = mish_text::unframed(text, &style);
    let letters = letters.joined(&lines);
    let mut out = vec![Command::SetLayerKind {
        at,
        kind: LayerKind::Text { text, letters },
    }];
    for name in [props::BOX_SIZE, props::BOX_POSITION] {
        let path = path(&[props::TEXT, name]);
        if l.props.get(&path).is_some() {
            out.push(Command::RemoveProperty { at, path });
        }
    }
    let justify = style.justify.alone();
    if justify != style.justify {
        let v = Value::Enum(justify.index());
        out.push(set_text(at, l, props::JUSTIFY, tau, v));
    }
    let mask = |m: &Mask| mish_anim::drawing::Item::Mask(m.id).prop(props::PATH);
    let places = std::iter::once(path(&[props::TRANSFORM, props::ANCHOR]));
    for path in places.chain(l.masks.iter().map(mask)) {
        if let Some(prop) = l.props.get(&path) {
            let prop = moved(prop, origin.map(|v| -v));
            out.push(Command::SetProperty { at, path, prop });
        }
    }
    out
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

/// Three columns, or as many as leave room for a number with a button beside it, and how wide
/// each is.
fn columns(room: f32) -> (usize, f32) {
    const LEAST: f32 = 78.0;
    let wide = |n: usize| (room - (n - 1) as f32 * GAP) / n as f32;
    let n = [3, 2].into_iter().find(|n| wide(*n) >= LEAST).unwrap_or(1);
    (n, wide(n).clamp(48.0, 110.0))
}

/// Number fields in rows.
fn numbers(
    ui: &mut Ui,
    salt: &str,
    texts: &Texts<'_>,
    set: &[(&str, &str)],
    edits: &mut Vec<Edit>,
) {
    let (n, width) = columns(ui.available_width());
    for line in set.chunks(n) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for (key, name) in line {
                let fmt = format_of(key);
                let Some((v, animated)) = texts.number(name) else {
                    continue;
                };
                let id = egui::Id::unique((salt, texts.comp_id, texts.layers[0].0, *name));
                captioned(ui, key, width, |ui| {
                    if *name == props::LEADING {
                        let size = texts.number(props::FONT_SIZE).map_or(0.0, |(v, _)| v);
                        let v = (v, mish_text::auto_leading(size));
                        let name = tr("prop-leading");
                        let c = number_or_auto(ui, id, v, animated, fmt, width, name);
                        if let Some((v, g)) = c {
                            texts.set(props::LEADING, Value::Scalar(v), g, edits);
                        }
                    } else if let Some(c) = fields::number(ui, id, v, fmt, width, animated, tr(key))
                    {
                        texts.set(name, Value::Scalar(c.value), c.gesture, edits);
                    }
                });
            }
        });
    }
}

/// A number that can also be left to the program, which 0 stands for; then `usual` is shown.
#[allow(clippy::too_many_arguments)]
fn number_or_auto(
    ui: &mut Ui,
    id: egui::Id,
    (value, usual): (f64, f64),
    animated: bool,
    fmt: Format,
    width: f32,
    name: &str,
) -> Option<(f64, Option<Gesture>)> {
    let auto = value <= 0.0;
    let shown = if auto { usual } else { value };
    let mut out = None;
    let row = egui::Layout::left_to_right(egui::Align::Center);
    ui.allocate_ui_with_layout(Vec2::new(width, 20.0), row, |ui| {
        // As tall as the fields next to it, and within the column.
        let space = ui.spacing_mut();
        space.item_spacing.x = 4.0;
        space.interact_size.y = 20.0;
        space.button_padding = Vec2::new(3.0, 0.0);
        let button = 34.0;
        if let Some(c) = fields::number(ui, id, shown, fmt, width - button - 4.0, animated, name) {
            out = Some((c.value, c.gesture));
        }
        let name = egui::RichText::new(tr("prop-leading-auto")).size(11.0);
        let b = egui::Button::selectable(auto, name).min_size(Vec2::new(button, 20.0));
        if ui.add(b).clicked() {
            out = Some((if auto { shown.max(fmt.min) } else { 0.0 }, None));
        }
    });
    out
}

/// Font, colour and the measures of the characters.
pub fn character(ui: &mut Ui, salt: &str, texts: &Texts<'_>, edits: &mut Vec<Edit>) {
    let font = match texts.value(props::FONT) {
        Some((Value::Text(font), _)) => font,
        _ => mish_text::DEFAULT_FONT.to_owned(),
    };
    let width = (ui.available_width() - 56.0).clamp(80.0, 220.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        if let Some((font, g)) = font_picker::family(ui, salt, &font, width) {
            texts.set(props::FONT, Value::Text(font), Some(g), edits);
        }
        if let Some((Value::Color(c), _)) = texts.value(props::FILL_COLOR)
            && let Some(c) = colour_button(ui, c, texts.encoded)
        {
            let g = picker_gesture(ui, egui::Id::unique((salt, "fill")));
            texts.set(props::FILL_COLOR, Value::Color(c), Some(g), edits);
        }
    });
    if let Some(font) = font_picker::style(ui, salt, &font, width) {
        texts.set(props::FONT, Value::Text(font), None, edits);
    }
    if !mish_text::is_available(&font) {
        let shown = mish_text::family_shown(&font);
        let names = [("font", font.into()), ("shown", shown.into())];
        warning(ui, trf("font-missing", &names));
    }
    ui.add_space(4.0);
    let set = [
        ("prop-font-size", props::FONT_SIZE),
        ("prop-leading", props::LEADING),
        ("prop-tracking", props::TRACKING),
        ("prop-baseline-shift", props::BASELINE_SHIFT),
        ("prop-char-width", props::CHAR_WIDTH),
        ("prop-char-height", props::CHAR_HEIGHT),
    ];
    numbers(ui, salt, texts, &set, edits);
    stroke(ui, salt, texts, edits);
}

const CORNERS: [&str; 3] = ["shape-join-miter", "shape-join-round", "shape-join-bevel"];

/// The line along the edges of the letters: its colour, width and corners, and whether it is
/// above the fill.
fn stroke(ui: &mut Ui, salt: &str, texts: &Texts<'_>, edits: &mut Vec<Edit>) {
    let choice = |name: &str| match texts.value(name) {
        Some((Value::Enum(i), _)) => i,
        _ => 0,
    };
    let id = |name: &str| egui::Id::unique((salt, texts.comp_id, texts.layers[0].0, name));
    let width = ((ui.available_width() - 2.0 * GAP) / 3.0).clamp(48.0, 110.0);
    ui.add_space(4.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        captioned(ui, "shape-stroke", width, |ui| {
            if let Some((Value::Color(c), _)) = texts.value(props::STROKE_COLOR)
                && let Some(c) = colour_button(ui, c, texts.encoded)
            {
                let g = picker_gesture(ui, id(props::STROKE_COLOR));
                texts.set(props::STROKE_COLOR, Value::Color(c), Some(g), edits);
            }
        });
        let key = "prop-stroke-width";
        captioned(ui, key, width, |ui| {
            let Some((v, animated)) = texts.number(props::STROKE_WIDTH) else {
                return;
            };
            let id = id(props::STROKE_WIDTH);
            let c = fields::number(ui, id, v, format_of(key), width, animated, tr(key));
            if let Some(c) = c {
                texts.set(
                    props::STROKE_WIDTH,
                    Value::Scalar(c.value),
                    c.gesture,
                    edits,
                );
            }
        });
        captioned(ui, "shape-join", width, |ui| {
            let now = choice(props::STROKE_JOIN);
            let shown = CORNERS.get(now as usize).unwrap_or(&CORNERS[0]);
            let list = egui::ComboBox::from_id_salt(id(props::STROKE_JOIN))
                .selected_text(tr(shown))
                .width(width - 8.0)
                .truncate()
                .show_ui(ui, |ui| {
                    for (i, key) in (0..).zip(CORNERS) {
                        if ui.selectable_label(i == now, tr(key)).clicked() && i != now {
                            texts.set(props::STROKE_JOIN, Value::Enum(i), None, edits);
                        }
                    }
                });
            crate::focus::name(&list.response, tr("shape-join"));
        });
    });
    let mut above = choice(props::STROKE_ORDER) != 0;
    if ui.checkbox(&mut above, tr("text-stroke-above")).changed() {
        texts.set(props::STROKE_ORDER, Value::Enum(above.into()), None, edits);
    }
}

fn warning(ui: &mut Ui, text: String) {
    let color = widgets::palette(ui).warn;
    ui.add(egui::Label::new(egui::RichText::new(text).size(12.0).color(color)).wrap());
}

/// Left, centre or right, and in a box also with both ends of the lines at its sides.
pub fn justify(ui: &mut Ui, texts: &Texts<'_>, edits: &mut Vec<Edit>) {
    let Some((Value::Enum(now), _)) = texts.value(props::JUSTIFY) else {
        return;
    };
    ui.spacing_mut().item_spacing.x = 2.0;
    let all = [
        (0, Icon::AlignLeft, "justify-left"),
        (1, Icon::AlignCenter, "justify-center"),
        (2, Icon::AlignRight, "justify-right"),
        (3, Icon::JustifyLeft, "justify-last-left"),
        (4, Icon::JustifyCenter, "justify-last-center"),
        (5, Icon::JustifyRight, "justify-last-right"),
        (6, Icon::JustifyAll, "justify-all"),
    ];
    let there = if texts.is_framed() { 7 } else { 3 };
    for (i, icon, key) in all.into_iter().take(there) {
        if widgets::toggle(ui, icon, now == i, tr(key)).clicked() && now != i {
            texts.set(props::JUSTIFY, Value::Enum(i), None, edits);
        }
    }
}

/// Whether the text is in a box, and how large that is.
fn text_box(ui: &mut Ui, salt: &str, texts: &Texts<'_>, edits: &mut Vec<Edit>) {
    let now = texts.is_framed();
    let mut on = now;
    let switch = ui.checkbox(&mut on, tr("text-in-box"));
    switch.on_hover_text(tr("text-in-box-tip"));
    if on != now {
        texts.change("cmd-text-box", None, edits, |at, l, tau| {
            framed(at, l, tau, on)
        });
    }
    let Some((Value::Vec2(size), animated)) = texts.value(props::BOX_SIZE).filter(|_| now) else {
        return;
    };
    let laid = texts.laid();
    let tall = laid.as_ref().and_then(|l| l.frame).map_or(0.0, |f| f[3]);
    // One side of all that are in a box; the other stays as it is with each.
    let set = |side: usize, v: f64, g: Option<Gesture>, edits: &mut Vec<Edit>| {
        texts.change("cmd-text-box", g, edits, |at, l, tau| {
            let Some([_, _, w, h]) = mish_render::text_style(l, tau).frame else {
                return Vec::new();
            };
            let mut size = [w, h];
            size[side] = v;
            vec![set_text(at, l, props::BOX_SIZE, tau, Value::Vec2(size))]
        });
    };
    let width = ((ui.available_width() - GAP) / 2.0).clamp(72.0, 140.0);
    let id = |side: &str| egui::Id::unique((salt, texts.comp_id, texts.layers[0].0, side));
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        // Without a width there is no box.
        let fmt = Format {
            min: 1.0,
            ..format_of("prop-box-size")
        };
        let name = tr("prop-box-width");
        captioned(ui, "prop-box-width", width, |ui| {
            let c = fields::number(ui, id("width"), size[0], fmt, width, animated, name);
            if let Some(c) = c {
                set(0, c.value, c.gesture, edits);
            }
        });
        let name = tr("prop-box-height");
        captioned(ui, "prop-box-height", width, |ui| {
            let v = (size[1], tall);
            let c = number_or_auto(ui, id("height"), v, animated, fmt, width, name);
            if let Some((v, g)) = c {
                set(1, v, g, edits);
            }
        });
    });
    let left_out = laid.map_or(0, |l| l.left_out);
    if left_out > 0 {
        let n = [("n", (left_out as i64).into())];
        warning(ui, trf("text-left-out", &n));
    }
}

fn paragraph(ui: &mut Ui, salt: &str, texts: &Texts<'_>, edits: &mut Vec<Edit>) {
    ui.horizontal(|ui| justify(ui, texts, edits));
    ui.add_space(4.0);
    text_box(ui, salt, texts, edits);
    ui.add_space(4.0);
    let set = [
        ("prop-indent-left", props::INDENT_LEFT),
        ("prop-indent-right", props::INDENT_RIGHT),
        ("prop-indent-first", props::INDENT_FIRST),
        ("prop-space-before", props::SPACE_BEFORE),
        ("prop-space-after", props::SPACE_AFTER),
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_keep_room_for_a_button() {
        assert_eq!(columns(400.0), (3, 110.0));
        assert_eq!(columns(250.0), (3, 78.0));
        assert_eq!(columns(190.0), (2, 91.0));
        assert_eq!(columns(120.0), (1, 110.0));
    }
}
