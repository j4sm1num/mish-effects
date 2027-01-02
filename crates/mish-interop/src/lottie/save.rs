// SPDX-License-Identifier: GPL-3.0-only
//! A composition as a Lottie animation.
//!
//! What both have is written as it is: layers, their transforms, masks and mattes, shapes, and
//! the keyframes with their eases. Texts are written as their outlines, for whoever plays the
//! file may not have the font, and so are shapes with an operation that players do not know.
//! What the format has no place for is listed in [`Saved::lost`].

mod drawn;
mod effects;
mod keys;
mod shapes;
#[cfg(test)]
mod tests;

use mish_core::drawing::MaskMode;
use mish_core::layer::{AutoOrient, BlendMode, MatteMode, props};
use mish_core::project::{Footage, ItemKind};
use mish_core::property::path;
use mish_core::value::BezierPath;
use mish_core::{Comp, FrameRate, Id, Keyframe, Layer, LayerKind, Project, Property, Time, Value};
use mish_vector::scene::Drawn;
use serde_json::{Map, Value as Json, json};
use std::collections::{BTreeMap, BTreeSet, HashMap};

/// What a layer draws at a time of its own, the lowest first, and whether that is all of it.
pub type Forms = (Vec<Drawn>, bool);

/// What is done for it elsewhere.
#[allow(missing_debug_implementations)]
pub struct Help<'a> {
    /// Of a text or a shape layer.
    pub drawn: &'a dyn Fn(&Layer, Time) -> Forms,
    /// The file of a picture, if it can be read.
    pub picture: &'a dyn Fn(&Footage) -> Option<Vec<u8>>,
}

/// What an animation does not have of the composition.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Lost {
    /// A value that an expression works out has its keyframes only.
    Expression,
    /// Cameras, lights, models, and layers in space, which lie flat.
    Space,
    /// Films and sequences of pictures.
    Film,
    /// A picture whose file is not there, or of a kind that players cannot show.
    Picture,
    Sound,
    Effect,
    /// An adjustment layer.
    Adjustment,
    /// A way of blending that the format does not have: the layer is laid over the others.
    Blending,
    /// The soft edge of a mask.
    Feather,
    /// A mask that is joined to others in a way the format does not have: it is added.
    MaskMode,
    MotionBlur,
    /// Letters that are pictures, as emoji are.
    Emoji,
    /// Something that changes its form at every frame has fewer of its forms.
    Forms,
}

/// An animation.
#[derive(Clone, Debug, PartialEq)]
pub struct Saved {
    pub json: String,
    /// What was lost, how often, and the name of the layer where it was first.
    pub lost: Vec<(Lost, usize, String)>,
}

/// The modes of the format, in the order of their numbers.
const MODES: [BlendMode; 18] = super::layers::MODES;

struct Writer<'a> {
    project: &'a Project,
    help: &'a Help<'a>,
    rate: FrameRate,
    assets: Vec<Json>,
    comps: HashMap<Id, String>,
    pictures: HashMap<Id, Option<String>>,
    lost: BTreeMap<Lost, (usize, String)>,
}

/// From the time of a layer to the frames of its composition.
#[derive(Clone, Copy)]
pub(super) struct Frames<'a> {
    pub layer: &'a Layer,
    pub rate: FrameRate,
    /// Its composition.
    pub duration: Time,
}

/// A time in frames, a whole one if it is that but for the rounding of times.
fn frames(t: Time, rate: FrameRate) -> f64 {
    let f = t.as_seconds_f64() * rate.as_f64();
    if (f - f.round()).abs() < 1e-4 {
        f.round()
    } else {
        f
    }
}

/// A number with no more digits than can be seen.
fn number(v: f64) -> Json {
    let v = (v * 1e4).round() / 1e4;
    if v.fract() == 0.0 && v.abs() < 1e15 {
        json!(v as i64)
    } else {
        json!(v)
    }
}

fn numbers(v: &[f64]) -> Json {
    v.iter().copied().map(number).collect()
}

/// A value that stays.
fn still(v: Json) -> Json {
    json!({ "a": 0, "k": v })
}

