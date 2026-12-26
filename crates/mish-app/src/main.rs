// SPDX-License-Identifier: GPL-3.0-only
//! `mish`: the MISH Effects desktop application.
//!
//! Dockable panels, the interface theme with its own icons and type, two interface
//! languages, the MISH shortcut scheme with an editor, the open project with undo, save and
//! crash recovery, and the `--screenshot` flag for automated visual checks.
#![forbid(unsafe_code)]
// Windows would open a console next to the window. Builds for development keep it.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod actions;
mod adaptive;
mod ahead;
mod align;
mod animators;
mod app;
mod audio_panel;
mod cache_bar;
mod cache_settings;
mod colour;
mod dialogs;
mod drawing;
#[cfg(test)]
mod effect_docs;
mod effects;
mod expressions;
mod fields;
mod files;
mod focus;
mod font_picker;
mod footage;
mod full_view;
mod gone;
mod gradient;
mod handles;
mod i18n;
mod icons;
mod info;
mod items;
mod keeper;
mod panels;
#[cfg(test)]
mod perf;
mod playback;
mod precompose;
mod preview_panel;
mod profiler;
mod project_panel;
mod project_settings;
mod properties;
mod queue;
mod queue_panel;
mod region;
mod scale;
mod session;
mod settings;
mod settings_window;
mod shaders;
mod specimens;
mod stretch;
mod tabs;
mod text_panel;
mod theme;
mod timeline;
mod updates;
mod viewer;
mod viewport;
mod waveforms;
mod why;
mod widgets;
mod worker;
mod workspace;

use app::{Launch, MishApp};
use i18n::Lang;
use mish_project::store::Store;
use session::{Access, OpenError, Session};
use std::process::ExitCode;
use theme::Theme;

const USAGE: &str = "usage: mish [<project.mish>] [--theme graphite|black|light] [--workspace standard|animation|text|review] [--lang en|ru|uk|kk|de|es|fr|it|pt|zh|ja|ko|hi|ar] \
                     [--comp <name>] [--frame <n>] [--layer <name>] \
                     [--screenshot <out.png>] [--show palette|settings|shortcuts|welcome|comp|unsaved|graph|speed|times|character|paragraph|info|audio|preview|effects|effect-controls|expression|footage] \
                     [--overlays grid,safe,rulers,checker,alpha,compare]";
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
    workspace: Option<workspace::Preset>,
    screenshot: Option<std::path::PathBuf>,
    show: Option<String>,
    comp: Option<String>,
    frame: Option<i64>,
    layer: Option<String>,
    overlays: Vec<String>,
}

