// SPDX-License-Identifier: GPL-3.0-only
//! Layers, with their place, masks and time, and what they show.

use super::keys::{self, Times, scalar, three};
use super::shapes::On;
use super::{MAX_DEPTH, MAX_LAYERS, Reader, Scene, is_on, list, number, side, text};
use crate::svg::{Error, Picture, What, clean};
use mish_anim::ops::stretch_of;
use mish_core::drawing::{Mask, MaskMode};
use mish_core::layer::{AutoOrient, BlendMode, MatteMode, TrackMatte, props};
use mish_core::project::MAX_COMP_SIDE;
use mish_core::property::path;
use mish_core::{Id, Interp, Keyframe, Layer, LayerKind, Property, Time, Value};
use serde_json::Value as Json;
use std::collections::HashMap;
use std::sync::Arc;

pub(super) const MODES: [BlendMode; 18] = [
    BlendMode::Normal,
    BlendMode::Multiply,
    BlendMode::Screen,
    BlendMode::Overlay,
    BlendMode::Darken,
    BlendMode::Lighten,
    BlendMode::ColorDodge,
    BlendMode::ColorBurn,
    BlendMode::HardLight,
    BlendMode::SoftLight,
    BlendMode::Difference,
    BlendMode::Exclusion,
    BlendMode::Hue,
    BlendMode::Saturation,
    BlendMode::Color,
    BlendMode::Luminosity,
    BlendMode::Add,
    BlendMode::HardMix,
];

/// The number of a blending mode in a file.
pub(super) fn mode(n: f64) -> Option<BlendMode> {
    MODES.get(n as usize).copied()
}

fn transform(name: &str) -> Vec<String> {
    path(&[props::TRANSFORM, name])
}

/// "#1a2b3c", or "#12b" for short.
fn hex(v: &str) -> Option<[f64; 3]> {
    let v = v.strip_prefix('#')?;
    let digits: Vec<u32> = v.chars().map(|c| c.to_digit(16)).collect::<Option<_>>()?;
    let of = |i: usize| match digits.len() {
        3 => digits[i] * 17,
        _ => digits[2 * i] * 16 + digits[2 * i + 1],
    };
    matches!(digits.len(), 3 | 6 | 8).then(|| [0, 1, 2].map(|i| f64::from(of(i)) / 255.0))
}

/// What is written in an address that has all of it: "data:image/png;base64,iVBORw0…".
fn inside(address: &str) -> Option<Vec<u8>> {
    let (head, data) = address.strip_prefix("data:")?.split_once(',')?;
    if !head.ends_with(";base64") {
        return None;
    }
    let mut out = Vec::with_capacity(data.len() / 4 * 3);
    let (mut bits, mut count) = (0u32, 0);
    for b in data.bytes() {
        let v = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' => break,
            b if b.is_ascii_whitespace() => continue,
            _ => return None,
        };
        bits = bits << 6 | u32::from(v);
        count += 1;
        if count == 4 {
            out.extend_from_slice(&bits.to_be_bytes()[1..]);
            (bits, count) = (0, 0);
        }
    }
    match count {
        2 => out.push((bits >> 4) as u8),
        3 => out.extend_from_slice(&((bits >> 2) as u16).to_be_bytes()),
        _ => {}
    }
    Some(out)
}

impl<'a> Reader<'a> {
    /// The layers of a composition that begins with frame `first`, the topmost first.
    pub fn scene(
        &mut self,
        all: &'a [Json],
        first: f64,
        depth: usize,
    ) -> Result<Vec<(Id, Layer)>, Error> {
        self.layers += all.len();
        if self.layers > MAX_LAYERS {
            return Err(Error::TooManyLayers);
        }
        // Layers name others that may come after them.
        let ids: Vec<Id> = all.iter().map(|_| self.id()).collect();
        let mut named: HashMap<i64, usize> = HashMap::new();
        for (i, l) in all.iter().enumerate() {
            if let Some(ind) = number(l, "ind") {
                named.entry(ind as i64).or_insert(i);
            }
        }
        let find = |l: &Json, name: &str| named.get(&(number(l, name)? as i64)).copied();
        let parents: Vec<_> = all.iter().map(|l| find(l, "parent")).collect();
        let mattes: Vec<_> = all
            .iter()
            .enumerate()
            .map(|(i, l)| {
                number(l, "tt").filter(|t| *t != 0.0)?;
                // Without a name it is the one above.
                find(l, "tp").or(i.checked_sub(1))
            })
            .collect();
        let mut out = Vec::with_capacity(all.len());
        for (i, l) in all.iter().enumerate() {
            let has_children = parents.contains(&Some(i));
            let mut own = self.layer(l, first, depth, has_children)?;
            own.parent = parents[i].filter(|_| !circles(&parents, i)).map(|p| ids[p]);
            let mode = match number(l, "tt").map(|t| t as i64) {
                Some(2) => MatteMode::AlphaInverted,
                Some(3) => MatteMode::Luma,
                Some(4) => MatteMode::LumaInverted,
                _ => MatteMode::Alpha,
            };
            own.track_matte = mattes[i]
                .filter(|_| !circles(&mattes, i))
                .map(|m| TrackMatte {
                    layer: ids[m],
                    mode,
                });
            out.push((ids[i], own));
        }
        Ok(out)
    }

