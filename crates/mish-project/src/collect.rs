// SPDX-License-Identifier: GPL-3.0-only
//! Collect Files: copy a project and all its media into one folder.
//!
//! Layout: `<dest>/<name>.mish` and `<dest>/media/<item id>/<file>`, with a proxy in
//! `<dest>/media/<item id>/proxy`. Of image sequences the frames in their range are
//! copied. The files of effects go into `<dest>/media/effects/<number>`. The original project is not changed.

use crate::{SaveError, save};
use mish_core::frames::{frame_number, is_picture, sequence_frame_path};
use mish_core::project::{Footage, ItemKind};
use mish_core::{Id, Project};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{Error, ErrorKind, Read, Write};
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub struct CollectReport {
    pub project_file: PathBuf,
    pub files_copied: usize,
    pub bytes_copied: u64,
    /// Media that could not be found; their paths are left unchanged.
    pub missing: Vec<String>,
}

/// Called while files are copied with the bytes done and all there are. False stops.
pub type Progress<'a> = &'a mut dyn FnMut(u64, u64) -> bool;

/// The frames of a sequence that there are, by the numbers in `range`.
fn sequence_files(first: &Path, range: [u32; 2]) -> std::io::Result<Vec<PathBuf>> {
    let dir = first.parent().unwrap_or(Path::new("."));
    // The folder is listed, not every number tried: a range can be billions long.
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let path = entry?.path();
        let number = frame_number(&path).and_then(|(_, n, _)| n.parse::<u32>().ok());
        if let Some(n) = number
            && (range[0]..=range[1]).contains(&n)
            && sequence_frame_path(first, n).is_some_and(|p| p.file_name() == path.file_name())
        {
            out.push(path);
        }
    }
    out.sort();
    Ok(out)
}

enum Of {
    Item(Id),
    Proxy(Id),
    Effects,
}

/// A file with its size, if it is there.
fn whole(p: &PathBuf) -> Option<(PathBuf, u64)> {
    let m = std::fs::metadata(p).ok().filter(|m| m.is_file())?;
    Some((p.clone(), m.len()))
}

/// A media file, or the frames of a sequence, to be copied into a folder.
struct Job {
    of: Of,
    src: PathBuf,
    folder: PathBuf,
    files: Vec<(PathBuf, u64)>,
}

fn job(of: Of, src: &str, f: &Footage, folder: PathBuf) -> Job {
    let src = PathBuf::from(src);
    let files = match f.sequence {
        // A movie can stand in for a sequence.
        Some(range) if matches!(of, Of::Item(_)) || is_picture(&src) => {
            sequence_files(&src, range).unwrap_or_default()
        }
        _ => vec![src.clone()],
    };
    let files = files.iter().filter_map(whole).collect();
    Job {
        of,
        src,
        folder,
        files,
    }
}

fn copy(from: &Path, to: &Path, mut on: impl FnMut(u64) -> bool) -> std::io::Result<()> {
    let mut from = std::fs::File::open(from)?;
    let mut to = std::fs::File::create(to)?;
    let mut piece = vec![0; 4 << 20];
    loop {
        let n = from.read(&mut piece)?;
        if n == 0 {
            return to.sync_all();
        }
        to.write_all(&piece[..n])?;
        if !on(n as u64) {
            return Err(Error::new(ErrorKind::Interrupted, "stopped"));
        }
    }
}

/// Copy the project and its media into `dest` (created if missing).
pub fn collect(project: &Project, name: &str, dest: &Path) -> Result<CollectReport, SaveError> {
    collect_with(project, name, dest, &mut |_, _| true)
}

/// [`collect`] that tells how far it is and can be stopped; an error of the kind
/// `Interrupted` then.
pub fn collect_with(
    project: &Project,
    name: &str,
    dest: &Path,
    progress: Progress<'_>,
) -> Result<CollectReport, SaveError> {
    std::fs::create_dir_all(dest)?;
    let mut report = CollectReport::default();
    let mut out = project.clone();
    let mut jobs = Vec::new();
    for (id, item) in project.items.iter() {
        let ItemKind::Footage(f) = &item.kind else {
            continue;
        };
        let folder = dest.join("media").join(id.0.to_string());
        if let Some(p) = &f.proxy {
            jobs.push(job(Of::Proxy(*id), p, f, folder.join("proxy")));
        }
        jobs.push(job(Of::Item(*id), &f.path, f, folder));
    }
    // The same file for many layers is copied once.
    let used = std::cell::RefCell::new(BTreeSet::new());
    crate::paths::map_effects(&mut out, |path| {
        used.borrow_mut().insert(path.to_owned());
        path.to_owned()
    });
    let mut moved = BTreeMap::new();
    for (n, src) in used.into_inner().into_iter().enumerate() {
        let folder = dest.join("media").join("effects").join((n + 1).to_string());
        jobs.push(Job {
            of: Of::Effects,
            files: whole(&PathBuf::from(&src)).into_iter().collect(),
            src: src.into(),
            folder,
        });
    }
    let all: u64 = jobs.iter().flat_map(|j| &j.files).map(|(_, n)| n).sum();
    let mut done = 0;
    for j in jobs {
        if j.files.is_empty() {
            report.missing.push(j.src.to_string_lossy().into_owned());
            continue;
        }
        std::fs::create_dir_all(&j.folder)?;
        for (file, size) in &j.files {
            let Some(name) = file.file_name() else {
                continue;
            };
            let to = j.folder.join(name);
            // Collected into the same folder again: copying a file onto itself empties it.
            if to.exists() && to.canonicalize()? == file.canonicalize()? {
                done += size;
                continue;
            }
            copy(file, &to, |n| {
                done += n;
                report.bytes_copied += n;
                progress(done, all)
            })?;
            report.files_copied += 1;
        }
        let new = j.folder.join(j.src.file_name().unwrap_or_default());
        let new = std::path::absolute(&new).unwrap_or(new);
        let new = new.to_string_lossy().into_owned();
        let (Of::Item(id) | Of::Proxy(id)) = j.of else {
            moved.insert(j.src.to_string_lossy().into_owned(), new);
            continue;
        };
        if let Some(it) = out.items.get_mut(&id)
            && let ItemKind::Footage(f) = &mut it.kind
        {
            if matches!(j.of, Of::Proxy(_)) {
                f.proxy = Some(new);
            } else {
                f.path = new;
            }
        }
    }
    crate::paths::map_effects(&mut out, |path| {
        moved.get(path).cloned().unwrap_or_else(|| path.to_owned())
    });
    let file = dest.join(format!("{name}.mish"));
    save(&out, &file)?;
    report.project_file = file;
    Ok(report)
}

/// Collect into a new folder in `parent`, named after the project. Nothing that is there
/// is written over: a name that is taken gets a number. If it fails or is stopped, the new
/// folder goes.
pub fn collect_new(
    project: &Project,
    name: &str,
    parent: &Path,
    progress: Progress<'_>,
) -> Result<CollectReport, SaveError> {
    let mut n = 1;
    let dest = loop {
        let dest = parent.join(match n {
            1 => name.to_owned(),
            n => format!("{name} {n}"),
        });
        match std::fs::create_dir(&dest) {
            Ok(()) => break dest,
            Err(e) if e.kind() == ErrorKind::AlreadyExists => n += 1,
            Err(e) => return Err(e.into()),
        }
    };
    let r = collect_with(project, name, &dest, progress);
    if r.is_err() {
        // Made above, so everything in it is a copy.
        let _ = std::fs::remove_dir_all(&dest);
    }
    r
}
