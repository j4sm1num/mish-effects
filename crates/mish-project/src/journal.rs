// SPDX-License-Identifier: GPL-3.0-only
//! The crash journal: every change since the last save, one JSON line per event.
//!
//! The first line names the saved file the events apply to (a hash of its bytes, or
//! "new" for a project never saved). After a crash, [`recover`] loads that file and
//! replays the events, undo steps included. A half-written last line is ignored. A journal
//! whose base does not match the file on disk is stale (the project was saved later) and
//! is not replayed.

use crate::{LoadError, base_dir, from_bytes};
use mish_core::{Doc, Event, Project};
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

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
        crate::write_atomic(path, &line)?;
        let file = OpenOptions::new().append(true).open(path)?;
        Ok(Journal {
            file,
            path: path.to_path_buf(),
        })
    }

    /// Continue an existing journal (after recovering from it).
    pub fn open_append(path: &Path) -> std::io::Result<Journal> {
        let file = OpenOptions::new().append(true).open(path)?;
        Ok(Journal {
            file,
            path: path.to_path_buf(),
        })
    }

    /// Append events and flush them to disk.
    pub fn append(&mut self, events: &[Event]) -> std::io::Result<()> {
        if events.is_empty() {
            return Ok(());
        }
        let mut buf = Vec::new();
        for ev in events {
            serde_json::to_writer(&mut buf, ev).map_err(std::io::Error::other)?;
            buf.push(b'\n');
        }
        self.file.write_all(&buf)?;
        self.file.sync_data()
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

/// What [`recover`] found.
#[derive(Debug)]
pub struct Recovered {
    pub doc: Doc,
    /// Events replayed on top of the saved project.
    pub replayed: usize,
    /// Events that could not be applied (the rest after the first failure is skipped).
    pub skipped: usize,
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
    let mut lines = BufReader::new(f).lines();
    let Some(Ok(first)) = lines.next() else {
        return Ok(None);
    };
    let Ok(header) = serde_json::from_str::<Header>(&first) else {
        return Ok(None);
    };
    if header.journal != JOURNAL_VERSION {
        return Ok(None);
    }
    let project = if header.base == "new" {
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
    let mut failed = false;
    for line in lines {
        // A torn final line (or unreadable bytes) ends the journal.
        let Ok(line) = line else { break };
        let Ok(ev) = serde_json::from_str::<Event>(&line) else {
            break;
        };
        if failed {
            skipped += 1;
            continue;
        }
        match doc.replay(ev) {
            Ok(()) => replayed += 1,
            Err(_) => {
                failed = true;
                skipped += 1;
            }
        }
    }
    doc.take_events();
    Ok(Some(Recovered {
        doc,
        replayed,
        skipped,
    }))
}
