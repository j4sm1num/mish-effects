// SPDX-License-Identifier: GPL-3.0-only
//! The application window: its state, how it starts, and what happens in a frame. The rest
//! is in files of its own: `menus`, `status`, `windows` (the modal ones), `commands` (what
//! actions do), `transport` (playing), `ops` (files), and what the actions change.

use crate::actions::{ClipboardKeys, Keymap};
use crate::dialogs::{self, After, Dialog};
use crate::files::Jobs;
use crate::gone::Gone;
use crate::i18n::{self, Lang, tr};
use crate::panels::{Panel, Panels};
use crate::playback::Playback;
use crate::project_panel::ProjectState;
use crate::queue::Queue;
use crate::session::Session;
use crate::settings::Settings;
use crate::theme::{self, LEMON, Theme};
use crate::timeline::TimelineState;
use crate::updates::{Mode, Updates};
use crate::viewer::{View, Viewer};
use crate::workspace::{Preset, Workspace};
use egui::{CornerRadius, FontFamily, FontId, Frame, Margin, Stroke};
use egui_dock::{DockArea, DockState};
use mish_core::Id;
use mish_core::project::ItemKind;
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
    /// The folder for finished frames; none in tests and screenshots.
    pub cache: Option<PathBuf>,
    /// Frames may be rendered ahead; not in tests and screenshots.
    pub ahead: bool,
    /// The project asked for is open in another window.
    pub in_use: Option<PathBuf>,
    /// Projects that the system asks to open while the program runs, as Finder does.
    pub asked: Option<mpsc::Receiver<PathBuf>>,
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
    "times",
    "character",
    "paragraph",
    "info",
    "audio",
    "preview",
    "effects",
    "effect-controls",
    "expression",
    "tracker",
    "footage",
    "project_settings",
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
    /// The largest interface scale the window has room for.
    most_scale: f32,
    /// Opening and importing in the background.
    jobs: Jobs,
    /// A message about files for the status bar (opening, import results).
    notice: Option<String>,
    /// What drawings had that shapes cannot hold, until there is room to say it.
    missed: crate::drawings::Missed,
    /// What an animation does not hold, the same way.
    lost: Option<crate::drawings::Lost>,
    /// The window may close: unsaved changes were dealt with.
    allow_close: bool,
    /// It closes to come back as the newer version.
    start_again: bool,
    /// What the window was last given as its title.
    titled: String,
    /// Counts projects opened in this window, so their frames are never mixed up.
    generation: u64,
    /// The item selected in the Project panel.
    project: ProjectState,
    /// Files of the project that are not there.
    gone: Gone,
    ctx: egui::Context,
    playback: Option<Playback>,
    /// Project revision the playback was last given.
    played_revision: u64,
    queue: Queue,
    proxies: crate::proxies::Proxies,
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
    /// The tool in the viewer.
    drawing: crate::drawing::Drawing,
    trackers: crate::tracker::Trackers,
    /// The composition on the whole screen, instead of the window.
    full: Option<crate::full_view::FullView>,
    /// The Effects & Presets panel.
    browser: crate::effects::browser::State,
    /// Effects whose parameters are hidden in their panel.
    closed_effects: std::collections::HashSet<(Id, Id)>,
    expressions: crate::expressions::Expressions,
    /// The unsaved changes are given up once the project is replaced or the window closes.
    abandon: bool,
    store: Option<Store>,
    /// What to do once the save under way has worked.
    after_save: Option<After>,
    /// Projects never saved, left behind by a killed program.
    left_behind: Vec<Session>,
    /// They are still to be shown to the user.
    offer_left: bool,
    backdrop: crate::backdrop::Backdrop,
    /// What the pointer does where it is, as the last frame found it.
    hint: Option<&'static str>,
    /// See [`Launch::asked`].
    asked: Option<mpsc::Receiver<PathBuf>>,
}

