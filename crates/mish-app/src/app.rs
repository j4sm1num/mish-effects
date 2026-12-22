// SPDX-License-Identifier: GPL-3.0-only
//! The application window: menu bar, dock with the panels, status bar, dialogs, and the
//! keyboard dispatch that turns key presses into actions.

use crate::actions::{Action, ClipboardKeys, Keymap};
use crate::dialogs::{self, After, Dialog, Outcome};
use crate::files::Jobs;
use crate::i18n::{self, Lang, command_label, tr, trf};
use crate::icons::{self, Icon};
use crate::panels::{Panel, Panels};
use crate::playback::Playback;
use crate::queue::Queue;
use crate::session::Session;
use crate::settings::Settings;
use crate::theme::{self, LEMON, Theme};
use crate::timeline::TimelineState;
use crate::updates::{self, Mode, Updates};
use crate::viewer::{View, Viewer};
use crate::widgets;
use crate::workspace::{Preset, Workspace, Workspaces};
use egui::{CornerRadius, FontFamily, FontId, Frame, Margin, Stroke, Vec2};
use egui_dock::{DockArea, DockState};
use mish_core::Id;
use mish_project::store::Store;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

/// What the command line asked for.
#[derive(Default)]
pub struct Launch {
    pub session: Option<Session>,
    /// The program's data folder, for earlier versions and projects never saved.
    pub store: Option<Store>,
    /// The project asked for is open in another window.
    pub in_use: Option<PathBuf>,
    /// The GPU line of the status bar.
    pub adapter: String,
    pub screenshot: Option<PathBuf>,
    /// `--theme`: for this run only, the settings keep the user's choice.
    pub theme: Option<Theme>,
    /// `--workspace`: the panels to start with.
    pub workspace: Option<Preset>,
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
    /// `--overlays`: viewer settings to start with, for screenshots of them.
    pub overlays: Vec<String>,
}

/// What `--overlays` can switch on.
pub const OVERLAYS: &[&str] = &["grid", "safe", "rulers", "checker", "alpha", "compare"];

/// Windows `--show` can open.
pub const SHOWABLE: &[&str] = &[
    "palette",
    "settings",
    "shortcuts",
    "welcome",
    "comp",
    "unsaved",
    "graph",
    "speed",
    "character",
    "paragraph",
    "info",
    "audio",
    "preview",
];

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
    /// Opening and importing in the background.
    jobs: Jobs,
    /// A message about files for the status bar (opening, import results).
    notice: Option<String>,
    /// The window may close: unsaved changes were dealt with.
    allow_close: bool,
    /// Counts projects opened in this window, so their frames are never mixed up.
    generation: u64,
    /// The item selected in the Project panel.
    project_selected: Option<Id>,
    ctx: egui::Context,
    playback: Option<Playback>,
    /// Project revision the playback was last given.
    played_revision: u64,
    queue: Queue,
    probe: crate::info::Probe,
    meter: crate::audio_panel::Meter,
    updates: Updates,
    /// The tab of each panel.
    tabs: HashMap<Panel, egui::Id>,
    /// What was last moved from the keyboard, and the undo step it moved in.
    nudge: Option<(arrange::Moved, mish_core::Gesture)>,
    clipboard: Option<arrange::Clipboard>,
    clipboard_keys: ClipboardKeys,
    waves: crate::waveforms::Waveforms,
    /// The unsaved changes are given up once the project is replaced or the window closes.
    abandon: bool,
    store: Option<Store>,
    /// What to do once the save under way has worked.
    after_save: Option<After>,
    /// Projects never saved, left behind by a killed program.
    left_behind: Vec<Session>,
    /// They are still to be shown to the user.
    offer_left: bool,
}

#[cfg(test)]
mod align_tests;
mod arrange;
#[cfg(test)]
mod arrange_tests;
#[cfg(test)]
mod film_tests;
#[cfg(test)]
mod flow_tests;
#[cfg(test)]
mod focus_tests;
#[cfg(test)]
mod handle_tests;
mod navigate;
mod nesting;
#[cfg(test)]
mod nesting_tests;
mod ops;
#[cfg(test)]
mod panel_tests;
#[cfg(test)]
mod reach_tests;
#[cfg(test)]
mod region_tests;
mod retime;
#[cfg(test)]
mod retime_tests;
#[cfg(test)]
mod safety_tests;
#[cfg(test)]
mod scenario;
#[cfg(test)]
mod split_tests;
#[cfg(test)]
mod text_tests;
#[cfg(test)]
mod update_tests;
#[cfg(test)]
mod viewer_tests;
#[cfg(test)]
mod workspace_tests;