    fn layer(
        &mut self,
        l: &'a Json,
        first: f64,
        depth: usize,
        has_children: bool,
    ) -> Result<Layer, Error> {
        let name = clean(text(l, "nm"));
        let kind = self.shown(l, &name, depth)?;
        let time = |f: f64| self.clock.time(f - first);
        let [a, b, start] = ["ip", "op", "st"].map(|n| number(l, n).unwrap_or(0.0));
        let named = if name.is_empty() {
            self.names.shape
        } else {
            &name
        };
        let mut own = Layer::new(named, kind, time(a).min(time(b)), time(a).max(time(b)));
        own.start_time = time(start);
        let shows_time = matches!(own.kind, LayerKind::Comp { .. });
        let stretch = number(l, "sr").unwrap_or(1.0);
        let remap = l.get("tm").filter(|_| shows_time);
        if shows_time && remap.is_none() && stretch > 0.0 {
            own.stretch = stretch_of(stretch * 100.0);
        }
        let times = Times {
            clock: self.clock,
            first,
            layer: own.clone(),
        };
        if let Some(node) = remap {
            let like = Property::new(Value::Scalar(0.0));
            let p = self.node(node, &like, &times, scalar);
            own.props.insert(&path(&[props::TIME_REMAP]), p);
        } else if shows_time && stretch < 0.0 {
            // Backwards, as a way through its time.
            let at = |f: f64| {
                let inner = (f - start) / stretch / self.clock.rate.as_f64();
                Keyframe::linear(times.at(f), Value::Scalar(inner), 1).with_interp(Interp::Linear)
            };
            let mut p = Property::new(at(a).value);
            p.set_key(at(a));
            p.set_key(at(b));
            own.props.insert(&path(&[props::TIME_REMAP]), p);
        }
        own.switches.visible = !is_on(l, "hd") && !is_on(l, "td") && own.kind != LayerKind::Null;
        if let Some(mode) = number(l, "bm").and_then(mode) {
            own.blend_mode = mode;
        }
        if is_on(l, "ao") {
            own.auto_orient = AutoOrient::AlongPath;
        }
        if !list(l, "sy").is_empty() {
            self.note(What::Style, &name);
        }
        let empty = &Json::Null;
        let ks = l.get("ks").unwrap_or(empty);
        self.placed(&mut own, ks, &times);
        if is_on(l, "ddd") {
            let turns = ["rx", "ry", "or"].iter().any(|n| {
                let v = ks.get(*n).and_then(|n| self.slot(n).get("k"));
                let still = v.and_then(keys::numbers);
                v.is_some() && still.is_none_or(|n| n.iter().take(2).any(|v| *v != 0.0))
            });
            if turns {
                self.note(What::Depth, &name);
            }
        }
        if l.get("hasMask") != Some(&Json::Bool(false)) {
            self.masks(&mut own, list(l, "masksProperties"), &times);
        }
        let leans = ks.get("sk").map(|n| self.slot(n));
        let leans = leans.and_then(|n| n.get("k"));
        let leans = leans.is_some_and(|k| keys::numbers(k).is_none_or(|n| n[0] != 0.0));
        if own.kind == LayerKind::Shape {
            let mut on = On {
                layer: &mut own,
                times: &times,
            };
            let mut shapes = self.shapes(&mut on, list(l, "shapes"), 1, false)?;
            if leans && !has_children && on.layer.masks.is_empty() {
                shapes = vec![self.leaning(&mut on, ks, shapes)];
                let still = |v: [f64; 3]| Value::Vec3(v);
                let props = &mut on.layer.props;
                props.insert(
                    &transform(props::ANCHOR),
                    Property::spatial(still([0.0; 3])),
                );
                props.insert(&transform(props::SCALE), Property::new(still([100.0; 3])));
            } else if leans {
                self.note(What::Skew, &name);
            }
            own.shapes = shapes.into();
        } else if leans {
            self.note(What::Skew, &name);
        }
        if let Some(t) = l.get("t")
            && matches!(own.kind, LayerKind::Text { .. })
        {
            self.words(&mut own, t, &times);
        }
        self.effects(&mut own, list(l, "ef"), &times);
        Ok(own)
    }

