// SPDX-License-Identifier: GPL-3.0-only
//! One render: every frame is drawn once and goes to all the files that want it.

use crate::film::Film;
use crate::flow::{self, Pixels, Shot, Step, Still, Values};
use crate::part::Part;
use crate::report::{Broken, ExportError, Report, Unread, Warning, Wrote};
use crate::work::Work;
use crate::{Go, How, Kind, Output, layers, used_comps, used_footage};
use mish_audio::{FootageAudio, Mixer, WavFormat, WavWriter};
use mish_core::layer::LayerKind;
use mish_core::project::ItemKind;
use mish_core::{Comp, Id, Project};
use mish_media::client::MediaClient;
use mish_media::planar::Planar;
use mish_media::proto::{AudioCodec, AudioEncode, VideoEncode};
use mish_render::{Engine, FootageMedia, Kept, RenderSettings};
use std::collections::BTreeSet;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::sync::{Mutex, PoisonError};
use std::time::UNIX_EPOCH;

/// Where the number of a frame goes in the name of a file, in bytes: the last row of `#` there. One
/// in the name of a folder belongs to that name.
pub fn number_at(out: &Path) -> Option<Range<usize>> {
    let name = out.file_name()?.to_string_lossy();
    let end = name.rfind('#')? + 1;
    let start = name[..end].trim_end_matches('#').len();
    Some(start..end)
}

