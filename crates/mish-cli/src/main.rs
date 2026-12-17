// SPDX-License-Identifier: GPL-3.0-only
//! `mish-cli`: render and control MISH Effects without a window.
#![forbid(unsafe_code)]

use mish_gpu::{AdapterChoice, Gpu};
use mish_project::Project;
use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "\
usage:
  mish-cli render --project <file.mish> --comp <id|name> --frame <n> --out <file.png> [--software]
  mish-cli gpu-info [--software]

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

            let project = Project::load(&project_path)
                .map_err(|e| err(format!("{}: {e}", project_path.display())))?;
            let comp = project
                .comp(&key)
                .ok_or_else(|| err(format!("no composition {key:?} in the project")))?;
            if frame < 0 || frame as u64 >= comp.duration_frames {
                return Err(err(format!(
                    "frame {frame} is outside 0..{}",
                    comp.duration_frames
                )));
            }
            let gpu = gpu(o.software)?;
            let renderer = mish_render::Renderer::new(&gpu);
            let px = mish_render::render_frame_rgba8(&gpu, &renderer, comp, frame).map_err(err)?;
            image::save_buffer(&out, &px, comp.width, comp.height, image::ColorType::Rgba8)
                .map_err(|e| err(format!("{}: {e}", out.display())))?;
            eprintln!(
                "wrote {} ({}x{}, frame {frame})",
                out.display(),
                comp.width,
                comp.height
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
