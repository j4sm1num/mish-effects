// SPDX-License-Identifier: GPL-3.0-only
//! Fidelity report: builds the scenes of `tools/ae-reference/scenes.json` in MISH, renders
//! them, and compares with the After Effects renders of the same scenes when they exist.
//!
//! The scenes are ours (written by `tools/ae-reference/make_scenes.py`); the AE renders are
//! made by a person with a licensed After Effects running `tools/ae-reference/render.jsx`.

use mish_core::layer::{BlendMode, LayerKind, MatteMode, Switch, TrackMatte, props};
use mish_core::project::{BitDepth, CompSettings, MotionBlur};
use mish_core::property::path;
use mish_core::{
    Command, Doc, FrameRate, Id, Interp, Keyframe, Layer, LayerRef, Project, Time, Value,
};
use mish_render::{CancelToken, Engine, NoMedia, Output, RenderSettings};
use serde::Deserialize;
use std::collections::HashMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

#[derive(Deserialize)]
struct File {
    version: u32,
    scenes: Vec<Scene>,
}

#[derive(Deserialize)]
struct Scene {
    name: String,
    width: u32,
    height: u32,
    fps: u32,
    frame: i64,
    bpc: u32,
    linear: bool,
    layers: Vec<LayerSpec>,
    #[serde(default)]
    comps: Vec<CompSpec>,
    #[serde(default)]
    motion_blur: Option<BlurSpec>,
    compare: bool,
    #[serde(default)]
    note: String,
}

#[derive(Deserialize)]
struct CompSpec {
    name: String,
    width: u32,
    height: u32,
    layers: Vec<LayerSpec>,
}

#[derive(Deserialize)]
struct BlurSpec {
    angle: f64,
    phase: f64,
    samples: u32,
}

#[derive(Deserialize)]
struct SolidSpec {
    color: [f64; 3],
    size: [u32; 2],
}

#[derive(Deserialize)]
struct MatteSpec {
    layer: String,
    mode: MatteMode,
}

#[derive(Deserialize)]
struct LayerSpec {
    name: String,
    solid: Option<SolidSpec>,
    comp: Option<String>,
    anchor: Option<[f64; 2]>,
    position: Option<[f64; 2]>,
    scale: Option<[f64; 2]>,
    rotation: Option<f64>,
    opacity: Option<f64>,
    mode: Option<BlendMode>,
    matte: Option<MatteSpec>,
    #[serde(default = "yes")]
    enabled: bool,
    #[serde(default)]
    preserve: bool,
    #[serde(default)]
    adjustment: bool,
    #[serde(default)]
    collapse: bool,
    #[serde(default)]
    motion_blur: bool,
    #[serde(default)]
    keys: HashMap<String, Vec<(i64, serde_json::Value)>>,
}

fn yes() -> bool {
    true
}

fn value_of(v: &serde_json::Value) -> Result<Value, String> {
    match v {
        serde_json::Value::Number(n) => Ok(Value::Scalar(n.as_f64().ok_or("bad number")?)),
        serde_json::Value::Array(a) if a.len() == 2 => {
            let x = a[0].as_f64().ok_or("bad number")?;
            let y = a[1].as_f64().ok_or("bad number")?;
            Ok(Value::Vec3([x, y, 0.0]))
        }
        other => Err(format!("unsupported key value {other}")),
    }
}

struct Builder {
    doc: Doc,
}

impl Builder {
    fn ap(&mut self, c: Command) -> Result<(), String> {
        self.doc.apply(c).map(|_| ()).map_err(|e| e.to_string())
    }

    fn comp(&mut self, name: &str, w: u32, h: u32, scene: &Scene) -> Result<Id, String> {
        let rate = FrameRate::new(scene.fps, 1).map_err(|e| e.to_string())?;
        let id = self.doc.project().peek_id();
        let blur = scene
            .motion_blur
            .as_ref()
            .map_or(MotionBlur::default(), |b| MotionBlur {
                enabled: true,
                shutter_angle: b.angle,
                shutter_phase: b.phase,
                samples: b.samples,
            });
        self.ap(Command::AddComp {
            id,
            name: name.to_owned(),
            parent: None,
            settings: CompSettings {
                width: w,
                height: h,
                pixel_aspect: [1, 1],
                frame_rate: rate,
                duration: rate.frame_to_time(scene.frame.max(0) + 2),
                start_time: Time::ZERO,
                background: [0.0; 3],
                motion_blur: blur,
            },
        })?;
        Ok(id)
    }