impl MishApp {
    pub fn new(cc: &eframe::CreationContext<'_>, launch: Launch) -> MishApp {
        theme::install_fonts(&cc.egui_ctx);
        // Interface scale is a setting with its own control; egui's built-in Cmd+Plus zoom
        // would change it behind the settings' back.
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        // A screenshot shows the finished state, not windows halfway through fading in.
        if launch.screenshot.is_some() {
            cc.egui_ctx.all_styles_mut(|s| s.animation_time = 0.0);
        }
        // Screenshots are reproducible: no stored settings are read or written.
        let settings = match cc.storage.filter(|_| launch.screenshot.is_none()) {
            Some(s) => Settings::load(s),
            None => Settings {
                welcomed: true,
                updates: Some(Mode::Manual),
                ..Settings::default()
            },
        };
        // The language first: windows opened from the command line use it.
        i18n::set_lang(launch.lang.unwrap_or_else(|| settings.effective_language()));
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
        // `--show graph` or `speed`: the timeline as the value or speed graph.
        if let (Some(id), Some(show @ ("graph" | "speed"))) = (active_comp, launch.show.as_deref())
        {
            let st = timelines.entry(id).or_default();
            st.graph.on = true;
            st.graph.speed = show == "speed";
        }
        let mut times = HashMap::new();
        if let (Some(id), Some(f)) = (active_comp, launch.frame) {
            times.insert(id, f);
        }
        let mut views: HashMap<Id, View> = HashMap::new();
        if let Some(id) = active_comp {
            let v = views.entry(id).or_default();
            for o in &launch.overlays {
                match o.as_str() {
                    "grid" => v.grid = true,
                    "safe" => v.safe = true,
                    "rulers" => v.rulers = true,
                    "checker" => v.transparent = true,
                    "alpha" => v.look.channel = mish_render::Channel::Alpha,
                    "compare" => v.compare = Some(0.5),
                    _ => {}
                }
            }
        }
        // Start on the composition with the most layers (the first one on a tie).
        let mut layout = match &launch.workspace {
            Some(p) => p.workspace(),
            None => settings.workspaces.open(),
        };
        // `--show` with a panel's name brings it to the front.
        let shown = launch
            .show
            .as_deref()
            .filter(|s| SHOWABLE.contains(s))
            .and_then(Panel::from_id);
        if let Some(p) = shown {
            layout.reveal(p);
        }
        let dock = layout.to_dock();
        let dialog = match launch.show.as_deref() {
            Some("palette") => Dialog::Palette(Default::default()),
            Some("settings") => Dialog::Settings,
            Some("shortcuts") => Dialog::Shortcuts(Default::default()),
            Some("welcome") => Dialog::Welcome,
            Some("comp") => Dialog::Comp(dialogs::CompForm::new(i18n::trf(
                "comp-default-name",
                &[("n", 1i64.into())],
            ))),
            Some("unsaved") => Dialog::Unsaved(After::Quit),
            Some("graph" | "speed") => Dialog::None,
            _ if shown.is_some() => Dialog::None,
            _ if launch.in_use.is_some() => Dialog::InUse(launch.in_use.unwrap_or_default()),
            _ if settings.answered() => Dialog::None,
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
            session: Some(
                launch
                    .session
                    .unwrap_or_else(|| Session::untitled_in(launch.store.clone())),
            ),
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
            views,
            times,
            timelines,
            media_problem,
            ppp: cc.egui_ctx.pixels_per_point(),
            jobs: Jobs::new(cc.egui_ctx.clone()),
            notice: None,
            allow_close: false,
            generation: 0,
            project_selected: None,
            ctx: cc.egui_ctx.clone(),
            playback: None,
            played_revision: 0,
            queue: Queue::new(cc.egui_ctx.clone()),
            probe: Default::default(),
            meter: Default::default(),
            updates: Updates::new(cc.egui_ctx.clone()),
            tabs: HashMap::new(),
            nudge: None,
            clipboard: None,
            clipboard_keys: ClipboardKeys::default(),
            waves: crate::waveforms::Waveforms::new(cc.egui_ctx.clone()),
            abandon: false,
            store: launch.store,
            after_save: None,
            left_behind: Vec::new(),
            offer_left: false,
        };
        app.apply_settings(&cc.egui_ctx);
        if let Some(store) = app.store.clone() {
            app.jobs.look_for_unsaved(store);
        }
        // Asked for by the user on the first run or in the settings.
        if app.settings.answered() && app.settings.updates == Some(Mode::AtStart) {
            app.updates.check();
        }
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
            Action::NewProject => self.leave(After::New),
            Action::OpenProject => self.open_dialog(),
            Action::Save => {
                self.save();
            }
            Action::SaveAs => {
                self.save_as();
            }
            Action::Versions => self.versions_dialog(),
            Action::Import => self.import_dialog(),
            Action::Export => self.export_dialog(),
            Action::NewComp => {
                self.dialog = Dialog::Comp(dialogs::CompForm::new(self.new_comp_name()));
            }
            Action::CompSettings => {
                if let Some(id) = self.active_comp {
                    self.comp_settings_dialog(id);
                }
            }
            Action::NewText | Action::NewSolid | Action::NewAdjustment | Action::NewNull => {
                self.new_layer(a);
            }
            Action::Precompose => self.precompose_dialog(),
            Action::StretchLayer => self.stretch_dialog(),
            Action::ReverseLayer
            | Action::TimeRemap
            | Action::FreezeFrame
            | Action::SeparatePosition
            | Action::AutoOrient => self.change_time(a),
            Action::KeyPathLinear | Action::KeyPathAuto | Action::KeyRoving => {
                self.change_path_keys(a);
            }
            Action::OpenLayer => self.open_layer(),
            Action::ReplaceSource => self.replace_source(),
            Action::LayerAbove | Action::LayerBelow => self.step_layer(a == Action::LayerBelow),
            Action::StartHere | Action::EndHere | Action::TrimStart | Action::TrimEnd => {
                self.retime(a);
            }
            Action::PrevKey | Action::NextKey => self.go_to_key(a == Action::NextKey),
            Action::KeysEarlier => self.nudge_keys(-1),
            Action::KeysLater => self.nudge_keys(1),
            Action::NextPanel | Action::PrevPanel => self.step_panel(a == Action::NextPanel),
            Action::KeyEase
            | Action::KeyEaseIn
            | Action::KeyEaseOut
            | Action::KeyEaseStrong
            | Action::KeyLinear
            | Action::KeyAuto
            | Action::KeyHold => self.interpolate(a),
            Action::GraphEditor => {
                if let Some(id) = self.active_comp {
                    let st = self.timelines.entry(id).or_default();
                    st.graph.on = !st.graph.on;
                }
            }
            Action::Grid
            | Action::SafeZones
            | Action::Rulers
            | Action::Region
            | Action::Transparency
            | Action::Compare => {
                if let Some(id) = self.active_comp {
                    crate::viewport::toggle(self.views.entry(id).or_default(), a);
                }
            }
            Action::Snapshot => {
                if let Some(v) = self.viewer.as_mut()
                    && !v.take_snapshot()
                {
                    self.notice = Some(tr("viewer-no-frame").to_owned());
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
            Action::WorkspaceStandard
            | Action::WorkspaceAnimation
            | Action::WorkspaceText
            | Action::WorkspaceReview => {
                if let Some(p) = a.preset() {
                    self.open_workspace(p.key());
                }
            }
            Action::WorkspaceReset => self.dock = self.settings.workspaces.reset().to_dock(),
            Action::WorkspaceSave => {
                let current = &self.settings.workspaces.current;
                let mut own = self.settings.workspaces.names();
                let name = own.find(|n| Workspaces::own_key(n) == *current);
                self.dialog = Dialog::Workspace(name.unwrap_or_default().to_owned());
            }
            Action::Settings => self.dialog = Dialog::Settings,
            Action::Palette => self.dialog = Dialog::Palette(Default::default()),
            Action::Shortcuts => self.dialog = Dialog::Shortcuts(Default::default()),
            Action::CheckUpdates => {
                self.updates.check();
                self.dialog = Dialog::Update;
            }
            Action::ZoomIn | Action::ZoomOut | Action::ZoomFit | Action::Zoom100 => {
                self.zoom(a);
            }
            Action::Cut => {
                if self.copy() {
                    self.delete_selection(true);
                }
            }
            Action::Copy => {
                self.copy();
            }
            Action::Paste => self.paste(),
            Action::Duplicate => self.duplicate(),
            Action::Delete => self.delete_selection(false),
            Action::RenameLayer => self.rename_layer(),
            Action::ToggleVideo
            | Action::ToggleSound
            | Action::ToggleSolo
            | Action::ToggleLock
            | Action::ToggleShy
            | Action::ToggleCollapse
            | Action::ToggleMotionBlur
            | Action::ToggleAdjustment
            | Action::ToggleGuide => self.toggle_switch(a),
            Action::CompMotionBlur => self.toggle_motion_blur(),
            Action::HideShy => {
                if let Some(id) = self.active_comp {
                    let st = self.timelines.entry(id).or_default();
                    st.hide_shy = !st.hide_shy;
                }
            }
            Action::LayerUp | Action::LayerDown | Action::LayerTop | Action::LayerBottom => {
                self.reorder(a);
            }
            Action::SplitLayer => self.split_layers(),
            Action::SelectAll | Action::Deselect => {
                let Some((id, _, _)) = self.comp_info() else {
                    return;
                };
                let st = self.timelines.entry(id).or_default();
                // Those in the list: nobody deletes what they do not see.
                let c = self.session.as_ref().and_then(|s| s.doc.project().comp(id));
                let rows = c.map(|c| crate::timeline::rows(c, st)).unwrap_or_default();
                let all: Vec<Id> = rows.into_iter().map(|r| r.layer).collect();
                st.keys.clear();
                st.props.clear();
                st.selected = if a == Action::SelectAll {
                    all.into_iter().collect()
                } else {
                    Default::default()
                };
            }
            Action::Mark | Action::MarkComp => self.mark(a == Action::MarkComp),
            Action::PrevMarker | Action::NextMarker => self.go_to_marker(a == Action::NextMarker),
            Action::WorkAreaStart
            | Action::WorkAreaEnd
            | Action::WorkAreaLayers
            | Action::WorkAreaWhole => self.set_work_area(a),
            Action::Play => self.toggle_play(),
            Action::PrevFrame
            | Action::NextFrame
            | Action::Back10
            | Action::Forward10
            | Action::FirstFrame
            | Action::LastFrame => {
                self.playback = None;
                self.step_time(a);
            }
        }
    }

    fn open_workspace(&mut self, key: &str) {
        let now = Workspace::of(&self.dock);
        self.dock = self.settings.workspaces.switch(key, now).to_dock();
    }

    /// Bring a panel to the front, or hide it.
    fn show_panel(&mut self, p: Panel, on: bool) {
        let mut w = Workspace::of(&self.dock);
        if on {
            w.reveal(p);
        } else {
            w.hide(p);
        }
        self.dock = w.to_dock();
    }

    /// Workspaces, and which panels are shown.
    fn window_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button(tr("menu-workspace"), |ui| {
            let current = self.settings.workspaces.current.clone();
            for p in Preset::ALL {
                if ui.radio(current == p.key(), tr(p.name_key())).clicked() {
                    self.open_workspace(p.key());
                    ui.close();
                }
            }
            let own: Vec<String> = self.settings.workspaces.names().map(Into::into).collect();
            if !own.is_empty() {
                ui.separator();
            }
            for name in &own {
                let key = Workspaces::own_key(name);
                if ui.radio(current == key, name).clicked() {
                    self.open_workspace(&key);
                    ui.close();
                }
            }
            ui.separator();
            for a in [Action::WorkspaceSave, Action::WorkspaceReset] {
                if self.menu_item(ui, a).is_some() {
                    self.run(a);
                }
            }
            if !own.is_empty() {
                ui.menu_button(tr("workspace-delete"), |ui| {
                    for name in &own {
                        if ui.button(name).clicked() {
                            if let Some(w) = self.settings.workspaces.delete(name) {
                                self.dock = w.to_dock();
                            }
                            ui.close();
                        }
                    }
                });
            }
        });
        for a in [Action::NextPanel, Action::PrevPanel] {
            if self.menu_item(ui, a).is_some() {
                self.run(a);
            }
        }
        ui.separator();
        let shown = Workspace::of(&self.dock);
        for p in Panel::ALL {
            let mut on = shown.has(p);
            if ui.checkbox(&mut on, tr(p.title_key())).clicked() {
                self.show_panel(p, on);
                ui.close();
            }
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
            Action::ZoomFit => v.fit(),
            Action::Zoom100 => v.zoom_at(current, 1.0, egui::Vec2::ZERO, ppp),
            _ => {
                let to = v.step(current, a == Action::ZoomIn);
                v.zoom_at(current, to, egui::Vec2::ZERO, ppp);
            }
        }
    }

