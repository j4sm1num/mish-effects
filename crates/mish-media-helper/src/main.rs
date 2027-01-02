// SPDX-License-Identifier: GPL-3.0-only
//! `mish-media-helper`: decodes and encodes media for MISH Effects in its own process.
//!
//! The main process starts it and speaks the protocol of `mish_media::proto` over stdin
//! and stdout. FFmpeg runs only here, so a file that crashes a decoder takes down this
//! process, not the project (docs/ARCHITECTURE.md). The helper exits when its stdin
//! closes.
//!
//! One that reads is locked up and opens nothing by name: the main process hands it the
//! files (ADR 020). Movies are written by a helper of their own, started with `--write`, which
//! gets nothing but pictures and sound of ours.
// Unsafe is permitted in the media helper (docs/ARCHITECTURE.md): FFmpeg fields that
// ffmpeg-next does not wrap. Every block is marked and explained.
#![deny(unsafe_code)]

mod audio;
mod canon;
mod encode;
mod hw;
mod objects;
mod openexr;
mod scale;
mod sounds;
mod source;
mod video;

use ffmpeg_next as ff;
use mish_core::project::MAX_SOUNDS;
use mish_media::objects::Wanted;
use mish_media::proto::{ErrorKind, MediaInfo, PROTOCOL, Request, Response, WRITES, write_msg};
use mish_media::sandbox::{self, Hold};
use mish_media::shm::SharedMem;
use mish_media::wire::Receiver;
use source::Source;
use std::collections::HashMap;
use std::fs::File;
use std::io::{self, BufWriter};
use std::path::Path;
use std::process::ExitCode;
use video::Fail;

/// Largest audio request, in stereo samples (about 10 s at 192 kHz).
const MAX_AUDIO: u32 = 2 << 20;

struct OpenFile {
    movie: Option<video::Movie>,
    sequence: Option<video::Sequence>,
    audio: Option<sounds::Sounds>,
}

impl OpenFile {
    /// The file that a frame is in. That of a sequence comes with the request.
    fn source(&self, frame: u64, file: Option<File>) -> Result<Source, Fail> {
        match (&self.movie, &self.sequence) {
            (Some(m), _) if frame == 0 => Ok(m.source().clone()),
            (None, Some(s)) => s.source(frame, file),
            _ => Err(Fail::new("the file has no such picture")),
        }
    }
}

struct State {
    /// It writes movies and reads no files, or the other way round.
    writes: bool,
    hold: Hold,
    shm: Option<SharedMem>,
    files: HashMap<u32, OpenFile>,
    objects: objects::Objects,
    encoders: HashMap<u32, encode::Movie>,
    next: u32,
}

fn error(kind: ErrorKind, message: impl Into<String>) -> Response {
    Response::Error {
        kind,
        message: message.into(),
    }
}

/// The region a request came with.
fn shared(name: &str, len: u64, file: Option<File>) -> io::Result<SharedMem> {
    let missing = || io::Error::other(format!("{name} came without its memory"));
    SharedMem::from_file(file.ok_or_else(missing)?, len)
}

fn fail(kind: ErrorKind, f: Fail) -> Response {
    let kind = match f {
        Fail {
            not_found: true, ..
        } => ErrorKind::NotFound,
        Fail { encoder: true, .. } => ErrorKind::Encoder,
        _ => kind,
    };
    error(kind, f.message)
}

