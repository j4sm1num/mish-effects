// SPDX-License-Identifier: GPL-3.0-only
//! The values that the parameters of an effect have at one moment.

use crate::{Area, Description, Param, ParamKind, Unit, curve};
use mish_core::Id;
use mish_core::value::Value;
use std::path::{Path, PathBuf};

/// Colours are kept in what a half can hold, places in what an `f32` still counts by
/// hundredths of a pixel.
const BRIGHTEST: f64 = 65504.0;
const FARTHEST: f64 = 100_000.0;
/// The same in a picture, which may show a layer much larger than it is.
const OUT: f64 = 1e7;

/// The picture an effect makes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Picture {
    /// In pixels.
    pub size: [u32; 2],
    /// Its pixels to a pixel of the layer, across and down.
    pub scale: [f64; 2],
}

/// Every parameter has one, within its range and finite.
#[derive(Clone, Debug, PartialEq)]
pub struct Values {
    of: &'static Description,
    /// One for each parameter: numbers in the first, or the first two, or all. For a curve
    /// there are its points.
    all: Vec<[f64; 4]>,
    file: Option<PathBuf>,
    other: Option<Id>,
    linear: bool,
    scale: [f64; 2],
    /// What the layer fills in its own pixels, and the way from there to the picture.
    area: Area,
    map: [f64; 6],
}

/// How many places a parameter takes.
fn places(p: &Param) -> usize {
    match p.kind {
        ParamKind::Curve => curve::POINTS,
        _ => 1,
    }
}

