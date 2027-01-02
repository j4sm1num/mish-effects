// SPDX-License-Identifier: GPL-3.0-only
//! Footage of the project: how it is read, other files for it, files that moved, and a
//! copy of the project with everything it uses.

use super::MishApp;
use crate::actions::Action;
use crate::dialogs::Dialog;
use crate::files::{self, Progress};
use crate::footage::{self, Form};
use crate::i18n::{tr, trf};
use crate::proxies::Job;
use crate::why::why;
use mish_core::command::Command;
use mish_core::project::{Footage, ItemKind};
use mish_core::{Id, Project};
use mish_export::ExportError;
use mish_project::collect::CollectReport;
use mish_project::relink;
use std::path::PathBuf;

/// A size in the unit that fits it.
pub(crate) fn size(bytes: u64) -> String {
    let mb = bytes as f64 / 1e6;
    let (key, n) = if mb < 1000.0 {
        ("size-mb", mb)
    } else {
        ("size-gb", mb / 1000.0)
    };
    trf(key, &[("n", format!("{n:.1}").into())])
}

/// The settings window for footage among `items`, `main` first.
pub(super) fn settings_of(p: &Project, items: &[Id], main: Id) -> Dialog {
    use mish_color::ColorEngine;
    let spaces = match p.settings.working_space {
        Some(_) => mish_color::Ocio::new().spaces(mish_color::ACES_2_0),
        None => Ok(Vec::new()),
    };
    match Form::new(p, items, main, spaces.unwrap_or_default()) {
        Some(f) => Dialog::Footage(Box::new(f)),
        None => Dialog::None,
    }
}