impl State {
    fn handle(&mut self, req: Request, file: Option<File>) -> Response {
        match req {
            Request::Open { .. } if self.writes => {
                error(ErrorKind::BadRequest, "this helper only writes")
            }
            Request::EncodeStart { .. } | Request::JoinStart { .. } if !self.writes => {
                error(ErrorKind::BadRequest, "this helper only reads")
            }
            Request::Hello { .. } => Response::Hello {
                protocol: PROTOCOL,
                pid: std::process::id(),
                ffmpeg: versions(),
                hold: self.hold.clone(),
            },
            Request::Attach { name, len } => match shared(&name, len, file) {
                Ok(m) => {
                    self.shm = Some(m);
                    Response::Done
                }
                Err(e) => error(ErrorKind::BadRequest, format!("shared memory: {e}")),
            },
            Request::Open {
                path,
                sequence,
                hardware,
                layer,
            } => match self.open(Path::new(&path), file, sequence, hardware, layer) {
                Ok((file, info)) => Response::Opened {
                    file,
                    info: Box::new(info),
                },
                Err(f) => fail(ErrorKind::Unsupported, f),
            },
            Request::Close { file } => {
                self.files.remove(&file);
                self.objects.close(file);
                Response::Done
            }
            Request::Video { file: id, frame } => self.video(id, frame, file),
            Request::Objects {
                file: id,
                frame,
                wanted,
            } => self.objects(id, frame, &wanted, file),
            Request::ObjectAt {
                file: id,
                frame,
                set,
                at,
            } => {
                let Some(f) = self.files.get(&id) else {
                    return error(ErrorKind::BadRequest, "unknown file");
                };
                let found = f.source(frame, file);
                match found.and_then(|s| self.objects.at(&s, (id, frame), &set, at)) {
                    Ok(found) => Response::Object { found },
                    Err(e) => fail(ErrorKind::Unsupported, e),
                }
            }
            Request::Audio {
                file,
                tracks,
                start,
                count,
                rate,
            } => self.audio(file, tracks.as_deref(), start, count, rate),
            Request::Formats => Response::Formats {
                video: encode::formats::writes(),
            },
            Request::EncodeStart { path, settings } => {
                // Test hook: behave like an encoder whose driver takes the process down.
                #[cfg(debug_assertions)]
                if settings.video.as_ref().is_some_and(|v| v.hardware)
                    && std::env::var_os("MISH_MEDIA_HELPER_CRASH_ON_HARDWARE").is_some()
                {
                    std::process::abort();
                }
                match encode::Movie::start(Path::new(&path), &settings) {
                    Ok(m) => {
                        let id = self.next_id();
                        let r = Response::EncodeStarted {
                            id,
                            video: m.video_name.clone(),
                            audio: m.audio_name.clone(),
                            takes: m.takes(),
                        };
                        self.encoders.insert(id, m);
                        r
                    }
                    Err(f) => fail(ErrorKind::Encode, f),
                }
            }
            Request::JoinStart {
                path,
                first,
                rate,
                audio,
            } => {
                let (path, first) = (Path::new(&path), Path::new(&first));
                match encode::Movie::join(path, first, rate, audio.as_ref()) {
                    Ok(m) => {
                        let id = self.next_id();
                        let r = Response::EncodeStarted {
                            id,
                            video: m.video_name.clone(),
                            audio: m.audio_name.clone(),
                            takes: None,
                        };
                        self.encoders.insert(id, m);
                        r
                    }
                    Err(f) => fail(ErrorKind::Encode, f),
                }
            }
            Request::JoinPiece { id, path } => match self.encoders.get_mut(&id) {
                Some(m) => match m.piece(Path::new(&path)) {
                    Ok(()) => Response::Done,
                    Err(f) => fail(ErrorKind::Encode, f),
                },
                None => error(ErrorKind::BadRequest, "unknown encoder"),
            },
            Request::EncodeVideo {
                id,
                width,
                height,
                planar,
            } => {
                let (Some(m), Some(shm)) = (self.encoders.get_mut(&id), self.shm.as_ref()) else {
                    return error(ErrorKind::BadRequest, "unknown encoder or no shared memory");
                };
                // Of another size it is refused before its bytes are counted.
                if !m.is_of(width, height) {
                    return error(ErrorKind::BadRequest, "frame size differs from the movie");
                }
                let len = match m.takes().filter(|_| planar) {
                    Some(p) => p.len(width, height),
                    None => width as usize * height as usize * 8,
                };
                if len > shm.bytes().len() {
                    return error(ErrorKind::BadRequest, "frame is larger than shared memory");
                }
                let bytes = &shm.bytes()[..len];
                let done = if planar {
                    m.planes(bytes)
                } else {
                    m.video(width, height, bytes)
                };
                match done {
                    Ok(()) => Response::Done,
                    Err(f) => fail(ErrorKind::Encode, f),
                }
            }
            Request::EncodeAudio { id, count } => {
                let len = count as usize * 8;
                let (Some(m), Some(shm)) = (self.encoders.get_mut(&id), self.shm.as_ref()) else {
                    return error(ErrorKind::BadRequest, "unknown encoder or no shared memory");
                };
                if len > shm.bytes().len() {
                    return error(ErrorKind::BadRequest, "audio is larger than shared memory");
                }
                let samples: Vec<f32> = shm.bytes()[..len]
                    .chunks_exact(4)
                    .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
                    .collect();
                match m.audio(&samples) {
                    Ok(()) => Response::Done,
                    Err(f) => fail(ErrorKind::Encode, f),
                }
            }
            Request::EncodeFinish { id } => match self.encoders.remove(&id) {
                Some(m) => match m.finish() {
                    Ok(()) => Response::Done,
                    Err(f) => fail(ErrorKind::Encode, f),
                },
                None => error(ErrorKind::BadRequest, "unknown encoder"),
            },
        }
    }

