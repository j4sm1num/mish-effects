// SPDX-License-Identifier: GPL-3.0-only
//! What the program keeps about projects in its own data folder, away from the projects:
//! earlier versions of each project, the crash journals of projects that were never saved,
//! and the locks that tell that a project is open in another window.
//!
//! ```text
//! <data>/projects/<name>-<key>/lock          held while the project is open
//! <data>/projects/<name>-<key>/<ms>.mish     an earlier version, named by its time
//! <data>/unsaved/<id>/lock                   held while the project is open
//! <data>/unsaved/<id>/project.mish           what it was made from, if it is a copy
//! <data>/unsaved/<id>/project.mish.journal   every change since
//! <data>/presets/<name>-<key>.mishpreset     effects kept to be used again
//! ```
//!
//! The locks are the operating system's: they end with the program, however it ends.

use crate::journal;
use crate::preset::Presets;
use std::collections::HashSet;
use std::fs::{File, OpenOptions, TryLockError};
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The newest versions, which are always kept.
const NEWEST: usize = 10;
/// Days of which one version each is kept.
const DAYS: usize = 30;
/// Versions of one project take no more than this together, except the newest three.
const MAX_BYTES: u64 = 512 * 1024 * 1024;

const HOUR: u64 = 3600;
const DAY: u64 = 24 * HOUR;

/// The program's data folder.
#[derive(Clone, Debug)]
pub struct Store {
    root: PathBuf,
}

/// A project is open here. Others see it until this is dropped.
#[derive(Debug)]
pub struct Lock {
    _file: File,
    /// The folder the lock is in, which names the project.
    dir: PathBuf,
}

impl Lock {
    /// `None` if someone else has it.
    fn take(dir: PathBuf) -> io::Result<Option<Lock>> {
        std::fs::create_dir_all(&dir)?;
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("lock"))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Lock { _file: file, dir })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(e)) => Err(e),
        }
    }
}

impl Store {
    pub fn new(root: PathBuf) -> Store {
        Store { root }
    }

    /// The presets of effects.
    pub fn presets(&self) -> Presets {
        Presets::new(self.root.join("presets"))
    }

    /// The folder of a project file. Two ways to write the same path give the same one.
    fn project_dir(&self, file: &Path) -> PathBuf {
        let abs = std::path::absolute(file).unwrap_or_else(|_| file.to_path_buf());
        let real = abs.canonicalize().unwrap_or_else(|_| {
            // Not written yet: its folder is there.
            let dir = abs.parent().and_then(|d| d.canonicalize().ok());
            match (dir, abs.file_name()) {
                (Some(d), Some(n)) => d.join(n),
                _ => abs.clone(),
            }
        });
        let mut key = real.to_string_lossy().into_owned();
        // File names differ by more than case only on Linux.
        if cfg!(any(windows, target_os = "macos")) {
            key = key.to_lowercase();
        }
        let stem = real.file_stem().unwrap_or_default().to_string_lossy();
        // For people who look into the folder; the hash is what tells projects apart.
        let safe: String = stem
            .chars()
            .map(|c| if c.is_alphanumeric() { c } else { '_' })
            .take(40)
            .collect();
        let hash = journal::hash(key.as_bytes());
        self.root.join("projects").join(format!("{safe}-{hash}"))
    }

    /// Say that a project file is open here. `None`: it is open in another window.
    pub fn lock(&self, file: &Path) -> io::Result<Option<Lock>> {
        Lock::take(self.project_dir(file))
    }

    /// Whether a lock is the one of this project file.
    pub fn is_for(&self, lock: &Lock, file: &Path) -> bool {
        lock.dir == self.project_dir(file)
    }

    /// The earlier versions of a project file.
    pub fn history(&self, file: &Path) -> History {
        History {
            dir: self.project_dir(file),
        }
    }

    /// A place for a project that has no file yet.
    pub fn new_unsaved(&self) -> io::Result<Unsaved> {
        static COUNT: AtomicU64 = AtomicU64::new(0);
        let n = COUNT.fetch_add(1, Ordering::Relaxed);
        let id = format!("{}-{}-{n}", millis(SystemTime::now()), std::process::id());
        let dir = self.root.join("unsaved").join(id);
        let lock = Lock::take(dir.clone())?.ok_or(io::ErrorKind::AlreadyExists)?;
        Ok(Unsaved { dir, _lock: lock })
    }

