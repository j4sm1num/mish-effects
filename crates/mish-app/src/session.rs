// SPDX-License-Identifier: GPL-3.0-only
//! An open project: the document with its history, its file, its crash journal and its
//! earlier versions.
//!
//! Everything goes to disk on the journal's thread. A project without a file keeps its
//! journal in the program's data folder, so it survives a crash too.

use crate::i18n::{command_error, command_label, tr, trf};
use crate::why::why;
use mish_core::{Command, Doc};
use mish_project::journal::{self, Save, Writer};
use mish_project::store::{History, Lock, Store, Unsaved};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime};

/// What opening a project needs besides its path.
#[derive(Clone, Debug, Default)]
pub struct Access {
    /// The program's data folder; without it nothing is locked and no versions are kept.
    pub store: Option<Store>,
    /// The lock of the project already open in this window, which may be the same one.
    pub held: Option<Arc<Lock>>,
}

impl Access {
    fn enter(&self, path: &Path) -> Result<Option<Arc<Lock>>, InUse> {
        let Some(store) = &self.store else {
            return Ok(None);
        };
        if let Some(l) = &self.held
            && store.is_for(l, path)
        {
            return Ok(Some(l.clone()));
        }
        match store.lock(path) {
            Ok(Some(l)) => Ok(Some(Arc::new(l))),
            Ok(None) => Err(InUse),
            // A data folder that cannot be written must not keep projects from opening.
            Err(e) => {
                eprintln!("warning: {} is not locked: {e}", path.display());
                Ok(None)
            }
        }
    }
}

struct InUse;

/// Why a project was not opened.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenError {
    /// It is open in another window.
    InUse,
    Failed(Unread),
}

/// A project that could not be read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    pub path: PathBuf,
    pub why: String,
}

/// `path` could not be read because of `e`.
fn unread(path: &Path, e: &(dyn std::error::Error + 'static)) -> OpenError {
    OpenError::Failed(Unread {
        path: path.to_owned(),
        why: why(e),
    })
}

impl std::fmt::Display for Unread {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.path.display(), self.why)
    }
}

/// Why saving did not start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotSaved {
    /// It has no file yet: ask where, then [`Session::save_as`].
    NoFile,
    /// The file is open in another window; the status says so.
    InUse,
}

pub struct Session {
    /// The project file; `None` until a new project is first saved.
    pub path: Option<PathBuf>,
    pub doc: Doc,
    /// Dropped before the locks: its thread finishes what it was given.
    journal: Writer,
    saved_revision: u64,
    pub status: String,
    store: Option<Store>,
    lock: Option<Arc<Lock>>,
    /// Where a project without a file keeps its journal, from the first change.
    unsaved: Option<Unsaved>,
    /// What a copy without a file is called.
    name: Option<String>,
    /// Saves that have not ended.
    saving: usize,
    /// The file a "save as" is writing, and its lock.
    moving: Option<(PathBuf, Option<Arc<Lock>>)>,
    /// The state last put among the earlier versions, and since when there is a newer one.
    kept_revision: u64,
    changed: Option<Instant>,
}

impl Session {
    fn new(doc: Doc, store: Option<Store>) -> Session {
        Session {
            path: None,
            doc,
            journal: Writer::default(),
            saved_revision: 0,
            status: String::new(),
            store,
            lock: None,
            unsaved: None,
            name: None,
            saving: 0,
            moving: None,
            kept_revision: 0,
            changed: None,
        }
    }

    /// Open a project, replaying its journal if the last session did not end with a save.
    pub fn open(path: &Path, access: &Access) -> Result<Session, OpenError> {
        let lock = Session::enter(path, access)?;
        let jpath = journal::journal_path(path);
        match journal::recover(path, &jpath) {
            Ok(Some(rec)) if rec.replayed > 0 => {
                let mut s = Session::new(rec.doc, access.store.clone());
                s.path = Some(path.to_path_buf());
                s.lock = lock;
                s.recovered(jpath, rec.good, rec.replayed, rec.skipped);
                return Ok(s);
            }
            Ok(_) => {}
            Err(e) => eprintln!("warning: journal not used: {e}"),
        }
        Session::read(path, access, lock)
    }