#[cfg(test)]
mod align_tests;
mod animation;
#[cfg(test)]
mod animation_tests;
mod arrange;
#[cfg(test)]
mod arrange_tests;
mod bake;
#[cfg(test)]
mod bake_tests;
#[cfg(test)]
mod bin_tests;
#[cfg(test)]
mod cache_tests;
mod commands;
mod drawing;
#[cfg(test)]
mod drawing_tests;
#[cfg(test)]
mod drawn_tests;
#[cfg(test)]
mod effect_tests;
mod effects;
#[cfg(test)]
mod expression_tests;
mod expressions;
#[cfg(test)]
mod film_tests;
#[cfg(test)]
mod flow_tests;
#[cfg(test)]
mod focus_tests;
mod footage;
mod full_screen;
#[cfg(test)]
mod full_screen_tests;
#[cfg(test)]
mod profiler_tests;
pub(crate) use footage::size;
#[cfg(test)]
mod footage_tests;
#[cfg(test)]
mod green_screen_tests;
#[cfg(test)]
mod handle_tests;
mod items;
#[cfg(test)]
mod items_tests;
#[cfg(test)]
mod layout_tests;
mod menus;
#[cfg(test)]
mod mouse_tests;
#[cfg(test)]
mod movable_tests;
mod navigate;
mod nesting;
#[cfg(test)]
mod nesting_tests;
#[cfg(test)]
mod objects_tests;
mod ops;
#[cfg(test)]
mod panel_tests;
#[cfg(test)]
mod project_tests;
#[cfg(test)]
mod proxy_tests;
#[cfg(test)]
pub(crate) mod queue_tests;
#[cfg(test)]
mod reach_tests;
#[cfg(test)]
mod region_tests;
#[cfg(test)]
mod rest_tests;
mod retime;
#[cfg(test)]
mod retime_tests;
#[cfg(test)]
mod safety_tests;
#[cfg(test)]
mod scale_tests;
#[cfg(test)]
pub(crate) mod scenario;
mod screenshot;
#[cfg(test)]
mod settings_tests;
#[cfg(test)]
mod shape_tests;
#[cfg(test)]
mod split_tests;
mod status;
#[cfg(test)]
mod text_tests;
mod tracker;
#[cfg(test)]
mod tracker_tests;
#[cfg(test)]
mod tracking_tests;
mod transport;
#[cfg(test)]
mod update_tests;
#[cfg(test)]
mod viewer_tests;
mod windows;
#[cfg(test)]
mod workspace_tests;
#[cfg(test)]
mod writing_tests;