/// Write a composition. Expressions should have become keyframes before.
pub fn save(project: &Project, comp: Id, help: &Help<'_>) -> Option<Saved> {
    let c = project.comp(comp)?;
    let rate = c.settings.frame_rate;
    let mut w = Writer {
        project,
        help,
        rate,
        assets: Vec::new(),
        comps: HashMap::new(),
        pictures: HashMap::new(),
        lost: BTreeMap::new(),
    };
    let layers = w.layers(c);
    let [first, end] = c.work_area.map(|t| frames(t, rate));
    let name = project.items.get(&comp).map_or("", |i| &i.name);
    let markers = c.markers.iter().map(|m| {
        json!({
            "tm": number(frames(m.time, rate)),
            "cm": m.comment,
            "dr": number(frames(m.duration, rate)),
        })
    });
    let file = json!({
        "v": "5.13.0",
        "fr": number(rate.as_f64()),
        "ip": number(first),
        "op": number(end.max(first + 1.0)),
        "w": c.settings.width,
        "h": c.settings.height,
        "nm": name,
        "ddd": 0,
        "assets": w.assets,
        "layers": layers,
        "markers": markers.collect::<Vec<_>>(),
    });
    let lost = w.lost.into_iter().map(|(what, (n, at))| (what, n, at));
    Some(Saved {
        json: file.to_string(),
        lost: lost.collect(),
    })
}

fn seen(c: &Comp, l: &Layer) -> bool {
    let solo = c.layers.values().any(|l| l.switches.solo);
    l.switches.visible
        && !l.switches.guide
        && (!solo || l.switches.solo)
        && l.in_point < l.out_point
        && l.in_point < c.settings.duration
        && l.out_point > Time::ZERO
}

/// A property of a layer, or `like` if it has none.
fn of(l: &Layer, at: &[String], like: Property) -> Property {
    l.props.get(at).cloned().unwrap_or(like)
}

impl<'a> Writer<'a> {
    fn lose(&mut self, what: Lost, at: &Layer) {
        let (n, _) = self
            .lost
            .entry(what)
            .or_insert_with(|| (0, at.name.clone()));
        *n += 1;
    }

    /// The layers of a composition, the topmost first.
    fn layers(&mut self, c: &'a Comp) -> Vec<Json> {
        // Parents count, and those of parents, also if they are not seen.
        let mut needed = BTreeSet::new();
        let shown = |id: &Id| c.layers.get(id).filter(|l| seen(c, l));
        for id in c.order.iter().filter(|id| shown(id).is_some()) {
            let mut up = |from: Id| {
                let mut next = c.layers.get(&from).and_then(|l| l.parent);
                while let Some(id) = next.filter(|id| needed.insert(*id)) {
                    next = c.layers.get(&id).and_then(|l| l.parent);
                }
            };
            up(*id);
            let mut matte = Some(*id);
            for _ in 0..c.layers.len() {
                matte = matte.and_then(|m| Some(c.layers.get(&m)?.track_matte?.layer));
                let Some(m) = matte else { break };
                up(m);
            }
        }
        let numbers: BTreeMap<Id, usize> = c.order.iter().copied().zip(1..).collect();
        let mut next = numbers.len() + 1;
        let mut out = Vec::new();
        for id in &c.order {
            let Some(l) = c.layers.get(id) else { continue };
            let index = numbers[id];
            let written = match seen(c, l) {
                true => self.layer(c, l, &numbers),
                false => None,
            };
            let Some(mut own) = written else {
                if needed.contains(id) {
                    // Only its place counts.
                    let mut null = self.placed(c, l, &numbers, 3);
                    null.insert("ind".into(), json!(index));
                    out.push(Json::Object(null));
                }
                continue;
            };
            own.insert("ind".into(), json!(index));
            if let Some(m) = l.track_matte {
                let source = self.matte(c, m.layer, &numbers, &mut next, &mut out, 0);
                let mode = match m.mode {
                    MatteMode::Alpha => 1,
                    MatteMode::AlphaInverted => 2,
                    MatteMode::Luma => 3,
                    MatteMode::LumaInverted => 4,
                };
                if let Some(source) = source {
                    own.insert("tt".into(), json!(mode));
                    own.insert("tp".into(), json!(source));
                }
            }
            out.push(Json::Object(own));
        }
        out
    }

