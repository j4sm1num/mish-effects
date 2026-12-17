// SPDX-License-Identifier: GPL-3.0-only
//! `mish-cli`: render and control MISH Effects without a window.
#![forbid(unsafe_code)]

mod fidelity;

use mish_gpu::{AdapterChoice, Gpu};
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "\
usage:
  mish-cli render --project <file.mish> --comp <id|name> --frame <n> --out <file.png> [--software]
  mish-cli resave --project <file.mish> [--out <file.mish>]
  mish-cli gpu-info [--software]
  mish-cli fidelity --scenes <scenes.json> [--renders <dir>] --out <dir> [--software]

resave reads a project of any supported schema and writes it in the current one.
fidelity renders the test scenes and compares them with After Effects renders (EXR) in
--renders, if given; the report is <out>/report.html. See docs/FIDELITY.md.

Exit codes: 0 ok, 1 error, 2 bad arguments.";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(Failure::Usage(msg)) => {
            eprintln!("error: {msg}\n\n{USAGE}");
            ExitCode::from(2)
        }
        Err(Failure::Error(msg)) => {
            eprintln!("error: {msg}");
            ExitCode::from(1)
        }
    }
}

enum Failure {
    Usage(String),
    Error(String),
}

fn err(e: impl std::fmt::Display) -> Failure {
    Failure::Error(e.to_string())
}

#[derive(Default)]
struct Opts {
    project: Option<PathBuf>,
    comp: Option<String>,
    frame: Option<i64>,
    out: Option<PathBuf>,
    scenes: Option<PathBuf>,
    renders: Option<PathBuf>,
    software: bool,
}

fn parse(args: &[String]) -> Result<Opts, Failure> {
    let mut o = Opts::default();
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = || {
            it.next()
                .cloned()
                .ok_or_else(|| Failure::Usage(format!("{a} needs a value")))
        };
        match a.as_str() {
            "--project" => o.project = Some(value()?.into()),
            "--comp" => o.comp = Some(value()?),
            "--frame" => {
                let v = value()?;
                o.frame = Some(
                    v.parse()
                        .map_err(|_| Failure::Usage(format!("--frame: not an integer: {v}")))?,
                );
            }
            "--out" => o.out = Some(value()?.into()),
            "--scenes" => o.scenes = Some(value()?.into()),
            "--renders" => o.renders = Some(value()?.into()),
            "--software" => o.software = true,
            other => return Err(Failure::Usage(format!("unknown argument {other}"))),
        }
    }
    Ok(o)
}

fn gpu(software: bool) -> Result<Gpu, Failure> {
    let choice = if software {
        AdapterChoice::Software
    } else {
        AdapterChoice::Auto
    };
    let gpu = Gpu::new_headless(choice).map_err(err)?;
    // Always say which adapter rendered: switching to software is never silent.
    eprintln!("gpu: {}", gpu.describe());
    Ok(gpu)
}

fn run(args: &[String]) -> Result<(), Failure> {
    let Some((cmd, rest)) = args.split_first() else {
        return Err(Failure::Usage("no command".into()));
    };
    match cmd.as_str() {
        "render" => {
            let o = parse(rest)?;
            let need = |name: &str| Failure::Usage(format!("render needs --{name}"));
            let project_path = o.project.ok_or_else(|| need("project"))?;
            let key = o.comp.ok_or_else(|| need("comp"))?;
            let frame = o.frame.ok_or_else(|| need("frame"))?;
            let out = o.out.ok_or_else(|| need("out"))?;

            let project = mish_project::load(&project_path)
                .map_err(|e| err(format!("{}: {e}", project_path.display())))?;
            let (id, _, comp) = project
                .find_comp(&key)
                .ok_or_else(|| err(format!("no composition {key:?} in the project")))?;
            let frames = comp.settings.duration_frames();
            if frame < 0 || frame >= frames {
                return Err(err(format!("frame {frame} is outside 0..{frames}")));
            }
            let gpu = gpu(o.software)?;
            let choice = if o.software {
                AdapterChoice::Software
            } else {
                AdapterChoice::Auto
            };
            let mut engine = mish_render::Engine::with_gpu(
                gpu,
                Box::new(move || Gpu::new_headless(choice)),
                std::sync::Arc::new(mish_color::Ocio::new()),
            );
            let (w, h, px) = engine
                .render_rgba8(
                    &project,
                    id,
                    frame,
                    &mish_render::RenderSettings::default(),
                    &mish_render::NoMedia,
                )
                .map_err(err)?;
            image::save_buffer(&out, &px, w, h, image::ColorType::Rgba8)
                .map_err(|e| err(format!("{}: {e}", out.display())))?;
            eprintln!("wrote {} ({w}x{h}, frame {frame})", out.display());
            Ok(())
        }
        "fidelity" => {
            let o = parse(rest)?;
            let scenes = o
                .scenes
                .ok_or_else(|| Failure::Usage("fidelity needs --scenes".into()))?;
            let out = o
                .out
                .ok_or_else(|| Failure::Usage("fidelity needs --out".into()))?;
            let choice = if o.software {
                AdapterChoice::Software
            } else {
                AdapterChoice::Auto
            };
            let mut engine = mish_render::Engine::with_gpu(
                gpu(o.software)?,
                Box::new(move || Gpu::new_headless(choice)),
                std::sync::Arc::new(mish_color::Ocio::new()),
            );
            fidelity::run(&mut engine, &scenes, o.renders.as_deref(), &out).map_err(err)
        }
        "resave" => {
            let o = parse(rest)?;
            let src = o
                .project
                .ok_or_else(|| Failure::Usage("resave needs --project".into()))?;
            let dst = o.out.unwrap_or_else(|| src.clone());
            let project =
                mish_project::load(&src).map_err(|e| err(format!("{}: {e}", src.display())))?;
            mish_project::save(&project, &dst)
                .map_err(|e| err(format!("{}: {e}", dst.display())))?;
            eprintln!(
                "wrote {} (schema {})",
                dst.display(),
                mish_project::SCHEMA_VERSION
            );
            Ok(())
        }
        "gpu-info" => {
            let o = parse(rest)?;
            let g = gpu(o.software)?;
            println!("{:#?}", g.info);
            Ok(())
        }
        "-h" | "--help" | "help" => {
            println!("{USAGE}");
            Ok(())
        }
        other => Err(Failure::Usage(format!("unknown command {other}"))),
    }
}
