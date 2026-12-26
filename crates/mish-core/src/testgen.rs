// SPDX-License-Identifier: GPL-3.0-only
//! Random commands for property tests (feature `testgen`).
//!
//! Commands are drawn against the current project, so most of them apply; some are
//! invalid on purpose (wrong ids, cycles, bad values) to check that failures change nothing.

use crate::Id;
use crate::animator::{Animator, Join, RangeShape, Selector, SelectorKind, Unit};
use crate::command::{Command, LayerRef};
use crate::drawing::{
    FillRule, LineCap, LineJoin, Mask, MaskMode, PaintKind, Shape, ShapeKind, StrokeWidth,
};
use crate::effect::Effect;
use crate::layer::{
    AutoOrient, BlendMode, Layer, LayerKind, LightType, Marker, MatteMode, Stretch, Switch,
    TextPath, TrackMatte, props,
};
use crate::letters::Letters;
use crate::project::{
    AlphaMode, BitDepth, CompSettings, FieldMode, Footage, FootageMeta, ItemKind, Project,
    ProjectSettings,
};
use crate::property::{
    Ease, Expression, Interp, Keyframe, PropGroup, PropNode, Property, path, temporal_dims,
};
use crate::time::{FLICKS_PER_SECOND, FrameRate, Time};
use crate::value::{BezierPath, Gradient, GradientStop, Value, ValueKind};

/// SplitMix64: small, fast, deterministic.
#[derive(Clone, Debug)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        Rng(seed)
    }

    pub fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// Uniform in `0..n` (n > 0).
    pub fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n.max(1) as u64) as usize
    }

    pub fn chance(&mut self, percent: u32) -> bool {
        self.below(100) < percent as usize
    }

    /// A value with few significant digits, like a user would type, plus some odd ones.
    pub fn num(&mut self) -> f64 {
        match self.below(6) {
            0 => 0.0,
            1 => (self.below(2001) as f64 - 1000.0) / 4.0,
            2 => self.next_u64() as f64 / u64::MAX as f64,
            3 => (self.below(200_001) as f64 - 100_000.0) * 1e-3,
            4 => f64::from_bits(0x3FF0_0000_0000_0000 | (self.next_u64() >> 12)) - 1.0,
            _ => -(self.below(10) as f64) * 1e7,
        }
    }

    pub fn pick<T: Clone>(&mut self, items: &[T]) -> Option<T> {
        if items.is_empty() {
            None
        } else {
            Some(items[self.below(items.len())].clone())
        }
    }

    fn time(&mut self) -> Time {
        Time(self.below(20 * 30) as i64 * FLICKS_PER_SECOND / 30)
    }

    fn name(&mut self) -> String {
        const PARTS: [&str; 8] = ["Main", "Слой", "bg", "Title", "日本", "x", "", "Null 1"];
        format!(
            "{} {}",
            self.pick(&PARTS).unwrap_or_default(),
            self.below(100)
        )
    }
}

/// A text, some letters of which have a size or a colour of their own.
fn written(rng: &mut Rng) -> LayerKind {
    let text = rng.name();
    let mut letters = Letters::default();
    let ends: Vec<usize> = text.char_indices().map(|(i, _)| i).collect();
    for _ in 0..rng.below(4) {
        let (Some(a), Some(b)) = (rng.pick(&ends), rng.pick(&ends)) else {
            break;
        };
        let (name, v) = match rng.below(5) {
            0 | 1 => (props::FONT_SIZE, Value::Scalar(rng.num())),
            2 => (props::LETTER_CASE, Value::Enum(rng.below(4) as u32)),
            3 => ("axis_wght", Value::Scalar(rng.num())),
            _ => (props::FILL_COLOR, Value::Color([rng.num(); 4])),
        };
        letters.set(a.min(b)..a.max(b), name, Some(&v));
    }
    LayerKind::Text { text, letters }
}