    /// Cut the selected layers in two at the current frame; the parts after it are selected.
    fn split_layers(&mut self) {
        let (Some((id, _, _)), Some(s)) = (self.comp_info(), &mut self.session) else {
            return;
        };
        let p = s.doc.project();
        let Some(c) = p.comp(id) else { return };
        let frame = self.times.get(&id).copied().unwrap_or(0);
        let t = c.settings.frame_rate.frame_to_time(frame);
        let st = self.timelines.entry(id).or_default();
        let selected: Vec<Id> = st.selected.iter().copied().collect();
        let (commands, new) = match mish_anim::ops::split_layers(p, id, &selected, t) {
            Ok(cut) if !cut.1.is_empty() => cut,
            // The keys were pressed for something: say what is missing.
            _ => {
                self.notice = Some(tr("status-nothing-to-split").to_owned());
                return;
            }
        };
        s.apply_in(
            mish_core::Command::Batch {
                label: "cmd-split-layer".into(),
                commands,
            },
            None,
        );
        self.notice = None;
        st.choose(new);
    }

    /// Set the interpolation of the selected keyframes.
    fn interpolate(&mut self, a: Action) {
        use crate::timeline::{Interpolation, interpolation_command};
        let (Some(s), Some(id)) = (&mut self.session, self.active_comp) else {
            return;
        };
        let how = match a {
            Action::KeyEase => Interpolation::Ease,
            Action::KeyEaseIn => Interpolation::EaseIn,
            Action::KeyEaseOut => Interpolation::EaseOut,
            Action::KeyEaseStrong => Interpolation::EaseStrong,
            Action::KeyLinear => Interpolation::Linear,
            Action::KeyAuto => Interpolation::Auto,
            _ => Interpolation::Hold,
        };
        let Some(st) = self.timelines.get(&id) else {
            return;
        };
        let Some(c) = s.doc.project().comp(id) else {
            return;
        };
        if let Some(cmd) = interpolation_command(id, c, &st.keys, how) {
            s.apply_in(cmd, None);
        }
    }