    fn layers(
        &mut self,
        comp: Id,
        specs: &[LayerSpec],
        comps: &HashMap<String, Id>,
        scene: &Scene,
    ) -> Result<(), String> {
        let rate = FrameRate::new(scene.fps, 1).map_err(|e| e.to_string())?;
        let end = rate.frame_to_time(scene.frame.max(0) + 2);
        let mut ids: HashMap<&str, Id> = HashMap::new();
        for s in specs {
            let kind = match (&s.solid, &s.comp) {
                (Some(sol), _) => LayerKind::Solid {
                    color: [sol.color[0], sol.color[1], sol.color[2], 1.0],
                    width: sol.size[0],
                    height: sol.size[1],
                },
                (None, Some(c)) => LayerKind::Comp {
                    item: *comps.get(c).ok_or_else(|| format!("no comp {c}"))?,
                },
                _ => return Err(format!("layer {} has no source", s.name)),
            };
            let id = self.doc.project().peek_id();
            self.ap(Command::AddLayer {
                comp,
                id,
                index: 0,
                layer: Box::new(Layer::new(&s.name, kind, Time::ZERO, end)),
            })?;
            ids.insert(&s.name, id);
            let at = LayerRef { comp, layer: id };
            let set = |b: &mut Builder, p: &str, v: Value| {
                b.ap(Command::SetValue {
                    at,
                    path: path(&[props::TRANSFORM, p]),
                    value: v,
                })
            };
            if let Some([x, y]) = s.anchor {
                set(self, props::ANCHOR, Value::Vec3([x, y, 0.0]))?;
            }
            if let Some([x, y]) = s.position {
                set(self, props::POSITION, Value::Vec3([x, y, 0.0]))?;
            }
            if let Some([x, y]) = s.scale {
                set(self, props::SCALE, Value::Vec3([x, y, 100.0]))?;
            }
            if let Some(r) = s.rotation {
                set(self, props::ROTATION_Z, Value::Scalar(r))?;
            }
            if let Some(o) = s.opacity {
                set(self, props::OPACITY, Value::Scalar(o))?;
            }
            for (name, keys) in &s.keys {
                let prop = match name.as_str() {
                    "position" => props::POSITION,
                    "rotation" => props::ROTATION_Z,
                    "opacity" => props::OPACITY,
                    other => return Err(format!("cannot key {other}")),
                };
                for (frame, v) in keys {
                    let key = Keyframe::linear(rate.frame_to_time(*frame), value_of(v)?, 1)
                        .with_interp(Interp::Linear);
                    self.ap(Command::SetKey {
                        at,
                        path: path(&[props::TRANSFORM, prop]),
                        key,
                    })?;
                }
            }
            if let Some(m) = s.mode {
                self.ap(Command::SetBlendMode { at, mode: m })?;
            }
            for (on, switch) in [
                (!s.enabled, Switch::Visible),
                (s.adjustment, Switch::Adjustment),
                (s.collapse, Switch::Collapse),
                (s.motion_blur, Switch::MotionBlur),
            ] {
                if on {
                    let value = switch != Switch::Visible;
                    self.ap(Command::SetSwitch {
                        at,
                        switch,
                        on: value,
                    })?;
                }
            }
            if s.preserve {
                self.ap(Command::SetPreserveTransparency { at, on: true })?;
            }
        }
        for s in specs {
            if let Some(m) = &s.matte {
                let at = LayerRef {
                    comp,
                    layer: ids[s.name.as_str()],
                };
                let layer = *ids
                    .get(m.layer.as_str())
                    .ok_or_else(|| format!("no matte layer {}", m.layer))?;
                self.ap(Command::SetTrackMatte {
                    at,
                    matte: Some(TrackMatte {
                        layer,
                        mode: m.mode,
                    }),
                })?;
            }
        }
        Ok(())
    }
}

fn build(scene: &Scene) -> Result<(Project, Id), String> {
    let mut b = Builder {
        doc: Doc::new(Project::new()),
    };
    let mut settings = b.doc.project().settings.clone();
    settings.bit_depth = match scene.bpc {
        8 => BitDepth::Eight,
        16 => BitDepth::Sixteen,
        32 => BitDepth::ThirtyTwo,
        other => return Err(format!("bpc {other}")),
    };
    settings.linear_blending = scene.linear;
    b.ap(Command::SetProjectSettings { settings })?;
    let mut comps = HashMap::new();
    for c in &scene.comps {
        let id = b.comp(
            &format!("{} / {}", scene.name, c.name),
            c.width,
            c.height,
            scene,
        )?;
        b.layers(id, &c.layers, &comps, scene)?;
        comps.insert(c.name.clone(), id);
    }
    let main = b.comp(&scene.name, scene.width, scene.height, scene)?;
    b.layers(main, &scene.layers, &comps, scene)?;
    Ok((b.doc.project().clone(), main))
}

