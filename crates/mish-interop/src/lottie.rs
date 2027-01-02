// SPDX-License-Identifier: GPL-3.0-only
//! Lottie animations, the JSON files that web pages and phones play.
//!
//! The format is close to what a project is made of: layers with a transform, masks and a matte,
//! shape layers with groups, paths, paint and operations, and compositions in each other. So a
//! file becomes a composition with the same layers and the same keyframes. Its times are frames
//! of the composition, also for the keyframes of a layer that begins later or is stretched; here
//! they are times of the layer.
//!
//! What a player draws differently from what the numbers mean here is brought in line with
//! lottie-web, which the group behind the format takes for its reference: see [`shapes`]. What
//! has no counterpart is listed in [`Drawing::left_out`].

mod effects;
mod keys;
mod layers;
pub mod save;
mod shapes;
#[cfg(test)]
mod tests;
mod texts;

use crate::svg::{
    Drawing, Error, LeftOut, MAX_BYTES, Names, Picture, What, after, clean, numbered,
};
use keys::Clock;
use mish_core::layer::{Marker, TrackMatte};
use mish_core::project::{CompSettings, MAX_COMP_SIDE, MotionBlur};
use mish_core::{Command, Id, Layer, LayerKind, LayerRef, Time};
use serde_json::Value as Json;
use std::collections::{BTreeMap, HashMap};

/// Compositions in each other, at most.
const MAX_DEPTH: usize = 32;
/// Layers of a file, at most.
const MAX_LAYERS: usize = crate::psd::MAX_LAYERS;
/// Frames of a file, at most.
const MAX_FRAMES: f64 = 1e7;

/// An animation as compositions. Ids count from that of the first one.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Film {
    /// The whole first.
    scenes: Vec<Scene>,
}

#[derive(Clone, Debug, PartialEq)]
struct Scene {
    id: Id,
    name: String,
    settings: CompSettings,
    markers: Vec<Marker>,
    /// The topmost first.
    layers: Vec<(Id, Layer)>,
}

impl Film {
    /// What puts it into a project, once its folder and its pictures are there.
    pub fn commands(
        &self,
        comp: Id,
        name: &str,
        [parent, inside]: [Option<Id>; 2],
        blur: MotionBlur,
        there: &[Id],
    ) -> Vec<Command> {
        let mut out = Vec::new();
        for s in &self.scenes {
            let main = s.id == Id(0);
            out.push(Command::AddComp {
                id: after(comp, s.id),
                name: if main { clean(name) } else { s.name.clone() },
                parent: if main { parent } else { inside },
                settings: CompSettings {
                    motion_blur: blur,
                    ..s.settings.clone()
                },
            });
        }
        // Those that are shown have to be whole before those that show them.
        for s in self.scenes.iter().rev() {
            let of = after(comp, s.id);
            let mut later = Vec::new();
            for (index, (id, l)) in s.layers.iter().enumerate() {
                let id = after(comp, *id);
                let at = LayerRef {
                    comp: of,
                    layer: id,
                };
                let mut l = moved(l, comp);
                if let LayerKind::Footage { item } = l.kind
                    && !there.contains(&item)
                {
                    l.kind = LayerKind::Null;
                }
                // These may name layers that are not there yet.
                if let Some(parent) = l.parent.take() {
                    later.push(Command::SetParent {
                        at,
                        parent: Some(parent),
                    });
                }
                if let Some(matte) = l.track_matte.take() {
                    later.push(Command::SetTrackMatte {
                        at,
                        matte: Some(matte),
                    });
                }
                out.push(Command::AddLayer {
                    comp: of,
                    id,
                    index,
                    layer: Box::new(l),
                });
            }
            out.append(&mut later);
            if !s.markers.is_empty() {
                out.push(Command::SetCompMarkers {
                    comp: of,
                    markers: s.markers.clone(),
                });
            }
        }
        out
    }
}

/// The layer with all ids in it counted from `comp`.
fn moved(l: &Layer, comp: Id) -> Layer {
    let mut out = l.clone();
    let on = |id: Id| after(comp, id);
    match &mut out.kind {
        LayerKind::Comp { item } | LayerKind::Footage { item } => *item = on(*item),
        _ => {}
    }
    out.parent = l.parent.map(on);
    out.track_matte = l.track_matte.map(|m| TrackMatte {
        layer: on(m.layer),
        ..m
    });
    out.shapes = l.shapes.iter().map(|s| numbered(s, comp)).collect();
    for m in &mut out.masks {
        m.id = on(m.id);
    }
    for e in &mut out.effects {
        e.id = on(e.id);
    }
    out.props = Default::default();
    for (mut path, p) in l.props.walk() {
        // `shapes.<id>.<name>`.
        if path.len() > 2
            && let Some(id) = path.get_mut(1)
            && let Ok(own) = id.parse()
        {
            *id = on(Id(own)).0.to_string();
        }
        out.props.insert(&path, p.clone());
    }
    out
}

/// Whether a file may be an animation: nothing else that is read here begins like this.
pub fn is_lottie(data: &[u8]) -> bool {
    let data = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data);
    data.iter().find(|b| !b.is_ascii_whitespace()) == Some(&b'{')
}

/// A file while it is read.
struct Reader<'a> {
    names: &'a Names<'a>,
    clock: Clock,
    assets: HashMap<&'a str, &'a Json>,
    slots: Option<&'a Json>,
    fonts: HashMap<&'a str, &'a Json>,
    scenes: Vec<Scene>,
    /// The compositions that are there, and those that are being made, by the names of their
    /// assets.
    known: HashMap<&'a str, Option<Id>>,
    /// Pictures by the names of their assets, with their sizes.
    shown: HashMap<&'a str, Option<(Id, [u32; 2])>>,
    pictures: Vec<Picture>,
    left_out: BTreeMap<What, (usize, String)>,
    next: u64,
    layers: usize,
    shapes: usize,
}

