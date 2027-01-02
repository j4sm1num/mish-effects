// SPDX-License-Identifier: GPL-3.0-only
//! Drawings as the program draws them once they are layers, and how far that is from what
//! another program draws.

use mish_core::project::{CompSettings, Footage, MotionBlur};
use mish_core::time::FLICKS_PER_SECOND;
use mish_core::{FrameRate, Id, ItemKind, Project, Time};
use mish_interop::svg::{Drawing, Names};
use mish_render::{Image, Media};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

pub fn engine() -> Option<mish_render::Engine> {
    let color = Arc::new(mish_color::Ocio::new());
    match mish_render::Engine::new(mish_gpu::AdapterChoice::Auto, color) {
        Ok(e) => Some(e),
        Err(e) => {
            assert!(
                std::env::var("MISH_REQUIRE_GPU").as_deref() != Ok("1"),
                "no GPU: {e}"
            );
            eprintln!("skipping: no GPU here ({e})");
            None
        }
    }
}

/// A picture of 8 bits for each of red, green, blue and alpha.
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl Picture {
    pub fn save(&self, name: &str) {
        let to = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
        image::save_buffer(
            &to,
            &self.rgba,
            self.width,
            self.height,
            image::ColorType::Rgba8,
        )
        .expect("writes");
    }
}

/// The pictures of a drawing, by their footage.
pub struct Inside(BTreeMap<Id, Arc<Image>>);

impl Media for Inside {
    fn frame(&self, item: Id, _seconds: f64) -> Option<Arc<Image>> {
        self.0.get(&item).cloned()
    }
}

pub fn decoded(data: &[u8]) -> Arc<Image> {
    let p = image::load_from_memory(data)
        .expect("a picture")
        .to_rgba32f();
    Arc::new(Image::new(p.width(), p.height(), p.into_raw()))
}

/// The file as layers in a composition on white, drawn by the program.
#[allow(dead_code)]
pub fn ours(engine: &mut mish_render::Engine, data: &[u8]) -> (Picture, Drawing) {
    let film = Film::new(engine, data);
    (film.frame(engine, 0), film.drawing)
}

/// A file in a project of its own.
pub struct Film {
    pub project: Project,
    pub comp: Id,
    pub drawing: Drawing,
    media: Inside,
}

impl Film {
    pub fn new(engine: &mut mish_render::Engine, data: &[u8]) -> Film {
        let mut p = Project::new();
        let comp = p.peek_id();
        let drawing = mish_interop::read(data, &Names::default()).expect("reads");
        let like = CompSettings {
            width: 1,
            height: 1,
            pixel_aspect: [1, 1],
            frame_rate: FrameRate::FPS_30,
            duration: Time(FLICKS_PER_SECOND),
            start_time: Time::ZERO,
            background: [1.0; 3],
            motion_blur: MotionBlur::default(),
        };
        let footage: Vec<_> = (0..drawing.pictures.len())
            .map(|i| Some(Footage::file(i.to_string())))
            .collect();
        for c in drawing.commands(comp, "drawing", None, &like, &footage) {
            c.apply(&mut p).expect("the project takes it");
        }
        let pictures = p.items.iter().filter_map(|(id, item)| {
            let ItemKind::Footage(f) = &item.kind else {
                return None;
            };
            let n: usize = f.path.parse().ok()?;
            Some((*id, decoded(&drawing.pictures[n].data)))
        });
        let media = Inside(pictures.collect());
        // It knows footage by its ids, and every drawing has the same ones.
        engine.clear_cache();
        Film {
            project: p,
            comp,
            drawing,
            media,
        }
    }

    pub fn frame(&self, engine: &mut mish_render::Engine, frame: i64) -> Picture {
        let settings = mish_render::RenderSettings::default();
        let (width, height, rgba) = engine
            .render_rgba8(&self.project, self.comp, frame, &settings, &self.media)
            .expect("renders");
        Picture {
            width,
            height,
            rgba,
        }
    }
}

/// The mean difference of a channel in the piece of 8 by 8 pixels where it is largest: a small
/// figure that is wrong is lost in the mean of a whole picture.
pub fn worst(a: &Picture, b: &Picture) -> f64 {
    const SIDE: usize = 8;
    let (w, h) = (a.width as usize, a.height as usize);
    let mut sums = vec![0u32; w.div_ceil(SIDE) * h.div_ceil(SIDE)];
    let both = a.rgba.chunks_exact(4).zip(b.rgba.chunks_exact(4));
    for (i, (p, q)) in both.enumerate() {
        let d: u32 = (0..3).map(|c| u32::from(p[c].abs_diff(q[c]))).sum();
        sums[i / w / SIDE * w.div_ceil(SIDE) + i % w / SIDE] += d;
    }
    let most = sums.into_iter().max().unwrap_or(0);
    f64::from(most) / (SIDE * SIDE * 3) as f64
}

/// How far two pictures are apart: the mean difference of a channel, of 255, and the part of
/// the pixels where a channel differs by more than `much`.
pub fn apart(a: &Picture, b: &Picture, much: u8) -> (f64, f64) {
    assert_eq!((a.width, a.height), (b.width, b.height), "the same size");
    let (mut sum, mut far) = (0u64, 0u64);
    for (p, q) in a.rgba.chunks_exact(4).zip(b.rgba.chunks_exact(4)) {
        let d = [0, 1, 2].map(|i| p[i].abs_diff(q[i]));
        sum += d.iter().map(|d| u64::from(*d)).sum::<u64>();
        far += u64::from(d.iter().any(|d| *d > much));
    }
    let pixels = f64::from(a.width) * f64::from(a.height);
    (sum as f64 / (pixels * 3.0), far as f64 / pixels)
}

/// A picture as another program drew it.
// PSD files have the other picture in them.
#[allow(dead_code)]
pub fn there(file: &Path) -> Picture {
    let p = image::open(file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    let p = p.to_rgba8();
    Picture {
        width: p.width(),
        height: p.height(),
        rgba: p.into_raw(),
    }
}
