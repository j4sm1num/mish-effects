// SPDX-License-Identifier: GPL-3.0-only
//! Built-in effects.
//!
//! An effect is one [`Description`]: its parameters, how far it reaches, its passes and its
//! shader. All else follows from that: the properties with their keyframes, the controls, the
//! shader's uniforms, the tests with random parameters and the page in docs/EFFECTS.md.
//!
//! A new effect is a file here, a shader in `shaders/`, a line in [`ALL`], its names in
//! `mish-app/i18n/{en,ru}/effects.ftl`, and a test against its formula or a reference image.
#![forbid(unsafe_code)]

mod blur;
mod blurs;
mod color;
mod control;
mod curve;
mod generate;
mod light;
mod live;
mod motion;
mod noise;
#[cfg(any(test, feature = "probe"))]
mod probe;
mod shader;
mod tint;
mod values;
mod wipes;

pub use curve::POINTS;
pub use live::{replace_shader, shader_text, shader_version};
#[cfg(any(test, feature = "probe"))]
pub use probe::PROBE;
pub use shader::{FxU, INPUTS, InputU, param_block, wgsl, wgsl_with};
pub use values::{Picture, Values};

use mish_core::property::{PropGroup, Property};
use mish_core::value::{BezierPath, Value, ValueKind};

/// The effects there are, by category and name.
pub static ALL: &[&Description] = &[
    &blurs::DIRECTIONAL,
    &blurs::GAUSSIAN,
    &blurs::LENS,
    &blurs::MAP,
    &blurs::SHARPEN,
    &blurs::SPIN,
    &blurs::ZOOM,
    &color::COLOR_BALANCE,
    &color::CURVES,
    &color::EXPOSURE,
    &color::HUE_SATURATION,
    &color::LEVELS,
    &color::LUT,
    &color::PHOTO_FILTER,
    &tint::TINT,
    &color::TRITONE,
    &control::ANGLE,
    &control::CHECKBOX,
    &control::COLOR,
    &control::MENU,
    &control::LAYER,
    &control::POINT,
    &control::SLIDER,
    &motion::MIRROR,
    &motion::MOTION_TILE,
    &motion::OFFSET,
    &motion::TRANSFORM,
    &generate::FILL,
    &generate::FOUR_COLORS,
    &generate::GRADIENT,
    &noise::FRACTAL_NOISE,
    &light::DROP_SHADOW,
    &light::GLOW,
    &wipes::GRADIENT,
    &wipes::LINEAR,
    &wipes::RADIAL,
];

/// The description of the effect that a project calls `kind`.
pub fn find(kind: &str) -> Option<&'static Description> {
    #[cfg(any(test, feature = "probe"))]
    if kind == PROBE.id {
        return Some(&PROBE);
    }
    ALL.iter().find(|d| d.id == kind).copied()
}

/// Left, top, right and bottom.
pub type Area = [f64; 4];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    Blur,
    Channel,
    Color,
    /// They only hold values for expressions, and may be on a layer without a picture.
    Control,
    Distort,
    Generate,
    Noise,
    Stylize,
    Transition,
}

impl Category {
    /// The end of its key in the translations, `effects-category-<name>`.
    pub fn name(self) -> &'static str {
        match self {
            Category::Blur => "blur",
            Category::Channel => "channel",
            Category::Color => "color",
            Category::Control => "control",
            Category::Distort => "distort",
            Category::Generate => "generate",
            Category::Noise => "noise",
            Category::Stylize => "stylize",
            Category::Transition => "transition",
        }
    }
}

