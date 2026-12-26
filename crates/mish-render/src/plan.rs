// SPDX-License-Identifier: GPL-3.0-only
//! The render graph: what to draw for one frame, built on the CPU from the model.
//!
//! A [`CompPlan`] is a list of [`LayerPlan`]s, bottom layer first. Every node carries a key:
//! a hash of everything that decides its pixels, its inputs' keys included. Equal keys mean
//! equal pixels, which is what the cache and the "edit the top layer, reuse the rest" rule
//! rely on. Building a plan touches no GPU, so it is tested without one.

use crate::blend::{BlendMode, BlendParams};
use crate::effects::{self, Chain, EffectsPlan, MapPlan, Space, Step};
use crate::vector::{self, MaskPlan, Place, ShapePlan};
use crate::window::{LARGEST, Piece, Window};
use mish_anim::eval::value_at;
use mish_anim::time::{is_active, layer_time, source_seconds};
use mish_anim::transform::{Mat4, transform_at, world_matrix};
use mish_color::Conversion;
use mish_core::effect::Effect;
use mish_core::layer::{LayerKind, MatteMode, props};
use mish_core::project::{AlphaMode, BitDepth, ItemKind};
use mish_core::property::PropNode;
use mish_core::value::Value;
use mish_core::{Comp, Id, Layer, Project, Time};
use mish_expr::Evaluator;
use mish_vector::kurbo::{Affine as Map, Point, Rect};
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// The space that letters with colours of their own are in.
const PICTURES: &str = "sRGB Encoded Rec.709 (sRGB)";
/// Largest number of motion blur samples (the shader's array size).
pub const MAX_SAMPLES: usize = 128;
/// A layer reads its source for at most so many samples of all pixels of the frame, unless
/// the composition asks for more: a graphics card that takes seconds is reset by the system.
const MOST_READ: f64 = (1u64 << 30) as f64;
/// Times at which it is looked how far a layer moves while the shutter is open.
const PROBES: usize = 9;
/// Layers whose movement is looked at in a frame. What is beyond counts as standing still.
const MAX_PROBED: usize = 20_000;
/// A nested composition is drawn at most this many times while the shutter is open.
const MAX_MOMENTS: usize = 16;
/// The picture of a layer for the effect of another may always have so many pixels a side.
const LEAST_MAP: f64 = 256.0;
/// How far, in render pixels, a layer and what is in it both move between those times.
const MOMENT_STEP: f64 = 2.0;
/// Nesting deeper than this is refused (validation forbids cycles; this bounds the work).
pub const MAX_DEPTH: usize = 64;
/// A frame of more layers than this is refused. Collapsed compositions in each other can
/// multiply to more than any machine would ever draw.
pub const MAX_LAYERS: usize = 100_000;

/// How the working space treats color.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum WorkingColor {
    /// No color management. With `linear`, colors are linearized from sRGB on the way in
    /// and encoded back on the way out, so blending happens in linear light.
    Unmanaged { linear: bool },
    /// OCIO: `space` of `config` is the working space; footage converts into it.
    Managed { config: String, space: String },
}

impl WorkingColor {
    pub fn of(project: &Project) -> WorkingColor {
        match &project.settings.working_space {
            Some(space) => WorkingColor::Managed {
                config: mish_color::ACES_2_0.to_owned(),
                space: space.clone(),
            },
            None => WorkingColor::Unmanaged {
                linear: project.settings.linear_blending,
            },
        }
    }
}

/// Quality settings of one render.
#[derive(Clone, Debug, PartialEq)]
pub struct RenderSettings {
    /// Render at 1/`downsample` of the composition size (preview resolution). At least 1.
    pub downsample: u32,
    /// Honor motion blur (draft previews turn it off).
    pub motion_blur: bool,
    /// Draw guide layers (the viewer does, exports do not).
    pub guides: bool,
    /// Leave the composition's background out, so its alpha shows (the viewer's
    /// transparency grid and alpha channel).
    pub transparent: bool,
    /// Render only this part of the composition: left, top, width and height in
    /// composition pixels. The frame is then the size of [`region_pixels`].
    pub region: Option<[u32; 4]>,
    /// Compositions with a longer side than this are drawn in parts. Anything but
    /// [`LARGEST`] is for tests.
    pub largest: u32,
}

/// The render pixels a region of a composition covers at 1/`downsample`: left, top, width
/// and height. They lie on the grid of the whole frame, so they are the same pixels. A
/// region that misses the composition gives the whole frame.
pub fn region_pixels(size: [u32; 2], region: Option<[u32; 4]>, downsample: u32) -> [u32; 4] {
    let d = downsample.max(1);
    let whole = [0, 0, size[0].div_ceil(d).max(1), size[1].div_ceil(d).max(1)];
    let Some([x, y, w, h]) = region else {
        return whole;
    };
    let (right, bottom) = (
        x.saturating_add(w).min(size[0]),
        y.saturating_add(h).min(size[1]),
    );
    if x >= right || y >= bottom {
        return whole;
    }
    let (x0, y0) = (x / d, y / d);
    [x0, y0, right.div_ceil(d) - x0, bottom.div_ceil(d) - y0]
}

impl Default for RenderSettings {
    fn default() -> RenderSettings {
        RenderSettings {
            downsample: 1,
            motion_blur: true,
            guides: false,
            transparent: false,
            region: None,
            largest: LARGEST,
        }
    }
}

fn text_prop(layer: &Layer, name: &str, tau: Time) -> Option<mish_core::value::Value> {
    layer
        .props
        .get(&mish_core::property::path(&[props::TEXT, name]))
        .map(|p| mish_anim::eval::value_at(p, tau))
}

/// A Text property of a layer at layer time `tau`, the default one if it is not stored.
pub(crate) fn text_value(layer: &Layer, name: &str, tau: Time) -> Option<mish_core::value::Value> {
    text_prop(layer, name, tau).or_else(|| mish_core::layer::text_default(name))
}

/// How a text layer is set at layer time `tau`, from its Text properties; a property it
/// lacks takes the default a new text layer gets.
pub fn text_style(layer: &Layer, tau: Time) -> mish_text::Style {
    let num = |n: &str| match text_value(layer, n, tau) {
        Some(mish_core::value::Value::Scalar(v)) => v,
        _ => 0.0,
    };
    let justify = match text_prop(layer, props::JUSTIFY, tau) {
        Some(mish_core::value::Value::Enum(j)) => j,
        _ => 0,
    };
    let font = match text_prop(layer, props::FONT, tau) {
        Some(mish_core::value::Value::Text(f)) => f,
        _ => mish_text::DEFAULT_FONT.to_owned(),
    };
    let pair = |n: &str| match text_prop(layer, n, tau) {
        Some(mish_core::value::Value::Vec2(v)) => v,
        _ => [0.0; 2],
    };
    let ([x, y], [mut w, h]) = (pair(props::BOX_POSITION), pair(props::BOX_SIZE));
    // On a path there is no box.
    let on = layer.text_path.map(|p| p.mask);
    let on_path = on.is_some_and(|mask| layer.masks.iter().any(|m| m.id == mask));
    if on_path {
        w = 0.0;
    }
    let down = text_prop(layer, props::WRITING, tau) == Some(mish_core::value::Value::Enum(1));
    let mut style = mish_text::Style {
        font,
        size: num(props::FONT_SIZE).max(0.0),
        tracking: num(props::TRACKING),
        justify: mish_text::Justify::from_index(justify),
        leading: num(props::LEADING).max(0.0),
        baseline_shift: num(props::BASELINE_SHIFT),
        stretch: [props::CHAR_WIDTH, props::CHAR_HEIGHT].map(|n| num(n).max(0.0) / 100.0),
        look: look_of(layer, tau),
        indent: [props::INDENT_LEFT, props::INDENT_RIGHT, props::INDENT_FIRST].map(num),
        space: [props::SPACE_BEFORE, props::SPACE_AFTER].map(num),
        frame: (w > 0.0).then_some([x, y, w, h.max(0.0)]),
        vertical: down && !on_path,
        parts: Vec::new(),
    };
    if let LayerKind::Text { letters, .. } = &layer.kind {
        let parts = letters.spans().iter().map(|s| part_of(s, &style));
        style.parts = parts.collect();
    }
    style
}

/// How the letters of a layer are written that have nothing else for themselves.
fn look_of(layer: &Layer, tau: Time) -> mish_text::Look {
    use mish_core::value::Value;
    let choice = |n: &str| match text_prop(layer, n, tau) {
        Some(Value::Enum(i)) => i,
        _ => 0,
    };
    let group = layer.props.0.get(props::TEXT);
    let names = match group {
        Some(PropNode::Group(g)) => g.0.keys(),
        _ => return mish_text::Look::default(),
    };
    let axis = |name: &String| {
        let tag = mish_core::layer::axis_tag(name)?
            .as_bytes()
            .try_into()
            .ok()?;
        match text_prop(layer, name, tau) {
            Some(Value::Scalar(at)) => Some((tag, at)),
            _ => None,
        }
    };
    mish_text::Look {
        case: mish_text::Case::from_index(choice(props::LETTER_CASE)),
        place: mish_text::Place::from_index(choice(props::LETTER_POSITION)),
        features: match text_prop(layer, props::FONT_FEATURES, tau) {
            Some(Value::Text(t)) => t,
            _ => String::new(),
        },
        axes: names.filter_map(axis).collect(),
    }
}

/// Letters with values of their own; what they do not have they take from the whole text.
fn part_of(s: &mish_core::letters::Span, whole: &mish_text::Style) -> mish_text::Part {
    use mish_core::value::Value;
    let num = |n: &str, or: f64| match s.own.get(n) {
        Some(Value::Scalar(v)) => *v,
        _ => or,
    };
    let part = |n: &str, or: f64| match s.own.get(n) {
        Some(Value::Scalar(v)) => v.max(0.0) / 100.0,
        _ => or,
    };
    let [w, h] = whole.stretch;
    let choice = |n: &str| match s.own.get(n) {
        Some(Value::Enum(i)) => Some(*i),
        _ => None,
    };
    let mut look = whole.look.clone();
    if let Some(i) = choice(props::LETTER_CASE) {
        look.case = mish_text::Case::from_index(i);
    }
    if let Some(i) = choice(props::LETTER_POSITION) {
        look.place = mish_text::Place::from_index(i);
    }
    if let Some(Value::Text(t)) = s.own.get(props::FONT_FEATURES) {
        look.features.clone_from(t);
    }
    for (name, v) in &s.own {
        let tag = mish_core::layer::axis_tag(name).and_then(|t| t.as_bytes().try_into().ok());
        if let (Some(tag), Value::Scalar(at)) = (tag, v) {
            look.axes.retain(|(t, _)| *t != tag);
            look.axes.push((tag, *at));
        }
    }
    mish_text::Part {
        text: s.from..s.to,
        font: match s.own.get(props::FONT) {
            Some(Value::Text(f)) => f.clone(),
            _ => whole.font.clone(),
        },
        size: num(props::FONT_SIZE, whole.size).max(0.0),
        tracking: num(props::TRACKING, whole.tracking),
        baseline_shift: num(props::BASELINE_SHIFT, whole.baseline_shift),
        stretch: [part(props::CHAR_WIDTH, w), part(props::CHAR_HEIGHT, h)],
        look,
    }
}

