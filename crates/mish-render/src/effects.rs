// SPDX-License-Identifier: GPL-3.0-only
//! The effects of a layer in the render graph: what of the layer they need, how large the
//! pictures between them are, and what is run on them.
//!
//! A layer with effects is drawn on its own first, as a small composition with the pixels of
//! the layer, masks included. The effects go over that picture, and it takes the place of
//! the layer's source. The effects of an adjustment layer go over what is below it.

use crate::plan::{CompPlan, Key, compose, invert};
use crate::window::LARGEST;
use mish_anim::eval::value_at;
use mish_core::effect::Effect;
use mish_core::{Layer, Time};
use mish_effects::{Area, Input, Pass, Picture, Values};
use std::sync::Arc;

/// Pictures begin at multiples of this, counted from the corner of the layer, so that passes
/// that are shrunk always bring the same pixels together.
const GRID: i64 = 16;

/// Of a layer that is partly in sight the part is taken on this grid: one that moves a
/// little needs the same pixels.
const SIGHT: f64 = 256.0;

/// Farther than any picture.
const FAR: f64 = 1e9;
const EVERYWHERE: Area = [-FAR, -FAR, FAR, FAR];

/// Whole pixels: left, top, right and bottom.
pub type Pixels = [i64; 4];

#[derive(Clone, Debug, PartialEq)]
pub struct EffectsPlan {
    pub key: u64,
    /// The layer without its effects. None for an adjustment layer: what is below it.
    pub input: Option<Arc<CompPlan>>,
    /// Where the input lies.
    pub from: Pixels,
    pub steps: Vec<Step>,
}

/// The picture of another layer that an effect reads.
#[derive(Clone, Debug, PartialEq)]
pub struct MapPlan {
    /// That layer alone, with its masks and effects.
    pub comp: Arc<CompPlan>,
    /// From the layer that has the effect to the pixels of this picture. In a [`Step`]: from the
    /// picture of the effect.
    pub to: [f64; 6],
}

/// One effect.
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    /// In pixels of its picture.
    pub values: Values,
    pub picture: Picture,
    /// Where its picture lies.
    pub rect: Pixels,
    /// The layer's corner in its picture.
    pub origin: [f64; 2],
    pub passes: Vec<Pass>,
    /// What [`Input::Layer`] is. None if there is nothing of it at this time.
    pub map: Option<MapPlan>,
}

impl Step {
    /// If this effect reads another layer.
    pub(crate) fn reads_layer(values: &Values) -> Option<mish_core::Id> {
        let place = mish_effects::PLACE.id;
        values
            .other()
            .filter(|_| values.of().param(place).is_some())
    }
}

fn meet(a: Area, b: Area) -> Area {
    [
        a[0].max(b[0]),
        a[1].max(b[1]),
        a[2].min(b[2]),
        a[3].min(b[3]),
    ]
}

fn is_empty(a: Area) -> bool {
    // Also if one is no number.
    !(a[0] < a[2] && a[1] < a[3])
}

fn join(a: Area, b: Area) -> Area {
    if is_empty(a) {
        return b;
    }
    if is_empty(b) {
        return a;
    }
    [
        a[0].min(b[0]),
        a[1].min(b[1]),
        a[2].max(b[2]),
        a[3].max(b[3]),
    ]
}

fn pixels(a: Area) -> Pixels {
    [
        (a[0].floor() as i64).div_euclid(GRID) * GRID,
        (a[1].floor() as i64).div_euclid(GRID) * GRID,
        a[2].ceil() as i64,
        a[3].ceil() as i64,
    ]
}

pub(crate) fn area_of(p: Pixels) -> Area {
    p.map(|v| v as f64)
}

/// Width and height.
pub(crate) fn size_of(p: Pixels) -> [u32; 2] {
    [p[2] - p[0], p[3] - p[1]].map(|v| v.clamp(1, i64::from(u32::MAX)) as u32)
}

/// The largest side of a picture for what is seen in a view of this size. Far larger than
/// that nobody sees the difference, and a layer of enormous scale would ask for all a
/// graphics card has: lengths grow with it.
pub(crate) fn near(largest: u32, view: [f64; 2]) -> u32 {
    largest.min((2.0 * view[0].max(view[1])).max(2048.0) as u32)
}

/// What is in sight, on a grid.
pub(crate) fn in_sight(seen: Area) -> Area {
    [
        (seen[0] / SIGHT).floor() * SIGHT,
        (seen[1] / SIGHT).floor() * SIGHT,
        (seen[2] / SIGHT).ceil() * SIGHT,
        (seen[3] / SIGHT).ceil() * SIGHT,
    ]
}

