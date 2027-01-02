// SPDX-License-Identifier: GPL-3.0-only
//! Effects. Files have those that lottie-web draws; the numbers are turned into what gives the
//! same picture here.

use super::keys::{Times, color, scalar};
use super::{Reader, list, number, text};
use crate::svg::{What, clean};
use mish_core::effect::{Effect, MAX_EFFECTS};
use mish_core::{Layer, Property, Value};
use serde_json::Value as Json;

/// The radius of a blur here, where it ends, in deviations.
const RADIUS: f64 = 3.0;

impl<'a> Reader<'a> {
    pub fn effects(&mut self, own: &mut Layer, all: &'a [Json], t: &Times) {
        for e in all {
            let values = list(e, "ef");
            let times = |by: f64| {
                move |v: &Json| match scalar(v)? {
                    Value::Scalar(v) => Some(Value::Scalar(v * by)),
                    v => Some(v),
                }
            };
            let number_at = |r: &mut Self, i: usize, by: f64| {
                let none = Property::new(Value::Scalar(0.0));
                match values.get(i) {
                    Some(v) => r.property(v, "v", &none, t, times(by)),
                    None => none,
                }
            };
            let color_at = |r: &mut Self, i: usize| {
                let black = Property::new(Value::Color([0.0, 0.0, 0.0, 1.0]));
                match values.get(i) {
                    Some(v) => r.property(v, "v", &black, t, color),
                    None => black,
                }
            };
            let off = || Property::new(Value::Enum(0));
            let (kind, given) = match number(e, "ty").map(|t| t as i64) {
                Some(20) => (
                    "tint",
                    vec![
                        ("black", color_at(self, 0)),
                        ("white", color_at(self, 1)),
                        ("amount", number_at(self, 2, 1.0)),
                    ],
                ),
                Some(21) => (
                    "fill",
                    vec![
                        ("color", color_at(self, 2)),
                        ("amount", number_at(self, 6, 100.0)),
                        ("within", off()),
                        ("mask", Property::new(Value::Mask(None))),
                        ("feather", Property::new(Value::Scalar(0.0))),
                    ],
                ),
                Some(25) => (
                    "drop_shadow",
                    vec![
                        ("color", color_at(self, 0)),
                        ("opacity", number_at(self, 1, 100.0 / 255.0)),
                        ("direction", number_at(self, 2, 1.0)),
                        ("distance", number_at(self, 3, 1.0)),
                        ("softness", number_at(self, 4, RADIUS / 4.0)),
                        ("only", off()),
                    ],
                ),
                Some(29) => {
                    let way = number_at(self, 1, 1.0);
                    let way = match way.value {
                        Value::Scalar(v) if v >= 1.0 => (v as u32 - 1).min(2),
                        _ => 0,
                    };
                    (
                        "gaussian_blur",
                        vec![
                            ("radius", number_at(self, 0, RADIUS * 0.3)),
                            ("directions", Property::new(Value::Enum(way))),
                            ("keep_shape", off()),
                        ],
                    )
                }
                // Values for expressions: nothing is drawn by them.
                Some(0..=7 | 10) | None => continue,
                Some(_) => {
                    self.note(What::Filter, &own.name);
                    continue;
                }
            };
            if own.effects.len() >= MAX_EFFECTS {
                self.note(What::Filter, &own.name);
                return;
            }
            let id = self.id();
            let mut effect = Effect::new(id, kind);
            effect.name = clean(text(e, "nm"));
            effect.enabled = number(e, "en") != Some(0.0);
            own.effects.push_back(effect);
            for (name, p) in given {
                own.props.insert(&Effect::prop(id, name), p);
            }
        }
    }
}
