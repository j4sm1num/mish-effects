// SPDX-License-Identifier: GPL-3.0-only
//! Layers, with their transform, masks, sound and time.

use super::file::{self, Node};
use super::items::label;
use super::kept::{Kept, kind};
use super::keys::{self, Clock, Times, fraction};
use super::{Item, Left, Place, Reader, What, clean, inside, take};
use mish_core::drawing::{Mask, MaskMode};
use mish_core::layer::{AutoOrient, BlendMode, MatteMode, Stretch, Switches, TrackMatte, props};
use mish_core::project::MAX_COMP_SIDE;
use mish_core::property::{MAX_EXPRESSION, path};
use mish_core::{Command, Expression, Id, Layer, LayerKind, LayerRef, Property, Value};
use serde::de::DeserializeOwned;
use serde_json::Value as Json;
use std::collections::HashMap;

/// The composition whose layers are made.
#[derive(Debug)]
pub struct Here {
    pub comp: Id,
    pub place: Place,
    pub clock: Clock,
    /// Its layers by their places.
    pub ids: HashMap<usize, Id>,
    /// It is seen through a camera.
    camera: bool,
    /// Its switch for mixing frames is on.
    blends: bool,
    /// How wide its pixels are for their height.
    pixels: f64,
}

impl Here {
    pub fn new(
        comp: Id,
        place: Place,
        clock: Clock,
        c: &file::Comp,
        layers: &[file::Layer],
        mut id: impl FnMut() -> Id,
    ) -> Here {
        Here {
            comp,
            place,
            clock,
            ids: layers.iter().map(|l| (l.index, id())).collect(),
            camera: layers.iter().any(|l| l.enabled && l.match_name == CAMERA),
            blends: c.frame_blending,
            pixels: c.pixel_aspect,
        }
    }
}

/// The layer that is made.
#[derive(Debug)]
pub struct On<'a> {
    pub here: &'a Here,
    pub at: Place,
    pub layer: Layer,
    pub times: Times,
    /// Its masks by their places, without those that could not be read.
    pub masks: Vec<Option<Id>>,
    /// Properties that name other layers, for when those are there.
    pub later: Vec<(Vec<String>, Property)>,
}

const CAMERA: &str = "ADBE Camera Layer";
const LIGHT: &str = "ADBE Light Layer";
const TRANSFORM_GROUP: &str = "ADBE Transform Group";
const REMAP: &str = "ADBE Time Remapping";

const TRANSFORM: [(&str, &str); 7] = [
    ("ADBE Anchor Point", props::ANCHOR),
    ("ADBE Scale", props::SCALE),
    ("ADBE Orientation", props::ORIENTATION),
    ("ADBE Rotate X", props::ROTATION_X),
    ("ADBE Rotate Y", props::ROTATION_Y),
    ("ADBE Rotate Z", props::ROTATION_Z),
    ("ADBE Opacity", props::OPACITY),
];
const MASK: [(&str, &str); 4] = [
    ("ADBE Mask Shape", props::PATH),
    ("ADBE Mask Feather", props::FEATHER),
    ("ADBE Mask Opacity", props::OPACITY),
    ("ADBE Mask Offset", props::EXPANSION),
];

/// One of the choices of the model by its name there, which is the same but for its letters.
fn choice<T: DeserializeOwned>(name: &str) -> Option<T> {
    // It is written like that there.
    let name = name.replace("SILHOUETE", "SILHOUETTE").to_ascii_lowercase();
    serde_json::from_value(Json::String(name)).ok()
}

fn stretch(percent: f64) -> Stretch {
    if !percent.is_finite() || percent == 0.0 {
        return Stretch::NORMAL;
    }
    let [num, den] = fraction(percent.abs() / 100.0);
    let num = i32::try_from(num).unwrap_or(i32::MAX);
    Stretch {
        num: if percent < 0.0 { -num } else { num },
        den,
    }
}

/// All values that a property of the transform has without its expression.
fn values<'a>(l: &'a Layer, name: &str) -> impl Iterator<Item = &'a Value> {
    let p = l.props.get(&path(&[props::TRANSFORM, name]));
    p.into_iter()
        .flat_map(|p| std::iter::once(&p.value).chain(p.keys.iter().map(|k| &k.value)))
}