/// The effects of a layer that change something at layer time `tau`, with their values in
/// pixels of the layer. `area` is what the layer fills, if that is known.
pub(crate) fn active(
    layer: &Layer,
    tau: Time,
    area: Option<Area>,
    color: impl Fn([f64; 3]) -> [f64; 3],
    linear: bool,
) -> Vec<Values> {
    // Places on a layer are counted from its origin.
    let size = area.map_or([0.0; 2], |a| [a[2].max(0.0), a[3].max(0.0)]);
    let area = area.unwrap_or_default();
    let mut out = Vec::new();
    for e in layer.effects.iter().filter(|e| e.enabled) {
        // What this build does not know stays in the project and leaves the layer as it is.
        let Some(d) = mish_effects::find(&e.kind) else {
            continue;
        };
        let get = |name: &str| {
            let p = layer.props.get(&Effect::prop(e.id, name));
            p.map(|p| value_at(p, tau))
        };
        let v = Values::new(d, size, get, &color).in_light(linear).on(area);
        let one = Picture {
            size: size.map(|n| n.clamp(1.0, f64::from(LARGEST)) as u32),
            scale: [1.0; 2],
        };
        if !(d.passes)(&v, &one).is_empty() {
            out.push(v);
        }
    }
    out
}

/// Where the pictures lie: that of the input, then those of the effects.
#[derive(Debug, PartialEq)]
struct Rects {
    all: Vec<Pixels>,
    /// How far around what is in sight they look, at most.
    reach: f64,
}

impl Rects {
    fn fit(&self, largest: u32) -> bool {
        let mut sides = self.all.iter().flat_map(|r| size_of(*r));
        sides.all(|n| n <= largest)
    }
}

/// `values` are in pixels of the picture, `area` is what the input fills, `seen` what is
/// wanted of the result. No picture leaves `bound`. `None` if nothing is to be seen.
fn rects(values: &[Values], area: Area, seen: Area, bound: Area, below: bool) -> Option<Rects> {
    let mut areas = vec![area];
    for v in values {
        areas.push((v.of().covers)(v, areas[areas.len() - 1]));
    }
    // An adjustment layer gives a picture as large as the frame, whatever is in it.
    let end = if below {
        seen
    } else {
        meet(areas[values.len()], seen)
    };
    if is_empty(end) {
        return None;
    }
    let mut needed = vec![end; values.len() + 1];
    for (i, v) in values.iter().enumerate().rev() {
        let read = (v.of().reads)(v, needed[i + 1]);
        needed[i] = meet(meet(read, areas[i]), bound);
    }
    let first = needed[0];
    let reach = if is_empty(first) {
        0.0
    } else {
        let sides = [
            seen[0] - first[0],
            seen[1] - first[1],
            first[2] - seen[2],
            first[3] - seen[3],
        ];
        sides.into_iter().fold(0.0, f64::max)
    };
    let mut all = Vec::new();
    // An effect may need nothing of its input: a pixel will do.
    let corner = [end[0], end[1], end[0] + 1.0, end[1] + 1.0];
    all.push(pixels(if is_empty(first) { corner } else { first }));
    for i in 0..values.len() {
        all.push(pixels(join(needed[i], needed[i + 1])));
    }
    Some(Rects { all, reach })
}

/// A layer's effects before its input is planned.
pub(crate) struct Chain {
    /// From the layer to the space the pictures lie in.
    pub map: [f64; 6],
    values: Vec<Values>,
    rects: Vec<Pixels>,
    /// How far around the frame an adjustment layer looks.
    pub reach: f64,
}

/// What a layer is drawn on for its effects.
pub(crate) enum Space {
    /// A picture of its own, with so many pixels to one of the layer. Made smaller if it
    /// would not fit.
    Own([f64; 2]),
    /// The pixels of the frame, `map` leading there from the layer.
    Frame([f64; 6]),
    /// The same, for what is below the layer.
    Below([f64; 6]),
}