    /// Open a project as it was last saved, whatever its journal says.
    pub fn open_saved(path: &Path, access: &Access) -> Result<Session, OpenError> {
        let lock = Session::enter(path, access)?;
        Session::read(path, access, lock)
    }

    /// Before anything is read: the journal of a project open elsewhere is being written.
    fn enter(path: &Path, access: &Access) -> Result<Option<Arc<Lock>>, OpenError> {
        std::fs::metadata(path).map_err(|e| unread(path, &e))?;
        access.enter(path).map_err(|InUse| OpenError::InUse)
    }

    fn read(path: &Path, access: &Access, lock: Option<Arc<Lock>>) -> Result<Session, OpenError> {
        let (project, bytes) = load(path, path)?;
        let mut s = Session::new(Doc::new(project), access.store.clone());
        s.path = Some(path.to_path_buf());
        s.lock = lock;
        s.journal
            .start(journal::journal_path(path), Some(Arc::new(bytes)));
        Ok(s)
    }

    /// The changes since the last save came back from a journal.
    fn recovered(&mut self, journal: PathBuf, good: u64, replayed: usize, skipped: usize) {
        self.journal.resume(journal, good);
        self.saved_revision = u64::MAX;
        self.kept_revision = u64::MAX;
        self.status = trf(
            "status-recovered",
            &[
                ("n", (replayed as i64).into()),
                ("skipped", (skipped as i64).into()),
            ],
        );
    }

    /// A new, empty project with no file yet.
    pub fn untitled_in(store: Option<Store>) -> Session {
        Session::new(Doc::new(mish_core::Project::new()), store)
    }

    /// A project without a file, with the content of `source`: the project `original`
    /// itself, or an earlier version of it. The original is never written to.
    pub fn copy(
        source: &Path,
        original: &Path,
        name: String,
        store: Option<Store>,
    ) -> Result<Session, OpenError> {
        let (project, _) = load(source, original)?;
        let mut s = Session::new(Doc::new(project), store);
        s.name = Some(name);
        // The journal needs what it starts from.
        if let Some(place) = s.store.as_ref().and_then(|st| st.new_unsaved().ok())
            && let Ok(bytes) = mish_project::save(s.doc.project(), &place.base())
        {
            s.journal.start(place.journal(), Some(Arc::new(bytes)));
            s.unsaved = Some(place);
        }
        Ok(s)
    }

    /// A project without a file that a killed program left behind. `None` if it had no
    /// changes, or a newer version of the program wrote it; that one stays where it is.
    pub fn left_behind(place: Unsaved, store: Store) -> Option<Session> {
        let at = place.journal();
        match journal::recover(&place.base(), &at) {
            Ok(Some(rec)) if rec.replayed > 0 => {
                let mut s = Session::new(rec.doc, Some(store));
                s.recovered(at, rec.good, rec.replayed, rec.skipped);
                s.unsaved = Some(place);
                Some(s)
            }
            Ok(Some(rec)) if rec.skipped == 0 => {
                place.remove();
                None
            }
            _ => {
                if !at.exists() {
                    place.remove();
                }
                None
            }
        }
    }

    /// When a project without a file was last changed.
    pub fn changed_at(&self) -> Option<SystemTime> {
        self.unsaved.as_ref()?.changed()
    }

    /// What opening another project in this window needs.
    pub fn access(&self) -> Access {
        Access {
            store: self.store.clone(),
            held: self.lock.clone(),
        }
    }

    fn history(&self, path: &Path) -> Option<History> {
        Some(self.store.as_ref()?.history(path))
    }

