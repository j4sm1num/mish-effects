// SPDX-License-Identifier: GPL-3.0-only
//! Layers.

use crate::Id;
use crate::animator::Animator;
use crate::drawing::{Mask, Shape};
use crate::effect::Effect;
use crate::letters::Letters;
use crate::property::{PropGroup, Property, path};
use crate::time::Time;
use crate::value::Value;
use imbl::Vector;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LightType {
    Parallel,
    Spot,
    Point,
    Ambient,
}

/// What a layer shows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum LayerKind {
    Solid {
        color: [f64; 4],
        width: u32,
        height: u32,
    },
    Footage {
        item: Id,
    },
    Comp {
        item: Id,
    },
    Null,
    Shape,
    Text {
        text: String,
        /// What parts of it have for themselves. Added in schema 12.
        #[serde(default, skip_serializing_if = "Letters::is_empty")]
        letters: Letters,
    },
    Camera {
        two_node: bool,
    },
    Light {
        light: LightType,
    },
    Model {
        item: Id,
    },
}

impl LayerKind {
    /// The project item this layer uses as its source, if any.
    pub fn source_item(&self) -> Option<Id> {
        match self {
            LayerKind::Footage { item } | LayerKind::Comp { item } | LayerKind::Model { item } => {
                Some(*item)
            }
            _ => None,
        }
    }

    /// Layers with pixels (as opposed to null, camera and light).
    pub fn is_visual(&self) -> bool {
        !matches!(
            self,
            LayerKind::Null | LayerKind::Camera { .. } | LayerKind::Light { .. }
        )
    }
}

/// Layer switches.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Switch {
    Visible,
    Audio,
    Solo,
    Shy,
    Lock,
    Adjustment,
    ThreeD,
    Collapse,
    MotionBlur,
    Guide,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Switches {
    pub visible: bool,
    pub audio: bool,
    pub solo: bool,
    pub shy: bool,
    pub lock: bool,
    pub adjustment: bool,
    pub three_d: bool,
    pub collapse: bool,
    pub motion_blur: bool,
    pub guide: bool,
}

impl Default for Switches {
    fn default() -> Switches {
        Switches {
            visible: true,
            audio: true,
            solo: false,
            shy: false,
            lock: false,
            adjustment: false,
            three_d: false,
            collapse: false,
            motion_blur: false,
            guide: false,
        }
    }
}

impl Switches {
    pub fn get(&self, s: Switch) -> bool {
        match s {
            Switch::Visible => self.visible,
            Switch::Audio => self.audio,
            Switch::Solo => self.solo,
            Switch::Shy => self.shy,
            Switch::Lock => self.lock,
            Switch::Adjustment => self.adjustment,
            Switch::ThreeD => self.three_d,
            Switch::Collapse => self.collapse,
            Switch::MotionBlur => self.motion_blur,
            Switch::Guide => self.guide,
        }
    }

    pub fn set(&mut self, s: Switch, on: bool) {
        let f = match s {
            Switch::Visible => &mut self.visible,
            Switch::Audio => &mut self.audio,
            Switch::Solo => &mut self.solo,
            Switch::Shy => &mut self.shy,
            Switch::Lock => &mut self.lock,
            Switch::Adjustment => &mut self.adjustment,
            Switch::ThreeD => &mut self.three_d,
            Switch::Collapse => &mut self.collapse,
            Switch::MotionBlur => &mut self.motion_blur,
            Switch::Guide => &mut self.guide,
        };
        *f = on;
    }
}

/// Auto-orientation of a layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AutoOrient {
    #[default]
    Off,
    AlongPath,
}

/// How a layer combines with the layers below it.
///
/// The formulas are in `mish-render` (CPU reference and shader). Order follows the usual
/// grouping: normal, darken, lighten, contrast, inversion, component, matte.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BlendMode {
    #[default]
    Normal,
    Dissolve,
    DancingDissolve,
    Darken,
    Multiply,
    ColorBurn,
    ClassicColorBurn,
    LinearBurn,
    DarkerColor,
    Add,
    Lighten,
    Screen,
    ColorDodge,
    ClassicColorDodge,
    LinearDodge,
    LighterColor,
    Overlay,
    SoftLight,
    HardLight,
    LinearLight,
    VividLight,
    PinLight,
    HardMix,
    Difference,
    ClassicDifference,
    Exclusion,
    Subtract,
    Divide,
    Hue,
    Saturation,
    Color,
    Luminosity,
    StencilAlpha,
    StencilLuma,
    SilhouetteAlpha,
    SilhouetteLuma,
    AlphaAdd,
    LuminescentPremul,
}

