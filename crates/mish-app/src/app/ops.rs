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
                let saved = self.abandon && self.has_open(&path);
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
            After::Quit | After::Restart => {
                if std::mem::take(&mut self.abandon)
                    && let Some(s) = &mut self.session
                {
                    s.abandon();
                }
                self.start_again = after == After::Restart;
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

    /// A different project: views, times and selections start over.
    pub(super) fn replace_session(&mut self, s: Session) {
        if let Some(old) = &self.session {
            self.queue.stay_with(old.doc.project(), old.path.as_deref());
        }
        if let Some(home) = &s.path {
            self.queue.come_home(s.doc.project(), home);
        }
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
        self.project = Default::default();
        self.drawing.take(Default::default());
        self.playback = None;
        self.trackers.reset();
        self.proxies.stop();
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
                            ("why", e.why.into()),
                        ],
                    ));
                }
                files::Done::Found(plan) => self.import_found(plan),
                files::Done::Imported(batch) => self.add_imported(batch),
                files::Done::Relinked(found, lost) => self.relinked(&found, lost),
                files::Done::Collected(r) => self.collected(r),
                files::Done::Baked(b) => self.baked(*b),
                files::Done::Animation(a) => self.animation_written(a),
                files::Done::Told(t) => self.spaces_told(&t),
                files::Done::Parts(file, sounds, layers) => {
                    if let Dialog::Footage(form) = &mut self.dialog {
                        form.listed(&file, sounds, layers);
                    }
                }
            }
        }
        // After the first-run questions, or whatever else is open.
        if self.offer_left && !self.dialog.is_open() {
            self.offer_left = false;
            self.dialog = Dialog::Versions(VersionsState::default());
        }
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
            self.dialog = Dialog::Comp(Box::new(CompForm::from_settings(
                Some(id),
                item.name.clone(),
                &c.settings,
            )));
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
                let parent = self.project.folder(s.doc.project());
                s.apply_in(
                    Command::AddComp {
                        id,
                        name,
                        parent,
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
        if let Some(new) = self.queue.items.last_mut() {
            new.rate = Some(fr);
        }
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
            Request::DeleteItems => self.delete_items(None),
            Request::DeleteItem(id) => self.delete_items(Some(id)),
            Request::Delete(what) => self.delete(what),
            Request::HidePanel(p) => self.show_panel(p, false),
            Request::ShowMissingFonts => self.show_missing_fonts(),
            Request::Effect(what, to) => self.apply_effect(what, to),
            Request::DeletePreset(i) => self.delete_preset(i),
            Request::Track(ask) => self.track(ask),
        }
    }

    /// Select the texts whose fonts are not on this computer, in the open composition or in
    /// the first one that has any, with the panel to choose another font for all of them.
    fn show_missing_fonts(&mut self) {
        let Some(s) = &self.session else {
            return;
        };
        let p = s.doc.project();
        let lost = self.gone.fonts();
        let texts = |c: &mish_core::Comp| -> Vec<Id> {
            let without =
                |l: &mish_core::Layer| crate::gone::fonts_of(l).iter().any(|f| lost.contains(*f));
            let all = c.layers_in_order().filter(|(_, l)| without(l));
            all.map(|(id, _)| id).collect()
        };
        let open = self.active_comp.and_then(|id| Some((id, p.comp(id)?)));
        let all = p.comps().map(|(id, _, c)| (id, c));
        let found = open
            .into_iter()
            .chain(all)
            .map(|(id, c)| (id, texts(c)))
            .find(|(_, texts)| !texts.is_empty());
        if let Some((comp, texts)) = found {
            self.active_comp = Some(comp);
            self.timelines.entry(comp).or_default().choose(texts);
            self.show_panel(crate::panels::Panel::Character, true);
        }
    }

    /// A composition the size, rate and length of a footage item, with it as a layer.
    pub(super) fn comp_from_footage(&mut self, item: Id) {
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
            f.rate().unwrap_or(m.frame_rate)
        } else {
            base.frame_rate
        };
        let duration = if let Some(length) = f.length() {
            // Whole frames, at least the footage's length.
            let frames = (length.as_seconds_f64() * rate.as_f64() - 1e-6)
                .ceil()
                .max(1.0) as i64;
            rate.frame_to_time(frames)
        } else {
            base.duration
        };
        let settings = CompSettings {
            width: if m.width > 0 { m.width } else { base.width },
            height: if m.height > 0 { m.height } else { base.height },
            pixel_aspect: f.pixel_aspect,
            frame_rate: rate,
            duration,
            ..base
        };
        let comp = p.peek_id();
        let layer = mish_media::source::footage_layer(&it.name, item, f, &settings);
        let (name, parent) = (it.name.clone(), it.parent);
        s.apply_in(
            Command::Batch {
                label: "cmd-new-composition".into(),
                commands: vec![
                    Command::AddComp {
                        id: comp,
                        name,
                        parent,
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

    /// The open project is this file, however its path is written.
    fn has_open(&self, path: &Path) -> bool {
        let open = self.session.as_ref().and_then(|s| s.path.as_deref());
        let real = |p: &Path| p.canonicalize().unwrap_or_else(|_| p.to_path_buf());
        open.is_some_and(|open| real(open) == real(path))
    }

    /// What the system asks for: the window comes to the front with that project. Of several
    /// it shows the last. True if there was one.
    pub(super) fn open_asked(&mut self) -> bool {
        let asked = self.asked.as_ref().and_then(|a| a.try_iter().last());
        let Some(path) = asked else {
            return false;
        };
        for c in [
            egui::ViewportCommand::Minimized(false),
            egui::ViewportCommand::Focus,
        ] {
            self.ctx.send_viewport_cmd(c);
        }
        // Whoever double-clicks the project they work on wants to see it, not to lose changes.
        if !self.has_open(&path) {
            self.leave(After::Open(path));
        }
        true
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
        if ctx.input(|i| i.viewport().close_requested()) {
            self.put_expression();
        }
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
