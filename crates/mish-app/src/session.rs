// SPDX-License-Identifier: GPL-3.0-only
//! An open project: the document with its history, its file and its crash journal.

use crate::i18n::{command_error, command_label, tr, trf};
use mish_core::{Command, Doc};
use mish_project::journal::{self, Writer};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub struct Session {
    /// The project file; `None` until a new project is first saved.
    pub path: Option<PathBuf>,
    pub doc: Doc,
    journal: Writer,
    /// The journal was started: on the first change, so opening a file leaves nothing next
    /// to it.
    journaling: bool,
    /// Hash base for a new journal: the bytes of the file on disk.
    saved_bytes: Option<Arc<Vec<u8>>>,
    saved_revision: u64,
    pub status: String,
}

/// Why a project was not saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotSaved {
    /// It has no file yet: ask where, then [`Session::save_as`].
    NoFile,
    /// Writing failed; the status says why.
    Failed,
}

impl Session {
    /// Open a project, replaying its journal if the last session did not end with a save.
    pub fn open(path: &Path) -> Result<Session, String> {
        let jpath = journal::journal_path(path);
        match journal::recover(path, &jpath) {
            Ok(Some(rec)) if rec.replayed > 0 => {
                let mut journal = Writer::default();
                journal.resume(jpath, rec.good);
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
                    journal,
                    journaling: true,
                    saved_bytes: std::fs::read(path).ok().map(Arc::new),
                    // The recovered changes are not saved yet.
                    saved_revision: u64::MAX,
                    status,
                });
            }
            Ok(_) => {}
            Err(e) => eprintln!("warning: journal not used: {e}"),
        }
        Session::open_saved(path)
    }

    /// Open a project as it was last saved, whatever its journal says.
    pub fn open_saved(path: &Path) -> Result<Session, String> {
        let shown = path.display();
        let bytes = std::fs::read(path).map_err(|e| format!("{shown}: {e}"))?;
        let project = mish_project::from_bytes(&bytes, &mish_project::base_dir(path))
            .map_err(|e| format!("{shown}: {e}"))?;
        Ok(Session {
            path: Some(path.to_path_buf()),
            doc: Doc::new(project),
            journal: Writer::default(),
            journaling: false,
            saved_bytes: Some(Arc::new(bytes)),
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
            journal: Writer::default(),
            journaling: false,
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

    /// Apply as part of a drag: commands of one gesture make one undo step. False if the
    /// command was refused; the status bar says why.
    pub fn apply_in(&mut self, cmd: Command, gesture: Option<mish_core::history::Gesture>) -> bool {
        match self.doc.apply_in(cmd, gesture) {
            Ok(_) => true,
            Err(e) => {
                self.status = command_error(&e);
                false
            }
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

    /// Hand pending events to the journal. Called once per frame; never waits for the disk.
    pub fn flush_journal(&mut self) {
        if let Some(why) = self.journal.problem() {
            self.status = trf("status-journal-failed", &[("why", why.into())]);
        }
        let events = self.doc.take_events();
        let Some(path) = &self.path else {
            return;
        };
        if events.is_empty() {
            return;
        }
        if !self.journaling {
            let at = journal::journal_path(path);
            self.journal.start(at, self.saved_bytes.clone());
            self.journaling = true;
        }
        self.journal.append(events);
    }

    /// Save to the project's file.
    pub fn save(&mut self) -> Result<(), NotSaved> {
        let path = self.path.clone().ok_or(NotSaved::NoFile)?;
        self.flush_journal();
        self.write(&path)
    }

    /// Save to a new file, which becomes the project's file once it is written.
    pub fn save_as(&mut self, path: &Path) -> Result<(), NotSaved> {
        self.flush_journal();
        self.write(path)?;
        self.path = Some(path.to_path_buf());
        Ok(())
    }

    /// The changes since the last save are not wanted: they must not come back when the
    /// project is opened again.
    pub fn abandon(&mut self) {
        self.doc.take_events();
        self.forget_journal();
    }

    fn forget_journal(&mut self) {
        if std::mem::take(&mut self.journaling) {
            self.journal.discard();
        }
    }

    fn write(&mut self, path: &Path) -> Result<(), NotSaved> {
        match mish_project::save(self.doc.project(), path) {
            Ok(bytes) => {
                self.saved_revision = self.doc.revision();
                self.saved_bytes = Some(Arc::new(bytes));
                // Everything is in the file now; the journal starts over with the next change.
                self.forget_journal();
                self.status = trf(
                    "status-saved",
                    &[("path", path.display().to_string().into())],
                );
                Ok(())
            }
            Err(e) => {
                self.status = trf("status-save-failed", &[("why", e.to_string().into())]);
                Err(NotSaved::Failed)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::Id;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("mish-session-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("folder");
        d
    }

    fn add(s: &mut Session, name: &str) {
        let id = s.doc.project().peek_id();
        let cmd = Command::AddFolder {
            id,
            name: name.into(),
            parent: None,
        };
        s.apply_in(cmd, None);
        s.flush_journal();
    }

    fn names(s: &Session) -> Vec<String> {
        let items = &s.doc.project().items;
        items.values().map(|i| i.name.clone()).collect()
    }

    #[test]
    fn a_failed_save_as_keeps_the_file_and_its_journal() {
        let dir = scratch("failed");
        let file = dir.join("a.mish");
        let mut s = Session::untitled();
        assert_eq!(s.save(), Err(NotSaved::NoFile));
        add(&mut s, "saved");
        s.save_as(&file).expect("saved");
        add(&mut s, "not saved");
        let nowhere = dir.join("no such folder").join("b.mish");
        assert_eq!(s.save_as(&nowhere), Err(NotSaved::Failed));
        assert_eq!(s.path.as_deref(), Some(&*file));
        assert!(s.is_dirty());
        add(&mut s, "after");
        // The program dies here.
        drop(s);
        let back = Session::open(&file).expect("opens");
        assert_eq!(names(&back), ["saved", "not saved", "after"]);
        assert!(back.is_dirty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn abandoned_changes_do_not_come_back() {
        let dir = scratch("abandoned");
        let file = dir.join("a.mish");
        let mut s = Session::untitled();
        add(&mut s, "kept");
        s.save_as(&file).expect("saved");
        add(&mut s, "not wanted");
        assert_eq!(names(&Session::open_saved(&file).expect("opens")), ["kept"]);
        s.abandon();
        drop(s);
        assert!(!journal::journal_path(&file).exists());
        assert_eq!(names(&Session::open(&file).expect("opens")), ["kept"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_project_recovered_twice_keeps_both_parts() {
        let dir = scratch("twice");
        let file = dir.join("a.mish");
        let mut s = Session::untitled();
        s.save_as(&file).expect("saved");
        add(&mut s, "first");
        drop(s);
        // The program died while it wrote the next line.
        let at = journal::journal_path(&file);
        let mut text = std::fs::read(&at).expect("journal");
        text.extend_from_slice(b"{\"ev\":\"apply\",\"cmd\":{\"op\":\"add_fol");
        std::fs::write(&at, text).expect("written");
        let mut s = Session::open(&file).expect("opens");
        assert_eq!(names(&s), ["first"]);
        assert_eq!(s.doc.project().peek_id(), Id(2));
        add(&mut s, "second");
        drop(s);
        let s = Session::open(&file).expect("opens");
        assert_eq!(names(&s), ["first", "second"]);
        let _ = std::fs::remove_dir_all(dir);
    }
}