/// Working pixel format chosen by the project's bit depth.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Depth {
    Eight,
    Sixteen,
    ThirtyTwo,
}

impl From<BitDepth> for Depth {
    fn from(b: BitDepth) -> Depth {
        match b {
            BitDepth::Eight => Depth::Eight,
            BitDepth::Sixteen => Depth::Sixteen,
            BitDepth::ThirtyTwo => Depth::ThirtyTwo,
        }
    }
}

/// Inverse affine transform from render pixels to source texels, one per motion blur
/// sample, with that sample's opacity and mip level.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sample {
    /// Rows of a 2×3 matrix: `src = [a b c; d e f] · [x y 1]`.
    pub inv: [f64; 6],
    pub opacity: f64,
    /// log2 of how many source texels one render pixel covers.
    pub lod: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub enum SourcePlan {
    /// A rectangle of one color, premultiplied, in working space; drawn analytically.
    Solid {
        color: [f64; 4],
        width: f64,
        height: f64,
    },
    /// A nested composition rendered into its own texture. Shared by all the layers that
    /// show it at the same time.
    Comp(Arc<CompPlan>),
    /// A nested composition too large for one texture: what the layer shows of it.
    Tiled(Box<TiledPlan>),
    /// A footage frame supplied by the caller's media source.
    Footage(FootagePlan),
    /// A collapsed composition whose layers are drawn in this composition's space.
    Group(Vec<LayerPlan>),
    /// The shapes of a shape layer, or the letters of a text layer.
    Shapes(Box<ShapePlan>),
    /// A layer with its masks and effects.
    Effects(Box<EffectsPlan>),
}

#[derive(Clone, Debug, PartialEq)]
pub struct FootagePlan {
    pub item: Id,
    /// Hash of the file and how it is read: the same item may show another picture once
    /// its file, frame rate, fields, loops or proxy change.
    pub reading: u64,
    pub seconds: f64,
    pub alpha: AlphaMode,
    /// Conversion from the footage's color space into the working space, if any.
    pub conversion: Option<Conversion>,
    /// Linearize from sRGB (unmanaged, linear blending).
    pub linearize: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct LayerPlan {
    pub key: u64,
    pub layer: Id,
    /// The layer of the composition this plan is in. It differs for the layers of a
    /// collapsed composition: there it is the layer that holds them.
    pub row: Id,
    pub source: SourcePlan,
    pub samples: Vec<Sample>,
    /// What the layer's masks leave of it.
    pub masks: Option<Box<MaskPlan>>,
    /// Adjustment layer: the source decides coverage, the color comes from below.
    pub adjustment: bool,
    /// What an adjustment layer does to the picture below it.
    pub effects: Option<Box<EffectsPlan>>,
    pub blend: BlendParams,
    /// The track matte's own plan; its blending mode is ignored.
    pub matte: Option<Box<LayerPlan>>,
}

/// The part of a large nested composition that is in sight, in pieces.
#[derive(Clone, Debug, PartialEq)]
pub struct TiledPlan {
    pub key: u64,
    pub window: Window,
    pub pieces: Vec<(Piece, Arc<CompPlan>)>,
}

impl TiledPlan {
    pub fn work(&self) -> f64 {
        self.pieces.iter().map(|(_, c)| c.work() + c.pixels()).sum()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct CompPlan {
    pub key: u64,
    pub comp: Id,
    /// Size in render pixels.
    pub width: u32,
    pub height: u32,
    /// Premultiplied background; transparent for nested compositions.
    pub background: [f64; 4],
    /// Bottom layer first.
    pub ops: Vec<LayerPlan>,
    pub depth: Depth,
    /// See [`CompPlan::work`]. Kept: worked out again by every layer that shows the
    /// composition, it would take for ever where they are nested.
    work: f64,
}

impl CompPlan {
    pub(crate) fn new(
        key: u64,
        comp: Id,
        [width, height]: [u32; 2],
        background: [f64; 4],
        ops: Vec<LayerPlan>,
        depth: Depth,
    ) -> CompPlan {
        let mut p = CompPlan {
            key,
            comp,
            width,
            height,
            background,
            ops,
            depth,
            work: 0.0,
        };
        p.work = p.prefix_work().last().copied().unwrap_or(0.0);
        p
    }

    /// Key of the composite after the first `n` ops, for the prefix cache.
    pub fn prefix_keys(&self) -> Vec<u64> {
        let mut h = Key::new();
        h.u64(0x5052_4546_4958);
        h.u64(self.width.into());
        h.u64(self.height.into());
        h.f64s(&self.background);
        h.u64(self.depth as u64);
        let mut keys = vec![h.finish()];
        for op in &self.ops {
            h.u64(op.key);
            keys.push(h.finish());
        }
        keys
    }

    /// Key of the finished composite.
    pub fn picture_key(&self) -> u64 {
        *self.prefix_keys().last().unwrap_or(&self.key)
    }

    fn pixels(&self) -> f64 {
        f64::from(self.width) * f64::from(self.height)
    }

    /// About how much work the composite after each number of ops is, in pixels drawn.
    /// Only for comparing pictures: what to keep in a cache.
    pub fn prefix_work(&self) -> Vec<f64> {
        let px = self.pixels();
        let mut sum = px;
        let mut all = vec![sum];
        for op in &self.ops {
            sum += op.work(px);
            all.push(sum);
        }
        all
    }

    /// About how much work the whole composition is.
    pub fn work(&self) -> f64 {
        self.work
    }
}

/// Decoding a frame and bringing it to the graphics card, in passes over its pixels.
const DECODING: f64 = 8.0;
/// Drawing a shape, a mask or a line of text and bringing it to the graphics card.
const DRAWING: f64 = 3.0;

/// The work of drawing some shapes or masks as one picture.
pub(crate) fn drawing_work(width: u32, height: u32, shapes: usize) -> f64 {
    DRAWING * f64::from(width) * f64::from(height) * shapes.max(1) as f64
}

impl LayerPlan {
    /// `px`: the pixels of the picture it is drawn into.
    fn work(&self, px: f64) -> f64 {
        let source = match &self.source {
            SourcePlan::Solid { .. } => 0.0,
            // Its mip levels are a third more.
            SourcePlan::Comp(c) => c.work() + c.pixels() * 4.0 / 3.0,
            SourcePlan::Tiled(t) => t.work(),
            SourcePlan::Footage(_) => DECODING * px,
            SourcePlan::Group(ops) => ops.iter().map(|o| o.work(px)).sum(),
            SourcePlan::Shapes(s) => DRAWING * px * s.items.len() as f64,
            SourcePlan::Effects(e) => e.work(),
        };
        let source = source + self.effects.as_ref().map_or(0.0, |e| e.work());
        let masks = self.masks.as_ref().map_or(0.0, |_| DRAWING * px);
        let matte = self.matte.as_ref().map_or(0.0, |m| m.work(px));
        // Every sample of motion blur is drawn, then all are blended.
        source + masks + matte + px * (self.samples.len() as f64 + 1.0)
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum PlanError {
    #[error("no composition {0}")]
    NoComp(Id),
    #[error("compositions are nested deeper than {MAX_DEPTH}")]
    TooDeep,
    #[error("the frame has more than {MAX_LAYERS} layers with those in its compositions")]
    TooManyLayers,
    #[error("downsample must be at least 1")]
    BadDownsample,
}

/// FNV-1a over the bytes of the values fed in. Stable across runs and platforms.
#[derive(Clone, Debug)]
pub struct Key(u64);

impl Key {
    pub fn new() -> Key {
        Key(0xcbf2_9ce4_8422_2325)
    }
    pub fn bytes(&mut self, b: &[u8]) {
        for x in b {
            self.0 ^= u64::from(*x);
            self.0 = self.0.wrapping_mul(0x0100_0000_01b3);
        }
    }
    pub fn u64(&mut self, v: u64) {
        self.bytes(&v.to_le_bytes());
    }
    pub fn f64s(&mut self, v: &[f64]) {
        for x in v {
            // Normalize -0.0 so equal pixels give equal keys.
            let x = if *x == 0.0 { 0.0 } else { *x };
            self.u64(x.to_bits());
        }
    }
    pub fn str(&mut self, s: &str) {
        self.u64(s.len() as u64);
        self.bytes(s.as_bytes());
    }
    pub fn finish(&self) -> u64 {
        self.0
    }
}

impl Default for Key {
    fn default() -> Key {
        Key::new()
    }
}

/// 2D affine `[a b c; d e f]`.
type Affine = [f64; 6];

const AFFINE_ID: Affine = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0];

fn affine_of(m: &Mat4) -> Affine {
    // Layers are flat: z = 0 in layer space, and the 2D renderer drops depth.
    [m[0][0], m[0][1], m[0][3], m[1][0], m[1][1], m[1][3]]
}

pub(crate) fn compose(a: &Affine, b: &Affine) -> Affine {
    [
        a[0] * b[0] + a[1] * b[3],
        a[0] * b[1] + a[1] * b[4],
        a[0] * b[2] + a[1] * b[5] + a[2],
        a[3] * b[0] + a[4] * b[3],
        a[3] * b[1] + a[4] * b[4],
        a[3] * b[2] + a[4] * b[5] + a[5],
    ]
}

pub(crate) fn invert(m: &Affine) -> Option<Affine> {
    let det = m[0] * m[4] - m[1] * m[3];
    if !det.is_finite() || det.abs() < 1e-12 {
        return None;
    }
    let (a, b, d, e) = (m[4] / det, -m[1] / det, -m[3] / det, m[0] / det);
    Some([a, b, -(a * m[2] + b * m[5]), d, e, -(d * m[2] + e * m[5])])
}

fn map_of(m: &Affine) -> Map {
    Map::new([m[0], m[3], m[1], m[4], m[2], m[5]])
}

fn affine_from(m: Map) -> Affine {
    let c = m.as_coeffs();
    [c[0], c[2], c[4], c[1], c[3], c[5]]
}

fn scale_affine_xy(sx: f64, sy: f64) -> Affine {
    [sx, 0.0, 0.0, 0.0, sy, 0.0]
}

/// One sample of an enclosing collapsed layer (or of the root): how this composition's
/// pixels map to render pixels, what opacity is inherited, and the time inside it.
#[derive(Clone, Copy, Debug)]
struct Outer {
    to_render: Affine,
    opacity: f64,
    t: Time,
    /// The render target's corner in the whole frame, in render pixels.
    origin: [u32; 2],
    /// Size of the render target.
    view: [u32; 2],
}

/// How long the shutter is open.
#[derive(Clone, Copy, Debug)]
struct Shutter {
    t: Time,
    /// Flicks from `t` to where it opens, and from there to where it closes.
    open: f64,
    span: f64,
    /// Samples there are at least.
    samples: usize,
}

impl Shutter {
    /// The middles of `n` equal parts.
    fn times(&self, n: usize) -> impl Iterator<Item = Time> + '_ {
        (0..n).map(move |i| {
            let off = self.open + self.span * (i as f64 + 0.5) / n as f64;
            Time(self.t.0.saturating_add(off.round() as i64))
        })
    }
}

#[derive(Clone, Debug)]
enum Blur {
    None,
    /// Each layer takes as many samples as its movement needs.
    Shutter(Shutter),
    /// In a collapsed composition: those of the layer that holds it.
    Samples(Vec<Outer>),
}

/// What the layers of a composition are drawn into.
#[derive(Clone, Debug)]
struct Frame {
    /// At the time of the frame, for all that has no motion blur.
    now: Outer,
    blur: Blur,
    /// It is one of several pictures made while the shutter is open.
    moment: bool,
}

impl Frame {
    /// All that tells it from others.
    fn key(&self, k: &mut Key) {
        let one = |k: &mut Key, o: &Outer| {
            k.f64s(&o.to_render);
            k.f64s(&[o.opacity]);
            k.u64(o.t.0 as u64);
            for v in o.origin.iter().chain(&o.view) {
                k.u64((*v).into());
            }
        };
        one(k, &self.now);
        match &self.blur {
            Blur::None => k.u64(0),
            Blur::Shutter(s) => {
                k.u64(1);
                k.u64(s.t.0 as u64);
                k.f64s(&[s.open, s.span]);
                k.u64(s.samples as u64);
            }
            Blur::Samples(all) => {
                k.u64(2);
                for o in all {
                    one(k, o);
                }
            }
        }
        k.u64(self.moment.into());
    }
}

/// From a layer to render pixels, its opacity, and the time of its composition.
type Placed = (Affine, f64, Time);

/// Where a layer is.
struct Motion<'a> {
    /// The composition it is in, and what that is drawn into.
    at: Here<'a>,
    frame: &'a Frame,
    /// At the time of the frame.
    now: Placed,
    /// While the shutter is open; just `now` without motion blur.
    all: Vec<Placed>,
    /// See [`Frame::moment`].
    moment: bool,
}

/// A composition at a time, the part of it if not all is drawn, and the part of an
/// enclosing shutter that it is drawn for, if it has not its own.
type Shown = (Id, Time, Option<[u32; 4]>, Option<(Time, Time)>);

/// A composition with its number. Its layers have plain values where they have expressions,
/// those of the time that is planned.
type Here<'a> = (Id, &'a Comp);

/// The plan of a nested composition, and how many levels are in it.
type Planned = (Arc<CompPlan>, usize);

struct Ctx<'a> {
    project: &'a Project,
    settings: &'a RenderSettings,
    color: WorkingColor,
    depth: Depth,
    /// Nested compositions planned so far by their time.
    planned: RefCell<HashMap<Shown, Planned>>,
    /// The deepest level reached since `nested_comp` last looked.
    deepest: Cell<usize>,
    layers: Cell<usize>,
    /// How far around the composition that is planned its adjustment layers look, in render
    /// pixels.
    reach: Cell<f64>,
    /// How far the layers of a composition move between two times.
    moves: RefCell<HashMap<(Id, Time, Time), f64>>,
    /// Layers whose movement may still be looked at.
    probes: Cell<usize>,
    /// What works out the expressions, if there are any.
    expressions: Option<RefCell<&'a mut Evaluator>>,
    /// Compositions with the values of their expressions, by time.
    plain: RefCell<HashMap<(Id, Time), Comp>>,
    /// Layers planned for the effects of others, and how many levels are in them.
    maps: RefCell<HashMap<u64, Read>>,
    /// Which layers the effects of a layer read, by composition and time.
    readers: RefCell<HashMap<(Id, Time), Readers>>,
}