fn settings(rng: &mut Rng) -> CompSettings {
    let rates = [
        FrameRate::FPS_24,
        FrameRate::FPS_29_97,
        FrameRate::FPS_30,
        FrameRate::FPS_59_94,
    ];
    CompSettings {
        width: 1 + rng.below(4000) as u32,
        height: 1 + rng.below(4000) as u32,
        pixel_aspect: [1 + rng.below(3) as u32, 1 + rng.below(2) as u32],
        frame_rate: rng.pick(&rates).unwrap_or(FrameRate::FPS_30),
        duration: Time((1 + rng.below(60)) as i64 * FLICKS_PER_SECOND),
        start_time: Time::ZERO,
        background: [rng.num(), rng.num(), rng.num()],
        motion_blur: crate::project::MotionBlur {
            enabled: rng.chance(50),
            shutter_angle: rng.below(721) as f64,
            shutter_phase: rng.below(721) as f64 - 360.0,
            samples: 2 + rng.below(63) as u32,
        },
    }
}

fn value(rng: &mut Rng, kind: ValueKind, layers: &[Id]) -> Value {
    match kind {
        ValueKind::Scalar => Value::Scalar(rng.num()),
        ValueKind::Vec2 => Value::Vec2([rng.num(), rng.num()]),
        ValueKind::Vec3 => Value::Vec3([rng.num(), rng.num(), rng.num()]),
        ValueKind::Color => Value::Color([rng.num(), rng.num(), rng.num(), rng.num()]),
        ValueKind::Path => {
            let n = rng.below(5);
            let mut pts = || (0..n).map(|_| [rng.num(), rng.num()]).collect::<Vec<_>>();
            let (vertices, in_tangents, out_tangents) = (pts(), pts(), pts());
            let soft = if rng.chance(30) { n } else { 0 };
            Value::Path(BezierPath {
                vertices,
                in_tangents,
                out_tangents,
                closed: rng.chance(50),
                feather: (0..soft).map(|_| rng.num()).collect(),
            })
        }
        ValueKind::Gradient => {
            let mut at: Vec<f64> = (0..1 + rng.below(4)).map(|_| rng.num()).collect();
            at.sort_by(f64::total_cmp);
            let stop = |at| GradientStop {
                at,
                color: [rng.num(), rng.num(), rng.num(), rng.num()],
            };
            Value::Gradient(Gradient {
                stops: at.into_iter().map(stop).collect(),
            })
        }
        ValueKind::Text => Value::Text(rng.name()),
        ValueKind::Enum => Value::Enum(rng.below(30) as u32),
        ValueKind::Layer => Value::Layer(if rng.chance(30) {
            None
        } else {
            rng.pick(layers)
        }),
    }
}

fn keyframe(rng: &mut Rng, kind: ValueKind, spatial: bool, layers: &[Id]) -> Keyframe {
    let dims = temporal_dims(kind, spatial);
    let interps = [Interp::Linear, Interp::Bezier, Interp::Hold];
    let ease = |rng: &mut Rng| -> Vec<Ease> {
        (0..dims)
            .map(|_| Ease::new(rng.num(), rng.below(1001) as f64 / 1000.0))
            .collect()
    };
    let mut k = Keyframe::linear(rng.time(), value(rng, kind, layers), dims);
    k.in_interp = rng.pick(&interps).unwrap_or(Interp::Linear);
    k.out_interp = rng.pick(&interps).unwrap_or(Interp::Linear);
    k.in_ease = ease(rng);
    k.out_ease = ease(rng);
    k.auto_bezier = rng.chance(20);
    k.continuous = rng.chance(20);
    k.roving = spatial && rng.chance(20);
    if spatial {
        k.spatial_in = [rng.num(), rng.num(), rng.num()];
        k.spatial_out = [rng.num(), rng.num(), rng.num()];
        k.spatial_auto = rng.chance(30);
    }
    k
}

fn markers(rng: &mut Rng) -> Vec<Marker> {
    (0..rng.below(3))
        .map(|_| Marker {
            time: rng.time(),
            duration: rng.time(),
            comment: rng.name(),
            label: rng.below(16) as u8,
        })
        .collect()
}