/// `name_####.png` with the frame number in place of the `#`s, or `_00000` before the
/// extension when there are none.
fn numbered(out: &Path, frame: i64) -> PathBuf {
    if let Some(at) = number_at(out) {
        let name = out.file_name().unwrap_or_default().to_string_lossy();
        let (before, after) = (&name[..at.start], &name[at.end..]);
        let width = at.len();
        return out.with_file_name(format!("{before}{frame:0width$}{after}"));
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

/// Every footage the composition uses that cannot be read, with the reason.
fn unreadable(project: &Project, comp: Id, media: &FootageMedia) -> Vec<Unread> {
    used_footage(project, comp)
        .into_iter()
        .filter_map(|id| {
            media.info(id);
            media.error(id).map(|why| {
                let name = project.items.get(&id).map_or("?", |i| i.name.as_str());
                Unread {
                    name: name.to_owned(),
                    why,
                }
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

/// The project with footage read from its own files, as a render is made of them and not of the
/// proxies that one works with. A proxy stays where the file is not there; the items of `comp`
/// with one are named.
fn from_files(project: &Project, comp: Id) -> (Project, Vec<String>) {
    let mut p = project.clone();
    let used = used_footage(project, comp);
    let mut proxies = Vec::new();
    for (id, item) in &project.items {
        let ItemKind::Footage(f) = &item.kind else {
            continue;
        };
        if !f.use_proxy {
            continue;
        }
        if !Path::new(&f.path).exists() {
            if used.contains(id) {
                proxies.push(item.name.to_string());
            }
        } else if let Some(ItemKind::Footage(f)) = p.items.get_mut(id).map(|i| &mut i.kind) {
            f.use_proxy = false;
        }
    }
    (p, proxies)
}

const RATE: u32 = 48_000;

/// The expressions that did not work in the frames this thread has drawn.
fn broken(project: &Project) -> Vec<Warning> {
    let all = mish_expr::with(project, mish_render::plan::host(), |project, e| {
        let all = e.problems().into_iter();
        all.map(|p| Warning::Expression(Broken::of(p, project)))
            .collect()
    });
    all.unwrap_or_default()
}

/// Whole numbers for a movie. Without an alpha channel the picture is composed over black.
fn sixteen(px: &[f32], alpha: bool) -> Vec<u16> {
    let pixel = |p: &[f32]| {
        let a = p[3].clamp(0.0, 1.0);
        let k = if alpha { 1.0 } else { a };
        [p[0] * k, p[1] * k, p[2] * k, if alpha { a } else { 1.0 }]
    };
    let all = px.chunks_exact(4).flat_map(pixel);
    all.map(|v| (v.clamp(0.0, 1.0) * 65535.0).round() as u16)
        .collect()
}

/// All that decides what the file will be, in a few letters. The same program gives the same.
fn print(project: &Project, comp: Id, o: &Output, how: &How) -> String {
    let mut h = DefaultHasher::new();
    env!("CARGO_PKG_VERSION").hash(&mut h);
    match serde_json::to_vec(project) {
        Ok(all) => all.hash(&mut h),
        // What cannot be written down is never the same.
        Err(_) => std::time::SystemTime::now().hash(&mut h),
    }
    // What no graphics card encodes stays as it is if one breaks down.
    let hardware = how.hardware && matches!(o.kind, Kind::Movie(c) if c.on_card());
    (comp.0, how.from, how.to, hardware, how.allow_missing).hash(&mut h);
    format!("{:?} {:?} {:?}", o.kind, o.audio, o.transparent).hash(&mut h);
    // A file by the same name may have something else in it now.
    for id in used_footage(project, comp) {
        let item = project.items.get(&id).map(|i| &i.kind);
        let Some(ItemKind::Footage(f)) = item else {
            continue;
        };
        for path in std::iter::once(&f.path).chain(&f.proxy) {
            let about = std::fs::metadata(path).ok().map(|m| {
                let at = m.modified().ok();
                let at = at.and_then(|t| t.duration_since(UNIX_EPOCH).ok());
                (m.len(), at)
            });
            about.hash(&mut h);
        }
    }
    format!("{:016x}", h.finish())
}

/// A file of the render and what is done for it.
struct Lane<'a> {
    o: &'a Output,
    settings: RenderSettings,
    way: Way,
}

enum Way {
    Stills {
        work: Box<Work>,
        still: Still,
        kept: Kept,
        /// What an EXR has besides: each layer by itself.
        parts: Vec<(String, Project)>,
        done: BTreeSet<i64>,
        failed: Mutex<Option<(i64, ExportError)>>,
    },
    Film {
        /// A thread has it while there are frames.
        film: Option<Box<Film>>,
        /// From the first on frames are wanted, without the others.
        wanted: (i64, BTreeSet<i64>),
        takes: Option<Planar>,
        alpha: bool,
        audio: Option<AudioCodec>,
    },
    Sound,
}

impl Lane<'_> {
    fn wants(&self, f: i64) -> bool {
        match &self.way {
            Way::Stills { done, .. } => !done.contains(&f),
            Way::Film { wanted, .. } => f >= wanted.0 && !wanted.1.contains(&f),
            Way::Sound => false,
        }
    }
}

/// Where the frames of a lane go.
enum To {
    Stills(SyncSender<Shot>),
    Film(SyncSender<Step>),
    Nowhere,
}

/// How the frames ended.
#[derive(Clone, Copy, PartialEq, Eq)]
enum End {
    Whole,
    /// This frame was not drawn any more.
    Stopped(i64),
    Left,
}

/// Render and write `comp` of `project` to all of `files`. `progress` hears about every frame
/// (frames done, frames in all) and may take its time to answer: nothing is drawn meanwhile.
///
/// When it stops the render, frames written so far stay, and so does the beginning of a movie or
/// of sound if no other file has the name. A file that was there is replaced only by a whole one.
///
/// What is cut off in another way, or left, goes on where it was when the same is asked for
/// again, and the file is the same then. Until it is whole there is a folder beside it.
///
/// An encoder of the graphics card may break down in the middle, when its driver does or others
/// take all there is of it. Then the render goes on by itself where it was, and without the card if
/// that does not help: all of the film then, for what another encoder makes cannot follow the
/// pieces that are there. `progress` hears of the frames before once more.
pub fn export_all(
    engine: &mut Engine,
    project: &Project,
    comp: Id,
    files: &[Output],
    how: &How,
    progress: &mut dyn FnMut(i64, i64) -> Go,
) -> Result<Vec<Report>, ExportError> {
    let mut how = *how;
    let mut before = None;
    loop {
        let mut began = None;
        let mut hear = |done, all| {
            began.get_or_insert(done);
            progress(done, all)
        };
        match once(engine, project, comp, files, &how, &mut hear) {
            Err(ExportError::Card(_)) if how.hardware => {}
            done => return done,
        }
        // The card gets one more chance only if this one began farther on than any before, or a
        // driver that fails here and there would have it begin for ever.
        how.hardware = began > before;
        before = began;
    }
}

/// [`export_all`] until something goes wrong.
fn once(
    engine: &mut Engine,
    project: &Project,
    comp: Id,
    files: &[Output],
    how: &How,
    progress: &mut dyn FnMut(i64, i64) -> Go,
) -> Result<Vec<Report>, ExportError> {
    let c = project.comp(comp).ok_or(ExportError::NoComp)?;
    for o in files {
        if let Some(why) = o.kind.unfit(c) {
            return Err(why.into());
        }
    }
    let mut warnings = Vec::new();
    let (project, proxies) = from_files(project, comp);
    let project = &project;
    let c = project.comp(comp).ok_or(ExportError::NoComp)?;
    let fr = c.settings.frame_rate;
    let media = FootageMedia::new(MediaClient::new()?);
    media.sync(project);
    let mixer = Mixer::new(RATE)?.with_host(mish_render::plan::host());
    let audio_src = FootageAudio::new(MediaClient::new()?, RATE);
    audio_src.sync(project);
    // A render with holes where footage should be is not a result: stop, unless asked.
    let missing = unreadable(project, comp, &media);
    if !missing.is_empty() {
        if !how.allow_missing {
            return Err(ExportError::Missing {
                files: missing,
                frame: None,
            });
        }
        warnings.push(Warning::Without(missing));
    }
    if !proxies.is_empty() {
        warnings.push(Warning::Proxies(proxies));
    }
    let samples_of = |frame: i64| mixer.sample_at(fr.frame_to_time(frame));
    let mix_range = |a: i64, b: i64| {
        let mut buf = vec![0.0f32; 2 * (b - a).max(0) as usize];
        mixer.render(project, comp, a, &mut buf, &audio_src);
        buf
    };
    let heard = || has_audio(project, comp, &media);
    let mut lanes = Vec::new();
    for o in files {
        lanes.push(Lane {
            o,
            settings: RenderSettings {
                transparent: o.kind.alpha()
                    && o.transparent.unwrap_or(o.kind.usually_transparent()),
                ..RenderSettings::default()
            },
            way: open(project, comp, c, o, how, &heard)?,
        });
    }

    let drawn = frames(engine, project, comp, c, &media, &mut lanes, how, progress)?;
    if drawn == End::Left {
        return Err(ExportError::Stopped);
    }
    let all = how.to - how.from;
    let until = match drawn {
        End::Stopped(at) => at,
        _ => how.to,
    };
    let stopped = until < how.to;
    let pictures = lanes.iter().any(|l| !matches!(l.way, Way::Sound));
    let sound = |a: i64, b: i64| mix_range(samples_of(a), samples_of(b));
    let mut wrote = Vec::new();
    let mut cut = stopped;
    for lane in lanes {
        let out = &lane.o.out;
        wrote.push(match lane.way {
            Way::Stills { work, .. } => {
                work.remove();
                Wrote::Frames(all)
            }
            Way::Film { film, audio, .. } => {
                // A film whose thread failed has ended all of it.
                let film = film.ok_or(ExportError::Stopped)?;
                if stopped && (until == how.from || out.exists()) {
                    film.remove();
                    continue;
                }
                let video = film.by().to_owned();
                let audio = audio.map(|codec| AudioEncode { codec, rate: RATE });
                let mut go = || stopped || progress(all, all) != Go::Leave;
                let (frames, audio) = film.finish(out, audio, &sound, &mut go)?;
                Wrote::Movie {
                    frames,
                    video,
                    audio,
                }
            }
            Way::Sound => {
                let (a, b) = (samples_of(how.from), samples_of(until));
                let mut hear = |s: i64| {
                    let done = fr.time_to_frame(mixer.time_of(s)) - how.from;
                    // Beside pictures it is only what is left to do.
                    pictures || progress(done.clamp(0, all), all) == Go::On
                };
                cut |= !wav(out, a, b, stopped, &mix_range, &mut hear)?;
                Wrote::Sound {
                    seconds: (b - a) as f64 / f64::from(RATE),
                }
            }
        });
    }
    if cut {
        return Err(ExportError::Stopped);
    }
    progress(all, all);
    // What went wrong on the way does not stop it: the keyframes count there.
    warnings.extend(broken(project));
    let report = |wrote| Report {
        wrote,
        warnings: warnings.clone(),
    };
    Ok(wrote.into_iter().map(report).collect())
}

/// Get ready to write a file, with what an earlier render of the same has left.
fn open(
    project: &Project,
    comp: Id,
    c: &Comp,
    o: &Output,
    how: &How,
    heard: &dyn Fn() -> bool,
) -> Result<Way, ExportError> {
    let work = || Work::open(&o.out, &print(project, comp, o, how));
    let codec = match o.kind {
        Kind::Wav => return Ok(Way::Sound),
        Kind::Movie(codec) => codec,
        Kind::Png8 | Kind::Png16 | Kind::Exr | Kind::ExrLayers => {
            if let Some(dir) = o.out.parent() {
                std::fs::create_dir_all(dir)?;
            }
            let whole = |most| Kept::Whole { most, alpha: true };
            let (still, kept) = match o.kind {
                Kind::Png8 => (Still::Png8, whole(255)),
                Kind::Png16 => (Still::Png16, whole(65535)),
                _ => (Still::Exr, Kept::Light),
            };
            let parts = match o.kind {
                Kind::ExrLayers => layers::named(c)
                    .into_iter()
                    .map(|l| (l.name, layers::alone(project, comp, l.id)))
                    .collect(),
                _ => Vec::new(),
            };
            let work = Box::new(work()?);
            let mut done = work.done();
            done.retain(|f| numbered(&o.out, *f).is_file());
            return Ok(Way::Stills {
                work,
                still,
                kept,
                parts,
                done,
                failed: Mutex::new(None),
            });
        }
    };
    let ext = o.out.extension().unwrap_or_default();
    let ext = ext.to_string_lossy().to_ascii_lowercase();
    let usual = || o.kind.usual_audio(&ext).filter(|_| heard());
    let fr = c.settings.frame_rate;
    let video = VideoEncode {
        codec,
        width: c.settings.width,
        height: c.settings.height,
        rate: [fr.num(), fr.den()],
        pixel_aspect: c.settings.pixel_aspect,
        bit_rate: None,
        hardware: how.hardware,
    };
    let film = Film::open(&o.out, work()?, video, [how.from, how.to])?;
    Ok(Way::Film {
        wanted: film.wanted(),
        takes: film.takes(),
        alpha: codec.alpha(),
        audio: o.audio.unwrap_or_else(usual),
        film: Some(Box::new(film)),
    })
}

/// Draw what the files want, and have it written while the next is drawn.
#[allow(clippy::too_many_arguments)]
fn frames(
    engine: &mut Engine,
    project: &Project,
    comp: Id,
    c: &Comp,
    media: &FootageMedia,
    lanes: &mut [Lane<'_>],
    how: &How,
    progress: &mut dyn FnMut(i64, i64) -> Go,
) -> Result<End, ExportError> {
    let wanted = |f: &i64| lanes.iter().any(|l| l.wants(*f));
    let all: Vec<i64> = (how.from..how.to).filter(wanted).collect();
    let Some(ahead_as) = lanes.iter().find(|l| !matches!(l.way, Way::Sound)) else {
        return Ok(End::Whole);
    };
    let ahead_as = ahead_as.settings.clone();
    // Footage that opened can still fail at a later frame: that is a hole as well.
    let whole = |engine: &Engine, before, f| {
        if engine.stats.missing_media > before && !how.allow_missing {
            return Err(ExportError::Missing {
                files: unreadable(project, comp, media),
                frame: Some(f),
            });
        }
        Ok(())
    };
    let draw = |engine: &mut Engine, project: &Project, s: &RenderSettings, f: i64, light| {
        let before = engine.stats.missing_media;
        let frame = match light {
            true => engine.render_light_f32(project, comp, f, s, media)?,
            false => engine.render_output_f32(project, comp, f, s, media)?,
        };
        whole(engine, before, f)?;
        Ok::<_, ExportError>(frame)
    };
    // The same without waiting for it.
    let send = |engine: &mut Engine, s: &RenderSettings, f: i64, kept: Kept| {
        let before = engine.stats.missing_media;
        let frame = engine.send_output(project, comp, f, s, media, kept)?;
        whole(engine, before, f)?;
        Ok::<_, ExportError>(frame)
    };
    let many = lanes.len().max(1);
    let pixels = c.settings.width as usize * c.settings.height as usize;
    let mut shots: Vec<Option<Mutex<Receiver<Shot>>>> = Vec::new();
    let (mut to, mut films) = (Vec::new(), Vec::new());
    for (n, l) in lanes.iter_mut().enumerate() {
        let mut waiting = None;
        to.push(match &mut l.way {
            Way::Stills { .. } => {
                let (tx, rx) = mpsc::sync_channel(1);
                waiting = Some(Mutex::new(rx));
                To::Stills(tx)
            }
            Way::Film { film, .. } => {
                // The next frame is drawn while this one is encoded. More of them would only wait.
                let wait = flow::at_once(pixels * 8 * many, 2);
                let (tx, rx) = mpsc::sync_channel(wait);
                films.extend(film.take().map(|f| (n, f, rx)));
                To::Film(tx)
            }
            Way::Sound => To::Nowhere,
        });
        shots.push(waiting);
    }
    let (fed, films) = {
        let lanes = &*lanes;
        std::thread::scope(|s| {
            let films: Vec<_> = (films.into_iter())
                .map(|(n, film, steps)| (n, s.spawn(move || film.write(steps))))
                .collect();
            for (l, shots) in lanes.iter().zip(&shots) {
                let (
                    Way::Stills {
                        work,
                        still,
                        parts,
                        failed,
                        ..
                    },
                    Some(shots),
                ) = (&l.way, shots)
                else {
                    continue;
                };
                // A picture that waits, and what is made of it.
                let bytes = pixels * 16 * (1 + parts.len()) * many;
                let writers = flow::writers().div_ceil(many);
                for _ in 0..flow::at_once(bytes, writers) {
                    s.spawn(move || flow::stills(*still, work, shots, failed));
                }
            }
            let feed = || -> Result<End, ExportError> {
                // The writers end when this is dropped, however it ends.
                let to = to;
                // What a lane takes changes if a picture is too large for the other way.
                let mut planes: Vec<Option<Planar>> = (lanes.iter())
                    .map(|l| match &l.way {
                        Way::Film { takes, .. } => takes.filter(|_| engine.makes_planes()),
                        _ => None,
                    })
                    .collect();
                let (ahead, soon) = mpsc::channel();
                s.spawn(move || flow::footage(project, comp, &ahead_as, media, soon));
                for (i, &f) in all.iter().enumerate() {
                    if let Some(later) = all.get(i + flow::AHEAD as usize) {
                        let _ = ahead.send(*later);
                    }
                    match progress(f - how.from, how.to - how.from) {
                        Go::On => {}
                        Go::Stop => return Ok(End::Stopped(f)),
                        Go::Leave => return Ok(End::Left),
                    }
                    for ((l, to), planes) in lanes.iter().zip(&to).zip(&mut planes) {
                        if !l.wants(f) {
                            continue;
                        }
                        let (w, h) = (c.settings.width, c.settings.height);
                        let gone = match (&l.way, to) {
                            (
                                Way::Stills {
                                    kept,
                                    parts,
                                    failed,
                                    ..
                                },
                                To::Stills(to),
                            ) => {
                                if failed.lock().is_ok_and(|e| e.is_some()) {
                                    return Ok(End::Whole);
                                }
                                let light = matches!(kept, Kept::Light);
                                let values = match send(engine, &l.settings, f, *kept)? {
                                    Some(l) => Values::Leaving(l),
                                    None => Values::Here(
                                        draw(engine, project, &l.settings, f, light)?.2,
                                    ),
                                };
                                let over_nothing = RenderSettings {
                                    transparent: true,
                                    ..l.settings.clone()
                                };
                                let mut beside = Vec::new();
                                for (name, alone) in parts {
                                    let px = draw(engine, alone, &over_nothing, f, light)?.2;
                                    beside.push((name.clone(), px));
                                }
                                let shot = Shot {
                                    frame: f,
                                    width: w,
                                    height: h,
                                    values,
                                    beside,
                                    out: numbered(&l.o.out, f),
                                };
                                to.send(shot).is_err()
                            }
                            (Way::Film { alpha, .. }, To::Film(to)) => {
                                let sent = match planes {
                                    Some(p) => send(engine, &l.settings, f, Kept::Planes(*p))?,
                                    None => None,
                                };
                                let pixels = match sent {
                                    Some(l) => Pixels::Planes(l),
                                    None => {
                                        // One that is too large for it is so every time.
                                        *planes = None;
                                        let kept = Kept::Whole {
                                            most: 65535,
                                            alpha: *alpha,
                                        };
                                        match send(engine, &l.settings, f, kept)? {
                                            Some(l) => Pixels::Leaving(l),
                                            None => {
                                                let px =
                                                    draw(engine, project, &l.settings, f, false)?.2;
                                                Pixels::Here(sixteen(&px, *alpha))
                                            }
                                        }
                                    }
                                };
                                let step = Step {
                                    width: w,
                                    height: h,
                                    pixels,
                                };
                                to.send(step).is_err()
                            }
                            _ => false,
                        };
                        // The writer has ended, and says why.
                        if gone {
                            return Ok(End::Whole);
                        }
                    }
                }
                Ok(End::Whole)
            };
            let fed = feed();
            let films: Vec<_> = (films.into_iter())
                .map(|(n, t)| {
                    let film = t.join().unwrap_or_else(|p| std::panic::resume_unwind(p));
                    (n, film)
                })
                .collect();
            (fed, films)
        })
    };
    for (n, done) in films {
        // Why a writer ended comes before what followed from it, but for what was wrong with a
        // frame that never got to it.
        match done {
            Ok(f) => {
                if let Way::Film { film, .. } = &mut lanes[n].way {
                    *film = Some(Box::new(f));
                }
            }
            Err(e) => {
                fed?;
                return Err(e);
            }
        }
    }
    for l in lanes.iter_mut() {
        if let Way::Stills { failed, .. } = &mut l.way {
            let failed = failed.get_mut().unwrap_or_else(PoisonError::into_inner);
            if let Some((_, e)) = failed.take() {
                return Err(e);
            }
        }
    }
    fed
}

/// The samples `[a, b)` as a file. `hear` is told how far it is and says whether to go on; false
/// if it did not.
fn wav(
    out: &Path,
    a: i64,
    b: i64,
    short: bool,
    mix: &dyn Fn(i64, i64) -> Vec<f32>,
    hear: &mut dyn FnMut(i64) -> bool,
) -> Result<bool, ExportError> {
    let part = Part::new(out);
    let made = WavWriter::create(part.path(), RATE, WavFormat::Pcm24);
    let mut w = made.map_err(|e| ExportError::File {
        path: out.to_path_buf(),
        error: e.into(),
    })?;
    let mut s = a;
    let mut on = true;
    while s < b {
        on = hear(s);
        if !on {
            break;
        }
        let n = (b - s).min(i64::from(RATE));
        w.write(&mix(s, s + n))?;
        s += n;
    }
    w.finish()?;
    if on && !short {
        part.finish()?;
    } else if s > a {
        part.finish_short()?;
    }
    Ok(on)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::command::Command;
    use mish_core::project::{CompSettings, Footage};
    use mish_core::{FrameRate, Layer, Time};

    #[test]
    fn a_render_takes_the_file_and_the_proxy_only_in_its_place() {
        let here = env!("CARGO_MANIFEST_DIR").to_owned() + "/Cargo.toml";
        let mut p = Project::new();
        let comp = Id(9);
        let second = Time::from_seconds(1);
        let mut all = vec![Command::AddComp {
            id: comp,
            name: "Main".into(),
            parent: None,
            settings: CompSettings {
                width: 64,
                height: 64,
                pixel_aspect: [1, 1],
                frame_rate: FrameRate::FPS_25,
                duration: second,
                start_time: Time::ZERO,
                background: [0.0; 3],
                motion_blur: Default::default(),
            },
        }];
        for (id, path) in [
            (1, here.as_str()),
            (2, "/nowhere/a.mov"),
            (3, "/nowhere/b.mov"),
        ] {
            let mut footage = Footage::file(path);
            footage.proxy = Some("/nowhere/small.mov".into());
            footage.use_proxy = true;
            all.push(Command::AddFootage {
                id: Id(id),
                name: format!("{id}"),
                parent: None,
                footage,
            });
        }
        // The third is in no layer.
        for (index, id) in [1, 2].into_iter().enumerate() {
            let kind = LayerKind::Footage { item: Id(id) };
            all.push(Command::AddLayer {
                comp,
                id: Id(id + 20),
                index,
                layer: Box::new(Layer::new("a", kind, Time::ZERO, second)),
            });
        }
        for c in all {
            c.apply(&mut p).expect("applied");
        }
        let (made, proxies) = from_files(&p, comp);
        let on = |id| match &made.items[&Id(id)].kind {
            ItemKind::Footage(f) => f.use_proxy,
            _ => false,
        };
        assert_eq!([1, 2, 3].map(on), [false, true, true]);
        assert_eq!(proxies, ["2"]);
    }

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
        // Folders keep their names, and of two rows in a name the last one is the number.
        for (out, want) in [
            ("a#b/f_###.png", "a#b/f_007.png"),
            ("shots #1/frame.png", "shots #1/frame_00007.png"),
            ("shot #2 ####.png", "shot #2 0007.png"),
        ] {
            assert_eq!(numbered(Path::new(out), 7), PathBuf::from(want));
        }
    }
}