/// The plan of a layer for the effects of others, if there is anything of it, and how many levels
/// are in it.
type Read = (Option<Arc<CompPlan>>, usize);

/// Which layers the effects of a layer read.
type Readers = HashMap<Id, Vec<Id>>;

/// What expressions ask about effects and sizes.
#[must_use]
pub fn host() -> mish_expr::Host {
    mish_expr::Host {
        params: Some(|kind| {
            let all = mish_effects::find(kind).map_or(&[][..], |d| d.params);
            all.iter().map(|p| p.id).collect()
        }),
        switch: Some(|kind, param| {
            let of = mish_effects::find(kind).and_then(|d| d.param(param));
            of.is_some_and(|p| matches!(p.kind, mish_effects::ParamKind::Switch { .. }))
        }),
        rect: Some(|project, layer, tau| {
            // NOTE: letters and shapes are as large as their keyframes make them: a size that
            // asks for the expressions of the same layer could go round in circles.
            let own = match &layer.kind {
                LayerKind::Text { .. } => {
                    let now = mish_anim::text::shown(layer, tau);
                    let LayerKind::Text { text, .. } = &now.kind else {
                        return None;
                    };
                    vector::still_bounds(&now, text, tau)?
                }
                LayerKind::Shape => {
                    let b = vector::shape_bounds(layer, tau)?;
                    [b.x0, b.y0, b.x1, b.y1]
                }
                _ => {
                    let b = area_of_layer(project, layer, tau, 1.0)?;
                    [b.x0, b.y0, b.x1, b.y1]
                }
            };
            let [l, t, r, b] = own;
            Some([l, t, r - l, b - t])
        }),
    }
}

/// What is wrong with the expressions of the frames that this thread has planned, a line for
/// each. It is empty when all is well.
#[must_use]
pub fn expression_problems(project: &Project) -> Vec<String> {
    mish_expr::problems(project, host())
}

/// Build the plan of `comp` at composition time `t`.
///
/// It waits for expressions, if there are any: not for the thread of a window.
pub fn plan(
    project: &Project,
    comp: Id,
    t: Time,
    settings: &RenderSettings,
) -> Result<CompPlan, PlanError> {
    if settings.downsample == 0 {
        return Err(PlanError::BadDownsample);
    }
    let own = settings.clone();
    let made = mish_expr::with(project, host(), move |project, e| {
        plan_with(project, comp, t, &own, Some(e))
    });
    made.unwrap_or_else(|| plan_with(project, comp, t, settings, None))
}

fn plan_with(
    project: &Project,
    comp: Id,
    t: Time,
    settings: &RenderSettings,
    expressions: Option<&mut Evaluator>,
) -> Result<CompPlan, PlanError> {
    let ctx = Ctx {
        project,
        settings,
        color: WorkingColor::of(project),
        depth: project.settings.bit_depth.into(),
        planned: RefCell::default(),
        deepest: Cell::new(0),
        layers: Cell::new(0),
        reach: Cell::new(0.0),
        moves: RefCell::default(),
        probes: Cell::new(MAX_PROBED),
        expressions: expressions.map(RefCell::new),
        plain: RefCell::default(),
        maps: RefCell::default(),
        readers: RefCell::default(),
    };
    plan_comp(&ctx, (comp, t, settings.region, None), true, 0)
}

fn time_from_seconds(s: f64) -> Time {
    let f = (s * mish_core::time::FLICKS_PER_SECOND as f64).round();
    Time(f.clamp(i64::MIN as f64, i64::MAX as f64) as i64)
}

fn working_color(ctx: &Ctx<'_>, rgb: [f64; 3]) -> [f64; 3] {
    match ctx.color {
        WorkingColor::Unmanaged { linear: true } => rgb.map(mish_color::srgb_to_linear),
        _ => rgb,
    }
}

impl Ctx<'_> {
    /// A composition as it is at a time of its own.
    fn at(&self, id: Id, t: Time) -> Result<Cow<'_, Comp>, PlanError> {
        let comp = self.project.comp(id).ok_or(PlanError::NoComp(id))?;
        let Some(e) = &self.expressions else {
            return Ok(Cow::Borrowed(comp));
        };
        if let Some(known) = self.plain.borrow().get(&(id, t)) {
            return Ok(Cow::Owned(known.clone()));
        }
        Ok(match e.borrow_mut().comp(id, comp, t) {
            Some(now) => {
                self.plain.borrow_mut().insert((id, t), now.clone());
                Cow::Owned(now)
            }
            None => Cow::Borrowed(comp),
        })
    }

    /// The time in the source of a layer, which its expression may turn.
    fn source_time(&self, comp: Id, id: Id, layer: &Layer, t: Time) -> Time {
        let own = self.project.comp(comp).and_then(|c| c.layers.get(&id));
        time_from_seconds(match (&self.expressions, own) {
            (Some(e), Some(own)) => e.borrow_mut().source_seconds(comp, id, own, t),
            _ => source_seconds(layer, t),
        })
    }

    fn comp(&self, id: Id, size: [u32; 2], background: [f64; 4], ops: Vec<LayerPlan>) -> CompPlan {
        let mut k = Key::new();
        k.u64(id.0);
        k.u64(size[0].into());
        k.u64(size[1].into());
        k.f64s(&background);
        k.u64(self.depth as u64);
        for op in &ops {
            k.u64(op.key);
        }
        CompPlan::new(k.finish(), id, size, background, ops, self.depth)
    }

    /// Normal blending into a picture whose corner is at `origin` of the frame.
    fn plain(&self, origin: [u32; 2]) -> BlendParams {
        let mut blend = BlendParams::new(BlendMode::Normal);
        blend.clamp = self.depth != Depth::ThirtyTwo;
        blend.quantize8 = self.depth == Depth::Eight;
        blend.origin = origin;
        blend
    }

    /// Refuses what is nested too deep.
    fn enter(&self, depth: usize) -> Result<(), PlanError> {
        if depth > MAX_DEPTH {
            return Err(PlanError::TooDeep);
        }
        self.deepest.set(self.deepest.get().max(depth));
        Ok(())
    }
}

