// SPDX-License-Identifier: GPL-3.0-only
//! The crash journal: every change since the last save, one JSON line per event.
//!
//! The first line names the saved file the events apply to (a hash of its bytes, or
//! "new" for a project never saved). After a crash, [`recover`] loads that file and
//! replays the events, undo steps included. A half-written last line is ignored. A journal
//! whose base does not match the file on disk is stale (the project was saved later) and
//! is not replayed.
//!
//! A program with a window writes through a [`Writer`]: flushing to disk takes
//! milliseconds, which a drag that changes the project on every frame does not have. The
//! writer saves the project too, so a save and the changes around it stay in order.

use crate::store::History;
use crate::{LoadError, base_dir, from_bytes, to_bytes, write_atomic};
use mish_core::{Doc, Event, Project};
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::JoinHandle;
use std::time::SystemTime;

pub const JOURNAL_VERSION: u32 = 1;

/// FNV-1a, 64 bit. Identifies a saved file; not a security measure.
pub fn hash(bytes: &[u8]) -> String {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{h:016x}")
}

/// The journal file for a project file.
pub fn journal_path(project_file: &Path) -> PathBuf {
    let name = project_file
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    project_file.with_file_name(format!("{name}.journal"))
}

#[derive(Serialize, Deserialize)]
struct Header {
    journal: u32,
    /// Hash of the saved project file, or "new".
    base: String,
}

/// An open journal, appended to as the document changes.
#[derive(Debug)]
pub struct Journal {
    file: File,
    path: PathBuf,
    /// Bytes of whole lines written so far.
    len: u64,
}

impl Journal {
    /// Start a fresh journal at `path` for a project whose saved bytes are `base`
    /// (`None` for a project that has never been saved). Replaces any old journal.
    pub fn create(path: &Path, base: Option<&[u8]>) -> std::io::Result<Journal> {
        let header = Header {
            journal: JOURNAL_VERSION,
            base: base.map_or_else(|| "new".to_owned(), hash),
        };
        let mut line = serde_json::to_vec(&header).map_err(std::io::Error::other)?;
        line.push(b'\n');
        write_atomic(path, &line)?;
        Journal::append_to(path, line.len() as u64)
    }

    /// Continue an existing journal after recovering from it. Only its first `good` bytes
    /// ([`Recovered::good`]) stay: what follows did not replay, and new events after it
    /// would not either.
    pub fn resume(path: &Path, good: u64) -> std::io::Result<Journal> {
        cut(path, good)?;
        let mut last = [0u8];
        let mut f = File::open(path)?;
        f.seek(SeekFrom::Start(good.saturating_sub(1)))?;
        f.read_exact(&mut last)?;
        let mut j = Journal::append_to(path, good)?;
        if last != *b"\n" {
            j.write(b"\n")?;
        }
        Ok(j)
    }

    fn append_to(path: &Path, len: u64) -> std::io::Result<Journal> {
        Ok(Journal {
            file: OpenOptions::new().append(true).open(path)?,
            path: path.to_path_buf(),
            len,
        })
    }

    /// Append events and flush them to disk. After an error none of them is in the
    /// journal, so they can be tried again.
    pub fn append(&mut self, events: &[Event]) -> std::io::Result<()> {
        if events.is_empty() {
            return Ok(());
        }
        let mut buf = Vec::new();
        for ev in events {
            serde_json::to_writer(&mut buf, ev).map_err(std::io::Error::other)?;
            buf.push(b'\n');
        }
        self.write(&buf)
    }

    fn write(&mut self, bytes: &[u8]) -> std::io::Result<()> {
        let written = self
            .file
            .write_all(bytes)
            .and_then(|()| self.file.sync_data());
        match written {
            Ok(()) => self.len += bytes.len() as u64,
            // A line written in part (a full disk) would end the replay there.
            Err(_) => cut(&self.path, self.len)?,
        }
        written
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Remove the journal (after a successful save the caller usually creates a new one).
    pub fn discard(self) -> std::io::Result<()> {
        drop(self.file);
        std::fs::remove_file(&self.path)
    }
}

/// Shorten a file. Not through the journal's own handle: on Windows one opened for
/// appending may not do it.
fn cut(path: &Path, len: u64) -> std::io::Result<()> {
    let f = OpenOptions::new().write(true).open(path)?;
    if f.metadata()?.len() > len {
        f.set_len(len)?;
    }
    Ok(())
}

enum Op {
    Start(PathBuf, Option<Arc<Vec<u8>>>),
    Resume(PathBuf, u64),
    Append(Vec<Event>),
    Save(Save),
    Keep(Project, PathBuf, History),
    Discard,
    Settle(Sender<()>),
}

/// A project to be saved.
#[derive(Debug)]
pub struct Save {
    /// As it was when it was asked for; changes made since come after it.
    pub project: Project,
    pub path: PathBuf,
    /// The caller's name for this state, given back in [`Saved`].
    pub revision: u64,
    /// Where the versions before and after go.
    pub history: Option<History>,
}

/// How a save ended.
#[derive(Debug)]
pub struct Saved {
    pub path: PathBuf,
    pub revision: u64,
    pub result: Result<(), crate::SaveError>,
}

/// Writes a journal and saves the project on a thread of its own, in the order it is asked
/// to. Events that could not be written (a full disk, a folder that is not writable) are
/// kept and tried again with the next ones.
#[derive(Debug, Default)]
pub struct Writer {
    worker: Option<Worker>,
}

#[derive(Debug)]
struct Worker {
    ops: Sender<Op>,
    problems: Receiver<std::io::Error>,
    saved: Receiver<Saved>,
    thread: JoinHandle<()>,
}

impl Writer {
    /// A fresh journal at `path`, made when the first events come; see [`Journal::create`].
    pub fn start(&mut self, path: PathBuf, base: Option<Arc<Vec<u8>>>) {
        self.send(Op::Start(path, base));
    }

