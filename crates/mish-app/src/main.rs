// SPDX-License-Identifier: GPL-3.0-only
//! `mish`: the MISH Effects desktop application.
//!
//! Phase 0: a window with empty dockable panels, the brand theme and icon, and the
//! `--screenshot` flag for automated visual checks (docs/ROADMAP.md, phase 0).
#![forbid(unsafe_code)]

mod theme;

use egui_dock::{DockArea, DockState, NodeIndex, TabViewer};
use mish_project::Project;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc;

const USAGE: &str = "usage: mish [--open <project.mish>] [--screenshot <out.png>]";
const ICON_PNG: &[u8] = include_bytes!("../../../assets/brand/png/icon-256.png");

struct Args {
    open: Option<PathBuf>,
    screenshot: Option<PathBuf>,
}

fn parse_args() -> Result<Args, String> {
    let mut a = Args {
        open: None,
        screenshot: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--open" => a.open = Some(value()?.into()),
            "--screenshot" => a.screenshot = Some(value()?.into()),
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
    let project = match &args.open {
        None => None,
        Some(p) => match Project::load(p) {
            Ok(project) => Some((p.clone(), project)),
            Err(e) => {
                eprintln!("error: {}: {e}", p.display());
                return ExitCode::FAILURE;
            }
        },
    };

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("MISH Effects")
        .with_inner_size([1440.0, 900.0])
        .with_min_inner_size([800.0, 500.0]);
    match icon() {
        Ok(i) => viewport = viewport.with_icon(i),
        Err(e) => eprintln!("warning: window icon not set: {e}"),
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    let screenshot = args.screenshot;
    let res = eframe::run_native(
        "MISH Effects",
        options,
        Box::new(move |cc| {
            theme::apply(&cc.egui_ctx);
            let adapter = cc
                .wgpu_render_state
                .as_ref()
                .map(|s| {
                    let i = s.adapter.get_info();
                    format!("{} · {:?} · {:?}", i.name, i.backend, i.device_type)
                })
                .unwrap_or_else(|| "no GPU renderer".into());
            Ok(Box::new(MishApp::new(project, adapter, screenshot)))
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Panel {
    Project,
    Composition,
    Timeline,
    EffectControls,
}

impl Panel {
    fn title(self) -> &'static str {
        match self {
            Panel::Project => "Project",
            Panel::Composition => "Composition",
            Panel::Timeline => "Timeline",
            Panel::EffectControls => "Effect Controls",
        }
    }
}

struct Panels<'a> {
    project: Option<&'a (PathBuf, Project)>,
}

impl TabViewer for Panels<'_> {
    type Tab = Panel;

    fn id(&mut self, tab: &mut Panel) -> egui::Id {
        egui::Id::unique(*tab)
    }

    fn title(&mut self, tab: &mut Panel) -> egui::WidgetText {
        tab.title().into()
    }

    fn is_closeable(&self, _tab: &Panel) -> bool {
        false
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Panel) {
        match (tab, self.project) {
            (Panel::Project, Some((_, p))) => {
                for c in &p.comps {
                    ui.label(format!(
                        "{}   {}×{}   {:.3} fps   {} frames",
                        c.name,
                        c.width,
                        c.height,
                        c.frame_rate.as_f64(),
                        c.duration_frames
                    ));
                }
            }
            _ => {
                ui.weak("Empty");
            }
        }
    }
}

struct MishApp {
    dock: DockState<Panel>,
    project: Option<(PathBuf, Project)>,
    adapter: String,
    screenshot: Option<PathBuf>,
    shot_rx: Option<mpsc::Receiver<std::sync::Arc<egui::ColorImage>>>,
    frames: u32,
    logo: Option<egui::TextureHandle>,
}

impl MishApp {
    fn new(
        project: Option<(PathBuf, Project)>,
        adapter: String,
        screenshot: Option<PathBuf>,
    ) -> Self {
        let mut dock = DockState::new(vec![Panel::Composition]);
        let surface = dock.main_surface_mut();
        let [center, _left] = surface.split_left(NodeIndex::root(), 0.2, vec![Panel::Project]);
        let [center, _bottom] = surface.split_below(center, 0.62, vec![Panel::Timeline]);
        let [_center, _right] = surface.split_right(center, 0.75, vec![Panel::EffectControls]);
        MishApp {
            dock,
            project,
            adapter,
            screenshot,
            shot_rx: None,
            frames: 0,
            logo: None,
        }
    }

    /// Screenshot mode: wait a few frames for layout to settle, capture, save, quit.
    fn drive_screenshot(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot.clone() else {
            return;
        };
        self.frames += 1;
        ctx.request_repaint();
        if self.shot_rx.is_none() && self.frames >= 5 {
            let (tx, rx) = mpsc::channel();
            let cb = egui::ScreenshotCallback::new(move |img| {
                let _ = tx.send(img);
            });
            ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(cb));
            self.shot_rx = Some(rx);
        }
        if let Some(img) = self.shot_rx.as_ref().and_then(|rx| rx.try_recv().ok()) {
            let [w, h] = img.resolution();
            let rgba: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
            match image::save_buffer(&path, &rgba, w as u32, h as u32, image::ColorType::Rgba8) {
                Ok(()) => eprintln!("screenshot: wrote {} ({w}x{h})", path.display()),
                Err(e) => eprintln!("error: screenshot {}: {e}", path.display()),
            }
            self.screenshot = None;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }
}

impl eframe::App for MishApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        egui::Panel::top("title").show(ui, |ui| {
            let logo = self.logo.get_or_insert_with(|| load_logo(&ctx)).clone();
            ui.horizontal(|ui| {
                ui.add(egui::Image::new(&logo).fit_to_exact_size(egui::vec2(18.0, 18.0)));
                ui.strong("MISH Effects");
                if let Some((path, _)) = &self.project {
                    ui.separator();
                    ui.label(
                        path.file_name()
                            .map(|n| n.to_string_lossy())
                            .unwrap_or_default(),
                    );
                }
            });
        });
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.weak(format!("GPU: {}", self.adapter));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.weak(concat!("v", env!("CARGO_PKG_VERSION"), " · pre-alpha"));
                });
            });
        });
        let mut viewer = Panels {
            project: self.project.as_ref(),
        };
        DockArea::new(&mut self.dock)
            .style(theme::dock_style(&ctx))
            .show_close_buttons(false)
            .show_leaf_close_all_buttons(false)
            .show_leaf_collapse_buttons(false)
            .show_inside(ui, &mut viewer);
        self.drive_screenshot(&ctx);
    }
}

/// The brand mark for the title bar, so the icon is visible in screenshots too.
fn load_logo(ctx: &egui::Context) -> egui::TextureHandle {
    const LOGO_PNG: &[u8] = include_bytes!("../../../assets/brand/png/icon-64.png");
    let img = match image::load_from_memory(LOGO_PNG) {
        Ok(i) => i.into_rgba8(),
        Err(_) => image::RgbaImage::new(1, 1),
    };
    let size = [img.width() as usize, img.height() as usize];
    ctx.load_texture(
        "mish-logo",
        egui::ColorImage::from_rgba_unmultiplied(size, &img),
        egui::TextureOptions::LINEAR,
    )
}