impl Values {
    /// The values `get` has for the parameters of `of`, by name. One that it lacks, or has in
    /// another kind, is the default for a layer of `size`. `color` brings a colour into the
    /// working space.
    pub fn new(
        of: &'static Description,
        size: [f64; 2],
        get: impl Fn(&str) -> Option<Value>,
        color: impl Fn([f64; 3]) -> [f64; 3],
    ) -> Values {
        let mut all = Vec::new();
        let mut file = None;
        let mut other = None;
        for p in of.params {
            let own = get(p.id).filter(|v| v.kind() == p.value_kind() && v.is_valid());
            let value = own.unwrap_or_else(|| p.default_value(size));
            all.push(match (p.kind, value) {
                (ParamKind::Number { range, unit, .. }, Value::Scalar(v)) => {
                    let v = v.clamp(range[0], range[1]);
                    match unit {
                        Unit::None => [v, 0.0, 0.0, 0.0],
                        Unit::Percent => [v / 100.0, 0.0, 0.0, 0.0],
                        Unit::Degrees => [(v % 360.0).to_radians(), 0.0, 0.0, 0.0],
                        Unit::Pixels => [v, v, 0.0, 0.0],
                    }
                }
                (ParamKind::Angle { .. }, Value::Scalar(v)) => {
                    [(v % 360.0).to_radians(), 0.0, 0.0, 0.0]
                }
                (ParamKind::Point { .. }, Value::Vec2(v)) => {
                    let [x, y] = v.map(|v| v.clamp(-FARTHEST, FARTHEST));
                    [x, y, 0.0, 0.0]
                }
                (ParamKind::Color { .. }, Value::Color([r, g, b, a])) => {
                    let near = |v: f64| v.clamp(-BRIGHTEST, BRIGHTEST);
                    let [r, g, b] = color([r, g, b].map(near)).map(near);
                    [r, g, b, a.clamp(0.0, 1.0)]
                }
                (ParamKind::Choice { .. }, Value::Enum(v)) => [f64::from(v), 0.0, 0.0, 0.0],
                (ParamKind::Switch { .. }, Value::Enum(v)) => [f64::from(v.min(1)), 0.0, 0.0, 0.0],
                (ParamKind::Menu { default, items }, Value::Enum(v)) => {
                    // From a newer version, with more to choose from.
                    let v = if (v as usize) < items.len() {
                        v
                    } else {
                        default
                    };
                    [f64::from(v), 0.0, 0.0, 0.0]
                }
                (ParamKind::Curve, Value::Path(line)) => {
                    let usual = [[0.0; 2], [1.0; 2]];
                    let own = curve::line(&line.vertices).or_else(|| curve::line(&usual));
                    all.extend(own.unwrap_or_default());
                    continue;
                }
                (ParamKind::File, Value::Text(path)) => {
                    file = (!path.is_empty()).then(|| PathBuf::from(path));
                    [0.0; 4]
                }
                (ParamKind::Layer, Value::Layer(id)) => {
                    other = id;
                    [0.0; 4]
                }
                // The kinds agree: this is not reached.
                _ => [0.0; 4],
            });
        }
        Values {
            of,
            all,
            file,
            other,
            linear: false,
            scale: [1.0; 2],
            area: [0.0, 0.0, size[0], size[1]],
            map: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0],
        }
    }

    /// Says what the layer fills in its own pixels, if it does not begin at its origin.
    #[must_use]
    pub fn on(mut self, area: Area) -> Values {
        self.area = area;
        self
    }

    /// Says that the working space counts light, not what a screen gets for it.
    #[must_use]
    pub fn in_light(mut self, linear: bool) -> Values {
        self.linear = linear;
        self
    }

    pub fn is_linear(&self) -> bool {
        self.linear
    }

    /// The pixels of the picture to one of the layer, across and down. Never nothing.
    pub fn scale(&self) -> [f64; 2] {
        self.scale
    }

    /// How lengths of the layer turn into those of the picture: the rows of a 2×2 matrix.
    pub fn turned(&self) -> [f64; 4] {
        let [a, b, _, d, e, _] = self.map;
        [a, b, d, e]
    }

    /// The layer in the picture: its upper left corner, the way along its upper edge, and the
    /// way down its left one. A layer that has no edges of its own counts as a point.
    pub fn layer(&self) -> [[f64; 2]; 3] {
        let [a, b, c, d, e, f] = self.map;
        let [x0, y0, x1, y1] = self.area;
        let (w, h) = (x1 - x0, y1 - y0);
        let all = [
            [a * x0 + b * y0 + c, d * x0 + e * y0 + f],
            [a * w, d * w],
            [b * h, e * h],
        ];
        let near = |v: f64| if v.is_nan() { 0.0 } else { v.clamp(-OUT, OUT) };
        all.map(|p| p.map(near))
    }

    /// The colour table of the effect, if one was chosen.
    pub fn file(&self) -> Option<&Path> {
        self.file.as_deref()
    }

    /// The other layer that the effect reads, if one was chosen. It may be gone.
    pub fn other(&self) -> Option<Id> {
        self.other
    }

    /// Every parameter with what it has.
    pub fn by_param(&self) -> impl Iterator<Item = (&'static Param, &[[f64; 4]])> {
        let mut rest = &self.all[..];
        self.of.params.iter().map(move |p| {
            let (own, after) = rest.split_at(places(p).min(rest.len()));
            rest = after;
            (p, own)
        })
    }

    /// The same for a picture of the layer. `map` leads from the layer to it, the rows of a
    /// 2×3 matrix. Lengths are measured along its pixels, and angles turn with it.
    pub fn in_picture(&self, map: [f64; 6]) -> Values {
        let [a, b, c, d, e, f] = map;
        let scale = [a.hypot(b), d.hypot(e)];
        let turned = d.atan2(a);
        let one = |p: &Param, v: &[f64; 4]| match p.kind {
            ParamKind::Number {
                unit: Unit::Pixels, ..
            } => [v[0] * scale[0], v[1] * scale[1], 0.0, 0.0],
            ParamKind::Angle { .. } => [v[0] + turned, 0.0, 0.0, 0.0],
            ParamKind::Point { .. } => [a * v[0] + b * v[1] + c, d * v[0] + e * v[1] + f, 0.0, 0.0],
            _ => *v,
        };
        // A layer may be placed anywhere and at any size. A shader has to be able to count
        // with it, and to tell a part of a pixel near the picture.
        let near = |v: [f64; 4]| v.map(|v| if v.is_nan() { 0.0 } else { v.clamp(-OUT, OUT) });
        let one = &one;
        let all = self
            .by_param()
            .flat_map(|(p, own)| own.iter().map(move |v| near(one(p, v))));
        // First the way there was, then this one.
        let [p, q, r, s, t, u] = self.map;
        let map = [
            a * p + b * s,
            a * q + b * t,
            a * r + b * u + c,
            d * p + e * s,
            d * q + e * t,
            d * r + e * u + f,
        ];
        Values {
            all: all.collect(),
            map,
            scale: [0, 1].map(|i| {
                let s = self.scale[i] * scale[i];
                if s.is_finite() {
                    s.clamp(1e-6, OUT)
                } else {
                    1.0
                }
            }),
            ..self.clone()
        }
    }

    pub fn of(&self) -> &'static Description {
        self.of
    }

    /// All of them, in the order of the parameters: for keys and for the shader.
    pub fn all(&self) -> &[[f64; 4]] {
        &self.all
    }

    fn get(&self, id: &str) -> [f64; 4] {
        self.places_of(id).first().copied().unwrap_or_default()
    }

    fn places_of(&self, id: &str) -> &[[f64; 4]] {
        let own = self.by_param().find(|(p, _)| p.id == id);
        debug_assert!(own.is_some(), "{} has no {id}", self.of.id);
        own.map_or(&[], |(_, own)| own)
    }

    /// The curve changes nothing.
    pub fn is_straight(&self, id: &str) -> bool {
        curve::is_straight(self.places_of(id))
    }

    /// What the curve makes of `x`.
    pub fn along(&self, id: &str, x: f64) -> f64 {
        curve::along(self.places_of(id), x)
    }

    /// A number without a unit, a part of a whole, or an angle in radians.
    pub fn number(&self, id: &str) -> f64 {
        self.get(id)[0]
    }

    /// A length across and down, or a point.
    pub fn pair(&self, id: &str) -> [f64; 2] {
        let [x, y, ..] = self.get(id);
        [x, y]
    }

    pub fn color(&self, id: &str) -> [f64; 4] {
        self.get(id)
    }

    pub fn is_on(&self, id: &str) -> bool {
        self.get(id)[0] != 0.0
    }

    pub fn choice(&self, id: &str) -> u32 {
        self.get(id)[0] as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Category, Param, same};

    static ONE_OF_EACH: Description = Description {
        id: "one_of_each",
        category: Category::Color,
        params: &[
            Param::percent("part", 50.0),
            Param::new(
                "length",
                ParamKind::Number {
                    default: 10.0,
                    range: [0.0, 500.0],
                    slider: [0.0, 100.0],
                    unit: Unit::Pixels,
                },
            ),
            Param::new("angle", ParamKind::Angle { default: 0.0 }),
            Param::new("place", ParamKind::Point { default: [0.5; 2] }),
            Param::new("color", ParamKind::Color { default: [1.0; 4] }),
            Param::new("switch", ParamKind::Switch { default: true }),
            Param::new(
                "menu",
                ParamKind::Menu {
                    default: 1,
                    items: &["a", "b"],
                },
            ),
        ],
        shader: "",
        covers: same,
        reads: same,
        passes: |_, _| Vec::new(),
    };

    #[test]
    fn what_is_missing_or_wrong_is_the_default() {
        let none = Values::new(&ONE_OF_EACH, [200.0, 100.0], |_| None, |c| c);
        assert_eq!(none.number("part"), 0.5);
        assert_eq!(none.pair("length"), [10.0, 10.0]);
        assert_eq!(none.pair("place"), [100.0, 50.0]);
        assert!(none.is_on("switch"));
        assert_eq!(none.choice("menu"), 1);
        let text = |_: &str| Some(Value::Text("?".into()));
        let wrong = Values::new(&ONE_OF_EACH, [200.0, 100.0], text, |c| c);
        assert_eq!(wrong, none);
        let newer = |n: &str| (n == "menu").then_some(Value::Enum(7));
        let newer = Values::new(&ONE_OF_EACH, [200.0, 100.0], newer, |c| c);
        assert_eq!(newer.choice("menu"), 1);
    }

    #[test]
    fn values_stay_in_their_range() {
        for big in [1e300, -1e300, 1e40, -1e40] {
            let get = |n: &str| {
                Some(match n {
                    "place" => Value::Vec2([big; 2]),
                    "color" => Value::Color([big; 4]),
                    "switch" | "menu" => Value::Enum(u32::MAX),
                    _ => Value::Scalar(big),
                })
            };
            let v = Values::new(&ONE_OF_EACH, [200.0; 2], get, |c| c.map(|v| v * v * v));
            assert!((0.0..=1.0).contains(&v.number("part")));
            assert!((0.0..=500.0).contains(&v.pair("length")[0]));
            assert!(v.number("angle").abs() <= 7.0);
            let small = |v: &f64| (*v as f32).is_finite() && v.abs() <= FARTHEST;
            assert!(v.all().iter().flatten().all(small), "{v:?}");
        }
    }

    #[test]
    fn no_place_of_a_layer_gives_a_number_that_is_none() {
        let v = Values::new(&ONE_OF_EACH, [200.0, 100.0], |_| None, |c| c);
        for m in [1e300, -1e300, f64::INFINITY, f64::NAN, 0.0] {
            let p = v.in_picture([m, 0.0, -m, m, -m, m]);
            let small = |v: &f64| v.is_finite() && v.abs() <= OUT;
            assert!(p.all().iter().flatten().all(small), "{m}: {p:?}");
        }
    }

    #[test]
    fn a_smaller_picture_has_shorter_lengths() {
        let v = Values::new(&ONE_OF_EACH, [200.0, 100.0], |_| None, |c| c);
        // Half as wide, a quarter as high, and it begins 20 pixels further left.
        let p = v.in_picture([0.5, 0.0, 20.0, 0.0, 0.25, 0.0]);
        assert_eq!(p.pair("length"), [5.0, 2.5]);
        assert_eq!(p.pair("place"), [70.0, 12.5]);
        assert_eq!((p.number("part"), p.number("angle")), (0.5, 0.0));
        // Turned by a quarter, clockwise as the screen has it.
        let p = v.in_picture([0.0, -1.0, 100.0, 1.0, 0.0, 0.0]);
        assert_eq!(p.pair("length"), [10.0, 10.0]);
        assert_eq!(p.pair("place"), [50.0, 100.0]);
        assert_eq!(p.number("angle"), std::f64::consts::FRAC_PI_2);
    }
}
