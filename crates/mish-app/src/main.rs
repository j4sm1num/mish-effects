// SPDX-License-Identifier: GPL-3.0-only
//! `mish`: the MISH Effects desktop application.
//!
//! Dockable panels, the interface theme with its own icons and type, the open project with
//! undo, save and crash recovery, and the `--screenshot` flag for automated visual checks.
#![forbid(unsafe_code)]

mod icons;
mod session;
mod theme;
mod widgets;

use egui::{Align2, CornerRadius, FontFamily, FontId, Frame, Margin, Rect, Stroke, Vec2};
use egui_dock::{DockArea, DockState, NodeIndex, TabViewer};
use icons::Icon;
use mish_core::layer::Switch;
use mish_core::project::ItemKind;
use mish_core::{Id, Project};
use session::Session;
use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc;
use theme::{LEMON, Theme};
use widgets::{Lead, ROW, Row};

const USAGE: &str =
    "usage: mish [--open <project.mish>] [--theme graphite|black] [--screenshot <out.png>]";
/// Window and Dock icon. On macOS the window icon is also the Dock icon of an unbundled app,
/// so it follows the macOS icon grid; elsewhere the rounded tile.
#[cfg(target_os = "macos")]
const ICON_PNG: &[u8] = include_bytes!("../../../assets/brand/png/macos-512.png");
#[cfg(not(target_os = "macos"))]
const ICON_PNG: &[u8] = include_bytes!("../../../assets/brand/png/icon-256.png");
/// Application id: the settings folder, and on Linux the window class that the `.desktop`
/// file's `StartupWMClass` must match.
const APP_ID: &str = "mish-effects";
/// Settings key of the chosen theme.
const THEME_KEY: &str = "theme";

struct Args {
    open: Option<PathBuf>,
    theme: Option<Theme>,
    screenshot: Option<PathBuf>,
}

