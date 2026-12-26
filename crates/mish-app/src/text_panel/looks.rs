// SPDX-License-Identifier: GPL-3.0-only
//! How letters are written: as capitals, above or below the line, with the features of their
//! font, and along its axes.

use super::{GAP, Texts, captioned, columns};
use crate::fields::{self, Format};
use crate::i18n::{tr, trf};
use crate::icons::Icon;
use crate::timeline::Edit;
use crate::widgets::{self, Marks as _};
use egui::Ui;
use mish_core::Layer;
use mish_core::command::Command;
use mish_core::layer::{LayerKind, axis_name, axis_tag, props};
use mish_core::property::{PropNode, path};
use mish_core::value::Value;
use mish_text::{Abilities, Axis, abilities, is_on, switch};
use std::sync::Arc;

/// Axes that every font means the same by. The others have the names that fonts give them.
const KNOWN: [(&str, &str); 5] = [
    ("wght", "prop-axis-weight"),
    ("wdth", "prop-axis-width"),
    ("opsz", "prop-axis-optical-size"),
    ("slnt", "prop-axis-slant"),
    ("ital", "prop-axis-italic"),
];

/// Those that the name of a style speaks of.
pub(super) const OF_STYLE: [&str; 4] = ["wght", "wdth", "slnt", "ital"];

/// What an axis is called: a translation key, or a name that is shown as it is.
pub fn axis_key(font: &str, tag: &str) -> &'static str {
    if let Some((_, key)) = KNOWN.iter().find(|(t, _)| *t == tag) {
        return key;
    }
    let all = abilities(font);
    let own = all.axes.iter().find(|a| a.tag == tag);
    // What is no message comes back as it is.
    tr(own.map_or(tag, |a| &a.name))
}

/// The font that a text layer is in, apart from letters with another one.
pub fn font_of(l: &Layer) -> &str {
    match l.props.get(&path(&[props::TEXT, props::FONT])) {
        Some(p) => match &p.value {
            Value::Text(font) => font,
            _ => mish_text::DEFAULT_FONT,
        },
        None => mish_text::DEFAULT_FONT,
    }
}

/// The names of the axes that a text layer has properties for.
pub fn axes_of(l: &Layer) -> Vec<&str> {
    let Some(PropNode::Group(g)) = l.props.0.get(props::TEXT) else {
        return Vec::new();
    };
    let names = g.0.keys().map(String::as_str);
    names.filter(|n| axis_tag(n).is_some()).collect()
}

/// Where the style of a font is on one of its axes.
pub(super) fn own_place(font: &str, tag: &str) -> Option<f64> {
    let all = abilities(font);
    all.axes.iter().find(|a| a.tag == tag).map(|a| a.own)
}

/// How a number on an axis is shown and dragged: along all of it in 300 points.
fn format(a: &Axis) -> Format {
    let long = a.most - a.least;
    Format {
        // Fonts of old count from 0 to 1 or so.
        decimals: if long < 20.0 { 2 } else { 1 },
        ..Format::plain(long / 300.0).range(a.least, a.most)
    }
}

/// All of it for the panels.
pub(super) fn show(
    ui: &mut Ui,
    salt: &str,
    texts: &Texts<'_>,
    fonts: &[String],
    edits: &mut Vec<Edit>,
) {
    let all: Vec<Arc<Abilities>> = fonts.iter().map(|f| abilities(f)).collect();
    ui.add_space(4.0);
    // The list goes below the buttons in a narrow panel.
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        let choices = [
            (
                props::LETTER_CASE,
                2,
                Icon::LettersCapitals,
                "text-capitals",
            ),
            (
                props::LETTER_CASE,
                1,
                Icon::LettersSmall,
                "text-small-capitals",
            ),
            (
                props::LETTER_POSITION,
                1,
                Icon::LettersAbove,
                "text-superscript",
            ),
            (
                props::LETTER_POSITION,
                2,
                Icon::LettersBelow,
                "text-subscript",
            ),
        ];
        for (name, i, icon, key) in choices {
            let (now, mixed) = texts.choice(name).unwrap_or_default();
            let on = now == i && !mixed;
            if widgets::toggle(ui, icon, on, tr(key)).clicked() {
                // Once more is back to how it was.
                let to = if on { 0 } else { i };
                texts.set(name, Value::Enum(to), None, edits);
            }
        }
        features(ui, texts, &all, edits);
    });
    axes(ui, salt, texts, &all, edits);
}

/// What a feature is called.
fn feature_name(f: &mish_text::Feature) -> String {
    if let Some(name) = &f.name {
        return name.clone();
    }
    let numbered = |start: &str, key: &str| {
        let n: i64 = f.tag.strip_prefix(start)?.parse().ok()?;
        Some(trf(key, &[("n", n.into())]))
    };
    numbered("ss", "feature-set")
        .or_else(|| numbered("cv", "feature-variant"))
        .unwrap_or_else(|| tr(&format!("feature-{}", f.tag)).to_owned())
}