impl Chain {
    /// `area`: what the layer fills in its own pixels, if that is known. `seen`: what is in
    /// sight, in pixels of the layer for [`Space::Own`], else in those of the frame.
    pub fn new(
        values: &[Values],
        space: Space,
        area: Option<Area>,
        seen: Area,
        largest: u32,
    ) -> Option<Chain> {
        if seen.iter().any(|v| !v.is_finite()) {
            return None;
        }
        let on = |map: [f64; 6]| values.iter().map(|v| v.in_picture(map)).collect::<Vec<_>>();
        if let Space::Own(scale) = space {
            let mut scale = scale;
            // Every time it is half as large: a picture never needs so many.
            for _ in 0..64 {
                let map = [scale[0], 0.0, 0.0, 0.0, scale[1], 0.0];
                let to = |a: Area| {
                    let k = [scale[0], scale[1], scale[0], scale[1]];
                    [0, 1, 2, 3].map(|i| (a[i] * k[i]).clamp(-FAR, FAR))
                };
                let area = area.map_or(EVERYWHERE, to);
                let r = rects(&on(map), area, in_sight(to(seen)), EVERYWHERE, false)?;
                if r.fit(largest) {
                    return Some(Chain {
                        map,
                        values: values.to_vec(),
                        rects: r.all,
                        reach: r.reach,
                    });
                }
                scale = scale.map(|s| s / 2.0);
            }
            return None;
        }
        let (map, below) = match space {
            Space::Below(m) => (m, true),
            Space::Frame(m) => (m, false),
            Space::Own(_) => return None,
        };
        let values_there = on(map);
        let largest = near(largest, [seen[2] - seen[0], seen[3] - seen[1]]);
        let r = rects(&values_there, EVERYWHERE, seen, EVERYWHERE, below)?;
        let r = if r.fit(largest) {
            r
        } else {
            // What lies farther from the frame than a texture holds is left out.
            let room =
                |i: usize| ((f64::from(largest) - (seen[i + 2] - seen[i])) / 2.0 - 16.0).max(0.0);
            let bound = mish_effects::grown(seen, [room(0), room(1)]);
            rects(&values_there, EVERYWHERE, seen, bound, below)?
        };
        Some(Chain {
            map,
            values: values.to_vec(),
            rects: r.all,
            reach: r.reach,
        })
    }

    /// The effects, in pixels of the layer.
    pub fn values(&self) -> &[Values] {
        &self.values
    }

    /// Where the input has to be drawn.
    pub fn from(&self) -> Pixels {
        self.rects[0]
    }

    /// Where the result lies.
    pub fn to(&self) -> Pixels {
        self.rects[self.rects.len() - 1]
    }

    /// `from` is where the input lies, if it is not where it was asked for. `maps` are the other
    /// layers that the effects read, one for each effect.
    pub fn plan(
        self,
        input: Option<Arc<CompPlan>>,
        from: Pixels,
        maps: Vec<Option<MapPlan>>,
    ) -> EffectsPlan {
        let mut k = Key::new();
        k.str("effects");
        k.u64(input.as_ref().map_or(0, |c| c.key));
        let place = |k: &mut Key, r: Pixels| {
            for v in r {
                k.u64(v as u64);
            }
        };
        place(&mut k, from);
        let mut steps = Vec::new();
        let maps = maps.into_iter().chain(std::iter::repeat(None));
        for ((v, rect), other) in self.values.iter().zip(&self.rects[1..]).zip(maps) {
            let mut map = self.map;
            map[2] -= rect[0] as f64;
            map[5] -= rect[1] as f64;
            let values = v.in_picture(map);
            let picture = Picture {
                size: size_of(*rect),
                scale: [map[0].hypot(map[1]), map[3].hypot(map[4])].map(|v| v.min(FAR)),
            };
            let origin = [map[2], map[5]].map(|v| v.clamp(-FAR, FAR));
            let passes = (v.of().passes)(&values, &picture);
            k.str(v.of().id);
            k.u64(mish_effects::shader_version(v.of()));
            place(&mut k, *rect);
            k.f64s(&[origin[0], origin[1], picture.scale[0], picture.scale[1]]);
            k.u64(values.is_linear().into());
            for p in values.layer() {
                k.f64s(&p);
            }
            if let Some(file) = values.file() {
                k.str(&file.to_string_lossy());
            }
            for own in values.all() {
                k.f64s(own);
            }
            let other = other.and_then(|m| {
                let to = compose(&m.to, &invert(&map)?);
                Some(MapPlan { to, ..m })
            });
            k.u64(other.is_some().into());
            if let Some(m) = &other {
                k.u64(m.comp.key);
                k.f64s(&m.to);
            }
            for p in &passes {
                k.str(p.entry);
                k.u64(p.table.into());
                k.u64(p.shrink.into());
                k.f64s(&p.numbers.map(f64::from));
                for i in &p.inputs {
                    k.u64(match i {
                        Input::Source => 0,
                        Input::Pass(n) => *n as u64 + 1,
                        Input::Layer => u64::MAX,
                    });
                }
            }
            steps.push(Step {
                values,
                picture,
                rect: *rect,
                origin,
                passes,
                map: other,
            });
        }
        EffectsPlan {
            key: k.finish(),
            input,
            from,
            steps,
        }
    }
}

impl EffectsPlan {
    /// See [`CompPlan::work`].
    pub fn work(&self) -> f64 {
        let own: f64 = self.steps.iter().map(Step::work).sum();
        own + self.input.as_ref().map_or(0.0, |c| c.work())
    }
}

impl Step {
    fn work(&self) -> f64 {
        let px = self.picture.size.map(f64::from);
        let one = |p: &Pass| {
            let shrink = f64::from(p.shrink.max(1));
            p.work * px[0] * px[1] / (shrink * shrink)
        };
        let own: f64 = self.passes.iter().map(one).sum();
        own + self.map.as_ref().map_or(0.0, |m| m.comp.work())
    }
}