    /// A copy of the layer `id` that is only a matte, which players look for right above the
    /// layer it is for. Gives its number.
    fn matte(
        &mut self,
        c: &'a Comp,
        id: Id,
        numbers: &BTreeMap<Id, usize>,
        next: &mut usize,
        out: &mut Vec<Json>,
        depth: usize,
    ) -> Option<usize> {
        let l = c.layers.get(&id).filter(|_| depth < c.layers.len())?;
        let mut own = self
            .layer(c, l, numbers)
            .unwrap_or_else(|| self.placed(c, l, numbers, 3));
        let index = *next;
        *next += 1;
        if let Some(m) = l.track_matte
            && let Some(above) = self.matte(c, m.layer, numbers, next, out, depth + 1)
        {
            own.insert("tt".into(), json!(m.mode as u32 + 1));
            own.insert("tp".into(), json!(above));
        }
        own.insert("ind".into(), json!(index));
        own.insert("td".into(), json!(1));
        own.remove("bm");
        out.push(Json::Object(own));
        Some(index)
    }

    /// What every layer has: its time and its place.
    fn placed(
        &mut self,
        c: &Comp,
        l: &Layer,
        numbers: &BTreeMap<Id, usize>,
        ty: u32,
    ) -> Map<String, Json> {
        let t = Frames {
            layer: l,
            rate: self.rate,
            duration: c.settings.duration,
        };
        let end = l.out_point.min(c.settings.duration);
        let mut out = Map::new();
        out.insert("ddd".into(), json!(0));
        out.insert("ty".into(), json!(ty));
        out.insert("nm".into(), json!(l.name));
        out.insert("sr".into(), json!(1));
        out.insert("ks".into(), self.transform(l, &t));
        let along = l.auto_orient == AutoOrient::AlongPath;
        out.insert("ao".into(), json!(u32::from(along)));
        out.insert("ip".into(), number(frames(l.in_point, self.rate)));
        out.insert("op".into(), number(frames(end, self.rate)));
        out.insert("st".into(), number(frames(l.start_time, self.rate)));
        if let Some(parent) = l.parent.and_then(|p| numbers.get(&p)) {
            out.insert("parent".into(), json!(parent));
        }
        out
    }

    fn transform(&mut self, l: &Layer, t: &Frames<'_>) -> Json {
        let n = |v: f64| Property::new(Value::Scalar(v));
        let at = |name: &str| path(&[props::TRANSFORM, name]);
        let place = || Property::spatial(Value::Vec3([0.0; 3]));
        let whole = Property::new(Value::Vec3([100.0; 3]));
        let mut one = |name: &str, like: Property| self.property(&of(l, &at(name), like), t);
        let position = if l.position_separated {
            let [x, y, z] = [props::POSITION_X, props::POSITION_Y, props::POSITION_Z]
                .map(|name| one(name, n(0.0)));
            json!({ "s": true, "x": x, "y": y, "z": z })
        } else {
            one(props::POSITION, place())
        };
        json!({
            "a": one(props::ANCHOR, place()),
            "p": position,
            "s": one(props::SCALE, whole),
            "r": one(props::ROTATION_Z, n(0.0)),
            "o": one(props::OPACITY, n(100.0)),
        })
    }

    /// A layer with what it shows. None if it shows nothing that an animation has.
    fn layer(
        &mut self,
        c: &'a Comp,
        l: &'a Layer,
        numbers: &BTreeMap<Id, usize>,
    ) -> Option<Map<String, Json>> {
        if l.switches.adjustment {
            self.lose(Lost::Adjustment, l);
            return None;
        }
        let t = Frames {
            layer: l,
            rate: self.rate,
            duration: c.settings.duration,
        };
        let (ty, own) = match &l.kind {
            LayerKind::Null => return None,
            LayerKind::Camera { .. } | LayerKind::Light { .. } | LayerKind::Model { .. } => {
                self.lose(Lost::Space, l);
                return None;
            }
            LayerKind::Solid {
                color,
                width,
                height,
            } => {
                let [r, g, b] = [0, 1, 2].map(|i| (color[i].clamp(0.0, 1.0) * 255.0).round() as u8);
                let color = format!("#{r:02x}{g:02x}{b:02x}");
                (1, json!({ "sc": color, "sw": width, "sh": height }))
            }
            LayerKind::Footage { item } => {
                let asset = self.picture(*item, l)?;
                (2, json!({ "refId": asset }))
            }
            LayerKind::Comp { item } => (0, self.nested(*item)?),
            LayerKind::Shape if shapes::are_known(&l.shapes) => {
                let all = self.shapes(l, &l.shapes, &t);
                (4, json!({ "shapes": all }))
            }
            LayerKind::Shape | LayerKind::Text { .. } => {
                (4, json!({ "shapes": self.forms(l, &t) }))
            }
        };
        let mut out = self.placed(c, l, numbers, ty);
        if let Json::Object(own) = own {
            out.extend(own);
        }
        if let LayerKind::Comp { item } = l.kind {
            self.inner_time(l, item, &t, &mut out);
        }
        if l.switches.three_d {
            self.lose(Lost::Space, l);
        }
        if l.switches.motion_blur && c.settings.motion_blur.enabled {
            self.lose(Lost::MotionBlur, l);
        }
        let mode = MODES.iter().position(|m| *m == l.blend_mode);
        if mode.is_none() || l.preserve_transparency {
            self.lose(Lost::Blending, l);
        }
        out.insert("bm".into(), json!(mode.unwrap_or(0)));
        self.masks(l, &t, &mut out);
        let effects = self.effects(l, &t);
        if !effects.is_empty() {
            out.insert("ef".into(), effects.into());
        }
        if l.props
            .walk()
            .iter()
            .any(|(_, p)| p.live_expression().is_some())
        {
            self.lose(Lost::Expression, l);
        }
        Some(out)
    }

