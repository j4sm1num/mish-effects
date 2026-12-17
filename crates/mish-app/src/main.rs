// SPDX-License-Identifier: GPL-3.0-only
//! `mish`: the MISH Effects desktop application.
//!
//! Dockable panels, the brand theme and icon, the open project with undo, save and crash
//! recovery, and the `--screenshot` flag for automated visual checks.
#![forbid(unsafe_code)]

mod session;
mod theme;

use egui_dock::{DockArea, DockState, NodeIndex, TabViewer};
use mish_core::layer::Switch;
use mish_core::project::ItemKind;
use mish_core::{Id, Project};
use session::Session;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc;

const USAGE: &str = "usage: mish [--open <project.mish>] [--screenshot <out.png>]";
/// Window and Dock icon. On macOS the window icon is also the Dock icon of an unbundled app,
/// so it follows the macOS icon grid; elsewhere the rounded tile.
#[cfg(target_os = "macos")]
const ICON_PNG: &[u8] = include_bytes!("../../../assets/brand/png/macos-512.png");
#[cfg(not(target_os = "macos"))]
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
                    let mut text = format!("{} · {:?} · {:?}", i.name, i.backend, i.device_type);
                    // Rendering on the CPU is never silent (docs/ROADMAP.md, phase 2).
                    if i.device_type == eframe::wgpu::DeviceType::Cpu {
                        text = format!("software rendering, no hardware GPU found · {text}");
                    }
                    text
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
    session: Option<&'a Session>,
    active_comp: &'a mut Option<Id>,
    /// Commands from panel widgets, applied after the panels are drawn.
    pending: Vec<mish_core::Command>,
}

fn kind_label(kind: &mish_core::LayerKind) -> &'static str {
    use mish_core::LayerKind::*;
    match kind {
        Solid { .. } => "Solid",
        Footage { .. } => "Footage",
        Comp { .. } => "Composition",
        Null => "Null",
        Shape => "Shape",
        Text { .. } => "Text",
        Camera { .. } => "Camera",
        Light { .. } => "Light",
        Model { .. } => "3D Model",
    }
}

/// Project items under `parent`, folders first, then by name.
fn item_tree(ui: &mut egui::Ui, p: &Project, parent: Option<Id>, active: &mut Option<Id>) {
    let mut items: Vec<_> = p.items.iter().filter(|(_, i)| i.parent == parent).collect();
    items.sort_by_key(|(id, i)| {
        (
            !matches!(i.kind, ItemKind::Folder),
            i.name.to_lowercase(),
            **id,
        )
    });
    for (id, item) in items {
        match &item.kind {
            ItemKind::Folder => {
                egui::CollapsingHeader::new(item.name.clone())
                    .id_salt(id)
                    .default_open(true)
                    .show(ui, |ui| item_tree(ui, p, Some(*id), active));
            }
            ItemKind::Comp(c) => {
                let s = &c.settings;
                let text = format!(
                    "{}   {}×{}   {:.3} fps   {} frames",
                    item.name,
                    s.width,
                    s.height,
                    s.frame_rate.as_f64(),
                    s.duration_frames()
                );
                if ui.selectable_label(*active == Some(*id), text).clicked() {
                    *active = Some(*id);
                }
            }
            ItemKind::Footage(f) => {
                ui.label(item.name.clone()).on_hover_text(&f.path);
            }
        }
    }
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
        match (*tab, self.session) {
            (Panel::Project, Some(s)) if !s.doc.project().items.is_empty() => {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    item_tree(ui, s.doc.project(), None, self.active_comp);
                });
            }
            (Panel::Timeline, Some(s)) => {
                let p = s.doc.project();
                match self.active_comp.and_then(|id| p.comp(id)) {
                    Some(c) if !c.order.is_empty() => {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            let comp = self.active_comp.unwrap_or(Id(0));
                            for (n, (id, l)) in c.layers_in_order().enumerate() {
                                ui.horizontal(|ui| {
                                    let at = mish_core::LayerRef { comp, layer: id };
                                    for (switch, on, tip) in [
                                        (Switch::Visible, l.switches.visible, "Video"),
                                        (Switch::Lock, l.switches.lock, "Lock"),
                                    ] {
                                        let mut v = on;
                                        if ui.checkbox(&mut v, "").on_hover_text(tip).changed() {
                                            self.pending.push(mish_core::Command::SetSwitch {
                                                at,
                                                switch,
                                                on: v,
                                            });
                                        }
                                    }
                                    ui.label(format!(
                                        "{:>3}  {}   {}",
                                        n + 1,
                                        l.name,
                                        kind_label(&l.kind)
                                    ));
                                });
                            }
                        });
                    }
                    Some(_) => {
                        ui.weak("No layers");
                    }
                    None => {
                        ui.weak("Select a composition in the Project panel");
                    }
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
    session: Option<Session>,
    active_comp: Option<Id>,
    adapter: String,
    screenshot: Option<PathBuf>,
    shot_rx: Option<mpsc::Receiver<std::sync::Arc<egui::ColorImage>>>,
    frames: u32,
    logo: Option<egui::TextureHandle>,
}