/// What the number of a parameter counts, and what the shader gets for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    /// The number as it is: `f32`.
    None,
    /// Parts of the whole: 100 comes as an `f32` of 1.
    Percent,
    /// Degrees that are no direction on the layer, for a hue: an `f32` in radians. Unlike
    /// [`ParamKind::Angle`] they do not turn with it.
    Degrees,
    /// Pixels of the layer. They come as a `vec2<f32>`, the pixels of the picture that is
    /// worked on across and down: it may be of half the size, or its pixels not square.
    Pixels,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ParamKind {
    Number {
        default: f64,
        /// It never leaves this range: what is beyond, typed or between keyframes, counts as
        /// its end. All in it must give a picture without a NaN.
        range: [f64; 2],
        /// What a slider goes over.
        slider: [f64; 2],
        unit: Unit,
    },
    /// Degrees clockwise, any number of turns. An `f32` in radians.
    Angle { default: f64 },
    /// A place on the layer. The default is in parts of its size, `[0.5, 0.5]` the middle. A
    /// `vec2<f32>` in pixels of the picture.
    Point { default: [f64; 2] },
    /// A `vec4<f32>` in the working space, not premultiplied.
    Color { default: [f64; 4] },
    /// A `u32` of 0 or 1.
    Switch { default: bool },
    /// One of several by its place in the list, a `u32`. The list may get longer, but what is
    /// in it keeps its place: projects store the number.
    Menu {
        default: u32,
        items: &'static [&'static str],
    },
    /// What becomes of the numbers from 0 to 1: a smooth line through at most [`POINTS`]
    /// points, a path whose tangents do not count. A new one changes nothing. The shader calls
    /// `along_<id>(x)`.
    Curve,
    /// The path of a colour table that [`Pass::table`] applies. An effect has one at most, and
    /// it is called [`FILE`](mish_core::effect::FILE). The shader does not see it.
    File,
    /// The names of what a [`ParamKind::Choice`] has, one in a line. The shader does not see
    /// them.
    Names { default: &'static str },
    /// One of several that the user has named in the parameter `names`, by its place there. A
    /// `u32`.
    Choice { default: u32, names: &'static str },
    /// Another layer of the composition, or none. The shader does not see which; a pass reads
    /// its picture as [`Input::Layer`], if the effect also has [`PLACE`].
    Layer,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Param {
    /// Its name in projects, in the shader (`param.<id>`) and in the translations
    /// (`effect-<effect>-<id>`). It never changes.
    pub id: &'static str,
    pub kind: ParamKind,
}

impl Param {
    pub const fn new(id: &'static str, kind: ParamKind) -> Param {
        Param { id, kind }
    }

    /// Percent from 0 to 100.
    pub const fn percent(id: &'static str, default: f64) -> Param {
        Param::new(
            id,
            ParamKind::Number {
                default,
                range: [0.0, 100.0],
                slider: [0.0, 100.0],
                unit: Unit::Percent,
            },
        )
    }

    /// A number without a unit: from `range[0]` to `range[1]`, and what a slider goes over.
    pub const fn number(
        id: &'static str,
        default: f64,
        range: [f64; 2],
        slider: [f64; 2],
    ) -> Param {
        let unit = Unit::None;
        Param::new(
            id,
            ParamKind::Number {
                default,
                range,
                slider,
                unit,
            },
        )
    }

    /// Percent, also below zero.
    pub const fn signed(id: &'static str) -> Param {
        Param::new(
            id,
            ParamKind::Number {
                default: 0.0,
                range: [-100.0, 100.0],
                slider: [-100.0, 100.0],
                unit: Unit::Percent,
            },
        )
    }

    pub fn value_kind(&self) -> ValueKind {
        match self.kind {
            ParamKind::Number { .. } | ParamKind::Angle { .. } => ValueKind::Scalar,
            ParamKind::Point { .. } => ValueKind::Vec2,
            ParamKind::Color { .. } => ValueKind::Color,
            ParamKind::Switch { .. } | ParamKind::Menu { .. } | ParamKind::Choice { .. } => {
                ValueKind::Enum
            }
            ParamKind::Curve => ValueKind::Path,
            ParamKind::File | ParamKind::Names { .. } => ValueKind::Text,
            ParamKind::Layer => ValueKind::Layer,
        }
    }

    /// The value it has in a new effect on a layer of `size`.
    pub fn default_value(&self, size: [f64; 2]) -> Value {
        match self.kind {
            ParamKind::Number { default, .. } | ParamKind::Angle { default } => {
                Value::Scalar(default)
            }
            ParamKind::Point { default } => {
                Value::Vec2([default[0] * size[0], default[1] * size[1]])
            }
            ParamKind::Color { default } => Value::Color(default),
            ParamKind::Switch { default } => Value::Enum(default.into()),
            ParamKind::Menu { default, .. } | ParamKind::Choice { default, .. } => {
                Value::Enum(default)
            }
            ParamKind::Curve => Value::Path(BezierPath {
                vertices: vec![[0.0, 0.0], [1.0, 1.0]],
                in_tangents: vec![[0.0; 2]; 2],
                out_tangents: vec![[0.0; 2]; 2],
                ..BezierPath::default()
            }),
            ParamKind::File => Value::Text(String::new()),
            ParamKind::Names { default } => Value::Text(default.into()),
            ParamKind::Layer => Value::Layer(None),
        }
    }
}

/// Where the other layer lies that an effect reads: stretched over this one, or where it is in
/// the composition.
pub const PLACE: Param = Param::new(
    "place",
    ParamKind::Menu {
        default: 0,
        items: &["stretched", "in_place"],
    },
);

/// Where the pixels of a pass come from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Input {
    /// The layer as the effect gets it.
    Source,
    /// The other layer that the effect names, with its masks and effects: `map0(p)` and so on.
    /// Nothing if it is not there at this time.
    Layer,
    /// What an earlier pass made, by its number.
    Pass(usize),
}

/// One run of a fragment shader over a whole picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Pass {
    /// The function of the shader.
    pub entry: &'static str,
    /// What it reads, [`INPUTS`] at most: `texel0`, `at0` for the first and so on, `soft0` for
    /// one that is smaller, so that its pixels do not show, `map0` for [`Input::Layer`].
    pub inputs: Vec<Input>,
    /// Its picture is this many times smaller each way: 1, 2, 4, 8 or 16. The last one must
    /// have 1.
    pub shrink: u32,
    /// Numbers for this pass alone, `fx.numbers`: a direction, a step.
    pub numbers: [f32; 4],
    /// About how much longer than copying the picture it takes, for what is worth keeping.
    pub work: f64,
    /// Not the shader is run but the colour table of the effect's file, on its first input:
    /// colours as a screen gets them, not premultiplied. It gives the same.
    pub table: bool,
}