/// The plan of a composition in a layer, made once for each time it is shown at.
fn nested_comp(ctx: &Ctx<'_>, of: Shown, depth: usize) -> Result<Arc<CompPlan>, PlanError> {
    let known = ctx.planned.borrow().get(&of).cloned();
    if let Some((plan, levels)) = known {
        // Here it may lie deeper than where it was planned.
        ctx.enter(depth + levels)?;
        return Ok(plan);
    }
    let outside = ctx.deepest.replace(depth);
    let plan = Arc::new(plan_comp(ctx, of, false, depth)?);
    let levels = ctx.deepest.get() - depth;
    ctx.deepest.set(outside.max(depth + levels));
    let entry = (plan.clone(), levels);
    ctx.planned.borrow_mut().insert(of, entry);
    Ok(plan)
}

fn plan_comp(
    ctx: &Ctx<'_>,
    (id, t, region, part): Shown,
    root: bool,
    depth: usize,
) -> Result<CompPlan, PlanError> {
    ctx.enter(depth)?;
    let comp = ctx.project.comp(id).ok_or(PlanError::NoComp(id))?;
    let size = [comp.settings.width, comp.settings.height];
    let rect = region_pixels(size, region, ctx.settings.downsample);
    let outside = ctx.reach.replace(0.0);
    let plan = plan_rect(ctx, (id, t, part), rect, root, depth);
    let reach = ctx.reach.replace(outside).ceil();
    let plan = plan?;
    let [_, _, w, h] = region_pixels(size, None, ctx.settings.downsample);
    let wider = with_margin(rect, reach, [w, h], ctx.settings.largest);
    if wider == rect {
        return Ok(plan);
    }
    // An adjustment layer looks at what is around the part: draw more, and take the part out.
    let more = plan_rect(ctx, (id, t, part), wider, root, depth);
    ctx.reach.set(outside);
    let mut part = LayerPlan {
        key: 0,
        layer: id,
        row: id,
        source: SourcePlan::Comp(Arc::new(more?)),
        samples: vec![Sample {
            inv: moved([0, 1].map(|i| f64::from(rect[i]) - f64::from(wider[i]))),
            opacity: 1.0,
            lod: 0.0,
        }],
        masks: None,
        adjustment: false,
        effects: None,
        blend: ctx.plain([rect[0], rect[1]]),
        matte: None,
    };
    part.rekey();
    Ok(ctx.comp(id, [rect[2], rect[3]], [0.0; 4], vec![part]))
}

/// `rect` with `reach` more on every side, as far as the frame goes and a texture allows.
fn with_margin(rect: [u32; 4], reach: f64, frame: [u32; 2], largest: u32) -> [u32; 4] {
    let mut out = rect;
    for i in 0..2 {
        let room = largest.saturating_sub(rect[i + 2]) / 2;
        let more = (reach as u32).min(room);
        let from = rect[i].saturating_sub(more);
        let to = rect[i].saturating_add(rect[i + 2]).saturating_add(more);
        out[i] = from;
        out[i + 2] = to.min(frame[i]).max(rect[i] + rect[i + 2]) - from;
    }
    out
}

/// The part `rect` of a composition: left, top, width and height in render pixels.
fn plan_rect(
    ctx: &Ctx<'_>,
    (id, t, part): (Id, Time, Option<(Time, Time)>),
    [left, top, width, height]: [u32; 4],
    root: bool,
    depth: usize,
) -> Result<CompPlan, PlanError> {
    let comp = &*ctx.at(id, t)?;
    let f = f64::from(ctx.settings.downsample);
    let to_render = [
        1.0 / f,
        0.0,
        -f64::from(left),
        0.0,
        1.0 / f,
        -f64::from(top),
    ];
    let background = if root && !ctx.settings.transparent {
        let [r, g, b] = working_color(ctx, comp.settings.background);
        [r, g, b, 1.0]
    } else {
        [0.0; 4]
    };
    let frame = Frame {
        now: Outer {
            to_render,
            opacity: 1.0,
            t,
            origin: [left, top],
            view: [width, height],
        },
        blur: shutter_of(ctx, comp, t, part).map_or(Blur::None, Blur::Shutter),
        moment: part.is_some(),
    };
    let ops = plan_layers(ctx, (id, comp), &frame, depth)?;
    Ok(ctx.comp(id, [width, height], background, ops))
}

/// The shutter of a composition around `t`, or the `part` of one that encloses it. None
/// without motion blur.
fn shutter_of(ctx: &Ctx<'_>, comp: &Comp, t: Time, part: Option<(Time, Time)>) -> Option<Shutter> {
    let mb = comp.settings.motion_blur;
    if !(ctx.settings.motion_blur && mb.enabled) {
        return None;
    }
    if let Some((from, to)) = part {
        return Some(Shutter {
            t: from,
            open: 0.0,
            span: to.0 as f64 - from.0 as f64,
            samples: 1,
        });
    }
    if mb.shutter_angle <= 0.0 {
        return None;
    }
    let rate = comp.settings.frame_rate;
    let frame = f64::from(rate.num()) / f64::from(rate.den());
    let flicks_per_frame = mish_core::time::FLICKS_PER_SECOND as f64 / frame;
    Some(Shutter {
        t,
        open: mb.shutter_phase / 360.0 * flicks_per_frame,
        span: mb.shutter_angle / 360.0 * flicks_per_frame,
        samples: (mb.samples as usize).clamp(2, MAX_SAMPLES),
    })
}

/// The layers of a composition that are drawn at `t`, the lowest first.
fn drawn_layers<'a>(
    ctx: &'a Ctx<'_>,
    comp: &'a Comp,
    t: Time,
) -> impl Iterator<Item = (Id, &'a Layer)> {
    let any_solo = comp.layers.values().any(|l| l.switches.solo);
    let ids: Vec<Id> = comp.layers_in_order().map(|(id, _)| id).collect();
    let all = ids.into_iter().rev();
    let all = all.filter_map(|id| comp.layers.get(&id).map(|l| (id, l)));
    all.filter(move |(_, l)| {
        l.switches.visible
            && (!any_solo || l.switches.solo)
            && (!l.switches.guide || ctx.settings.guides)
            && is_active(l, t)
    })
}

/// A layer's map, opacity and time in what encloses its composition.
fn placed(ctx: &Ctx<'_>, (at, comp): Here<'_>, id: Id, layer: &Layer, o: &Outer) -> Placed {
    // As the project has it: `comp` is that of another time.
    let own = ctx.project.comp(at);
    let (world, opacity) = match (&ctx.expressions, own) {
        (Some(e), Some(own)) => e.borrow_mut().place(at, own, id, o.t),
        _ => {
            let opacity = transform_at(layer, layer_time(layer, o.t)).opacity;
            (world_matrix(comp, id, o.t), opacity)
        }
    };
    let m = compose(&o.to_render, &affine_of(&world));
    let opacity = (opacity / 100.0).clamp(0.0, 1.0);
    (m, opacity * o.opacity, o.t)
}

/// What encloses the layers of a collapsed composition.
fn within(
    ctx: &Ctx<'_>,
    (comp, id, layer): (Id, Id, &Layer),
    (m, opacity, t): &Placed,
    stretch: f64,
    o: &Outer,
) -> Outer {
    Outer {
        to_render: compose(m, &scale_affine_xy(stretch, 1.0)),
        opacity: *opacity,
        t: ctx.source_time(comp, id, layer, *t),
        ..*o
    }
}

/// How far, in render pixels, the corners of what is in sight of `area` go on these maps.
fn way(maps: &[Placed], area: Rect, view: [u32; 2]) -> f64 {
    let maps: Vec<Map> = maps.iter().map(|(m, _, _)| map_of(m)).collect();
    let place = Place {
        to_render: maps,
        view: view.map(f64::from),
    };
    let Some(seen) = place.seen().map(|s| s.intersect(area)) else {
        return 0.0;
    };
    if !(seen.width() > 0.0 && seen.height() > 0.0) {
        return 0.0;
    }
    let corners = [
        (seen.x0, seen.y0),
        (seen.x1, seen.y0),
        (seen.x0, seen.y1),
        (seen.x1, seen.y1),
    ];
    let each = corners.map(|c| {
        let at: Vec<_> = place
            .to_render
            .iter()
            .map(|m| *m * Point::from(c))
            .collect();
        at.windows(2).map(|p| p[0].distance(p[1])).sum::<f64>()
    });
    let far = each.into_iter().fold(0.0, f64::max);
    if far.is_finite() { far } else { 0.0 }
}

/// How far a layer with motion blur moves over `probes`, in render pixels.
fn layer_way(ctx: &Ctx<'_>, here: Here<'_>, id: Id, layer: &Layer, probes: &[Outer]) -> f64 {
    let comp = here.1;
    let left = ctx.probes.get();
    if left == 0 {
        return 0.0;
    }
    ctx.probes.set(left - 1);
    let maps = probes.iter().map(|o| placed(ctx, here, id, layer, o));
    let maps: Vec<Placed> = maps.collect();
    let middle = &probes[probes.len() / 2];
    let par = comp.settings.pixel_ratio();
    let aspect = aspect_of(ctx, layer, par);
    if let (LayerKind::Comp { item }, true) = (&layer.kind, layer.switches.collapse) {
        let Some(nested) = ctx.project.comp(*item) else {
            return 0.0;
        };
        let inner = maps.iter().zip(probes);
        let inner: Vec<Outer> = inner
            .map(|(p, o)| within(ctx, (here.0, id, layer), p, aspect, o))
            .collect();
        let all = drawn_layers(ctx, nested, inner[inner.len() / 2].t);
        let all = all.filter(|(_, l)| l.switches.motion_blur);
        return all
            .map(|(id, l)| layer_way(ctx, (*item, nested), id, l, &inner))
            .fold(0.0, f64::max);
    }
    let area = area_of_layer(ctx.project, layer, layer_time(layer, middle.t), aspect);
    let s = &comp.settings;
    let area = area.unwrap_or(Rect::new(0.0, 0.0, s.width.into(), s.height.into()));
    // From the first probe to the last is a little less than from open to closed.
    let all = PROBES as f64 / (PROBES - 1) as f64;
    way(&maps, area, middle.view) * all
}

