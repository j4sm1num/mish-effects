// SPDX-License-Identifier: GPL-3.0-only
//! Media commands: probe a file, import it into a project, export a composition.

use mish_core::command::Command;
use mish_core::project::AlphaMode;
use mish_core::{Doc, Id, Project};
use mish_media::client::{Handle, MediaClient, OpenOptions};
use mish_media::proto::MediaInfo;
use std::path::Path;

pub fn probe(file: &Path, sequence: Option<[u32; 2]>) -> Result<MediaInfo, String> {
    let (_, _, mut info) = open(file, sequence)?;
    if let Some(v) = info.video.as_mut()
        && let Some(t) = v.times.as_mut()
        && t.len() > 8
    {
        // Variable-rate times can run to tens of thousands; show the start.
        t.truncate(8);
    }
    Ok(info)
}

fn open(
    file: &Path,
    sequence: Option<[u32; 2]>,
) -> Result<(MediaClient, Handle, MediaInfo), String> {
    let mut c = MediaClient::new().map_err(|e| e.to_string())?;
    let (h, info) = c
        .open(
            file,
            OpenOptions {
                sequence,
                hardware: true,
            },
        )
        .map_err(|e| format!("{}: {e}", file.display()))?;
    eprintln!("helper: {}", c.ffmpeg_version().unwrap_or("?"));
    if let Some(hold) = c.hold() {
        eprintln!("helper runs {hold}");
    }
    for w in &info.warnings {
        eprintln!("warning: {}: {w}", file.display());
    }
    Ok((c, h, info))
}

/// Adds `file` as footage and, when `comp` is given, as a layer on top of it, centred and
/// as long as the footage (or the composition, for stills).
/// An SVG, PDF or PSD file as a composition with its layers. It is as long and as fast as `like`,
/// or ten seconds at 30 frames. Gives the project and the id of the composition, and says on stderr
/// what did not come over.
pub fn import_drawing(
    project: Project,
    file: &Path,
    like: Option<Id>,
) -> Result<(Project, Id), String> {
    use mish_interop::svg;
    let name = file
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "drawing".into());
    let data = std::fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let comp = project.peek_id();
    let names = svg::Names {
        layer: &name,
        ..svg::Names::default()
    };
    let mut drawing =
        mish_interop::read(&data, &names).map_err(|e| format!("{}: {e}", file.display()))?;
    let managed = project.settings.working_space.is_some();
    let mut pictures = Vec::new();
    for (i, saved) in drawing.save_pictures(file).into_iter().enumerate() {
        let read = saved.map_err(|e| e.to_string()).and_then(|path| {
            let path = std::fs::canonicalize(path).map_err(|e| e.to_string())?;
            let info = probe(&path, None)?;
            let path = path.to_string_lossy();
            Ok(mish_media::source::footage_for(&path, None, &info, managed))
        });
        if let Err(why) = &read {
            let name = drawing.pictures[i].name.clone();
            eprintln!("{name}: {why}");
            drawing.lost_picture(&name);
        }
        pictures.push(read.ok());
    }
    let like = match like {
        Some(id) => project
            .comp(id)
            .ok_or("no such composition")?
            .settings
            .clone(),
        None => mish_core::CompSettings {
            width: 1,
            height: 1,
            pixel_aspect: [1, 1],
            frame_rate: mish_core::FrameRate::FPS_30,
            duration: mish_core::Time(10 * mish_core::time::FLICKS_PER_SECOND),
            start_time: mish_core::Time::ZERO,
            background: [0.0; 3],
            motion_blur: mish_core::project::MotionBlur::default(),
        },
    };
    let mut doc = Doc::new(project);
    doc.apply(Command::Batch {
        label: "cmd-import".into(),
        commands: drawing.commands(comp, &name, None, &like, &pictures),
    })
    .map_err(|e| e.to_string())?;
    for l in &drawing.left_out {
        let at = if l.at.is_empty() {
            String::new()
        } else {
            format!(", first at {:?}", l.at)
        };
        eprintln!("left out: {:?}, {} times{at}", l.what, l.times);
    }
    Ok((doc.project().clone(), comp))
}

pub fn import(
    project: Project,
    file: &Path,
    sequence: Option<[u32; 2]>,
    comp: Option<Id>,
) -> Result<(Project, Id), String> {
    let abs = std::fs::canonicalize(file).map_err(|e| format!("{}: {e}", file.display()))?;
    let (mut client, h, info) = open(&abs, sequence)?;
    let mut footage = mish_media::source::footage_for(
        &abs.to_string_lossy(),
        sequence,
        &info,
        project.settings.working_space.is_some(),
    );
    mish_media::look::interpret(&mut client, h, &info, &mut footage);
    if footage.alpha == AlphaMode::Premultiplied {
        eprintln!("transparency: multiplied into the colours");
    }
    if let Some(film) = footage.film() {
        eprintln!(
            "film in the fields, its cycle begins with frame {}",
            film.start + 1
        );
    }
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
        let layer = mish_media::source::footage_layer(&name, item, &footage, &c);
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
