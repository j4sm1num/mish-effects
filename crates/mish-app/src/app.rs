// SPDX-License-Identifier: GPL-3.0-only
//! The application window: menu bar, dock with the panels, status bar, dialogs, and the
//! keyboard dispatch that turns key presses into actions.

use crate::actions::{Action, Keymap};
use crate::dialogs::{self, Dialog, Outcome};
use crate::i18n::{self, Lang, command_label, tr, trf};
use crate::icons::{self, Icon};
use crate::panels::{Panel, Panels};
use crate::session::Session;
use crate::settings::Settings;
use crate::theme::{self, LEMON, Theme};
use crate::timeline::TimelineState;
use crate::viewer::{View, Viewer};
use crate::widgets;
use egui::{CornerRadius, FontFamily, FontId, Frame, Margin, Stroke, Vec2};
use egui_dock::{DockArea, DockState, NodeIndex};
use mish_core::Id;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc;

/// What the command line asked for.
#[derive(Default)]
pub struct Launch {
    pub session: Option<Session>,
    /// The GPU line of the status bar.
    pub adapter: String,
    pub screenshot: Option<PathBuf>,
    /// `--theme`: for this run only, the settings keep the user's choice.
    pub theme: Option<Theme>,
    /// `--lang`: for this run only.
    pub lang: Option<Lang>,
    /// `--show`: open a window at start, for screenshots of it.
    pub show: Option<String>,
    /// `--comp`: the composition to show, by name.
    pub comp: Option<String>,
    /// `--frame`: its current frame.
    pub frame: Option<i64>,
    /// `--layer`: a layer to select and expand, by name.
    pub layer: Option<String>,
}

/// Windows `--show` can open.
pub const SHOWABLE: &[&str] = &["palette", "settings", "shortcuts", "welcome"];

pub struct MishApp {
    dock: DockState<Panel>,
    session: Option<Session>,
    active_comp: Option<Id>,
    adapter: String,
    screenshot: Option<PathBuf>,
    shot_rx: Option<mpsc::Receiver<std::sync::Arc<egui::ColorImage>>>,
    frames: u32,
    logo: Option<egui::TextureHandle>,
    settings: Settings,
    /// Settings as last applied, to notice what a dialog changed.
    applied: Option<Settings>,
    theme_override: Option<Theme>,
    lang_override: Option<Lang>,
    keymap: Keymap,
    dialog: Dialog,
    /// Renders compositions for the Composition panel; `None` without a GPU renderer.
    viewer: Option<Viewer>,
    /// Zoom and pan of each composition's view.
    views: HashMap<Id, View>,
    /// The current frame of each composition.
    times: HashMap<Id, i64>,
    /// Timeline view and selection of each composition.
    timelines: HashMap<Id, TimelineState>,
    /// Why footage cannot be shown, when the media helper is missing.
    media_problem: Option<String>,
    /// Screen pixels per point, as of the last frame.
    ppp: f32,
}