/// A random change to the masks or the shapes of a layer.
fn drawing(p: &Project, rng: &mut Rng, at: LayerRef, layer: Option<&Layer>) -> Command {
    let masks: Vec<Id> = layer.map_or_else(Vec::new, |l| l.masks.iter().map(|m| m.id).collect());
    let shapes: Vec<Shape> = layer.map_or_else(Vec::new, |l| {
        l.shapes.iter().flat_map(Shape::walk).cloned().collect()
    });
    let new = p.peek_id();
    let id = |rng: &mut Rng, all: &[Id]| {
        let bogus = Id(new.0 + 7);
        rng.pick(all).unwrap_or(bogus)
    };
    let groups: Vec<Id> = shapes
        .iter()
        .filter(|s| s.items().is_some())
        .map(|s| s.id)
        .collect();
    let ids: Vec<Id> = shapes.iter().map(|s| s.id).collect();
    let parent = |rng: &mut Rng| {
        if rng.chance(50) {
            None
        } else {
            rng.pick(&groups)
        }
    };
    let kind = |rng: &mut Rng| {
        let paint = rng
            .pick(&[PaintKind::Color, PaintKind::Linear, PaintKind::Radial])
            .unwrap_or_default();
        match rng.below(10) {
            0 => ShapeKind::Rectangle,
            1 => ShapeKind::Ellipse,
            2 => ShapeKind::Polygon {
                star: rng.chance(50),
            },
            3 => ShapeKind::Path,
            4 => ShapeKind::Fill {
                paint,
                rule: FillRule::EvenOdd,
            },
            5 => ShapeKind::Stroke {
                paint,
                cap: LineCap::Round,
                join: LineJoin::Bevel,
                width: rng
                    .pick(&[
                        StrokeWidth::Even,
                        StrokeWidth::Taper,
                        StrokeWidth::Wave,
                        StrokeWidth::TaperAndWave,
                    ])
                    .unwrap_or_default(),
            },
            6 | 7 => ShapeKind::Group {
                items: Default::default(),
            },
            _ => rng
                .pick(&ShapeKind::operations())
                .unwrap_or(ShapeKind::Pucker),
        }
    };
    let mask = |rng: &mut Rng, id: Id| Mask {
        mode: rng.pick(&MaskMode::ALL).unwrap_or_default(),
        inverted: rng.chance(50),
        ..Mask::new(id, rng.name())
    };
    match rng.below(9) {
        0 | 1 => {
            let path = match value(rng, ValueKind::Path, &[]) {
                Value::Path(p) => p,
                _ => BezierPath::default(),
            };
            Command::AddMask {
                at,
                index: rng.below(masks.len() + 2),
                mask: mask(rng, new),
                props: Mask::props(path),
            }
        }
        2 => Command::RemoveMask {
            at,
            mask: id(rng, &masks),
        },
        3 => Command::MoveMask {
            at,
            mask: id(rng, &masks),
            index: rng.below(masks.len() + 1),
        },
        4 => {
            let old = id(rng, &masks);
            Command::SetMask {
                at,
                mask: mask(rng, old),
            }
        }
        5 | 6 => {
            // Sometimes a group with something in it.
            let inner = Shape::new(Id(new.0 + 1), rng.name(), kind(rng));
            let mut shape = Shape::new(new, rng.name(), kind(rng));
            if let ShapeKind::Group { items } = &mut shape.kind {
                items.push_back(inner);
            }
            let mut props = PropGroup::default();
            for s in shape.walk() {
                let own = PropNode::Group(s.kind.props());
                props.0.insert(s.id.0.to_string(), own);
            }
            Command::AddShape {
                at,
                parent: parent(rng),
                index: rng.below(4),
                shape,
                props,
            }
        }
        7 => match rng.pick(&shapes) {
            Some(old) if rng.chance(60) => Command::SetShape {
                at,
                shape: Shape {
                    kind: kind(rng),
                    ..old
                },
            },
            _ => Command::RemoveShape {
                at,
                shape: id(rng, &ids),
            },
        },
        _ => Command::MoveShape {
            at,
            shape: id(rng, &ids),
            parent: parent(rng),
            index: rng.below(3),
        },
    }
}

/// A random change to the effects of a layer: kinds that this build knows and others, with
/// parameters that fit and some that do not.
fn effect(p: &Project, rng: &mut Rng, at: LayerRef, layer: Option<&Layer>) -> Command {
    let all: Vec<Effect> = layer.map_or_else(Vec::new, |l| l.effects.iter().cloned().collect());
    let new = p.peek_id();
    let old = rng
        .pick(&all)
        .unwrap_or_else(|| Effect::new(Id(new.0 + 7), "tint"));
    match rng.below(6) {
        0..=2 => {
            let kinds = ["tint", "tint", "org.example.unknown", "Not a kind"];
            let mut props = PropGroup::default();
            for (name, kind) in [
                ("amount", ValueKind::Scalar),
                ("black", ValueKind::Color),
                ("white", ValueKind::Color),
                ("other", ValueKind::Vec2),
            ] {
                if rng.chance(60) {
                    let kind = if rng.chance(90) {
                        kind
                    } else {
                        ValueKind::Text
                    };
                    props.insert(&path(&[name]), Property::new(value(rng, kind, &[])));
                }
            }
            Command::AddEffect {
                at,
                index: rng.below(all.len() + 2),
                effect: Effect::new(new, rng.pick(&kinds).unwrap_or_default()),
                props,
            }
        }
        3 => Command::RemoveEffect { at, effect: old.id },
        4 => Command::MoveEffect {
            at,
            effect: old.id,
            index: rng.below(all.len() + 1),
        },
        _ => Command::SetEffect {
            at,
            effect: Effect {
                name: rng.name(),
                enabled: rng.chance(70),
                ..old
            },
        },
    }
}