impl Reader<'_> {
    fn id(&mut self) -> Id {
        self.next += 1;
        Id(self.next - 1)
    }

    fn note(&mut self, what: What, at: &str) {
        let (times, _) = self
            .left_out
            .entry(what)
            .or_insert_with(|| (0, at.to_owned()));
        *times += 1;
    }
}

/// A number with this name.
fn number(of: &Json, name: &str) -> Option<f64> {
    of.get(name).and_then(Json::as_f64)
}

/// Whether something is switched on, which files say in two ways.
fn is_on(of: &Json, name: &str) -> bool {
    match of.get(name) {
        Some(Json::Bool(on)) => *on,
        Some(v) => v.as_f64().is_some_and(|v| v != 0.0),
        None => false,
    }
}

fn list<'a>(of: &'a Json, name: &str) -> &'a [Json] {
    let all = of.get(name).and_then(Json::as_array);
    all.map_or(&[], Vec::as_slice)
}

fn text<'a>(of: &'a Json, name: &str) -> &'a str {
    of.get(name).and_then(Json::as_str).unwrap_or_default()
}

/// A side of a composition.
fn side(v: f64) -> u32 {
    (v.ceil() as u32).clamp(1, MAX_COMP_SIDE)
}

/// Read an animation.
pub fn read(data: &[u8], names: &Names<'_>) -> Result<Drawing, Error> {
    if data.len() > MAX_BYTES {
        return Err(Error::TooLarge(MAX_BYTES));
    }
    let data = data.strip_prefix(b"\xef\xbb\xbf").unwrap_or(data);
    let file: Json = serde_json::from_slice(data).map_err(|e| Error::NotLottie(e.to_string()))?;
    if !file.get("layers").is_some_and(Json::is_array) {
        return Err(Error::NotLottie("it has no layers".to_owned()));
    }
    let size = ["w", "h"].map(|n| number(&file, n).unwrap_or(0.0));
    if !size.iter().all(|s| *s > 0.0) {
        return Err(Error::NoSize);
    }
    if size.iter().any(|s| *s > f64::from(MAX_COMP_SIDE)) {
        return Err(Error::TooWide);
    }
    let odd = |what: &str| Error::NotLottie(what.to_owned());
    let rate = number(&file, "fr").filter(|r| (0.01..=1000.0).contains(r));
    let clock = Clock::new(rate.ok_or_else(|| odd("it has no frame rate"))?);
    let [first, end] = ["ip", "op"].map(|n| number(&file, n).unwrap_or(0.0));
    if end - first > MAX_FRAMES || first.abs() > MAX_FRAMES || end <= first {
        return Err(odd("it has no length"));
    }
    let mut r = Reader {
        names,
        clock,
        assets: by_name(list(&file, "assets"), "id"),
        slots: file.get("slots"),
        fonts: file
            .get("fonts")
            .map(|f| by_name(list(f, "list"), "fName"))
            .unwrap_or_default(),
        scenes: Vec::new(),
        known: HashMap::new(),
        shown: HashMap::new(),
        pictures: Vec::new(),
        left_out: BTreeMap::new(),
        // That of the whole is 0.
        next: 1,
        layers: 0,
        shapes: 0,
    };
    let settings = r.settings(size.map(side), end - first, [1.0; 3]);
    let markers = list(&file, "markers").iter().filter_map(|m| {
        let at = number(m, "tm")?;
        let long = number(m, "dr").unwrap_or(0.0).max(0.0);
        let said: String = text(m, "cm").chars().filter(|c| *c != '\0').collect();
        Some(Marker {
            time: r.clock.time(at - first),
            duration: r.clock.time(long),
            comment: said.chars().take(10_000).collect(),
            label: 0,
        })
    });
    let markers = markers.collect();
    r.scenes.push(Scene {
        id: Id(0),
        name: String::new(),
        settings,
        markers,
        layers: Vec::new(),
    });
    let layers = r.scene(list(&file, "layers"), first, 0)?;
    if layers.is_empty() {
        return Err(Error::Empty);
    }
    r.scenes[0].layers = layers;
    let parts = r.scenes.len() > 1 || !r.pictures.is_empty();
    let folder = parts.then(|| {
        let name = format!("{} – {}", names.layer, names.parts);
        (r.id(), clean(&name))
    });
    let left_out = r.left_out.into_iter();
    let left_out = left_out.map(|(what, (times, at))| LeftOut { what, times, at });
    Ok(Drawing {
        size,
        layers: Vec::new(),
        sheets: Vec::new(),
        pictures: r.pictures,
        left_out: left_out.collect(),
        folder,
        ids: r.next,
        film: Some(Film { scenes: r.scenes }),
    })
}

/// The first of each name.
fn by_name<'a>(all: &'a [Json], name: &str) -> HashMap<&'a str, &'a Json> {
    let mut out = HashMap::new();
    for a in all {
        if let Some(id) = a.get(name).and_then(Json::as_str) {
            out.entry(id).or_insert(a);
        }
    }
    out
}

impl Reader<'_> {
    fn settings(
        &self,
        [width, height]: [u32; 2],
        frames: f64,
        background: [f64; 3],
    ) -> CompSettings {
        CompSettings {
            width,
            height,
            pixel_aspect: [1, 1],
            frame_rate: self.clock.rate,
            duration: self.clock.time(frames.ceil().clamp(1.0, MAX_FRAMES)),
            start_time: Time::ZERO,
            background,
            motion_blur: MotionBlur::default(),
        }
    }
}