impl MishApp {
    pub fn new(cc: &eframe::CreationContext<'_>, launch: Launch) -> MishApp {
        theme::install_fonts(&cc.egui_ctx);
        // Interface scale is a setting with its own control; egui's built-in Cmd+Plus zoom
        // would change it behind the settings' back.
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        // Screenshots are reproducible: no stored settings are read or written.
        let settings = match cc.storage.filter(|_| launch.screenshot.is_none()) {
            Some(s) => Settings::load(s),
            None => Settings {
                welcomed: true,
                ..Settings::default()
            },
        };
        let keymap = Keymap::with_overrides(&settings.shortcuts);
        let active_comp = launch.session.as_ref().and_then(|s| {
            let p = s.doc.project();
            let named = launch.comp.as_ref().and_then(|name| {
                p.comps()
                    .find(|(id, _, _)| p.items.get(id).is_some_and(|i| &i.name == name))
                    .map(|(id, _, _)| id)
            });
            named.or_else(|| {
                p.comps()
                    .max_by_key(|(id, _, c)| (c.layers.len(), std::cmp::Reverse(*id)))
                    .map(|(id, _, _)| id)
            })
        });
        let mut timelines: HashMap<Id, TimelineState> = HashMap::new();
        if let (Some(id), Some(name), Some(s)) = (active_comp, &launch.layer, &launch.session)
            && let Some(c) = s.doc.project().comp(id)
            && let Some((lid, _)) = c.layers.iter().find(|(_, l)| &l.name == name)
        {
            let st = timelines.entry(id).or_default();
            st.selected.insert(*lid);
            st.expanded.insert(*lid);
        }
        let mut times = HashMap::new();
        if let (Some(id), Some(f)) = (active_comp, launch.frame) {
            times.insert(id, f);
        }
        // Start on the composition with the most layers (the first one on a tie).
        let mut dock = DockState::new(vec![Panel::Composition]);
        let surface = dock.main_surface_mut();
        let [center, _left] = surface.split_left(NodeIndex::root(), 0.22, vec![Panel::Project]);
        let [center, _bottom] = surface.split_below(center, 0.6, vec![Panel::Timeline]);
        let [_center, _right] =
            surface.split_right(center, 0.72, vec![Panel::Properties, Panel::EffectControls]);
        let dialog = match launch.show.as_deref() {
            Some("palette") => Dialog::Palette(Default::default()),
            Some("settings") => Dialog::Settings,
            Some("shortcuts") => Dialog::Shortcuts(Default::default()),
            Some("welcome") => Dialog::Welcome,
            _ if settings.welcomed => Dialog::None,
            _ => Dialog::Welcome,
        };
        let mut media_problem = None;
        let viewer = cc.wgpu_render_state.clone().map(|rs| {
            let media = match mish_media::client::MediaClient::new() {
                Ok(c) => Some(mish_render::FootageMedia::new(c)),
                Err(e) => {
                    media_problem = Some(e.to_string());
                    None
                }
            };
            Viewer::new(cc.egui_ctx.clone(), rs, media)
        });
        let mut app = MishApp {
            dock,
            session: launch.session,
            active_comp,
            adapter: launch.adapter,
            screenshot: launch.screenshot,
            shot_rx: None,
            frames: 0,
            logo: None,
            settings,
            applied: None,
            theme_override: launch.theme,
            lang_override: launch.lang,
            keymap,
            dialog,
            viewer,
            views: HashMap::new(),
            times,
            timelines,
            media_problem,
            ppp: cc.egui_ctx.pixels_per_point(),
        };
        app.apply_settings(&cc.egui_ctx);
        app
    }

    /// The active composition's timeline scroll and current frame, for tests.
    #[cfg(test)]
    pub fn timeline_probe(&self) -> Option<(f32, i64)> {
        let id = self.active_comp?;
        Some((
            self.timelines.get(&id)?.scroll,
            self.times.get(&id).copied().unwrap_or(0),
        ))
    }

    fn theme(&self) -> Theme {
        self.theme_override.unwrap_or(self.settings.theme)
    }

    /// Bring language, theme, scale and shortcuts in line with the settings.
    fn apply_settings(&mut self, ctx: &egui::Context) {
        let old = self.applied.take();
        let s = &self.settings;
        if old.as_ref().is_some_and(|o| o.theme != s.theme) {
            // Choosing a theme in the settings ends a `--theme` override.
            self.theme_override = None;
        }
        if old.as_ref().is_some_and(|o| o.language != s.language) {
            self.lang_override = None;
        }
        i18n::set_lang(self.lang_override.unwrap_or_else(|| s.effective_language()));
        theme::apply(ctx, self.theme_override.unwrap_or(s.theme));
        if old.as_ref().is_none_or(|o| o.scale != s.scale) {
            ctx.set_zoom_factor(s.scale);
        }
        if old.as_ref().is_some_and(|o| o.shortcuts != s.shortcuts) {
            self.keymap = Keymap::with_overrides(&s.shortcuts);
        }
        self.applied = Some(self.settings.clone());
    }

    fn run(&mut self, a: Action) {
        match a {
            Action::Save => {
                if let Some(s) = &mut self.session {
                    s.save();
                }
            }
            Action::Undo => {
                if let Some(s) = &mut self.session {
                    s.undo();
                }
            }
            Action::Redo => {
                if let Some(s) = &mut self.session {
                    s.redo();
                }
            }
            Action::Settings => self.dialog = Dialog::Settings,
            Action::Palette => self.dialog = Dialog::Palette(Default::default()),
            Action::Shortcuts => self.dialog = Dialog::Shortcuts(Default::default()),
            Action::ZoomIn | Action::ZoomOut | Action::ZoomFit | Action::Zoom100 => {
                self.zoom(a);
            }
            Action::Delete => self.delete_selection(),
            Action::SelectAll | Action::Deselect => {
                let Some((id, _, _)) = self.comp_info() else {
                    return;
                };
                let all: Vec<Id> = self
                    .session
                    .as_ref()
                    .and_then(|s| s.doc.project().comp(id))
                    .map(|c| c.order.iter().copied().collect())
                    .unwrap_or_default();
                let st = self.timelines.entry(id).or_default();
                st.keys.clear();
                st.selected = if a == Action::SelectAll {
                    all.into_iter().collect()
                } else {
                    Default::default()
                };
            }
            Action::PrevFrame
            | Action::NextFrame
            | Action::Back10
            | Action::Forward10
            | Action::FirstFrame
            | Action::LastFrame => self.step_time(a),
        }
    }

