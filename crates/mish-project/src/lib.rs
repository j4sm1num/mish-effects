// SPDX-License-Identifier: GPL-3.0-only
//! The `.mish` project format.
//!
//! JSON with a stable field order and a schema number, so it diffs well in git
//! (docs/ROADMAP.md, phase 1). Phase 0 schema holds compositions with a background only;
//! layers, atomic save, the command journal and recovery arrive in phase 1.
#![forbid(unsafe_code)]

use mish_core::FrameRate;
use serde::{Deserialize, Serialize};
use std::path::Path;

/// The newest schema this build can read and the one it writes.
pub const SCHEMA_VERSION: u32 = 0;

/// Refuse project files larger than this before parsing them.
pub const MAX_FILE_BYTES: u64 = 256 * 1024 * 1024;

/// Largest composition side, in pixels.
pub const MAX_COMP_SIDE: u32 = 30_000;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Project {
    pub schema: u32,
    pub comps: Vec<Comp>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Comp {
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub frame_rate: FrameRate,
    pub duration_frames: u64,
    /// Background color, non-linear sRGB, 0..1.
    pub background: [f32; 3],
}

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
    #[error("composition {comp:?}: {problem}")]
    Invalid { comp: String, problem: String },
}

impl Project {
    pub fn load(path: &Path) -> Result<Project, LoadError> {
        let len = std::fs::metadata(path)?.len();
        if len > MAX_FILE_BYTES {
            return Err(LoadError::TooLarge(len));
        }
        Project::from_json(&std::fs::read_to_string(path)?)
    }

    pub fn from_json(text: &str) -> Result<Project, LoadError> {
        // Read the schema number first, so a newer file gives a clear error
        // instead of an "unknown field" one.
        #[derive(Deserialize)]
        struct Header {
            schema: u32,
        }
        let header: Header = serde_json::from_str(text)?;
        if header.schema > SCHEMA_VERSION {
            return Err(LoadError::NewerSchema {
                found: header.schema,
            });
        }
        let project: Project = serde_json::from_str(text)?;
        project.validate()?;
        Ok(project)
    }

    pub fn to_json(&self) -> String {
        let mut s = serde_json::to_string_pretty(self).unwrap_or_default();
        s.push('\n');
        s
    }

    /// Find a composition by id, or by name if no id matches.
    pub fn comp(&self, key: &str) -> Option<&Comp> {
        self.comps
            .iter()
            .find(|c| c.id == key)
            .or_else(|| self.comps.iter().find(|c| c.name == key))
    }

    fn validate(&self) -> Result<(), LoadError> {
        let mut ids = std::collections::HashSet::new();
        for c in &self.comps {
            let bad = |problem: &str| LoadError::Invalid {
                comp: c.id.clone(),
                problem: problem.to_owned(),
            };
            if !ids.insert(c.id.as_str()) {
                return Err(bad("duplicate id"));
            }
            if c.width == 0 || c.height == 0 || c.width > MAX_COMP_SIDE || c.height > MAX_COMP_SIDE
            {
                return Err(bad(&format!(
                    "size must be 1..={MAX_COMP_SIDE} pixels per side"
                )));
            }
            if c.duration_frames == 0 {
                return Err(bad("duration must be at least one frame"));
            }
            if c.background.iter().any(|v| !v.is_finite()) {
                return Err(bad("background color must be finite"));
            }
        }
        Ok(())
    }
}
