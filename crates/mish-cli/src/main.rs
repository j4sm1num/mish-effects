// SPDX-License-Identifier: GPL-3.0-only
//! `mish-cli`: render and control MISH Effects without a window.
#![forbid(unsafe_code)]

mod bench;
mod fidelity;
mod media;

use mish_gpu::{AdapterChoice, Gpu};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

const USAGE: &str = "\
usage:
  mish-cli render --project <file.mish> --comp <id|name> --frame <n> --out <file.png> [--software]
  mish-cli resave --project <file.mish> [--out <file.mish>]
  mish-cli probe --file <media> [--sequence <first>..<last>]
  mish-cli relink --project <file.mish> --file <folder to search> [--out <file.mish>]
  mish-cli import --project <file.mish> --file <media> [--sequence a..b] [--comp <id|name>] [--out <file.mish>]
  mish-cli export --project <file.mish> --comp <id|name> --out <file> --codec <codec>
                  [--from <frame>] [--to <frame>] [--audio aac|opus|pcm16|pcm24|none] [--no-hardware]
                  [--transparent | --background] [--allow-missing]
  mish-cli gpu-info [--software]
  mish-cli fidelity --scenes <scenes.json> [--renders <dir>] --out <dir> [--software]
  mish-cli bench --scenes <folder> --out <report.json> [--software]

resave reads a project of any supported schema and writes it in the current one.
import takes an SVG, PDF, AI, PSD, PSB or Lottie file as a composition of its size with layers in it, as
long and as fast as the composition --comp if that is given; of a PDF it takes the first page. Its
pictures are written into a folder beside it, and what the file has and layers cannot hold is
listed.
export codecs: h264, hevc, hevc10, av1 (hardware encoder when available), vp9 (alpha);
prores422proxy, prores422lt, prores422, prores422hq, prores4444, prores4444xq (alpha);
dnxhrlb, dnxhrsq, dnxhrhq, dnxhrhqx, dnxhr444; gif, apng, webp (alpha); png, png16, exr,
exrlayers (one file per frame: name_####.png; the last with every layer by itself); wav;
lottie (an animation for the web and phones; what the format cannot hold is listed).
AV1 goes into .mp4 or .webm, VP9 into .webm, ProRes and DNxHR into .mov. The
frame range defaults to the work area; --to is exclusive. Export stops if footage the
composition uses cannot be read, unless --allow-missing. An export that was cut off goes on when
the same command is given again; until then its work is in <file>.rendering. The background of
the composition is left out of vp9 and prores4444, and with --transparent of every format with
alpha.
fidelity renders the test scenes and compares them with After Effects renders (EXR) in
--renders, if given; the report is <out>/report.html. See docs/FIDELITY.md.
bench times the frames of every project in a folder. See benches/README.md.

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
    file: Option<PathBuf>,
    sequence: Option<[u32; 2]>,
    codec: Option<String>,
    transparent: Option<bool>,
    from: Option<i64>,
    to: Option<i64>,
    audio: Option<String>,
    no_hardware: bool,
    allow_missing: bool,
}

