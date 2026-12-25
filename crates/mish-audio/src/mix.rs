// SPDX-License-Identifier: GPL-3.0-only
//! Mixing a composition's sound.
//!
//! Every audible layer (Audio switch on, solo rules as for pictures) adds its source to the
//! stereo mix at the same instants its pictures play: in/out points, start time, stretch,
//! reverse and Time Remap are all honoured. Audio Levels (dB, left and right) may be
//! keyframed; the gain is evaluated at block edges and ramped in between, so animated
//! levels do not click. Nested compositions mix recursively.
//!
//! Positions are integers: one mix sample is a whole number of flicks at 44.1, 48 and
//! 96 kHz, so a layer's start lands on an exact sample and nothing drifts.

use mish_anim::eval::value_at;
use mish_anim::time::{layer_time, source_seconds};
use mish_core::layer::{Layer, LayerKind, Stretch, props};
use mish_core::property::path;
use mish_core::time::{FLICKS_PER_SECOND, Time};
use mish_core::value::Value;
use mish_core::{Id, Project};
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::sync::Arc;

/// Samples per gain step.
const BLOCK: usize = 256;
/// Nested compositions deeper than this are silent (cycles are refused by the model).
const MAX_DEPTH: u32 = 32;

/// What nested compositions sounded like, at most this many values at a time.
const KEEP: usize = 1 << 24;

/// Layers that may sound at once, those in nested compositions included, as for pictures.
/// Thirty levels that each play the next one twice, a little apart, are 2^30 different
/// sounds: a mix of more than this is silent, for it would not be ready in this century.
const MAX_LAYERS: i64 = 100_000;
/// Source samples further away than this do not exist, whatever Time Remap says.
const FAR: f64 = (1i64 << 50) as f64;

/// The sound of nested compositions mixed so far, by the composition, its first sample, how
/// many there are and how deep it lies. Without it one that several layers play is mixed for
/// each of them, which takes for ever where such compositions are nested.
#[derive(Default)]
struct Mixed {
    sounds: HashMap<(Id, i64, usize, u32), Arc<[f32]>>,
    values: usize,
}

/// What one mix reads from.
struct Sources<'a> {
    project: &'a Project,
    pcm: &'a dyn Pcm,
    mixed: RefCell<Mixed>,
    /// Samples that may still be mixed.
    left: Cell<i64>,
}

impl Sources<'_> {
    /// Counts samples that are about to be mixed. False if they are too many.
    fn may_mix(&self, samples: usize) -> bool {
        self.left
            .set(self.left.get().saturating_sub(samples as i64));
        self.left.get() >= 0
    }
}

/// Where footage sound comes from.
pub trait Pcm {
    /// Fills `out` (interleaved stereo at the mixer's rate) with footage `item` starting at
    /// source sample `start` (sample 0 is source time 0). Silence where there is no sound.
    /// Returns `false` when the item has no sound at all.
    fn read(&self, item: Id, start: i64, out: &mut [f32]) -> bool;

    /// The project has changed: footage may be new, another file, or gone. Called on the
    /// thread that reads.
    fn follow(&self, _project: &Project) {}
}

/// No footage sound (tests, silent previews).
#[derive(Clone, Copy, Debug, Default)]
pub struct NoPcm;

