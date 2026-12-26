// SPDX-License-Identifier: GPL-3.0-only
//! The Character and Paragraph panels: how the selected text layers are set. A change goes
//! to all of them as one undo step; where they are not the same, the fields say so. Letters
//! that are marked in the viewer are changed instead, as far as letters can differ. The
//! Properties panel uses the same controls for its layer.

use crate::fields::{self, Format};
use crate::font_picker;
use crate::i18n::{tr, trf};
use crate::icons::Icon;
use crate::properties::{format_of, picker_gesture, set_command};
use crate::timeline::Edit;
use crate::widgets;
use crate::widgets::Marks as _;
use egui::{Ui, Vec2};
use mish_anim::eval::value_at;
use mish_anim::time::layer_time;
use mish_core::command::{Command, LayerRef};
use mish_core::drawing::Mask;
use mish_core::history::Gesture;
use mish_core::layer::{LayerKind, axis_name, axis_tag, props, text_default};
use mish_core::letters::{self, Letters};
use mish_core::project::Comp;
use mish_core::property::{Property, path};
use mish_core::value::Value;
use mish_core::{Id, Layer, Time};
use std::ops::Range;

pub mod looks;
mod on_path;

/// The text layers being set.
pub struct Texts<'a> {
    pub comp_id: Id,
    /// Top first, with the current time in each layer. Never empty.
    pub layers: Vec<(Id, &'a Layer, Time)>,
    /// Colours are display values, see [`crate::colour`].
    pub encoded: bool,
    /// The letters that are marked in one of them, by the bytes of its text.
    pub marked: Option<(Id, Range<usize>)>,
}

/// How a property is set in the texts.
struct Found {
    /// In the first letter that is marked, or else in the first one of the topmost layer.
    value: Value,
    /// Another value it has, if it is not the same everywhere.
    other: Option<Value>,
    animated: bool,
}