    /// Projects without a file that a program left behind when it was killed, newest first.
    /// Those open in another window are not among them.
    pub fn left_behind(&self) -> Vec<Unsaved> {
        let mut dirs: Vec<PathBuf> = std::fs::read_dir(self.root.join("unsaved"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.is_dir())
            .collect();
        dirs.sort();
        dirs.reverse();
        dirs.into_iter()
            .filter_map(|dir| {
                let lock = Lock::take(dir.clone()).ok()??;
                Some(Unsaved { dir, _lock: lock })
            })
            .collect()
    }
}

/// Where a project without a file keeps its journal. The files stay when this is dropped.
#[derive(Debug)]
pub struct Unsaved {
    dir: PathBuf,
    _lock: Lock,
}

impl Unsaved {
    /// The project it was made from; there is none if it started empty.
    pub fn base(&self) -> PathBuf {
        self.dir.join("project.mish")
    }

    pub fn journal(&self) -> PathBuf {
        journal::journal_path(&self.base())
    }

    /// When it was last changed.
    pub fn changed(&self) -> Option<SystemTime> {
        std::fs::metadata(self.journal())
            .and_then(|m| m.modified())
            .ok()
    }

    /// The project is saved, or not wanted.
    pub fn remove(self) {
        // The lock goes last: a folder without it belongs to nobody.
        let _ = std::fs::remove_file(self.journal());
        let _ = std::fs::remove_file(self.base());
        let Unsaved { dir, _lock } = self;
        drop(_lock);
        let _ = std::fs::remove_dir_all(dir);
    }
}

/// The earlier versions of one project: copies of its file, byte for byte, so one can also
/// be used by hand, put next to the project under another name.
#[derive(Clone, Debug)]
pub struct History {
    dir: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    pub path: PathBuf,
    pub at: SystemTime,
    pub bytes: u64,
}

impl History {
    /// Newest first.
    pub fn versions(&self) -> Vec<Version> {
        let mut all: Vec<Version> = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|e| {
                let path = e.path();
                let ms: u64 = path
                    .file_name()?
                    .to_str()?
                    .strip_suffix(".mish")?
                    .parse()
                    .ok()?;
                Some(Version {
                    at: UNIX_EPOCH.checked_add(Duration::from_millis(ms))?,
                    bytes: e.metadata().ok()?.len(),
                    path,
                })
            })
            .collect();
        all.sort_by_key(|v| std::cmp::Reverse(v.at));
        all
    }

    /// Keep a version from the time `at`, unless one with the same content is there, and
    /// let go of those that are too many.
    pub fn keep(&self, bytes: &[u8], at: SystemTime) -> io::Result<()> {
        let there = self.versions();
        let same = |v: &Version| {
            v.bytes == bytes.len() as u64 && std::fs::read(&v.path).is_ok_and(|b| b == bytes)
        };
        if there.iter().any(same) {
            return Ok(());
        }
        std::fs::create_dir_all(&self.dir)?;
        let name = format!("{}.mish", millis(at));
        crate::write_atomic(&self.dir.join(name), bytes)?;
        let all = self.versions();
        let sizes: Vec<(u64, u64)> = all.iter().map(|v| (millis(v.at) / 1000, v.bytes)).collect();
        let kept = thin(&sizes);
        for (i, v) in all.iter().enumerate() {
            if !kept.contains(&i) {
                std::fs::remove_file(&v.path)?;
            }
        }
        Ok(())
    }
}

fn millis(t: SystemTime) -> u64 {
    let d = t.duration_since(UNIX_EPOCH).unwrap_or_default();
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX)
}