    /// Continue a journal; see [`Journal::resume`].
    pub fn resume(&mut self, path: PathBuf, good: u64) {
        self.send(Op::Resume(path, good));
    }

    pub fn append(&mut self, events: Vec<Event>) {
        self.send(Op::Append(events));
    }

    /// Save the project. If that works, the journal ends, for all its events are in the
    /// file, and events that come later start one next to the saved file. If not, the
    /// journal goes on.
    pub fn save(&mut self, what: Save) {
        self.send(Op::Save(what));
    }

    /// A save that ended since the last call, oldest first.
    pub fn saved(&self) -> Option<Saved> {
        self.worker.as_ref()?.saved.try_recv().ok()
    }

    /// There is no thread to do the work: it could not start, or it failed.
    pub fn has_stopped(&self) -> bool {
        self.worker.as_ref().is_none_or(|w| w.thread.is_finished())
    }

    /// Put the project as it is now, whose file is `path`, among its earlier versions.
    pub fn keep(&mut self, project: Project, path: PathBuf, history: History) {
        self.send(Op::Keep(project, path, history));
    }

    /// Remove the journal: its events are not wanted.
    pub fn discard(&mut self) {
        self.send(Op::Discard);
    }

    /// Wait until everything asked for is done.
    pub fn settle(&mut self) {
        if self.worker.is_some() {
            let (tx, rx) = mpsc::channel();
            self.send(Op::Settle(tx));
            let _ = rx.recv();
        }
    }

    /// What went wrong since the last call, newest.
    pub fn problem(&self) -> Option<std::io::Error> {
        self.worker.as_ref()?.problems.try_iter().last()
    }

