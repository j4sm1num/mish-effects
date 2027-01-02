// SPDX-License-Identifier: GPL-3.0-only
//! The effects that players draw.

use super::keys::{plain, written};
use super::{Frames, Lost, Writer, each_value, of, still};
use mish_core::effect::Effect;
use mish_core::{Layer, Property, Value};
use serde_json::{Value as Json, json};

/// Where the format has a parameter of an effect, and what it counts it in.
enum Param {
    /// It is not used: this is what other programs write there.
    Nothing(&'static str),
    Color(&'static str, &'static str, [f64; 3]),
    Number(&'static str, &'static str, f64, f64),
    /// The directions of a blur, which count from 1 there.
    Ways(&'static str, &'static str),
}

use Param::{Color, Nothing, Number, Ways};

/// What the effect is there, and its parameters in their order; then those that have to be 0
/// here, as the format does not have them.
fn known(kind: &str) -> Option<(u32, Vec<Param>, &'static [&'static str])> {
    Some(match kind {
        "tint" => (
            20,
            vec![
                Color("Map Black To", "black", [0.0; 3]),
                Color("Map White To", "white", [1.0; 3]),
                Number("Amount to Tint", "amount", 100.0, 1.0),
            ],
            &[],
        ),
        "fill" => (
            21,
            vec![
                Nothing("Fill Mask"),
                Nothing("All Masks"),
                Color("Color", "color", [0.9, 0.25, 0.2]),
                Nothing("Invert"),
                Nothing("Horizontal Feather"),
                Nothing("Vertical Feather"),
                Number("Opacity", "amount", 100.0, 0.01),
            ],
            &["within"],
        ),
        "drop_shadow" => (
            25,
            vec![
                Color("Shadow Color", "color", [0.0; 3]),
                Number("Opacity", "opacity", 50.0, 2.55),
                Number("Direction", "direction", 135.0, 1.0),
                Number("Distance", "distance", 12.0, 1.0),
                Number("Softness", "softness", 18.0, 4.0 / 3.0),
            ],
            &["only"],
        ),
        "gaussian_blur" => (
            29,
            vec![
                Number("Blurriness", "radius", 20.0, 1.0 / 0.9),
                Ways("Blur Dimensions", "directions"),
                Nothing("Repeat Edge Pixels"),
            ],
            &["keep_shape"],
        ),
        _ => return None,
    })
}

impl Writer<'_> {
    pub(super) fn effects(&mut self, l: &Layer, t: &Frames<'_>) -> Vec<Json> {
        let mut out = Vec::new();
        for e in l.effects.iter().filter(|e| e.enabled) {
            let prop =
                |name: &str, like: Value| of(l, &Effect::prop(e.id, name), Property::new(like));
            let off = |name: &&str| {
                let p = prop(name, Value::Enum(0));
                !p.is_animated() && p.value == Value::Enum(0)
            };
            let Some((ty, params, _)) = known(&e.kind).filter(|k| k.2.iter().all(off)) else {
                self.lose(Lost::Effect, l);
                continue;
            };
            let values = params.iter().map(|p| match p {
                Nothing(nm) => json!({ "ty": 0, "nm": nm, "v": still(json!(0)) }),
                Color(nm, name, [r, g, b]) => {
                    let p = prop(name, Value::Color([*r, *g, *b, 1.0]));
                    json!({ "ty": 2, "nm": nm, "v": written(&p, t, &plain) })
                }
                Number(nm, name, like, by) => {
                    let p = scaled(prop(name, Value::Scalar(*like)), *by);
                    json!({ "ty": 0, "nm": nm, "v": written(&p, t, &plain) })
                }
                Ways(nm, name) => {
                    let way = match prop(name, Value::Enum(0)).value {
                        Value::Enum(way) => way + 1,
                        _ => 1,
                    };
                    json!({ "ty": 7, "nm": nm, "v": still(json!(way)) })
                }
            });
            out.push(json!({
                "ty": ty,
                "nm": if e.name.is_empty() { &e.kind } else { &e.name },
                "en": 1,
                "ef": values.collect::<Vec<_>>(),
            }));
        }
        out
    }
}

/// A number in another unit, with the speeds of its keyframes.
pub(super) fn scaled(mut p: Property, by: f64) -> Property {
    each_value(&mut p, |v| {
        if let Value::Scalar(v) = v {
            *v *= by;
        }
    });
    for k in p.keys.iter_mut() {
        for e in k.in_ease.iter_mut().chain(&mut k.out_ease) {
            e.speed *= by;
        }
    }
    p
}