fn parse_args(args: impl Iterator<Item = std::ffi::OsString>) -> Result<Args, String> {
    let mut a = Args::default();
    let mut it = args;
    while let Some(arg) = it.next() {
        // Only a path can be something else than Unicode.
        let Some(name) = arg.to_str() else {
            a.open = Some(arg.into());
            continue;
        };
        let mut value = || {
            let v = it.next().and_then(|v| v.into_string().ok());
            v.ok_or_else(|| format!("{name} needs a value"))
        };
        match name {
            "--open" => a.open = Some(value()?.into()),
            "--theme" => {
                let v = value()?;
                a.theme = Some(Theme::from_key(&v).ok_or_else(|| format!("unknown theme {v}"))?);
            }
            "--workspace" => {
                let v = value()?;
                let p = workspace::Preset::from_key(&v);
                a.workspace = Some(p.ok_or_else(|| format!("unknown workspace {v}"))?);
            }
            "--lang" => {
                let v = value()?;
                a.lang = Some(Lang::from_key(&v).ok_or_else(|| format!("unknown language {v}"))?);
            }
            "--screenshot" => a.screenshot = Some(value()?.into()),
            "--comp" => a.comp = Some(value()?),
            "--layer" => a.layer = Some(value()?),
            "--overlays" => {
                let v = value()?;
                for o in v.split(',') {
                    if !app::OVERLAYS.contains(&o) {
                        return Err(format!("unknown overlay {o}"));
                    }
                    a.overlays.push(o.to_owned());
                }
            }
            "--frame" => {
                let v = value()?;
                a.frame = Some(v.parse().map_err(|_| format!("not a frame number: {v}"))?);
            }
            "--show" => {
                let v = value()?;
                if !app::SHOWABLE.contains(&v.as_str()) {
                    return Err(format!("unknown window {v}"));
                }
                a.show = Some(v);
            }
            "-h" | "--help" => return Err(String::new()),
            // A project by its path alone: how file managers open one.
            path if !path.starts_with('-') && a.open.is_none() => a.open = Some(path.into()),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(a)
}

fn main() -> ExitCode {
    let args = match parse_args(std::env::args_os().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            let error = if e.is_empty() {
                String::new()
            } else {
                format!("error: {e}\n")
            };
            tell(&format!("{error}{USAGE}"));
            return ExitCode::from(2);
        }
    };
    // Screenshots leave no traces and say nothing about other windows.
    let store = eframe::storage_dir(APP_ID)
        .filter(|_| args.screenshot.is_none())
        .map(Store::new);
    let cache = keeper::folder().filter(|_| args.screenshot.is_none());
    let access = Access {
        store: store.clone(),
        held: None,
    };
    let mut in_use = None;
    let session = match &args.open {
        None => None,
        // A picture is of the project as it is saved. What a crash left in its journal
        // waits for a window with a person in front of it.
        Some(p) => match if args.screenshot.is_some() {
            Session::open_saved(p, &access)
        } else {
            Session::open(p, &access)
        } {
            Ok(s) => Some(s),
            Err(OpenError::InUse) => {
                in_use = Some(p.clone());
                None
            }
            Err(OpenError::Failed(e)) => {
                tell(&format!("error: {e}"));
                return ExitCode::FAILURE;
            }
        },
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("MISH Effects")
        .with_app_id(APP_ID)
        .with_inner_size([1440.0, 900.0]);
    match icon() {
        Ok(i) => viewport = viewport.with_icon(i),
        Err(e) => eprintln!("warning: window icon not set: {e}"),
    }
    let screenshot = args.screenshot;
    let settings = eframe::storage_dir(APP_ID).filter(|_| screenshot.is_none());
    let ctx = scale::context(settings.map(|d| d.join("app.ron")).as_deref());
    // Sizes are in points, and this one must not grow with the scale.
    viewport = viewport.with_min_inner_size(scale::ROOM / ctx.zoom_factor());
    let options = eframe::NativeOptions {
        viewport,
        persist_window: screenshot.is_none(),
        wgpu_options: wgpu_options(),
        ..Default::default()
    };
    let (theme, lang, show) = (args.theme, args.lang, args.show);
    let workspace = args.workspace;
    let (comp, frame, layer, overlays) = (args.comp, args.frame, args.layer, args.overlays);
    let res = eframe::run_native_ext(
        APP_ID,
        options,
        Some(ctx),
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
                store,
                cache,
                ahead: screenshot.is_none(),
                in_use,
                adapter,
                screenshot,
                theme,
                lang,
                workspace,
                show,
                comp,
                frame,
                layer,
                overlays,
            };
            Ok(Box::new(MishApp::new(cc, launch)))
        }),
    );
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            tell(&format!("error: {e}"));
            ExitCode::FAILURE
        }
    }
}

/// Say why the program ends without a window: in the terminal, or in a message box when
/// it was started without one, as by a double click on a project.
fn tell(text: &str) {
    if has_stderr() {
        eprintln!("{text}");
        return;
    }
    rfd::MessageDialog::new()
        .set_level(rfd::MessageLevel::Error)
        .set_title("MISH Effects")
        .set_description(text)
        .show();
}

#[cfg(windows)]
fn has_stderr() -> bool {
    use std::os::windows::io::AsRawHandle;
    !std::io::stderr().as_raw_handle().is_null()
}

#[cfg(not(windows))]
fn has_stderr() -> bool {
    true
}

