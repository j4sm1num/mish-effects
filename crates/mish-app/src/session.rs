// SPDX-License-Identifier: GPL-3.0-only
//! An open project: the document with its history, its file and its crash journal.

use crate::i18n::{command_error, command_label, tr, trf};
use mish_core::{Command, Doc};
use mish_project::journal::{self, Journal};
use std::path::{Path, PathBuf};

pub struct Session {
    /// The project file; `None` until a new project is first saved.
    pub path: Option<PathBuf>,
    pub doc: Doc,
    /// Created on the first change, so opening a file leaves nothing next to it.
    journal: Option<Journal>,
    /// Hash base for a new journal: the bytes of the file on disk.
    saved_bytes: Option<Vec<u8>>,
    saved_revision: u64,
    pub status: String,
}

impl Session {
    /// Open a project, replaying its journal if the last session did not end with a save.
    pub fn open(path: &Path) -> Result<Session, String> {
        let jpath = journal::journal_path(path);
        let shown = path.display();
        match journal::recover(path, &jpath) {
            Ok(Some(rec)) if rec.replayed > 0 => {
                let journal = Journal::open_append(&jpath)
                    .map_err(|e| format!("{}: {e}", jpath.display()))?;
                let status = trf(
                    "status-recovered",
                    &[
                        ("n", (rec.replayed as i64).into()),
                        ("skipped", (rec.skipped as i64).into()),
                    ],
                );
                return Ok(Session {
                    path: Some(path.to_path_buf()),
                    doc: rec.doc,
                    journal: Some(journal),
                    saved_bytes: std::fs::read(path).ok(),
                    // The recovered changes are not saved yet.
                    saved_revision: u64::MAX,
                    status,
                });
            }
            Ok(_) => {}
            Err(e) => eprintln!("warning: journal not used: {e}"),
        }
        let bytes = std::fs::read(path).map_err(|e| format!("{shown}: {e}"))?;
        let project = mish_project::from_bytes(&bytes, &mish_project::base_dir(path))
            .map_err(|e| format!("{shown}: {e}"))?;
        Ok(Session {
            path: Some(path.to_path_buf()),
            doc: Doc::new(project),
            journal: None,
            saved_bytes: Some(bytes),
            saved_revision: 0,
            status: String::new(),
        })
    }

    /// A new, empty project with no file yet. It has no crash journal until it is saved:
    /// the journal lives next to the project file.
    pub fn untitled() -> Session {
        Session {
            path: None,
            doc: Doc::new(mish_core::Project::new()),
            journal: None,
            saved_bytes: None,
            saved_revision: 0,
            status: String::new(),
        }
    }

    /// The file name, or "Untitled".
    pub fn title(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| tr("untitled").to_owned())
    }

    pub fn is_dirty(&self) -> bool {
        self.doc.revision() != self.saved_revision
    }

    /// Apply as part of a drag: commands of one gesture make one undo step.
    pub fn apply_in(&mut self, cmd: Command, gesture: Option<mish_core::history::Gesture>) {
        if let Err(e) = self.doc.apply_in(cmd, gesture) {
            self.status = command_error(&e);
        }
    }

    pub fn undo(&mut self) {
        let label = self.doc.undo_label().map(str::to_owned);
        if self.doc.undo() {
            let what = command_label(label.as_deref().unwrap_or_default());
            self.status = trf("status-undone", &[("what", what.into())]);
        }
    }

    pub fn redo(&mut self) {
        let label = self.doc.redo_label().map(str::to_owned);
        if self.doc.redo() {
            let what = command_label(label.as_deref().unwrap_or_default());
            self.status = trf("status-redone", &[("what", what.into())]);
        }
    }

    /// Write pending events to the journal. Called once per frame.
    pub fn flush_journal(&mut self) {
        let events = self.doc.take_events();
        if events.is_empty() {
            return;
        }
        let Some(path) = &self.path else {
            return;
        };
        if self.journal.is_none() {
            let jpath = journal::journal_path(path);
            match Journal::create(&jpath, self.saved_bytes.as_deref()) {
                Ok(j) => self.journal = Some(j),
                Err(e) => {
                    self.status = trf("status-journal-failed", &[("why", e.to_string().into())]);
                    return;
                }
            }
        }
        if let Some(j) = &mut self.journal
            && let Err(e) = j.append(&events)
        {
            self.status = trf("status-journal-failed", &[("why", e.to_string().into())]);
        }
    }

    /// Save to the project's file. False when it has none yet: ask where, then
    /// [`Session::save_as`].
    pub fn save(&mut self) -> bool {
        let Some(path) = self.path.clone() else {
            return false;
        };
        self.flush_journal();
        self.write(&path);
        true
    }

    /// Save to a new file, which becomes the project's file.
    pub fn save_as(&mut self, path: &Path) {
        // The journal belongs to the old file; its changes are in the new one now.
        if let Some(j) = self.journal.take()
            && let Err(e) = j.discard()
        {
            eprintln!("warning: journal not removed: {e}");
        }
        self.path = Some(path.to_path_buf());
        self.write(path);
    }

    fn write(&mut self, path: &Path) {
        match mish_project::save(self.doc.project(), path) {
            Ok(bytes) => {
                self.saved_revision = self.doc.revision();
                self.saved_bytes = Some(bytes);
                // Everything is in the file now; the journal starts over with the next change.
                if let Some(j) = self.journal.take()
                    && let Err(e) = j.discard()
                {
                    eprintln!("warning: journal not removed: {e}");
                }
                self.status = trf(
                    "status-saved",
                    &[("path", path.display().to_string().into())],
                );
            }
            Err(e) => self.status = trf("status-save-failed", &[("why", e.to_string().into())]),
        }
    }
}