/// A random change to the animators of a text, with properties that fit and some that do not.
fn animator(p: &Project, rng: &mut Rng, at: LayerRef, layer: Option<&Layer>) -> Command {
    let all: Vec<Animator> = layer.map_or_else(Vec::new, |l| l.animators.iter().cloned().collect());
    let new = p.peek_id().0;
    let old = rng
        .pick(&all)
        .unwrap_or_else(|| Animator::new(Id(new + 7), Id(new + 8)));
    let units = [
        Unit::Letters,
        Unit::LettersWithoutSpaces,
        Unit::Words,
        Unit::Lines,
    ];
    let change = |rng: &mut Rng, mut a: Animator, new: u64| {
        a.around = rng.pick(&units).unwrap_or_default();
        a.enabled = rng.chance(80);
        a.name = rng.name();
        if rng.chance(30) {
            a.selectors.pop();
        }
        if rng.chance(50) {
            let shapes = [RangeShape::Square, RangeShape::Smooth, RangeShape::RampUp];
            let kind = match rng.chance(50) {
                true => SelectorKind::WIGGLE,
                false => SelectorKind::Range {
                    shape: rng.pick(&shapes).unwrap_or_default(),
                    counted: rng.chance(50),
                    shuffled: rng.chance(50),
                },
            };
            let mut s = Selector::new(Id(new + 2), kind);
            s.unit = rng.pick(&units).unwrap_or_default();
            s.join = rng
                .pick(&[Join::Add, Join::Subtract, Join::Max])
                .unwrap_or_default();
            a.selectors.push(s);
        }
        a
    };
    let props = |rng: &mut Rng, a: &Animator, from: u64| {
        let mut out = PropGroup::default();
        let own = std::iter::once((a.id, Animator::defaults()));
        let selectors = a.selectors.iter().map(|s| (s.id, s.kind.defaults()));
        for (id, all) in own.chain(selectors).filter(|(id, _)| id.0 >= from) {
            for (name, mut prop) in all {
                if !rng.chance(40) {
                    continue;
                }
                prop.value = value(rng, prop.kind, &[]);
                out.insert(&path(&[&id.0.to_string(), name]), prop);
            }
        }
        if rng.chance(5) {
            let stray = Property::new(Value::Scalar(1.0));
            out.insert(&path(&["999999", "start"]), stray);
        }
        out
    };
    if rng.chance(15) {
        let masks: Vec<Id> =
            layer.map_or_else(Vec::new, |l| l.masks.iter().map(|m| m.id).collect());
        let mask = rng.pick(&masks).unwrap_or(Id(new + 7));
        let path = rng.chance(80).then(|| TextPath {
            reversed: rng.chance(50),
            upright: rng.chance(50),
            spread: rng.chance(50),
            ..TextPath::new(mask)
        });
        return Command::SetTextPath { at, path };
    }
    match rng.below(6) {
        0..=2 => {
            let a = change(rng, Animator::new(Id(new), Id(new + 1)), new);
            Command::AddAnimator {
                at,
                index: rng.below(all.len() + 2),
                props: props(rng, &a, new),
                animator: a,
            }
        }
        3 => Command::RemoveAnimator {
            at,
            animator: old.id,
        },
        4 => Command::MoveAnimator {
            at,
            animator: old.id,
            index: rng.below(all.len() + 1),
        },
        _ => {
            let a = change(rng, old, new);
            Command::SetAnimator {
                at,
                props: props(rng, &a, new),
                animator: a,
            }
        }
    }
}

