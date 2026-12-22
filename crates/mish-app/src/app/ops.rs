// SPDX-License-Identifier: GPL-3.0-only
//! Project and file operations of the window: new, open, save, import, compositions,
//! unsaved changes, dropped files and closing.

use super::MishApp;
use crate::actions::Action;
use crate::dialogs::{After, Choice, CompForm, Dialog, VersionsState};
use crate::files;
use crate::i18n::{tr, trf};
use crate::panels::Request;
use crate::session::{NotSaved, OpenError, Session};
use mish_core::command::Command;
use mish_core::project::{CompSettings, ItemKind};
use mish_core::{Id, Time};
use std::path::{Path, PathBuf};

impl MishApp {
    /// Leave the current project for `after`, asking first if it has unsaved changes. A save
    /// under way is waited for.
    pub(super) fn leave(&mut self, after: After) {
        if self.session.as_ref().is_some_and(Session::is_saving) {
            self.after_save = Some(after);
        } else if self.is_dirty() {
            self.dialog = Dialog::Unsaved(after);
        } else {
            self.go(after);
        }
    }

    /// Do what was waiting for the project to be closed.
    pub(super) fn go(&mut self, after: After) {
        match after {
            After::New => self.replace_session(Session::untitled_in(self.store.clone())),
            After::Open(path) => {
                // Opening the same file again without saving goes back to the saved one.
                let open = self.session.as_ref().and_then(|s| s.path.as_deref());
                let same = |a: &Path| a.canonicalize().ok() == path.canonicalize().ok();
                let saved = self.abandon && open.is_some_and(same);
                self.notice = Some(trf(
                    "status-opening",
                    &[("path", path.display().to_string().into())],
                ));
                let access = self.session.as_ref().map(Session::access);
                self.jobs.open(path, saved, access.unwrap_or_default());
            }
            After::Copy { source, original } => {
                let name = original.file_stem().unwrap_or_default().to_string_lossy();
                let name = trf("copy-name", &[("name", name.into_owned().into())]);
                self.jobs
                    .open_copy(source, original, name, self.store.clone());
            }
            After::Recover(i) => {
                if i < self.left_behind.len() {
                    let s = self.left_behind.remove(i);
                    self.replace_session(s);
                }
            }
            After::Quit => {
                if std::mem::take(&mut self.abandon)
                    && let Some(s) = &mut self.session
                {
                    s.abandon();
                }
                self.allow_close = true;
                self.ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
    }

    pub(super) fn open_dialog(&mut self) {
        if let Some(path) = files::pick_project() {
            self.leave(After::Open(path));
        }
    }

    /// Start saving; a project without a file asks where. False if nothing is being saved.
    pub(super) fn save(&mut self) -> bool {
        let Some(s) = &mut self.session else {
            return false;
        };
        match s.save() {
            Ok(()) => true,
            Err(NotSaved::NoFile) => self.save_as(),
            Err(NotSaved::InUse) => false,
        }
    }

    /// See how saving ended, and go on with what waited for it.
    pub(super) fn poll_save(&mut self) {
        let Some(s) = &mut self.session else {
            return;
        };
        match s.poll() {
            Some(true) => {
                if let Some(after) = self.after_save.take() {
                    // Changes made since the save began are asked about.
                    self.leave(after);
                }
            }
            // The status says why; the project stays.
            Some(false) => self.after_save = None,
            None if s.is_saving() => {
                let soon = std::time::Duration::from_millis(30);
                self.ctx.request_repaint_after(soon);
            }
            None => {}
        }
    }

    /// The earlier versions of the project, and projects that were never saved.
    pub(super) fn versions_dialog(&mut self) {
        let path = self.session.as_ref().and_then(|s| s.path.clone());
        let versions = match (&self.store, &path) {
            (Some(store), Some(p)) => store.history(p).versions(),
            _ => Vec::new(),
        };
        self.dialog = Dialog::Versions(VersionsState {
            project: path,
            versions,
            ..VersionsState::default()
        });
    }

    /// What was chosen among earlier versions and projects never saved.
    pub(super) fn recover(&mut self, choice: Choice) {
        match choice {
            Choice::Version { source, original } => {
                self.dialog = Dialog::None;
                self.leave(After::Copy { source, original });
            }
            Choice::Unsaved(i) => {
                self.dialog = Dialog::None;
                self.leave(After::Recover(i));
            }
            Choice::Delete(i) => {
                if i < self.left_behind.len() {
                    self.left_behind.remove(i).abandon();
                }
                if let Dialog::Versions(st) = &self.dialog
                    && st.project.is_none()
                    && self.left_behind.is_empty()
                {
                    self.dialog = Dialog::None;
                }
            }
        }
    }

    pub(super) fn save_as(&mut self) -> bool {
        let Some(s) = &mut self.session else {
            return false;
        };
        match files::pick_save(s.path.as_deref(), &s.title()) {
            Some(path) => s.save_as(&path).is_ok(),
            None => false,
        }
    }

    pub(super) fn import_dialog(&mut self) {
        let paths = files::pick_media();
        self.import(paths);
    }

    pub(super) fn import(&mut self, paths: Vec<PathBuf>) {
        if paths.is_empty() {
            return;
        }
        let managed = self
            .session
            .as_ref()
            .is_some_and(|s| s.doc.project().settings.working_space.is_some());
        self.notice = Some(trf(
            "status-importing",
            &[("n", (paths.len() as i64).into())],
        ));
        self.jobs.import(paths, managed);
    }

    /// A different project: views, times and selections start over.
    pub(super) fn replace_session(&mut self, s: Session) {
        let p = s.doc.project();
        self.active_comp = p
            .comps()
            .max_by_key(|(id, _, c)| (c.layers.len(), std::cmp::Reverse(*id)))
            .map(|(id, _, _)| id);
        if std::mem::take(&mut self.abandon)
            && let Some(old) = &mut self.session
        {
            old.abandon();
        }
        self.session = Some(s);
        self.after_save = None;
        self.times.clear();
        self.views.clear();
        self.timelines.clear();
        self.clipboard = None;
        self.waves.clear();
        self.project_selected = None;
        self.playback = None;
        self.generation += 1;
    }

    /// Finished background work: an opened project, imported files.
    pub(super) fn poll_jobs(&mut self) {
        for done in self.jobs.poll() {
            match done {
                files::Done::Opened(_, Ok(s)) => {
                    self.notice = None;
                    self.replace_session(*s);
                }
                files::Done::LeftBehind(found) => {
                    self.offer_left = !found.is_empty();
                    self.left_behind = found;
                }
                files::Done::Opened(path, Err(OpenError::InUse)) => {
                    self.abandon = false;
                    self.notice = None;
                    self.dialog = Dialog::InUse(path);
                }
                files::Done::Opened(path, Err(OpenError::Failed(e))) => {
                    // The project in the window stays, with its unsaved changes.
                    self.abandon = false;
                    self.notice = Some(trf(
                        "status-open-failed",
                        &[
                            ("path", path.display().to_string().into()),
                            ("why", e.into()),
                        ],
                    ));
                }
                files::Done::Imported(list) => self.add_imported(list),
            }
        }
        // After the first-run questions, or whatever else is open.
        if self.offer_left && !self.dialog.is_open() {
            self.offer_left = false;
            self.dialog = Dialog::Versions(VersionsState::default());
        }
    }

    fn add_imported(&mut self, list: Vec<files::Imported>) {
        let Some(s) = &mut self.session else {
            return;
        };
        let mut next = s.doc.project().peek_id().0;
        let mut commands = Vec::new();
        let mut failed = Vec::new();
        let mut last = None;
        for (path, r) in list {
            match r {
                Ok((name, footage)) => {
                    let id = Id(next);
                    next += 1;
                    last = Some(id);
                    commands.push(Command::AddFootage {
                        id,
                        name,
                        parent: None,
                        footage,
                    });
                }
                Err(e) => failed.push(format!(
                    "{}: {e}",
                    path.file_name().map_or_else(
                        || path.display().to_string(),
                        |n| n.to_string_lossy().into_owned()
                    )
                )),
            }
        }
        let added = commands.len();
        if added > 0 {
            s.apply_in(
                Command::Batch {
                    label: "cmd-import".into(),
                    commands,
                },
                None,
            );
            self.project_selected = last;
        }
        self.notice = if failed.is_empty() {
            Some(trf("status-imported", &[("n", (added as i64).into())]))
        } else {
            Some(trf(
                "status-import-failed",
                &[
                    ("n", (failed.len() as i64).into()),
                    ("why", failed.join("; ").into()),
                ],
            ))
        };
    }

    /// A name for a new composition that no item has yet.
    pub(super) fn new_comp_name(&self) -> String {
        let taken = |n: &str| {
            self.session
                .as_ref()
                .is_some_and(|s| s.doc.project().items.values().any(|i| i.name == n))
        };
        (1..)
            .map(|k| trf("comp-default-name", &[("n", (k as i64).into())]))
            .find(|n| !taken(n))
            .unwrap_or_default()
    }

    pub(super) fn comp_settings_dialog(&mut self, id: Id) {
        let Some(p) = self.session.as_ref().map(|s| s.doc.project()) else {
            return;
        };
        if let (Some(item), Some(c)) = (p.items.get(&id), p.comp(id)) {
            self.dialog = Dialog::Comp(CompForm::from_settings(
                Some(id),
                item.name.clone(),
                &c.settings,
            ));
        }
    }

    /// The composition window's OK: a new composition, or new settings for one.
    pub(super) fn accept_comp(&mut self, f: &CompForm) {
        let Some(s) = &mut self.session else {
            return;
        };
        let settings = f.settings();
        let name = f.name.trim().to_owned();
        match f.editing {
            Some(comp) => {
                let mut commands = vec![Command::SetCompSettings { comp, settings }];
                if s.doc
                    .project()
                    .items
                    .get(&comp)
                    .is_some_and(|i| i.name != name)
                {
                    commands.push(Command::RenameItem { id: comp, name });
                }
                s.apply_in(
                    Command::Batch {
                        label: "cmd-composition-settings".into(),
                        commands,
                    },
                    None,
                );
            }
            None => {
                let id = s.doc.project().peek_id();
                s.apply_in(
                    Command::AddComp {
                        id,
                        name,
                        parent: None,
                        settings,
                    },
                    None,
                );
                if s.doc.project().comp(id).is_some() {
                    self.active_comp = Some(id);
                }
            }
        }
    }

    /// Add the active composition to the render queue, writing where the user chooses,
    /// and show the queue.
    pub(super) fn export_dialog(&mut self) {
        let (Some(s), Some(comp)) = (&self.session, self.active_comp) else {
            return;
        };
        let p = s.doc.project();
        let (Some(c), Some(item)) = (p.comp(comp), p.items.get(&comp)) else {
            return;
        };
        let Some(out) = files::pick_export(&item.name) else {
            return;
        };
        let fr = c.settings.frame_rate;
        let range = [
            fr.time_to_frame(c.work_area[0]),
            fr.time_to_frame(c.work_area[1])
                .max(fr.time_to_frame(c.work_area[0]) + 1),
        ];
        self.queue.add(comp, item.name.clone(), out, range);
        if let Some(tab) = self.dock.find_tab(&crate::panels::Panel::RenderQueue) {
            let _ = self.dock.set_active_tab(tab);
        }
    }

    /// A new text, solid, adjustment or null layer in the active composition, as long as it,
    /// centred, above the selected layers, and selected.
    pub(super) fn new_layer(&mut self, a: Action) {
        use mish_core::layer::{Layer, LayerKind, props};
        use mish_core::property::path;
        use mish_core::value::Value;
        let (Some(s), Some(comp)) = (&self.session, self.active_comp) else {
            return;
        };
        let Some(c) = s.doc.project().comp(comp) else {
            return;
        };
        let cs = c.settings.clone();
        let (w, h) = (f64::from(cs.width), f64::from(cs.height));
        let whole = |name: String, color: [f64; 4]| {
            let kind = LayerKind::Solid {
                color,
                width: cs.width,
                height: cs.height,
            };
            let mut l = Layer::new(name, kind, Time::ZERO, cs.duration);
            if let Some(a) = l.props.get_mut(&path(&[props::TRANSFORM, props::ANCHOR])) {
                a.value = Value::Vec3([w / 2.0, h / 2.0, 0.0]);
            }
            l
        };
        let mut layer = match a {
            Action::NewText => {
                let text = tr("text-default");
                let mut l = Layer::text(
                    text,
                    text,
                    mish_text::DEFAULT_FONT,
                    (h / 8.0).round().max(8.0),
                    Time::ZERO,
                    cs.duration,
                );
                // Titles are centred: the origin on the baseline's middle.
                if let Some(j) = l.props.get_mut(&path(&[props::TEXT, props::JUSTIFY])) {
                    j.value = Value::Enum(1);
                }
                l
            }
            Action::NewNull => {
                let name = self.layer_name(comp, "null-default-name");
                Layer::new(name, LayerKind::Null, Time::ZERO, cs.duration)
            }
            Action::NewAdjustment => {
                let mut l = whole(self.layer_name(comp, "adjustment-default-name"), [1.0; 4]);
                l.switches.adjustment = true;
                l
            }
            _ => {
                let solid = |l: &&Layer| {
                    matches!(l.kind, LayerKind::Solid { .. }) && !l.switches.adjustment
                };
                let n = c.layers.values().filter(solid).count();
                const COLORS: [[f64; 4]; 6] = [
                    [0.85, 0.32, 0.27, 1.0],
                    [0.92, 0.62, 0.22, 1.0],
                    [0.30, 0.62, 0.58, 1.0],
                    [0.30, 0.45, 0.78, 1.0],
                    [0.55, 0.42, 0.76, 1.0],
                    [0.90, 0.90, 0.88, 1.0],
                ];
                let name = self.layer_name(comp, "solid-default-name");
                whole(name, COLORS[n % COLORS.len()])
            }
        };
        if let Some(pos) = layer
            .props
            .get_mut(&path(&[props::TRANSFORM, props::POSITION]))
        {
            pos.value = Value::Vec3([w / 2.0, h / 2.0, 0.0]);
        }
        self.insert_layer(comp, layer);
    }

    /// Requests from the panels that need the whole window.
    pub(super) fn handle_request(&mut self, r: Request) {
        match r {
            Request::Run(a) => {
                if self.enabled(a) {
                    self.run(a);
                }
            }
            Request::CompFromFootage(item) => self.comp_from_footage(item),
            Request::AddToComp(item) => self.add_to_comp(item),
            Request::CompSettings(id) => self.comp_settings_dialog(id),
            Request::HidePanel(p) => self.show_panel(p, false),
        }
    }

    /// A composition the size, rate and length of a footage item, with it as a layer.
    fn comp_from_footage(&mut self, item: Id) {
        let Some(s) = &mut self.session else {
            return;
        };
        let p = s.doc.project();
        let Some(it) = p.items.get(&item) else {
            return;
        };
        let ItemKind::Footage(f) = &it.kind else {
            return;
        };
        let Some(m) = f.meta.clone() else {
            return;
        };
        let base = crate::dialogs::default_comp();
        let rate = if m.has_video && !m.still {
            f.frame_rate.unwrap_or(m.frame_rate)
        } else {
            base.frame_rate
        };
        let duration = if m.still || m.duration <= Time::ZERO {
            base.duration
        } else {
            // Whole frames, at least the footage's length.
            let frames = (m.duration.as_seconds_f64() * rate.as_f64())
                .ceil()
                .max(1.0) as i64;
            rate.frame_to_time(frames)
        };
        let settings = CompSettings {
            width: if m.width > 0 { m.width } else { base.width },
            height: if m.height > 0 { m.height } else { base.height },
            frame_rate: rate,
            duration,
            ..base
        };
        let comp = p.peek_id();
        let layer = mish_media::source::footage_layer(&it.name, item, &m, &settings);
        let name = it.name.clone();
        s.apply_in(
            Command::Batch {
                label: "cmd-new-composition".into(),
                commands: vec![
                    Command::AddComp {
                        id: comp,
                        name,
                        parent: None,
                        settings,
                    },
                    Command::AddLayer {
                        comp,
                        id: Id(comp.0 + 1),
                        index: 0,
                        layer: Box::new(layer),
                    },
                ],
            },
            None,
        );
        if s.doc.project().comp(comp).is_some() {
            self.active_comp = Some(comp);
        }
    }

    /// Files dropped on the window: a project opens, anything else is imported.
    pub(super) fn handle_drops(&mut self, ctx: &egui::Context) {
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        if dropped.is_empty() {
            return;
        }
        let (projects, media): (Vec<_>, Vec<_>) = dropped.into_iter().partition(|p| {
            p.extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("mish"))
        });
        if let Some(p) = projects.into_iter().next() {
            self.leave(After::Open(p));
        } else {
            self.import(media);
        }
    }

    /// Closing the window with unsaved changes asks first, and waits for a save under way.
    pub(super) fn handle_close(&mut self, ctx: &egui::Context) {
        let saving = self.session.as_ref().is_some_and(Session::is_saving);
        if ctx.input(|i| i.viewport().close_requested())
            && !self.allow_close
            && (saving || self.is_dirty())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.leave(After::Quit);
        }
    }

    /// The title of the window: project name, with a dot when it has unsaved changes.
    pub(super) fn window_title(&self) -> String {
        match &self.session {
            Some(s) if s.is_dirty() => format!("{} • {}", s.title(), tr("app-name")),
            Some(s) => format!("{} — {}", s.title(), tr("app-name")),
            None => tr("app-name").to_owned(),
        }
    }
}