    /// The composition that a layer shows.
    fn nested(&mut self, item: Id) -> Option<Json> {
        let c = self.project.comp(item)?;
        let name = match self.comps.get(&item) {
            Some(known) => known.clone(),
            None => {
                let name = format!("comp_{}", item.0);
                self.comps.insert(item, name.clone());
                let layers = self.layers(c);
                let called = self.project.items.get(&item).map_or("", |i| &i.name);
                self.assets.push(json!({
                    "id": name,
                    "nm": called,
                    "fr": number(self.rate.as_f64()),
                    "layers": layers,
                }));
                name
            }
        };
        Some(json!({ "refId": name, "w": c.settings.width, "h": c.settings.height }))
    }

    /// How the time inside goes, for a layer that shows a composition.
    fn inner_time(&mut self, l: &Layer, item: Id, t: &Frames<'_>, out: &mut Map<String, Json>) {
        let long = self
            .project
            .comp(item)
            .map_or(Time::ZERO, |c| c.settings.duration);
        let stretch = f64::from(l.stretch.num) / f64::from(l.stretch.den);
        if let Some(remap) = l.props.get(&path(&[props::TIME_REMAP])) {
            out.insert("tm".into(), self.property(remap, t));
        } else if stretch > 0.0 {
            out.insert("sr".into(), number(stretch));
            // Nothing is there before its start and after its end.
            let start = l.start_time;
            let end = mish_anim::time::comp_time(l, long);
            let [a, b] = [l.in_point.max(start), l.out_point.min(end).min(t.duration)];
            out.insert("ip".into(), number(frames(a, self.rate)));
            out.insert("op".into(), number(frames(b.max(a), self.rate)));
        } else {
            // Backwards: a way through its time.
            let end = l.out_point.min(t.duration);
            let mut way = Property::new(Value::Scalar(0.0));
            for at in [end, l.in_point] {
                let tau = mish_anim::time::layer_time(l, at);
                let inner = Value::Scalar(tau.as_seconds_f64());
                way.set_key(Keyframe::linear(tau, inner, 1));
            }
            out.insert("tm".into(), self.property(&way, t));
        }
    }

    /// The asset of a picture.
    fn picture(&mut self, item: Id, l: &Layer) -> Option<String> {
        let Some(ItemKind::Footage(f)) = self.project.items.get(&item).map(|i| &i.kind) else {
            return None;
        };
        let meta = f.meta.as_ref();
        if l.switches.audio && meta.is_some_and(|m| m.has_audio) {
            self.lose(Lost::Sound, l);
        }
        if meta.is_some_and(|m| !m.has_video) {
            return None;
        }
        if f.sequence.is_some() || meta.is_some_and(|m| !m.still) {
            self.lose(Lost::Film, l);
            return None;
        }
        if let Some(known) = self.pictures.get(&item) {
            let known = known.clone();
            if known.is_none() {
                self.lose(Lost::Picture, l);
            }
            return known;
        }
        let made = self.embedded(item, f);
        if made.is_none() {
            self.lose(Lost::Picture, l);
        }
        self.pictures.insert(item, made.clone());
        made
    }