/// A random command against `p`.
pub fn command(p: &Project, rng: &mut Rng) -> Command {
    let folders: Vec<Id> = p
        .items
        .iter()
        .filter(|(_, i)| matches!(i.kind, ItemKind::Folder))
        .map(|(id, _)| *id)
        .collect();
    let footage: Vec<Id> = p
        .items
        .iter()
        .filter(|(_, i)| matches!(i.kind, ItemKind::Footage(_)))
        .map(|(id, _)| *id)
        .collect();
    let comps: Vec<Id> = p.comps().map(|(id, _, _)| id).collect();
    let items: Vec<Id> = p.items.keys().copied().collect();
    // Sometimes an id that does not exist.
    let bogus = Id(p.next_id + rng.below(3) as u64);
    let folder = |rng: &mut Rng| {
        if rng.chance(50) {
            None
        } else {
            rng.pick(&folders)
        }
    };
    let new_id = if rng.chance(95) {
        p.peek_id()
    } else {
        rng.pick(&items).unwrap_or(bogus)
    };

    // Item-level commands while there is little to work with, layer-level after.
    let layered: Vec<LayerRef> = p
        .comps()
        .flat_map(|(cid, _, c)| {
            c.layers.keys().map(move |l| LayerRef {
                comp: cid,
                layer: *l,
            })
        })
        .collect();
    let roll = rng.below(100);
    if comps.is_empty() || roll < 15 || (layered.is_empty() && roll < 40) {
        return match rng.below(9) {
            0 => Command::AddFolder {
                id: new_id,
                name: rng.name(),
                parent: folder(rng),
            },
            1 => Command::AddFootage {
                id: new_id,
                name: rng.name(),
                parent: folder(rng),
                footage: Footage {
                    path: format!("/media/clip{}.mov", rng.below(50)),
                    sequence: if rng.chance(30) {
                        Some([1, 1 + rng.below(100) as u32])
                    } else {
                        None
                    },
                    frame_rate: if rng.chance(30) {
                        Some(FrameRate::FPS_25)
                    } else {
                        None
                    },
                    alpha: rng
                        .pick(&[
                            AlphaMode::Straight,
                            AlphaMode::Premultiplied,
                            AlphaMode::Ignore,
                        ])
                        .unwrap_or_default(),
                    pixel_aspect: [1, 1],
                    color_space: None,
                    loops: 1 + rng.below(3) as u32,
                    proxy: None,
                    use_proxy: false,
                    fields: rng
                        .pick(&[FieldMode::Off, FieldMode::UpperFirst, FieldMode::LowerFirst])
                        .unwrap_or_default(),
                    meta: rng.chance(50).then(|| FootageMeta {
                        width: 1 + rng.below(4000) as u32,
                        height: 1 + rng.below(4000) as u32,
                        frames: 1 + rng.below(1000) as u64,
                        frame_rate: FrameRate::FPS_29_97,
                        duration: Time(rng.below(1000) as i64 * 1_000_000),
                        has_video: true,
                        has_audio: rng.chance(50),
                        still: false,
                    }),
                },
            },
            2 | 3 => Command::AddComp {
                id: new_id,
                name: rng.name(),
                parent: folder(rng),
                settings: settings(rng),
            },
            4 => Command::RenameItem {
                id: rng.pick(&items).unwrap_or(bogus),
                name: rng.name(),
            },
            5 => Command::MoveItem {
                id: rng.pick(&items).unwrap_or(bogus),
                parent: folder(rng),
            },
            6 => Command::RemoveItem {
                id: rng.pick(&items).unwrap_or(bogus),
            },
            7 => Command::SetCompSettings {
                comp: rng.pick(&comps).unwrap_or(bogus),
                settings: settings(rng),
            },
            _ => Command::SetProjectSettings {
                settings: ProjectSettings {
                    bit_depth: rng
                        .pick(&[BitDepth::Eight, BitDepth::Sixteen, BitDepth::ThirtyTwo])
                        .unwrap_or_default(),
                    working_space: if rng.chance(50) {
                        Some("ACEScg".into())
                    } else {
                        None
                    },
                    linear_blending: rng.chance(50),
                },
            },
        };
    }

    if layered.is_empty() || roll < 50 {
        let comp = rng.pick(&comps).unwrap_or(bogus);
        let len = p.comp(comp).map_or(0, |c| c.order.len());
        let dur = p
            .comp(comp)
            .map_or(Time(FLICKS_PER_SECOND), |c| c.settings.duration);
        let kind = match rng.below(9) {
            0 => LayerKind::Solid {
                color: [rng.num(), rng.num(), rng.num(), 1.0],
                width: 1920,
                height: 1080,
            },
            1 => LayerKind::Footage {
                item: rng.pick(&footage).unwrap_or(bogus),
            },
            2 => LayerKind::Comp {
                item: rng.pick(&comps).unwrap_or(bogus),
            },
            3 => LayerKind::Shape,
            4 => written(rng),
            5 => LayerKind::Camera {
                two_node: rng.chance(50),
            },
            6 => LayerKind::Light {
                light: rng
                    .pick(&[
                        LightType::Parallel,
                        LightType::Spot,
                        LightType::Point,
                        LightType::Ambient,
                    ])
                    .unwrap_or(LightType::Point),
            },
            7 => LayerKind::Model {
                item: rng.pick(&footage).unwrap_or(bogus),
            },
            _ => LayerKind::Null,
        };
        let mut layer = Layer::new(rng.name(), kind, Time::ZERO, dur);
        layer.switches.adjustment = rng.chance(10);
        return Command::AddLayer {
            comp,
            id: new_id,
            index: rng.below(len + 1),
            layer: Box::new(layer),
        };
    }

    let at = rng.pick(&layered).unwrap_or(LayerRef {
        comp: bogus,
        layer: bogus,
    });
    let comp = p.comp(at.comp);
    let siblings: Vec<Id> = comp
        .map(|c| c.layers.keys().copied().collect())
        .unwrap_or_default();
    let layer = comp.and_then(|c| c.layers.get(&at.layer));
    let props: Vec<(Vec<String>, ValueKind, bool)> = layer
        .map(|l| {
            l.props
                .walk()
                .into_iter()
                .map(|(path, p)| (path, p.kind, p.spatial))
                .collect()
        })
        .unwrap_or_default();
    let switches = [
        Switch::Visible,
        Switch::Audio,
        Switch::Solo,
        Switch::Shy,
        Switch::Lock,
        Switch::Adjustment,
        Switch::ThreeD,
        Switch::Collapse,
        Switch::MotionBlur,
        Switch::Guide,
    ];
    if rng.chance(20) {
        return drawing(p, rng, at, layer);
    }
    if rng.chance(10) {
        return effect(p, rng, at, layer);
    }
    let is_text = layer.is_some_and(|l| matches!(l.kind, LayerKind::Text { .. }));
    if rng.chance(if is_text { 25 } else { 1 }) {
        return animator(p, rng, at, layer);
    }
    match rng.below(23) {
        20 => Command::SetBlendMode {
            at,
            mode: rng.pick(&BlendMode::ALL).unwrap_or_default(),
        },
        21 => Command::SetTrackMatte {
            at,
            matte: if rng.chance(30) {
                None
            } else {
                rng.pick(&siblings).map(|layer| TrackMatte {
                    layer,
                    mode: rng
                        .pick(&[
                            MatteMode::Alpha,
                            MatteMode::AlphaInverted,
                            MatteMode::Luma,
                            MatteMode::LumaInverted,
                        ])
                        .unwrap_or_default(),
                })
            },
        },
        22 => Command::SetPreserveTransparency {
            at,
            on: rng.chance(50),
        },
        0 => Command::RemoveLayer { at },
        1 => Command::MoveLayer {
            at,
            index: rng.below(siblings.len() + 1),
        },
        2 => Command::RenameLayer {
            at,
            name: rng.name(),
        },
        3 => Command::SetLayerLabel {
            at,
            label: rng.below(16) as u8,
        },
        // Unlock more often than lock, so locked layers do not freeze the test.
        4 | 5 => {
            let switch = rng.pick(&switches).unwrap_or(Switch::Visible);
            let on = if switch == Switch::Lock {
                rng.chance(20)
            } else {
                rng.chance(50)
            };
            Command::SetSwitch { at, switch, on }
        }
        6 => Command::SetParent {
            at,
            parent: if rng.chance(30) {
                None
            } else {
                rng.pick(&siblings)
            },
        },
        7 => {
            let a = rng.time();
            let b = rng.time();
            let stretch = rng
                .pick(&[
                    Stretch::NORMAL,
                    Stretch::REVERSED,
                    Stretch { num: 2, den: 1 },
                    Stretch { num: 1, den: 3 },
                ])
                .unwrap_or(Stretch::NORMAL);
            Command::SetTiming {
                at,
                in_point: a.min(b),
                out_point: a.max(b),
                start_time: rng.time(),
                stretch,
            }
        }
        8 => Command::SetAutoOrient {
            at,
            mode: if rng.chance(50) {
                AutoOrient::AlongPath
            } else {
                AutoOrient::Off
            },
        },
        9 => Command::SetLayerMarkers {
            at,
            markers: markers(rng),
        },
        10 => Command::SetCompMarkers {
            comp: at.comp,
            markers: markers(rng),
        },
        11 => {
            let separated = !layer.is_some_and(|l| l.position_separated);
            let position = if separated {
                (0..3)
                    .map(|_| Property::new(Value::Scalar(rng.num())))
                    .collect()
            } else {
                vec![Property::spatial(Value::Vec3([
                    rng.num(),
                    rng.num(),
                    rng.num(),
                ]))]
            };
            Command::SetPositionSeparated {
                at,
                separated,
                position,
            }
        }
        12 | 13 => {
            let (path, kind, _) =
                rng.pick(&props)
                    .unwrap_or((vec!["nope".into()], ValueKind::Scalar, false));
            // Mostly the right kind, sometimes the wrong one.
            let kind = if rng.chance(90) {
                kind
            } else {
                ValueKind::Text
            };
            Command::SetValue {
                at,
                path,
                value: value(rng, kind, &siblings),
            }
        }
        14..=16 => {
            let (path, kind, spatial) =
                rng.pick(&props)
                    .unwrap_or((vec!["nope".into()], ValueKind::Scalar, false));
            Command::SetKey {
                at,
                path,
                key: keyframe(rng, kind, spatial, &siblings),
            }
        }
        17 => {
            let (path, _, _) =
                rng.pick(&props)
                    .unwrap_or((vec!["nope".into()], ValueKind::Scalar, false));
            let time = layer
                .and_then(|l| l.props.get(&path))
                .and_then(|p| rng.pick(&p.keys.iter().map(|k| k.time).collect::<Vec<_>>()))
                .unwrap_or(Time::ZERO);
            Command::RemoveKey { at, path, time }
        }
        18 => {
            let kinds = [
                ValueKind::Scalar,
                ValueKind::Color,
                ValueKind::Path,
                ValueKind::Enum,
                ValueKind::Layer,
                ValueKind::Text,
            ];
            let kind = rng.pick(&kinds).unwrap_or(ValueKind::Scalar);
            let name = format!("p{}", rng.below(4));
            let prop_path = if rng.chance(20) {
                path(&[props::TIME_REMAP])
            } else {
                vec!["extra".into(), format!("x{}", rng.below(3)), name]
            };
            let kind = if prop_path[0] == props::TIME_REMAP {
                ValueKind::Scalar
            } else {
                kind
            };
            Command::InsertProperty {
                at,
                path: prop_path,
                prop: Property::new(value(rng, kind, &siblings)),
            }
        }
        _ => {
            let none = (vec!["nope".into()], ValueKind::Scalar, false);
            if rng.chance(40) {
                let (path, _, _) = rng.pick(&props).unwrap_or(none);
                Command::RemoveProperty { at, path }
            } else if rng.chance(40) {
                let (path, _, _) = rng.pick(&props).unwrap_or(none);
                let texts = [
                    "value",
                    "time * 10",
                    "wiggle(2, 30)",
                    "",
                    "(",
                    "while (1);",
                    "[value, value]",
                    "loopOut()",
                    "thisComp.layer(index - 1).position",
                    "thisComp.layer(index + 1).transform.opacity.valueAtTime(time - 1)",
                    "effect(1)(1) + 1",
                    "toComp(anchorPoint)",
                    "hasParent ? parent.scale : sourceRectAtTime()",
                    "posterizeTime(2); random(100)",
                ];
                let expression = rng.pick(&texts).filter(|_| rng.chance(80));
                Command::SetExpression {
                    at,
                    path,
                    expression: expression.map(|t| Expression {
                        text: t.to_owned(),
                        enabled: rng.chance(80),
                    }),
                }
            } else {
                let n = 1 + rng.below(3);
                let commands = (0..n).map(|_| command(p, rng)).collect();
                Command::Batch {
                    label: "cmd-batch".into(),
                    commands,
                }
            }
        }
    }
}