    fn toggle_play(&mut self) {
        if self.playback.take().is_some() {
            return;
        }
        let (Some(s), Some(id)) = (&self.session, self.active_comp) else {
            return;
        };
        let p = s.doc.project();
        let Some(c) = p.comp(id) else {
            return;
        };
        let fr = c.settings.frame_rate;
        let from = fr.frame_to_time(self.times.get(&id).copied().unwrap_or(0));
        let opts = self.settings.preview;
        let range = opts.range.of(c.work_area, c.settings.duration, from);
        let pb = Playback::start(p, id, from, range, opts.sound);
        if let Some(why) = &pb.silent_because {
            self.notice = Some(trf("status-no-sound", &[("why", why.clone().into())]));
        }
        self.played_revision = s.doc.revision();
        self.playback = Some(pb);
    }

    /// Move the playhead with the sound; start over at the end of the work area.
    fn follow_playback(&mut self, ctx: &egui::Context) {
        let Some(pb) = &self.playback else {
            return;
        };
        let (Some(s), Some(id)) = (&self.session, self.active_comp) else {
            self.playback = None;
            return;
        };
        let Some(c) = s.doc.project().comp(id).filter(|_| id == pb.comp) else {
            self.playback = None;
            return;
        };
        let fr = c.settings.frame_rate;
        if s.doc.revision() != self.played_revision {
            pb.update(s.doc.project());
            self.played_revision = s.doc.revision();
        }
        let opts = self.settings.preview;
        let range = pb.range();
        match pb.now() {
            Some(Some(t)) => {
                self.times.insert(id, fr.time_to_frame(t));
                // Sound switched on or off: carry on from here.
                if pb.sound != opts.sound {
                    self.playback =
                        Some(Playback::start(s.doc.project(), id, t, range, opts.sound));
                }
            }
            Some(None) if opts.repeat => {
                self.playback = Some(Playback::start(
                    s.doc.project(),
                    id,
                    range[0],
                    range,
                    opts.sound,
                ));
            }
            // Played once: stay on the last frame.
            Some(None) => {
                let first = fr.time_to_frame(range[0]);
                let last = (fr.time_to_frame(range[1]) - 1).max(first);
                self.times.insert(id, last);
                self.playback = None;
            }
            None => {}
        }
        ctx.request_repaint();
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
            Action::Save | Action::SaveAs | Action::Import | Action::NewComp => s.is_some(),
            Action::Export => self.comp_info().is_some(),
            Action::Versions => {
                self.store.is_some()
                    && (!self.left_behind.is_empty() || s.is_some_and(|s| s.path.is_some()))
            }
            Action::NewProject | Action::OpenProject => !self.jobs.busy(),
            Action::CompSettings
            | Action::NewText
            | Action::NewSolid
            | Action::NewAdjustment
            | Action::NewNull => self.comp_info().is_some(),
            Action::Precompose => self.can_precompose(),
            Action::StretchLayer
            | Action::ReverseLayer
            | Action::TimeRemap
            | Action::FreezeFrame
            | Action::SeparatePosition
            | Action::AutoOrient => self.can_change_time(a),
            Action::KeyPathLinear | Action::KeyPathAuto | Action::KeyRoving => self.has_path_keys(),
            Action::OpenLayer => self.can_open_layer(),
            Action::ReplaceSource => self.can_replace(),
            Action::Undo => s.is_some_and(|s| s.doc.can_undo()),
            Action::Redo => s.is_some_and(|s| s.doc.can_redo()),
            Action::Settings
            | Action::Palette
            | Action::Shortcuts
            | Action::CheckUpdates
            | Action::WorkspaceStandard
            | Action::WorkspaceAnimation
            | Action::WorkspaceText
            | Action::WorkspaceReview
            | Action::WorkspaceReset
            | Action::WorkspaceSave => true,
            Action::Snapshot => self.viewer.is_some() && self.comp_info().is_some(),
            Action::Compare => self.viewer.as_ref().is_some_and(|v| v.snapshot().is_some()),
            Action::StartHere
            | Action::EndHere
            | Action::TrimStart
            | Action::TrimEnd
            | Action::Duplicate
            | Action::RenameLayer
            | Action::LayerUp
            | Action::LayerDown
            | Action::LayerTop
            | Action::LayerBottom => self.has_selection(false),
            Action::NextPanel | Action::PrevPanel => true,
            Action::ToggleVideo
            | Action::ToggleSound
            | Action::ToggleSolo
            | Action::ToggleLock
            | Action::ToggleShy
            | Action::ToggleCollapse
            | Action::ToggleMotionBlur
            | Action::ToggleAdjustment
            | Action::ToggleGuide => self.can_toggle(a),
            Action::WorkAreaLayers => self.has_selection(false),
            Action::Cut | Action::Copy | Action::Delete => self.has_selection(true),
            Action::Paste => self.can_paste(),
            Action::SelectAll | Action::Deselect | Action::SplitLayer => self.comp_info().is_some(),
            Action::KeyEase
            | Action::KeyEaseIn
            | Action::KeyEaseOut
            | Action::KeyEaseStrong
            | Action::KeyLinear
            | Action::KeyAuto
            | Action::KeysEarlier
            | Action::KeysLater
            | Action::KeyHold => self
                .active_comp
                .and_then(|id| self.timelines.get(&id))
                .is_some_and(|t| !t.keys.is_empty()),
            Action::ZoomIn
            | Action::ZoomOut
            | Action::ZoomFit
            | Action::Zoom100
            | Action::LayerAbove
            | Action::LayerBelow
            | Action::PrevKey
            | Action::NextKey
            | Action::GraphEditor
            | Action::HideShy
            | Action::CompMotionBlur
            | Action::Grid
            | Action::SafeZones
            | Action::Rulers
            | Action::Region
            | Action::Transparency
            | Action::Mark
            | Action::MarkComp
            | Action::PrevMarker
            | Action::NextMarker
            | Action::WorkAreaStart
            | Action::WorkAreaEnd
            | Action::WorkAreaWhole
            | Action::Play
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
            Action::Settings
            | Action::Palette
            | Action::Shortcuts
            | Action::CheckUpdates
            | Action::OpenProject
            | Action::SaveAs
            | Action::Versions
            | Action::Import
            | Action::Export
            | Action::NewComp
            | Action::WorkspaceSave
            | Action::Precompose
            | Action::StretchLayer
            | Action::CompSettings => format!("{}…", tr(a.label_key())),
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
        // Text that is edited or marked is what these keys are for.
        let marked = ctx
            .with_plugin(|s: &mut egui::text_selection::LabelSelectionState| s.has_selection())
            .unwrap_or(false);
        if !ctx.text_edit_focused() && !marked {
            ctx.input_mut(|i| self.clipboard_keys.restore(i));
        }
        if self.dialog.captures_keys() {
            return;
        }
        // Single keys belong to a text being typed, an open menu and a dialog; a control
        // that was gone to with Tab only takes Space.
        let typing =
            ctx.text_edit_focused() || egui::Popup::is_any_open(ctx) || self.dialog.is_open();
        let pressing = crate::focus::on_control(ctx);
        let fired = ctx.input_mut(|i| self.keymap.take_triggered(i, typing, pressing));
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
            Dialog::Unsaved(after) => {
                let after = after.clone();
                let name = self
                    .session
                    .as_ref()
                    .map(Session::title)
                    .unwrap_or_default();
                match dialogs::unsaved(ctx, &name) {
                    Outcome::Save => {
                        self.dialog = Dialog::None;
                        if self.save() {
                            self.after_save = Some(after);
                        }
                        return;
                    }
                    Outcome::Discard => {
                        self.dialog = Dialog::None;
                        self.abandon = true;
                        self.go(after);
                        return;
                    }
                    o => o,
                }
            }
            Dialog::InUse(path) => {
                let path = path.clone();
                let o = dialogs::in_use(ctx, &path);
                if o == Outcome::Accept {
                    self.dialog = Dialog::None;
                    self.leave(After::Copy {
                        source: path.clone(),
                        original: path,
                    });
                    return;
                }
                o
            }
            Dialog::Versions(st) => {
                let o = dialogs::versions(ctx, st, &self.left_behind);
                if let Some(choice) = st.choice.take() {
                    self.recover(choice);
                    return;
                }
                o
            }
            Dialog::Comp(form) => {
                let o = dialogs::comp(ctx, form);
                if o == Outcome::Accept {
                    let form = form.clone();
                    self.dialog = Dialog::None;
                    self.accept_comp(&form);
                    return;
                }
                o
            }
            Dialog::Precompose(form) => {
                let o = crate::precompose::dialog(ctx, form);
                if o == Outcome::Accept {
                    let form = form.clone();
                    self.dialog = Dialog::None;
                    self.accept_precompose(&form);
                    return;
                }
                o
            }
            Dialog::Stretch(form) => {
                let o = crate::stretch::dialog(ctx, form);
                if o == Outcome::Accept {
                    let form = form.clone();
                    self.dialog = Dialog::None;
                    self.accept_stretch(&form);
                    return;
                }
                o
            }
            Dialog::Workspace(name) => {
                let known = &self.settings.workspaces;
                let o = dialogs::workspace(ctx, name, |n| known.has_own(n));
                if o == Outcome::Accept {
                    let now = Workspace::of(&self.dock);
                    self.settings.workspaces.save_as(name.trim(), now);
                }
                o
            }
            Dialog::Welcome => {
                let logo = self.logo(ctx);
                let o = dialogs::welcome(ctx, &mut self.settings, &logo);
                if o == Outcome::Close {
                    self.settings.welcomed = true;
                    if self.settings.updates == Some(Mode::AtStart) {
                        self.updates.check();
                    }
                }
                o
            }
            Dialog::Update => {
                let o = dialogs::update(ctx, self.updates.state());
                if o == Outcome::Accept {
                    let page = self.updates.newer().map(|r| r.page.as_str());
                    ctx.open_url(egui::OpenUrl::new_tab(page.unwrap_or(updates::PAGE)));
                }
                o
            }
        };
        match outcome {
            Outcome::Stay => {}
            Outcome::Close | Outcome::Save | Outcome::Discard | Outcome::Accept => {
                self.dialog = Dialog::None;
            }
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
                    widgets::menu_frame(ui, 240.0);
                    clicked = clicked.or(self.menu_item(ui, Action::NewProject));
                    clicked = clicked.or(self.menu_item(ui, Action::OpenProject));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::Save));
                    clicked = clicked.or(self.menu_item(ui, Action::SaveAs));
                    clicked = clicked.or(self.menu_item(ui, Action::Versions));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::Import));
                    clicked = clicked.or(self.menu_item(ui, Action::Export));
                });
                ui.menu_button(tr("menu-edit"), |ui| {
                    widgets::menu_frame(ui, 240.0);
                    clicked = clicked.or(self.menu_item(ui, Action::Undo));
                    clicked = clicked.or(self.menu_item(ui, Action::Redo));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::Cut));
                    clicked = clicked.or(self.menu_item(ui, Action::Copy));
                    clicked = clicked.or(self.menu_item(ui, Action::Paste));
                    clicked = clicked.or(self.menu_item(ui, Action::Duplicate));
                    clicked = clicked.or(self.menu_item(ui, Action::Delete));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::SelectAll));
                    clicked = clicked.or(self.menu_item(ui, Action::Deselect));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::Settings));
                });
                ui.menu_button(tr("menu-comp"), |ui| {
                    widgets::menu_frame(ui, 340.0);
                    clicked = clicked.or(self.menu_item(ui, Action::NewComp));
                    clicked = clicked.or(self.menu_item(ui, Action::CompSettings));
                    clicked = clicked.or(self.menu_item(ui, Action::CompMotionBlur));
                    for group in [
                        &[Action::Mark, Action::MarkComp][..],
                        &[Action::PrevMarker, Action::NextMarker],
                        &[
                            Action::WorkAreaStart,
                            Action::WorkAreaEnd,
                            Action::WorkAreaLayers,
                            Action::WorkAreaWhole,
                        ],
                    ] {
                        ui.separator();
                        for a in group {
                            clicked = clicked.or(self.menu_item(ui, *a));
                        }
                    }
                });
                ui.menu_button(tr("menu-layer"), |ui| {
                    widgets::menu_frame(ui, 360.0);
                    clicked = clicked.or(self.menu_item(ui, Action::NewText));
                    clicked = clicked.or(self.menu_item(ui, Action::NewSolid));
                    clicked = clicked.or(self.menu_item(ui, Action::NewAdjustment));
                    clicked = clicked.or(self.menu_item(ui, Action::NewNull));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::RenameLayer));
                    ui.menu_button(tr("menu-switches"), |ui| {
                        for a in Action::ALL.iter().filter(|a| a.switch().is_some()) {
                            clicked = clicked.or(self.menu_item(ui, *a));
                        }
                    });
                    ui.menu_button(tr("menu-layer-time"), |ui| {
                        for a in [
                            Action::StretchLayer,
                            Action::ReverseLayer,
                            Action::TimeRemap,
                            Action::FreezeFrame,
                        ] {
                            clicked = clicked.or(self.menu_item(ui, a));
                        }
                    });
                    clicked = clicked.or(self.menu_item(ui, Action::SplitLayer));
                    clicked = clicked.or(self.menu_item(ui, Action::StartHere));
                    clicked = clicked.or(self.menu_item(ui, Action::EndHere));
                    clicked = clicked.or(self.menu_item(ui, Action::TrimStart));
                    clicked = clicked.or(self.menu_item(ui, Action::TrimEnd));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::Precompose));
                    clicked = clicked.or(self.menu_item(ui, Action::OpenLayer));
                    clicked = clicked.or(self.menu_item(ui, Action::ReplaceSource));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::LayerUp));
                    clicked = clicked.or(self.menu_item(ui, Action::LayerDown));
                    clicked = clicked.or(self.menu_item(ui, Action::LayerTop));
                    clicked = clicked.or(self.menu_item(ui, Action::LayerBottom));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::LayerAbove));
                    clicked = clicked.or(self.menu_item(ui, Action::LayerBelow));
                });
                ui.menu_button(tr("menu-anim"), |ui| {
                    widgets::menu_frame(ui, 300.0);
                    clicked = clicked.or(self.menu_item(ui, Action::KeyEase));
                    clicked = clicked.or(self.menu_item(ui, Action::KeyEaseIn));
                    clicked = clicked.or(self.menu_item(ui, Action::KeyEaseOut));
                    clicked = clicked.or(self.menu_item(ui, Action::KeyEaseStrong));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::KeyLinear));
                    clicked = clicked.or(self.menu_item(ui, Action::KeyAuto));
                    clicked = clicked.or(self.menu_item(ui, Action::KeyHold));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::KeyPathLinear));
                    clicked = clicked.or(self.menu_item(ui, Action::KeyPathAuto));
                    clicked = clicked.or(self.menu_item(ui, Action::KeyRoving));
                    clicked = clicked.or(self.menu_item(ui, Action::SeparatePosition));
                    clicked = clicked.or(self.menu_item(ui, Action::AutoOrient));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::PrevKey));
                    clicked = clicked.or(self.menu_item(ui, Action::NextKey));
                    clicked = clicked.or(self.menu_item(ui, Action::KeysEarlier));
                    clicked = clicked.or(self.menu_item(ui, Action::KeysLater));
                });
                ui.menu_button(tr("menu-view"), |ui| {
                    widgets::menu_frame(ui, 280.0);
                    clicked = clicked.or(self.menu_item(ui, Action::Palette));
                    clicked = clicked.or(self.menu_item(ui, Action::GraphEditor));
                    clicked = clicked.or(self.menu_item(ui, Action::HideShy));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::Transparency));
                    clicked = clicked.or(self.menu_item(ui, Action::Grid));
                    clicked = clicked.or(self.menu_item(ui, Action::SafeZones));
                    clicked = clicked.or(self.menu_item(ui, Action::Rulers));
                    clicked = clicked.or(self.menu_item(ui, Action::Region));
                    clicked = clicked.or(self.menu_item(ui, Action::Snapshot));
                    clicked = clicked.or(self.menu_item(ui, Action::Compare));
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
                ui.menu_button(tr("menu-window"), |ui| self.window_menu(ui));
                ui.menu_button(tr("menu-help"), |ui| {
                    clicked = clicked.or(self.menu_item(ui, Action::Shortcuts));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::CheckUpdates));
                });
                if let Some(s) = &self.session {
                    ui.add_space(12.0);
                    let (r, _) = ui.allocate_exact_size(Vec2::new(1.0, 16.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, CornerRadius::ZERO, p.line);
                    ui.add_space(12.0);
                    let r = ui.label(egui::RichText::new(s.title()).color(p.text_dim));
                    if let Some(path) = &s.path {
                        r.on_hover_text(path.display().to_string());
                    }
                    if s.is_dirty() {
                        let (r, resp) =
                            ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
                        ui.painter().circle_filled(r.center(), 3.0, p.accent);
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
                        let r = widgets::icon_button_with(ui, icon, &tip, enabled, |ui| {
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

    fn status_bar(&mut self, ui: &mut egui::Ui) {
        let p = self.theme().palette();
        let mut show_update = false;
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 6.0;
            let software = self.adapter.is_empty() || self.adapter.starts_with('!');
            let (icon, color) = if software {
                (Icon::Warning, p.warn)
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
                p.warn
            } else {
                p.text_dim
            }));
            if let Some(why) = &self.media_problem {
                ui.add_space(8.0);
                let (r, _) = ui.allocate_exact_size(Vec2::splat(14.0), egui::Sense::hover());
                icons::paint(ui, Icon::Warning, r, p.warn);
                ui.label(
                    egui::RichText::new(tr("status-no-media"))
                        .size(11.0)
                        .color(p.warn),
                )
                .on_hover_text(why);
            }
            let status = self
                .notice
                .as_deref()
                .or(self.session.as_ref().map(|s| s.status.as_str()))
                .filter(|s| !s.is_empty());
            if let Some(text) = status {
                ui.add_space(8.0);
                ui.label(egui::RichText::new(text).size(11.0).color(p.text));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let version = trf(
                    "status-version",
                    &[("version", env!("CARGO_PKG_VERSION").into())],
                );
                ui.label(egui::RichText::new(version).size(11.0).color(p.text_faint));
                if let Some(r) = self.updates.newer() {
                    ui.add_space(8.0);
                    let text = trf("update-found", &[("version", r.version.to_string().into())]);
                    let text = egui::RichText::new(text).size(11.0).color(p.text);
                    show_update = ui.link(text).clicked();
                }
            });
        });
        if show_update && !self.dialog.is_open() {
            self.dialog = Dialog::Update;
        }
    }
}