fn parse_args() -> Result<Args, String> {
    let mut a = Args {
        open: None,
        theme: None,
        screenshot: None,
    };
    let mut it = std::env::args().skip(1);
    while let Some(arg) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{arg} needs a value"));
        match arg.as_str() {
            "--open" => a.open = Some(value()?.into()),
            "--theme" => {
                let v = value()?;
                a.theme = Some(Theme::from_key(&v).ok_or_else(|| format!("unknown theme {v}"))?);
            }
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
        .with_app_id(APP_ID)
        .with_inner_size([1440.0, 900.0])
        .with_min_inner_size([800.0, 500.0]);
    match icon() {
        Ok(i) => viewport = viewport.with_icon(i),
        Err(e) => eprintln!("warning: window icon not set: {e}"),
    }
    let screenshot = args.screenshot;
    // Screenshots are reproducible: no remembered window size, theme or layout.
    let options = eframe::NativeOptions {
        viewport,
        persist_window: screenshot.is_none(),
        ..Default::default()
    };
    let res = eframe::run_native(
        APP_ID,
        options,
        Box::new(move |cc| {
            theme::install_fonts(&cc.egui_ctx);
            let stored = cc
                .storage
                .filter(|_| screenshot.is_none())
                .and_then(|s| s.get_string(THEME_KEY))
                .and_then(|k| Theme::from_key(&k))
                .unwrap_or(Theme::Graphite);
            let active = args.theme.unwrap_or(stored);
            theme::apply(&cc.egui_ctx, active);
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
            Ok(Box::new(MishApp::new(
                project, adapter, screenshot, active, stored,
            )))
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

fn kind_lead(kind: &mish_core::LayerKind) -> Lead {
    use mish_core::LayerKind::*;
    match kind {
        Solid { color, .. } => Lead::Swatch(swatch(*color)),
        Footage { .. } => Lead::Icon(Icon::Footage),
        Comp { .. } => Lead::Icon(Icon::Comp),
        Null => Lead::Icon(Icon::Null),
        Shape => Lead::Icon(Icon::Shape),
        Text { .. } => Lead::Icon(Icon::Text),
        Camera { .. } => Lead::Icon(Icon::Camera),
        Light { .. } => Lead::Icon(Icon::Light),
        Model { .. } => Lead::Icon(Icon::Model),
    }
}

/// A solid's colour for its chip; project colours are linear or display values in 0..1, the
/// chip only needs to be recognisable.
fn swatch(c: [f64; 4]) -> egui::Color32 {
    let u = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    egui::Color32::from_rgb(u(c[0]), u(c[1]), u(c[2]))
}

/// `24 fps`, `29.97 fps`.
fn fps(rate: f64) -> String {
    if (rate - rate.round()).abs() < 1e-6 {
        format!("{rate:.0} fps")
    } else {
        format!("{rate:.2} fps")
    }
}

/// Duration as `H:MM:SS:FF` on the nominal frame rate.
fn timecode(frames: i64, rate: f64) -> String {
    let base = rate.round().max(1.0) as i64;
    let f = frames.max(0);
    let (s, ff) = (f / base, f % base);
    format!("{}:{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60, ff)
}

/// Project items under `parent`, folders first, then by name.
fn item_tree(
    ui: &mut egui::Ui,
    p: &Project,
    parent: Option<Id>,
    depth: usize,
    active: &mut Option<Id>,
    row: &mut usize,
) {
    let mut items: Vec<_> = p.items.iter().filter(|(_, i)| i.parent == parent).collect();
    items.sort_by_key(|(id, i)| {
        (
            !matches!(i.kind, ItemKind::Folder),
            i.name.to_lowercase(),
            **id,
        )
    });
    for (id, item) in items {
        *row += 1;
        let alternate = (*row).is_multiple_of(2);
        match &item.kind {
            ItemKind::Folder => {
                let key = egui::Id::unique(("folder-open", id));
                let open = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(true);
                let r = Row {
                    depth,
                    fold: Some(open),
                    lead: Lead::Icon(if open { Icon::FolderOpen } else { Icon::Folder }),
                    name: &item.name,
                    detail: "",
                    selected: false,
                    alternate,
                }
                .show(ui);
                if r.clicked() {
                    ui.data_mut(|d| d.insert_temp(key, !open));
                }
                if open {
                    item_tree(ui, p, Some(*id), depth + 1, active, row);
                }
            }
            ItemKind::Comp(c) => {
                let s = &c.settings;
                let rate = s.frame_rate.as_f64();
                let detail = format!(
                    "{}×{}  {}  {}",
                    s.width,
                    s.height,
                    fps(rate),
                    timecode(s.duration_frames(), rate)
                );
                let r = Row {
                    depth,
                    fold: None,
                    lead: Lead::Icon(Icon::Comp),
                    name: &item.name,
                    detail: &detail,
                    selected: *active == Some(*id),
                    alternate,
                }
                .show(ui);
                if r.clicked() {
                    *active = Some(*id);
                }
            }
            ItemKind::Footage(f) => {
                let detail = match &f.meta {
                    Some(m) if m.has_video => {
                        format!("{}×{}  {}", m.width, m.height, fps(m.frame_rate.as_f64()))
                    }
                    Some(m) if m.has_audio => "audio".to_owned(),
                    _ => String::new(),
                };
                Row {
                    depth,
                    fold: None,
                    lead: Lead::Icon(Icon::Footage),
                    name: &item.name,
                    detail: &detail,
                    selected: false,
                    alternate,
                }
                .show(ui)
                .on_hover_text(&f.path);
            }
        }
    }
}

/// Column header of the timeline layer list.
fn timeline_header(ui: &mut egui::Ui) {
    let p = widgets::palette(ui);
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        Stroke::new(1.0, p.line),
    );
    let small = FontId::proportional(11.0);
    let cy = rect.center().y;
    for (x, icon) in [(12.0, Icon::Eye), (36.0, Icon::Lock)] {
        icons::paint(
            ui,
            icon,
            Rect::from_center_size(egui::pos2(rect.left() + x, cy), Vec2::splat(12.0)),
            p.text_faint,
        );
    }
    painter.text(
        egui::pos2(rect.left() + 76.0, cy),
        Align2::RIGHT_CENTER,
        "#",
        small.clone(),
        p.text_faint,
    );
    painter.text(
        egui::pos2(rect.left() + 108.0, cy),
        Align2::LEFT_CENTER,
        "Layer name",
        small.clone(),
        p.text_faint,
    );
    painter.text(
        egui::pos2(rect.right() - 8.0, cy),
        Align2::RIGHT_CENTER,
        "Type",
        small,
        p.text_faint,
    );
}

impl TabViewer for Panels<'_> {
    type Tab = Panel;

    fn id(&mut self, tab: &mut Panel) -> egui::Id {
        egui::Id::unique(*tab)
    }

    fn title(&mut self, tab: &mut Panel) -> egui::WidgetText {
        egui::RichText::new(tab.title())
            .font(FontId::new(12.0, FontFamily::Name(theme::MEDIUM.into())))
            .into()
    }

    fn is_closeable(&self, _tab: &Panel) -> bool {
        false
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Panel) {
        match (*tab, self.session) {
            (Panel::Project, None) => widgets::empty(
                ui,
                Icon::Folder,
                "No project open",
                "Start with  mish --open project.mish",
            ),
            (Panel::Project, Some(s)) if s.doc.project().items.is_empty() => {
                widgets::empty(ui, Icon::Folder, "The project is empty", "")
            }
            (Panel::Project, Some(s)) => {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let mut row = 0;
                        item_tree(ui, s.doc.project(), None, 0, self.active_comp, &mut row);
                    });
            }
            (Panel::Composition, s) => {
                let comp = s.and_then(|s| {
                    let p = s.doc.project();
                    let id = (*self.active_comp)?;
                    Some((p.items.get(&id)?.name.clone(), p.comp(id)?.settings.clone()))
                });
                match comp {
                    Some((name, cs)) => {
                        let rate = cs.frame_rate.as_f64();
                        let hint = format!(
                            "{}×{}  ·  {}  ·  {}",
                            cs.width,
                            cs.height,
                            fps(rate),
                            timecode(cs.duration_frames(), rate)
                        );
                        widgets::empty(ui, Icon::Comp, &name, &hint);
                    }
                    None if s.is_none() => widgets::empty(ui, Icon::Comp, "No project open", ""),
                    None => widgets::empty(
                        ui,
                        Icon::Comp,
                        "No composition selected",
                        "Choose one in the Project panel",
                    ),
                }
            }
            (Panel::Timeline, Some(s)) => {
                let p = s.doc.project();
                match self.active_comp.and_then(|id| p.comp(id)) {
                    Some(c) if !c.order.is_empty() => {
                        let comp = self.active_comp.unwrap_or(Id(0));
                        timeline_header(ui);
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing = Vec2::ZERO;
                                for (n, (id, l)) in c.layers_in_order().enumerate() {
                                    let at = mish_core::LayerRef { comp, layer: id };
                                    self.layer_row(ui, n, at, l);
                                }
                            });
                    }
                    Some(_) => widgets::empty(ui, Icon::Layers, "No layers", ""),
                    None => widgets::empty(
                        ui,
                        Icon::Layers,
                        "No composition selected",
                        "Choose one in the Project panel",
                    ),
                }
            }
            (Panel::Timeline, None) => widgets::empty(ui, Icon::Layers, "No project open", ""),
            (Panel::EffectControls, _) => {
                widgets::empty(ui, Icon::Sliders, "No layer selected", "")
            }
        }
    }
}

