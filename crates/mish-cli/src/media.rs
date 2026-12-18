// SPDX-License-Identifier: GPL-3.0-only
//! Media commands: probe a file, import it into a project, export a composition.

use mish_audio::{FootageAudio, Mixer, WavFormat, WavWriter};
use mish_core::command::Command;
use mish_core::layer::{Layer, LayerKind, props};
use mish_core::project::Footage;
use mish_core::property::path;
use mish_core::time::Time;
use mish_core::value::Value;
use mish_core::{Doc, Id, Project};
use mish_media::client::{MediaClient, OpenOptions};
use mish_media::proto::{
    AudioCodec, AudioEncode, EncodeSettings, MediaInfo, VideoCodec, VideoEncode,
};
use mish_render::{Engine, FootageMedia, RenderSettings};
use std::path::{Path, PathBuf};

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
    let mut footage = Footage::file(abs.to_string_lossy());
    footage.sequence = sequence;
    footage.meta = Some(mish_media::source::meta(&info));
    if let Some(v) = &info.video {
        footage.pixel_aspect = mish_media::source::pixel_aspect(v);
        // In a colour-managed project, take the file's own colour tags.
        if project.settings.working_space.is_some() {
            footage.color_space = mish_media::source::suggest_color_space(v).map(str::to_owned);
        }
        if v.alpha {
            footage.alpha = mish_core::project::AlphaMode::Straight;
        }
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
        let meta = footage
            .meta
            .clone()
            .unwrap_or_else(|| mish_media::source::meta(&info));
        let len = if meta.still || meta.duration <= Time::ZERO {
            c.duration
        } else {
            meta.duration.min(c.duration)
        };
        let mut layer = Layer::new(name, LayerKind::Footage { item }, Time::ZERO, len);
        let t = |n: &str| path(&[props::TRANSFORM, n]);
        if let Some(p) = layer.props.get_mut(&t(props::ANCHOR)) {
            p.value = Value::Vec3([
                f64::from(meta.width) / 2.0,
                f64::from(meta.height) / 2.0,
                0.0,
            ]);
        }
        if let Some(p) = layer.props.get_mut(&t(props::POSITION)) {
            p.value = Value::Vec3([f64::from(c.width) / 2.0, f64::from(c.height) / 2.0, 0.0]);
        }
        if meta.has_audio {
            layer = layer.with_audio();
        }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Movie(VideoCodec),
    Png8,
    Png16,
    Exr,
    Wav,
}

pub fn kind(name: &str) -> Option<Kind> {
    Some(match name {
        "h264" => Kind::Movie(VideoCodec::H264),
        "hevc" => Kind::Movie(VideoCodec::Hevc),
        "prores422" => Kind::Movie(VideoCodec::ProRes422),
        "prores422hq" => Kind::Movie(VideoCodec::ProRes422Hq),
        "prores4444" => Kind::Movie(VideoCodec::ProRes4444),
        "png" => Kind::Png8,
        "png16" => Kind::Png16,
        "exr" => Kind::Exr,
        "wav" => Kind::Wav,
        _ => return None,
    })
}