fn int(v: &str) -> Result<i64, Failure> {
    v.parse()
        .map_err(|_| Failure::Usage(format!("not an integer: {v}")))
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
            "--file" => o.file = Some(value()?.into()),
            "--sequence" => {
                let v = value()?;
                o.sequence =
                    Some(media::parse_range(&v).ok_or_else(|| {
                        Failure::Usage(format!("--sequence {v}: use first..last"))
                    })?);
            }
            "--transparent" => o.transparent = Some(true),
            "--background" => o.transparent = Some(false),
            "--codec" => o.codec = Some(value()?),
            "--from" => o.from = Some(int(&value()?)?),
            "--to" => o.to = Some(int(&value()?)?),
            "--audio" => o.audio = Some(value()?),
            "--no-hardware" => o.no_hardware = true,
            "--allow-missing" => o.allow_missing = true,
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
            let footage =
                mish_render::FootageMedia::new(mish_media::MediaClient::new().map_err(err)?);
            footage.sync(&project);
            let has_footage = project
                .items
                .values()
                .any(|i| matches!(i.kind, mish_core::ItemKind::Footage(_)));
            let media: &dyn mish_render::Media = if has_footage {
                &footage
            } else {
                &mish_render::NoMedia
            };
            let (w, h, px) = engine
                .render_rgba8(
                    &project,
                    id,
                    frame,
                    &mish_render::RenderSettings::default(),
                    media,
                )
                .map_err(err)?;
            for (iid, it) in &project.items {
                if let Some(e) = footage.error(*iid) {
                    eprintln!("warning: {}: {e}", it.name);
                }
            }
            for p in mish_render::expression_problems(&project) {
                eprintln!("warning: {p}");
            }
            image::save_buffer(&out, &px, w, h, image::ColorType::Rgba8)
                .map_err(|e| err(format!("{}: {e}", out.display())))?;
            eprintln!("wrote {} ({w}x{h}, frame {frame})", out.display());
            Ok(())
        }
        "bench" => {
            let o = parse(rest)?;
            let need = |name: &str| Failure::Usage(format!("bench needs --{name}"));
            let scenes = o.scenes.ok_or_else(|| need("scenes"))?;
            let out = o.out.ok_or_else(|| need("out"))?;
            let mut engine = mish_render::Engine::with_gpu(
                gpu(o.software)?,
                Box::new(|| Err(mish_gpu::GpuError::Lost)),
                std::sync::Arc::new(mish_color::Ocio::new()),
            );
            let media =
                mish_render::FootageMedia::new(mish_media::MediaClient::new().map_err(err)?);
            let report = bench::run(&mut engine, &media, &scenes).map_err(err)?;
            let text = serde_json::to_string_pretty(&report).map_err(err)?;
            std::fs::write(&out, text + "\n").map_err(|e| err(format!("{}: {e}", out.display())))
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
        "probe" => {
            let o = parse(rest)?;
            let file = o
                .file
                .ok_or_else(|| Failure::Usage("probe needs --file".into()))?;
            let info = media::probe(&file, o.sequence).map_err(err)?;
            println!("{}", serde_json::to_string_pretty(&info).map_err(err)?);
            Ok(())
        }
        "relink" => {
            let o = parse(rest)?;
            let need = |name: &str| Failure::Usage(format!("relink needs --{name}"));
            let src = o.project.ok_or_else(|| need("project"))?;
            let root = o.file.ok_or_else(|| need("file"))?;
            let project =
                mish_project::load(&src).map_err(|e| err(format!("{}: {e}", src.display())))?;
            let lost = mish_project::relink::missing(&project);
            let found = mish_project::relink::search(&project, &[root]);
            for f in &found {
                eprintln!("{} -> {}", f.old, f.new);
            }
            let cmds: Vec<mish_core::Command> = mish_project::relink::apply(&project, &found)
                .into_iter()
                .map(|(id, footage)| mish_core::Command::SetFootage { id, footage })
                .collect();
            let mut doc = mish_core::Doc::new(project);
            if !cmds.is_empty() {
                doc.apply(mish_core::Command::Batch {
                    label: "cmd-find-missing-footage".into(),
                    commands: cmds,
                })
                .map_err(err)?;
            }
            let dst = o.out.unwrap_or(src);
            mish_project::save(doc.project(), &dst)
                .map_err(|e| err(format!("{}: {e}", dst.display())))?;
            eprintln!("{} of {} missing files found", found.len(), lost.len());
            Ok(())
        }
        "import" => {
            let o = parse(rest)?;
            let need = |name: &str| Failure::Usage(format!("import needs --{name}"));
            let src = o.project.ok_or_else(|| need("project"))?;
            let file = o.file.ok_or_else(|| need("file"))?;
            let project =
                mish_project::load(&src).map_err(|e| err(format!("{}: {e}", src.display())))?;
            let comp = match &o.comp {
                Some(k) => Some(
                    project
                        .find_comp(k)
                        .map(|c| c.0)
                        .ok_or_else(|| err(format!("no composition {k:?}")))?,
                ),
                None => None,
            };
            let (project, item) = if mish_interop::is_drawing(&file) {
                media::import_drawing(project, &file, comp).map_err(err)?
            } else {
                media::import(project, &file, o.sequence, comp).map_err(err)?
            };
            let dst = o.out.unwrap_or(src);
            mish_project::save(&project, &dst)
                .map_err(|e| err(format!("{}: {e}", dst.display())))?;
            eprintln!(
                "imported {} as item {item} into {}",
                file.display(),
                dst.display()
            );
            Ok(())
        }
        "export" => {
            let o = parse(rest)?;
            let need = |name: &str| Failure::Usage(format!("export needs --{name}"));
            let project_path = o.project.ok_or_else(|| need("project"))?;
            let key = o.comp.ok_or_else(|| need("comp"))?;
            let out = o.out.ok_or_else(|| need("out"))?;
            let codec = o.codec.ok_or_else(|| need("codec"))?;
            if codec == "lottie" {
                return lottie(&project_path, &key, &out).map_err(err);
            }
            let kind = mish_export::kind(&codec)
                .ok_or_else(|| Failure::Usage(format!("unknown codec {codec}")))?;
            let audio = match o.audio.as_deref() {
                None => None,
                Some("none") => Some(None),
                Some("aac") => Some(Some(mish_media::proto::AudioCodec::Aac)),
                Some("opus") => Some(Some(mish_media::proto::AudioCodec::Opus)),
                Some("pcm16") => Some(Some(mish_media::proto::AudioCodec::Pcm16)),
                Some("pcm24") => Some(Some(mish_media::proto::AudioCodec::Pcm24)),
                Some(a) => return Err(Failure::Usage(format!("unknown audio {a}"))),
            };
            let project = mish_project::load(&project_path)
                .map_err(|e| err(format!("{}: {e}", project_path.display())))?;
            let (id, _, comp) = project
                .find_comp(&key)
                .ok_or_else(|| err(format!("no composition {key:?} in the project")))?;
            let fr = comp.settings.frame_rate;
            let from = o
                .from
                .unwrap_or_else(|| fr.time_to_frame(comp.work_area[0]));
            let to = o.to.unwrap_or_else(|| fr.time_to_frame(comp.work_area[1]));
            if from < 0 || to <= from || to > comp.settings.duration_frames() {
                return Err(err(format!(
                    "frames {from}..{to} are outside the composition"
                )));
            }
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
            let started = std::time::Instant::now();
            let x = mish_export::Export {
                kind,
                from,
                to,
                hardware: !o.no_hardware,
                audio,
                transparent: o.transparent,
                allow_missing: o.allow_missing,
            };
            let what = mish_export::export(&mut engine, &project, id, &out, &x, &mut |_, _| true)
                .map_err(err)?;
            eprintln!(
                "wrote {} ({what}) in {:.1} s",
                out.display(),
                started.elapsed().as_secs_f64()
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

/// Write a composition as a Lottie animation, and say what it does not hold.
fn lottie(project: &Path, comp: &str, out: &Path) -> Result<(), String> {
    let project = mish_project::load(project).map_err(|e| format!("{}: {e}", project.display()))?;
    let (id, ..) = project
        .find_comp(comp)
        .ok_or_else(|| format!("no composition {comp:?}"))?;
    let saved = mish_export::lottie(&project, id).ok_or("no such composition")?;
    mish_export::write_lottie(&saved, out).map_err(|e| format!("{}: {e}", out.display()))?;
    for (what, times, at) in &saved.lost {
        eprintln!("left out: {what:?}, {times} times, first at {at:?}");
    }
    eprintln!("wrote {} ({} bytes)", out.display(), saved.json.len());
    Ok(())
}
