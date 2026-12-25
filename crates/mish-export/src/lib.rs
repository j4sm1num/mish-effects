// SPDX-License-Identifier: GPL-3.0-only
//! Writing a composition to files: movies through the media helper's encoders, PNG and
//! EXR sequences, WAV. Shared by the command line tool and the window's render queue.
#![forbid(unsafe_code)]

mod part;

use mish_audio::{FootageAudio, Mixer, WavFormat, WavWriter};
use mish_core::layer::LayerKind;
use mish_core::{Comp, Id, Layer, Project};
use mish_media::client::MediaClient;
use mish_media::proto::{AudioCodec, AudioEncode, EncodeSettings, VideoCodec, VideoEncode};
use mish_render::{Engine, FootageMedia, RenderSettings};
use part::Part;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The error of an export stopped by its progress callback.
pub const STOPPED: &str = "stopped";

fn with_warnings(done: String, warnings: &[String]) -> String {
    if warnings.is_empty() {
        done
    } else {
        format!("{done}; warning: {}", warnings.join("; "))
    }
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
fn used_footage(project: &Project, comp: Id) -> Vec<Id> {
    let mut out = Vec::new();
    for c in used_comps(project, comp, |_| true) {
        for l in c.layers.values() {
            if let LayerKind::Footage { item } = l.kind
                && !out.contains(&item)
            {
                out.push(item);
            }
        }
    }
    out
}

/// `comp` and the compositions nested in it through layers that `through` accepts, each once.
fn used_comps(project: &Project, comp: Id, through: fn(&Layer) -> bool) -> Vec<&Comp> {
    let (mut seen, mut open) = (BTreeSet::new(), vec![comp]);
    let mut out = Vec::new();
    while let Some(id) = open.pop() {
        if let Some(c) = project.comp(id).filter(|_| seen.insert(id)) {
            open.extend(c.layers.values().filter_map(|l| match l.kind {
                LayerKind::Comp { item } if through(l) => Some(item),
                _ => None,
            }));
            out.push(c);
        }
    }
    out
}

/// Every footage the composition uses that cannot be read, with the reason.
fn unreadable(project: &Project, comp: Id, media: &FootageMedia) -> Vec<String> {
    used_footage(project, comp)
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
fn has_audio(project: &Project, comp: Id, media: &FootageMedia) -> bool {
    let heard = used_comps(project, comp, |l| l.switches.audio);
    heard.into_iter().any(|c| {
        c.layers.values().any(|l| match l.kind {
            LayerKind::Footage { item } if l.switches.audio => {
                media.info(item).is_some_and(|i| i.audio.is_some())
            }
            _ => false,
        })
    })
}

#[derive(Clone, Debug)]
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

/// Why a composition of these sides cannot be written as `kind`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Unfit {
    #[error("H.264 and HEVC need even sides; the composition is {0} × {1}")]
    OddSides(u32, u32),
}

impl Kind {
    /// What stands in the way of writing `c` like this. Known before anything is rendered.
    pub fn unfit(self, c: &Comp) -> Option<Unfit> {
        let (w, h) = (c.settings.width, c.settings.height);
        // Their colour has half the resolution of the picture.
        let halves = matches!(self, Kind::Movie(VideoCodec::H264 | VideoCodec::Hevc));
        (halves && (w % 2 == 1 || h % 2 == 1)).then_some(Unfit::OddSides(w, h))
    }
}

/// Render and write `comp` of `project` as `x` says. `progress` hears about every frame
/// (frames done, frames in all) and stops the export by returning `false`: frames written
/// so far stay, and so does the beginning of a movie or of sound if no other file has the
/// name. A file that was there is replaced only by a whole one.
pub fn export(
    engine: &mut Engine,
    project: &Project,
    comp: Id,
    out: &Path,
    x: &Export,
    progress: &mut dyn FnMut(i64, i64) -> bool,
) -> Result<String, String> {
    let c = project.comp(comp).ok_or("no such composition")?;
    if let Some(why) = x.kind.unfit(c) {
        return Err(why.to_string());
    }
    let mut warnings: Vec<String> = Vec::new();
    let fr = c.settings.frame_rate;
    let media = FootageMedia::new(MediaClient::new().map_err(|e| e.to_string())?);
    media.sync(project);
    let settings = RenderSettings::default();
    let mixer = Mixer::new(RATE).map_err(|e| e.to_string())?;
    let mixer = mixer.with_host(mish_render::plan::host());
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
        warnings.push(format!(
            "rendering without footage that cannot be read:\n  {list}"
        ));
    }
    // What went wrong on the way does not stop it: the keyframes count there.
    let all = |mut warnings: Vec<String>| {
        warnings.extend(mish_render::expression_problems(project));
        warnings
    };
    let samples_of = |frame: i64| mixer.sample_at(fr.frame_to_time(frame));
    let mix_range = |a: i64, b: i64| {
        let mut buf = vec![0.0f32; 2 * (b - a).max(0) as usize];
        mixer.render(project, comp, a, &mut buf, &audio_src);
        buf
    };
    // Footage that opened can still fail at a later frame: that is a hole as well.
    let draw = |engine: &mut Engine, f: i64| {
        let before = engine.stats.missing_media;
        let frame = engine
            .render_output_f32(project, comp, f, &settings, &media)
            .map_err(|e| e.to_string())?;
        if engine.stats.missing_media > before && !x.allow_missing {
            let why = unreadable(project, comp, &media).join("\n  ");
            return Err(format!("footage cannot be read at frame {f}:\n  {why}"));
        }
        Ok(frame)
    };
    let frames = x.to - x.from;
    match x.kind {
        Kind::Wav => {
            let part = Part::new(out);
            let mut w = WavWriter::create(part.path(), RATE, WavFormat::Pcm24)
                .map_err(|e| format!("{}: {e}", out.display()))?;
            let (a, b) = (samples_of(x.from), samples_of(x.to));
            let mut s = a;
            let mut stopped = false;
            while s < b {
                let done = fr.time_to_frame(mixer.time_of(s)) - x.from;
                if !progress(done.clamp(0, frames), frames) {
                    stopped = true;
                    break;
                }
                let n = (b - s).min(i64::from(RATE));
                w.write(&mix_range(s, s + n)).map_err(|e| e.to_string())?;
                s += n;
            }
            w.finish().map_err(|e| e.to_string())?;
            if stopped {
                if s > a {
                    part.finish_short()?;
                }
                return Err(STOPPED.into());
            }
            part.finish()?;
            progress(frames, frames);
            Ok(with_warnings(
                format!("{} s of audio", (b - a) as f64 / f64::from(RATE)),
                &all(warnings),
            ))
        }
        Kind::Png8 | Kind::Png16 | Kind::Exr => {
            if let Some(dir) = out.parent() {
                std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
            }
            for f in x.from..x.to {
                if !progress(f - x.from, frames) {
                    return Err(STOPPED.into());
                }
                let (w, h, px) = draw(engine, f)?;
                let name = numbered(out, f);
                let part = Part::new(&name);
                let p = part.path();
                let r = match x.kind {
                    Kind::Png8 => {
                        let b: Vec<u8> = px
                            .iter()
                            .map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8)
                            .collect();
                        image::save_buffer(p, &b, w, h, image::ColorType::Rgba8)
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
                            .and_then(|img| img.save(p))
                    }
                    _ => image::ImageBuffer::<image::Rgba<f32>, _>::from_raw(w, h, px)
                        .ok_or_else(|| {
                            image::ImageError::Parameter(image::error::ParameterError::from_kind(
                                image::error::ParameterErrorKind::DimensionMismatch,
                            ))
                        })
                        .and_then(|img| img.save(p)),
                };
                r.map_err(|e| format!("{}: {e}", name.display()))?;
                part.finish()?;
            }
            progress(frames, frames);
            Ok(with_warnings(format!("{frames} frames"), &all(warnings)))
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
                None if has_audio(project, comp, &media) => Some(if ext == "mov" {
                    AudioCodec::Pcm24
                } else {
                    AudioCodec::Aac
                }),
                None => None,
            };
            // Dropped after the client, whose helper holds the file.
            let part = Part::new(out);
            let mut client = MediaClient::for_writing().map_err(|e| e.to_string())?;
            let settings_enc = EncodeSettings {
                video: Some(VideoEncode {
                    codec,
                    width: c.settings.width,
                    height: c.settings.height,
                    rate: [fr.num(), fr.den()],
                    pixel_aspect: c.settings.pixel_aspect,
                    bit_rate: None,
                    hardware: x.hardware,
                }),
                audio: audio.map(|codec| AudioEncode { codec, rate: RATE }),
            };
            let enc = client
                .encode_start(part.path(), settings_enc)
                .map_err(|e| e.to_string())?;
            let used = format!(
                "{}{}",
                enc.video.clone().unwrap_or_default(),
                enc.audio
                    .as_ref()
                    .map(|a| format!(" + {a}"))
                    .unwrap_or_default()
            );
            let mut stopped = None;
            for f in x.from..x.to {
                if !progress(f - x.from, frames) {
                    stopped = Some(f);
                    break;
                }
                let (w, h, px) = draw(engine, f)?;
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
            if let Some(at) = stopped {
                if at > x.from {
                    part.finish_short()?;
                }
                return Err(STOPPED.into());
            }
            part.finish()?;
            progress(frames, frames);
            Ok(with_warnings(
                format!("{frames} frames with {used}"),
                &all(warnings),
            ))
        }
    }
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
    }

    #[test]
    fn kinds_by_name() {
        assert_eq!(kind("h264"), Some(Kind::Movie(VideoCodec::H264)));
        assert_eq!(kind("png16"), Some(Kind::Png16));
        assert_eq!(kind("gif"), None);
    }
}