impl Pass {
    /// A pass over the source that looks at each pixel once.
    pub fn new(entry: &'static str) -> Pass {
        Pass {
            entry,
            inputs: vec![Input::Source],
            shrink: 1,
            numbers: [0.0; 4],
            work: 1.0,
            table: false,
        }
    }
}

/// An effect.
#[derive(Debug)]
pub struct Description {
    /// Its name in projects and in the translations (`effect-<id>`). It never changes.
    pub id: &'static str,
    pub category: Category,
    pub params: &'static [Param],
    /// WGSL. A pass reads each pixel at most about a hundred times, whatever the values are:
    /// a graphics card that takes seconds for one is reset by the system. Around it comes what [`wgsl`] adds. Colours are premultiplied, and every pass
    /// ends with `finished(..)`.
    pub shader: &'static str,
    /// The area the effect fills if its input fills this one: a blur makes it larger. Both
    /// and the values are in the same pixels, those of the picture that is worked on, but
    /// counted from the corner of the layer or of the frame.
    pub covers: fn(&Values, Area) -> Area,
    /// The part of the input that is needed to work this area out.
    pub reads: fn(&Values, Area) -> Area,
    /// What to run, the last one giving the result. The values are in pixels of the picture.
    /// Nothing if the effect changes nothing with these values, whatever the picture is.
    pub passes: fn(&Values, &Picture) -> Vec<Pass>,
}

/// For [`Description::covers`] and [`Description::reads`] of an effect that looks at no other
/// pixel than its own.
pub fn same(_: &Values, area: Area) -> Area {
    area
}

/// An area with this much more on the left and right, and above and below.
pub fn grown(area: Area, by: [f64; 2]) -> Area {
    [
        area[0] - by[0],
        area[1] - by[1],
        area[2] + by[0],
        area[3] + by[1],
    ]
}

impl PartialEq for Description {
    fn eq(&self, other: &Description) -> bool {
        self.id == other.id
    }
}

impl Description {
    pub fn param(&self, id: &str) -> Option<&'static Param> {
        self.params.iter().find(|p| p.id == id)
    }

    /// The properties of a new effect on a layer of `size`.
    pub fn props(&self, size: [f64; 2]) -> PropGroup {
        let mut g = PropGroup::default();
        for p in self.params {
            let value = p.default_value(size);
            let prop = match p.kind {
                // Along a path, like a position.
                ParamKind::Point { .. } => Property::spatial(value),
                _ => Property::new(value),
            };
            g.insert(&[p.id.to_owned()], prop);
        }
        g
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::effect::is_kind;
    use std::collections::BTreeSet;

    #[test]
    fn descriptions_are_in_order() {
        let mut seen = BTreeSet::new();
        for d in ALL {
            assert!(is_kind(d.id) && !d.id.contains('.'), "{}", d.id);
            assert!(seen.insert(d.id), "{} is there twice", d.id);
            assert_eq!(find(d.id), Some(*d));
            let mut own = BTreeSet::new();
            for p in d.params {
                let what = format!("{}.{}", d.id, p.id);
                assert!(is_kind(p.id) && !p.id.contains('.'), "{what}");
                assert!(own.insert(p.id), "{what} is there twice");
                assert_eq!(p.default_value([4.0; 2]).kind(), p.value_kind(), "{what}");
                match p.kind {
                    ParamKind::Number {
                        default,
                        range: [a, b],
                        slider: [c, d],
                        ..
                    } => {
                        assert!(a.is_finite() && b.is_finite() && c < d, "{what}");
                        assert!(a <= c && d <= b && (a..=b).contains(&default), "{what}");
                    }
                    ParamKind::File => assert_eq!(p.id, mish_core::effect::FILE, "{what}"),
                    ParamKind::Layer if d.category != Category::Control => {
                        assert!(d.param(PLACE.id).is_some_and(|p| *p == PLACE), "{what}");
                        let all = d.params.iter().filter(|p| p.kind == ParamKind::Layer);
                        assert_eq!(all.count(), 1, "{what}");
                    }
                    ParamKind::Menu { default, items } => {
                        assert!((default as usize) < items.len(), "{what}");
                        let all: BTreeSet<_> = items.iter().collect();
                        assert_eq!(all.len(), items.len(), "{what}");
                    }
                    ParamKind::Choice { names, .. } => {
                        let names = d.param(names).map(|p| p.kind);
                        assert!(matches!(names, Some(ParamKind::Names { .. })), "{what}");
                    }
                    _ => {}
                }
            }
        }
        let order: Vec<_> = ALL.iter().map(|d| (d.category, d.id)).collect();
        assert!(order.is_sorted(), "{order:?}");
    }

    #[test]
    fn a_new_effect_has_all_its_parameters() {
        for d in ALL {
            let g = d.props([1920.0, 1080.0]);
            assert_eq!(g.0.len(), d.params.len());
            for (_, p) in g.walk() {
                mish_core::validate::property(p).expect("valid");
            }
        }
    }
}