impl BlendMode {
    pub const ALL: [BlendMode; 38] = [
        BlendMode::Normal,
        BlendMode::Dissolve,
        BlendMode::DancingDissolve,
        BlendMode::Darken,
        BlendMode::Multiply,
        BlendMode::ColorBurn,
        BlendMode::ClassicColorBurn,
        BlendMode::LinearBurn,
        BlendMode::DarkerColor,
        BlendMode::Add,
        BlendMode::Lighten,
        BlendMode::Screen,
        BlendMode::ColorDodge,
        BlendMode::ClassicColorDodge,
        BlendMode::LinearDodge,
        BlendMode::LighterColor,
        BlendMode::Overlay,
        BlendMode::SoftLight,
        BlendMode::HardLight,
        BlendMode::LinearLight,
        BlendMode::VividLight,
        BlendMode::PinLight,
        BlendMode::HardMix,
        BlendMode::Difference,
        BlendMode::ClassicDifference,
        BlendMode::Exclusion,
        BlendMode::Subtract,
        BlendMode::Divide,
        BlendMode::Hue,
        BlendMode::Saturation,
        BlendMode::Color,
        BlendMode::Luminosity,
        BlendMode::StencilAlpha,
        BlendMode::StencilLuma,
        BlendMode::SilhouetteAlpha,
        BlendMode::SilhouetteLuma,
        BlendMode::AlphaAdd,
        BlendMode::LuminescentPremul,
    ];

    /// Index used by the shader.
    pub fn index(self) -> u32 {
        BlendMode::ALL.iter().position(|m| *m == self).unwrap_or(0) as u32
    }
}

/// What a track matte takes from its source layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MatteMode {
    #[default]
    Alpha,
    AlphaInverted,
    Luma,
    LumaInverted,
}

/// A track matte: any layer of the same composition, above or below.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct TrackMatte {
    pub layer: Id,
    pub mode: MatteMode,
}

/// A marker on a layer or a composition.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    pub time: Time,
    pub duration: Time,
    pub comment: String,
    pub label: u8,
}

/// Time stretch as an exact fraction: 1/1 is 100 %, 2/1 is 200 % (slower),
/// -1/1 is a reversed layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Stretch {
    pub num: i32,
    pub den: u32,
}

impl Stretch {
    pub const NORMAL: Stretch = Stretch { num: 1, den: 1 };
    pub const REVERSED: Stretch = Stretch { num: -1, den: 1 };

    pub fn is_valid(&self) -> bool {
        // The smallest number has no opposite, which reversing takes.
        self.num != 0 && self.num != i32::MIN && self.den != 0
    }

    pub fn is_reversed(&self) -> bool {
        self.num < 0
    }
}