    /// The transform of a layer.
    fn placed(&mut self, own: &mut Layer, ks: &'a Json, t: &Times) {
        let n = |v: f64| Property::new(Value::Scalar(v));
        let place = Property::spatial(Value::Vec3([0.0; 3]));
        let whole = Property::new(Value::Vec3([100.0; 3]));
        let turn = if ks.get("rz").is_some() { "rz" } else { "r" };
        let all = [
            (props::ANCHOR, self.property(ks, "a", &place, t, three(0.0))),
            (
                props::SCALE,
                self.property(ks, "s", &whole, t, three(100.0)),
            ),
            (
                props::ROTATION_Z,
                self.property(ks, turn, &n(0.0), t, scalar),
            ),
            (props::OPACITY, self.property(ks, "o", &n(100.0), t, scalar)),
        ];
        for (name, p) in all {
            own.props.insert(&transform(name), p);
        }
        if let Some(all) = self.apart(ks, "p", t) {
            own.props.remove(&transform(props::POSITION));
            own.position_separated = true;
            let names = [props::POSITION_X, props::POSITION_Y, props::POSITION_Z];
            for (name, p) in names.into_iter().zip(all) {
                own.props.insert(&transform(name), p);
            }
        } else {
            let p = self.property(ks, "p", &place, t, three(0.0));
            own.props.insert(&transform(props::POSITION), p);
        }
    }

    fn masks(&mut self, own: &mut Layer, all: &'a [Json], t: &Times) {
        for m in all {
            let mode = match text(m, "mode") {
                "n" => MaskMode::None,
                "s" => MaskMode::Subtract,
                "i" => MaskMode::Intersect,
                "l" => MaskMode::Lighten,
                "d" => MaskMode::Darken,
                "f" => MaskMode::Difference,
                _ => MaskMode::Add,
            };
            let id = self.id();
            let name = clean(text(m, "nm"));
            let name = if name.is_empty() {
                self.names.mask
            } else {
                &name
            };
            let mut mask = Mask::new(id, name);
            mask.mode = mode;
            mask.inverted = is_on(m, "inv");
            for (name, like) in Mask::defaults() {
                let p = match name {
                    props::PATH => self.property(m, "pt", &like, t, keys::path),
                    props::FEATHER => self.property(m, "f", &like, t, keys::pair),
                    props::OPACITY => self.property(m, "o", &like, t, scalar),
                    _ => self.property(m, "x", &like, t, scalar),
                };
                own.props.insert(&Mask::prop(id, name), p);
            }
            own.masks.push_back(mask);
        }
    }

    /// What a layer shows.
    fn shown(&mut self, l: &'a Json, name: &str, depth: usize) -> Result<LayerKind, Error> {
        let id = text(l, "refId");
        let long = |n: &str| number(l, n).filter(|v| *v > 0.0);
        Ok(match number(l, "ty").map(|t| t as i64) {
            Some(0) => {
                let whole = &self.scenes[0].settings;
                let size = [
                    long("w").map_or(whole.width, side),
                    long("h").map_or(whole.height, side),
                ];
                match self.part(id, size, depth + 1)? {
                    Some(item) => LayerKind::Comp { item },
                    None => {
                        self.note(What::Unknown, name);
                        LayerKind::Null
                    }
                }
            }
            Some(1) => {
                let [r, g, b] = hex(text(l, "sc")).unwrap_or_default();
                LayerKind::Solid {
                    color: [r, g, b, 1.0],
                    width: long("sw").map_or(1, side),
                    height: long("sh").map_or(1, side),
                }
            }
            Some(2) => self.picture(id, name),
            Some(3) => LayerKind::Null,
            Some(4) => LayerKind::Shape,
            Some(5) => LayerKind::Text {
                text: String::new(),
                letters: Default::default(),
            },
            _ => {
                self.note(What::Unknown, name);
                LayerKind::Null
            }
        })
    }