    fn embedded(&mut self, item: Id, f: &Footage) -> Option<String> {
        let data = (self.help.picture)(f)?;
        let kind = match image::guess_format(&data).ok()? {
            image::ImageFormat::Png => "png",
            image::ImageFormat::Jpeg => "jpeg",
            image::ImageFormat::WebP => "webp",
            image::ImageFormat::Gif => "gif",
            _ => return None,
        };
        let size = imagesize::blob_size(&data).ok()?;
        let name = format!("image_{}", item.0);
        self.assets.push(json!({
            "id": name,
            "w": size.width,
            "h": size.height,
            "u": "",
            "p": format!("data:image/{kind};base64,{}", base64(&data)),
            "e": 1,
        }));
        Some(name)
    }

    fn masks(&mut self, l: &Layer, t: &Frames<'_>, out: &mut Map<String, Json>) {
        use mish_core::drawing::Mask;
        let mut all = Vec::new();
        for m in &l.masks {
            let prop = |name: &str| {
                let like = Mask::defaults().into_iter().find(|(n, _)| *n == name);
                let like = like.map_or_else(|| Property::new(Value::Scalar(0.0)), |(_, p)| p);
                of(l, &Mask::prop(m.id, name), like)
            };
            let mode = match m.mode {
                MaskMode::None => "n",
                MaskMode::Add => "a",
                MaskMode::Subtract => "s",
                MaskMode::Intersect => "i",
                MaskMode::Lighten | MaskMode::Darken | MaskMode::Difference => {
                    self.lose(Lost::MaskMode, l);
                    "a"
                }
            };
            let feather = prop(props::FEATHER);
            let mut way = prop(props::PATH);
            // Some paths have soft edges of their own here and there.
            let soft = |v: &Value| matches!(v, Value::Path(p) if !p.feather.is_empty());
            let soft = soft(&way.value) || way.keys.iter().any(|k| soft(&k.value));
            if soft || feather.is_animated() || feather.value != Value::Vec2([0.0; 2]) {
                self.lose(Lost::Feather, l);
            }
            // A player draws one that is turned inside out as a hole in the whole layer. That is
            // one only if it goes the other way round.
            if m.inverted && turns(&way.value) > 0.0 {
                each_value(&mut way, |v| {
                    if let Value::Path(p) = v {
                        reverse(p);
                    }
                });
            }
            all.push(json!({
                "nm": m.name,
                "mode": mode,
                "inv": m.inverted,
                "pt": self.property(&way, t),
                "o": self.property(&prop(props::OPACITY), t),
                "x": self.property(&prop(props::EXPANSION), t),
            }));
        }
        if !all.is_empty() {
            out.insert("hasMask".into(), json!(true));
            out.insert("masksProperties".into(), all.into());
        }
    }
}

/// Change the value of a property and of all its keyframes.
fn each_value(p: &mut Property, f: impl Fn(&mut Value)) {
    f(&mut p.value);
    p.keys.iter_mut().for_each(|k| f(&mut k.value));
}

/// Twice the area of a path, above 0 if it goes clockwise.
fn turns(v: &Value) -> f64 {
    let Value::Path(p) = v else { return 0.0 };
    let next = p.vertices.iter().cycle().skip(1);
    let each = p.vertices.iter().zip(next);
    each.map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum()
}

/// The same path the other way round, from the same vertex.
fn reverse(p: &mut BezierPath) {
    let back = |v: &mut Vec<[f64; 2]>| {
        if let Some(rest) = v.get_mut(1..) {
            rest.reverse();
        }
    };
    std::mem::swap(&mut p.in_tangents, &mut p.out_tangents);
    back(&mut p.vertices);
    back(&mut p.in_tangents);
    back(&mut p.out_tangents);
    if let Some(rest) = p.round.get_mut(1..) {
        rest.reverse();
    }
}

fn base64(data: &[u8]) -> String {
    const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for three in data.chunks(3) {
        let of = |i: usize| u32::from(three.get(i).copied().unwrap_or(0));
        let bits = of(0) << 16 | of(1) << 8 | of(2);
        for i in 0..4 {
            out.push(match i <= three.len() {
                true => char::from(LETTERS[(bits >> (18 - 6 * i)) as usize & 63]),
                false => '=',
            });
        }
    }
    out
}