/// Whether a layer lies flat on the picture.
fn is_flat(l: &Layer) -> bool {
    let none = |name: &str, which: &[usize]| {
        values(l, name).all(|v| {
            let all = v.components();
            which.iter().all(|i| all.get(*i).is_none_or(|n| *n == 0.0))
        })
    };
    none(props::POSITION, &[2])
        && none(props::POSITION_Z, &[0])
        && none(props::ANCHOR, &[2])
        && none(props::ORIENTATION, &[0, 1])
        && none(props::ROTATION_X, &[0])
        && none(props::ROTATION_Y, &[0])
}

impl<'a> Reader<'a> {
    /// The layers of a composition, the topmost first.
    pub fn layers(&mut self, here: &Here, all: &'a [file::Layer]) {
        // Layers name others that may come after them.
        let mut later = Vec::new();
        // Those with depth that do not lie flat, by their places.
        let mut stands: HashMap<usize, bool> = HashMap::new();
        for (index, l) in all.iter().enumerate() {
            let Some(id) = here.ids.get(&l.index).copied() else {
                continue;
            };
            let on = self.layer(here, id, l);
            let turns = l.auto_orient == "CAMERA_OR_POINT_OF_INTEREST";
            stands.insert(l.index, l.three_d_layer && (turns || !is_flat(&on.layer)));
            let at = LayerRef {
                comp: here.comp,
                layer: id,
            };
            let named = |i: &usize| here.ids.get(i).copied();
            if let Some(parent) = l.parent.as_ref().and_then(named) {
                let parent = Some(parent);
                later.push(Command::SetParent { at, parent });
            }
            if let Some(m) = &l.matte
                && let Some(layer) = named(&m.layer)
            {
                let mode = choice::<MatteMode>(&m.kind).unwrap_or_default();
                let matte = Some(TrackMatte { layer, mode });
                later.push(Command::SetTrackMatte { at, matte });
            }
            let named = on.later.into_iter();
            later.extend(named.map(|(path, prop)| Command::SetProperty { at, path, prop }));
            self.book.counts.layers += 1;
            self.commands.push(Command::AddLayer {
                comp: here.comp,
                id,
                index,
                layer: Box::new(on.layer),
            });
        }
        self.commands.append(&mut later);
        let parents: HashMap<usize, Option<usize>> =
            all.iter().map(|l| (l.index, l.parent)).collect();
        let deep = all.iter().filter(|l| {
            let mut up = Some(l.index);
            let mut chain = std::iter::from_fn(|| {
                let now = up?;
                up = parents.get(&now).copied().flatten();
                Some(now)
            });
            // A file may have a circle there.
            let chain = chain.by_ref().take(all.len());
            l.three_d_layer && (here.camera || { chain }.any(|i| stands.get(&i) == Some(&true)))
        });
        for l in deep {
            let at = self.place(here, l);
            self.book.note(What::Depth, "", at);
        }
    }

    fn place(&self, here: &Here, l: &file::Layer) -> Place {
        Place {
            layer: here.ids.get(&l.index).copied(),
            ..here.place.at(&l.name)
        }
    }