/// How far the layers of a composition with motion blur move in it, in render pixels.
fn comp_way(ctx: &Ctx<'_>, id: Id, from: Time, to: Time) -> f64 {
    let Some(comp) = ctx.project.comp(id) else {
        return 0.0;
    };
    let key = (id, from, to);
    if let Some(known) = ctx.moves.borrow().get(&key) {
        return *known;
    }
    let t = Time((from.0 / 2).saturating_add(to.0 / 2));
    let mut far = 0.0f64;
    if from != to
        && let Some(shutter) = shutter_of(ctx, comp, t, Some((from, to)))
    {
        let f = f64::from(ctx.settings.downsample);
        let size = [comp.settings.width, comp.settings.height];
        let [_, _, w, h] = region_pixels(size, None, ctx.settings.downsample);
        let probes: Vec<Outer> = shutter
            .times(PROBES)
            .map(|t| Outer {
                to_render: scale_affine_xy(1.0 / f, 1.0 / f),
                opacity: 1.0,
                t,
                origin: [0, 0],
                view: [w, h],
            })
            .collect();
        for (layer, l) in drawn_layers(ctx, comp, t).filter(|(_, l)| l.switches.motion_blur) {
            far = far.max(layer_way(ctx, (id, comp), layer, l, &probes));
            if let (LayerKind::Comp { item }, false) = (&l.kind, l.switches.collapse)
                && ctx.probes.get() > 0
            {
                let [from, to] = [from, to].map(|t| ctx.source_time(id, layer, l, t));
                far = far.max(comp_way(ctx, *item, from, to));
            }
        }
    }
    ctx.moves.borrow_mut().insert(key, far);
    far
}

/// Where a layer is while the shutter is open: more samples the farther it goes, one for
/// each pixel if it can be.
fn motion_of<'a>(
    ctx: &Ctx<'_>,
    here: Here<'a>,
    id: Id,
    layer: &Layer,
    frame: &'a Frame,
) -> Motion<'a> {
    let at = |o: &Outer| placed(ctx, here, id, layer, o);
    let now = at(&frame.now);
    let all = match &frame.blur {
        _ if !layer.switches.motion_blur => vec![now],
        Blur::None => vec![now],
        Blur::Samples(all) => all.iter().map(at).collect(),
        Blur::Shutter(s) => {
            let on = |n| s.times(n).map(|t| Outer { t, ..frame.now });
            let probes: Vec<Outer> = on(PROBES).collect();
            let far = layer_way(ctx, here, id, layer, &probes);
            let [w, h] = frame.now.view.map(f64::from);
            let most = (MOST_READ / (w * h)).min(MAX_SAMPLES as f64);
            let n = (far.ceil().min(most) as usize).max(s.samples);
            on(n).map(|o| at(&o)).collect()
        }
    };
    let mut m = Motion {
        at: here,
        frame,
        now,
        all,
        moment: frame.moment,
    };
    // One that stands still is read once. What is in a collapsed composition may still move.
    let collapsed = layer.switches.collapse && matches!(layer.kind, LayerKind::Comp { .. });
    let (map, opacity, _) = m.all[0];
    if !collapsed && m.all.iter().all(|p| p.0 == map && p.1 == opacity) {
        m.all = vec![(map, opacity, now.2)];
    }
    m
}

fn plan_layers(
    ctx: &Ctx<'_>,
    here: Here<'_>,
    frame: &Frame,
    depth: usize,
) -> Result<Vec<LayerPlan>, PlanError> {
    let mut ops = Vec::new();
    for (id, layer) in drawn_layers(ctx, here.1, frame.now.t) {
        for mut op in plan_layer(ctx, here, id, layer, frame, depth)? {
            op.row = id;
            ops.push(op);
        }
    }
    Ok(ops)
}

/// The plan of one layer; a collapsed composition with Normal blending gives its own
/// layers instead, so it may be several.
fn plan_layer(
    ctx: &Ctx<'_>,
    here: Here<'_>,
    id: Id,
    layer: &Layer,
    frame: &Frame,
    depth: usize,
) -> Result<Vec<LayerPlan>, PlanError> {
    // Collapsed compositions and chains of mattes come here without a `plan_comp`.
    ctx.enter(depth)?;
    ctx.layers.set(ctx.layers.get() + 1);
    if ctx.layers.get() > MAX_LAYERS {
        return Err(PlanError::TooManyLayers);
    }
    let f = f64::from(ctx.settings.downsample);
    let comp = here.1;
    let per = motion_of(ctx, here, id, layer, frame);

    let mut blend = BlendParams::new(layer.blend_mode);
    blend.preserve_transparency = layer.preserve_transparency;
    blend.clamp = ctx.depth != Depth::ThirtyTwo;
    blend.quantize8 = ctx.depth == Depth::Eight;
    blend.seed = id.0 as u32;
    blend.origin = frame.now.origin;
    if layer.blend_mode == BlendMode::DancingDissolve {
        let frame = comp.settings.frame_rate.time_to_frame(per.now.2);
        blend.seed ^= (frame as u32).wrapping_mul(0x2545_F491);
    }
    let matte = match layer.track_matte {
        Some(m) => {
            blend.matte = Some(m.mode);
            match comp.layers.get(&m.layer) {
                // The matte layer is drawn even when its own video is off, but only from
                // its in point to its out point. It has motion blur by its own switch.
                Some(ml) if is_active(ml, frame.now.t) => {
                    let mut plans = plan_layer(ctx, here, m.layer, ml, frame, depth + 1)?;
                    match plans.len() {
                        0 | 1 => plans.pop(),
                        // A collapsed composition: its layers together are the matte.
                        _ => Some(LayerPlan::group(m.layer, plans, blend)),
                    }
                    .map(Box::new)
                }
                _ => None,
            }
        }
        None => None,
    };
    if blend.matte.is_some() && matte.is_none() {
        // The matte layer draws nothing: an alpha or luma matte hides the whole layer, an
        // inverted one shows all of it.
        return match layer.track_matte.map(|m| m.mode) {
            Some(MatteMode::AlphaInverted | MatteMode::LumaInverted) => {
                let plain = BlendParams {
                    matte: None,
                    ..blend
                };
                let par = comp.settings.pixel_ratio();
                plan_layer_body(
                    ctx,
                    id,
                    layer,
                    &per,
                    plain,
                    None,
                    depth,
                    f,
                    par,
                    frame.now.view,
                )
            }
            _ => Ok(Vec::new()),
        };
    }
    let par = comp.settings.pixel_ratio();
    plan_layer_body(
        ctx,
        id,
        layer,
        &per,
        blend,
        matte,
        depth,
        f,
        par,
        frame.now.view,
    )
}

/// The samples of a picture whose pixels are `scale` large in the layer.
fn samples_of(per: &[Placed], scale: [f64; 2]) -> Vec<Sample> {
    per.iter()
        .filter_map(|(m, opacity, _)| {
            // Render pixels to source texels.
            let to_src = compose(
                &scale_affine_xy(1.0 / scale[0], 1.0 / scale[1]),
                &invert(m)?,
            );
            // Squeezed until nothing is left of it: numbers that the graphics card cannot
            // count with.
            if to_src.iter().any(|v| !v.is_finite() || v.abs() > 1e30) {
                return None;
            }
            let footprint = (to_src[0].hypot(to_src[3])).max(to_src[1].hypot(to_src[4]));
            Some(Sample {
                inv: to_src,
                opacity: *opacity,
                lod: footprint.max(1e-9).log2().max(0.0),
            })
        })
        .collect()
}

/// What `samples` show of a nested composition of `whole` render pixels, planned in
/// pieces. `None` if it is out of sight.
fn plan_tiled(
    ctx: &Ctx<'_>,
    (id, t): (Id, Time),
    whole: [u32; 2],
    samples: &[Sample],
    view: [u32; 2],
    depth: usize,
) -> Result<Option<TiledPlan>, PlanError> {
    let largest = ctx.settings.largest;
    let Some(window) = Window::of(whole, samples, view, largest) else {
        return Ok(None);
    };
    let mut k = Key::new();
    k.str("tiled");
    let sides = window.whole.iter().chain(&window.size).chain(&window.rect);
    for v in sides {
        k.u64((*v).into());
    }
    let mut pieces = Vec::new();
    for p in window.pieces(crate::engine::piece_side(largest)) {
        let part = p.from.map(|v| v * ctx.settings.downsample);
        let plan = nested_comp(ctx, (id, t, Some(part), None), depth)?;
        k.u64(plan.key);
        pieces.push((p, plan));
    }
    Ok(Some(TiledPlan {
        key: k.finish(),
        window,
        pieces,
    }))
}

/// A map that only moves.
fn moved([x, y]: [f64; 2]) -> Affine {
    [1.0, 0.0, x, 0.0, 1.0, y]
}

/// The corner of a picture in the whole frame. A picture that has more around it than the
/// frame may begin before it.
fn corner_of(blend: &BlendParams) -> [i64; 2] {
    blend.origin.map(|v| i64::from(v as i32))
}

/// The samples of a picture that lies at `rect` of the frame, in a frame whose corner is
/// `corner`.
fn in_place(rect: effects::Pixels, corner: [i64; 2]) -> Vec<Sample> {
    vec![Sample {
        inv: moved([0, 1].map(|i| (corner[i] - rect[i]) as f64)),
        opacity: 1.0,
        lod: 0.0,
    }]
}

/// How wide the pixels of a layer's source are in the composition.
fn aspect_of(ctx: &Ctx<'_>, layer: &Layer, comp_par: f64) -> f64 {
    let own = match &layer.kind {
        LayerKind::Comp { item } => ctx.project.comp(*item).map(|c| c.settings.pixel_ratio()),
        LayerKind::Footage { item } => match ctx.project.items.get(item).map(|i| &i.kind) {
            Some(ItemKind::Footage(f)) => Some(f.pixel_ratio()),
            _ => None,
        },
        _ => None,
    };
    own.map_or(1.0, |own| own / comp_par)
}