    /// The active composition: its id, size in pixels and length in frames.
    fn comp_info(&self) -> Option<(Id, [u32; 2], i64)> {
        let id = self.active_comp?;
        let c = self.session.as_ref()?.doc.project().comp(id)?;
        Some((
            id,
            [c.settings.width, c.settings.height],
            c.settings.duration_frames(),
        ))
    }

    fn zoom(&mut self, a: Action) {
        let Some((id, size, _)) = self.comp_info() else {
            return;
        };
        let ppp = self.ppp;
        let v = self.views.entry(id).or_default();
        let current = v.zoom_of(size, v.panel, ppp);
        match a {
            Action::ZoomFit => {
                *v = View {
                    panel: v.panel,
                    ..View::default()
                }
            }
            Action::Zoom100 => v.zoom_at(current, 1.0, egui::Vec2::ZERO, ppp),
            _ => {
                let to = v.step(current, a == Action::ZoomIn);
                v.zoom_at(current, to, egui::Vec2::ZERO, ppp);
            }
        }
    }

    /// Delete the selected keyframes, or else the selected layers, as one undo step.
    fn delete_selection(&mut self) {
        let Some((id, _, _)) = self.comp_info() else {
            return;
        };
        let Some(s) = &mut self.session else {
            return;
        };
        let st = self.timelines.entry(id).or_default();
        let at = |layer| mish_core::LayerRef { comp: id, layer };
        let (label, commands): (&str, Vec<mish_core::Command>) = if !st.keys.is_empty() {
            (
                "cmd-delete-keyframe",
                st.keys
                    .iter()
                    .map(|k| mish_core::Command::RemoveKey {
                        at: at(k.layer),
                        path: k.path.clone(),
                        time: k.time,
                    })
                    .collect(),
            )
        } else {
            (
                "cmd-delete-layer",
                st.selected
                    .iter()
                    .map(|l| mish_core::Command::RemoveLayer { at: at(*l) })
                    .collect(),
            )
        };
        if commands.is_empty() {
            return;
        }
        s.apply_in(
            mish_core::Command::Batch {
                label: label.into(),
                commands,
            },
            None,
        );
        st.keys.clear();
        st.selected.clear();
    }

    fn step_time(&mut self, a: Action) {
        let Some((id, _, len)) = self.comp_info() else {
            return;
        };
        let last = (len - 1).max(0);
        let t = self.times.entry(id).or_insert(0);
        *t = match a {
            Action::PrevFrame => *t - 1,
            Action::NextFrame => *t + 1,
            Action::Back10 => *t - 10,
            Action::Forward10 => *t + 10,
            Action::FirstFrame => 0,
            _ => last,
        }
        .clamp(0, last);
    }

    /// Whether an action can run now; menus grey out the others.
    fn enabled(&self, a: Action) -> bool {
        let s = self.session.as_ref();
        match a {
            Action::Save => s.is_some(),
            Action::Undo => s.is_some_and(|s| s.doc.can_undo()),
            Action::Redo => s.is_some_and(|s| s.doc.can_redo()),
            Action::Settings | Action::Palette | Action::Shortcuts => true,
            Action::Delete => self
                .active_comp
                .and_then(|id| self.timelines.get(&id))
                .is_some_and(|t| !t.selected.is_empty() || !t.keys.is_empty()),
            Action::SelectAll | Action::Deselect => self.comp_info().is_some(),
            Action::ZoomIn
            | Action::ZoomOut
            | Action::ZoomFit
            | Action::Zoom100
            | Action::PrevFrame
            | Action::NextFrame
            | Action::Back10
            | Action::Forward10
            | Action::FirstFrame
            | Action::LastFrame => self.comp_info().is_some(),
        }
    }

    /// The menu or tooltip text of an action, with the step it would undo or redo.
    fn action_text(&self, a: Action) -> String {
        let doc = self.session.as_ref().map(|s| &s.doc);
        match a {
            Action::Undo => match doc.and_then(|d| d.undo_label()) {
                Some(l) => trf("action-undo-what", &[("what", command_label(l).into())]),
                None => tr(a.label_key()).to_owned(),
            },
            Action::Redo => match doc.and_then(|d| d.redo_label()) {
                Some(l) => trf("action-redo-what", &[("what", command_label(l).into())]),
                None => tr(a.label_key()).to_owned(),
            },
            Action::Settings | Action::Palette | Action::Shortcuts => {
                format!("{}…", tr(a.label_key()))
            }
            _ => tr(a.label_key()).to_owned(),
        }
    }