    fn layer<'h>(&mut self, here: &'h Here, id: Id, l: &'a file::Layer) -> On<'h> {
        let at = Place {
            layer: Some(id),
            ..here.place.at(&l.name)
        };
        let [a, b, start] = [l.in_point, l.out_point, l.start_time].map(|t| here.clock.time(t));
        let kind = self.shown(here, l, &at);
        let rig = matches!(l.match_name.as_str(), CAMERA | LIGHT);
        let mut own = Layer::new(clean(&l.name), kind, a.min(b), a.max(b));
        own.start_time = start;
        own.stretch = stretch(l.stretch);
        own.label = label(l.label);
        own.preserve_transparency = l.preserve_transparency;
        if l.auto_orient == "ALONG_PATH" {
            own.auto_orient = AutoOrient::AlongPath;
        }
        let blends = here.blends && matches!(&*l.frame_blending, "FRAME_MIX" | "PIXEL_MOTION");
        own.switches = Switches {
            visible: l.enabled,
            audio: rig || l.audio_enabled,
            solo: l.solo,
            shy: l.shy,
            lock: l.locked,
            adjustment: l.adjustment_layer && own.kind.is_visual(),
            three_d: l.three_d_layer,
            collapse: l.collapse_transformation && matches!(own.kind, LayerKind::Comp { .. }),
            motion_blur: l.motion_blur,
            guide: l.guide_layer,
            frame_blend: blends,
            frame_motion: blends && l.frame_blending == "PIXEL_MOTION",
        };
        if !rig {
            match choice::<BlendMode>(&l.blending_mode) {
                Some(mode) => own.blend_mode = mode,
                None => self.book.note(What::Property, &l.blending_mode, at.clone()),
            }
        }
        if matches!(
            own.blend_mode,
            BlendMode::Dissolve | BlendMode::DancingDissolve
        ) {
            self.book.note(What::Dissolve, "", at.clone());
        }
        if matches!(l.quality.as_str(), "DRAFT" | "WIREFRAME") {
            self.book.note(What::Quality, "", at.clone());
        }
        if !l.comment.is_empty() {
            self.book.note(What::Comment, "", at.clone());
        }
        let times = Times {
            clock: here.clock,
            layer: own.clone(),
        };
        own.markers = self
            .markers(l.marker.as_ref(), &at, |t| times.at(t), times.stretch())
            .into();
        let mut on = On {
            here,
            at,
            layer: own,
            times,
            masks: Vec::new(),
            later: Vec::new(),
        };
        self.groups(&mut on, l, rig);
        on
    }

    /// What a layer shows.
    fn shown(&mut self, here: &Here, l: &file::Layer, at: &Place) -> LayerKind {
        let item = l.source.and_then(|s| self.items.get(&s).copied());
        let missing = match (l.match_name.as_str(), item) {
            (CAMERA, _) => What::Camera,
            (LIGHT, _) => What::Light,
            ("ADBE Text Layer", _) => What::Text,
            ("ADBE Vector Layer", _) => What::Shapes,
            ("ADBE AV Layer", _) if l.null_layer => return LayerKind::Null,
            ("ADBE AV Layer", Some(item)) => {
                if let Item::Footage(_, f) | Item::Solid(f) = item
                    && (f.pixel_aspect - here.pixels).abs() > 1e-3
                {
                    self.book.note(What::Pixels, "", at.clone());
                }
                return match item {
                    Item::Footage(item, _) => LayerKind::Footage { item },
                    Item::Comp(item) => LayerKind::Comp { item },
                    Item::Solid(f) => {
                        let [r, g, b] = f.color.unwrap_or_default();
                        LayerKind::Solid {
                            color: [r, g, b, 1.0],
                            width: f.width.clamp(1, MAX_COMP_SIDE),
                            height: f.height.clamp(1, MAX_COMP_SIDE),
                        }
                    }
                };
            }
            ("ADBE AV Layer", None) => What::Source,
            _ => What::Model,
        };
        self.book.note(missing, "", at.clone());
        LayerKind::Null
    }