    fn next_id(&mut self) -> u32 {
        self.next += 1;
        self.next
    }

    fn open(
        &mut self,
        path: &Path,
        file: Option<File>,
        sequence: Option<[u32; 2]>,
        hardware: bool,
        layer: Option<String>,
    ) -> Result<(u32, MediaInfo), Fail> {
        #[cfg(debug_assertions)]
        if let Some(bad) = std::env::var_os("MISH_MEDIA_HELPER_CRASH_ON")
            && path.to_string_lossy().contains(&*bad.to_string_lossy())
        {
            // Test hook: behave like a decoder that crashes on this file.
            std::process::abort();
        }
        #[cfg(debug_assertions)]
        if let Some(slow) = std::env::var_os("MISH_MEDIA_HELPER_HANG_ON")
            && path.to_string_lossy().contains(&*slow.to_string_lossy())
        {
            // Test hook: behave like a file on a disk too slow to answer in time.
            std::thread::sleep(std::time::Duration::from_secs(30));
        }
        #[cfg(debug_assertions)]
        if hardware && std::env::var_os("MISH_MEDIA_HELPER_CRASH_ON_HARDWARE").is_some() {
            // Test hook: behave like a hardware decoder whose driver takes the process down.
            std::process::abort();
        }
        let (file, info) = if let Some(range) = sequence {
            let seq = video::Sequence::open(path, range, file, layer)?;
            let v = seq.info.clone();
            let info = MediaInfo {
                container: "image sequence".into(),
                duration: v.frames as f64 * f64::from(v.rate[1]) / f64::from(v.rate[0]),
                video: Some(v),
                audio: None,
                sounds: Vec::new(),
                warnings: Vec::new(),
            };
            (
                OpenFile {
                    movie: None,
                    sequence: Some(seq),
                    audio: None,
                },
                info,
            )
        } else {
            let source = Source::new(path, file)?;
            let movie = video::Movie::open(&source, hardware, layer)?;
            let origin = movie.as_ref().map(|m| m.origin);
            let mut warnings = Vec::new();
            // A sound track that cannot be decoded does not take the pictures with it.
            let sound = match &movie {
                Some(m) if m.is_picture() => Ok(None),
                _ => sounds::Sounds::open(&source, origin),
            };
            let (audio, told) = match sound {
                Ok(a) => a.unzip(),
                Err(e) if movie.is_some() => {
                    warnings.push(format!("the sound cannot be decoded: {}", e.message));
                    (None, None)
                }
                Err(e) => return Err(e),
            };
            if movie.is_none() && audio.is_none() {
                return Err(Fail::new("the file has no pictures and no sound"));
            }
            let container = match &movie {
                Some(m) => m.container.clone(),
                None => source
                    .input()
                    .map(|i| i.format().name().to_owned())
                    .unwrap_or_default(),
            };
            let vdur = movie.as_ref().map_or(0.0, |m| {
                let v = &m.info;
                if v.still {
                    0.0
                } else {
                    let r = f64::from(v.rate[0]) / f64::from(v.rate[1].max(1));
                    match &v.times {
                        Some(t) if !t.is_empty() && r > 0.0 => t[t.len() - 1] + 1.0 / r,
                        _ if r > 0.0 => v.frames as f64 / r,
                        _ => 0.0,
                    }
                }
            });
            let adur = audio.as_ref().map_or(0.0, |a| a.info.duration);
            let info = MediaInfo {
                container,
                duration: vdur.max(adur),
                video: movie.as_ref().map(|m| m.info.clone()),
                audio: audio.as_ref().map(|a| a.info.clone()),
                sounds: told.unwrap_or_default(),
                warnings,
            };
            (
                OpenFile {
                    movie,
                    sequence: None,
                    audio,
                },
                info,
            )
        };
        let id = self.next_id();
        self.files.insert(id, file);
        Ok((id, info))
    }