impl Pcm for NoPcm {
    fn read(&self, _item: Id, _start: i64, out: &mut [f32]) -> bool {
        out.fill(0.0);
        false
    }
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
#[error("{0} Hz does not divide a second of flicks evenly")]
pub struct BadRate(pub u32);

#[derive(Clone, Copy, Debug)]
pub struct Mixer {
    rate: u32,
    flicks: i64,
    /// What expressions ask of others.
    host: mish_expr::Host,
}

/// What the expressions of a layer make of a block: its levels where it begins and ends, and
/// the place in the source of every sample, if that is what they change.
type Said = ([[f32; 2]; 2], Option<Vec<f64>>);

fn db_to_gain(db: f64) -> f32 {
    if db <= -192.0 {
        0.0
    } else {
        10f64.powf(db / 20.0) as f32
    }
}

/// Left and right gain of a layer at layer time `tau`.
fn levels(layer: &Layer, tau: Time) -> [f32; 2] {
    match layer
        .props
        .get(&path(&[props::AUDIO, props::AUDIO_LEVELS]))
        .map(|p| value_at(p, tau))
    {
        Some(Value::Vec2([l, r])) => [db_to_gain(l), db_to_gain(r)],
        Some(Value::Scalar(v)) => [db_to_gain(v); 2],
        _ => [1.0, 1.0],
    }
}

impl Mixer {
    pub fn new(rate: u32) -> Result<Mixer, BadRate> {
        if rate == 0 || FLICKS_PER_SECOND % i64::from(rate) != 0 {
            return Err(BadRate(rate));
        }
        Ok(Mixer {
            rate,
            flicks: FLICKS_PER_SECOND / i64::from(rate),
            host: mish_expr::Host::default(),
        })
    }

    /// For expressions that ask about effects and sizes.
    #[must_use]
    pub fn with_host(self, host: mish_expr::Host) -> Mixer {
        Mixer { host, ..self }
    }

    fn said(
        &self,
        project: &Project,
        (comp, id): (Id, Id),
        layer: &Layer,
        (s0, n): (i64, usize),
    ) -> Option<Said> {
        let live = |p: &[String]| {
            layer
                .props
                .get(p)
                .is_some_and(|p| p.live_expression().is_some())
        };
        let remap = layer.time_remap_enabled() && live(&path(&[props::TIME_REMAP]));
        if !remap && !live(&path(&[props::AUDIO, props::AUDIO_LEVELS])) {
            return None;
        }
        let own = *self;
        mish_expr::with(project, self.host, move |project, e| {
            let layer = project.comp(comp)?.layers.get(&id)?;
            let gains = [s0, s0 + n as i64].map(|s| {
                let t = own.time_of(s);
                let now = e.layer(comp, id, layer, t);
                levels(now.as_ref().unwrap_or(layer), layer_time(layer, t))
            });
            let mut place = |i| e.source_seconds(comp, id, layer, own.time_of(s0 + i as i64));
            Some((gains, remap.then(|| (0..n).map(&mut place).collect())))
        })
        .flatten()
    }

    pub fn rate(&self) -> u32 {
        self.rate
    }

    /// Composition time of mix sample `s`.
    pub fn time_of(&self, s: i64) -> Time {
        Time(s.saturating_mul(self.flicks))
    }

    /// Mix sample at composition time `t` (rounded down).
    pub fn sample_at(&self, t: Time) -> i64 {
        t.0.div_euclid(self.flicks)
    }

    /// Mixes composition `comp` from sample `start` into `out` (interleaved stereo).
    pub fn render(&self, project: &Project, comp: Id, start: i64, out: &mut [f32], pcm: &dyn Pcm) {
        out.fill(0.0);
        let all = Sources {
            project,
            pcm,
            mixed: RefCell::default(),
            left: Cell::new(MAX_LAYERS * (out.len() / 2).max(BLOCK) as i64),
        };
        self.comp_into(&all, comp, start, out, 0);
        if all.left.get() < 0 {
            out.fill(0.0);
        }
    }

    fn comp_into(&self, src: &Sources<'_>, comp: Id, start: i64, out: &mut [f32], depth: u32) {
        let Some(c) = src.project.comp(comp) else {
            return;
        };
        if depth > MAX_DEPTH {
            return;
        }
        let solo = c.layers.values().any(|l| l.switches.solo);
        for (id, layer) in c.layers_in_order() {
            if !layer.switches.audio || (solo && !layer.switches.solo) {
                continue;
            }
            if !matches!(
                layer.kind,
                LayerKind::Footage { .. } | LayerKind::Comp { .. }
            ) {
                continue;
            }
            let n = out.len() / 2;
            let mut done = 0;
            while done < n {
                let len = BLOCK.min(n - done);
                if !src.may_mix(1) {
                    return;
                }
                let s0 = start + done as i64;
                let part = &mut out[2 * done..2 * (done + len)];
                self.layer_block(src, (comp, id), layer, s0, part, depth);
                done += len;
            }
        }
    }