impl eframe::App for MishApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.ppp = ctx.pixels_per_point();
        if let Some(v) = &mut self.viewer {
            v.poll();
        }
        self.poll_jobs();
        self.poll_save();
        self.updates.poll();
        self.queue.poll();
        self.follow_playback(&ctx);
        self.handle_drops(&ctx);
        self.handle_close(&ctx);
        if self.screenshot.is_none() {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(self.window_title()));
        }
        let free = self.dialog.is_open() || egui::Popup::is_any_open(&ctx);
        crate::focus::begin(&ctx, !free);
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
        self.probe.wanted = std::mem::take(&mut self.probe.drawn);
        let (now, dt) = ctx.input(|i| (i.time, i.stable_dt));
        let peak = self.playback.as_ref().and_then(Playback::peak_db);
        self.meter.feed(peak, now, dt);
        let can_paste = self.can_paste();
        let mut viewer = Panels {
            session: self.session.as_ref(),
            active_comp: &mut self.active_comp,
            pending: Vec::new(),
            viewer: self.viewer.as_mut(),
            views: &mut self.views,
            times: &mut self.times,
            timelines: &mut self.timelines,
            generation: self.generation,
            project_selected: &mut self.project_selected,
            requests: Vec::new(),
            playing: self.playback.is_some(),
            queue: &mut self.queue,
            preview: &mut self.settings.preview,
            probe: &mut self.probe,
            meter: &self.meter,
            keymap: &self.keymap,
            can_paste,
            columns: &mut self.settings.columns,
            waves: &mut self.waves,
            tabs: &mut self.tabs,
        };
        DockArea::new(&mut self.dock)
            .style(dock_style)
            .show_close_buttons(false)
            .show_leaf_close_all_buttons(false)
            .show_leaf_collapse_buttons(false)
            .show_inside(ui, &mut viewer);
        let pending = std::mem::take(&mut viewer.pending);
        let requests = std::mem::take(&mut viewer.requests);
        if let Some(s) = &mut self.session {
            for (cmd, gesture) in pending {
                s.apply_in(cmd, gesture);
            }
            s.flush_journal();
            let minutes = self.settings.version_minutes;
            let every = Duration::from_secs(u64::from(minutes) * 60);
            if let Some(wait) = s.keep_version(every) {
                ctx.request_repaint_after(wait);
            }
        }
        for r in requests {
            self.handle_request(r);
        }
        // Files held over the window: say what dropping them does.
        if ctx.input(|i| !i.raw.hovered_files.is_empty()) {
            let screen = ctx.content_rect();
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::unique("drop_overlay"),
            ));
            painter.rect_filled(
                screen,
                CornerRadius::ZERO,
                egui::Color32::from_black_alpha(160),
            );
            painter.rect_stroke(
                screen.shrink(12.0),
                CornerRadius::same(6),
                Stroke::new(2.0, LEMON),
                egui::StrokeKind::Inside,
            );
            painter.text(
                screen.center(),
                egui::Align2::CENTER_CENTER,
                tr("drop-hint"),
                FontId::new(16.0, FontFamily::Name(theme::SEMIBOLD.into())),
                egui::Color32::WHITE,
            );
        }
        self.dialogs(&ctx);
        crate::focus::outline(&ctx);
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
            self.settings.workspaces.keep(Workspace::of(&self.dock));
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