    /// One menu entry for an action. Returns the action if it was clicked.
    fn menu_item(&self, ui: &mut egui::Ui, a: Action) -> Option<Action> {
        let r = widgets::menu_item(
            ui,
            &self.action_text(a),
            self.keymap.first(a),
            self.enabled(a),
        );
        r.clicked().then(|| {
            ui.close();
            a
        })
    }

    fn keyboard(&mut self, ctx: &egui::Context) {
        if self.dialog.captures_keys() {
            return;
        }
        let typing = ctx.egui_wants_keyboard_input();
        let fired = ctx.input_mut(|i| self.keymap.take_triggered(i, typing));
        for a in fired {
            // In a dialog only the shortcut that opened it works, and closes it again.
            if self.dialog.is_open() {
                let same = matches!(
                    (&self.dialog, a),
                    (Dialog::Palette(_), Action::Palette)
                        | (Dialog::Settings, Action::Settings)
                        | (Dialog::Shortcuts(_), Action::Shortcuts)
                );
                if same {
                    self.dialog = Dialog::None;
                }
                continue;
            }
            if self.enabled(a) {
                self.run(a);
            }
        }
    }

    fn dialogs(&mut self, ctx: &egui::Context) {
        let outcome = match &mut self.dialog {
            Dialog::None => return,
            Dialog::Palette(st) => dialogs::palette(ctx, st, &self.keymap),
            Dialog::Settings => dialogs::settings(ctx, &mut self.settings),
            Dialog::Shortcuts(st) => {
                let o = dialogs::shortcuts(ctx, st, &mut self.keymap);
                self.settings.shortcuts = self.keymap.overrides();
                o
            }
            Dialog::Welcome => {
                let logo = self.logo(ctx);
                let o = dialogs::welcome(ctx, &mut self.settings, &logo);
                if o == Outcome::Close {
                    self.settings.welcomed = true;
                }
                o
            }
        };
        match outcome {
            Outcome::Stay => {}
            Outcome::Close => self.dialog = Dialog::None,
            Outcome::Open(d) => self.dialog = d,
            Outcome::Run(a) => {
                self.dialog = Dialog::None;
                if self.enabled(a) {
                    self.run(a);
                }
            }
        }
        if self.applied.as_ref() != Some(&self.settings) {
            self.apply_settings(ctx);
        }
    }

    fn logo(&mut self, ctx: &egui::Context) -> egui::TextureHandle {
        self.logo.get_or_insert_with(|| load_logo(ctx)).clone()
    }

