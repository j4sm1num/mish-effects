// SPDX-License-Identifier: GPL-3.0-only
//! What is not here and stays with its layer: as an effect that this program does not know, with
//! all of its values, keyframes and expressions.
//!
//! Its kind is `foreign.` and the name that the effect has for scripts, such as
//! `foreign.adbe_glo2`; a parameter `ADBE Glo2-0003` of it is `p0003`. So a later version that
//! has such an effect can make one of it.

use super::file::Node;
use super::layers::On;
use super::{Left, Reader, What, clean, keys};
use mish_core::effect::{Effect, MAX_EFFECTS, MAX_KIND};
use mish_core::value::BezierPath;
use mish_core::{Property, Value};
use serde_json::Value as Json;

const FOREIGN: &str = "foreign.";

/// A name as effects and their parameters have them: small letters, digits and `_`.
fn slug(name: &str, most: usize) -> String {
    let mut out = String::new();
    for c in name.chars() {
        match c.to_ascii_lowercase() {
            c if c.is_ascii_lowercase() || c.is_ascii_digit() => out.push(c),
            c if c.is_ascii() => out.push('_'),
            c => out.push_str(&format!("u{:x}", u32::from(c))),
        }
    }
    out.truncate(most);
    match out.is_empty() {
        true => "_".to_owned(),
        false => out,
    }
}

pub fn kind(name: &str) -> String {
    format!("{FOREIGN}{}", slug(name, MAX_KIND - FOREIGN.len()))
}

/// The name of a parameter of the effect `of`, which those of its parameters begin with.
fn param(name: &str, of: &str) -> String {
    let own = name.strip_prefix(of).and_then(|n| n.strip_prefix('-'));
    match own {
        Some(number) => format!("p{}", slug(number, MAX_KIND - 1)),
        None => slug(name, MAX_KIND),
    }
}

/// A property for values of this kind. None for those that scripts are not told.
fn like(kind: &str) -> Option<Property> {
    Some(match kind {
        "OneD" => Property::new(Value::Scalar(0.0)),
        "TwoD" => Property::new(Value::Vec2([0.0; 2])),
        "TwoD_SPATIAL" => Property::spatial(Value::Vec2([0.0; 2])),
        "ThreeD" => Property::new(Value::Vec3([0.0; 3])),
        "ThreeD_SPATIAL" => Property::spatial(Value::Vec3([0.0; 3])),
        "COLOR" => Property::new(Value::Color([0.0, 0.0, 0.0, 1.0])),
        "SHAPE" => Property::new(Value::Path(BezierPath::default())),
        "LAYER_INDEX" => Property::new(Value::Layer(None)),
        "MASK_INDEX" => Property::new(Value::Mask(None)),
        _ => return None,
    })
}

/// The properties in groups of any depth.
fn leaves<'a>(nodes: impl IntoIterator<Item = &'a Node>, out: &mut Left<'a>) {
    for n in nodes {
        match &n.of {
            Some(of) => leaves(of, out),
            None => out.push(n),
        }
    }
}

/// Something that is kept as an effect.
#[derive(Debug)]
pub struct Kept<'a> {
    pub kind: String,
    /// The name it was shown with there.
    pub name: &'a str,
    pub enabled: bool,
    /// What the names of its parameters begin with.
    pub prefix: &'a str,
    pub nodes: Left<'a>,
}

impl Reader<'_> {
    /// Keeps it on the layer. `said` are values that are no properties there.
    pub fn keep(&mut self, on: &mut On<'_>, k: Kept<'_>, said: &[(&str, &str)]) {
        let at = on.at.at(k.name);
        if on.layer.effects.len() == MAX_EFFECTS {
            self.book.note(What::Unread, "", at);
            return;
        }
        let effect = Effect {
            name: clean(k.name),
            enabled: k.enabled,
            ..Effect::new(self.id(), k.kind)
        };
        let id = effect.id;
        on.layer.effects.push_back(effect);
        for (name, v) in said.iter().filter(|s| !s.1.is_empty()) {
            let v = Value::Text((*v).to_owned());
            on.layer
                .props
                .insert(&Effect::prop(id, name), Property::new(v));
        }
        let mut all = Vec::new();
        leaves(k.nodes, &mut all);
        for n in all.into_iter().filter(|n| n.kind != "NO_VALUE") {
            let Some(like) = like(&n.kind).filter(|_| n.error.is_none()) else {
                let (what, why) = match &n.error {
                    Some(why) => (What::Unread, why.as_str()),
                    None => (What::Secret, ""),
                };
                if n.changed {
                    self.book.note(what, why, at.at(&n.name));
                }
                continue;
            };
            let mut path = Effect::prop(id, &param(&n.id, k.prefix));
            while on.layer.props.get(&path).is_some() {
                // Two of one name, which only a strange file has.
                let other = format!("p{}", on.layer.props.walk().len());
                path = Effect::prop(id, &other);
            }
            let read = |j: &Json| match like.value {
                Value::Layer(_) => {
                    let of = j.as_u64().and_then(|i| on.here.ids.get(&(i as usize)));
                    Some(Value::Layer(of.copied()))
                }
                Value::Mask(_) => {
                    let i = j.as_u64()?.checked_sub(1);
                    let of = i.and_then(|i| on.masks.get(i as usize).copied());
                    Some(Value::Mask(of.flatten()))
                }
                _ => keys::value(j, &like.value),
            };
            let Some(prop) = self.made(on, n, &like, &at, read) else {
                continue;
            };
            // Another layer can only be named once it is there.
            let now = match prop.value {
                Value::Layer(_) => {
                    on.later.push((path.clone(), prop));
                    like
                }
                _ => prop,
            };
            on.layer.props.insert(&path, now);
        }
    }
}