/// A button with a list of what the fonts can do.
fn features(ui: &mut Ui, texts: &Texts<'_>, all: &[Arc<Abilities>], edits: &mut Vec<Edit>) {
    let mut there: Vec<&mish_text::Feature> = Vec::new();
    for f in all.iter().flat_map(|a| &a.features) {
        if !there.iter().any(|t| t.tag == f.tag) {
            there.push(f);
        }
    }
    let (now, _) = texts.values(props::FONT_FEATURES, usize::MAX);
    let now: Vec<&str> = now
        .iter()
        .filter_map(|v| match v {
            Value::Text(t) => Some(t.as_str()),
            _ => None,
        })
        .collect();
    let text = egui::RichText::new(tr("text-features")).size(12.0);
    let changed = now.iter().any(|t| !t.is_empty());
    let button = egui::Button::new(text).selected(changed);
    let r = ui.add_enabled(!there.is_empty(), button);
    let r = r.on_hover_text(tr("text-features-tip"));
    let r = r.on_disabled_hover_text(tr("text-features-none"));
    egui::Popup::menu(&r)
        .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
        .show(|ui| {
            ui.set_min_width(200.0);
            let list = egui::ScrollArea::vertical().max_height(320.0);
            list.show(ui, |ui| {
                for f in there {
                    let ons = now.iter().filter(|t| is_on(t, &f.tag)).count();
                    let mixed = ons > 0 && ons < now.len();
                    let mut on = ons > 0 && !mixed;
                    let r = ui.check_all(&mut on, mixed, feature_name(f));
                    if r.on_hover_text(&f.tag).changed() {
                        texts.rewrite(props::FONT_FEATURES, edits, |v| match v {
                            Value::Text(t) => Value::Text(switch(t, &f.tag, on)),
                            other => other.clone(),
                        });
                    }
                }
            });
        });
}

/// A number for each axis that the fonts have, and a way back to their style.
fn axes(ui: &mut Ui, salt: &str, texts: &Texts<'_>, all: &[Arc<Abilities>], edits: &mut Vec<Edit>) {
    let mut there: Vec<&Axis> = Vec::new();
    for a in all.iter().flat_map(|a| &a.axes) {
        if !there.iter().any(|t| t.tag == a.tag) {
            there.push(a);
        }
    }
    if there.is_empty() {
        return;
    }
    ui.add_space(4.0);
    let (n, width) = columns(ui.available_width());
    for line in there.chunks(n) {
        ui.horizontal_top(|ui| {
            ui.spacing_mut().item_spacing.x = GAP;
            for a in line {
                let name = axis_name(&a.tag);
                let Some((v, mixed, animated)) = texts.number(&name) else {
                    continue;
                };
                let id = (salt, texts.comp_id, texts.layers[0].0, &name);
                let id = egui::Id::unique(id);
                let known = KNOWN.iter().find(|(t, _)| *t == a.tag);
                let key = known.map_or(tr(&a.name), |(_, key)| key);
                let fmt = format(a).mixed(mixed);
                captioned(ui, key, width, |ui| {
                    let c = fields::number(ui, id, v, fmt, width, animated, tr(key));
                    if let Some(c) = c {
                        texts.set(&name, Value::Scalar(c.value), c.gesture, edits);
                    }
                });
            }
        });
    }
    if texts.has_axes() {
        let text = egui::RichText::new(tr("text-axes-reset")).size(12.0);
        let r = ui.add(egui::Button::new(text));
        if r.on_hover_text(tr("text-axes-reset-tip")).clicked() {
            texts.reset_axes(edits);
        }
    }
}

impl Texts<'_> {
    /// Some of the letters that are set are somewhere else on an axis than their style.
    fn has_axes(&self) -> bool {
        self.layers.iter().any(|(id, l, _)| {
            let LayerKind::Text { letters, .. } = &l.kind else {
                return false;
            };
            let own = |s: &mish_core::letters::Span| s.own.keys().any(|n| axis_tag(n).is_some());
            match &self.marked {
                Some((layer, r)) => {
                    let mut within = letters.spans().iter();
                    layer == id && within.any(|s| s.from < r.end && r.start < s.to && own(s))
                }
                None => !axes_of(l).is_empty() || letters.spans().iter().any(own),
            }
        })
    }

    /// Put the letters back to where their style is on all axes. Keyframes go as well.
    fn reset_axes(&self, edits: &mut Vec<Edit>) {
        self.change("cmd-text-style", None, edits, |at, l, _| {
            let LayerKind::Text { text, letters } = &l.kind else {
                return Vec::new();
            };
            let range = match &self.marked {
                Some((layer, _)) if *layer != at.layer => return Vec::new(),
                Some((_, r)) => r.clone(),
                None => 0..text.len(),
            };
            let mut new = letters.clone();
            let own = letters.spans().iter().flat_map(|s| s.own.keys());
            for name in own.filter(|n| axis_tag(n).is_some()) {
                new.set(range.clone(), name, None);
            }
            let mut out = Vec::new();
            if new != *letters {
                let kind = LayerKind::Text {
                    text: text.clone(),
                    letters: new,
                };
                out.push(Command::SetLayerKind { at, kind });
            }
            if self.marked.is_none() {
                out.extend(axes_of(l).into_iter().map(|n| Command::RemoveProperty {
                    at,
                    path: path(&[props::TEXT, n]),
                }));
            }
            out
        });
    }
}
