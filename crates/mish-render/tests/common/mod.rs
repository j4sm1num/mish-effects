// SPDX-License-Identifier: GPL-3.0-only
//! Shared by the GPU tests: an engine, or a skip when there is no adapter.

#![allow(dead_code)]

use mish_render::Engine;
use std::sync::Arc;

pub fn engine() -> Option<Engine> {
    match Engine::new(
        mish_gpu::AdapterChoice::Auto,
        Arc::new(mish_color::Ocio::new()),
    ) {
        Ok(e) => {
            eprintln!("adapter: {}", e.gpu().describe());
            Some(e)
        }
        Err(e) if std::env::var_os("MISH_REQUIRE_GPU").is_none() => {
            eprintln!("skipping: {e} (set MISH_REQUIRE_GPU=1 to fail instead)");
            None
        }
        Err(e) => panic!("{e}"),
    }
}

/// SplitMix64, so every run and platform sees the same inputs.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^ (z >> 31)
    }
    /// Uniform in [0, 1).
    pub fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
}

use mish_core::layer::{LayerKind, props};
use mish_core::project::{BitDepth, CompSettings, MotionBlur};
use mish_core::property::path;
use mish_core::{
    Command, Doc, FrameRate, Id, Interp, Keyframe, Layer, LayerRef, Project, Time, Value,
};

pub const S: i64 = mish_core::time::FLICKS_PER_SECOND;

/// Builds projects through commands, as the app would.
pub struct B {
    pub doc: Doc,
}

impl B {
    /// A 16 bit project (exact values in tests; the 8 bit default rounds to code values).
    pub fn new() -> B {
        let mut b = B {
            doc: Doc::new(Project::new()),
        };
        b.depth(BitDepth::Sixteen, false, None);
        b
    }
    pub fn depth(&mut self, depth: BitDepth, linear: bool, working: Option<&str>) {
        let mut s = self.doc.project().settings.clone();
        s.bit_depth = depth;
        s.linear_blending = linear;
        s.working_space = working.map(str::to_owned);
        self.ap(Command::SetProjectSettings { settings: s });
    }
    pub fn ap(&mut self, c: Command) {
        self.doc.apply(c).expect("command applies");
    }
    pub fn p(&self) -> &Project {
        self.doc.project()
    }
    pub fn comp(&mut self, w: u32, h: u32, bg: [f64; 3]) -> Id {
        let id = self.doc.project().peek_id();
        self.ap(Command::AddComp {
            id,
            name: format!("c{}", id.0),
            parent: None,
            settings: CompSettings {
                width: w,
                height: h,
                pixel_aspect: [1, 1],
                frame_rate: FrameRate::FPS_30,
                duration: Time(2 * S),
                start_time: Time::ZERO,
                background: bg,
                motion_blur: MotionBlur::default(),
            },
        });
        id
    }
    pub fn motion_blur(&mut self, comp: Id, mb: MotionBlur) {
        let mut s = self.p().comp(comp).expect("comp").settings.clone();
        s.motion_blur = mb;
        self.ap(Command::SetCompSettings { comp, settings: s });
    }
    /// A layer on top of the stack, its anchor at its top left corner.
    pub fn layer(&mut self, comp: Id, kind: LayerKind, pos: [f64; 2]) -> LayerRef {
        let id = self.doc.project().peek_id();
        self.ap(Command::AddLayer {
            comp,
            id,
            index: 0,
            layer: Box::new(Layer::new("l", kind, Time::ZERO, Time(2 * S))),
        });
        let at = LayerRef { comp, layer: id };
        self.set(at, props::POSITION, Value::Vec3([pos[0], pos[1], 0.0]));
        at
    }
    pub fn solid(&mut self, comp: Id, rgba: [f64; 4], w: u32, h: u32, pos: [f64; 2]) -> LayerRef {
        self.layer(
            comp,
            LayerKind::Solid {
                color: rgba,
                width: w,
                height: h,
            },
            pos,
        )
    }
    pub fn set(&mut self, at: LayerRef, prop: &str, v: Value) {
        self.ap(Command::SetValue {
            at,
            path: path(&[props::TRANSFORM, prop]),
            value: v,
        });
    }
    pub fn key(&mut self, at: LayerRef, prop: &str, t: Time, v: Value) {
        let k = Keyframe::linear(t, v, 1).with_interp(Interp::Linear);
        self.ap(Command::SetKey {
            at,
            path: path(&[props::TRANSFORM, prop]),
            key: k,
        });
    }
}

/// Render frame `frame` and read the working pixels.
pub fn render(e: &mut mish_render::Engine, p: &Project, comp: Id, frame: i64) -> (u32, Vec<f32>) {
    render_with(e, p, comp, frame, &mish_render::RenderSettings::default())
}

pub fn render_with(
    e: &mut mish_render::Engine,
    p: &Project,
    comp: Id,
    frame: i64,
    settings: &mish_render::RenderSettings,
) -> (u32, Vec<f32>) {
    let t = p
        .comp(comp)
        .expect("comp")
        .settings
        .frame_rate
        .frame_to_time(frame);
    let f = e
        .render(
            p,
            comp,
            t,
            settings,
            &mish_render::NoMedia,
            &mish_render::CancelToken::new(),
        )
        .expect("render");
    (f.width, e.read_f32(&f).expect("read"))
}

pub fn at(px: &[f32], w: u32, x: u32, y: u32) -> [f32; 4] {
    let i = ((y * w + x) * 4) as usize;
    [px[i], px[i + 1], px[i + 2], px[i + 3]]
}

pub fn close(a: [f32; 4], b: [f32; 4], tol: f32) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() <= tol)
}