/// `name_####.png` with the frame number in place of the `#`s, or `_00000` before the
/// extension when there are none.
fn numbered(out: &Path, frame: i64) -> PathBuf {
    let s = out.to_string_lossy();
    if let (Some(a), Some(b)) = (s.find('#'), s.rfind('#')) {
        let width = b - a + 1;
        return PathBuf::from(format!("{}{:0width$}{}", &s[..a], frame, &s[b + 1..]));
    }
    let stem = out
        .file_stem()
        .map(|x| x.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = out
        .extension()
        .map(|x| x.to_string_lossy().into_owned())
        .unwrap_or_default();
    out.with_file_name(format!("{stem}_{frame:05}.{ext}"))
}

/// Footage items used by `comp`, nested compositions included.
fn used_footage(project: &Project, comp: Id, depth: u32, out: &mut Vec<Id>) {
    let Some(c) = project.comp(comp) else {
        return;
    };
    if depth >= 32 {
        return;
    }
    for l in c.layers.values() {
        match l.kind {
            LayerKind::Footage { item } if !out.contains(&item) => out.push(item),
            LayerKind::Comp { item } => used_footage(project, item, depth + 1, out),
            _ => {}
        }
    }
}

/// Every footage the composition uses that cannot be read, with the reason.
fn unreadable(project: &Project, comp: Id, media: &FootageMedia) -> Vec<String> {
    let mut items = Vec::new();
    used_footage(project, comp, 0, &mut items);
    items
        .into_iter()
        .filter_map(|id| {
            media.info(id);
            media.error(id).map(|e| {
                let name = project.items.get(&id).map_or("?", |i| i.name.as_str());
                format!("{name}: {e}")
            })
        })
        .collect()
}

/// True when any footage under `comp` (nested compositions included) has sound.
fn has_audio(project: &Project, comp: Id, media: &FootageMedia, depth: u32) -> bool {
    let Some(c) = project.comp(comp) else {
        return false;
    };
    depth < 32
        && c.layers.values().any(|l| {
            l.switches.audio
                && match l.kind {
                    LayerKind::Footage { item } => {
                        media.info(item).is_some_and(|i| i.audio.is_some())
                    }
                    LayerKind::Comp { item } => has_audio(project, item, media, depth + 1),
                    _ => false,
                }
        })
}

pub struct Export {
    pub kind: Kind,
    pub from: i64,
    pub to: i64,
    pub hardware: bool,
    /// For movies: `None` decides from the composition.
    pub audio: Option<Option<AudioCodec>>,
    /// Render even when some footage cannot be read: those layers come out empty.
    pub allow_missing: bool,
}

const RATE: u32 = 48_000;

pub fn export(
    engine: &mut Engine,
    project: &Project,
    comp: Id,
    out: &Path,
    x: &Export,
) -> Result<String, String> {
    let c = project.comp(comp).ok_or("no such composition")?;
    let fr = c.settings.frame_rate;
    let media = FootageMedia::new(MediaClient::new().map_err(|e| e.to_string())?);
    media.sync(project);
    let settings = RenderSettings::default();
    let mixer = Mixer::new(RATE).map_err(|e| e.to_string())?;
    let audio_src = FootageAudio::new(MediaClient::new().map_err(|e| e.to_string())?, RATE);
    audio_src.sync(project);
    // A render with holes where footage should be is not a result: stop, unless asked.
    let missing = unreadable(project, comp, &media);
    if !missing.is_empty() {
        let list = missing.join("\n  ");
        if !x.allow_missing {
            return Err(format!(
                "footage cannot be read (use --allow-missing to render without it):\n  {list}"
            ));
        }
        eprintln!("warning: rendering without footage that cannot be read:\n  {list}");
    }
    let samples_of = |frame: i64| mixer.sample_at(fr.frame_to_time(frame));
    let mix_range = |a: i64, b: i64| {
        let mut buf = vec![0.0f32; 2 * (b - a).max(0) as usize];
        mixer.render(project, comp, a, &mut buf, &audio_src);
        buf
    };
    let frames = x.to - x.from;
    match x.kind {
        Kind::Wav => {
            let mut w =
                WavWriter::create(out, RATE, WavFormat::Pcm24).map_err(|e| e.to_string())?;
            let (a, b) = (samples_of(x.from), samples_of(x.to));
            let mut s = a;
            while s < b {
                let n = (b - s).min(i64::from(RATE));
                w.write(&mix_range(s, s + n)).map_err(|e| e.to_string())?;
                s += n;
            }
            w.finish().map_err(|e| e.to_string())?;
            Ok(format!("{} s of audio", (b - a) as f64 / f64::from(RATE)))
        }
        Kind::Png8 | Kind::Png16 | Kind::Exr => {
            if let Some(dir) = out.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            for f in x.from..x.to {
                let (w, h, px) = engine
                    .render_output_f32(project, comp, f, &settings, &media)
                    .map_err(|e| e.to_string())?;
                let p = numbered(out, f);
                let r = match x.kind {
                    Kind::Png8 => {
                        let b: Vec<u8> = px
                            .iter()
                            .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
                            .collect();
                        image::save_buffer(&p, &b, w, h, image::ColorType::Rgba8)
                    }
                    Kind::Png16 => {
                        let b: Vec<u16> = px
                            .iter()
                            .map(|v| (v.clamp(0.0, 1.0) * 65535.0).round() as u16)
                            .collect();
                        image::ImageBuffer::<image::Rgba<u16>, _>::from_raw(w, h, b)
                            .ok_or_else(|| {
                                image::ImageError::Parameter(
                                    image::error::ParameterError::from_kind(
                                        image::error::ParameterErrorKind::DimensionMismatch,
                                    ),
                                )
                            })
                            .and_then(|img| img.save(&p))
                    }
                    _ => image::ImageBuffer::<image::Rgba<f32>, _>::from_raw(w, h, px)
                        .ok_or_else(|| {
                            image::ImageError::Parameter(image::error::ParameterError::from_kind(
                                image::error::ParameterErrorKind::DimensionMismatch,
                            ))
                        })
                        .and_then(|img| img.save(&p)),
                };
                r.map_err(|e| format!("{}: {e}", p.display()))?;
            }
            Ok(format!("{frames} frames"))
        }
        Kind::Movie(codec) => {
            let alpha = codec == VideoCodec::ProRes4444;
            let ext = out
                .extension()
                .and_then(|e| e.to_str())
                .unwrap_or("")
                .to_ascii_lowercase();
            let audio = match x.audio {
                Some(a) => a,
                None if has_audio(project, comp, &media, 0) => Some(if ext == "mov" {
                    AudioCodec::Pcm24
                } else {
                    AudioCodec::Aac
                }),
                None => None,
            };
            let mut client = MediaClient::new().map_err(|e| e.to_string())?;
            let settings_enc = EncodeSettings {
                video: Some(VideoEncode {
                    codec,
                    width: c.settings.width,
                    height: c.settings.height,
                    rate: [fr.num(), fr.den()],
                    bit_rate: None,
                    hardware: x.hardware,
                }),
                audio: audio.map(|codec| AudioEncode { codec, rate: RATE }),
            };
            let enc = client
                .encode_start(out, settings_enc)
                .map_err(|e| e.to_string())?;
            let used = format!(
                "{}{}",
                enc.video.clone().unwrap_or_default(),
                enc.audio
                    .as_ref()
                    .map(|a| format!(" + {a}"))
                    .unwrap_or_default()
            );
            for f in x.from..x.to {
                let (w, h, px) = engine
                    .render_output_f32(project, comp, f, &settings, &media)
                    .map_err(|e| e.to_string())?;
                // Without an alpha channel the picture is composed over black.
                let rgba: Vec<u16> = px
                    .chunks_exact(4)
                    .flat_map(|p| {
                        let a = p[3].clamp(0.0, 1.0);
                        let k = if alpha { 1.0 } else { a };
                        [p[0] * k, p[1] * k, p[2] * k, if alpha { a } else { 1.0 }]
                    })
                    .map(|v| (v.clamp(0.0, 1.0) * 65535.0).round() as u16)
                    .collect();
                client
                    .encode_video(&enc, w, h, &rgba)
                    .map_err(|e| e.to_string())?;
                if audio.is_some() {
                    let buf = mix_range(samples_of(f), samples_of(f + 1));
                    client.encode_audio(&enc, &buf).map_err(|e| e.to_string())?;
                }
            }
            client.encode_finish(enc).map_err(|e| e.to_string())?;
            Ok(format!("{frames} frames with {used}"))
        }
    }
}

pub fn parse_range(s: &str) -> Option<[u32; 2]> {
    let (a, b) = s.split_once("..")?;
    Some([a.trim().parse().ok()?, b.trim().parse().ok()?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sequence_names() {
        assert_eq!(
            numbered(Path::new("out/f_####.png"), 7),
            PathBuf::from("out/f_0007.png")
        );
        assert_eq!(
            numbered(Path::new("out/f.exr"), 12),
            PathBuf::from("out/f_00012.exr")
        );
        assert_eq!(parse_range("1..120"), Some([1, 120]));
    }
}
