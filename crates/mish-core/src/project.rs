// SPDX-License-Identifier: GPL-3.0-only
//! Project, items, compositions.

use crate::Id;
use crate::layer::{Layer, LayerKind, Marker};
use crate::time::{FrameRate, Time};
use imbl::{OrdMap, Vector};
use serde::{Deserialize, Serialize};

/// Largest composition side, in pixels.
pub const MAX_COMP_SIDE: u32 = 30_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct CompSettings {
    pub width: u32,
    pub height: u32,
    /// Pixel aspect ratio as a fraction (1/1 square).
    pub pixel_aspect: [u32; 2],
    pub frame_rate: FrameRate,
    pub duration: Time,
    /// Time shown for the first frame (start timecode).
    pub start_time: Time,
    /// Background color, non-linear RGB 0..1.
    pub background: [f64; 3],
    /// Added in schema 2.
    #[serde(default)]
    pub motion_blur: MotionBlur,
}

/// Composition motion blur. Layers blur only when their own switch is on as well.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct MotionBlur {
    pub enabled: bool,
    /// Degrees; 360 is a shutter open for the whole frame. 0..=720.
    pub shutter_angle: f64,
    /// Degrees relative to the frame start. -360..=360.
    pub shutter_phase: f64,
    /// Samples per frame. 2..=64.
    pub samples: u32,
}

impl Default for MotionBlur {
    fn default() -> MotionBlur {
        MotionBlur {
            enabled: false,
            shutter_angle: 180.0,
            shutter_phase: -90.0,
            samples: 16,
        }
    }
}

impl MotionBlur {
    pub fn is_valid(&self) -> bool {
        (0.0..=720.0).contains(&self.shutter_angle)
            && (-360.0..=360.0).contains(&self.shutter_phase)
            && (2..=64).contains(&self.samples)
    }
}

/// How wide a pixel is for its height.
fn pixel_ratio([w, h]: [u32; 2]) -> f64 {
    if w == 0 || h == 0 {
        1.0
    } else {
        f64::from(w) / f64::from(h)
    }
}

impl CompSettings {
    /// How wide a pixel is for its height: 1 for square ones.
    pub fn pixel_ratio(&self) -> f64 {
        pixel_ratio(self.pixel_aspect)
    }

    /// The number of the first frame, as the start timecode says.
    pub fn first_frame(&self) -> i64 {
        self.frame_rate.time_to_frame(self.start_time)
    }

    pub fn is_valid(&self) -> bool {
        (1..=MAX_COMP_SIDE).contains(&self.width)
            && (1..=MAX_COMP_SIDE).contains(&self.height)
            && self.pixel_aspect[0] > 0
            && self.pixel_aspect[1] > 0
            && self.duration > Time::ZERO
            && self.background.iter().all(|v| v.is_finite())
            && self.motion_blur.is_valid()
    }

    pub fn duration_frames(&self) -> i64 {
        self.frame_rate.time_to_frame(self.duration)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Comp {
    pub settings: CompSettings,
    pub layers: OrdMap<Id, Layer>,
    /// Stacking order, top layer first.
    pub order: Vector<Id>,
    pub markers: Vector<Marker>,
    pub work_area: [Time; 2],
    /// Guides in the viewer, saved with the composition (schema 4).
    #[serde(default, skip_serializing_if = "Vector::is_empty")]
    pub guides: Vector<Guide>,
}

/// A guide line across the composition, at a position in composition pixels.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Guide {
    /// A vertical line at x, or else a horizontal one at y.
    pub vertical: bool,
    pub position: f64,
}

impl Comp {
    pub fn new(settings: CompSettings) -> Comp {
        let work_area = [Time::ZERO, settings.duration];
        Comp {
            settings,
            layers: OrdMap::new(),
            order: Vector::new(),
            markers: Vector::new(),
            work_area,
            guides: Vector::new(),
        }
    }

    /// Layers top to bottom.
    pub fn layers_in_order(&self) -> impl Iterator<Item = (Id, &Layer)> {
        self.order
            .iter()
            .filter_map(|id| self.layers.get(id).map(|l| (*id, l)))
    }