    /// Screenshot mode: wait a few frames for layout to settle, capture, save, quit.
    fn drive_screenshot(&mut self, ctx: &egui::Context) {
        let Some(path) = self.screenshot.clone() else {
            return;
        };
        self.frames += 1;
        ctx.request_repaint();
        // Wait for the composition frame, but never forever.
        let rendering = self.viewer.as_ref().is_some_and(Viewer::busy) && self.frames < 600;
        if self.shot_rx.is_none() && self.frames >= 5 && !rendering {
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
        let p = self.theme().palette();
        let logo = self.logo(&ctx);
        let mut clicked = None;
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            ui.add(egui::Image::new(&logo).fit_to_exact_size(Vec2::splat(20.0)));
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(tr("app-name"))
                    .font(FontId::new(13.0, FontFamily::Name(theme::SEMIBOLD.into())))
                    .color(p.text),
            );
            ui.add_space(12.0);
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button(tr("menu-file"), |ui| {
                    clicked = clicked.or(self.menu_item(ui, Action::Save));
                });
                ui.menu_button(tr("menu-edit"), |ui| {
                    clicked = clicked.or(self.menu_item(ui, Action::Undo));
                    clicked = clicked.or(self.menu_item(ui, Action::Redo));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::Delete));
                    clicked = clicked.or(self.menu_item(ui, Action::SelectAll));
                    clicked = clicked.or(self.menu_item(ui, Action::Deselect));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::Settings));
                });
                ui.menu_button(tr("menu-view"), |ui| {
                    clicked = clicked.or(self.menu_item(ui, Action::Palette));
                    ui.separator();
                    ui.menu_button(tr("settings-theme"), |ui| {
                        for t in Theme::ALL {
                            if ui.radio(self.theme() == t, tr(t.name_key())).clicked() {
                                self.settings.theme = t;
                                ui.close();
                            }
                        }
                    });
                    ui.menu_button(tr("settings-language"), |ui| {
                        for l in Lang::ALL {
                            if ui.radio(i18n::lang() == l, l.native_name()).clicked() {
                                self.settings.language = Some(l);
                                ui.close();
                            }
                        }
                    });
                });
                ui.menu_button(tr("menu-help"), |ui| {
                    clicked = clicked.or(self.menu_item(ui, Action::Shortcuts));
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
                        let (r, resp) =
                            ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
                        ui.painter().circle_filled(r.center(), 3.0, LEMON);
                        resp.on_hover_text(tr("tip-unsaved"));
                    }
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if self.session.is_none() {
                        return;
                    }
                    for (a, icon) in [
                        (Action::Save, Icon::Save),
                        (Action::Redo, Icon::Redo),
                        (Action::Undo, Icon::Undo),
                    ] {
                        let enabled = self.enabled(a) && (a != Action::Save || self.is_dirty());
                        let tip = self.action_text(a);
                        let keys = self.keymap.first(a);
                        let r = widgets::icon_button_with(ui, icon, enabled, |ui| {
                            ui.horizontal(|ui| {
                                ui.label(&tip);
                                if let Some(c) = keys {
                                    ui.add_space(8.0);
                                    widgets::shortcut(ui, c, widgets::palette(ui).text_dim);
                                }
                            });
                        });
                        if r.clicked() {
                            clicked = Some(a);
                        }
                    }
                });
            });
        });
        if let Some(a) = clicked {
            self.run(a);
        }
    }

    fn is_dirty(&self) -> bool {
        self.session.as_ref().is_some_and(Session::is_dirty)
    }

    fn status_bar(&self, ui: &mut egui::Ui) {
        let p = self.theme().palette();
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let software = self.adapter.is_empty() || self.adapter.starts_with('!');
            let (icon, color) = if software {
                (Icon::Warning, theme::WARN)
            } else {
                (Icon::Gpu, p.text_faint)
            };
            let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
            icons::paint(ui, icon, r, color);
            let text = match self.adapter.strip_prefix('!') {
                // Rendering on the CPU is never silent (docs/ROADMAP.md, phase 2).
                Some(name) => trf("status-software-gpu", &[("adapter", name.into())]),
                None if self.adapter.is_empty() => tr("status-no-gpu").to_owned(),
                None => self.adapter.clone(),
            };
            ui.label(egui::RichText::new(text).size(11.0).color(if software {
                theme::WARN
            } else {
                p.text_dim
            }));
            if let Some(why) = &self.media_problem {
                ui.add_space(8.0);
                let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
                icons::paint(ui, Icon::Warning, r, theme::WARN);
                ui.label(
                    egui::RichText::new(tr("status-no-media"))
                        .size(11.0)
                        .color(theme::WARN),
                )
                .on_hover_text(why);
            }
            if let Some(s) = self.session.as_ref().filter(|s| !s.status.is_empty()) {
                ui.add_space(8.0);
                ui.label(egui::RichText::new(&s.status).size(11.0).color(p.text));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let version = trf(
                    "status-version",
                    &[("version", env!("CARGO_PKG_VERSION").into())],
                );
                ui.label(egui::RichText::new(version).size(11.0).color(p.text_faint));
            });
        });
    }
}

impl eframe::App for MishApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.ppp = ctx.pixels_per_point();
        if let Some(v) = &mut self.viewer {
            v.poll();
        }
        self.keyboard(&ctx);
        let p = self.theme().palette();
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
        let dock_style = theme::dock_style(&ctx, self.theme());
        let mut viewer = Panels {
            session: self.session.as_ref(),
            active_comp: &mut self.active_comp,
            pending: Vec::new(),
            viewer: self.viewer.as_mut(),
            views: &mut self.views,
            times: &mut self.times,
            timelines: &mut self.timelines,
        };
        DockArea::new(&mut self.dock)
            .style(dock_style)
            .show_close_buttons(false)
            .show_leaf_close_all_buttons(false)
            .show_leaf_collapse_buttons(false)
            .show_inside(ui, &mut viewer);
        let pending = std::mem::take(&mut viewer.pending);
        if let Some(s) = &mut self.session {
            for (cmd, gesture) in pending {
                s.apply_in(cmd, gesture);
            }
            s.flush_journal();
        }
        self.dialogs(&ctx);
        if self.applied.as_ref() != Some(&self.settings) {
            self.apply_settings(&ctx);
        }
        self.drive_screenshot(&ctx);
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        self.theme().palette().base.to_normalized_gamma_f32()
    }

    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        if self.screenshot.is_none() {
            self.settings.store(storage);
        }
    }

    /// Only the settings above are kept, not egui's internal state.
    fn persist_egui_memory(&self) -> bool {
        false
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