impl Panels<'_> {
    /// One layer: switches, number, kind, name. The switches issue commands.
    fn layer_row(
        &mut self,
        ui: &mut egui::Ui,
        n: usize,
        at: mish_core::LayerRef,
        l: &mish_core::Layer,
    ) {
        let p = widgets::palette(ui);
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, ROW), egui::Sense::hover());
        if !n.is_multiple_of(2) {
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, p.row_alt);
        }
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        child.spacing_mut().item_spacing = Vec2::ZERO;
        let dim = !l.switches.visible;
        for (switch, on, on_icon, off_icon, tip) in [
            (
                Switch::Visible,
                l.switches.visible,
                Icon::Eye,
                Icon::EyeOff,
                "Video",
            ),
            (
                Switch::Lock,
                l.switches.lock,
                Icon::Lock,
                Icon::Unlock,
                "Lock",
            ),
        ] {
            let r = widgets::switch(&mut child, on_icon, off_icon, on, tip);
            if r.clicked() {
                self.pending.push(mish_core::Command::SetSwitch {
                    at,
                    switch,
                    on: !on,
                });
            }
        }
        let painter = ui.painter();
        let cy = rect.center().y;
        painter.text(
            egui::pos2(rect.left() + 76.0, cy),
            Align2::RIGHT_CENTER,
            format!("{}", n + 1),
            FontId::monospace(12.0),
            p.text_dim,
        );
        let lead = Rect::from_center_size(egui::pos2(rect.left() + 92.0, cy), Vec2::splat(16.0));
        match kind_lead(&l.kind) {
            Lead::Icon(icon) => icons::paint(ui, icon, lead, p.text_dim),
            Lead::Swatch(c) => {
                let r = lead.shrink(2.5);
                painter.rect_filled(r, CornerRadius::same(2), c);
                painter.rect_stroke(
                    r,
                    CornerRadius::same(2),
                    Stroke::new(1.0, egui::Color32::from_white_alpha(40)),
                    egui::StrokeKind::Inside,
                );
            }
        }
        let text = if dim { p.text_faint } else { p.text };
        painter
            .with_clip_rect(rect.with_max_x(rect.right() - 96.0))
            .text(
                egui::pos2(rect.left() + 108.0, cy),
                Align2::LEFT_CENTER,
                &l.name,
                FontId::proportional(13.0),
                text,
            );
        painter.text(
            egui::pos2(rect.right() - 8.0, cy),
            Align2::RIGHT_CENTER,
            kind_label(&l.kind),
            FontId::proportional(11.0),
            p.text_dim,
        );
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
    /// The theme on screen.
    theme: Theme,
    /// The theme in the settings file; changed only from the View menu, so `--theme` does
    /// not overwrite the user's choice.
    stored_theme: Theme,
}