    fn send(&mut self, op: Op) {
        if self.worker.is_none() {
            let (ops, rx) = mpsc::channel();
            let (tx, problems) = mpsc::channel();
            let (saves, saved) = mpsc::channel();
            let started = std::thread::Builder::new()
                .name("mish-journal".into())
                .spawn(move || write_loop(&rx, &tx, &saves));
            let Ok(thread) = started else { return };
            self.worker = Some(Worker {
                ops,
                problems,
                saved,
                thread,
            });
        }
        if let Some(w) = &self.worker {
            let _ = w.ops.send(op);
        }
    }
}

impl Drop for Writer {
    fn drop(&mut self) {
        if let Some(w) = self.worker.take() {
            drop(w.ops);
            let _ = w.thread.join();
        }
    }
}

fn write_loop(ops: &Receiver<Op>, problems: &Sender<std::io::Error>, saves: &Sender<Saved>) {
    /// Where the journal is, or how to make it.
    enum Place {
        None,
        Wanted(PathBuf, Option<Arc<Vec<u8>>>),
        Open(Journal),
    }
    let mut place = Place::None;
    let mut waiting: Vec<Event> = Vec::new();
    let mut next = None;
    while let Some(op) = next.take().or_else(|| ops.recv().ok()) {
        let tell = |what: std::io::Error| {
            let _ = problems.send(what);
        };
        match op {
            Op::Start(path, base) => {
                waiting.clear();
                place = Place::Wanted(path, base);
            }
            Op::Resume(path, good) => {
                waiting.clear();
                place = match Journal::resume(&path, good) {
                    Ok(j) => Place::Open(j),
                    Err(e) => {
                        tell(e);
                        Place::None
                    }
                };
            }
            Op::Append(events) => {
                waiting.extend(events);
                // Everything that came meanwhile goes to disk in one flush.
                while let Ok(op) = ops.try_recv() {
                    match op {
                        Op::Append(more) => waiting.extend(more),
                        other => {
                            next = Some(other);
                            break;
                        }
                    }
                }
                if let Place::Wanted(path, base) = &place {
                    match Journal::create(path, base.as_ref().map(|b| b.as_slice())) {
                        Ok(j) => place = Place::Open(j),
                        Err(e) => tell(e),
                    }
                }
                if let Place::Open(j) = &mut place {
                    match j.append(&waiting) {
                        Ok(()) => waiting.clear(),
                        Err(e) => tell(e),
                    }
                }
            }
            Op::Save(s) => {
                let result = match replace(&s) {
                    Ok(bytes) => {
                        // What came before the save is in the file.
                        waiting.clear();
                        let next = Place::Wanted(journal_path(&s.path), Some(Arc::new(bytes)));
                        if let Place::Open(j) = std::mem::replace(&mut place, next)
                            && let Err(e) = j.discard()
                        {
                            tell(e);
                        }
                        Ok(())
                    }
                    Err(e) => Err(e),
                };
                let _ = saves.send(Saved {
                    path: s.path,
                    revision: s.revision,
                    result,
                });
            }
            Op::Keep(project, path, history) => {
                let kept = to_bytes(&project, &base_dir(&path))
                    .map_err(std::io::Error::other)
                    .and_then(|b| history.keep(&b, SystemTime::now()));
                if let Err(e) = kept {
                    eprintln!("warning: version of {} not kept: {e}", path.display());
                }
            }
            Op::Discard => {
                waiting.clear();
                if let Place::Open(j) = std::mem::replace(&mut place, Place::None)
                    && let Err(e) = j.discard()
                {
                    tell(e);
                }
            }
            Op::Settle(done) => {
                let _ = done.send(());
            }
        }
    }
}

/// Save a project over its file. The version that was there joins the earlier ones first,
/// whoever wrote it, and the new one after. Trouble with those does not stop the save.
fn replace(s: &Save) -> Result<Vec<u8>, crate::SaveError> {
    let bytes = to_bytes(&s.project, &base_dir(&s.path))?;
    let keep = |bytes: &[u8], at| {
        if let Some(h) = &s.history
            && let Err(e) = h.keep(bytes, at)
        {
            eprintln!("warning: version of {} not kept: {e}", s.path.display());
        }
    };
    if s.history.is_some()
        && let Ok(old) = std::fs::read(&s.path)
    {
        let written = std::fs::metadata(&s.path).and_then(|m| m.modified());
        keep(&old, written.unwrap_or_else(|_| SystemTime::now()));
    }
    write_atomic(&s.path, &bytes)?;
    keep(&bytes, SystemTime::now());
    Ok(bytes)
}

/// What [`recover`] found.
#[derive(Debug)]
pub struct Recovered {
    pub doc: Doc,
    /// Events replayed on top of the saved project.
    pub replayed: usize,
    /// Events that could not be applied (the rest after the first failure is skipped).
    pub skipped: usize,
    /// Length of the part that was replayed, in bytes, to go on from ([`Journal::resume`]).
    pub good: u64,
}

#[derive(Debug, thiserror::Error)]
pub enum RecoverError {
    #[error(transparent)]
    Load(#[from] LoadError),
    #[error("cannot read journal: {0}")]
    Io(#[from] std::io::Error),
}

/// Replay the journal of `project_file`, if there is one that belongs to the file on disk.
/// `Ok(None)` means there is nothing to recover.
pub fn recover(
    project_file: &Path,
    journal_file: &Path,
) -> Result<Option<Recovered>, RecoverError> {
    let f = match File::open(journal_file) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.into()),
    };
    let mut f = BufReader::new(f);
    let mut line = Vec::new();
    let mut good = f.read_until(b'\n', &mut line)? as u64;
    let Ok(header) = serde_json::from_slice::<Header>(&line) else {
        return Ok(None);
    };
    if header.journal != JOURNAL_VERSION {
        return Ok(None);
    }
    let project = if header.base == "new" {
        // A file that is there now was not made from this journal's empty project.
        if project_file.exists() {
            return Ok(None);
        }
        Project::new()
    } else {
        let bytes = match std::fs::read(project_file) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e.into()),
        };
        if hash(&bytes) != header.base {
            return Ok(None);
        }
        from_bytes(&bytes, &base_dir(project_file))?
    };
    let mut doc = Doc::new(project);
    let (mut replayed, mut skipped) = (0, 0);
    loop {
        line.clear();
        // A torn final line (or unreadable bytes) ends the journal.
        let Ok(n) = f.read_until(b'\n', &mut line) else {
            break;
        };
        let Ok(ev) = serde_json::from_slice::<Event>(&line) else {
            break;
        };
        if skipped == 0 && doc.replay(ev).is_ok() {
            replayed += 1;
            good += n as u64;
        } else {
            skipped += 1;
        }
    }
    doc.take_events();
    Ok(Some(Recovered {
        doc,
        replayed,
        skipped,
        good,
    }))
}
