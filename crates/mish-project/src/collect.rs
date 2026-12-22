// SPDX-License-Identifier: GPL-3.0-only
//! Collect Files: copy a project and all its media into one folder.
//!
//! Layout: `<dest>/<name>.mish` and `<dest>/media/<item id>/<file>`, with a proxy in
//! `<dest>/media/<item id>/proxy`. Image sequences
//! copy every file of their folder that has the same name pattern (digits in the
//! middle differ). The original project is not changed.

use crate::{SaveError, save};
use mish_core::Project;
use mish_core::project::ItemKind;
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub struct CollectReport {
    pub project_file: PathBuf,
    pub files_copied: usize,
    pub bytes_copied: u64,
    /// Media that could not be found; their paths are left unchanged.
    pub missing: Vec<String>,
}

// FIXME(TopNots): only a number at the end of the name is seen, while a sequence may have it
// anywhere (`source::frame_number` in `mish-media`): of `shot_0001_left.exr` only the first
// frame is copied. Needed before the window offers collecting files.
/// Split "shot_0012.exr" into ("shot_", "0012", ".exr").
fn sequence_pattern(name: &str) -> Option<(String, String)> {
    let (stem, ext) = name.rsplit_once('.').map_or((name, ""), |(s, e)| (s, e));
    let digits = stem.chars().rev().take_while(char::is_ascii_digit).count();
    if digits == 0 {
        return None;
    }
    let prefix = &stem[..stem.len() - digits];
    Some((
        prefix.to_owned(),
        if ext.is_empty() {
            String::new()
        } else {
            format!(".{ext}")
        },
    ))
}

fn sequence_files(first: &Path) -> std::io::Result<Vec<PathBuf>> {
    let Some(name) = first.file_name().map(|n| n.to_string_lossy().into_owned()) else {
        return Ok(vec![]);
    };
    let Some((prefix, suffix)) = sequence_pattern(&name) else {
        return Ok(vec![first.to_path_buf()]);
    };
    let dir = first.parent().unwrap_or(Path::new("."));
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir)? {
        let entry = entry?;
        let n = entry.file_name().to_string_lossy().into_owned();
        if let Some(mid) = n
            .strip_prefix(&prefix)
            .and_then(|r| r.strip_suffix(&suffix))
            && !mid.is_empty()
            && mid.chars().all(|c| c.is_ascii_digit())
        {
            out.push(entry.path());
        }
    }
    out.sort();
    Ok(out)
}

/// Copy one media file, or the sequence it belongs to, into `folder`. Its new path; `None`
/// if there is nothing to copy.
fn bring(
    src: &Path,
    sequence: bool,
    folder: &Path,
    report: &mut CollectReport,
) -> std::io::Result<Option<String>> {
    let files = if sequence {
        sequence_files(src).unwrap_or_default()
    } else {
        vec![src.to_path_buf()]
    };
    let present: Vec<&PathBuf> = files.iter().filter(|p| p.is_file()).collect();
    if present.is_empty() {
        report.missing.push(src.to_string_lossy().into_owned());
        return Ok(None);
    }
    std::fs::create_dir_all(folder)?;
    for file in present {
        let Some(name) = file.file_name() else {
            continue;
        };
        let to = folder.join(name);
        // Collected into the same folder again: copying a file onto itself empties it.
        if to.exists() && to.canonicalize()? == file.canonicalize()? {
            continue;
        }
        report.bytes_copied += std::fs::copy(file, to)?;
        report.files_copied += 1;
    }
    let new = folder.join(src.file_name().unwrap_or_default());
    let abs = std::path::absolute(&new).unwrap_or(new);
    Ok(Some(abs.to_string_lossy().into_owned()))
}

/// Copy the project and its media into `dest` (created if missing).
pub fn collect(project: &Project, name: &str, dest: &Path) -> Result<CollectReport, SaveError> {
    std::fs::create_dir_all(dest)?;
    let mut report = CollectReport::default();
    let mut out = project.clone();
    for (id, item) in project.items.iter() {
        let ItemKind::Footage(f) = &item.kind else {
            continue;
        };
        let folder = dest.join("media").join(id.0.to_string());
        let sequence = f.sequence.is_some();
        let path = bring(Path::new(&f.path), sequence, &folder, &mut report)?;
        let proxy = match &f.proxy {
            Some(p) => bring(Path::new(p), sequence, &folder.join("proxy"), &mut report)?,
            None => None,
        };
        if let Some(it) = out.items.get_mut(id)
            && let ItemKind::Footage(nf) = &mut it.kind
        {
            nf.path = path.unwrap_or_else(|| f.path.clone());
            nf.proxy = proxy.or_else(|| f.proxy.clone());
        }
    }
    let file = dest.join(format!("{name}.mish"));
    save(&out, &file)?;
    report.project_file = file;
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pattern() {
        assert_eq!(
            sequence_pattern("shot_0012.exr"),
            Some(("shot_".into(), ".exr".into()))
        );
        assert_eq!(sequence_pattern("plate.mov"), None);
    }
}