/// The window's GPU device also renders compositions, which go up to 30000 px a side:
/// ask for the largest textures the adapter has instead of eframe's 8192.
pub(crate) fn wgpu_options() -> eframe::egui_wgpu::WgpuConfiguration {
    use eframe::egui_wgpu::{WgpuConfiguration, WgpuSetup, WgpuSetupCreateNew};
    use eframe::wgpu;
    let mut setup = WgpuSetupCreateNew::without_display_handle();
    setup.device_descriptor = std::sync::Arc::new(|adapter: &wgpu::Adapter| {
        let base = if adapter.get_info().backend == wgpu::Backend::Gl {
            wgpu::Limits::downlevel_webgl2_defaults()
        } else {
            wgpu::Limits::default()
        };
        wgpu::DeviceDescriptor {
            label: Some("mish window"),
            required_limits: wgpu::Limits {
                max_texture_dimension_2d: adapter.limits().max_texture_dimension_2d,
                ..base
            },
            ..Default::default()
        }
    });
    #[cfg(windows)]
    {
        setup.native_adapter_selector = Some(std::sync::Arc::new(|adapters, surface| {
            adapters
                .iter()
                .filter(|a| surface.is_none_or(|s| a.is_surface_supported(s)))
                .min_by_key(|a| {
                    let i = a.get_info();
                    adapter_order(i.device_type, i.backend)
                })
                .cloned()
                .ok_or_else(|| "no graphics adapter can draw in a window".to_owned())
        }));
    }
    WgpuConfiguration {
        wgpu_setup: WgpuSetup::CreateNew(setup),
        ..Default::default()
    }
}

/// Which adapter the window prefers on Windows, the least first: the fastest device, and on
/// it Direct3D 12.
///
/// HACK: wgpu would take Vulkan. With NVIDIA's driver (621.47, RTX 4080, wgpu 30.0.2) a
/// window that is resized or maximized during playback now and then stops showing new
/// frames: each one then waits half a second and never reaches the screen. Direct3D 12
/// does not do it. Try again when wgpu is updated. `WGPU_BACKEND=vulkan` still asks for
/// Vulkan.
#[cfg(windows)]
fn adapter_order(device: eframe::wgpu::DeviceType, backend: eframe::wgpu::Backend) -> (u8, u8) {
    use eframe::wgpu::{Backend, DeviceType};
    let device = match device {
        DeviceType::DiscreteGpu => 0,
        DeviceType::IntegratedGpu => 1,
        DeviceType::VirtualGpu => 2,
        DeviceType::Other => 3,
        DeviceType::Cpu => 4,
    };
    let backend = match backend {
        Backend::Dx12 => 0,
        Backend::Vulkan => 1,
        _ => 2,
    };
    (device, backend)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Args, String> {
        parse_args(args.iter().map(std::ffi::OsString::from))
    }

    #[cfg(windows)]
    #[test]
    fn the_window_prefers_direct3d_on_the_fastest_device() {
        use eframe::wgpu::{Backend::*, DeviceType::*};
        let mut all = [
            (Cpu, Dx12),
            (IntegratedGpu, Dx12),
            (DiscreteGpu, Gl),
            (Other, Gl),
            (DiscreteGpu, Vulkan),
            (DiscreteGpu, Dx12),
            (IntegratedGpu, Vulkan),
        ];
        all.sort_by_key(|&(d, b)| adapter_order(d, b));
        assert_eq!(
            all,
            [
                (DiscreteGpu, Dx12),
                (DiscreteGpu, Vulkan),
                (DiscreteGpu, Gl),
                (IntegratedGpu, Dx12),
                (IntegratedGpu, Vulkan),
                (Other, Gl),
                (Cpu, Dx12),
            ]
        );
    }

    #[test]
    fn a_project_opens_by_its_path_alone() {
        let path = Some(std::path::PathBuf::from("my film.mish"));
        assert_eq!(parse(&["my film.mish"]).expect("a path").open, path);
        assert_eq!(
            parse(&["--open", "my film.mish"]).expect("a flag").open,
            path
        );
        let a = parse(&["--theme", "light", "my film.mish", "--lang", "ru"]).expect("mixed");
        assert_eq!((a.open, a.theme), (path, Some(Theme::Light)));
        assert_eq!(parse(&[]).expect("nothing").open, None);
        for bad in [&["a.mish", "b.mish"][..], &["--opne"], &["--open"]] {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
    }
}