/// What a layer fills in its own pixels without its masks and effects, if that is known.
fn area_of_layer(project: &Project, layer: &Layer, tau: Time, aspect: f64) -> Option<Rect> {
    let wide = |w: u32, h: u32| Rect::new(0.0, 0.0, f64::from(w) * aspect, f64::from(h));
    match &layer.kind {
        LayerKind::Solid { width, height, .. } => Some(wide(*width, *height)),
        LayerKind::Comp { item } => {
            let s = &project.comp(*item)?.settings;
            Some(wide(s.width, s.height))
        }
        LayerKind::Footage { item } => match &project.items.get(item)?.kind {
            ItemKind::Footage(f) => f.meta.as_ref().map(|m| wide(m.width, m.height)),
            _ => None,
        },
        LayerKind::Text { .. } => {
            let now = mish_anim::text::shown(layer, tau);
            let LayerKind::Text { text, .. } = &now.kind else {
                return None;
            };
            vector::text_bounds(&now, text, tau).map(|b| b.inflate(2.0, 2.0))
        }
        LayerKind::Shape => vector::shape_bounds(layer, tau).map(|b| b.inflate(2.0, 2.0)),
        _ => None,
    }
}

/// The effects of a layer that do something, with their values in pixels of the layer.
fn effects_of(
    ctx: &Ctx<'_>,
    layer: &Layer,
    tau: Time,
    area: Option<Rect>,
) -> Vec<mish_effects::Values> {
    let area = area.map(|a| [a.x0, a.y0, a.x1, a.y1]);
    // All spaces that can be chosen to work in count light.
    let linear = !matches!(ctx.color, WorkingColor::Unmanaged { linear: false });
    effects::active(layer, tau, area, |c| working_color(ctx, c), linear)
}

/// The pictures of other layers that the effects of layer `id` read. `area` is what that one
/// fills.
fn maps_of(
    ctx: &Ctx<'_>,
    id: Id,
    per: &Motion<'_>,
    chain: &Chain,
    area: Option<Rect>,
    depth: usize,
) -> Result<Vec<Option<MapPlan>>, PlanError> {
    let mut out = Vec::new();
    for v in chain.values() {
        let Some(other) = Step::reads_layer(v) else {
            out.push(None);
            continue;
        };
        let map = plan_map(ctx, (id, other), v, per, &chain.map, area, depth + 1)?;
        out.push(map);
    }
    Ok(out)
}

/// The other layer that an effect of `layer` reads at layer time `tau`.
fn read_by(layer: &Layer, e: &Effect, tau: Time) -> Option<Id> {
    let d = mish_effects::find(&e.kind).filter(|_| e.enabled)?;
    d.param(mish_effects::PLACE.id)?;
    let is_layer = |p: &&mish_effects::Param| p.kind == mish_effects::ParamKind::Layer;
    let own = d.params.iter().find(is_layer)?;
    match value_at(layer.props.get(&Effect::prop(e.id, own.id))?, tau) {
        Value::Layer(other) => other,
        _ => None,
    }
}

/// If the effects of a layer read it again in the end, by way of others or not.
fn reads_itself(ctx: &Ctx<'_>, (at, comp): Here<'_>, id: Id, t: Time) -> bool {
    let mut all = ctx.readers.borrow_mut();
    let all = all.entry((at, t)).or_insert_with(|| {
        let of = |l: &Layer| {
            let tau = layer_time(l, t);
            let all = l.effects.iter().filter_map(|e| read_by(l, e, tau));
            all.collect::<Vec<_>>()
        };
        let all = comp.layers.iter().map(|(id, l)| (*id, of(l)));
        all.filter(|(_, l)| !l.is_empty()).collect()
    });
    let mut seen = HashSet::new();
    let mut next = vec![id];
    while let Some(l) = next.pop() {
        for o in all.get(&l).into_iter().flatten() {
            if *o == id {
                return true;
            }
            if seen.insert(*o) {
                next.push(*o);
            }
        }
    }
    false
}

/// The layer `other` alone, for an effect of layer `id` in the same composition. `map` leads from
/// that one to the picture of the effect. `None` if there is nothing of it at this time.
fn plan_map(
    ctx: &Ctx<'_>,
    (id, other): (Id, Id),
    values: &mish_effects::Values,
    per: &Motion<'_>,
    map: &Affine,
    area: Option<Rect>,
    depth: usize,
) -> Result<Option<MapPlan>, PlanError> {
    ctx.enter(depth)?;
    ctx.layers.set(ctx.layers.get() + 1);
    if ctx.layers.get() > MAX_LAYERS {
        return Err(PlanError::TooManyLayers);
    }
    let (here, frame) = (per.at, per.frame);
    let comp = here.1;
    // It is read even when its own video is off, as a track matte is.
    let all = (comp.layers.get(&id), comp.layers.get(&other));
    let (Some(own), Some(layer)) = all else {
        return Ok(None);
    };
    if !is_active(layer, frame.now.t) {
        return Ok(None);
    }
    let mut layer = layer.clone();
    // As it is, and not what it does to those below it.
    layer.switches.adjustment = false;
    // Layers in a circle: each is read without what it reads itself.
    if reads_itself(ctx, here, other, frame.now.t) {
        let tau = layer_time(&layer, frame.now.t);
        let all = layer.effects.iter();
        let kept = all.filter(|e| read_by(&layer, e, tau).is_none());
        layer.effects = kept.cloned().collect();
    }
    let f = f64::from(ctx.settings.downsample);
    let par = comp.settings.pixel_ratio();
    let (per, to, size, origin) = if values.choice(mish_effects::PLACE.id) == 1 {
        let to = placed(ctx, here, id, own, &frame.now).0;
        let per = motion_of(ctx, here, other, &layer, frame);
        (per, to, frame.now.view, frame.now.origin)
    } else {
        let aspect = aspect_of(ctx, &layer, par);
        let tau = layer_time(&layer, frame.now.t);
        let theirs = area_of_layer(ctx.project, &layer, tau, aspect);
        let (Some(area), Some(theirs)) = (area, theirs) else {
            return Ok(None);
        };
        let sides = [area.width(), area.height(), theirs.width(), theirs.height()];
        if !sides.iter().all(|v| v.is_finite() && *v > 0.0) {
            return Ok(None);
        }
        // As many pixels as this layer has in the picture of the effect, but not more than the
        // other one has: made larger it would be clear along its edges.
        // Nor much more than the whole composition, however large this layer is drawn; not than the
        // part of it that is drawn, or parts would have maps of their own.
        let whole = comp.settings.width.max(comp.settings.height);
        let most = (2.0 * f64::from(whole) / f).ceil().max(LEAST_MAP) as u32;
        let most = most.min(ctx.settings.largest);
        let has = match layer.kind {
            LayerKind::Text { .. } | LayerKind::Shape => [f64::INFINITY; 2],
            _ => [sides[2] / aspect / f, sides[3] / f].map(f64::floor),
        };
        let side = |i: usize, scale: f64| {
            let n = (sides[i] * scale).ceil().min(has[i]);
            let n = n.clamp(1.0, f64::from(most));
            if n.is_nan() { 1 } else { n as u32 }
        };
        let size = [side(0, map[0].hypot(map[3])), side(1, map[1].hypot(map[4]))];
        let [w, h] = size.map(f64::from);
        let over = |a: Rect| {
            let scale = scale_affine_xy(w / a.width(), h / a.height());
            compose(&scale, &moved([-a.x0, -a.y0]))
        };
        let now = (over(theirs), 1.0, frame.now.t);
        let per = Motion {
            at: here,
            frame,
            now,
            all: vec![now],
            moment: per.moment,
        };
        (per, over(area), size, [0, 0])
    };
    let place = |comp: Option<Arc<CompPlan>>| comp.map(|comp| MapPlan { comp, to });
    // Made once: layers that read layers that read layers would be planned without end.
    let mut k = Key::new();
    k.u64(here.0.0);
    k.u64(other.0);
    k.u64(size[0].into());
    k.u64(size[1].into());
    k.f64s(&per.now.0);
    frame.key(&mut k);
    let key = k.finish();
    let known = ctx.maps.borrow().get(&key).cloned();
    if let Some((comp, levels)) = known {
        // As in `nested_comp`.
        ctx.enter(depth + levels)?;
        return Ok(place(comp));
    }
    let outside = ctx.deepest.replace(depth);
    let plain = ctx.plain(origin);
    let ops = plan_layer_body(ctx, other, &layer, &per, plain, None, depth, f, par, size)?;
    let levels = ctx.deepest.get() - depth;
    ctx.deepest.set(outside.max(depth + levels));
    let comp = (!ops.is_empty()).then(|| Arc::new(ctx.comp(other, size, [0.0; 4], ops)));
    ctx.maps.borrow_mut().insert(key, (comp.clone(), levels));
    Ok(place(comp))
}