impl MishApp {
    pub fn new(cc: &eframe::CreationContext<'_>, launch: Launch) -> MishApp {
        let nothing_asked = launch.session.is_none() && launch.in_use.is_none();
        theme::add_system_fonts(&cc.egui_ctx);
        cc.egui_ctx.add_plugin(crate::focus::Dividers);
        // Interface scale is a setting with its own control; egui's built-in Cmd+Plus zoom
        // would change it behind the settings' back.
        cc.egui_ctx.options_mut(|o| o.zoom_with_keyboard = false);
        // A screenshot shows the finished state, not windows halfway through fading in.
        if launch.screenshot.is_some() {
            cc.egui_ctx.all_styles_mut(|s| s.animation_time = 0.0);
        }
        // Screenshots are reproducible: no stored settings are read or written.
        let mut settings = match cc.storage.filter(|_| launch.screenshot.is_none()) {
            Some(s) => Settings::load(s),
            None => Settings {
                welcomed: true,
                updates: Some(Mode::Manual),
                ..Settings::default()
            },
        };
        // The language first: windows opened from the command line use it.
        i18n::set_lang(launch.lang.unwrap_or_else(|| settings.effective_language()));
        let theme = launch.theme.unwrap_or(settings.theme);
        let faces = theme.faces().filter(|_| settings.theme_look);
        theme::install_fonts(&cc.egui_ctx, i18n::lang(), &settings.letters, faces);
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
        // `--show times`: how long the layers take.
        let show_times = launch.show.as_deref() == Some("times");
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
            Some("settings") => Dialog::Settings(Default::default()),
            Some("shortcuts") => Dialog::Shortcuts(Default::default()),
            Some("welcome") => Dialog::Welcome,
            Some("project_settings") => launch.session.as_ref().map_or(Dialog::None, |s| {
                let now = &s.doc.project().settings;
                Dialog::Project(crate::project_settings::Form::new(now))
            }),
            Some("comp") => Dialog::Comp(Box::new(dialogs::CompForm::new(i18n::trf(
                "comp-default-name",
                &[("n", 1i64.into())],
            )))),
            Some("unsaved") => Dialog::Unsaved(After::Quit),
            Some("graph" | "speed" | "times") => Dialog::None,
            Some("footage") => launch.session.as_ref().map_or(Dialog::None, |s| {
                let p = s.doc.project();
                let first = p
                    .items
                    .iter()
                    .find(|(_, i)| matches!(i.kind, ItemKind::Footage(_)));
                first.map_or(Dialog::None, |(id, _)| footage::settings_of(p, &[*id], *id))
            }),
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
                    media_problem = Some(crate::why::why(&e));
                    None
                }
            };
            // A helper of their own for frames rendered ahead.
            let second = |c| Some(mish_render::FootageMedia::new(c));
            let ahead = launch.ahead.then(|| {
                let client = mish_media::client::MediaClient::new().ok();
                client.and_then(second)
            });
            let dir = launch.cache.clone();
            Viewer::new(cc.egui_ctx.clone(), rs, media, settings.cache, dir, ahead)
        });
        settings.columns.times |= show_times;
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
            most_scale: crate::settings::SCALE_MAX,
            jobs: Jobs::new(cc.egui_ctx.clone()),
            notice: None,
            missed: Default::default(),
            lost: None,
            titled: String::new(),
            allow_close: false,
            start_again: false,
            generation: 0,
            project: ProjectState::default(),
            gone: Gone::default(),
            ctx: cc.egui_ctx.clone(),
            playback: None,
            played_revision: 0,
            queue: Queue::new(cc.egui_ctx.clone()),
            proxies: crate::proxies::Proxies::new(cc.egui_ctx.clone()),
            probe: Default::default(),
            meter: Default::default(),
            updates: Updates::new(cc.egui_ctx.clone()),
            tabs: HashMap::new(),
            nudge: None,
            clipboard: None,
            clipboard_keys: ClipboardKeys::default(),
            waves: crate::waveforms::Waveforms::new(cc.egui_ctx.clone()),
            drawing: Default::default(),
            trackers: Default::default(),
            full: None,
            abandon: false,
            browser: crate::effects::browser::State::new(launch.store.as_ref().map(Store::presets)),
            closed_effects: Default::default(),
            expressions: crate::expressions::Expressions::new(cc.egui_ctx.clone()),
            store: launch.store,
            after_save: None,
            left_behind: Vec::new(),
            offer_left: false,
            backdrop: Default::default(),
            hint: None,
            asked: launch.asked,
        };
        if shown == Some(Panel::Expression) {
            app.first_expression();
        }
        app.apply_settings(&cc.egui_ctx);
        if let Some(store) = app.store.clone() {
            app.queue.keep_in(store.root());
            app.jobs.look_for_unsaved(store);
        }
        // A project that was double-clicked comes before the one of the last time.
        if !app.open_asked() && nothing_asked {
            app.open_last();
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

    /// Go on with the project of the last time, if that was asked for and it is still there.
    fn open_last(&mut self) {
        let last = self.settings.last_project.as_ref().map(PathBuf::from);
        if self.settings.reopen
            && let Some(last) = last.filter(|p| p.is_file())
        {
            self.go(After::Open(last));
        }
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
        let (was, lang) = (
            i18n::lang(),
            self.lang_override.unwrap_or_else(|| s.effective_language()),
        );
        i18n::set_lang(lang);
        let theme = self.theme_override.unwrap_or(s.theme);
        let faces_in = |s: &Settings| theme.faces().filter(|_| s.theme_look);
        let faces = faces_in(s);
        if theme::fonts_of(was) != theme::fonts_of(lang)
            || was != lang && faces.is_some()
            || old.as_ref().is_some_and(|o| o.letters != s.letters)
            || old
                .as_ref()
                .is_some_and(|o| o.theme.faces() != s.theme.faces() || faces_in(o) != faces)
        {
            theme::install_fonts(ctx, lang, &s.letters, faces);
        }
        theme::apply(ctx, theme, s);
        // A picture of the window shows it at rest.
        let still = !s.motion || self.screenshot.is_some();
        let time = if still {
            0.0
        } else {
            egui::Style::default().animation_time
        };
        ctx.all_styles_mut(|s| s.animation_time = time);
        if old.as_ref().is_some_and(|o| o.shortcuts != s.shortcuts) {
            self.keymap = Keymap::with_overrides(&s.shortcuts);
        }
        if old.as_ref().is_some_and(|o| o.cache != s.cache)
            && let Some(v) = &self.viewer
        {
            v.set_limits(s.cache);
        }
        self.applied = Some(self.settings.clone());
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

    fn logo(&mut self, ctx: &egui::Context) -> egui::TextureHandle {
        self.logo.get_or_insert_with(|| load_logo(ctx)).clone()
    }

    fn is_dirty(&self) -> bool {
        self.session.as_ref().is_some_and(Session::is_dirty)
    }
}

impl eframe::App for MishApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        self.most_scale = crate::scale::fit(&ctx, self.settings.scale);
        self.ppp = ctx.pixels_per_point();
        if let Some(v) = &mut self.viewer {
            v.poll(&ctx);
        }
        self.poll_jobs();
        self.poll_save();
        let theme = self.theme();
        self.backdrop.follow(
            &ctx,
            &self.settings.backdrop,
            theme.picture().filter(|_| self.settings.theme_look),
            &theme.palette(),
        );
        self.updates.poll();
        self.queue.poll();
        self.poll_proxies();
        self.poll_trackers();
        self.follow_playback(&ctx);
        self.handle_drops(&ctx);
        self.open_asked();
        self.handle_close(&ctx);
        // Only when it changes: every command to the window asks for another frame.
        let title = self.window_title();
        if self.screenshot.is_none() && title != self.titled {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.titled = title;
        }
        let free = self.dialog.is_open() || egui::Popup::is_any_open(&ctx);
        crate::focus::begin(&ctx, !free);
        self.drawing.keys = !free;
        self.expressions.editor.keys(&ctx);
        self.leave_full_screen(&ctx);
        self.keyboard(&ctx);
        if self.full.is_some() && self.full_view(ui) {
            crate::focus::outline(&ctx);
            if self.applied.as_ref() != Some(&self.settings) {
                self.apply_settings(&ctx);
            }
            self.drive_screenshot(&ctx);
            return;
        }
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
        if let Some(s) = &self.session {
            let (doc, project) = (&s.doc, self.generation);
            self.gone
                .follow(&ctx, doc.project(), project, doc.revision());
        }
        let dock_style = theme::dock_style(&ctx, self.theme());
        self.expressions_begin(&ctx);
        self.probe.wanted = std::mem::take(&mut self.probe.drawn);
        let (now, dt) = ctx.input(|i| (i.time, i.stable_dt));
        let peak = self.playback.as_ref().and_then(Playback::peak_db);
        self.meter.feed(peak, now, dt);
        let can_paste = self.can_paste();
        let rooms = crate::tabs::rooms(&self.dock);
        let fitted = crate::tabs::fitted(&ctx, &self.dock);
        let mut viewer = Panels {
            session: self.session.as_ref(),
            active_comp: &mut self.active_comp,
            pending: Vec::new(),
            viewer: self.viewer.as_mut(),
            views: &mut self.views,
            times: &mut self.times,
            timelines: &mut self.timelines,
            generation: self.generation,
            project: &mut self.project,
            gone: &self.gone,
            proxies: &self.proxies,
            requests: Vec::new(),
            playing: self.playback.is_some(),
            queue: &mut self.queue,
            templates: &mut self.settings.render_templates,
            surround: self.settings.surround,
            preview: &mut self.settings.preview,
            probe: &mut self.probe,
            meter: &self.meter,
            keymap: &self.keymap,
            can_paste,
            columns: &mut self.settings.columns,
            waves: &mut self.waves,
            drawing: &mut self.drawing,
            trackers: &mut self.trackers,
            tabs: &mut self.tabs,
            fitted: &fitted,
            browser: &mut self.browser,
            closed_effects: &mut self.closed_effects,
            expression: &mut self.expressions.editor,
        };
        DockArea::new(&mut self.dock)
            .style(dock_style)
            .show_close_buttons(false)
            .show_leaf_close_all_buttons(false)
            .show_leaf_collapse_buttons(false)
            .show_inside(ui, &mut viewer);
        let pending = std::mem::take(&mut viewer.pending);
        let requests = std::mem::take(&mut viewer.requests);
        if crate::tabs::rooms(&self.dock) != rooms {
            // The names were fitted into what there was before.
            ctx.request_repaint();
        }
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
        self.expressions_end(&ctx);
        crate::effects::browser::drag_label(&ctx, &self.browser);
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
        // The status bar was drawn before what is under the pointer was known.
        let hint = crate::widgets::explained(&ctx).filter(|_| !self.dialog.is_open());
        if hint != self.hint {
            self.hint = hint;
            ctx.request_repaint();
        }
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
            self.settings.drawn_scale = self.ctx.zoom_factor();
            let open = self.session.as_ref().and_then(|s| s.path.as_ref());
            if let Some(path) = open.and_then(|p| p.to_str()) {
                self.settings.last_project = Some(path.to_owned());
            }
            self.settings.store(storage);
        }
    }

    /// Only the settings above are kept, not egui's internal state.
    fn persist_egui_memory(&self) -> bool {
        false
    }

    /// The window is gone, and nothing of the program is started from its folder any more: a
    /// newer version that waits beside it takes its place now.
    fn on_exit(&mut self) {
        // Once, however often the window library says that it is over.
        self.updates.leave(std::mem::take(&mut self.start_again));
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
