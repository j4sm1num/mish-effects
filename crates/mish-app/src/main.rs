// SPDX-License-Identifier: GPL-3.0-only
//! `mish`: the MISH Effects desktop application.
//!
//! Dockable panels, the interface theme with its own icons and type, two interface
//! languages, the MISH shortcut scheme with an editor, the open project with undo, save and
//! crash recovery, and the `--screenshot` flag for automated visual checks.
#![forbid(unsafe_code)]

mod actions;
mod app;
mod dialogs;
mod i18n;
mod icons;
mod panels;
mod session;
mod settings;
mod theme;
mod widgets;

use app::{Launch, MishApp};
use i18n::Lang;
use session::Session;
use std::process::ExitCode;
use theme::Theme;

const USAGE: &str = "usage: mish [--open <project.mish>] [--theme graphite|black] [--lang en|ru] \
                     [--screenshot <out.png>] [--show palette|settings|shortcuts|welcome]";
/// Window and Dock icon. On macOS the window icon is also the Dock icon of an unbundled app,
/// so it follows the macOS icon grid; elsewhere the rounded tile.
#[cfg(target_os = "macos")]
const ICON_PNG: &[u8] = include_bytes!("../../../assets/brand/png/macos-512.png");
#[cfg(not(target_os = "macos"))]
const ICON_PNG: &[u8] = include_bytes!("../../../assets/brand/png/icon-256.png");
/// Application id: the settings folder, and on Linux the window class that the `.desktop`
/// file's `StartupWMClass` must match.
const APP_ID: &str = "mish-effects";

#[derive(Debug, Default)]
struct Args {
    open: Option<std::path::PathBuf>,
    theme: Option<Theme>,
    lang: Option<Lang>,
    screenshot: Option<std::path::PathBuf>,
    show: Option<String>,
}

fn parse_args() -> Result<Args, String> {
    let mut a = Args::default();
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--open" => a.open = Some(value()?.into()),
            "--theme" => {
                let v = value()?;
                a.theme = Some(Theme::from_key(&v).ok_or_else(|| format!("unknown theme {v}"))?);
            }
            "--lang" => {
                let v = value()?;
                a.lang = Some(match v.as_str() {
                    "en" => Lang::En,
                    "ru" => Lang::Ru,
                    _ => return Err(format!("unknown language {v}")),
                });
            }
            "--screenshot" => a.screenshot = Some(value()?.into()),
            "--show" => {
                let v = value()?;
                if !app::SHOWABLE.contains(&v.as_str()) {
                    return Err(format!("unknown window {v}"));
                }
                a.show = Some(v);
            }
            "-h" | "--help" => return Err(String::new()),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(a)
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            if !e.is_empty() {
                eprintln!("error: {e}");
            }
            eprintln!("{USAGE}");
            return ExitCode::from(2);
        }
    };
    let session = match &args.open {
        None => None,
        Some(p) => match Session::open(p) {
            Ok(s) => Some(s),
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::FAILURE;
            }
        },
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("MISH Effects")
        .with_app_id(APP_ID)
        .with_inner_size([1440.0, 900.0])
        .with_min_inner_size([800.0, 500.0]);
    match icon() {
        Ok(i) => viewport = viewport.with_icon(i),
        Err(e) => eprintln!("warning: window icon not set: {e}"),
    }
    let screenshot = args.screenshot;
    let options = eframe::NativeOptions {
        viewport,
        persist_window: screenshot.is_none(),
        ..Default::default()
    };
    let (theme, lang, show) = (args.theme, args.lang, args.show);
    let res = eframe::run_native(
        APP_ID,
        options,
        Box::new(move |cc| {
            // `!` marks software rendering, which the status bar shows as a warning.
            let adapter = cc
                .wgpu_render_state
                .as_ref()
                .map(|s| {
                    let i = s.adapter.get_info();
                    let text = format!("{} · {:?} · {:?}", i.name, i.backend, i.device_type);
                    if i.device_type == eframe::wgpu::DeviceType::Cpu {
                        format!("!{text}")
                    } else {
                        text
                    }
                })
                .unwrap_or_default();
            let launch = Launch {
                session,
                adapter,
                screenshot,
                theme,
                lang,
                show,
            };
            Ok(Box::new(MishApp::new(cc, launch)))
        }),
    );
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

fn icon() -> Result<egui::IconData, String> {
    let img = image::load_from_memory(ICON_PNG)
        .map_err(|e| e.to_string())?
        .into_rgba8();
    let (width, height) = img.dimensions();
    Ok(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    })
}
