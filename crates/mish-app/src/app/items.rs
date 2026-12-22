// SPDX-License-Identifier: GPL-3.0-only
//! Items of the project: importing files and folders, new folders, and what the keys and
//! menus do while the Project panel is the one in use.

use super::MishApp;
use crate::actions::Action;
use crate::dialogs::{Dialog, SequencesForm};
use crate::files;
use crate::i18n::{tr, trf};
use crate::panels::Panel;
use crate::project_panel::{self, Deletion};
use mish_core::command::Command;
use mish_core::project::ItemKind;
use mish_core::{FrameRate, Id};
use std::path::PathBuf;

/// A name from a file system, which may have characters that names here do not.
fn clean(name: &str) -> String {
    name.chars().filter(|c| !c.is_control()).collect()
}

impl MishApp {
    /// The Project panel was clicked last, so editing keys are about its items.
    pub(super) fn on_items(&self) -> bool {
        let Some(path) = self.dock.focused_leaf() else {
            return false;
        };
        let mut leaves = self.dock.iter_leaves();
        let leaf = leaves.find(|(p, _)| *p == path);
        leaf.and_then(|(_, l)| l.tabs.get(l.active.0)) == Some(&Panel::Project)
    }

    /// Whether an action about items can run; none if it is about something else.
    pub(super) fn enabled_on_items(&self, a: Action) -> Option<bool> {
        match a {
            Action::Delete | Action::RenameLayer | Action::Deselect => {
                Some(!self.project.selected.is_empty())
            }
            Action::SelectAll => Some(
                self.session
                    .as_ref()
                    .is_some_and(|s| !s.doc.project().items.is_empty()),
            ),
            _ => None,
        }
    }

    /// Do an action with the selected items. False if it is about something else.
    pub(super) fn run_on_items(&mut self, a: Action) -> bool {
        let Some(s) = &self.session else {
            return false;
        };
        let p = s.doc.project();
        match a {
            Action::Delete => self.delete_items(),
            Action::RenameLayer => {
                if let Some(id) = self.project.main() {
                    self.project.rename(p, id);
                }
            }
            Action::Deselect => self.project.selected.clear(),
            // Those in the list: nobody deletes what they do not see.
            Action::SelectAll => {
                let rows = self.project.rows(p);
                self.project.selected = rows.into_iter().map(|r| r.item).collect();
            }
            _ => return false,
        }
        true
    }

    /// Delete the selected items; asks first if layers go with them.
    pub(super) fn delete_items(&mut self) {
        let Some(s) = &self.session else { return };
        let d = project_panel::deletion(s.doc.project(), &self.project.selected);
        if d.layers > 0 {
            self.dialog = Dialog::DeleteItems(d);
        } else if d.items > 0 {
            self.apply_deletion(d);
        }
    }

    pub(super) fn apply_deletion(&mut self, d: Deletion) {
        let Some(s) = &mut self.session else { return };
        let (label, commands) = ("cmd-delete-item".into(), d.commands);
        if s.apply_in(Command::Batch { label, commands }, None) {
            self.project.selected.clear();
            let n = [("n", (d.items as i64).into())];
            self.notice = Some(trf("status-items-deleted", &n));
            if self.comp_info().is_none() {
                self.playback = None;
            }
        }
    }

    /// A folder where the selection is, with its name ready to be typed.
    pub(super) fn new_folder(&mut self) {
        let Some(s) = &mut self.session else { return };
        let p = s.doc.project();
        let (id, parent) = (p.peek_id(), self.project.folder(p));
        let name = tr("project-folder-name").to_owned();
        if !s.apply_in(Command::AddFolder { id, name, parent }, None) {
            return;
        }
        self.project.choose([id]);
        self.project.rename(s.doc.project(), id);
        match self.dock.find_tab(&Panel::Project) {
            Some(tab) => {
                let _ = self.dock.set_active_tab(tab);
            }
            None => self.show_panel(Panel::Project, true),
        }
    }

    pub(super) fn import_dialog(&mut self) {
        self.import(files::pick_media());
    }