/// The plan of a layer with effects. `None` if none of them does anything.
#[allow(clippy::too_many_arguments)]
fn plan_with_effects(
    ctx: &Ctx<'_>,
    id: Id,
    layer: &Layer,
    per: &Motion<'_>,
    out: (BlendParams, &Option<Box<LayerPlan>>),
    depth: usize,
    (f, comp_par): (f64, f64),
    view: [u32; 2],
) -> Result<Option<Vec<LayerPlan>>, PlanError> {
    if layer.effects.iter().all(|e| !e.enabled) || layer.switches.adjustment {
        return Ok(None);
    }
    let (blend, matte) = out;
    let center = per.now.2;
    let tau = layer_time(layer, center);
    let aspect = aspect_of(ctx, layer, comp_par);
    let area = area_of_layer(ctx.project, layer, tau, aspect);
    let values = effects_of(ctx, layer, tau, area);
    if values.is_empty() {
        return Ok(None);
    }
    let largest = ctx.settings.largest;
    let corner = corner_of(&blend);
    let place = Place {
        to_render: per.all.iter().map(|(m, _, _)| map_of(m)).collect(),
        view: view.map(f64::from),
    };
    let collapsed = layer.switches.collapse && matches!(layer.kind, LayerKind::Comp { .. });
    let chain = if collapsed {
        // Its layers are drawn at the size they have in the frame, and so are the effects.
        let map = compose(&moved(corner.map(|v| v as f64)), &per.now.0);
        let [x, y] = corner;
        let seen = [x, y, x + i64::from(view[0]), y + i64::from(view[1])];
        Chain::new(
            &values,
            Space::Frame(map),
            None,
            effects::area_of(seen),
            largest,
        )
    } else {
        let scale = match layer.kind {
            LayerKind::Text { .. } | LayerKind::Shape => place.scale(),
            _ => [1.0 / (f * aspect), 1.0 / f],
        };
        let Some(seen) = place.seen() else {
            return Ok(Some(Vec::new()));
        };
        // And what the filter reads around it.
        let samples = samples_of(&per.all, scale.map(|s| 1.0 / s));
        let coarsest = samples.iter().map(|s| s.lod).fold(0.0, f64::max);
        let around = 4.0 * (coarsest.ceil() + 1.0).exp2();
        let seen = seen.inflate(around / scale[0], around / scale[1]);
        // Letters and shapes can be drawn as large as one likes, and with them all that the
        // effects read around them. Far larger than the frame nobody sees the difference.
        let largest = match layer.kind {
            LayerKind::Text { .. } | LayerKind::Shape => {
                effects::near(largest, view.map(f64::from))
            }
            _ => largest,
        };
        let fills = area.map(|a| [a.x0, a.y0, a.x1, a.y1]);
        let seen = [seen.x0, seen.y0, seen.x1, seen.y1];
        Chain::new(&values, Space::Own(scale), fills, seen, largest)
    };
    let Some(chain) = chain else {
        return Ok(Some(Vec::new()));
    };
    // The layer alone, on the picture for the first effect.
    let (from, to) = (chain.from(), chain.to());
    let start = [from[0], from[1]];
    let inner = if collapsed {
        let m = moved([0, 1].map(|i| (corner[i] - start[i]) as f64));
        let to = |(p, o, t): &Placed| (compose(&m, p), *o, *t);
        Motion {
            at: per.at,
            frame: per.frame,
            now: to(&per.now),
            all: per.all.iter().map(to).collect(),
            moment: per.moment,
        }
    } else {
        let m = moved(start.map(|v| -(v as f64)));
        let now = (compose(&m, &chain.map), 1.0, center);
        Motion {
            at: per.at,
            frame: per.frame,
            now,
            all: vec![now],
            moment: per.moment,
        }
    };
    let size = effects::size_of(from);
    let plain = ctx.plain(start.map(|v| v as i32 as u32));
    let ops = plan_layer_alone(
        ctx, id, layer, &inner, plain, None, depth, f, comp_par, size,
    )?;
    let samples = if collapsed {
        in_place(to, corner)
    } else {
        let [sx, _, _, _, sy, _] = chain.map;
        let mut all = samples_of(&per.all, [1.0 / sx, 1.0 / sy]);
        for s in &mut all {
            s.inv[2] -= to[0] as f64;
            s.inv[5] -= to[1] as f64;
        }
        all
    };
    if samples.iter().all(|s| s.opacity <= 0.0) {
        return Ok(Some(Vec::new()));
    }
    let input = Arc::new(ctx.comp(id, size, [0.0; 4], ops));
    let maps = maps_of(ctx, id, per, &chain, area, depth)?;
    let mut p = LayerPlan {
        key: 0,
        layer: id,
        row: id,
        source: SourcePlan::Effects(Box::new(chain.plan(Some(input), from, maps))),
        samples,
        masks: None,
        adjustment: false,
        effects: None,
        blend,
        matte: matte.clone(),
    };
    p.rekey();
    Ok(Some(vec![p]))
}

#[allow(clippy::too_many_arguments)]
fn plan_layer_body(
    ctx: &Ctx<'_>,
    id: Id,
    layer: &Layer,
    per: &Motion<'_>,
    blend: BlendParams,
    matte: Option<Box<LayerPlan>>,
    depth: usize,
    f: f64,
    comp_par: f64,
    view: [u32; 2],
) -> Result<Vec<LayerPlan>, PlanError> {
    let out = (blend, &matte);
    if let Some(p) = plan_with_effects(ctx, id, layer, per, out, depth, (f, comp_par), view)? {
        return Ok(p);
    }
    plan_layer_alone(ctx, id, layer, per, blend, matte, depth, f, comp_par, view)
}

/// What an adjustment layer does to the frame below it, if anything.
fn plan_adjustment(
    ctx: &Ctx<'_>,
    (id, layer): (Id, &Layer),
    per: &Motion<'_>,
    corner: [i64; 2],
    area: Option<Rect>,
    view: [u32; 2],
    depth: usize,
) -> Result<Option<Box<EffectsPlan>>, PlanError> {
    let (m, _, center) = &per.now;
    let values = effects_of(ctx, layer, layer_time(layer, *center), area);
    if values.is_empty() {
        return Ok(None);
    }
    let map = compose(&moved(corner.map(|v| v as f64)), m);
    let [x, y] = corner;
    let frame = [x, y, x + i64::from(view[0]), y + i64::from(view[1])];
    let seen = effects::area_of(frame);
    let Some(chain) = Chain::new(&values, Space::Below(map), None, seen, ctx.settings.largest)
    else {
        return Ok(None);
    };
    ctx.reach.set(ctx.reach.get() + chain.reach);
    let maps = maps_of(ctx, id, per, &chain, area, depth)?;
    Ok(Some(Box::new(chain.plan(None, frame, maps))))
}

/// A nested composition that moves while things move in it, drawn at several times while the
/// shutter is open: two movements against each other cancel out, which two blurs one after
/// the other would not. `None` if either stands still, for then those are the same.
///
/// The parts are added up in 32 bits, whatever the depth of the project is.
fn plan_moments(
    ctx: &Ctx<'_>,
    (id, layer): (Id, &Layer),
    per: &Motion<'_>,
    (blend, matte): (BlendParams, &Option<Box<LayerPlan>>),
    depth: usize,
    (f, comp_par): (f64, f64),
    view: [u32; 2],
) -> Result<Option<LayerPlan>, PlanError> {
    let LayerKind::Comp { item } = &layer.kind else {
        return Ok(None);
    };
    let n = per.all.len();
    // Pictures within pictures would multiply.
    if n < 2 || per.moment || layer.switches.collapse || layer.switches.adjustment {
        return Ok(None);
    }
    let nested = ctx.project.comp(*item).ok_or(PlanError::NoComp(*item))?;
    let s = &nested.settings;
    let [_, _, w, h] = region_pixels([s.width, s.height], None, ctx.settings.downsample);
    // TODO: one larger than a texture is still drawn at the time of the frame alone.
    if w.max(h) > ctx.settings.largest {
        return Ok(None);
    }
    let aspect = s.pixel_ratio() / comp_par;
    let area = Rect::new(0.0, 0.0, f64::from(s.width) * aspect, f64::from(s.height));
    let (first, last) = (per.all[0].2.0 as f64, per.all[n - 1].2.0 as f64);
    let step = (last - first) / (n - 1) as f64;
    // The time in the composition where sample `i` begins.
    let begin = |i: usize| {
        let t = Time((first + step * (i as f64 - 0.5)).round() as i64);
        ctx.source_time(per.at.0, id, layer, t)
    };
    let far = way(&per.all, area, view);
    if far < MOMENT_STEP {
        return Ok(None);
    }
    let far = far.min(comp_way(ctx, *item, begin(0), begin(n)));
    let count = ((far / MOMENT_STEP).ceil() as usize)
        .min(MAX_MOMENTS)
        .min(n);
    if count < 2 {
        return Ok(None);
    }
    let place = Place {
        to_render: per.all.iter().map(|(m, _, _)| map_of(m)).collect(),
        view: view.map(f64::from),
    };
    let masks = if layer.masks.is_empty() {
        None
    } else {
        let to_layer = Map::scale_non_uniform(f * aspect, f);
        let tau = layer_time(layer, per.now.2);
        vector::plan_masks(layer, tau, &place, Some(area), Some(to_layer)).map(Box::new)
    };
    let t = time_from_seconds(source_seconds(layer, per.now.2));
    let mut ops = Vec::new();
    for i in 0..count {
        let (from, to) = (n * i / count, n * (i + 1) / count);
        let mut samples = samples_of(&per.all[from..to], [f * aspect, f]);
        for s in &mut samples {
            s.opacity *= (to - from) as f64 / n as f64;
        }
        if samples.iter().all(|s| s.opacity <= 0.0) {
            continue;
        }
        let part = Some((begin(from), begin(to)));
        let mut op = LayerPlan {
            key: 0,
            layer: id,
            row: id,
            source: SourcePlan::Comp(nested_comp(ctx, (*item, t, None, part), depth + 1)?),
            samples,
            masks: masks.clone(),
            adjustment: false,
            effects: None,
            blend: BlendParams {
                origin: blend.origin,
                ..BlendParams::new(BlendMode::AlphaAdd)
            },
            matte: None,
        };
        op.blend.clamp = false;
        op.blend.quantize8 = false;
        op.rekey();
        ops.push(op);
    }
    let mut k = Key::new();
    k.str("moments");
    k.u64(view[0].into());
    k.u64(view[1].into());
    for op in &ops {
        k.u64(op.key);
    }
    let sum = CompPlan::new(k.finish(), id, view, [0.0; 4], ops, Depth::ThirtyTwo);
    let mut p = LayerPlan {
        key: 0,
        layer: id,
        row: id,
        source: SourcePlan::Comp(Arc::new(sum)),
        samples: vec![Sample {
            inv: AFFINE_ID,
            opacity: 1.0,
            lod: 0.0,
        }],
        masks: None,
        adjustment: false,
        effects: None,
        blend,
        matte: matte.clone(),
    };
    p.rekey();
    Ok(Some(p))
}