    /// The file name, the name of a copy, or "Untitled".
    pub fn title(&self) -> String {
        self.path
            .as_ref()
            .and_then(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .or_else(|| self.name.clone())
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

    /// Hand pending events to the journal. Called once per frame; never waits for the disk,
    /// except to make a folder on the first change of a project without a file.
    pub fn flush_journal(&mut self) {
        if let Some(e) = self.journal.problem() {
            self.status = trf("status-journal-failed", &[("why", why(&e).into())]);
        }
        let events = self.doc.take_events();
        if events.is_empty() {
            return;
        }
        if self.path.is_none() && self.unsaved.is_none() && self.moving.is_none() {
            let Some(store) = &self.store else {
                return;
            };
            match store.new_unsaved() {
                Ok(place) => {
                    self.journal.start(place.journal(), None);
                    self.unsaved = Some(place);
                }
                Err(e) => {
                    self.status = trf("status-journal-failed", &[("why", why(&e).into())]);
                    self.store = None;
                    return;
                }
            }
        }
        self.journal.append(events);
    }

    /// Start saving to the project's file; [`Session::poll`] tells how it ended.
    pub fn save(&mut self) -> Result<(), NotSaved> {
        // A "save as" under way decides where the project goes from now on.
        let moving = self.moving.as_ref().map(|(p, _)| p);
        let path = moving.or(self.path.as_ref()).cloned();
        self.write(path.ok_or(NotSaved::NoFile)?);
        Ok(())
    }

    /// Start saving to a new file, which becomes the project's file once it is written.
    pub fn save_as(&mut self, path: &Path) -> Result<(), NotSaved> {
        let Ok(lock) = self.access().enter(path) else {
            self.status = trf(
                "status-save-in-use",
                &[("path", path.display().to_string().into())],
            );
            return Err(NotSaved::InUse);
        };
        self.moving = Some((path.to_path_buf(), lock));
        self.write(path.to_path_buf());
        Ok(())
    }

    fn write(&mut self, path: PathBuf) {
        self.flush_journal();
        self.saving += 1;
        self.status = trf(
            "status-saving",
            &[("path", path.display().to_string().into())],
        );
        self.journal.save(Save {
            project: self.doc.project().clone(),
            revision: self.doc.revision(),
            history: self.history(&path),
            path,
        });
    }

    pub fn is_saving(&self) -> bool {
        self.saving > 0
    }

    /// Take in saves that ended. Once none is left, whether the last one worked.
    pub fn poll(&mut self) -> Option<bool> {
        let mut last = None;
        // Asked first, so that nothing it still sent is missed below.
        let stopped = self.saving > 0 && self.journal.has_stopped();
        while let Some(saved) = self.journal.saved() {
            self.saving = self.saving.saturating_sub(1);
            let path = saved.path.display().to_string();
            last = Some(saved.result.is_ok());
            let moved = self.moving.take_if(|(p, _)| *p == saved.path);
            match saved.result {
                Ok(()) => {
                    self.saved_revision = saved.revision;
                    self.kept_revision = saved.revision;
                    self.changed = None;
                    if let Some((_, lock)) = moved {
                        self.lock = lock;
                    }
                    self.path = Some(saved.path);
                    if let Some(place) = self.unsaved.take() {
                        place.remove();
                    }
                    self.status = trf("status-saved", &[("path", path.into())]);
                }
                Err(e) => self.status = trf("status-save-failed", &[("why", why(&e).into())]),
            }
        }
        if stopped && self.saving > 0 {
            // Nothing will answer: do not let the window wait for ever.
            self.saving = 0;
            self.moving = None;
            self.status = trf("status-save-failed", &[("why", "mish-journal".into())]);
            last = Some(false);
        }
        last.filter(|_| self.saving == 0)
    }

    /// Put the project among its earlier versions once it has had changes for `every`.
    /// Returns when to ask again.
    pub fn keep_version(&mut self, every: Duration) -> Option<Duration> {
        let path = self.path.clone()?;
        let history = self.history(&path)?;
        let now = self.doc.revision();
        if now == self.kept_revision || every.is_zero() {
            self.changed = None;
            return None;
        }
        let waited = self.changed.get_or_insert_with(Instant::now).elapsed();
        if waited < every {
            return Some(every - waited);
        }
        let project = self.doc.project().clone();
        self.journal.keep(project, path, history);
        self.kept_revision = now;
        self.changed = None;
        None
    }

    /// The changes since the last save are not wanted: they must not come back when the
    /// project is opened again.
    pub fn abandon(&mut self) {
        self.doc.take_events();
        self.journal.discard();
        if let Some(place) = self.unsaved.take() {
            self.journal.settle();
            place.remove();
        }
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        // A copy nobody changed. With changes it stays, to be offered at the next start.
        if !self.is_dirty()
            && let Some(place) = self.unsaved.take()
        {
            self.journal.settle();
            self.journal = Writer::default();
            place.remove();
        }
    }
}

/// Read a project file; relative paths in it start from the folder of `original`.
fn load(file: &Path, original: &Path) -> Result<(mish_core::Project, Vec<u8>), OpenError> {
    let bytes = std::fs::read(file).map_err(|e| unread(file, &e))?;
    let project = mish_project::from_bytes(&bytes, &mish_project::base_dir(original))
        .map_err(|e| unread(file, &e))?;
    Ok((project, bytes))
}

#[cfg(test)]
impl Session {
    /// A new project of which nothing is kept on disk.
    pub fn untitled() -> Session {
        Session::untitled_in(None)
    }

    /// Wait for the saves that were started. Whether the last one worked.
    pub fn settle(&mut self) -> bool {
        self.journal.settle();
        self.poll().unwrap_or(false)
    }

    pub fn save_as_now(&mut self, path: &Path) -> bool {
        self.save_as(path).is_ok() && self.settle()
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
        assert!(s.save_as_now(&file));
        add(&mut s, "not saved");
        let nowhere = dir.join("no such folder").join("b.mish");
        assert!(!s.save_as_now(&nowhere));
        // In the words of the interface, not of the system.
        let why = tr("why-not-found");
        let said = trf("status-save-failed", &[("why", why.into())]);
        assert_eq!(s.status, said);
        let Err(OpenError::Failed(e)) = Session::open(&nowhere, &Access::default()) else {
            panic!("it is not there");
        };
        assert_eq!((&*e.path, &*e.why), (&*nowhere, why));
        assert_eq!(s.path.as_deref(), Some(&*file));
        assert!(s.is_dirty());
        add(&mut s, "after");
        // The program dies here.
        drop(s);
        let back = Session::open(&file, &Access::default()).expect("opens");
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
        assert!(s.save_as_now(&file));
        add(&mut s, "not wanted");
        assert_eq!(
            names(&Session::open_saved(&file, &Access::default()).expect("opens")),
            ["kept"]
        );
        s.abandon();
        drop(s);
        assert!(!journal::journal_path(&file).exists());
        assert_eq!(
            names(&Session::open(&file, &Access::default()).expect("opens")),
            ["kept"]
        );
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_project_recovered_twice_keeps_both_parts() {
        let dir = scratch("twice");
        let file = dir.join("a.mish");
        let mut s = Session::untitled();
        assert!(s.save_as_now(&file));
        add(&mut s, "first");
        drop(s);
        // The program died while it wrote the next line.
        let at = journal::journal_path(&file);
        let mut text = std::fs::read(&at).expect("journal");
        text.extend_from_slice(b"{\"ev\":\"apply\",\"cmd\":{\"op\":\"add_fol");
        std::fs::write(&at, text).expect("written");
        let mut s = Session::open(&file, &Access::default()).expect("opens");
        assert_eq!(names(&s), ["first"]);
        assert_eq!(s.doc.project().peek_id(), Id(2));
        add(&mut s, "second");
        drop(s);
        let s = Session::open(&file, &Access::default()).expect("opens");
        assert_eq!(names(&s), ["first", "second"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    fn store(dir: &Path) -> Access {
        Access {
            store: Some(Store::new(dir.join("data"))),
            held: None,
        }
    }

    #[test]
    fn changes_made_during_a_save_stay_unsaved_and_survive() {
        let dir = scratch("during");
        let file = dir.join("a.mish");
        let mut s = Session::untitled_in(store(&dir).store);
        add(&mut s, "before");
        s.save_as(&file).expect("started");
        // The save has not been looked at yet, and the work goes on.
        add(&mut s, "after");
        assert!(s.is_saving());
        assert!(s.settle());
        assert!(!s.is_saving());
        assert!(s.is_dirty(), "the later change is not in the file");
        assert_eq!(s.path.as_deref(), Some(&*file));
        assert_eq!(mish_project::load(&file).expect("loads").items.len(), 1);
        drop(s);
        let back = Session::open(&file, &store(&dir)).expect("opens");
        assert_eq!(names(&back), ["before", "after"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_project_never_saved_comes_back() {
        let dir = scratch("never");
        let access = store(&dir);
        let st = access.store.clone().expect("store");
        let mut s = Session::untitled_in(access.store.clone());
        assert!(st.left_behind().is_empty());
        add(&mut s, "one");
        add(&mut s, "two");
        assert!(st.left_behind().is_empty(), "its window is open");
        // Dropped with changes, as when the program ends without a word.
        drop(s);
        let mut found = st.left_behind();
        assert_eq!(found.len(), 1);
        let mut s = Session::left_behind(found.remove(0), st.clone()).expect("recovered");
        assert_eq!(names(&s), ["one", "two"]);
        assert!(s.is_dirty() && s.path.is_none() && s.changed_at().is_some());
        // It goes on from there, and dies again.
        add(&mut s, "three");
        drop(s);
        let place = st.left_behind().remove(0);
        let mut s = Session::left_behind(place, st.clone()).expect("recovered");
        assert_eq!(names(&s), ["one", "two", "three"]);
        // Once it has a file nothing is left behind.
        assert!(s.save_as_now(&dir.join("a.mish")));
        drop(s);
        assert!(st.left_behind().is_empty());
        // Nor when the changes are not wanted.
        let mut s = Session::untitled_in(access.store);
        add(&mut s, "no");
        s.abandon();
        drop(s);
        assert!(st.left_behind().is_empty());
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_project_open_elsewhere_is_left_alone() {
        let dir = scratch("elsewhere");
        let access = store(&dir);
        let file = dir.join("a.mish");
        let mut first = Session::untitled_in(access.store.clone());
        add(&mut first, "saved");
        assert!(first.save_as_now(&file));
        add(&mut first, "not saved");
        // Another window: it cannot open the project, or save over it.
        let open = |a: &Access| Session::open(&file, a).map(|_| ()).err();
        assert_eq!(open(&access), Some(OpenError::InUse));
        let mut second = Session::untitled_in(access.store.clone());
        add(&mut second, "other");
        assert_eq!(second.save_as(&file), Err(NotSaved::InUse));
        // The same window may open it again.
        assert_eq!(open(&first.access()), None);
        // A copy has what was saved, and its own life.
        let mut copy =
            Session::copy(&file, &file, "a (copy)".into(), access.store.clone()).expect("copied");
        assert_eq!(
            (names(&copy), copy.title()),
            (vec!["saved".into()], "a (copy)".into())
        );
        assert!(!copy.is_dirty() && copy.path.is_none());
        add(&mut copy, "in the copy");
        drop(copy);
        let st = access.store.clone().expect("store");
        let place = st.left_behind().remove(0);
        let copy = Session::left_behind(place, st).expect("recovered");
        assert_eq!(names(&copy), ["saved", "in the copy"]);
        // Closing the first window lets go of the project; its journal is whole.
        drop(first);
        let back = Session::open(&file, &access).expect("opens");
        assert_eq!(names(&back), ["saved", "not saved"]);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn earlier_versions_are_kept_with_saves_and_in_between() {
        let dir = scratch("versions");
        let access = store(&dir);
        let file = dir.join("a.mish");
        let history = access.store.as_ref().expect("store").history(&file);
        // A file from before there were versions.
        let mut p = mish_core::Project::new();
        let id = p.peek_id();
        let cmd = Command::AddFolder {
            id,
            name: "old".into(),
            parent: None,
        };
        cmd.apply(&mut p).expect("applies");
        mish_project::save(&p, &file).expect("written");
        let mut s = Session::open(&file, &access).expect("opens");
        assert_eq!(s.keep_version(Duration::from_millis(1)), None, "no changes");
        add(&mut s, "new");
        // The time runs from the first change.
        let wait = s.keep_version(Duration::from_millis(40)).expect("waits");
        assert!(wait <= Duration::from_millis(40));
        assert!(s.keep_version(Duration::ZERO).is_none(), "switched off");
        s.keep_version(Duration::from_millis(40));
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(s.keep_version(Duration::from_millis(40)), None);
        s.journal.settle();
        let count = |h: &History| h.versions().iter().map(|v| items(&v.path, &file)).collect();
        let versions: Vec<usize> = count(&history);
        assert_eq!(versions, [2]);
        assert_eq!(items(&file, &file), 1, "the project file is not touched");
        // Saving keeps the file that was there, too.
        add(&mut s, "newer");
        s.save().expect("started");
        assert!(s.settle());
        let mut versions: Vec<usize> = count(&history);
        versions.sort_unstable();
        assert_eq!(versions, [1, 2, 3]);
        let _ = std::fs::remove_dir_all(dir);
    }

    fn items(version: &Path, project: &Path) -> usize {
        let (p, _) = load(version, project).expect("reads");
        p.items.len()
    }

    const CHILD: &str = "MISH_KILL_UNSAVED";

    /// Works on a new project until it is killed, telling how far it got. Does nothing in a
    /// normal test run.
    #[test]
    fn child_works_unsaved() {
        use std::io::Write;
        let Some(dir) = std::env::var_os(CHILD) else {
            return;
        };
        let mut s = Session::untitled_in(Some(Store::new(PathBuf::from(dir))));
        for n in 1.. {
            add(&mut s, &format!("{n}"));
            // Past the test harness, which holds back what `println` writes.
            let mut out = std::io::stdout().lock();
            let _ = writeln!(out, "\ndid {n}").and_then(|()| out.flush());
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    // FIXME(TopNots): this goes by the clock, and fails when the machine stands still for longer
    // than the second it allows: on Linux on 25.12.2026, on Windows on 26.12.2026 ("1 of 20 are
    // back"). It could count from what the child says it has written instead.
    #[test]
    fn killed_before_the_first_save_loses_less_than_a_second() {
        use std::io::BufRead;
        let dir = scratch("killed");
        let st = Store::new(dir.clone());
        for round in 0..12u64 {
            let mut child = std::process::Command::new(std::env::current_exe().expect("exe"))
                .args([
                    "session::tests::child_works_unsaved",
                    "--exact",
                    "--nocapture",
                ])
                .env(CHILD, &dir)
                .stdout(std::process::Stdio::piped())
                .spawn()
                .expect("starts");
            let out = std::io::BufReader::new(child.stdout.take().expect("piped"));
            let mut did: Vec<(usize, Instant)> = Vec::new();
            let run = Duration::from_millis(1100 + round * 37);
            for line in out.lines() {
                let line = line.expect("text");
                if let Some(n) = line.strip_prefix("did ") {
                    did.push((n.parse().expect("number"), Instant::now()));
                }
                if did.first().is_some_and(|(_, t)| t.elapsed() > run) {
                    break;
                }
            }
            child.kill().expect("killed");
            let end = Instant::now();
            child.wait().expect("ended");
            let mut found = st.left_behind();
            assert_eq!(found.len(), 1, "round {round}");
            let mut s = Session::left_behind(found.remove(0), st.clone()).expect("recovered");
            let have = names(&s);
            let old = |t: &Instant| end - *t > Duration::from_secs(1);
            let must = did.iter().filter(|(_, t)| old(t)).map(|(n, _)| *n).max();
            let must = must.expect("it ran for over a second");
            assert!(have.len() >= must, "{} of {must} are back", have.len());
            // In order, with nothing missing in between.
            let wanted: Vec<String> = (1..=have.len()).map(|n| n.to_string()).collect();
            assert_eq!(have, wanted);
            s.abandon();
        }
        let _ = std::fs::remove_dir_all(dir);
    }
}