/// What a layer has for all of its letters, and whether it is animated.
fn of_layer(l: &Layer, tau: Time, name: &str) -> Option<(Value, bool)> {
    match l.props.get(&path(&[props::TEXT, name])) {
        Some(p) => Some((value_at(p, tau), p.is_animated())),
        None if name == props::FONT => Some((Value::Text(mish_text::DEFAULT_FONT.into()), false)),
        None => Some((text_default(name)?, false)),
    }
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
        (*layer == id && letters::can_have(name)).then(|| range.clone())
    }

    /// The values of a text property, each once, and whether one of them is animated: in the
    /// letters that are marked, or else in all letters of the layers, as these are what is set.
    /// With `most` of them it looks into no other layer.
    fn values(&self, name: &str, most: usize) -> (Vec<Value>, bool) {
        let own = letters::can_have(name);
        let marked = self.marked.as_ref().filter(|_| own);
        let (mut all, mut animated) = (Vec::new(), false);
        for (id, l, tau) in &self.layers {
            let range = match marked {
                Some((layer, _)) if layer != id => continue,
                Some((_, range)) => range.clone(),
                None => 0..usize::MAX,
            };
            let LayerKind::Text { text, letters } = &l.kind else {
                continue;
            };
            let pieces = if own {
                letters.pieces(text.len())
            } else {
                vec![(0..0, None)]
            };
            for (piece, look) in pieces {
                // A text without letters is one piece without any.
                if !piece.is_empty() && (piece.end <= range.start || range.end <= piece.start) {
                    continue;
                }
                let found = match look.and_then(|own| own.get(name)) {
                    Some(v) => Some((v.clone(), false)),
                    None => of_layer(l, *tau, name).or_else(|| {
                        // The style of the font these letters are in says where they are.
                        let font = look.and_then(|own| own.get(props::FONT)).cloned();
                        let font = font.or_else(|| Some(of_layer(l, *tau, props::FONT)?.0));
                        let Some(Value::Text(font)) = font else {
                            return None;
                        };
                        let at = looks::own_place(&font, axis_tag(name)?)?;
                        Some((Value::Scalar(at), false))
                    }),
                };
                if let Some((value, moves)) = found {
                    animated |= moves;
                    if !all.contains(&value) {
                        all.push(value);
                    }
                }
            }
            if all.len() >= most {
                break;
            }
        }
        (all, animated)
    }

    fn value(&self, name: &str) -> Option<Found> {
        let (all, animated) = self.values(name, 2);
        let mut all = all.into_iter();
        Some(Found {
            value: all.next()?,
            other: all.next(),
            animated,
        })
    }

    /// A number, whether it is not the same everywhere, and whether it is animated.
    fn number(&self, name: &str) -> Option<(f64, bool, bool)> {
        let found = self.value(name)?;
        match found.value {
            Value::Scalar(v) => Some((v, found.other.is_some(), found.animated)),
            _ => None,
        }
    }

    /// A choice from a list, and whether it is not the same everywhere.
    fn choice(&self, name: &str) -> Option<(u32, bool)> {
        let found = self.value(name)?;
        match found.value {
            Value::Enum(i) => Some((i, found.other.is_some())),
            _ => None,
        }
    }

    /// The fonts, each once. Never empty.
    fn fonts(&self) -> Vec<String> {
        let (all, _) = self.values(props::FONT, usize::MAX);
        let names = all.into_iter().filter_map(|v| match v {
            Value::Text(font) => Some(font),
            _ => None,
        });
        let mut names: Vec<String> = names.collect();
        if names.is_empty() {
            names.push(mish_text::DEFAULT_FONT.to_owned());
        }
        names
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

    /// Give the marked letters, or else all of them, a style of the font family they have. They
    /// leave the axes that the style speaks of, or it would change nothing; one with keyframes
    /// stays.
    fn restyle(&self, style: &str, edits: &mut Vec<Edit>) {
        let styled = |font: &Value| match font {
            Value::Text(f) => Value::Text(mish_text::join(&mish_text::split(f).0, style)),
            other => other.clone(),
        };
        self.rewrite_with(props::FONT, edits, styled, |at, l, range, new| {
            let mut out = Vec::new();
            for tag in looks::OF_STYLE {
                let name = axis_name(tag);
                let path = path(&[props::TEXT, &name]);
                let whole = l.props.get(&path);
                let marked = self.marked.is_some();
                if marked && whole.is_some() {
                    // What the layer has would count for them again.
                    let before = new.clone();
                    for (piece, look) in before.pieces(range.end) {
                        let part = piece.start.max(range.start)..piece.end.min(range.end);
                        let font = look.and_then(|own| own.get(props::FONT));
                        let Some(Value::Text(font)) = font.cloned() else {
                            continue;
                        };
                        let place = looks::own_place(&font, tag).map(Value::Scalar);
                        new.set(part, &name, place.as_ref());
                    }
                    continue;
                }
                new.set(range.clone(), &name, None);
                if !marked && whole.is_some_and(|p| !p.is_animated()) {
                    out.push(Command::RemoveProperty { at, path });
                }
            }
            out
        });
    }

    /// Change a value of the marked letters, or else of all of them, each from what it is.
    fn rewrite(&self, name: &str, edits: &mut Vec<Edit>, f: impl Fn(&Value) -> Value) {
        self.rewrite_with(name, edits, f, |_, _, _, _| Vec::new());
    }

    /// The same, and `more` that is done with the letters that are changed.
    fn rewrite_with(
        &self,
        name: &str,
        edits: &mut Vec<Edit>,
        f: impl Fn(&Value) -> Value,
        more: impl Fn(LayerRef, &Layer, Range<usize>, &mut Letters) -> Vec<Command>,
    ) {
        self.change("cmd-text-style", None, edits, |at, l, tau| {
            let marked = self.marked_in(at.layer, name);
            if self.marked.is_some() && marked.is_none() {
                return Vec::new();
            }
            let (LayerKind::Text { text, letters }, Some((whole, _))) =
                (&l.kind, of_layer(l, tau, name))
            else {
                return Vec::new();
            };
            let mut new = letters.clone();
            for (piece, look) in letters.pieces(text.len()) {
                let own = look.and_then(|own| own.get(name));
                match (&marked, own) {
                    (Some(r), own) => {
                        let part = piece.start.max(r.start)..piece.end.min(r.end);
                        let value = f(own.unwrap_or(&whole));
                        new.set(part, name, Some(&value));
                    }
                    (None, Some(own)) => {
                        let value = f(own);
                        let differs = value != f(&whole);
                        new.set(piece, name, differs.then_some(&value));
                    }
                    (None, None) => {}
                }
            }
            let mut out = Vec::new();
            if marked.is_none() {
                out.push(set_text(at, l, name, tau, f(&whole)));
            }
            let range = marked.unwrap_or(0..text.len());
            out.extend(more(at, l, range, &mut new));
            if new != *letters {
                let kind = LayerKind::Text {
                    text: text.clone(),
                    letters: new,
                };
                out.push(Command::SetLayerKind { at, kind });
            }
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

    /// Those that do not go along a mask, if there are any.
    fn straight(&self) -> Option<Texts<'_>> {
        let all = self.layers.iter();
        let layers: Vec<_> = all
            .filter(|(_, l, _)| on_path::path_of(l).is_none())
            .cloned()
            .collect();
        (!layers.is_empty()).then(|| Texts {
            comp_id: self.comp_id,
            layers,
            encoded: self.encoded,
            marked: self.marked.clone(),
        })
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

/// The least and the largest size of letters that can be set, in points.
pub const SIZES: [f64; 2] = [1.0, 2000.0];

/// What is measured in pixels in a text and grows with its letters. The space between them is a
/// part of their size and grows by itself.
const GROWS: [&str; 13] = [
    props::FONT_SIZE,
    props::LEADING,
    props::BASELINE_SHIFT,
    props::STROKE_WIDTH,
    props::INDENT_LEFT,
    props::INDENT_RIGHT,
    props::INDENT_FIRST,
    props::SPACE_BEFORE,
    props::SPACE_AFTER,
    props::BOX_SIZE,
    props::BOX_POSITION,
    props::FIRST_MARGIN,
    props::LAST_MARGIN,
];

/// Make the letters of a text about `k` times as large, and all that is measured in pixels with
/// them, so that it looks the same but for its size. Its anchor point stays at the same letter.
/// Gives how much larger it gets, as sizes are kept to a tenth of a point.
///
/// None if that would not look the same: next to a mask, a path or an animator, which have
/// pixels of their own, and where something has keyframes or an expression.
pub fn resized(at: LayerRef, l: &Layer, tau: Time, k: f64) -> Option<(f64, Vec<Command>)> {
    let LayerKind::Text { text, letters } = &l.kind else {
        return None;
    };
    if !l.masks.is_empty() || !l.animators.is_empty() || l.text_path.is_some() {
        return None;
    }
    let anchor = path(&[props::TRANSFORM, props::ANCHOR]);
    let still = |p: &Property| !p.is_animated() && p.expression.as_ref().is_none_or(|e| !e.enabled);
    let texts = GROWS.map(|name| path(&[props::TEXT, name]));
    let mut own = texts.iter().chain([&anchor]).filter_map(|p| l.props.get(p));
    if !own.all(still) {
        return None;
    }
    let (Value::Scalar(size), _) = of_layer(l, tau, props::FONT_SIZE)? else {
        return None;
    };
    let new = ((size * k).clamp(SIZES[0], SIZES[1]) * 10.0).round() / 10.0;
    let k = new / size;
    if !k.is_finite() || k <= 0.0 {
        return None;
    }
    let grown = |v: &Value| match v {
        Value::Scalar(a) => Value::Scalar(a * k),
        Value::Vec2(a) => Value::Vec2(a.map(|v| v * k)),
        Value::Vec3([x, y, z]) => Value::Vec3([x * k, y * k, *z]),
        other => other.clone(),
    };
    // The size is there also if the layer does not say it.
    let mut out = vec![set_text(at, l, props::FONT_SIZE, tau, Value::Scalar(new))];
    for path in texts[1..].iter().chain([&anchor]) {
        if let Some(prop) = l.props.get(path) {
            let value = grown(&prop.value);
            if value != prop.value {
                out.push(set_command(at, path, prop, tau, value));
            }
        }
    }
    let mut changed = letters.clone();
    for (piece, look) in letters.pieces(text.len()) {
        for (name, value) in look.into_iter().flatten() {
            if GROWS.contains(&name.as_str()) {
                changed.set(piece.clone(), name, Some(&grown(value)));
            }
        }
    }
    if changed != *letters {
        let kind = LayerKind::Text {
            text: text.clone(),
            letters: changed,
        };
        out.push(Command::SetLayerKind { at, kind });
    }
    Some((k, out))
}

/// The command that writes a text into a layer: into its keyframe at `tau`, if it is animated.
pub fn written(at: LayerRef, l: &Layer, tau: Time, text: String, letters: Letters) -> Command {
    let mut commands = mish_anim::text::write(at, l, tau, text, letters);
    if commands.len() == 1 {
        return commands.remove(0);
    }
    Command::Batch {
        label: "cmd-text".into(),
        commands,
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
    let mut out = mish_anim::text::write(at, l, tau, text, letters);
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
            widgets::label(ui, tr(key), 11.0, dim);
            content(ui);
        },
    );
}

const GAP: f32 = 8.0;

/// Three columns, or as many as leave room for a number with a button beside it, and how wide
/// each is.
fn columns(room: f32) -> (usize, f32) {
    const LEAST: f32 = 74.0;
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
                let Some((v, mixed, animated)) = texts.number(name) else {
                    continue;
                };
                let fmt = format_of(key).mixed(mixed);
                let id = egui::Id::unique((salt, texts.comp_id, texts.layers[0].0, *name));
                captioned(ui, key, width, |ui| {
                    if *name == props::LEADING {
                        let size = texts.number(props::FONT_SIZE);
                        let (size, sizes, _) = size.unwrap_or_default();
                        let auto = v <= 0.0 && !mixed;
                        let v = if v <= 0.0 {
                            mish_text::auto_leading(size)
                        } else {
                            v
                        };
                        // It follows the size, which may not be the same either.
                        let fmt = fmt.mixed(mixed || auto && sizes);
                        let name = tr("prop-leading");
                        let c = number_or_auto(ui, id, (v, auto), animated, fmt, width, name);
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

/// A number that can also be left to the program, as it is now if `auto`; 0 stands for that.
#[allow(clippy::too_many_arguments)]
fn number_or_auto(
    ui: &mut Ui,
    id: egui::Id,
    (shown, auto): (f64, bool),
    animated: bool,
    fmt: Format,
    width: f32,
    name: &str,
) -> Option<(f64, Option<Gesture>)> {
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

/// A colour of the letters, or two if they do not have the same.
fn colour(ui: &mut Ui, id: egui::Id, texts: &Texts<'_>, name: &str, edits: &mut Vec<Edit>) {
    let Some(found) = texts.value(name) else {
        return;
    };
    let Value::Color(c) = found.value else {
        return;
    };
    let other = match found.other {
        Some(Value::Color(other)) => Some(other),
        _ => None,
    };
    if let Some(c) = crate::colour::button_of(ui, c, other, texts.encoded, true) {
        let g = picker_gesture(ui, id);
        texts.set(name, Value::Color(c), Some(g), edits);
    }
}

/// Font, colour and the measures of the characters.
pub fn character(ui: &mut Ui, salt: &str, texts: &Texts<'_>, edits: &mut Vec<Edit>) {
    let fonts = texts.fonts();
    let width = (ui.available_width() - 56.0).clamp(80.0, 220.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        // A list is as wide as its text asks for, unless there is no more room than this.
        let list = ui.scope(|ui| {
            ui.set_max_width(width);
            font_picker::family(ui, salt, &fonts, width)
        });
        if let Some((font, g)) = list.inner {
            texts.set(props::FONT, Value::Text(font), Some(g), edits);
        }
        colour(
            ui,
            egui::Id::unique((salt, "fill")),
            texts,
            props::FILL_COLOR,
            edits,
        );
    });
    if let Some(style) = font_picker::style(ui, salt, &fonts, width) {
        texts.restyle(&style, edits);
    }
    if let Some(font) = fonts.iter().find(|f| !mish_text::is_available(f)) {
        let shown = mish_text::family_shown(font);
        let names = [("font", font.as_str().into()), ("shown", shown.into())];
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
    looks::show(ui, salt, texts, &fonts, edits);
    stroke(ui, salt, texts, edits);
}

const CORNERS: [&str; 3] = ["shape-join-miter", "shape-join-round", "shape-join-bevel"];

/// The line along the edges of the letters: its colour, width and corners, and whether it is
/// above the fill.
fn stroke(ui: &mut Ui, salt: &str, texts: &Texts<'_>, edits: &mut Vec<Edit>) {
    let id = |name: &str| egui::Id::unique((salt, texts.comp_id, texts.layers[0].0, name));
    let width = ((ui.available_width() - 2.0 * GAP) / 3.0).clamp(48.0, 110.0);
    ui.add_space(4.0);
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = GAP;
        captioned(ui, "shape-stroke", width, |ui| {
            colour(
                ui,
                id(props::STROKE_COLOR),
                texts,
                props::STROKE_COLOR,
                edits,
            );
        });
        let key = "prop-stroke-width";
        captioned(ui, key, width, |ui| {
            let Some((v, mixed, animated)) = texts.number(props::STROKE_WIDTH) else {
                return;
            };
            let id = id(props::STROKE_WIDTH);
            let fmt = format_of(key).mixed(mixed);
            let c = fields::number(ui, id, v, fmt, width, animated, tr(key));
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
            let (now, mixed) = texts.choice(props::STROKE_JOIN).unwrap_or_default();
            let shown = CORNERS.get(now as usize).unwrap_or(&CORNERS[0]);
            let shown = if mixed { &"values-mixed" } else { shown };
            let shown = widgets::chosen(ui, tr(shown), width - 8.0);
            let list = egui::ComboBox::from_id_salt(id(props::STROKE_JOIN))
                .selected_text(shown)
                .width(width - 8.0)
                .truncate()
                .show_ui(ui, |ui| {
                    for (i, key) in (0..).zip(CORNERS) {
                        let on = i == now && !mixed;
                        if ui.selectable_label(on, tr(key)).clicked() && !on {
                            texts.set(props::STROKE_JOIN, Value::Enum(i), None, edits);
                        }
                    }
                });
            crate::focus::name(&list.response, tr("shape-join"));
        });
    });
    let (above, mixed) = texts.choice(props::STROKE_ORDER).unwrap_or_default();
    let mut above = above != 0 && !mixed;
    let text = tr("text-stroke-above");
    if ui.check_all(&mut above, mixed, text).changed() {
        texts.set(props::STROKE_ORDER, Value::Enum(above.into()), None, edits);
    }
}

fn warning(ui: &mut Ui, text: String) {
    let color = widgets::palette(ui).warn;
    ui.add(egui::Label::new(egui::RichText::new(text).size(12.0).color(color)).wrap());
}

/// Left, centre or right, and in a box also with both ends of the lines at its sides.
pub fn justify(ui: &mut Ui, texts: &Texts<'_>, edits: &mut Vec<Edit>) {
    let Some((now, mixed)) = texts.choice(props::JUSTIFY) else {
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
        let on = now == i && !mixed;
        if widgets::toggle(ui, icon, on, tr(key)).clicked() && !on {
            texts.set(props::JUSTIFY, Value::Enum(i), None, edits);
        }
    }
}

/// Commands that make the lines of a text go down, or level again. Its box turns with them, around
/// its middle.
fn turned(at: LayerRef, l: &Layer, tau: Time, down: bool) -> Vec<Command> {
    let style = mish_render::text_style(l, tau);
    let mut out = vec![set_text(
        at,
        l,
        props::WRITING,
        tau,
        Value::Enum(down.into()),
    )];
    if style.vertical != down
        && let Some([x, y, w, h]) = style.seen_frame()
    {
        // One that is as high as its text gets the height that it has now.
        let LayerKind::Text { text, .. } = &l.kind else {
            return out;
        };
        let seen = mish_text::layout(text, &style).frame.map(|f| f[3]);
        let h = if h > 0.0 {
            h
        } else {
            seen.unwrap_or(w).max(1.0)
        };
        let middle = [x + w / 2.0, y + h / 2.0];
        let to = [middle[0] - h / 2.0, middle[1] - w / 2.0];
        out.push(set_text(at, l, props::BOX_SIZE, tau, Value::Vec2([h, w])));
        out.push(set_text(at, l, props::BOX_POSITION, tau, Value::Vec2(to)));
    }
    out
}

/// A button for lines that go down.
fn direction(ui: &mut Ui, texts: &Texts<'_>, edits: &mut Vec<Edit>) {
    let Some((now, mixed)) = texts.choice(props::WRITING) else {
        return;
    };
    let on = now == 1 && !mixed;
    let button = widgets::toggle(ui, Icon::TextVertical, on, tr("text-vertical"));
    let button = button.on_disabled_hover_text(tr("text-path-straight-first"));
    if button.clicked() {
        texts.change("cmd-text-vertical", None, edits, |at, l, tau| {
            turned(at, l, tau, !on)
        });
    }
}

/// Whether the text is in a box, and how large that is.
fn text_box(ui: &mut Ui, salt: &str, texts: &Texts<'_>, edits: &mut Vec<Edit>) {
    let now = texts.is_framed();
    let all = texts.layers.iter();
    let frames = all.map(|(_, l, tau)| mish_render::text_style(l, *tau).frame);
    let frames: Vec<Option<[f64; 4]>> = frames.collect();
    let mixed = frames.iter().any(|f| f.is_some() != now);
    let mut on = now && !mixed;
    let switch = ui.check_all(&mut on, mixed, tr("text-in-box"));
    let switch = switch.on_hover_text(tr("text-in-box-tip"));
    let switch = switch.on_disabled_hover_text(tr("text-path-straight-first"));
    if switch.changed() {
        texts.change("cmd-text-box", None, edits, |at, l, tau| {
            framed(at, l, tau, on)
        });
    }
    let (Some([_, _, w, h]), Some(found)) = (frames[0], texts.value(props::BOX_SIZE)) else {
        return;
    };
    let animated = found.animated;
    // Among those that are in a box.
    let differs = |side: usize, v: f64| frames.iter().flatten().any(|f| f[side] != v);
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
            let fmt = fmt.mixed(differs(2, w));
            let c = fields::number(ui, id("width"), w, fmt, width, animated, name);
            if let Some(c) = c {
                set(0, c.value, c.gesture, edits);
            }
        });
        let name = tr("prop-box-height");
        captioned(ui, "prop-box-height", width, |ui| {
            let mixed = differs(3, h);
            let v = (if h <= 0.0 { tall } else { h }, h <= 0.0 && !mixed);
            let fmt = fmt.mixed(mixed);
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
    // One that goes along a mask has neither a direction nor a box.
    let straight = texts.straight();
    let free = straight.is_some();
    let straight = straight.as_ref().unwrap_or(texts);
    ui.horizontal_wrapped(|ui| {
        justify(ui, texts, edits);
        ui.add_space(6.0);
        ui.add_enabled_ui(free, |ui| direction(ui, straight, edits));
    });
    ui.add_space(4.0);
    ui.add_enabled_ui(free, |ui| text_box(ui, salt, straight, edits));
    ui.add_space(4.0);
    let set = [
        ("prop-indent-left", props::INDENT_LEFT),
        ("prop-indent-right", props::INDENT_RIGHT),
        ("prop-indent-first", props::INDENT_FIRST),
        ("prop-space-before", props::SPACE_BEFORE),
        ("prop-space-after", props::SPACE_AFTER),
    ];
    numbers(ui, salt, texts, &set, edits);
    along_mask(ui, salt, texts, edits);
}

/// The mask that the text goes along.
pub fn along_mask(ui: &mut Ui, salt: &str, texts: &Texts<'_>, edits: &mut Vec<Edit>) {
    on_path::show(ui, salt, texts, edits);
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