    fn video(&mut self, id: u32, frame: u64, file: Option<File>) -> Response {
        let Some(f) = self.files.get_mut(&id) else {
            return error(ErrorKind::BadRequest, "unknown file");
        };
        let r = match (&mut f.movie, &mut f.sequence) {
            (Some(m), _) => m.frame(frame),
            (None, Some(s)) => s.frame(frame, file),
            (None, None) => return error(ErrorKind::BadRequest, "the file has no pictures"),
        };
        let c = match r {
            Ok(c) => c,
            Err(e) => return fail(ErrorKind::OutOfRange, e),
        };
        let Some(shm) = self.shm.as_mut() else {
            return error(ErrorKind::BadRequest, "no shared memory");
        };
        if c.len() > shm.bytes().len() {
            return Response::NeedSpace {
                len: c.len() as u64,
            };
        }
        c.write_to(shm.bytes_mut());
        Response::Frame {
            desc: c.desc.clone(),
        }
    }

    fn objects(&mut self, id: u32, frame: u64, wanted: &Wanted, file: Option<File>) -> Response {
        let Some(f) = self.files.get(&id) else {
            return error(ErrorKind::BadRequest, "unknown file");
        };
        let source = f.source(frame, file);
        let shown = match source.and_then(|s| self.objects.show(&s, (id, frame), wanted)) {
            Ok(s) => s,
            Err(e) => return fail(ErrorKind::Unsupported, e),
        };
        let Some(shm) = self.shm.as_mut() else {
            return error(ErrorKind::BadRequest, "no shared memory");
        };
        let len = shown.bytes.len();
        let Some(to) = shm.bytes_mut().get_mut(..len) else {
            return Response::NeedSpace { len: len as u64 };
        };
        to.copy_from_slice(&shown.bytes);
        Response::Frame { desc: shown.desc }
    }

    fn audio(
        &mut self,
        file: u32,
        tracks: Option<&[u32]>,
        start: i64,
        count: u32,
        rate: u32,
    ) -> Response {
        if tracks.is_some_and(|t| t.len() > MAX_SOUNDS) {
            return error(ErrorKind::BadRequest, "too many sound tracks");
        }
        if count > MAX_AUDIO || !(1_000..=768_000).contains(&rate) {
            return error(ErrorKind::BadRequest, "audio request out of range");
        }
        let Some(track) = self.files.get_mut(&file).and_then(|f| f.audio.as_mut()) else {
            return error(ErrorKind::BadRequest, "the file has no sound");
        };
        let len = count as usize * 8;
        let Some(shm) = self.shm.as_mut() else {
            return error(ErrorKind::BadRequest, "no shared memory");
        };
        if len > shm.bytes().len() {
            return Response::NeedSpace { len: len as u64 };
        }
        let mut buf = vec![0.0f32; count as usize * 2];
        if let Err(e) = track.read(tracks, start, rate, &mut buf) {
            return fail(ErrorKind::Unsupported, e);
        }
        for (d, s) in shm.bytes_mut()[..len].chunks_exact_mut(4).zip(&buf) {
            d.copy_from_slice(&s.to_le_bytes());
        }
        Response::Audio { count }
    }
}

fn versions() -> String {
    let v = |n: u32| format!("{}.{}.{}", n >> 16, (n >> 8) & 0xFF, n & 0xFF);
    format!(
        "libavformat {}, libavcodec {}, libavutil {}",
        v(ff::format::version()),
        v(ff::codec::version()),
        v(ff::util::version())
    )
}