/// Property paths used by the model itself.
pub mod props {
    pub const TRANSFORM: &str = "transform";
    pub const ANCHOR: &str = "anchor_point";
    pub const POSITION: &str = "position";
    pub const POSITION_X: &str = "position_x";
    pub const POSITION_Y: &str = "position_y";
    pub const POSITION_Z: &str = "position_z";
    pub const SCALE: &str = "scale";
    pub const ORIENTATION: &str = "orientation";
    pub const ROTATION_X: &str = "rotation_x";
    pub const ROTATION_Y: &str = "rotation_y";
    pub const ROTATION_Z: &str = "rotation";
    pub const OPACITY: &str = "opacity";
    /// Time remap, in seconds of source time (f64 is allowed here).
    pub const TIME_REMAP: &str = "time_remap";
    /// The group of a layer's masks, each a group named by its id.
    pub const MASKS: &str = "masks";
    /// The group of a layer's effects, each a group named by its id.
    pub const EFFECTS: &str = "effects";
    /// The group of a text's animators and of their selectors, each a group named by its id.
    pub const ANIMATORS: &str = "animators";
    pub const OFFSET: &str = "offset";
    /// How soft a square selection is at its ends.
    pub const SMOOTHNESS: &str = "smoothness";
    /// How slowly the selection comes to its highest and its lowest, in percent.
    pub const EASE_HIGH: &str = "ease_high";
    pub const EASE_LOW: &str = "ease_low";
    pub const MAX_AMOUNT: &str = "max_amount";
    pub const MIN_AMOUNT: &str = "min_amount";
    pub const PATH: &str = "path";
    /// Width of the soft edge in x and y, half of it on each side of the path.
    pub const FEATHER: &str = "feather";
    pub const EXPANSION: &str = "expansion";
    /// The group of a shape layer's shapes, each a group named by its id.
    pub const SHAPES: &str = "shapes";
    pub const SIZE: &str = "size";
    pub const ROUNDNESS: &str = "roundness";
    pub const POINTS: &str = "points";
    pub const OUTER_RADIUS: &str = "outer_radius";
    pub const INNER_RADIUS: &str = "inner_radius";
    pub const OUTER_ROUNDNESS: &str = "outer_roundness";
    pub const INNER_ROUNDNESS: &str = "inner_roundness";
    pub const SKEW: &str = "skew";
    pub const SKEW_AXIS: &str = "skew_axis";
    pub const COLOR: &str = "color";
    pub const GRADIENT: &str = "gradient";
    pub const START: &str = "start";
    pub const END: &str = "end";
    pub const STROKE_WIDTH: &str = "stroke_width";
    pub const MITER_LIMIT: &str = "miter_limit";
    /// Length of the dashes; 0 is one line without gaps.
    pub const DASH: &str = "dash";
    pub const GAP: &str = "gap";
    pub const DASH_OFFSET: &str = "dash_offset";
    /// How much of a path a stroke gets thinner on at each end, how wide it is there, both in
    /// percent, and how smooth that is.
    pub const TAPER_START: &str = "taper_start";
    pub const TAPER_START_WIDTH: &str = "taper_start_width";
    pub const TAPER_START_EASE: &str = "taper_start_ease";
    pub const TAPER_END: &str = "taper_end";
    pub const TAPER_END_WIDTH: &str = "taper_end_width";
    pub const TAPER_END_EASE: &str = "taper_end_ease";
    pub const WAVE_AMOUNT: &str = "wave_amount";
    pub const WAVE_LENGTH: &str = "wave_length";
    pub const WAVE_PHASE: &str = "wave_phase";
    // Operations on paths. How much of the length, in percent, and an angle that moves it.
    pub const TRIM_START: &str = "trim_start";
    pub const TRIM_END: &str = "trim_end";
    pub const TRIM_OFFSET: &str = "trim_offset";
    pub const RADIUS: &str = "radius";
    pub const AMOUNT: &str = "amount";
    pub const WAVE_SIZE: &str = "wave_size";
    pub const RIDGES: &str = "ridges";
    pub const PUCKER: &str = "pucker";
    pub const ANGLE: &str = "angle";
    pub const CENTER: &str = "center";
    pub const DETAIL: &str = "detail";
    pub const WIGGLES: &str = "wiggles_per_second";
    pub const CORRELATION: &str = "correlation";
    pub const TIME_PHASE: &str = "temporal_phase";
    pub const SPACE_PHASE: &str = "spatial_phase";
    pub const SEED: &str = "seed";
    pub const COPIES: &str = "copies";
    pub const COPY_OFFSET: &str = "copy_offset";
    pub const START_OPACITY: &str = "start_opacity";
    pub const END_OPACITY: &str = "end_opacity";
    pub const AUDIO: &str = "audio";
    /// Left and right gain in decibels; 0 is unchanged.
    pub const AUDIO_LEVELS: &str = "audio_levels";
    /// Text layers: the group of their character properties.
    pub const TEXT: &str = "text";
    /// Size of the em in pixels.
    pub const FONT_SIZE: &str = "font_size";
    pub const FILL_COLOR: &str = "fill_color";
    /// Extra space between characters, thousandths of an em.
    pub const TRACKING: &str = "tracking";
    /// 0 left, 1 centre, 2 right.
    pub const JUSTIFY: &str = "justify";
    /// The font by name.
    pub const FONT: &str = "font";
    // The ones below are stored once they are changed; `text_default` has their defaults.
    /// Distance between baselines in pixels; 0 follows the size.
    pub const LEADING: &str = "leading";
    /// How far characters are raised, in pixels.
    pub const BASELINE_SHIFT: &str = "baseline_shift";
    /// A line along the edges of the characters, half of it on each side. There is none without
    /// a width, whose name is the one it has for shapes.
    pub const STROKE_COLOR: &str = "stroke_color";
    /// Its corners: 0 pointed, 1 round, 2 cut off.
    pub const STROKE_JOIN: &str = "stroke_join";
    /// 0 below the fill, 1 above it.
    pub const STROKE_ORDER: &str = "stroke_order";
    /// Width and height of the characters, percent.
    pub const CHAR_WIDTH: &str = "character_width";
    pub const CHAR_HEIGHT: &str = "character_height";
    /// Paragraph indents and the space around paragraphs, in pixels.
    pub const INDENT_LEFT: &str = "indent_left";
    pub const INDENT_RIGHT: &str = "indent_right";
    pub const INDENT_FIRST: &str = "indent_first";
    pub const SPACE_BEFORE: &str = "space_before";
    pub const SPACE_AFTER: &str = "space_after";
    /// Width and height of the box a text wraps in, in pixels. Without a width there is no box;
    /// without a height it is as high as the text.
    pub const BOX_SIZE: &str = "box_size";
    /// The top left corner of that box in the layer.
    pub const BOX_POSITION: &str = "box_position";
    // Added in schema 13.
    /// 0 as written, 1 small capitals for the small letters, 2 capitals for all.
    pub const LETTER_CASE: &str = "letter_case";
    /// 0 on the line, 1 above it, 2 below it, both smaller.
    pub const LETTER_POSITION: &str = "letter_position";
    /// Which of the features of the font are on or off, "ss01 liga=0".
    pub const FONT_FEATURES: &str = "font_features";
    // Added in schema 15.
    /// The text itself, for one that changes over time. It counts instead of the one that the
    /// layer has.
    pub const SOURCE_TEXT: &str = "source_text";
    /// 0 level lines, 1 lines that go down, the first one at the right.
    pub const WRITING: &str = "writing";
    /// How far from the ends of its path a text begins and ends, in pixels along it.
    pub const FIRST_MARGIN: &str = "first_margin";
    pub const LAST_MARGIN: &str = "last_margin";
    /// Before the tag of an axis of a variable font. Its property is a number that stands in
    /// for what the style of the font says.
    pub const AXIS: &str = "axis_";
}

