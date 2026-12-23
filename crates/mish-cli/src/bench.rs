// SPDX-License-Identifier: GPL-3.0-only
//! `mish-cli bench`: how long the frames of the benchmark scenes take on this machine.
//! `cargo xtask bench` runs it and keeps the results (benches/README.md).

use mish_core::layer::props;
use mish_core::property::{Property, path};
use mish_core::{Command, Doc, Id, LayerRef, Time, Value};
use mish_render::{CancelToken, Engine, FootageMedia, Output, Profile, RenderSettings};
use serde::Serialize;
use std::path::Path;
use std::time::{Duration, Instant};

/// Frames drawn for the first time, one after the other.
const FRAMES: i64 = 60;
/// Edits of a layer in one frame.
const EDITS: usize = 30;

#[derive(Serialize)]
pub struct Report {
    pub adapter: String,
    pub backend: String,
    pub driver: String,
    pub scenes: Vec<Scene>,
}

/// Times are in milliseconds, until the graphics card is done.
#[derive(Serialize)]
pub struct Scene {
    pub name: String,
    pub size: [u32; 2],
    pub layers: usize,
    /// Frames that follow each other and are drawn for the first time, with decoding.
    pub frame: Spread,
    /// A new value for the top layer, and for the bottom one, under which nothing is kept.
    pub edit_top: Spread,
    pub edit_bottom: Spread,
    /// The layer that takes longest.
    pub slowest: String,
    pub slowest_ms: f64,
}

#[derive(Serialize)]
pub struct Spread {
    pub median: f64,
    pub worst: f64,
}

fn spread(mut v: Vec<f64>) -> Spread {
    v.sort_by(f64::total_cmp);
    let round = |v: f64| (v * 100.0).round() / 100.0;
    Spread {
        median: round(v.get(v.len() / 2).copied().unwrap_or_default()),
        worst: round(v.last().copied().unwrap_or_default()),
    }
}

fn ms(d: Duration) -> f64 {
    d.as_secs_f64() * 1000.0
}

struct Bench<'a> {
    engine: &'a mut Engine,
    media: &'a FootageMedia,
}

impl Bench<'_> {
    /// Plan and draw a frame as the viewer shows it, and wait for it.
    fn frame(&mut self, p: &mish_core::Project, comp: Id, t: Time) -> Result<f64, String> {
        let start = Instant::now();
        let e = |e: &dyn std::fmt::Display| e.to_string();
        let settings = RenderSettings::default();
        let plan = mish_render::plan(p, comp, t, &settings).map_err(|x| e(&x))?;
        let engine = &mut *self.engine;
        let frame = engine
            .render_plan(&plan, self.media, &CancelToken::new())
            .map_err(|x| e(&x))?;
        if !frame.complete {
            return Err("its footage cannot be read".into());
        }
        let out = Output::for_project(p, engine.color(), wgpu::TextureFormat::Rgba8Unorm)
            .map_err(|x| e(&x))?;
        engine.output(&frame, &out).map_err(|x| e(&x))?;
        let wait = wgpu::PollType::wait_indefinitely();
        engine.gpu().device.poll(wait).map_err(|x| e(&x))?;
        Ok(ms(start.elapsed()))
    }
}

pub fn scene(engine: &mut Engine, media: &FootageMedia, file: &Path) -> Result<Scene, String> {
    let p = mish_project::load(file).map_err(|e| e.to_string())?;
    let (id, _, comp) = p.find_comp("Main").ok_or("no composition Main")?;
    let rate = comp.settings.frame_rate;
    let last = comp.settings.duration_frames() - 1;
    media.sync(&p);
    let mut b = Bench { engine, media };

    // Pipelines are built and the film is opened.
    for f in 0..3 {
        b.frame(&p, id, rate.frame_to_time(f))?;
    }
    let mut frames = Vec::new();
    for f in 3..(3 + FRAMES).min(last) {
        frames.push(b.frame(&p, id, rate.frame_to_time(f))?);
    }

    let t = rate.frame_to_time(last / 2);
    let plan = mish_render::plan(&p, id, t, &RenderSettings::default());
    let plan = plan.map_err(|e| e.to_string())?;
    let ends = [plan.ops.last(), plan.ops.first()];
    let mut edits = Vec::new();
    for op in ends.into_iter().flatten() {
        let mut doc = Doc::new(p.clone());
        b.engine.clear_cache();
        b.frame(doc.project(), id, t)?;
        let mut all = Vec::new();
        for i in 0..EDITS {
            let start = Instant::now();
            doc.apply(Command::SetProperty {
                at: LayerRef {
                    comp: id,
                    layer: op.row,
                },
                path: path(&[props::TRANSFORM, props::OPACITY]),
                prop: Property::new(Value::Scalar(40.0 + i as f64)),
            })
            .map_err(|e| e.to_string())?;
            let applied = ms(start.elapsed());
            all.push(applied + b.frame(doc.project(), id, t)?);
        }
        edits.push(spread(all));
    }
    let (Some(edit_bottom), Some(edit_top)) = (edits.pop(), edits.pop()) else {
        return Err("nothing to draw".into());
    };

    let mut all = Vec::new();
    // Frames that were not looked at yet: the film in them has to be decoded.
    for f in 1..=5 {
        let t = rate.frame_to_time((3 + FRAMES + f).min(last));
        let plan = mish_render::plan(&p, id, t, &RenderSettings::default());
        let plan = plan.map_err(|e| e.to_string())?;
        let one = b.engine.profile(&plan, media, &CancelToken::new());
        all.push(one.map_err(|e| e.to_string())?);
    }
    let most = Profile::median(&all);
    let most = most.layers.iter().max_by_key(|l| l.total());
    let name = most.and_then(|l| comp.layers.get(&l.layer));
    b.engine.clear_cache();
    b.engine.drop_spares();
    Ok(Scene {
        name: file
            .file_stem()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        size: [comp.settings.width, comp.settings.height],
        layers: comp.layers.len(),
        frame: spread(frames),
        edit_top,
        edit_bottom,
        slowest: name.map(|l| l.name.clone()).unwrap_or_default(),
        slowest_ms: spread(vec![most.map_or(0.0, |l| ms(l.total()))]).median,
    })
}

/// Every scene of a folder, in the order of their names.
pub fn run(engine: &mut Engine, media: &FootageMedia, folder: &Path) -> Result<Report, String> {
    let dir = std::fs::read_dir(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let mut files: Vec<_> = dir.flatten().map(|f| f.path()).collect();
    files.retain(|f| f.extension().is_some_and(|e| e == "mish"));
    files.sort();
    if files.is_empty() {
        return Err(format!("{}: no scenes", folder.display()));
    }
    let mut scenes = Vec::new();
    for f in files {
        let s = scene(engine, media, &f).map_err(|e| format!("{}: {e}", f.display()))?;
        eprintln!(
            "{}: frame {} ms, edit {} / {} ms",
            s.name, s.frame.median, s.edit_top.median, s.edit_bottom.median
        );
        scenes.push(s);
    }
    let i = &engine.gpu().info;
    Ok(Report {
        adapter: i.name.clone(),
        backend: format!("{:?}", i.backend),
        driver: format!("{} {}", i.driver, i.driver_info).trim().to_owned(),
        scenes,
    })
}