    /// Import files and folders.
    pub(super) fn import(&mut self, paths: Vec<PathBuf>) {
        let Some(s) = self.session.as_ref().filter(|_| !paths.is_empty()) else {
            return;
        };
        let into = self.project.folder(s.doc.project());
        self.notice = Some(tr("status-looking").to_owned());
        self.jobs.look(paths, into);
    }

    /// The files to import are known. Numbered pictures can be meant either way: ask.
    pub(super) fn import_found(&mut self, plan: files::Plan) {
        let rate = self
            .active_comp
            .and_then(|id| self.session.as_ref()?.doc.project().comp(id))
            .map_or(FrameRate::FPS_30, |c| c.settings.frame_rate);
        // In place of another sequence: as fast as that one.
        let old = plan.replace.and_then(|id| {
            let p = self.session.as_ref()?.doc.project();
            match &p.items.get(&id)?.kind {
                ItemKind::Footage(f) => f.frame_rate.filter(|_| f.sequence.is_some()),
                _ => None,
            }
        });
        let rate = old.unwrap_or(rate);
        if plan.sequences().next().is_some() {
            self.notice = None;
            self.dialog = Dialog::Sequences(SequencesForm { plan, rate });
        } else {
            self.read_found(plan, rate);
        }
    }

    pub(super) fn read_found(&mut self, plan: files::Plan, rate: FrameRate) {
        if plan.entries.is_empty() && plan.failed.is_empty() {
            self.notice = Some(tr("status-nothing-to-import").to_owned());
            return;
        }
        let managed = self
            .session
            .as_ref()
            .is_some_and(|s| s.doc.project().settings.working_space.is_some());
        let n = plan.entries.len() as i64;
        self.notice = Some(trf("status-importing", &[("n", n.into())]));
        self.jobs.import(plan, managed, rate);
    }

    pub(super) fn add_imported(&mut self, mut batch: files::Batch) {
        if let Some(item) = batch.replace
            && batch.files.iter().any(|f| f.result.is_ok())
        {
            let read = batch.files.drain(..).find_map(|f| f.result.ok());
            if let Some((_, footage)) = read {
                self.replace_read(item, footage);
            }
            return;
        }
        let Some(s) = &mut self.session else {
            return;
        };
        let p = s.doc.project();
        // The folder may have been deleted while the files were read.
        let into = batch.into.filter(|f| p.items.contains_key(f));
        let mut next = p.peek_id().0;
        let mut new_id = || {
            next += 1;
            Id(next - 1)
        };
        let mut commands = Vec::new();
        let read = batch.files.iter().filter(|f| f.result.is_ok());
        let used = files::used_folders(&batch.folders, read.map(|f| f.folder));
        let mut folders: Vec<Option<Id>> = Vec::new();
        for ((name, parent), used) in batch.folders.iter().zip(used) {
            let id = used.then(&mut new_id);
            if let Some(id) = id {
                commands.push(Command::AddFolder {
                    id,
                    name: clean(name),
                    parent: parent.and_then(|p| folders[p]).or(into),
                });
            }
            folders.push(id);
        }
        // What came in is selected: the folders chosen, or else the files.
        let mut top: Vec<Id> = batch
            .folders
            .iter()
            .zip(&folders)
            .filter(|((_, parent), _)| parent.is_none())
            .filter_map(|(_, id)| *id)
            .collect();
        let mut failed = Vec::new();
        let mut added = 0i64;
        for f in batch.files {
            match f.result {
                Ok((name, footage)) => {
                    let id = new_id();
                    added += 1;
                    if f.folder.is_none() {
                        top.push(id);
                    }
                    commands.push(Command::AddFootage {
                        id,
                        name: clean(&name),
                        parent: f.folder.and_then(|i| folders[i]).or(into),
                        footage,
                    });
                }
                Err(e) => failed.push(format!(
                    "{}: {e}",
                    f.path.file_name().map_or_else(
                        || f.path.display().to_string(),
                        |n| n.to_string_lossy().into_owned()
                    )
                )),
            }
        }
        if added > 0 {
            let label = "cmd-import".into();
            if s.apply_in(Command::Batch { label, commands }, None) {
                self.project.choose(top);
            }
        }
        self.notice = if failed.is_empty() {
            Some(trf("status-imported", &[("n", added.into())]))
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
}