/// The name of the property for an axis of a variable font.
pub fn axis_name(tag: &str) -> String {
    format!("{}{tag}", props::AXIS)
}

/// The tag of the axis that a property is for, if it is for one: four characters of ASCII.
pub fn axis_tag(name: &str) -> Option<&str> {
    let tag = name.strip_prefix(props::AXIS)?;
    let fits = tag.len() == 4 && tag.bytes().all(|b| b.is_ascii_graphic() || b == b' ');
    fits.then_some(tag)
}

/// The value a text layer has for a character or paragraph property it does not store. An axis
/// has none: there the style of the font counts.
pub fn text_default(name: &str) -> Option<Value> {
    Some(match name {
        props::FONT_SIZE => Value::Scalar(96.0),
        props::FILL_COLOR => Value::Color([1.0; 4]),
        props::STROKE_COLOR => Value::Color([0.0, 0.0, 0.0, 1.0]),
        props::JUSTIFY
        | props::STROKE_JOIN
        | props::STROKE_ORDER
        | props::LETTER_CASE
        | props::LETTER_POSITION
        | props::WRITING => Value::Enum(0),
        props::FONT_FEATURES => Value::Text(String::new()),
        props::CHAR_WIDTH | props::CHAR_HEIGHT => Value::Scalar(100.0),
        props::TRACKING
        | props::LEADING
        | props::BASELINE_SHIFT
        | props::STROKE_WIDTH
        | props::INDENT_LEFT
        | props::INDENT_RIGHT
        | props::INDENT_FIRST
        | props::SPACE_BEFORE
        | props::SPACE_AFTER
        | props::FIRST_MARGIN
        | props::LAST_MARGIN => Value::Scalar(0.0),
        props::BOX_SIZE | props::BOX_POSITION => Value::Vec2([0.0; 2]),
        _ => return None,
    })
}

/// The path that the lines of a text go along: that of one of the masks of its layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextPath {
    /// If the layer does not have it any more, the text is straight.
    pub mask: Id,
    /// From the end of the path to its start, and so on its other side.
    pub reversed: bool,
    /// The letters do not turn with the path.
    pub upright: bool,
    /// The letters are spread over all of the path.
    pub spread: bool,
}