    /// Reads the layer's source for mix samples `[from, from + n)` at source sample
    /// positions given by `pos` (fractional when stretched or remapped).
    fn source(
        &self,
        src: &Sources<'_>,
        layer: &Layer,
        from: i64,
        buf: &mut [f32],
        depth: u32,
    ) -> bool {
        match layer.kind {
            LayerKind::Footage { item } => src.pcm.read(item, from, buf),
            LayerKind::Comp { item } => {
                let key = (item, from, buf.len(), depth);
                let known = src.mixed.borrow().sounds.get(&key).cloned();
                if let Some(sound) = known {
                    buf.copy_from_slice(&sound);
                    return true;
                }
                buf.fill(0.0);
                self.comp_into(src, item, from, buf, depth + 1);
                let mut mixed = src.mixed.borrow_mut();
                if mixed.values + buf.len() > KEEP {
                    *mixed = Mixed::default();
                }
                mixed.values += buf.len();
                mixed.sounds.insert(key, Arc::from(&*buf));
                true
            }
            _ => false,
        }
    }

    fn layer_block(
        &self,
        all: &Sources<'_>,
        at: (Id, Id),
        layer: &Layer,
        s0: i64,
        out: &mut [f32],
        depth: u32,
    ) {
        let n = out.len() / 2;
        let t0 = self.time_of(s0);
        let t1 = self.time_of(s0 + n as i64);
        if t1 <= layer.in_point || t0 >= layer.out_point {
            return;
        }
        let active = |i: usize| {
            let t = self.time_of(s0 + i as i64);
            layer.in_point <= t && t < layer.out_point
        };
        if !all.may_mix(n) {
            return;
        }
        let (gains, places) = match self.said(all.project, at, layer, (s0, n)) {
            Some((gains, places)) => (gains, places),
            None => ([t0, t1].map(|t| levels(layer, layer_time(layer, t))), None),
        };
        let mut src = vec![0.0f32; 2 * n];
        let linear = layer.stretch == Stretch::NORMAL && !layer.time_remap_enabled();
        if linear {
            // Source sample = composition sample minus the layer's start, exactly.
            let from = (t0.0 - layer.start_time.0).div_euclid(self.flicks);
            if !self.source(all, layer, from, &mut src, depth) {
                return;
            }
        } else {
            // Stretched, reversed or remapped: source position per sample, then linear
            // interpolation between source samples.
            let rate = f64::from(self.rate);
            let pos: Vec<f64> = (0..n)
                .map(|i| match &places {
                    Some(p) => p[i],
                    None => source_seconds(layer, self.time_of(s0 + i as i64)),
                })
                .map(|p| p * rate)
                .map(|p| if p.is_nan() { 0.0 } else { p.clamp(-FAR, FAR) })
                .collect();
            let lo = pos.iter().copied().fold(f64::INFINITY, f64::min).floor() as i64;
            let hi = pos.iter().copied().fold(f64::NEG_INFINITY, f64::max).ceil() as i64 + 1;
            let span = (hi - lo + 1).clamp(1, 1 << 22) as usize;
            if !all.may_mix(span) {
                return;
            }
            let mut raw = vec![0.0f32; 2 * span];
            if !self.source(all, layer, lo, &mut raw, depth) {
                return;
            }
            for (i, p) in pos.iter().enumerate() {
                let k = (p.floor() as i64 - lo).clamp(0, span as i64 - 1) as usize;
                let k1 = (k + 1).min(span - 1);
                let f = (p - p.floor()) as f32;
                src[2 * i] = raw[2 * k] + (raw[2 * k1] - raw[2 * k]) * f;
                src[2 * i + 1] = raw[2 * k + 1] + (raw[2 * k1 + 1] - raw[2 * k + 1]) * f;
            }
        }
        let [g0, g1] = gains;
        for i in 0..n {
            if !active(i) {
                continue;
            }
            let f = i as f32 / n as f32;
            let gl = g0[0] + (g1[0] - g0[0]) * f;
            let gr = g0[1] + (g1[1] - g0[1]) * f;
            out[2 * i] += src[2 * i] * gl;
            out[2 * i + 1] += src[2 * i + 1] * gr;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::Doc;
    use mish_core::command::Command;
    use mish_core::project::{CompSettings, Footage, MotionBlur};
    use mish_core::property::{Keyframe, Property};
    use mish_core::time::FrameRate;

    /// Footage sound: sample k of item `i` has value `i * 1000 + k` on the left and its
    /// negative on the right, for `len` samples.
    struct Ramp {
        len: i64,
    }

    impl Pcm for Ramp {
        fn read(&self, item: Id, start: i64, out: &mut [f32]) -> bool {
            for (i, o) in out.chunks_exact_mut(2).enumerate() {
                let k = start + i as i64;
                let v = if (0..self.len).contains(&k) {
                    (item.0 as i64 * 1000 + k) as f32
                } else {
                    0.0
                };
                o[0] = v;
                o[1] = -v;
            }
            true
        }
    }

    const S: i64 = FLICKS_PER_SECOND;

    fn project() -> (Doc, Id, Id) {
        let mut d = Doc::new(Project::new());
        let foot = Id(1);
        let comp = Id(2);
        d.apply(Command::AddFootage {
            id: foot,
            name: "a.wav".into(),
            parent: None,
            footage: Footage::file("/a.wav"),
        })
        .unwrap();
        d.apply(Command::AddComp {
            id: comp,
            name: "Main".into(),
            parent: None,
            settings: CompSettings {
                width: 64,
                height: 64,
                pixel_aspect: [1, 1],
                frame_rate: FrameRate::FPS_25,
                duration: Time(10 * S),
                start_time: Time::ZERO,
                background: [0.0; 3],
                motion_blur: MotionBlur::default(),
            },
        })
        .unwrap();
        (d, foot, comp)
    }

    fn add_layer(d: &mut Doc, comp: Id, id: Id, layer: Layer) {
        d.apply(Command::AddLayer {
            comp,
            id,
            index: 0,
            layer: Box::new(layer),
        })
        .unwrap();
    }

    #[test]
    fn a_layer_plays_its_source_allits_start_exactly() {
        let m = Mixer::new(48_000).unwrap();
        let (mut d, foot, comp) = project();
        // Starts at 0.5 s, in point 1 s, out point 2 s.
        let mut l = Layer::new("a", LayerKind::Footage { item: foot }, Time(S), Time(2 * S));
        l.start_time = Time(S / 2);
        add_layer(&mut d, comp, Id(3), l.with_audio());
        let mut out = vec![0.0; 2 * 100];
        m.render(
            d.project(),
            comp,
            48_000 - 50,
            &mut out,
            &Ramp { len: 1 << 30 },
        );
        // Before the in point: silence. At 1 s: source sample 24 000.
        assert_eq!(out[2 * 49], 0.0);
        assert_eq!(out[2 * 50], 1000.0 + 24_000.0);
        assert_eq!(out[2 * 51 + 1], -(1000.0 + 24_001.0));
    }

    #[test]
    fn splitting_a_layer_changes_no_sample() {
        let (mut d, foot, comp) = project();
        let mut l = Layer::new("a", LayerKind::Footage { item: foot }, Time(0), Time(4 * S));
        l.start_time = Time(S / 2);
        add_layer(&mut d, comp, Id(3), l.with_audio());
        let mix = |d: &Doc| {
            let mut out = vec![0.0f32; 2 * 48_000];
            // The cut falls inside the second block.
            for (i, block) in out.chunks_mut(2 * 1000).enumerate() {
                let from = 48_000 + 1000 * i as i64;
                Mixer::new(48_000).expect("rate").render(
                    d.project(),
                    comp,
                    from,
                    block,
                    &Ramp { len: 1_000_000 },
                );
            }
            out
        };
        let before = mix(&d);
        let t = Time(S + S / 48_000 * 1500);
        let (commands, new) =
            mish_anim::ops::split_layers(d.project(), comp, &[Id(3)], t).expect("split");
        assert_eq!(new.len(), 1);
        for c in commands {
            d.apply(c).expect("apply");
        }
        assert!(before.iter().any(|v| *v != 0.0));
        assert_eq!(mix(&d), before);
    }

    #[test]
    fn levels_mute_and_solo() {
        let m = Mixer::new(48_000).unwrap();
        let (mut d, foot, comp) = project();
        let mut a = Layer::new(
            "a",
            LayerKind::Footage { item: foot },
            Time::ZERO,
            Time(5 * S),
        )
        .with_audio();
        a.props
            .get_mut(&path(&[props::AUDIO, props::AUDIO_LEVELS]))
            .unwrap()
            .value = Value::Vec2([-6.020_599_913, 0.0]);
        add_layer(&mut d, comp, Id(3), a);
        let mut out = vec![0.0; 2 * 4];
        m.render(d.project(), comp, 10, &mut out, &Ramp { len: 1 << 30 });
        assert!((out[0] - 1010.0 / 2.0).abs() < 1e-3);
        assert_eq!(out[1], -1010.0);
        // A soloed silent layer mutes the other one.
        let mut b = Layer::new("b", LayerKind::Null, Time::ZERO, Time(5 * S));
        b.switches.solo = true;
        add_layer(&mut d, comp, Id(4), b);
        m.render(d.project(), comp, 10, &mut out, &Ramp { len: 1 << 30 });
        assert!(out.iter().all(|v| *v == 0.0));
    }

    #[test]
    fn keyframed_levels_ramp_without_steps() {
        let m = Mixer::new(48_000).unwrap();
        let (mut d, foot, comp) = project();
        let mut a = Layer::new(
            "a",
            LayerKind::Footage { item: foot },
            Time::ZERO,
            Time(5 * S),
        )
        .with_audio();
        let p = a
            .props
            .get_mut(&path(&[props::AUDIO, props::AUDIO_LEVELS]))
            .unwrap();
        *p = Property::new(Value::Vec2([0.0, 0.0]));
        p.set_key(Keyframe::linear(Time::ZERO, Value::Vec2([-60.0, -60.0]), 2));
        p.set_key(Keyframe::linear(Time(S), Value::Vec2([0.0, 0.0]), 2));
        add_layer(&mut d, comp, Id(3), a);
        struct One;
        impl Pcm for One {
            fn read(&self, _: Id, _: i64, out: &mut [f32]) -> bool {
                out.fill(1.0);
                true
            }
        }
        let mut out = vec![0.0; 2 * 48_000];
        m.render(d.project(), comp, 0, &mut out, &One);
        let left: Vec<f32> = out.chunks(2).map(|c| c[0]).collect();
        assert!(left[0] < 0.002 && left[47_999] > 0.99);
        // Monotonic, and no jump bigger than the slope allows.
        let max_step = left.windows(2).map(|w| w[1] - w[0]).fold(0.0f32, f32::max);
        assert!(left.windows(2).all(|w| w[1] >= w[0] - 1e-6));
        assert!(max_step < 0.002, "step {max_step}");
    }

    #[test]
    fn expressions_are_heard() {
        let levels = path(&[props::AUDIO, props::AUDIO_LEVELS]);
        let say = |p: &[String], text: &str| {
            let (mut d, foot, comp) = project();
            let kind = LayerKind::Footage { item: foot };
            let l = Layer::new("a", kind, Time(0), Time(4 * S)).with_audio();
            add_layer(&mut d, comp, Id(3), l);
            let at = mish_core::LayerRef { comp, layer: Id(3) };
            if p[0] == props::TIME_REMAP {
                d.apply(Command::InsertProperty {
                    at,
                    path: p.to_vec(),
                    prop: Property::new(Value::Scalar(0.0)),
                })
                .expect("a property");
            }
            d.apply(Command::SetExpression {
                at,
                path: p.to_vec(),
                expression: Some(mish_core::Expression::new(text)),
            })
            .expect("an expression");
            let mut out = vec![0.0f32; 2 * 1000];
            let m = Mixer::new(48_000).expect("rate");
            m.render(d.project(), comp, 48_000, &mut out, &Ramp { len: 1 << 20 });
            out
        };
        let plain = say(&levels, "value");
        assert!(plain.iter().any(|v| *v != 0.0));
        let half = say(&levels, "time >= 1 ? [20 * Math.log10(0.5), -200] : [0, 0]");
        for (a, b) in plain.chunks(2).zip(half.chunks(2)) {
            assert!(
                (a[0] * 0.5 - b[0]).abs() <= a[0].abs() * 1e-5,
                "{a:?} {b:?}"
            );
            assert_eq!(b[1], 0.0);
        }
        let remap = path(&[props::TIME_REMAP]);
        let same = say(&remap, "time");
        let near = plain
            .iter()
            .zip(&same)
            .all(|(a, b)| (a - b).abs() <= a.abs() * 1e-4);
        assert!(near, "{:?} {:?}", &plain[..6], &same[..6]);
        let back = say(&remap, "2 - time");
        // One second in it is at the same place, and goes the other way.
        assert!((back[0] - plain[0]).abs() <= plain[0].abs() * 1e-4);
        assert!(back[20] < back[0]);
    }

    #[test]
    fn reversed_and_stretched_layers() {
        let m = Mixer::new(48_000).unwrap();
        let (mut d, foot, comp) = project();
        let mut r = Layer::new("r", LayerKind::Footage { item: foot }, Time::ZERO, Time(S));
        r.stretch = Stretch::REVERSED;
        r.start_time = Time(S);
        add_layer(&mut d, comp, Id(3), r);
        let mut out = vec![0.0; 2 * 3];
        m.render(d.project(), comp, 0, &mut out, &Ramp { len: 1 << 30 });
        // At comp 0 the reversed layer plays source second 1 (sample 48 000), backwards.
        assert_eq!(out[0], 1000.0 + 48_000.0);
        assert_eq!(out[2], 1000.0 + 47_999.0);

        let (mut d, foot, comp) = project();
        let mut h = Layer::new(
            "h",
            LayerKind::Footage { item: foot },
            Time::ZERO,
            Time(4 * S),
        );
        h.stretch = Stretch { num: 2, den: 1 };
        add_layer(&mut d, comp, Id(3), h);
        m.render(d.project(), comp, 100, &mut out, &Ramp { len: 1 << 30 });
        // Twice as long: comp sample 100 is source sample 50, 101 is 50.5.
        assert_eq!(out[0], 1050.0);
        assert!((out[2] - 1050.5).abs() < 1e-3);
    }

    #[test]
    fn nested_compositions_mix_through() {
        let m = Mixer::new(48_000).unwrap();
        let (mut d, foot, inner) = project();
        add_layer(
            &mut d,
            inner,
            Id(3),
            Layer::new(
                "a",
                LayerKind::Footage { item: foot },
                Time::ZERO,
                Time(5 * S),
            ),
        );
        let outer = Id(4);
        let settings = d.project().comp(inner).unwrap().settings.clone();
        d.apply(Command::AddComp {
            id: outer,
            name: "Outer".into(),
            parent: None,
            settings,
        })
        .unwrap();
        let mut nest = Layer::new("n", LayerKind::Comp { item: inner }, Time(S), Time(5 * S));
        nest.start_time = Time(S);
        add_layer(&mut d, outer, Id(5), nest);
        let mut out = vec![0.0; 2];
        m.render(
            d.project(),
            outer,
            48_000 + 7,
            &mut out,
            &Ramp { len: 1 << 30 },
        );
        assert_eq!(out[0], 1007.0);
    }

    /// Thirty levels, each playing the next one twice: 2^30 times the sound at the bottom,
    /// and no more work than thirty levels.
    #[test]
    fn a_composition_played_twice_is_mixed_once() {
        let m = Mixer::new(48_000).unwrap();
        let (mut d, foot, bottom) = project();
        let long = |kind| Layer::new("l", kind, Time::ZERO, Time(5 * S));
        let film = long(LayerKind::Footage { item: foot });
        add_layer(&mut d, bottom, Id(3), film);
        let settings = d.project().comp(bottom).unwrap().settings.clone();
        let mut inner = bottom;
        for i in 0..30 {
            let id = Id(100 + 10 * i);
            d.apply(Command::AddComp {
                id,
                name: "Level".into(),
                parent: None,
                settings: settings.clone(),
            })
            .unwrap();
            for k in 1..3 {
                let twice = long(LayerKind::Comp { item: inner });
                add_layer(&mut d, id, Id(id.0 + k), twice);
            }
            inner = id;
        }
        let mut out = vec![0.0; 1000];
        m.render(d.project(), inner, 7, &mut out, &Ramp { len: 1 << 30 });
        assert_eq!(out[0], 1007.0 * (1u32 << 30) as f32);
        assert_eq!(out[999], -1506.0 * (1u32 << 30) as f32);
    }

    /// Levels that each play the next one twice, a little apart: no two sounds are the same.
    #[test]
    fn too_many_different_sounds_are_silent() {
        let m = Mixer::new(48_000).unwrap();
        let (mut d, foot, bottom) = project();
        let long = |kind| Layer::new("l", kind, Time::ZERO, Time(9 * S));
        let film = long(LayerKind::Footage { item: foot });
        add_layer(&mut d, bottom, Id(3), film);
        let settings = d.project().comp(bottom).unwrap().settings.clone();
        let mut levels = vec![bottom];
        for i in 0..30 {
            let id = Id(100 + 10 * i);
            d.apply(Command::AddComp {
                id,
                name: "Level".into(),
                parent: None,
                settings: settings.clone(),
            })
            .unwrap();
            for k in 0..2 {
                let mut l = long(LayerKind::Comp {
                    item: levels[i as usize],
                });
                // A sample apart, then two, four and so on, up to 2.7 seconds.
                l.start_time = Time(-(k as i64) * (S / 48_000) * (1 << i.min(17)));
                add_layer(&mut d, id, Id(id.0 + 1 + k), l);
            }
            levels.push(id);
        }
        struct One;
        impl Pcm for One {
            fn read(&self, _: Id, _: i64, out: &mut [f32]) -> bool {
                out.fill(1.0);
                true
            }
        }
        let mut out = vec![9.0; 512];
        m.render(d.project(), levels[8], 48_000, &mut out, &One);
        assert!(out.iter().all(|v| *v == 256.0), "{}", out[0]);
        m.render(d.project(), levels[30], 48_000, &mut out, &One);
        assert!(out.iter().all(|v| *v == 0.0), "{}", out[0]);
    }

    #[test]
    fn rates_must_divide_flicks() {
        assert!(Mixer::new(44_100).is_ok());
        assert!(Mixer::new(96_000).is_ok());
        assert_eq!(Mixer::new(44_101).unwrap_err(), BadRate(44_101));
    }
}