/// Premultiplied RGBA f32 as the working space holds it, gamma-encoded if the scene blends
/// in linear light (After Effects keeps its buffers encoded and linearizes per blend).
fn render(engine: &mut Engine, scene: &Scene) -> Result<Vec<f32>, String> {
    let (project, comp) = build(scene)?;
    let rate = FrameRate::new(scene.fps, 1).map_err(|e| e.to_string())?;
    let frame = engine
        .render(
            &project,
            comp,
            rate.frame_to_time(scene.frame),
            &RenderSettings::default(),
            &NoMedia,
            &CancelToken::new(),
        )
        .map_err(|e| e.to_string())?;
    let out = Output {
        format: wgpu::TextureFormat::Rgba32Float,
        conversion: None,
        encode_srgb: scene.linear,
        straight_alpha: false,
        look: Default::default(),
    };
    let t = engine.output(&frame, &out).map_err(|e| e.to_string())?;
    engine
        .gpu()
        .read_texture_rgba_f32(&t)
        .map_err(|e| e.to_string())
}

fn find_render(dir: &Path, name: &str) -> Option<PathBuf> {
    let prefix = format!("{name}_");
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| {
            let f = p.file_name().and_then(|f| f.to_str()).unwrap_or("");
            (f.starts_with(&prefix) || f == format!("{name}.exr")) && f.ends_with(".exr")
        })
        .collect();
    found.sort();
    found.into_iter().next()
}

fn save_png(path: &Path, w: u32, h: u32, premult: &[f32]) -> Result<(), String> {
    let mut px = Vec::with_capacity(premult.len());
    for c in premult.chunks_exact(4) {
        let a = c[3];
        let un = |v: f32| if a > 0.0 { v / a } else { 0.0 };
        for v in [un(c[0]), un(c[1]), un(c[2]), a] {
            px.push((v.clamp(0.0, 1.0) * 255.0).round() as u8);
        }
    }
    image::save_buffer(path, &px, w, h, image::ColorType::Rgba8)
        .map_err(|e| format!("{}: {e}", path.display()))
}

struct Row {
    name: String,
    note: String,
    result: String,
    max: Option<f32>,
}

pub fn run(
    engine: &mut Engine,
    scenes: &Path,
    renders: Option<&Path>,
    out: &Path,
) -> Result<(), String> {
    let text = std::fs::read_to_string(scenes).map_err(|e| format!("{}: {e}", scenes.display()))?;
    let file: File =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", scenes.display()))?;
    if file.version != 1 {
        return Err(format!("scenes version {} is not supported", file.version));
    }
    let img = out.join("img");
    std::fs::create_dir_all(&img).map_err(|e| format!("{}: {e}", img.display()))?;
    let mut rows = Vec::new();
    for scene in &file.scenes {
        let mish = render(engine, scene).map_err(|e| format!("{}: {e}", scene.name))?;
        let (w, h) = (scene.width, scene.height);
        save_png(&img.join(format!("{}-mish.png", scene.name)), w, h, &mish)?;
        let ae = renders.and_then(|d| find_render(d, &scene.name));
        let mut row = Row {
            name: scene.name.clone(),
            note: scene.note.clone(),
            result: "no After Effects render yet".into(),
            max: None,
        };
        if let Some(path) = ae {
            let reference = image::open(&path)
                .map_err(|e| format!("{}: {e}", path.display()))?
                .into_rgba32f();
            if (reference.width(), reference.height()) != (w, h) {
                row.result = format!("size {}x{} differs", reference.width(), reference.height());
            } else {
                let r = reference.as_raw();
                save_png(&img.join(format!("{}-ae.png", scene.name)), w, h, r)?;
                let mut max = 0.0f32;
                let mut sum = 0.0f64;
                let mut over = 0usize;
                let mut diff = Vec::with_capacity((w * h * 4) as usize);
                for (p, q) in mish.chunks_exact(4).zip(r.chunks_exact(4)) {
                    let d = (0..4).map(|k| (p[k] - q[k]).abs()).fold(0.0f32, f32::max);
                    max = max.max(d);
                    sum += f64::from(d);
                    over += usize::from(d > 1.0 / 255.0);
                    let v = (d * 16.0).min(1.0);
                    diff.extend_from_slice(&[v, v, v, 1.0]);
                }
                save_png(&img.join(format!("{}-diff.png", scene.name)), w, h, &diff)?;
                let mean = sum / f64::from(w * h);
                row.result = format!(
                    "max {max:.5}, mean {mean:.6}, {over} pixels over one 8-bit step{}",
                    if scene.compare { "" } else { " (not compared)" }
                );
                row.max = scene.compare.then_some(max);
            }
        }
        eprintln!("{:<32} {}", scene.name, row.result);
        rows.push(row);
    }
    write_report(out, &rows, engine)?;
    let compared: Vec<f32> = rows.iter().filter_map(|r| r.max).collect();
    if compared.is_empty() {
        eprintln!(
            "no After Effects renders compared; MISH renders are in {}",
            img.display()
        );
    } else {
        let worst = compared.iter().copied().fold(0.0f32, f32::max);
        eprintln!(
            "compared {} scenes, worst max error {worst:.5}",
            compared.len()
        );
    }
    eprintln!("report: {}", out.join("report.html").display());
    Ok(())
}