impl TextPath {
    pub fn new(mask: Id) -> TextPath {
        TextPath {
            mask,
            reversed: false,
            upright: false,
            spread: false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Layer {
    pub name: String,
    pub kind: LayerKind,
    pub parent: Option<Id>,
    /// Visible range in composition time, `in_point <= out_point`.
    pub in_point: Time,
    pub out_point: Time,
    /// Composition time at which source time 0 plays (before stretch).
    pub start_time: Time,
    pub stretch: Stretch,
    pub switches: Switches,
    /// Label color index (0 = none).
    pub label: u8,
    pub markers: Vector<Marker>,
    /// Position is stored as three scalar properties instead of one vector.
    pub position_separated: bool,
    pub auto_orient: AutoOrient,
    // Fields below were added in schema 2; older files get the defaults.
    #[serde(default)]
    pub blend_mode: BlendMode,
    #[serde(default)]
    pub track_matte: Option<TrackMatte>,
    /// Draw only where the layers below are opaque, keeping their alpha.
    #[serde(default)]
    pub preserve_transparency: bool,
    // Added in schema 5.
    /// From the top; each joins those above it.
    #[serde(default, skip_serializing_if = "Vector::is_empty")]
    pub masks: Vector<Mask>,
    /// What a shape layer shows, the topmost first.
    #[serde(default, skip_serializing_if = "Vector::is_empty")]
    pub shapes: Vector<Shape>,
    // Added in schema 9.
    /// From the top, in the order they are applied.
    #[serde(default, skip_serializing_if = "Vector::is_empty")]
    pub effects: Vector<Effect>,
    // Added in schema 14.
    /// Of a text, from the top, in the order they are applied.
    #[serde(default, skip_serializing_if = "Vector::is_empty")]
    pub animators: Vector<Animator>,
    // Added in schema 15.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_path: Option<TextPath>,
    pub props: PropGroup,
}

impl Layer {
    /// A new text layer: the text, set in `font` at `size` pixels, white, left aligned,
    /// with its character properties ready to animate.
    pub fn text(
        name: impl Into<String>,
        text: &str,
        font: &str,
        size: f64,
        in_point: Time,
        out_point: Time,
    ) -> Layer {
        let mut l = Layer::new(
            name,
            LayerKind::Text {
                text: text.to_owned(),
                letters: Letters::default(),
            },
            in_point,
            out_point,
        );
        let t = |n: &str| path(&[props::TEXT, n]);
        l.props
            .insert(&t(props::FONT_SIZE), Property::new(Value::Scalar(size)));
        l.props
            .insert(&t(props::FILL_COLOR), Property::new(Value::Color([1.0; 4])));
        l.props
            .insert(&t(props::TRACKING), Property::new(Value::Scalar(0.0)));
        l.props
            .insert(&t(props::JUSTIFY), Property::new(Value::Enum(0)));
        l.props
            .insert(&t(props::FONT), Property::new(Value::Text(font.to_owned())));
        l
    }

    /// A new layer with the standard transform properties, spanning `in_point..out_point`.
    pub fn new(name: impl Into<String>, kind: LayerKind, in_point: Time, out_point: Time) -> Layer {
        let mut props = PropGroup::default();
        let t = |name: &str| path(&[props::TRANSFORM, name]);
        props.insert(&t(props::ANCHOR), Property::spatial(Value::Vec3([0.0; 3])));
        props.insert(
            &t(props::POSITION),
            Property::spatial(Value::Vec3([0.0; 3])),
        );
        props.insert(&t(props::SCALE), Property::new(Value::Vec3([100.0; 3])));
        props.insert(&t(props::ORIENTATION), Property::new(Value::Vec3([0.0; 3])));
        props.insert(&t(props::ROTATION_X), Property::new(Value::Scalar(0.0)));
        props.insert(&t(props::ROTATION_Y), Property::new(Value::Scalar(0.0)));
        props.insert(&t(props::ROTATION_Z), Property::new(Value::Scalar(0.0)));
        props.insert(&t(props::OPACITY), Property::new(Value::Scalar(100.0)));
        Layer {
            name: name.into(),
            kind,
            parent: None,
            in_point,
            out_point,
            start_time: in_point,
            stretch: Stretch::NORMAL,
            switches: Switches::default(),
            label: 0,
            markers: Vector::new(),
            position_separated: false,
            auto_orient: AutoOrient::Off,
            blend_mode: BlendMode::Normal,
            track_matte: None,
            preserve_transparency: false,
            masks: Vector::new(),
            shapes: Vector::new(),
            effects: Vector::new(),
            animators: Vector::new(),
            text_path: None,
            props,
        }
    }

    /// Adds the Audio group (Audio Levels at 0 dB) to a layer with sound.
    pub fn with_audio(mut self) -> Layer {
        self.props.insert(
            &path(&[props::AUDIO, props::AUDIO_LEVELS]),
            Property::new(Value::Vec2([0.0, 0.0])),
        );
        self
    }

    pub fn time_remap_enabled(&self) -> bool {
        self.props.get(&path(&[props::TIME_REMAP])).is_some()
    }
}