impl MishApp {
    fn new(session: Option<Session>, adapter: String, screenshot: Option<PathBuf>) -> Self {
        let active_comp = session.as_ref().and_then(|s| {
            s.doc
                .project()
                .comps()
                .max_by_key(|(id, _, c)| (c.layers.len(), std::cmp::Reverse(*id)))
                .map(|(id, _, _)| id)
        });
        // Start on the composition with the most layers (the first one on a tie).
        let mut dock = DockState::new(vec![Panel::Composition]);
        let surface = dock.main_surface_mut();
        let [center, _left] = surface.split_left(NodeIndex::root(), 0.2, vec![Panel::Project]);
        let [center, _bottom] = surface.split_below(center, 0.62, vec![Panel::Timeline]);
        let [_center, _right] = surface.split_right(center, 0.75, vec![Panel::EffectControls]);
        MishApp {
            dock,
            session,
            active_comp,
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
        self.shortcuts(&ctx);
        egui::Panel::top("title").show(ui, |ui| {
            let logo = self.logo.get_or_insert_with(|| load_logo(&ctx)).clone();
            ui.horizontal(|ui| {
                ui.add(egui::Image::new(&logo).fit_to_exact_size(egui::vec2(18.0, 18.0)));
                ui.strong("MISH Effects");
                if let Some(s) = &mut self.session {
                    ui.separator();
                    let name = s
                        .path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    ui.label(if s.is_dirty() {
                        format!("{name} •")
                    } else {
                        name
                    });
                    ui.separator();
                    ui.menu_button("File", |ui| {
                        if ui.button("Save").clicked() {
                            s.save();
                            ui.close();
                        }
                    });
                    ui.menu_button("Edit", |ui| {
                        let undo = s.doc.undo_label().map(|l| format!("Undo {l}"));
                        if ui
                            .add_enabled(
                                undo.is_some(),
                                egui::Button::new(undo.unwrap_or("Undo".into())),
                            )
                            .clicked()
                        {
                            s.undo();
                            ui.close();
                        }
                        let redo = s.doc.redo_label().map(|l| format!("Redo {l}"));
                        if ui
                            .add_enabled(
                                redo.is_some(),
                                egui::Button::new(redo.unwrap_or("Redo".into())),
                            )
                            .clicked()
                        {
                            s.redo();
                            ui.close();
                        }
                    });
                }
            });
        });
        egui::Panel::bottom("status").show(ui, |ui| {
            ui.horizontal(|ui| {
                if self.adapter.starts_with("software") {
                    ui.colored_label(ui.visuals().warn_fg_color, format!("GPU: {}", self.adapter));
                } else {
                    ui.weak(format!("GPU: {}", self.adapter));
                }
                if let Some(s) = self.session.as_ref().filter(|s| !s.status.is_empty()) {
                    ui.separator();
                    ui.label(&s.status);
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.weak(concat!("v", env!("CARGO_PKG_VERSION"), " · pre-alpha"));
                });
            });
        });
        let mut viewer = Panels {
            session: self.session.as_ref(),
            active_comp: &mut self.active_comp,
            pending: Vec::new(),
        };
        DockArea::new(&mut self.dock)
            .style(theme::dock_style(&ctx))
            .show_close_buttons(false)
            .show_leaf_close_all_buttons(false)
            .show_leaf_collapse_buttons(false)
            .show_inside(ui, &mut viewer);
        let pending = std::mem::take(&mut viewer.pending);
        if let Some(s) = &mut self.session {
            for cmd in pending {
                s.apply(cmd);
            }
        }
        if let Some(s) = &mut self.session {
            s.flush_journal();
        }
        self.drive_screenshot(&ctx);
    }
}

impl MishApp {
    fn shortcuts(&mut self, ctx: &egui::Context) {
        use egui::{Key, KeyboardShortcut, Modifiers};
        let Some(s) = &mut self.session else { return };
        let redo = KeyboardShortcut::new(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
        let undo = KeyboardShortcut::new(Modifiers::COMMAND, Key::Z);
        let save = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
        // The longer shortcut first: Cmd+Z would also match Cmd+Shift+Z.
        if ctx.input_mut(|i| i.consume_shortcut(&redo)) {
            s.redo();
        } else if ctx.input_mut(|i| i.consume_shortcut(&undo)) {
            s.undo();
        }
        if ctx.input_mut(|i| i.consume_shortcut(&save)) {
            s.save();
        }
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
