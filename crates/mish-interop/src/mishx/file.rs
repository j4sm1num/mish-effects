// SPDX-License-Identifier: GPL-3.0-only
//! The lines of a `.mishx` file, under the names that `mish-export.jsx` gives them.
//!
//! A name that is not here is an error: whatever the script writes somebody reads.

use serde::Deserialize;
use serde_json::Value as Json;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Line {
    Mishx(Head),
    Folder(Folder),
    Footage(Box<Footage>),
    Comp(Box<Comp>),
    Layer(Box<Layer>),
    Failed(Failed),
    End(End),
}

/// The project.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct Head {
    pub format: u32,
    /// Of the program that wrote it, and its language.
    pub version: String,
    pub language: String,
    pub name: String,
    /// Where the project was, empty if it was never saved.
    pub folder: String,
    pub bits_per_channel: u32,
    pub linear_blending: bool,
    /// The name of a colour profile, or nothing.
    pub working_space: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct Folder {
    pub id: i64,
    pub name: String,
    pub comment: String,
    pub parent: Option<i64>,
}

/// A file, a solid, which has a colour, or a placeholder, which has neither.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct Footage {
    pub id: i64,
    pub name: String,
    pub comment: String,
    pub parent: Option<i64>,
    pub width: u32,
    pub height: u32,
    pub pixel_aspect: f64,
    /// In seconds, as it is played.
    pub duration: f64,
    pub frame_rate: f64,
    pub has_video: bool,
    pub has_audio: bool,
    pub use_proxy: bool,
    pub color: Option<[f64; 3]>,
    pub file: Option<String>,
    pub proxy: Option<String>,
    pub is_still: bool,
    pub has_alpha: bool,
    pub invert_alpha: bool,
    pub premul_color: [f64; 3],
    /// 0 if its own rate counts.
    pub conform_frame_rate: f64,
    #[serde(rename = "loop")]
    pub loops: u32,
    pub alpha_mode: String,
    pub fields: String,
    pub pulldown: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct Comp {
    pub id: i64,
    pub name: String,
    pub comment: String,
    pub parent: Option<i64>,
    pub width: u32,
    pub height: u32,
    pub pixel_aspect: f64,
    pub frame_duration: f64,
    pub duration: f64,
    pub display_start_time: f64,
    pub bg_color: [f64; 3],
    pub motion_blur: bool,
    pub shutter_angle: f64,
    pub shutter_phase: f64,
    pub motion_blur_samples_per_frame: u32,
    pub work_area_start: f64,
    pub work_area_duration: f64,
    pub frame_blending: bool,
    pub preserve_nested_frame_rate: bool,
    pub use_proxy: bool,
    pub num_layers: usize,
    pub marker: Option<Node>,
    pub guides: Vec<Guide>,
}

#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Guide {
    pub vertical: bool,
    pub percent: bool,
    /// Counted from the right or the bottom.
    pub from_end: bool,
    pub position: f64,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct Layer {
    pub comp: i64,
    /// Its place in the composition, from 1. By it other layers name it.
    pub index: usize,
    pub name: String,
    pub match_name: String,
    /// It can be seen, or looked through: anything but sound alone.
    pub has_video: bool,
    pub enabled: bool,
    pub audio_enabled: bool,
    pub solo: bool,
    pub shy: bool,
    pub locked: bool,
    pub label: u8,
    pub comment: String,
    pub in_point: f64,
    pub out_point: f64,
    pub start_time: f64,
    /// Percent.
    pub stretch: f64,
    pub null_layer: bool,
    pub adjustment_layer: bool,
    pub three_d_layer: bool,
    pub motion_blur: bool,
    pub collapse_transformation: bool,
    pub guide_layer: bool,
    pub effects_active: bool,
    pub preserve_transparency: bool,
    pub time_remap_enabled: bool,
    pub auto_orient: String,
    pub parent: Option<usize>,
    pub light_type: Option<String>,
    pub blending_mode: String,
    pub frame_blending: String,
    pub quality: String,
    pub source: Option<i64>,
    pub matte: Option<Matte>,
    pub marker: Option<Node>,
    pub of: Vec<Node>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Matte {
    pub layer: usize,
    #[serde(rename = "type")]
    pub kind: String,
}

/// A property, or a group of them.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct Node {
    /// Its name that never changes and is the same in every language.
    #[serde(rename = "match")]
    pub id: String,
    /// The one that is shown there.
    pub name: String,
    /// Somebody has changed it.
    pub changed: bool,
    /// Why the script could not read it.
    pub error: Option<String>,
    // Of a group.
    pub of: Option<Vec<Node>>,
    pub off: bool,
    pub mask: Option<Mask>,
    // Of a property.
    pub kind: String,
    /// A position whose dimensions are properties of their own.
    pub separated: bool,
    pub value: Json,
    pub keys: Vec<Key>,
    /// What that program makes of the keyframes at some times.
    pub seen: Vec<(f64, Json)>,
    pub expression: Option<String>,
    pub expression_enabled: bool,
}

/// What a mask has that is no property.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct Mask {
    pub mode: String,
    pub inverted: bool,
    pub locked: bool,
    pub falloff: String,
    pub motion_blur: String,
}

#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
pub struct Key {
    /// In seconds of the composition, like all times of a layer.
    pub time: f64,
    pub value: Json,
    pub incoming: String,
    pub outgoing: String,
    /// Speed and influence, for each dimension or for all at once.
    pub ease_in: Vec<[Option<f64>; 2]>,
    pub ease_out: Vec<[Option<f64>; 2]>,
    pub continuous: bool,
    pub tangent_in: Vec<f64>,
    pub tangent_out: Vec<f64>,
    pub roving: bool,
}

/// Something the script could not read.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Failed {
    pub at: String,
    pub why: String,
}

/// How many items and layers there were, those that could not be read as well.
#[derive(Clone, Copy, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct End {
    pub items: usize,
    pub layers: usize,
}