    /// Takes a group and what is in it. One that could not be read is told.
    fn group<'n>(
        &mut self,
        left: &mut Left<'n>,
        id: &str,
        at: &Place,
    ) -> Option<(&'n Node, Left<'n>)> {
        let node = take(left, id)?;
        if let Some(why) = &node.error {
            self.book.note(What::Unread, why, at.at(&node.name));
            return None;
        }
        Some((node, inside(node)))
    }

    fn groups(&mut self, on: &mut On<'_>, l: &'a file::Layer, rig: bool) {
        let mut left: Left<'a> = l.of.iter().collect();
        let mut kept = Vec::new();
        for (id, needed) in [
            (TRANSFORM_GROUP, l.has_video),
            (REMAP, l.time_remap_enabled),
        ] {
            if needed && !left.iter().any(|n| n.id == id) {
                self.book.note(What::Unread, "", on.at.clone());
            }
        }
        if let Some((t, mut own)) = self.group(&mut left, TRANSFORM_GROUP, &on.at) {
            if rig {
                // For these it is the place they look at.
                kept.extend(take(&mut own, "ADBE Anchor Point"));
            }
            self.transform(on, own, t);
        }
        if let Some((masks, _)) = self.group(&mut left, "ADBE Mask Parade", &on.at) {
            self.masks(on, masks);
        }
        if let Some((sound, mut own)) = self.group(&mut left, "ADBE Audio Group", &on.at) {
            let to = path(&[props::AUDIO, props::AUDIO_LEVELS]);
            let like = Property::new(Value::Vec2([0.0; 2]));
            let levels = take(&mut own, "ADBE Audio Levels");
            if levels.is_some() {
                on.layer.props.insert(&to, like);
            }
            self.put(on, levels, &to);
            self.rest(&on.at, own, &sound.name);
        }
        if let Some(remap) = take(&mut left, REMAP) {
            let to = path(&[props::TIME_REMAP]);
            let like = Property::new(Value::Scalar(0.0));
            on.layer.props.insert(&to, like);
            self.put(on, Some(remap), &to);
        }
        let options = ["ADBE Camera Options Group", "ADBE Light Options Group"];
        if let Some(options) = options.iter().find_map(|o| take(&mut left, o)) {
            kept.push(options);
        }
        if rig {
            let what = match l.match_name.as_str() {
                CAMERA => "camera",
                _ => "light",
            };
            let light = l.light_type.as_deref().unwrap_or_default();
            let k = Kept {
                kind: kind(what),
                name: kept.last().map_or("", |n| n.name.as_str()),
                enabled: true,
                prefix: "",
                nodes: kept,
            };
            let said = [("light_type", light), ("auto_orient", &l.auto_orient)];
            self.keep(on, k, &said);
        }
        // Their layers are in the report as a whole.
        // TODO(#28): texts and shapes come over as what they are.
        take(&mut left, "ADBE Text Properties");
        take(&mut left, "ADBE Root Vectors Group");
        for (group, what) in [
            ("ADBE Effect Parade", What::Effect),
            ("ADBE Layer Styles", What::Style),
        ] {
            let all = self.group(&mut left, group, &on.at);
            for own in all.map(|g| g.1).unwrap_or_default() {
                // A layer has every style, but only those that are on, or were, say anything.
                let options = own.id == "ADBE Blend Options Group";
                if what == What::Style && !own.changed && (own.off || options) {
                    continue;
                }
                let at = on.at.clone();
                if let Some(why) = &own.error {
                    self.book.note(What::Unread, why, at.at(&own.name));
                    continue;
                }
                let k = Kept {
                    kind: kind(&own.id),
                    name: &own.name,
                    enabled: !own.off && l.effects_active,
                    prefix: &own.id,
                    nodes: inside(own),
                };
                self.keep(on, k, &[]);
                self.book.note(what, &own.name, at);
            }
        }
        self.rest(&on.at, left, "");
    }

    fn transform(&mut self, on: &mut On<'_>, mut left: Left<'_>, group: &Node) {
        let to = |name: &str| path(&[props::TRANSFORM, name]);
        let place = take(&mut left, "ADBE Position");
        let parts = [
            ("ADBE Position_0", props::POSITION_X),
            ("ADBE Position_1", props::POSITION_Y),
            ("ADBE Position_2", props::POSITION_Z),
        ]
        .map(|(theirs, ours)| (take(&mut left, theirs), ours));
        if place.is_some_and(|p| p.separated) {
            on.layer.position_separated = true;
            on.layer.props.remove(&to(props::POSITION));
            for (node, ours) in parts {
                let like = Property::new(Value::Scalar(0.0));
                on.layer.props.insert(&to(ours), like);
                self.put(on, node, &to(ours));
            }
        } else {
            self.put(on, place, &to(props::POSITION));
        }
        for (theirs, ours) in TRANSFORM {
            let node = take(&mut left, theirs);
            self.put(on, node, &to(ours));
        }
        self.rest(&on.at, left, &group.name);
    }

    fn masks(&mut self, on: &mut On<'_>, group: &Node) {
        for node in inside(group) {
            let Some(m) = &node.mask else {
                self.rest(&on.at, vec![node], &group.name);
                on.masks.push(None);
                continue;
            };
            let id = self.id();
            on.masks.push(Some(id));
            let mut mask = Mask::new(id, clean(&node.name));
            mask.mode = choice::<MaskMode>(&m.mode).unwrap_or_default();
            mask.inverted = m.inverted;
            mask.locked = m.locked;
            on.layer.masks.push_back(mask);
            self.book.counts.masks += 1;
            for (ours, like) in Mask::defaults() {
                on.layer.props.insert(&Mask::prop(id, ours), like);
            }
            let mut left = inside(node);
            for (theirs, ours) in MASK {
                let own = take(&mut left, theirs);
                self.put(on, own, &Mask::prop(id, ours));
            }
            let at = on.at.at(&node.name);
            self.rest(&at, left, "");
            let all = |name: &str| {
                let p = on.layer.props.get(&Mask::prop(id, name));
                let all = p.map(|p| p.keys.iter().map(|k| &k.value).chain([&p.value]));
                all.into_iter().flatten()
            };
            let places =
                all(props::PATH).any(|v| matches!(v, Value::Path(p) if !p.feather.is_empty()));
            let soft = places || all(props::FEATHER).any(|v| *v != Value::Vec2([0.0; 2]));
            if places {
                self.book.note(What::Feather, "", at.clone());
            }
            if soft && m.falloff == "FFO_LINEAR" {
                self.book.note(What::Fading, "", at.clone());
            }
            if matches!(m.motion_blur.as_str(), "ON" | "OFF") {
                self.book.note(What::MaskBlur, "", at);
            }
        }
    }

    /// Reads a property into the one that the layer has at `to`.
    fn put(&mut self, on: &mut On<'_>, node: Option<&Node>, to: &[String]) {
        let like = on.layer.props.get(to).cloned();
        if let (Some(node), Some(like)) = (node, like) {
            let at = on.at.clone();
            let read = |j: &Json| keys::value(j, &like.value);
            if let Some(prop) = self.made(on, node, &like, &at, read) {
                on.layer.props.insert(to, prop);
            }
        }
    }

    /// A property like `like` with the value, the keyframes and the expression of `node`, which
    /// is in `at`. None if they cannot be read.
    pub fn made(
        &mut self,
        on: &On<'_>,
        node: &Node,
        like: &Property,
        at: &Place,
        read: impl Fn(&Json) -> Option<Value>,
    ) -> Option<Property> {
        let at = at.at(&node.name);
        let made = match &node.error {
            Some(_) => None,
            None => keys::property(node, like, &on.times, read),
        };
        let Some(made) = made else {
            let why = node.error.as_deref().unwrap_or_default();
            self.book.note(What::Unread, why, at);
            return None;
        };
        let mut prop = made.prop;
        self.book.counts.keys += prop.keys.len();
        if made.apart {
            self.book.note(What::Motion, "", at.clone());
        }
        if let Some(text) = &node.expression {
            // TODO(#28): it runs once the names of effects and their parameters in it are ours.
            let kept = text.len() <= MAX_EXPRESSION;
            prop.expression = kept.then(|| {
                Box::new(Expression {
                    text: text.clone(),
                    enabled: false,
                })
            });
            if node.expression_enabled || !kept {
                self.book.note(What::Expression, "", at);
            }
        }
        Some(prop)
    }

    /// Tells what nobody has made use of, if somebody has changed it there. Says if there was
    /// anything.
    fn rest(&mut self, at: &Place, left: Left<'_>, group: &str) -> bool {
        let mut told = false;
        for n in left {
            let named = |name: &str| match group {
                "" => name.to_owned(),
                group => format!("{group}: {name}"),
            };
            if let Some(why) = &n.error {
                self.book.note(What::Unread, why, at.at(&n.name));
                told = true;
            } else if n.changed || !n.keys.is_empty() || n.expression.is_some() {
                // Of a group it is told what in it was changed, if that can be seen.
                let within = n.of.is_some() && self.rest(at, inside(n), &n.name);
                if !within {
                    self.book.note(What::Property, &named(&n.name), at.clone());
                }
                told = true;
            }
        }
        told
    }
}