impl MishApp {
    /// The footage among the selected items, the one chosen last first.
    fn chosen_footage<'a>(&self, p: &'a Project) -> Vec<(Id, &'a Footage)> {
        let main = self.project.main();
        let mut ids: Vec<Id> = self.project.selected.iter().copied().collect();
        ids.sort_by_key(|i| Some(*i) != main);
        let of = |id: Id| match &p.items.get(&id)?.kind {
            ItemKind::Footage(f) => Some((id, f)),
            _ => None,
        };
        ids.into_iter().filter_map(of).collect()
    }

    pub(super) fn can_footage(&self, a: Action) -> bool {
        let Some(p) = self.session.as_ref().map(|s| s.doc.project()) else {
            return false;
        };
        match a {
            Action::Collect => !self.jobs.busy(),
            Action::FindMissing => !self.jobs.busy() && self.gone.count(p) > 0,
            Action::ReplaceFootage => !self.jobs.busy() && self.chosen_footage(p).len() == 1,
            Action::UseProxy => self
                .chosen_footage(p)
                .iter()
                .any(|(_, f)| f.proxy.is_some()),
            Action::MakeProxy => !self.without_proxy(p).is_empty(),
            _ => !self.chosen_footage(p).is_empty(),
        }
    }

    pub(super) fn footage_dialog(&mut self) {
        let Some(p) = self.session.as_ref().map(|s| s.doc.project()) else {
            return;
        };
        let items: Vec<Id> = self.chosen_footage(p).into_iter().map(|(i, _)| i).collect();
        let Some(main) = items.first() else { return };
        self.dialog = settings_of(p, &items, *main);
        if let Dialog::Footage(form) = &self.dialog
            && let Some(file) = form.unlisted()
        {
            self.jobs.ask_for_parts(file.to_owned());
        }
    }

    pub(super) fn accept_footage(&mut self, f: &Form) {
        let Some(s) = &mut self.session else { return };
        let (label, commands) = ("cmd-footage".into(), f.commands(s.doc.project()));
        if !commands.is_empty() {
            s.apply_in(Command::Batch { label, commands }, None);
        }
    }

    /// Show the selected footage from its proxies, or all of it from the originals.
    pub(super) fn toggle_proxy(&mut self) {
        let Some(s) = &self.session else { return };
        let mut all = self.chosen_footage(s.doc.project());
        all.retain(|(_, f)| f.proxy.is_some());
        let on = !all.iter().all(|(_, f)| f.use_proxy);
        let commands: Vec<Command> = all
            .into_iter()
            .filter(|(_, f)| f.use_proxy != on)
            .map(|(id, f)| {
                let mut footage = f.clone();
                footage.use_proxy = on;
                Command::SetFootage { id, footage }
            })
            .collect();
        let label = "cmd-proxy".into();
        if let Some(s) = &mut self.session {
            s.apply_in(Command::Batch { label, commands }, None);
        }
    }

    /// The selected footage that a proxy can be made of.
    fn without_proxy<'a>(&self, p: &'a Project) -> Vec<(Id, &'a Footage)> {
        let mut all = self.chosen_footage(p);
        let free = |id| !self.proxies.has(id);
        all.retain(|(id, f)| crate::proxies::wanted(f, &self.gone) && free(*id));
        all
    }

    /// Make lighter copies of the selected footage, beside its files or, where nothing can be
    /// written, beside the project.
    pub(super) fn make_proxies(&mut self) {
        let Some(s) = &self.session else { return };
        let p = s.doc.project();
        let beside = |file: &std::path::Path| file.parent().map(std::path::Path::to_path_buf);
        let mut jobs: Vec<Job> = Vec::new();
        for (id, f) in self.without_proxy(p) {
            let own = beside(f.path.as_ref());
            jobs.push(Job {
                project: self.generation,
                item: id,
                name: p
                    .items
                    .get(&id)
                    .map_or_else(String::new, |i| i.name.to_string()),
                footage: f.clone(),
                places: own
                    .into_iter()
                    .chain(s.path.as_deref().and_then(beside))
                    .collect(),
            });
        }
        for j in jobs {
            self.proxies.add(j);
        }
    }

    /// Proxies that have ended since the last frame.
    pub(super) fn poll_proxies(&mut self) {
        let Some((job, made)) = self.proxies.poll() else {
            return;
        };
        let name = || ("name", job.name.as_str().into());
        // Another project is open.
        let here = job.project == self.generation;
        let made = match made {
            Ok(made) => made,
            Err(e) => {
                if here {
                    self.notice = Some(match e {
                        ExportError::Stopped => tr("status-proxy-stopped").to_owned(),
                        e => trf("status-proxy-failed", &[name(), ("why", why(&e).into())]),
                    });
                }
                return;
            }
        };
        let item = self.session.as_ref().filter(|_| here);
        let item = item.and_then(|s| s.doc.project().items.get(&job.item));
        let now = match item.map(|i| &i.kind) {
            // What was chosen for it meanwhile stays.
            Some(ItemKind::Footage(f))
                if (&f.path, f.sequence, &f.layer, &f.proxy)
                    == (
                        &job.footage.path,
                        job.footage.sequence,
                        &job.footage.layer,
                        &job.footage.proxy,
                    ) =>
            {
                f.clone()
            }
            _ => {
                crate::proxies::discard(&made.path);
                return;
            }
        };
        let footage = Footage {
            proxy: Some(made.path.to_string_lossy().into_owned()),
            use_proxy: true,
            ..now
        };
        let c = Command::Batch {
            label: "cmd-make-proxy".into(),
            commands: vec![Command::SetFootage {
                id: job.item,
                footage,
            }],
        };
        if let Some(s) = &mut self.session {
            s.apply_in(c, None);
        }
        let mut said = trf("status-proxy-made", &[name()]);
        if made.lost > 0 {
            let n = [("n", (made.lost as i64).into())];
            said = format!("{said}. {}", trf("status-proxy-lost", &n));
        }
        self.notice = Some(said);
    }

    pub(super) fn replace_dialog(&mut self) {
        let Some(p) = self.session.as_ref().map(|s| s.doc.project()) else {
            return;
        };
        if let [(id, f)] = self.chosen_footage(p).as_slice()
            && let Some(new) = files::pick_replacement(&f.path)
        {
            self.replace_file(*id, new);
        }
    }

    /// Read a file to be shown by an item in place of its own.
    pub(super) fn replace_file(&mut self, item: Id, file: PathBuf) {
        self.notice = Some(tr("status-looking").to_owned());
        self.jobs.look_to_replace(file, item);
    }

    pub(super) fn replace_read(&mut self, item: Id, new: Footage) {
        let Some(s) = &mut self.session else { return };
        let (label, commands) = (
            "cmd-replace-footage".into(),
            footage::replace(s.doc.project(), item, new),
        );
        if !commands.is_empty() && s.apply_in(Command::Batch { label, commands }, None) {
            self.notice = Some(tr("status-replaced").to_owned());
        }
    }

    pub(super) fn find_missing_dialog(&mut self) {
        if let Some(folder) = files::pick_folder("dialog-find-title") {
            self.find_missing(folder);
        }
    }

    pub(super) fn find_missing(&mut self, folder: PathBuf) {
        if let Some(s) = &self.session {
            self.notice = Some(tr("status-finding").to_owned());
            self.jobs.relink(s.doc.project().clone(), folder);
        }
    }

    pub(super) fn relinked(&mut self, found: &[relink::Found], lost: usize) {
        let Some(s) = &mut self.session else { return };
        let p = s.doc.project();
        // What was changed meanwhile stays as it is.
        let still = |f: &&relink::Found| match p.items.get(&f.item).map(|i| &i.kind) {
            Some(ItemKind::Footage(x)) if f.proxy => x.proxy.as_ref() == Some(&f.old),
            Some(ItemKind::Footage(x)) => x.path == f.old,
            _ => false,
        };
        let found: Vec<relink::Found> = found.iter().filter(still).cloned().collect();
        let commands: Vec<Command> = relink::apply(p, &found)
            .into_iter()
            .map(|(id, footage)| Command::SetFootage { id, footage })
            .collect();
        if !commands.is_empty() {
            let label = "cmd-find-missing-footage".into();
            s.apply_in(Command::Batch { label, commands }, None);
        }
        let n = [
            ("n", (found.len() as i64).into()),
            ("all", (lost as i64).into()),
        ];
        self.notice = Some(trf("status-found", &n));
    }

    pub(super) fn collect_dialog(&mut self) {
        if let Some(folder) = files::pick_folder("dialog-collect-title") {
            self.collect_into(folder);
        }
    }

    pub(super) fn collect_into(&mut self, folder: PathBuf) {
        if let Some(s) = &self.session {
            let name = s.title();
            let name = name.strip_suffix(".mish").unwrap_or(&name);
            // The name of a copy can have what file names cannot.
            let name = name.replace(['<', '>', ':', '"', '/', '\\', '|', '?', '*'], "-");
            self.notice = None;
            self.jobs.collect(s.doc.project().clone(), name, folder);
        }
    }

    pub(super) fn collected(&mut self, r: Result<CollectReport, files::NotCollected>) {
        self.notice = Some(match r {
            Err(files::NotCollected::Stopped) => tr("status-collect-stopped").to_owned(),
            Err(files::NotCollected::Failed(why)) => {
                trf("status-collect-failed", &[("why", why.into())])
            }
            Ok(r) => {
                let path = r.project_file.display().to_string();
                let mut text = trf(
                    "status-collected",
                    &[
                        ("n", (r.files_copied as i64).into()),
                        ("size", size(r.bytes_copied).into()),
                        ("path", path.into()),
                    ],
                );
                if !r.missing.is_empty() {
                    let n = [("n", (r.missing.len() as i64).into())];
                    text = format!("{text}. {}", trf("status-collect-missing", &n));
                }
                text
            }
        });
    }

    /// How far the proxies are, with a way to stop them.
    pub(super) fn making_proxies(&mut self, ui: &mut egui::Ui) {
        let Some((name, Progress { done, all }, waiting)) = self.proxies.now() else {
            return;
        };
        let percent = (done as f64 / all.max(1) as f64 * 100.0) as i64;
        let mut text = trf("status-proxy", &[("percent", percent.into())]);
        if waiting > 0 {
            let n = [("n", (waiting as i64).into())];
            text = format!("{text}, {}", trf("status-proxy-more", &n));
        }
        ui.add_space(8.0);
        ui.label(egui::RichText::new(text).size(11.0))
            .on_hover_text(name);
        // Files may be copied at the same time, with a link of their own.
        let stop = egui::RichText::new(tr("button-cancel")).size(11.0);
        let stop = ui.push_id("proxies", |ui| ui.link(stop)).inner;
        if stop.clicked() {
            self.proxies.stop();
        }
    }

    /// How far collecting is, with a way to stop it.
    pub(super) fn collecting(&self, ui: &mut egui::Ui) {
        let Some(progress) = self.jobs.collecting() else {
            return;
        };
        let Progress { done, all } = progress.now();
        let percent = (done as f64 / all.max(1) as f64 * 100.0) as i64;
        let text = trf("status-collecting", &[("percent", percent.into())]);
        ui.add_space(8.0);
        ui.label(egui::RichText::new(text).size(11.0));
        let stop = egui::RichText::new(tr("button-cancel")).size(11.0);
        if ui.link(stop).clicked() {
            progress.stop();
        }
        let soon = std::time::Duration::from_millis(200);
        ui.ctx().request_repaint_after(soon);
    }
}