    /// The composition that an asset is. None if there is none, or if it shows itself.
    fn part(&mut self, name: &'a str, size: [u32; 2], depth: usize) -> Result<Option<Id>, Error> {
        if let Some(known) = self.known.get(name) {
            return Ok(*known);
        }
        let Some(asset) = self.assets.get(name).copied() else {
            return Ok(None);
        };
        if depth > MAX_DEPTH || !asset.get("layers").is_some_and(Json::is_array) {
            return Ok(None);
        }
        self.known.insert(name, None);
        let all = list(asset, "layers");
        let ends = all.iter().filter_map(|l| number(l, "op"));
        let id = self.id();
        let called = match clean(text(asset, "nm")) {
            own if own.is_empty() => clean(name),
            own => own,
        };
        let settings = self.settings(size, ends.fold(1.0, f64::max), [0.0; 3]);
        let at = self.scenes.len();
        self.scenes.push(Scene {
            id,
            name: called,
            settings,
            markers: Vec::new(),
            layers: Vec::new(),
        });
        let layers = self.scene(all, 0.0, depth)?;
        self.scenes[at].layers = layers;
        self.known.insert(name, Some(id));
        Ok(Some(id))
    }

    /// A picture. Only those inside the file are taken: a file from somebody else must not make
    /// the program open others.
    fn picture(&mut self, name: &'a str, layer: &str) -> LayerKind {
        let found = match self.shown.get(name) {
            Some(known) => *known,
            None => {
                let found = self.found(name);
                self.shown.insert(name, found);
                found
            }
        };
        let Some((item, own)) = found else {
            self.note(What::Picture, layer);
            return LayerKind::Null;
        };
        let asset = self.assets.get(name).copied();
        let wanted = ["w", "h"].map(|n| {
            let v = asset.and_then(|a| number(a, n)).unwrap_or(0.0);
            v.round().clamp(0.0, f64::from(MAX_COMP_SIDE)) as u32
        });
        if wanted == own || wanted.contains(&0) {
            return LayerKind::Footage { item };
        }
        // A player fills the size that is given for it, and cuts off what is over.
        let end = self.scenes[0].settings.duration;
        let by = [0, 1].map(|i| f64::from(wanted[i]) / f64::from(own[i]));
        let by = by[0].max(by[1]);
        let mut l = Layer::new(clean(name), LayerKind::Footage { item }, Time::ZERO, end);
        let at = [0, 1].map(|i| (f64::from(wanted[i]) - f64::from(own[i]) * by) / 2.0);
        let place = Property::spatial(Value::Vec3([at[0], at[1], 0.0]));
        l.props.insert(&transform(props::POSITION), place);
        let scale = Value::Vec3([by * 100.0, by * 100.0, 100.0]);
        l.props
            .insert(&transform(props::SCALE), Property::new(scale));
        let (id, inner) = (self.id(), self.id());
        let settings = mish_core::CompSettings {
            duration: end,
            ..self.settings(wanted, 1.0, [0.0; 3])
        };
        self.scenes.push(Scene {
            id,
            name: clean(name),
            settings,
            markers: Vec::new(),
            layers: vec![(inner, l)],
        });
        LayerKind::Comp { item: id }
    }

    fn found(&mut self, name: &str) -> Option<(Id, [u32; 2])> {
        let data = inside(text(self.assets.get(name)?, "p"))?;
        let kind = match image::guess_format(&data).ok()? {
            image::ImageFormat::Png => "png",
            image::ImageFormat::Jpeg => "jpg",
            image::ImageFormat::WebP => "webp",
            image::ImageFormat::Gif => "gif",
            _ => return None,
        };
        let size = imagesize::blob_size(&data).ok()?;
        let size = [size.width, size.height].map(|v| u32::try_from(v).unwrap_or(0));
        if size.iter().any(|s| !(1..=MAX_COMP_SIDE).contains(s)) {
            return None;
        }
        let id = self.id();
        let called = clean(name);
        self.pictures.push(Picture {
            id,
            name: if called.is_empty() {
                self.names.picture.to_owned()
            } else {
                called
            },
            kind,
            data: Arc::new(data),
        });
        Some((id, size))
    }
}

/// Whether the chain from `from` comes back to a layer it has been at.
fn circles(next: &[Option<usize>], from: usize) -> bool {
    let mut at = Some(from);
    for _ in 0..=next.len() {
        match at {
            Some(i) => at = next[i],
            None => return false,
        }
    }
    true
}