/// The plan of a layer without its effects.
#[allow(clippy::too_many_arguments)]
fn plan_layer_alone(
    ctx: &Ctx<'_>,
    id: Id,
    layer: &Layer,
    per: &Motion<'_>,
    blend: BlendParams,
    matte: Option<Box<LayerPlan>>,
    depth: usize,
    f: f64,
    comp_par: f64,
    view: [u32; 2],
) -> Result<Vec<LayerPlan>, PlanError> {
    let out = (blend, &matte);
    if let Some(p) = plan_moments(ctx, (id, layer), per, out, depth, (f, comp_par), view)? {
        return Ok(vec![p]);
    }
    let center = per.now.2;
    // Horizontal stretch of source pixels in composition pixels (pixel aspect ratios).
    let mut aspect = 1.0;
    let place = Place {
        to_render: per.all.iter().map(|(m, _, _)| map_of(m)).collect(),
        view: view.map(f64::from),
    };
    // The maps of shapes come with their picture.
    let mut own_maps = None;
    // Where in the layer its picture is, if that is known.
    let mut area = None;
    let (source, src_scale) = match &layer.kind {
        LayerKind::Solid {
            color,
            width,
            height,
        } => {
            let [r, g, b] = working_color(ctx, [color[0], color[1], color[2]]);
            let a = color[3].clamp(0.0, 1.0);
            area = Some(Rect::new(0.0, 0.0, f64::from(*width), f64::from(*height)));
            (
                SourcePlan::Solid {
                    color: [r * a, g * a, b * a, a],
                    width: f64::from(*width),
                    height: f64::from(*height),
                },
                1.0,
            )
        }
        LayerKind::Comp { item } => {
            let simple = blend.mode == BlendMode::Normal
                && blend.matte.is_none()
                && !blend.preserve_transparency
                && !layer.switches.adjustment
                && layer.masks.is_empty();
            let nested = ctx.project.comp(*item).ok_or(PlanError::NoComp(*item))?;
            let stretch = nested.settings.pixel_ratio() / comp_par;
            if layer.switches.collapse {
                let to = Outer {
                    to_render: AFFINE_ID,
                    opacity: 1.0,
                    t: center,
                    origin: blend.origin,
                    view,
                };
                let of = (per.at.0, id, layer);
                let all = per.all.iter().map(|p| within(ctx, of, p, stretch, &to));
                let inner = Frame {
                    now: within(ctx, of, &per.now, stretch, &to),
                    blur: Blur::Samples(all.collect()),
                    moment: per.moment,
                };
                let now = ctx.at(*item, inner.now.t)?;
                let children = plan_layers(ctx, (*item, &now), &inner, depth + 1)?;
                if simple {
                    // Children blend straight into this composition.
                    return Ok(children);
                }
                (SourcePlan::Group(children), 0.0)
            } else {
                let t = time_from_seconds(source_seconds(layer, center));
                let s = &nested.settings;
                aspect = stretch;
                let wide = f64::from(s.width) * aspect;
                area = Some(Rect::new(0.0, 0.0, wide, f64::from(s.height)));
                let [_, _, w, h] =
                    region_pixels([s.width, s.height], None, ctx.settings.downsample);
                let source = if w.max(h) <= ctx.settings.largest {
                    SourcePlan::Comp(nested_comp(ctx, (*item, t, None, None), depth + 1)?)
                } else {
                    let samples = samples_of(&per.all, [f * aspect, f]);
                    match plan_tiled(ctx, (*item, t), [w, h], &samples, view, depth + 1)? {
                        Some(p) => SourcePlan::Tiled(Box::new(p)),
                        // Out of sight, but a matte or an adjustment still counts.
                        None => SourcePlan::Solid {
                            color: [0.0; 4],
                            width: 0.0,
                            height: 0.0,
                        },
                    }
                };
                (source, f)
            }
        }
        LayerKind::Footage { item } => {
            let Some(ItemKind::Footage(fp)) = ctx.project.items.get(item).map(|i| &i.kind) else {
                return Ok(Vec::new());
            };
            aspect = fp.pixel_ratio() / comp_par;
            area = fp.meta.as_ref().map(|m| {
                let wide = f64::from(m.width) * aspect;
                Rect::new(0.0, 0.0, wide, f64::from(m.height))
            });
            let (conversion, linearize) = match (&ctx.color, &fp.color_space) {
                (WorkingColor::Managed { config, space }, Some(from)) if from != space => (
                    Some(Conversion::Spaces {
                        config: config.clone(),
                        from: from.clone(),
                        to: space.clone(),
                    }),
                    false,
                ),
                (WorkingColor::Unmanaged { linear: true }, _) => (None, true),
                _ => (None, false),
            };
            (
                SourcePlan::Footage(FootagePlan {
                    item: *item,
                    reading: {
                        let mut k = Key::new();
                        k.str(&format!("{fp:?}"));
                        k.finish()
                    },
                    seconds: source_seconds(layer, center),
                    alpha: fp.alpha,
                    conversion,
                    linearize,
                }),
                1.0,
            )
        }
        LayerKind::Text { .. } => {
            let linear = matches!(ctx.color, WorkingColor::Unmanaged { linear: true });
            let tau = layer_time(layer, center);
            let conversion = match &ctx.color {
                WorkingColor::Managed { config, space } if space != PICTURES => {
                    Some(Conversion::Spaces {
                        config: config.clone(),
                        from: PICTURES.to_owned(),
                        to: space.clone(),
                    })
                }
                _ => None,
            };
            let now = mish_anim::text::shown(layer, tau);
            let LayerKind::Text { text, .. } = &now.kind else {
                return Ok(Vec::new());
            };
            let planned = vector::plan_text(&now, text, tau, &place, linear, conversion);
            let Some((plan, maps)) = planned else {
                return Ok(Vec::new());
            };
            own_maps = Some((plan.grid.to_px.inverse(), maps));
            (SourcePlan::Shapes(Box::new(plan)), 1.0)
        }
        LayerKind::Shape => {
            let linear = matches!(ctx.color, WorkingColor::Unmanaged { linear: true });
            let tau = layer_time(layer, center);
            let Some((plan, maps)) = vector::plan_shapes(layer, tau, &place, linear) else {
                return Ok(Vec::new());
            };
            own_maps = Some((plan.grid.to_px.inverse(), maps));
            (SourcePlan::Shapes(Box::new(plan)), 1.0)
        }
        // Nulls, cameras and lights never draw. 3D models arrive with their phase
        // (docs/PARITY.md).
        _ => return Ok(Vec::new()),
    };
    // From the source to the layer, for the masks.
    let to_layer = match &own_maps {
        Some((to_layer, _)) => Some(*to_layer),
        None if src_scale == 0.0 => None,
        None => Some(Map::scale_non_uniform(src_scale * aspect, src_scale)),
    };
    let masks = if layer.masks.is_empty() {
        None
    } else {
        let tau = layer_time(layer, center);
        vector::plan_masks(layer, tau, &place, area, to_layer).map(Box::new)
    };
    let samples: Vec<Sample> = if let Some((_, maps)) = &own_maps {
        let each = maps.iter().zip(&per.all);
        each.filter(|(m, _)| m.is_finite())
            .map(|(m, (_, opacity, _))| Sample {
                inv: affine_from(*m),
                opacity: *opacity,
                lod: 0.0,
            })
            .collect()
    } else if src_scale == 0.0 {
        // A group is already in render pixels.
        vec![Sample {
            inv: AFFINE_ID,
            opacity: 1.0,
            lod: 0.0,
        }]
    } else {
        samples_of(&per.all, [src_scale * aspect, src_scale])
    };
    if samples.is_empty() || samples.iter().all(|s| s.opacity <= 0.0) && !layer.switches.adjustment
    {
        return Ok(Vec::new());
    }
    let effects = if layer.switches.adjustment {
        plan_adjustment(ctx, (id, layer), per, corner_of(&blend), area, view, depth)?
    } else {
        None
    };
    let mut p = LayerPlan {
        key: 0,
        layer: id,
        row: id,
        source,
        samples,
        masks,
        adjustment: layer.switches.adjustment,
        effects,
        blend,
        matte,
    };
    p.rekey();
    Ok(vec![p])
}

impl LayerPlan {
    /// Several layers drawn together as one, for a layer that needs them as its matte.
    fn group(layer: Id, plans: Vec<LayerPlan>, like: BlendParams) -> LayerPlan {
        let mut p = LayerPlan {
            key: 0,
            layer,
            row: layer,
            source: SourcePlan::Group(plans),
            samples: vec![Sample {
                inv: AFFINE_ID,
                opacity: 1.0,
                lod: 0.0,
            }],
            masks: None,
            adjustment: false,
            effects: None,
            blend: BlendParams {
                mode: BlendMode::Normal,
                matte: None,
                preserve_transparency: false,
                ..like
            },
            matte: None,
        };
        p.rekey();
        p
    }

    fn rekey(&mut self) {
        let mut k = Key::new();
        k.u64(self.layer.0);
        source_key(&self.source, &mut k);
        for s in &self.samples {
            k.f64s(&s.inv);
            k.f64s(&[s.opacity, s.lod]);
        }
        k.u64(self.masks.as_ref().map_or(0, |m| m.full_key()));
        k.u64(u64::from(self.adjustment));
        if let Some(e) = &self.effects {
            k.u64(e.key);
        }
        k.u64(self.blend.mode.index().into());
        k.u64(self.blend.seed.into());
        if matches!(
            self.blend.mode,
            BlendMode::Dissolve | BlendMode::DancingDissolve
        ) {
            for v in self.blend.origin {
                k.u64(v.into());
            }
        }
        k.u64(u64::from(self.blend.preserve_transparency));
        k.u64(u64::from(self.blend.clamp) | u64::from(self.blend.quantize8) << 1);
        k.u64(self.blend.matte.map_or(9, |m| m as u64));
        if let Some(m) = &self.matte {
            k.u64(m.key);
        }
        self.key = k.finish();
    }
}

fn source_key(s: &SourcePlan, k: &mut Key) {
    match s {
        SourcePlan::Solid {
            color,
            width,
            height,
        } => {
            k.u64(1);
            k.f64s(color);
            k.f64s(&[*width, *height]);
        }
        SourcePlan::Comp(c) => {
            k.u64(2);
            k.u64(c.key);
        }
        SourcePlan::Tiled(t) => {
            k.u64(7);
            k.u64(t.key);
        }
        SourcePlan::Footage(f) => {
            k.u64(3);
            k.u64(f.item.0);
            k.u64(f.reading);
            k.f64s(&[f.seconds]);
            k.u64(f.alpha as u64);
            k.u64(u64::from(f.linearize));
            if let Some(c) = &f.conversion {
                k.str(&format!("{c:?}"));
            }
        }
        SourcePlan::Group(ops) => {
            k.u64(4);
            for o in ops {
                k.u64(o.key);
            }
        }
        SourcePlan::Shapes(s) => {
            k.u64(6);
            k.u64(s.key);
        }
        SourcePlan::Effects(e) => {
            k.u64(8);
            k.u64(e.key);
        }
    }
}