    /// Ids of compositions this composition uses directly through comp layers.
    pub fn nested_comps(&self) -> impl Iterator<Item = Id> + '_ {
        self.layers.values().filter_map(|l| match l.kind {
            LayerKind::Comp { item } => Some(item),
            _ => None,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AlphaMode {
    #[default]
    Straight,
    Premultiplied,
    Ignore,
}

/// How a footage file is interpreted.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Footage {
    /// Path to the file. Absolute in memory; the file format stores it relative to the project.
    pub path: String,
    /// Image sequence: first and last frame number, otherwise a single file or a movie.
    pub sequence: Option<[u32; 2]>,
    /// Overrides the frame rate from the file.
    pub frame_rate: Option<FrameRate>,
    pub alpha: AlphaMode,
    pub pixel_aspect: [u32; 2],
    /// OCIO color space name; `None` means "from file or project default".
    pub color_space: Option<String>,
    /// How many times the footage plays (1 = once).
    pub loops: u32,
    pub proxy: Option<String>,
    // Fields below were added in schema 3; older files get the defaults.
    /// Render from `proxy` instead of `path`.
    #[serde(default)]
    pub use_proxy: bool,
    /// Interlaced footage: play each field as a picture of its own.
    #[serde(default)]
    pub fields: FieldMode,
    /// What the file held when it was imported. Keeps size and duration known while the
    /// file is missing, and scales a smaller proxy up to the original size.
    #[serde(default)]
    pub meta: Option<FootageMeta>,
}

/// Field separation for interlaced footage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldMode {
    #[default]
    Off,
    UpperFirst,
    LowerFirst,
}

/// Facts about a footage file, recorded at import.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct FootageMeta {
    /// Picture size as displayed (after rotation); 0 × 0 for audio only.
    pub width: u32,
    pub height: u32,
    /// Frames in the file; 1 for a still.
    pub frames: u64,
    /// The file's own frame rate.
    pub frame_rate: FrameRate,
    pub duration: Time,
    pub has_video: bool,
    pub has_audio: bool,
    pub still: bool,
}

impl Footage {
    /// How wide a pixel is for its height: 1 for square ones.
    pub fn pixel_ratio(&self) -> f64 {
        pixel_ratio(self.pixel_aspect)
    }

    /// How long it plays, at the rate and as many times as is set. None for stills, and if
    /// it is not known.
    pub fn length(&self) -> Option<Time> {
        let m = self.meta.as_ref().filter(|m| !m.still)?;
        let once = match self.frame_rate {
            Some(r) if m.has_video && m.frames > 0 => {
                let flicks = crate::time::FLICKS_PER_SECOND as f64;
                (m.frames as f64 / r.as_f64() * flicks).round() as i64
            }
            _ => m.duration.0,
        };
        let all = Time(once.saturating_mul(i64::from(self.loops.max(1)))).min(Time::MAX);
        (all > Time::ZERO).then_some(all)
    }

    pub fn file(path: impl Into<String>) -> Footage {
        Footage {
            path: path.into(),
            sequence: None,
            frame_rate: None,
            alpha: AlphaMode::Straight,
            pixel_aspect: [1, 1],
            color_space: None,
            loops: 1,
            proxy: None,
            use_proxy: false,
            fields: FieldMode::Off,
            meta: None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ItemKind {
    Folder,
    Footage(Footage),
    Comp(Comp),
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Item {
    pub name: String,
    /// Containing folder; `None` is the project root.
    pub parent: Option<Id>,
    pub kind: ItemKind,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BitDepth {
    #[default]
    Eight,
    Sixteen,
    ThirtyTwo,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct ProjectSettings {
    pub bit_depth: BitDepth,
    /// OCIO working space; `None` means unmanaged (classic) color.
    pub working_space: Option<String>,
    pub linear_blending: bool,
}

/// The whole project. Cheap to clone: all collections share structure.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Project {
    /// The next id to hand out. Commands carry their ids, so replaying them is deterministic.
    pub next_id: u64,
    pub settings: ProjectSettings,
    pub items: OrdMap<Id, Item>,
}

impl Project {
    pub fn new() -> Project {
        Project {
            next_id: 1,
            ..Default::default()
        }
    }

    /// An id that no item or layer uses yet. Pass it in a command.
    pub fn peek_id(&self) -> Id {
        Id(self.next_id)
    }

    pub fn comp(&self, id: Id) -> Option<&Comp> {
        match &self.items.get(&id)?.kind {
            ItemKind::Comp(c) => Some(c),
            _ => None,
        }
    }

    pub fn comps(&self) -> impl Iterator<Item = (Id, &Item, &Comp)> {
        self.items.iter().filter_map(|(id, it)| match &it.kind {
            ItemKind::Comp(c) => Some((*id, it, c)),
            _ => None,
        })
    }

    /// Find a composition by id ("12") or by name.
    pub fn find_comp(&self, key: &str) -> Option<(Id, &Item, &Comp)> {
        let by_id = key.parse::<u64>().ok().map(Id);
        self.comps()
            .find(|(id, _, _)| Some(*id) == by_id)
            .or_else(|| self.comps().find(|(_, it, _)| it.name == key))
    }

    /// True if `id` is used anywhere: an item, or a layer in any composition.
    pub fn id_in_use(&self, id: Id) -> bool {
        self.items.contains_key(&id) || self.comps().any(|(_, _, c)| c.layers.contains_key(&id))
    }

    /// True if composition `from` contains `target` through any chain of comp layers.
    pub fn comp_reaches(&self, from: Id, target: Id) -> bool {
        let mut stack = vec![from];
        let mut seen = std::collections::BTreeSet::new();
        while let Some(c) = stack.pop() {
            if c == target {
                return true;
            }
            if seen.insert(c)
                && let Some(comp) = self.comp(c)
            {
                stack.extend(comp.nested_comps());
            }
        }
        false
    }

    /// True if any layer in any composition uses item `id` as its source.
    pub fn item_is_used(&self, id: Id) -> bool {
        self.comps()
            .any(|(_, _, c)| c.layers.values().any(|l| l.kind.source_item() == Some(id)))
    }
}
