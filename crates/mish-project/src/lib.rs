// SPDX-License-Identifier: GPL-3.0-only
//! The `.mish` project format.
//!
//! JSON with a stable field order and a schema number, so it diffs well in git.
//! Media paths are stored relative to the project file when they share a root with it.
//! Saving is atomic: the new file is written next to the old one, flushed to disk and
//! renamed over it, so a crash leaves either the old or the new project, never a mix.
//! Between saves, every change is appended to a journal (see [`journal`]) and can be
//! replayed after a crash. Earlier versions and projects never saved are kept in the
//! program's own data folder (see [`store`]).
#![forbid(unsafe_code)]

pub mod collect;
pub mod journal;
pub mod paths;
pub mod preset;
pub mod relink;
pub mod store;

use mish_core::project::{Comp, CompSettings, Item, ItemKind};
use mish_core::{CmdError, FrameRate, Id, Project, Time};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};

/// The newest schema this build can read and the one it writes.
///
/// History: 0 compositions only; 1 full model (phase 1); 2 blending modes, track mattes,
/// preserve transparency, motion blur; 3 footage fields, proxy switch and file info;
/// 4 guides; 5 masks, shapes and gradients; 6 operations on paths; 7 masks that
/// are soft by vertex; 8 fonts of the system, texts in a box; 9 effects on layers;
/// 10 expressions of properties; 11 a stroke along the letters of a text; 12 parts of a text
/// with values of their own; 13 the case and place of letters, features and axes of fonts.
/// 14 animators of texts; 15 texts on a path.
/// Schemas 1 to 14 read as 15 with defaults.
pub const SCHEMA_VERSION: u32 = 15;

/// Refuse project files larger than this before parsing them.
pub const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;

#[derive(Debug, thiserror::Error)]
pub enum LoadError {
    #[error("cannot read project file: {0}")]
    Io(#[from] std::io::Error),
    #[error("project file is {0} bytes, the limit is {MAX_FILE_BYTES}")]
    TooLarge(u64),
    #[error("project file is not valid: {0}")]
    Parse(#[from] serde_json::Error),
    #[error(
        "project was saved by a newer MISH Effects (schema {found}, this build reads up to {SCHEMA_VERSION})"
    )]
    NewerSchema { found: u32 },
    #[error("project is not consistent: {0}")]
    Invalid(#[from] CmdError),
}

#[derive(Debug, thiserror::Error)]
pub enum SaveError {
    #[error("cannot write project file: {0}")]
    Io(#[from] std::io::Error),
    #[error("cannot encode project: {0}")]
    Encode(#[from] serde_json::Error),
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileV2 {
    schema: u32,
    project: Project,
}

/// Encode a project. Media paths become relative to `base_dir` where possible.
pub fn to_bytes(project: &Project, base_dir: &Path) -> Result<Vec<u8>, SaveError> {
    let file = FileV2 {
        schema: SCHEMA_VERSION,
        project: paths::map_media(project, |p| paths::to_stored(p, base_dir)),
    };
    let mut out = serde_json::to_vec_pretty(&file)?;
    out.push(b'\n');
    Ok(out)
}

/// Decode a project of any supported schema. Relative media paths resolve against `base_dir`.
pub fn from_bytes(bytes: &[u8], base_dir: &Path) -> Result<Project, LoadError> {
    // Read the schema number first, so a newer file gives a clear error
    // instead of an "unknown field" one.
    #[derive(Deserialize)]
    struct Header {
        schema: u32,
    }
    let header: Header = serde_json::from_slice(bytes)?;
    let project = match header.schema {
        0 => migrate_v0(serde_json::from_slice(bytes)?),
        // Schemas 1 to 14 differ only by fields that have defaults, and by what they lack.
        1..=14 | SCHEMA_VERSION => serde_json::from_slice::<FileV2>(bytes)?.project,
        found => return Err(LoadError::NewerSchema { found }),
    };
    let project = paths::map_media(&project, |p| paths::from_stored(p, base_dir));
    mish_core::validate::project(&project)?;
    Ok(project)
}

/// Load a project file.
pub fn load(path: &Path) -> Result<Project, LoadError> {
    let len = std::fs::metadata(path)?.len();
    if len > MAX_FILE_BYTES {
        return Err(LoadError::TooLarge(len));
    }
    from_bytes(&std::fs::read(path)?, &base_dir(path))
}

/// The directory relative media paths are stored against.
pub fn base_dir(project_file: &Path) -> PathBuf {
    let abs = std::path::absolute(project_file).unwrap_or_else(|_| project_file.to_path_buf());
    abs.parent().map(Path::to_path_buf).unwrap_or_default()
}

/// The temporary file a save writes before renaming it into place.
pub fn temp_path(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    path.with_file_name(format!(".{name}.saving"))
}

/// Save atomically. Returns the bytes written (the journal records their hash).
pub fn save(project: &Project, path: &Path) -> Result<Vec<u8>, SaveError> {
    let bytes = to_bytes(project, &base_dir(path))?;
    write_atomic(path, &bytes)?;
    Ok(bytes)
}

/// Write `bytes` to `path` so that readers see either the old or the new content.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let tmp = temp_path(path);
    let result = (|| {
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        rename_replacing(&tmp, path)?;
        sync_dir(path)
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    result
}

/// Rename over an existing file. On Windows a virus scanner or the search indexer may hold
/// a file for a moment after it is written, and the rename fails with "access denied";
/// retry for up to about a second before giving up.
fn rename_replacing(from: &Path, to: &Path) -> std::io::Result<()> {
    let mut attempt = 0;
    loop {
        match std::fs::rename(from, to) {
            Err(e)
                if cfg!(windows)
                    && e.kind() == std::io::ErrorKind::PermissionDenied
                    && attempt < 20 =>
            {
                attempt += 1;
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            other => return other,
        }
    }
}

/// Make the rename durable (POSIX needs the directory flushed; Windows has no equivalent).
fn sync_dir(path: &Path) -> std::io::Result<()> {
    #[cfg(unix)]
    if let Some(dir) = path.parent() {
        let dir = if dir.as_os_str().is_empty() {
            Path::new(".")
        } else {
            dir
        };
        std::fs::File::open(dir)?.sync_all()?;
    }
    #[cfg(not(unix))]
    let _ = path;
    Ok(())
}

/// Schema 0 (phase 0): a list of compositions with a background.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct FileV0 {
    #[allow(dead_code)]
    schema: u32,
    comps: Vec<CompV0>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CompV0 {
    #[allow(dead_code)]
    id: String,
    name: String,
    width: u32,
    height: u32,
    frame_rate: FrameRate,
    duration_frames: u64,
    background: [f64; 3],
}

fn migrate_v0(v0: FileV0) -> Project {
    let mut p = Project::new();
    for c in v0.comps {
        let id = Id(p.next_id);
        p.next_id += 1;
        let frames = i64::try_from(c.duration_frames).unwrap_or(i64::MAX);
        let settings = CompSettings {
            width: c.width,
            height: c.height,
            pixel_aspect: [1, 1],
            frame_rate: c.frame_rate,
            duration: c.frame_rate.frame_to_time(frames),
            start_time: Time::ZERO,
            background: c.background,
            motion_blur: Default::default(),
        };
        p.items.insert(
            id,
            Item {
                name: c.name,
                parent: None,
                kind: ItemKind::Comp(Comp::new(settings)),
            },
        );
    }
    p
}