/// Test hook: `--try <what> <path or address>` does what a taken over decoder might, and tells
/// what came of it.
#[cfg(debug_assertions)]
fn attempt(hold: &Hold) -> Option<ExitCode> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [flag, what, at] = args.as_slice() else {
        return None;
    };
    if flag != "--try" {
        return None;
    }
    println!("{hold}");
    // From a thread, as decoders work.
    let (what, at) = (what.clone(), at.clone());
    let done = std::thread::spawn(move || sandbox::attempt(&what, &at)).join();
    Some(match done {
        Ok(Ok(())) => {
            println!("done");
            ExitCode::SUCCESS
        }
        Ok(Err(e)) => {
            println!("{:?}: {e}", e.kind());
            ExitCode::FAILURE
        }
        Err(_) => ExitCode::from(101),
    })
}

fn main() -> ExitCode {
    if ff::init().is_err() {
        eprintln!("mish-media-helper: FFmpeg failed to initialise");
        return ExitCode::FAILURE;
    }
    ff::log::set_level(ff::log::Level::Error);
    let writes = std::env::args().any(|a| a == WRITES);
    let hold = if writes {
        Hold::Free("it only writes".into())
    } else {
        sandbox::enter()
    };
    // Test hook: a helper that takes this Mac for a virtual one.
    #[cfg(debug_assertions)]
    let guest = std::env::var_os("MISH_MEDIA_HELPER_VIRTUAL_MAC").is_some();
    #[cfg(not(debug_assertions))]
    let guest = false;
    if hold == Hold::Full && (guest || sandbox::is_virtual_mac()) {
        hw::do_without();
    }
    #[cfg(debug_assertions)]
    if let Some(code) = attempt(&hold) {
        return code;
    }
    let mut input = match Receiver::from_stdin() {
        Ok(r) => r,
        Err(e) => {
            eprintln!("mish-media-helper: nothing to read from: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut output = BufWriter::new(io::stdout().lock());
    let mut state = State {
        writes,
        hold,
        shm: None,
        files: HashMap::new(),
        objects: objects::Objects::default(),
        encoders: HashMap::new(),
        next: 0,
    };
    loop {
        let (req, file) = match input.recv() {
            Ok(Some(r)) => r,
            Ok(None) => return ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("mish-media-helper: bad request: {e}");
                return ExitCode::FAILURE;
            }
        };
        let resp = state.handle(req, file);
        if write_msg(&mut output, &resp).is_err() {
            return ExitCode::FAILURE;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use source::decodes;

    fn state() -> State {
        State {
            writes: false,
            hold: Hold::Free("a test".into()),
            shm: None,
            files: HashMap::new(),
            objects: objects::Objects::default(),
            encoders: HashMap::new(),
            next: 0,
        }
    }

    /// A picture made by `ffmpeg`, or nothing where there is none.
    fn picture(name: &str, more: &[&str]) -> Option<std::path::PathBuf> {
        let out = std::env::current_exe().unwrap().with_file_name(name);
        let made = std::process::Command::new("ffmpeg")
            .args(["-y", "-v", "error", "-f", "lavfi", "-i"])
            .arg("testsrc2=s=320x240:r=1:d=1")
            .args(["-frames:v", "1"])
            .args(more)
            .arg(&out)
            .status();
        if made.is_ok_and(|s| s.success()) {
            return Some(out);
        }
        assert!(
            std::env::var("MISH_REQUIRE_FFMPEG").as_deref() != Ok("1"),
            "ffmpeg is missing"
        );
        None
    }

    /// 20 000 × 10 000 pixels of PNG take seconds each time.
    #[test]
    fn a_still_is_decoded_once() {
        ff::init().unwrap();
        for ext in ["png", "jpg", "tif", "bmp", "dpx", "exr"] {
            let more: &[&str] = if ext == "exr" {
                &["-pix_fmt", "gbrpf32le"]
            } else {
                &[]
            };
            let Some(path) = picture(&format!("once.{ext}"), more) else {
                return;
            };
            let mut s = state();
            decodes::take();
            let (id, info) = s
                .open(&path, File::open(&path).ok(), None, false, None)
                .expect(ext);
            assert!(info.video.expect(ext).still, "{ext}");
            assert_eq!(decodes::take(), 1, "{ext} was opened");
            let movie = s.files.get_mut(&id).and_then(|f| f.movie.as_mut());
            movie.expect(ext).frame(0).expect(ext);
            assert_eq!(decodes::take(), 0, "{ext} was shown");
        }
    }
}