impl MishApp {
    fn new(
        session: Option<Session>,
        adapter: String,
        screenshot: Option<PathBuf>,
        theme: Theme,
        stored_theme: Theme,
    ) -> Self {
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
        let [center, _left] = surface.split_left(NodeIndex::root(), 0.22, vec![Panel::Project]);
        let [center, _bottom] = surface.split_below(center, 0.6, vec![Panel::Timeline]);
        let [_center, _right] = surface.split_right(center, 0.72, vec![Panel::EffectControls]);
        MishApp {
            dock,
            session,
            active_comp,
            adapter,
            screenshot,
            shot_rx: None,
            frames: 0,
            logo: None,
            theme,
            stored_theme,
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

    /// Brand, menus, the open file and the undo, redo and save buttons.
    fn title_bar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let p = self.theme.palette();
        let logo = self.logo.get_or_insert_with(|| load_logo(&ctx)).clone();
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.add(egui::Image::new(&logo).fit_to_exact_size(Vec2::splat(20.0)));
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new("MISH Effects")
                    .font(FontId::new(13.0, FontFamily::Name(theme::SEMIBOLD.into())))
                    .color(p.text),
            );
            ui.add_space(12.0);
            egui::MenuBar::new().ui(ui, |ui| {
                if let Some(s) = &mut self.session {
                    ui.menu_button("File", |ui| {
                        let save = shortcut_text(ui, egui::Key::S, false);
                        if ui
                            .add(egui::Button::new("Save").shortcut_text(save))
                            .clicked()
                        {
                            s.save();
                            ui.close();
                        }
                    });
                    ui.menu_button("Edit", |ui| {
                        let undo = s.doc.undo_label().map(|l| format!("Undo {l}"));
                        let undo_keys = shortcut_text(ui, egui::Key::Z, false);
                        if ui
                            .add_enabled(
                                undo.is_some(),
                                egui::Button::new(undo.unwrap_or("Undo".into()))
                                    .shortcut_text(undo_keys),
                            )
                            .clicked()
                        {
                            s.undo();
                            ui.close();
                        }
                        let redo = s.doc.redo_label().map(|l| format!("Redo {l}"));
                        let redo_keys = shortcut_text(ui, egui::Key::Z, true);
                        if ui
                            .add_enabled(
                                redo.is_some(),
                                egui::Button::new(redo.unwrap_or("Redo".into()))
                                    .shortcut_text(redo_keys),
                            )
                            .clicked()
                        {
                            s.redo();
                            ui.close();
                        }
                    });
                }
                ui.menu_button("View", |ui| {
                    ui.menu_button("Theme", |ui| {
                        for t in Theme::ALL {
                            if ui.radio(self.theme == t, t.name()).clicked() {
                                self.theme = t;
                                self.stored_theme = t;
                                theme::apply(ui.ctx(), t);
                                ui.close();
                            }
                        }
                    });
                });
                if let Some(s) = &self.session {
                    ui.add_space(12.0);
                    let (r, _) = ui.allocate_exact_size(Vec2::new(1.0, 16.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, CornerRadius::ZERO, p.line);
                    ui.add_space(12.0);
                    let name = s
                        .path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned())
                        .unwrap_or_default();
                    ui.label(egui::RichText::new(name).color(p.text_dim))
                        .on_hover_text(s.path.display().to_string());
                    if s.is_dirty() {
                        let (r, _) =
                            ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
                        ui.painter().circle_filled(r.center(), 3.0, LEMON);
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    let Some(s) = &mut self.session else { return };
                    let save_tip = format!("Save  {}", shortcut_text(ui, egui::Key::S, false));
                    if widgets::icon_button(ui, Icon::Save, &save_tip, s.is_dirty()).clicked() {
                        s.save();
                    }
                    let redo_tip = match s.doc.redo_label() {
                        Some(l) => format!("Redo {l}  {}", shortcut_text(ui, egui::Key::Z, true)),
                        None => "Nothing to redo".to_owned(),
                    };
                    if widgets::icon_button(ui, Icon::Redo, &redo_tip, s.doc.redo_label().is_some())
                        .clicked()
                    {
                        s.redo();
                    }
                    let undo_tip = match s.doc.undo_label() {
                        Some(l) => format!("Undo {l}  {}", shortcut_text(ui, egui::Key::Z, false)),
                        None => "Nothing to undo".to_owned(),
                    };
                    if widgets::icon_button(ui, Icon::Undo, &undo_tip, s.doc.undo_label().is_some())
                        .clicked()
                    {
                        s.undo();
                    }
                });
            });
        });
    }

    fn status_bar(&self, ui: &mut egui::Ui) {
        let p = self.theme.palette();
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let software = self.adapter.starts_with("software");
            let (icon, color) = if software {
                (Icon::Warning, theme::WARN)
            } else {
                (Icon::Gpu, p.text_faint)
            };
            let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
            icons::paint(ui, icon, r, color);
            ui.label(
                egui::RichText::new(&self.adapter)
                    .size(11.0)
                    .color(if software { theme::WARN } else { p.text_dim }),
            );
            if let Some(s) = self.session.as_ref().filter(|s| !s.status.is_empty()) {
                ui.add_space(8.0);
                ui.label(egui::RichText::new(&s.status).size(11.0).color(p.text));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.label(
                    egui::RichText::new(concat!("v", env!("CARGO_PKG_VERSION"), "  pre-alpha"))
                        .size(11.0)
                        .color(p.text_faint),
                );
            });
        });
    }
}