fn write_report(out: &Path, rows: &[Row], engine: &Engine) -> Result<(), String> {
    let mut h = String::new();
    let _ = write!(
        h,
        "<!DOCTYPE html>\n<html lang=\"en\"><head><meta charset=\"utf-8\"><title>MISH Effects fidelity</title>\
         <style>body{{font:14px system-ui,sans-serif;background:#1e1e1e;color:#ddd;margin:24px}}\
         table{{border-collapse:collapse}}td,th{{border-bottom:1px solid #333;padding:6px 10px;text-align:left;vertical-align:top}}\
         img{{image-rendering:pixelated;width:256px;background:#000}}.note{{color:#999}}</style></head><body>\
         <h1>Fidelity against After Effects</h1><p>GPU: {}</p>\
         <table><tr><th>Scene</th><th>Result</th><th>MISH</th><th>After Effects</th><th>Difference ×16</th></tr>\n",
        engine.gpu().describe()
    );
    for r in rows {
        let ae = if r.result.starts_with("max") {
            format!(
                "<td><img src=\"img/{0}-ae.png\"></td><td><img src=\"img/{0}-diff.png\"></td>",
                r.name
            )
        } else {
            "<td></td><td></td>".into()
        };
        let _ = writeln!(
            h,
            "<tr><td>{0}<div class=\"note\">{1}</div></td><td>{2}</td><td><img src=\"img/{0}-mish.png\"></td>{3}</tr>",
            r.name, r.note, r.result, ae
        );
    }
    h.push_str("</table></body></html>\n");
    let path = out.join("report.html");
    std::fs::write(&path, h).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    fn engine() -> Option<Engine> {
        match Engine::new(
            mish_gpu::AdapterChoice::Auto,
            Arc::new(mish_color::Ocio::new()),
        ) {
            Ok(e) => Some(e),
            Err(e) if std::env::var_os("MISH_REQUIRE_GPU").is_none() => {
                eprintln!("skipping: {e}");
                None
            }
            Err(e) => panic!("{e}"),
        }
    }

    /// Every scene builds, and a reference equal to the MISH render compares as zero.
    #[test]
    fn scenes_build_and_an_identical_render_compares_as_zero() {
        let scenes =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/ae-reference/scenes.json");
        let file: File = serde_json::from_str(&std::fs::read_to_string(&scenes).unwrap()).unwrap();
        assert_eq!(file.scenes.len(), 57);
        for s in &file.scenes {
            build(s).unwrap_or_else(|e| panic!("{}: {e}", s.name));
        }
        let Some(mut e) = engine() else { return };
        let dir = std::env::temp_dir().join(format!("mish-fidelity-{}", std::process::id()));
        let renders = dir.join("renders");
        std::fs::create_dir_all(&renders).unwrap();
        let one = &file.scenes[4];
        let px = render(&mut e, one).unwrap();
        image::ImageBuffer::<image::Rgba<f32>, _>::from_raw(one.width, one.height, px)
            .unwrap()
            .save(renders.join(format!("{}_00000.exr", one.name)))
            .unwrap();
        let only = dir.join("one.json");
        let line = text_of_scene(&scenes, &one.name);
        std::fs::write(&only, format!("{{\"version\":1,\"scenes\":[{line}]}}")).unwrap();
        let out = dir.join("out");
        run(&mut e, &only, Some(&renders), &out).unwrap();
        let report = std::fs::read_to_string(out.join("report.html")).unwrap();
        assert!(
            report.contains("max 0.00000, mean 0.000000, 0 pixels"),
            "{report}"
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    fn text_of_scene(path: &Path, name: &str) -> String {
        let text = std::fs::read_to_string(path).unwrap();
        let needle = format!("{{\"name\":\"{name}\"");
        let line = text.lines().find(|l| l.starts_with(&needle)).unwrap();
        line.trim_end_matches(',').to_owned()
    }
}
