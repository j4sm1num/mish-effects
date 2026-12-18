// SPDX-License-Identifier: GPL-3.0-only
//! Media commands: probe a file, import it into a project, export a composition.

use mish_core::command::Command;
use mish_core::{Doc, Id, Project};
use mish_media::client::{MediaClient, OpenOptions};
use mish_media::proto::MediaInfo;
use std::path::Path;

pub fn probe(file: &Path, sequence: Option<[u32; 2]>) -> Result<MediaInfo, String> {
    let mut c = MediaClient::new().map_err(|e| e.to_string())?;
    let (_, mut info) = c
        .open(
            file,
            OpenOptions {
                sequence,
                hardware: true,
            },
        )
        .map_err(|e| format!("{}: {e}", file.display()))?;
    if let Some(v) = info.video.as_mut()
        && let Some(t) = v.times.as_mut()
        && t.len() > 8
    {
        // Variable-rate times can run to tens of thousands; show the start.
        t.truncate(8);
    }
    eprintln!("helper: {}", c.ffmpeg_version().unwrap_or("?"));
    for w in &info.warnings {
        eprintln!("warning: {}: {w}", file.display());
    }
    Ok(info)
}

/// Adds `file` as footage and, when `comp` is given, as a layer on top of it, centred and
/// as long as the footage (or the composition, for stills).
pub fn import(
    project: Project,
    file: &Path,
    sequence: Option<[u32; 2]>,
    comp: Option<Id>,
) -> Result<(Project, Id), String> {
    let abs = std::fs::canonicalize(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let info = probe(&abs, sequence)?;
    let footage = mish_media::source::footage_for(
        &abs.to_string_lossy(),
        sequence,
        &info,
        project.settings.working_space.is_some(),
    );
    let name = abs
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "footage".into());
    let mut doc = Doc::new(project);
    let item = doc.project().peek_id();
    doc.apply(Command::AddFootage {
        id: item,
        name: name.clone(),
        parent: None,
        footage: footage.clone(),
    })
    .map_err(|e| e.to_string())?;
    if let Some(comp) = comp {
        let c = doc
            .project()
            .comp(comp)
            .ok_or("no such composition")?
            .settings
            .clone();
        let meta = footage
            .meta
            .clone()
            .unwrap_or_else(|| mish_media::source::meta(&info));
        let layer = mish_media::source::footage_layer(&name, item, &meta, &c);
        let id = doc.project().peek_id();
        doc.apply(Command::AddLayer {
            comp,
            id,
            index: 0,
            layer: Box::new(layer),
        })
        .map_err(|e| e.to_string())?;
    }
    Ok((doc.project().clone(), item))
}

pub fn parse_range(s: &str) -> Option<[u32; 2]> {
    let (a, b) = s.split_once("..")?;
    Some([a.trim().parse().ok()?, b.trim().parse().ok()?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ranges() {
        assert_eq!(parse_range("1..120"), Some([1, 120]));
        assert_eq!(parse_range("x..2"), None);
    }
}