/// `⌘S`, `Ctrl+S`, `⇧⌘Z` as the platform writes them.
fn shortcut_text(ui: &egui::Ui, key: egui::Key, shift: bool) -> String {
    let mut m = egui::Modifiers::COMMAND;
    if shift {
        m |= egui::Modifiers::SHIFT;
    }
    ui.ctx()
        .format_shortcut(&egui::KeyboardShortcut::new(m, key))
}

impl eframe::App for MishApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.shortcuts(&ctx);
        let p = self.theme.palette();
        let bar = |bottom: bool| {
            Frame::new()
                .fill(p.base)
                .inner_margin(Margin::symmetric(10, 0))
                .stroke(Stroke::NONE)
                .outer_margin(if bottom {
                    Margin {
                        top: 1,
                        ..Margin::ZERO
                    }
                } else {
                    Margin {
                        bottom: 1,
                        ..Margin::ZERO
                    }
                })
        };
        egui::Panel::top("title")
            .exact_size(40.0)
            .frame(bar(false))
            .show_separator_line(false)
            .show(ui, |ui| self.title_bar(ui));
        egui::Panel::bottom("status")
            .exact_size(24.0)
            .frame(bar(true))
            .show_separator_line(false)
            .show(ui, |ui| self.status_bar(ui));
        let mut viewer = Panels {
            session: self.session.as_ref(),
            active_comp: &mut self.active_comp,
            pending: Vec::new(),
        };
        DockArea::new(&mut self.dock)
            .style(theme::dock_style(&ctx, self.theme))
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

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        self.theme.palette().base.to_normalized_gamma_f32()
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if self.screenshot.is_none() {
            storage.set_string(THEME_KEY, self.stored_theme.key().to_owned());
        }
    }

    /// Only the settings above are kept, not egui's internal state.
    fn persist_egui_memory(&self) -> bool {
        false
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frame_rates_and_durations() {
        assert_eq!(fps(24.0), "24 fps");
        assert_eq!(fps(30000.0 / 1001.0), "29.97 fps");
        assert_eq!(timecode(240, 24.0), "0:00:10:00");
        assert_eq!(timecode(86_413, 24.0), "1:00:00:13");
        assert_eq!(timecode(300, 30000.0 / 1001.0), "0:00:10:00");
    }
}
