// SPDX-License-Identifier: GPL-3.0-only
//! The modal window that is open, and what follows from its buttons.

use super::MishApp;
use crate::dialogs::{self, After, Dialog, Outcome, UpdateAsk};
use crate::files::Told;
use crate::session::Session;
use crate::updates::{self, Mode};
use crate::workspace::Workspace;
use mish_core::command::Command;
use mish_core::history::Gesture;
use mish_core::project::ProjectSettings;

impl MishApp {
    fn accept_project(&mut self, next: &ProjectSettings) {
        let Some(s) = &mut self.session else { return };
        let p = s.doc.project();
        let guesses = crate::project_settings::guesses(p, next);
        let commands = crate::project_settings::commands(p, next);
        if commands.is_empty() {
            return;
        }
        let (label, gesture) = ("cmd-project-settings".into(), Gesture::fresh());
        let done = s.apply_in(Command::Batch { label, commands }, Some(gesture));
        if done && !guesses.is_empty() {
            self.jobs.ask_for_spaces(guesses, self.generation, gesture);
        }
    }

    /// The files were asked for their colour space. It belongs to the step that turned colour
    /// management on, if nothing was done since.
    pub(super) fn spaces_told(&mut self, told: &Told) {
        let Some(s) = &mut self.session else { return };
        if told.project != self.generation {
            return;
        }
        let commands = crate::project_settings::corrected(s.doc.project(), &told.spaces);
        if !commands.is_empty() {
            let label = "cmd-project-settings".into();
            s.apply_in(Command::Batch { label, commands }, Some(told.gesture));
        }
    }

    pub(super) fn dialogs(&mut self, ctx: &egui::Context) {
        // It waits for a window that was opened while the files were read.
        if !self.dialog.is_open() && !self.missed.0.is_empty() {
            self.dialog = Dialog::Missed(std::mem::take(&mut self.missed));
        }
        if !self.dialog.is_open()
            && let Some(lost) = self.lost.take()
        {
            self.dialog = Dialog::Lost(lost);
        }
        let outcome = match &mut self.dialog {
            Dialog::None => return,
            Dialog::Palette(st) => dialogs::palette(ctx, st, &self.keymap),
            Dialog::Settings(st) => {
                let v = self.viewer.as_ref();
                let now = v.map(crate::viewer::Viewer::cache).unwrap_or_default();
                let mut clear = false;
                st.picture_problem = self.backdrop.problem();
                let (s, most) = (&mut self.settings, self.most_scale);
                let o = crate::settings_window::show(ctx, st, s, most, &now, &mut clear);
                if clear && let Some(v) = v {
                    v.clear_cache();
                }
                o
            }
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
                let s = self.session.as_ref().map(|s| &s.doc.project().settings);
                let encoded = s.is_none_or(|s| s.working_space.is_none());
                let o = dialogs::comp(ctx, form, encoded, &mut self.settings.comp_sizes);
                if o == Outcome::Accept {
                    let form = form.clone();
                    self.dialog = Dialog::None;
                    self.accept_comp(&form);
                    return;
                }
                o
            }
            Dialog::Project(form) => {
                let o = crate::project_settings::dialog(ctx, form);
                if o == Outcome::Accept {
                    let next = form.now.clone();
                    self.dialog = Dialog::None;
                    self.accept_project(&next);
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
            Dialog::Sequences(form) => {
                let o = dialogs::sequences(ctx, form);
                if matches!(o, Outcome::Accept | Outcome::Discard) {
                    let mut form = form.clone();
                    self.dialog = Dialog::None;
                    if o == Outcome::Discard {
                        form.plan.separate();
                    }
                    self.read_found(form.plan, form.rate);
                    return;
                }
                o
            }
            Dialog::Footage(form) => {
                let o = crate::footage::dialog(ctx, form);
                if std::mem::take(&mut form.choose_proxy)
                    && let Some(file) = crate::files::pick_replacement(&form.now.path)
                {
                    let file = file.canonicalize().unwrap_or(file);
                    form.now.proxy = Some(crate::files::first_frame(&file, &form.now));
                    form.now.use_proxy = true;
                }
                if o == Outcome::Accept {
                    let form = form.clone();
                    self.dialog = Dialog::None;
                    self.accept_footage(&form);
                    return;
                }
                o
            }
            Dialog::DeleteItems(d) => {
                let o = dialogs::delete_items(ctx, d);
                if o == Outcome::Accept {
                    let d = std::mem::take(d);
                    self.dialog = Dialog::None;
                    self.apply_deletion(d);
                    return;
                }
                o
            }
            Dialog::Missed(m) => crate::drawings::missed(ctx, m),
            Dialog::Lost(l) => crate::drawings::lost(ctx, l),
            Dialog::Workspace(name) => {
                let known = &self.settings.workspaces;
                let o =
                    dialogs::naming(ctx, ["workspace-title", "workspace-replaces"], name, |n| {
                        known.has_own(n)
                    });
                if o == Outcome::Accept {
                    let now = Workspace::of(&self.dock);
                    self.settings.workspaces.save_as(name.trim(), now);
                }
                o
            }
            Dialog::Preset(form) => {
                let known = &self.browser.presets;
                let o = dialogs::naming(
                    ctx,
                    ["effects-preset-title", "effects-preset-replaces"],
                    &mut form.name,
                    |n| known.iter().any(|p| p.name == n),
                );
                if o == Outcome::Accept
                    && let Dialog::Preset(form) = std::mem::take(&mut self.dialog)
                {
                    self.save_preset(&form);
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
                let (o, ask) = dialogs::update(ctx, &self.updates);
                match ask {
                    UpdateAsk::Nothing => {}
                    UpdateAsk::Page => {
                        let page = self.updates.newer().map(|r| r.page.as_str());
                        ctx.open_url(egui::OpenUrl::new_tab(page.unwrap_or(updates::PAGE)));
                    }
                    UpdateAsk::Get => self.updates.get(),
                    UpdateAsk::Stop => self.updates.stop(),
                    UpdateAsk::Show => self.updates.show_package(),
                    UpdateAsk::Restart => {
                        // As any other way out: unsaved work is asked about first.
                        self.dialog = Dialog::None;
                        self.leave(After::Restart);
                        return;
                    }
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
}
