// SPDX-License-Identifier: GPL-3.0-only
//! Finding footage files that moved.
//!
//! A project opened on another machine, or after its media folder moved, points at files
//! that are not there. [`search`] looks for them under folders the user names:
//! 1. Where one missing file turns up, the others are first tried at the same relative
//!    place (`/old/shoot/a.mov` found as `/new/shoot/a.mov` moves the whole `/old`).
//! 2. The rest are matched by file name; among several candidates the one whose parent
//!    folders match the old path best wins.
//!
//! Nothing changes until the caller applies the result as `SetFootage` commands, so the
//! relink is one undoable step.

use mish_core::project::{Footage, ItemKind};
use mish_core::{Id, Project};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Directory entries visited at most, so a search of `/` ends.
const MAX_ENTRIES: usize = 200_000;
const MAX_DEPTH: usize = 16;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub item: Id,
    /// The proxy file was found, not the main one.
    pub proxy: bool,
    pub old: String,
    pub new: String,
}

/// Footage files (and proxies) that do not exist.
pub fn missing(project: &Project) -> Vec<(Id, bool, String)> {
    let mut out = Vec::new();
    for (id, item) in &project.items {
        let ItemKind::Footage(f) = &item.kind else {
            continue;
        };
        if !Path::new(&f.path).exists() {
            out.push((*id, false, f.path.clone()));
        }
        if let Some(p) = &f.proxy
            && !Path::new(p).exists()
        {
            out.push((*id, true, p.clone()));
        }
    }
    out
}

fn walk(dir: &Path, depth: usize, seen: &mut usize, index: &mut HashMap<String, Vec<PathBuf>>) {
    if depth > MAX_DEPTH || *seen > MAX_ENTRIES {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        *seen += 1;
        if *seen > MAX_ENTRIES {
            return;
        }
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let Ok(t) = e.file_type() else { continue };
        if t.is_dir() {
            walk(&e.path(), depth + 1, seen, index);
        } else if t.is_file() {
            index.entry(name).or_default().push(e.path());
        }
    }
}

/// How many trailing parent folder names two paths share.
fn shared_tail(a: &Path, b: &Path) -> usize {
    let pa: Vec<_> = a
        .parent()
        .map(|p| p.components().rev().collect())
        .unwrap_or_default();
    let pb: Vec<_> = b
        .parent()
        .map(|p| p.components().rev().collect())
        .unwrap_or_default();
    pa.iter().zip(&pb).take_while(|(x, y)| x == y).count()
}

/// The old folder prefix and the new one, if `old` and `new` differ only above some
/// shared tail of folders and the file name.
fn moved_prefix(old: &Path, new: &Path) -> Option<(PathBuf, PathBuf)> {
    let k = shared_tail(old, new) + 1;
    let up = |p: &Path| {
        let mut q = p.to_path_buf();
        for _ in 0..k {
            q = q.parent()?.to_path_buf();
        }
        Some(q)
    };
    Some((up(old)?, up(new)?))
}

/// Looks for every missing file under `roots`.
pub fn search(project: &Project, roots: &[PathBuf]) -> Vec<Found> {
    let lost = missing(project);
    if lost.is_empty() {
        return Vec::new();
    }
    let mut index: HashMap<String, Vec<PathBuf>> = HashMap::new();
    let mut seen = 0;
    for r in roots {
        walk(r, 0, &mut seen, &mut index);
    }
    let mut moves: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut found = Vec::new();
    for (item, proxy, old) in lost {
        let oldp = Path::new(&old);
        // 1. The same move as a file already found.
        let by_move = moves.iter().find_map(|(from, to)| {
            let rest = oldp.strip_prefix(from).ok()?;
            let cand = to.join(rest);
            cand.is_file().then_some(cand)
        });
        // 2. By name, preferring matching folders.
        let by_name = || {
            let name = oldp.file_name()?.to_string_lossy().into_owned();
            index
                .get(&name)?
                .iter()
                .max_by_key(|c| shared_tail(oldp, c))
                .cloned()
        };
        let Some(new) = by_move.or_else(by_name) else {
            continue;
        };
        if let Some(m) = moved_prefix(oldp, &new)
            && !moves.contains(&m)
        {
            moves.push(m);
        }
        found.push(Found {
            item,
            proxy,
            old,
            new: new.to_string_lossy().into_owned(),
        });
    }
    found
}

/// The footage with the found paths applied.
pub fn apply(project: &Project, found: &[Found]) -> Vec<(Id, Footage)> {
    let mut out: Vec<(Id, Footage)> = Vec::new();
    for f in found {
        let base = out
            .iter()
            .find(|(id, _)| *id == f.item)
            .map(|(_, x)| x.clone())
            .or_else(|| match &project.items.get(&f.item)?.kind {
                ItemKind::Footage(x) => Some(x.clone()),
                _ => None,
            });
        let Some(mut footage) = base else { continue };
        if f.proxy {
            footage.proxy = Some(f.new.clone());
        } else {
            footage.path = f.new.clone();
        }
        out.retain(|(id, _)| *id != f.item);
        out.push((f.item, footage));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::Doc;
    use mish_core::command::Command;

    #[test]
    fn moved_media_is_found() {
        let root = std::env::temp_dir().join(format!("mish-relink-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let new = root.join("disk2/projects/shoot");
        std::fs::create_dir_all(new.join("day1")).unwrap();
        std::fs::create_dir_all(root.join("other/day1")).unwrap();
        for f in ["day1/a.mov", "day1/b.mov", "c.wav"] {
            std::fs::write(new.join(f), b"x").unwrap();
        }
        // A decoy with the same name in the wrong folder.
        std::fs::write(root.join("other/day1/a.mov"), b"x").unwrap();
        std::fs::write(root.join("other/c.wav"), b"x").unwrap();

        let mut d = Doc::new(Project::new());
        let old = "/gone/shoot";
        for (i, f) in ["day1/a.mov", "day1/b.mov", "c.wav", "day2/lost.mov"]
            .iter()
            .enumerate()
        {
            d.apply(Command::AddFootage {
                id: Id(i as u64 + 1),
                name: (*f).into(),
                parent: None,
                footage: Footage::file(format!("{old}/{f}")),
            })
            .unwrap();
        }
        let found = search(d.project(), std::slice::from_ref(&root));
        let get = |id: u64| {
            found
                .iter()
                .find(|f| f.item == Id(id))
                .map(|f| f.new.clone())
        };
        assert_eq!(
            get(1),
            Some(new.join("day1/a.mov").to_string_lossy().into_owned())
        );
        assert_eq!(
            get(2),
            Some(new.join("day1/b.mov").to_string_lossy().into_owned())
        );
        assert_eq!(
            get(3),
            Some(new.join("c.wav").to_string_lossy().into_owned())
        );
        assert_eq!(get(4), None);
        let changes = apply(d.project(), &found);
        assert_eq!(changes.len(), 3);
        std::fs::remove_dir_all(&root).ok();
    }
}