/// Which versions stay, of a list of times in seconds and sizes, newest first: the newest
/// ten, one an hour for the day before the newest, one a day for thirty days with work.
fn thin(all: &[(u64, u64)]) -> HashSet<usize> {
    let Some(&(newest, _)) = all.first() else {
        return HashSet::new();
    };
    let (mut hours, mut days) = (HashSet::new(), HashSet::new());
    let (mut kept, mut total) = (HashSet::new(), 0u64);
    for (i, &(at, bytes)) in all.iter().enumerate() {
        let hour = newest - at < DAY && hours.insert(at / HOUR);
        let day = days.len() < DAYS && days.insert(at / DAY);
        if !(i < NEWEST || hour || day) {
            continue;
        }
        total = total.saturating_add(bytes);
        if kept.len() < 3 || total <= MAX_BYTES {
            kept.insert(i);
        }
    }
    kept
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store(name: &str) -> Store {
        let d = std::env::temp_dir().join(format!("mish-store-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("folder");
        Store::new(d)
    }

    #[test]
    fn a_project_is_locked_whatever_way_its_path_is_written() {
        let s = store("lock");
        let dir = s.root.join("films");
        std::fs::create_dir_all(dir.join("sub")).expect("folder");
        let file = dir.join("Film.mish");
        // Before the file is there, and after.
        for _ in 0..2 {
            let held = s.lock(&file).expect("lock").expect("free");
            let other_way = dir.join("sub").join("..").join("Film.mish");
            assert!(s.lock(&other_way).expect("lock").is_none());
            assert!(s.is_for(&held, &other_way));
            let other = s.lock(&dir.join("Film 2.mish")).expect("lock");
            assert!(!s.is_for(&other.expect("another project"), &file));
            drop(held);
            std::fs::write(&file, b"x").expect("written");
        }
        assert!(s.lock(&file).expect("lock").is_some(), "free again");
        if cfg!(windows) {
            let held = s.lock(&file).expect("lock").expect("free");
            assert!(s.is_for(&held, &dir.join("FILM.MISH")));
        }
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn versions_are_kept_once_and_newest_first() {
        let s = store("versions");
        let h = s.history(Path::new("film.mish"));
        let at = |sec: u64| UNIX_EPOCH + Duration::from_secs(1_800_000_000 + sec);
        for (text, sec) in [("one", 0), ("two", 60), ("one", 120), ("six", 90)] {
            h.keep(text.as_bytes(), at(sec)).expect("kept");
        }
        let read = |v: &Version| std::fs::read_to_string(&v.path).expect("read");
        let texts: Vec<String> = h.versions().iter().map(read).collect();
        assert_eq!(texts, ["six", "two", "one"]);
        assert_eq!(h.versions()[0].at, at(90));
        // The lock file lies in the same folder and is not a version.
        let _held = s.lock(Path::new("film.mish")).expect("lock").expect("free");
        assert_eq!(h.versions().len(), 3);
        let _ = std::fs::remove_dir_all(&s.root);
    }

    #[test]
    fn thinning_keeps_the_recent_and_a_trace_of_the_old() {
        // A version every five minutes for sixty days.
        let newest = 1_800_000_000u64;
        let all: Vec<(u64, u64)> = (0..60 * 24 * 12).map(|i| (newest - i * 300, 10)).collect();
        let kept = thin(&all);
        assert!((0..NEWEST).all(|i| kept.contains(&i)));
        let ages: Vec<u64> = kept.iter().map(|&i| newest - all[i].0).collect();
        let within = |t| ages.iter().filter(|a| **a < t).count();
        assert!((30..=36).contains(&within(DAY)), "{}", within(DAY));
        assert!(kept.len() <= NEWEST + 25 + DAYS, "{}", kept.len());
        let oldest = ages.iter().max().expect("some");
        assert!((28 * DAY..31 * DAY).contains(oldest), "{oldest}");
        // Old versions stay when nothing newer came: a project opened once a year.
        let yearly: Vec<(u64, u64)> = (0..20).map(|i| (newest - i * 365 * DAY, 10)).collect();
        assert_eq!(thin(&yearly).len(), 20);
        // Big ones: no more than fits, but never fewer than three.
        let big: Vec<(u64, u64)> = (0..9).map(|i| (newest - i * 300, MAX_BYTES / 5)).collect();
        assert_eq!(thin(&big).len(), 5);
        let huge: Vec<(u64, u64)> = (0..9).map(|i| (newest - i * 300, MAX_BYTES)).collect();
        assert_eq!(thin(&huge), HashSet::from([0, 1, 2]));
        assert!(thin(&[]).is_empty());
    }

    #[test]
    fn a_project_left_behind_is_found_once_its_program_is_gone() {
        let s = store("left");
        let a = s.new_unsaved().expect("place");
        std::fs::write(a.journal(), b"{}\n").expect("written");
        assert!(a.changed().is_some());
        assert!(s.left_behind().is_empty(), "still open");
        drop(a);
        let mut found = s.left_behind();
        assert_eq!(found.len(), 1);
        assert!(s.left_behind().is_empty(), "taken by the first who looked");
        found.remove(0).remove();
        assert!(s.left_behind().is_empty());
        let _ = std::fs::remove_dir_all(&s.root);
    }
}
