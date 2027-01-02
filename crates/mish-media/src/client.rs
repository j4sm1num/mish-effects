// SPDX-License-Identifier: GPL-3.0-only
//! The main process side of the media helper.
//!
//! [`MediaClient`] starts `mish-media-helper`, talks to it over its stdin/stdout and reads
//! payloads from shared memory. When the helper dies or stops answering, the client kills
//! it, starts a new one, opens the same files again and repeats the request once. A file
//! that takes the helper down twice in a row is marked broken and gets an error instead of
//! more restarts.

use crate::frame::FrameDesc;
use crate::launch;
use crate::objects::{Found, Wanted};
use crate::planar::Planar;
use crate::proto::{
    AudioEncode, EncodeSettings, ErrorKind, MediaInfo, PROTOCOL, Request, Response, VideoCodec,
    WRITES, read_msg,
};
use crate::sandbox::Hold;
use crate::shm::{self, SharedMem};
use crate::source::sequence_frame_path;
use crate::wire;
use std::fs::File;
use std::io::{self, BufReader};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::time::Duration;

/// Name of the helper executable, without the platform suffix.
pub const HELPER_NAME: &str = "mish-media-helper";
/// Environment variable that points at the helper explicitly.
pub const HELPER_ENV: &str = "MISH_MEDIA_HELPER";

/// First shared memory size; grows when a frame needs more.
const INITIAL_SHM: u64 = 16 << 20;

#[derive(Debug, thiserror::Error)]
pub enum MediaError {
    #[error(
        "media helper not found (looked for {0}); build it with `cargo build -p mish-media-helper`"
    )]
    HelperMissing(String),
    #[error("media helper could not start: {0}")]
    Spawn(io::Error),
    /// It ended before it said a word, so no file is to blame.
    #[error(
        "the media helper cannot run ({0}); was it built together with this program, and are the libraries of FFmpeg beside it or in the folder FFMPEG_DIR names?"
    )]
    NoStart(String),
    /// Programs that were built at different times, or of two installations.
    #[error(
        "the media helper is of another version (it speaks protocol {helper}, this program {PROTOCOL}); build or install both together"
    )]
    OtherVersion { helper: u32 },
    #[error("media helper stopped: {0}")]
    HelperDied(String),
    /// The helper did not answer in time. It is stopped, but the file and hardware
    /// decoding are not blamed: a slow disk is not a crash.
    #[error("the media helper took longer than {secs} s and was stopped")]
    TimedOut { secs: u64 },
    #[error("{path} keeps crashing the media helper and is skipped")]
    Broken { path: String },
    #[error("{message}")]
    Helper { kind: ErrorKind, message: String },
    #[error("helper sent bad data: {0}")]
    Protocol(String),
    #[error("unknown media handle")]
    BadHandle,
}

impl MediaError {
    /// The helper is gone or unusable (as opposed to an error about the file).
    fn is_crash(&self) -> bool {
        matches!(self, MediaError::HelperDied(_) | MediaError::Protocol(_))
    }

    /// Whether an encoder of the graphics card can be the reason: it says so, took the helper
    /// with it, or does not come to an end.
    pub fn may_be_a_driver(&self) -> bool {
        let told = matches!(self, MediaError::Helper { kind, .. } if *kind == ErrorKind::Encoder);
        told || self.is_crash() || matches!(self, MediaError::TimedOut { .. })
    }
}

/// How to start the helper.
#[derive(Clone, Debug)]
pub struct HelperCommand {
    pub program: PathBuf,
    pub args: Vec<String>,
    /// Extra environment for the helper.
    pub env: Vec<(String, String)>,
}

impl HelperCommand {
    pub fn new(program: impl Into<PathBuf>) -> HelperCommand {
        HelperCommand {
            program: program.into(),
            args: Vec::new(),
            // The encoder of AV1 says how it is set with every film, unless it is asked for
            // errors alone.
            env: vec![("SVT_LOG".into(), "1".into())],
        }
    }

    /// `MISH_MEDIA_HELPER`, else next to the running executable, else one folder up (test
    /// executables live in `target/<profile>/deps`).
    pub fn locate() -> Result<HelperCommand, MediaError> {
        if let Some(p) = std::env::var_os(HELPER_ENV) {
            return Ok(HelperCommand::new(p));
        }
        let file = format!("{HELPER_NAME}{}", std::env::consts::EXE_SUFFIX);
        let exe = std::env::current_exe().map_err(|e| MediaError::HelperMissing(e.to_string()))?;
        let mut tried = Vec::new();
        let mut dir = exe.parent();
        for _ in 0..2 {
            let Some(d) = dir else { break };
            let cand = d.join(&file);
            if cand.is_file() {
                return Ok(HelperCommand::new(cand));
            }
            tried.push(cand.display().to_string());
            dir = d.parent();
        }
        Err(MediaError::HelperMissing(tried.join(", ")))
    }
}

/// Options for one open file.
#[derive(Clone, Debug, PartialEq)]
pub struct OpenOptions {
    pub sequence: Option<[u32; 2]>,
    pub hardware: bool,
}

impl Default for OpenOptions {
    fn default() -> OpenOptions {
        OpenOptions {
            sequence: None,
            hardware: true,
        }
    }
}

/// A file opened through the client. Stays valid across helper restarts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Handle(u32);

struct FileSlot {
    path: PathBuf,
    opts: OpenOptions,
    /// The layer of the file that is its picture, if another than the usual one.
    layer: Option<String>,
    /// The helper's id for this file in the current helper process.
    remote: Option<u32>,
    /// Crashes in a row while serving this file.
    crashes: u32,
    open: bool,
}

impl FileSlot {
    /// What the helper needs to read frame `index`, opened here since it may open nothing
    /// itself (ADR 020). A movie goes with `Open` and stays with the helper, a sequence is a
    /// file for every frame.
    fn frame_file(&self, index: u64) -> Result<Option<File>, MediaError> {
        let path = match self.opts.sequence {
            Some([first, _]) => u32::try_from(index)
                .ok()
                .and_then(|i| first.checked_add(i))
                .and_then(|n| sequence_frame_path(&self.path, n)),
            None => Some(self.path.clone()),
        };
        // It says what is missing. Neither may a pipe be opened: it would wait for a writer.
        let Some(path) = path.filter(|p| p.is_file()) else {
            return Ok(None);
        };
        File::open(&path).map(Some).map_err(|e| MediaError::Helper {
            kind: ErrorKind::NotFound,
            message: format!("{}: {e}", path.display()),
        })
    }

    fn broken(&self) -> MediaError {
        MediaError::Broken {
            path: self.path.display().to_string(),
        }
    }
}

struct Proc {
    process: launch::Process,
    stdin: wire::Sender,
    rx: Receiver<io::Result<Option<Response>>>,
    pid: u32,
    ffmpeg: String,
    hold: Option<Hold>,
}

impl Drop for Proc {
    fn drop(&mut self) {
        // Closing stdin asks the helper to exit; kill it in case it hangs.
        self.process.kill();
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Timeouts {
    pub start: Duration,
    pub open: Duration,
    pub decode: Duration,
}

impl Default for Timeouts {
    fn default() -> Timeouts {
        Timeouts {
            start: Duration::from_secs(10),
            open: Duration::from_secs(120),
            decode: Duration::from_secs(30),
        }
    }
}

pub struct MediaClient {
    cmd: HelperCommand,
    proc: Option<Proc>,
    shm: Option<SharedMem>,
    files: Vec<FileSlot>,
    restarts: u32,
    /// Hardware decoding crashed the helper once; software only from then on.
    hardware_off: bool,
    pub timeouts: Timeouts,
}

impl std::fmt::Debug for MediaClient {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MediaClient")
            .field("helper", &self.cmd.program)
            .field("pid", &self.pid())
            .field("restarts", &self.restarts)
            .finish()
    }
}

impl MediaClient {
    /// A client for the helper found by [`HelperCommand::locate`]. The helper starts on
    /// the first request.
    pub fn new() -> Result<MediaClient, MediaError> {
        Ok(MediaClient::with_command(HelperCommand::locate()?))
    }

    /// A client that writes movies, which only a helper started for it does.
    pub fn for_writing() -> Result<MediaClient, MediaError> {
        let mut cmd = HelperCommand::locate()?;
        cmd.args.push(WRITES.into());
        Ok(MediaClient::with_command(cmd))
    }

    pub fn with_command(cmd: HelperCommand) -> MediaClient {
        MediaClient {
            cmd,
            proc: None,
            shm: None,
            files: Vec::new(),
            restarts: 0,
            hardware_off: false,
            timeouts: Timeouts::default(),
        }
    }

    /// Process id of the running helper.
    pub fn pid(&self) -> Option<u32> {
        self.proc.as_ref().map(|p| p.pid)
    }

    /// FFmpeg versions reported by the helper.
    pub fn ffmpeg_version(&self) -> Option<&str> {
        self.proc.as_ref().map(|p| p.ffmpeg.as_str())
    }

    /// Whether the running helper is in a sandbox.
    pub fn hold(&self) -> Option<&Hold> {
        self.proc.as_ref().and_then(|p| p.hold.as_ref())
    }

    /// True once hardware decoding crashed the helper and was turned off.
    pub fn hardware_off(&self) -> bool {
        self.hardware_off
    }

    /// How many times the helper was restarted after dying.
    pub fn restarts(&self) -> u32 {
        self.restarts
    }

    /// Kill the helper the hard way (tests and "stop everything").
    pub fn kill_helper(&mut self) {
        if let Some(p) = self.proc.as_mut() {
            p.process.kill();
        }
    }

    fn start(&mut self) -> Result<(), MediaError> {
        if !self.cmd.program.is_file() {
            return Err(MediaError::HelperMissing(
                self.cmd.program.display().to_string(),
            ));
        }
        match self.start_in(true) {
            // It ends before it was given anything to read, so no file has done that. What else
            // is wrong shows without a container.
            Err(MediaError::NoStart(why)) if cfg!(windows) => {
                self.start_in(false)?;
                if let Some(p) = self.proc.as_mut()
                    && matches!(p.hold, Some(Hold::Free(_)))
                {
                    p.hold = Some(Hold::Free(format!("it does not start in one: {why}")));
                }
                Ok(())
            }
            other => other,
        }
    }

    /// Start a helper and get to know it; `contained` as in [`launch::start`].
    fn start_in(&mut self, contained: bool) -> Result<(), MediaError> {
        let started = launch::start(&self.cmd, contained).map_err(MediaError::Spawn)?;
        let launch::Started {
            process,
            to: stdin,
            from: stdout,
            free,
        } = started;
        let (tx, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("mish-media-reader".into())
            .spawn(move || {
                let mut r = BufReader::new(stdout);
                loop {
                    let msg = read_msg::<Response>(&mut r);
                    let end = !matches!(msg, Ok(Some(_)));
                    if tx.send(msg).is_err() || end {
                        break;
                    }
                }
            })
            .map_err(MediaError::Spawn)?;
        let pid = process.id();
        self.proc = Some(Proc {
            process,
            stdin,
            rx,
            pid,
            ffmpeg: String::new(),
            hold: None,
        });
        let t = self.timeouts.start;
        let hello = self.exchange(&Request::Hello { protocol: PROTOCOL }, None, t);
        match hello.map_err(|e| match e {
            MediaError::HelperDied(why) | MediaError::Protocol(why) => MediaError::NoStart(why),
            e => e,
        })? {
            Response::Hello {
                protocol: PROTOCOL,
                ffmpeg,
                hold,
                ..
            } => {
                if let Some(p) = self.proc.as_mut() {
                    p.ffmpeg = ffmpeg;
                    p.hold = Some(free.map_or(hold, Hold::Free));
                }
            }
            Response::Hello { protocol, .. } => {
                self.proc = None;
                return Err(MediaError::OtherVersion { helper: protocol });
            }
            other => return Err(self.unexpected(other)),
        }
        let len = self.shm.as_ref().map_or(INITIAL_SHM, |s| s.len());
        self.attach(len)?;
        for f in &mut self.files {
            f.remote = None;
        }
        Ok(())
    }

    /// Create a region of `len` bytes and hand it to the helper.
    fn attach(&mut self, len: u64) -> Result<(), MediaError> {
        let mem = SharedMem::create(len).map_err(|e| MediaError::Protocol(e.to_string()))?;
        let req = Request::Attach {
            name: mem.name().to_owned(),
            len,
        };
        let t = self.timeouts.start;
        match self.exchange(&req, Some(mem.file()), t)? {
            Response::Done => {
                self.shm = Some(mem);
                Ok(())
            }
            other => Err(self.unexpected(other)),
        }
    }

    fn unexpected(&mut self, r: Response) -> MediaError {
        match r {
            Response::Error { kind, message } => MediaError::Helper { kind, message },
            other => {
                self.proc = None;
                MediaError::Protocol(format!("unexpected answer {other:?}"))
            }
        }
    }

    /// One request, with the file that goes with it, and its answer. Any failure of the channel
    /// kills the helper.
    fn exchange(
        &mut self,
        req: &Request,
        file: Option<&File>,
        timeout: Duration,
    ) -> Result<Response, MediaError> {
        let Some(p) = self.proc.as_mut() else {
            return Err(MediaError::HelperDied("not running".into()));
        };
        let res = match p.stdin.send(req, file) {
            Err(e) => Err(MediaError::HelperDied(e.to_string())),
            Ok(()) => match p.rx.recv_timeout(timeout) {
                Ok(Ok(Some(r))) => Ok(r),
                Ok(Ok(None)) => Err(MediaError::HelperDied("exited".into())),
                Ok(Err(e)) if e.kind() == io::ErrorKind::InvalidData => {
                    Err(MediaError::Protocol(e.to_string()))
                }
                Ok(Err(e)) => Err(MediaError::HelperDied(e.to_string())),
                Err(RecvTimeoutError::Timeout) => Err(MediaError::TimedOut {
                    secs: timeout.as_secs(),
                }),
                Err(RecvTimeoutError::Disconnected) => Err(MediaError::HelperDied("exited".into())),
            },
        };
        if res.is_err() {
            self.proc = None;
        }
        res
    }

    fn ensure_running(&mut self) -> Result<(), MediaError> {
        if self.proc.is_none() {
            self.start()?;
        }
        Ok(())
    }

    /// The helper's id for a file, opening it in the current helper if needed.
    fn remote(&mut self, h: Handle) -> Result<(u32, MediaInfo), MediaError> {
        let slot = self.files.get(h.0 as usize).ok_or(MediaError::BadHandle)?;
        if !slot.open {
            return Err(MediaError::BadHandle);
        }
        let file = slot.frame_file(0)?;
        let req = Request::Open {
            path: slot.path.to_string_lossy().into_owned(),
            sequence: slot.opts.sequence,
            hardware: slot.opts.hardware,
            layer: slot.layer.clone(),
        };
        let t = self.open_timeout(&slot.path);
        match self.exchange(&req, file.as_ref(), t)? {
            Response::Opened { file, info } => {
                self.files[h.0 as usize].remote = Some(file);
                Ok((file, *info))
            }
            other => Err(self.unexpected(other)),
        }
    }

    /// Opening reads through the file once (or its index): big files on slow disks get
    /// more time, at 20 MB/s on top of the base timeout.
    fn open_timeout(&self, path: &Path) -> Duration {
        let bytes = std::fs::metadata(path).map_or(0, |m| m.len());
        self.timeouts.open + Duration::from_secs(bytes / (20 << 20))
    }

    /// Runs `f` against the live helper; restarts it and retries once if it dies.
    fn with_retry<T>(
        &mut self,
        h: Option<Handle>,
        mut f: impl FnMut(&mut MediaClient) -> Result<T, MediaError>,
    ) -> Result<T, MediaError> {
        if let Some(h) = h {
            let slot = self.files.get(h.0 as usize).ok_or(MediaError::BadHandle)?;
            if slot.crashes >= 2 {
                return Err(slot.broken());
            }
        }
        let mut last = None;
        let mut attempts = 2;
        let mut hw_crashes = 0;
        let mut attempt = 0;
        while attempt < attempts {
            if attempt > 0 {
                self.restarts += 1;
            }
            attempt += 1;
            let r = self.ensure_running().and_then(|()| f(self));
            match r {
                // Doing it again would take as long again: report it, blame nothing.
                Err(e @ MediaError::TimedOut { .. }) => {
                    self.proc = None;
                    return Err(e);
                }
                Err(e) if e.is_crash() => {
                    self.proc = None;
                    // Hardware decoders and their drivers are the usual suspects. One
                    // crash may be anything (a kill, a bad moment), so the retry keeps
                    // hardware on; a second one turns hardware off for every file, and
                    // the file is not blamed for it.
                    let hw = h.is_some_and(|h| self.files[h.0 as usize].opts.hardware);
                    if hw && !self.hardware_off {
                        hw_crashes += 1;
                        if hw_crashes >= 2 {
                            self.hardware_off = true;
                            for f in &mut self.files {
                                f.opts.hardware = false;
                            }
                            if let Some(h) = h {
                                self.files[h.0 as usize].crashes = 0;
                            }
                            // Software gets the usual two tries.
                            attempts += 2;
                        }
                    } else if let Some(h) = h {
                        self.files[h.0 as usize].crashes += 1;
                    }
                    last = Some(e);
                }
                other => {
                    if let (Some(h), Ok(_)) = (h, &other) {
                        self.files[h.0 as usize].crashes = 0;
                    }
                    return other;
                }
            }
        }
        if let Some(h) = h
            && self.files[h.0 as usize].crashes >= 2
        {
            return Err(self.files[h.0 as usize].broken());
        }
        Err(last.unwrap_or_else(|| MediaError::HelperDied("unknown".into())))
    }

    /// Open a file and read what it contains.
    pub fn open(
        &mut self,
        path: &Path,
        opts: OpenOptions,
    ) -> Result<(Handle, MediaInfo), MediaError> {
        self.open_layer(path, opts, None)
    }

    /// Opens a file with one of its layers as the picture, by the name that
    /// [`crate::proto::VideoInfo::layers`] has for it.
    pub fn open_layer(
        &mut self,
        path: &Path,
        opts: OpenOptions,
        layer: Option<&str>,
    ) -> Result<(Handle, MediaInfo), MediaError> {
        let h = Handle(self.files.len() as u32);
        let opts = OpenOptions {
            hardware: opts.hardware && !self.hardware_off,
            ..opts
        };
        self.files.push(FileSlot {
            path: path.to_owned(),
            opts,
            layer: layer.map(str::to_owned),
            remote: None,
            crashes: 0,
            open: true,
        });
        let r = self.with_retry(Some(h), |c| c.remote(h));
        match r {
            Ok((_, info)) => Ok((h, info)),
            Err(e) => {
                self.files[h.0 as usize].open = false;
                Err(e)
            }
        }
    }

    pub fn close(&mut self, h: Handle) {
        let Some(slot) = self.files.get_mut(h.0 as usize) else {
            return;
        };
        slot.open = false;
        if let Some(file) = slot.remote.take()
            && self.proc.is_some()
        {
            let t = self.timeouts.start;
            let _ = self.exchange(&Request::Close { file }, None, t);
        }
    }

    fn remote_id(&mut self, h: Handle) -> Result<u32, MediaError> {
        match self.files.get(h.0 as usize) {
            Some(FileSlot {
                remote: Some(id),
                open: true,
                ..
            }) => Ok(*id),
            Some(FileSlot { open: true, .. }) => self.remote(h).map(|(id, _)| id),
            _ => Err(MediaError::BadHandle),
        }
    }

    /// Sends a request whose answer has a payload; grows shared memory when asked to.
    fn payload_request(
        &mut self,
        req: &Request,
        file: Option<&File>,
    ) -> Result<Response, MediaError> {
        for _ in 0..3 {
            let t = self.timeouts.decode;
            match self.exchange(req, file, t)? {
                Response::NeedSpace { len } => {
                    let len = len
                        .checked_add(len / 4)
                        .filter(|l| *l <= shm::MAX_LEN)
                        .ok_or_else(|| MediaError::Protocol(format!("frame of {len} bytes")))?;
                    self.attach(len)?;
                }
                other => return Ok(other),
            }
        }
        Err(MediaError::Protocol("shared memory keeps growing".into()))
    }

    /// Decode frame `index` of a video file. Calls `read` with the description and the
    /// payload while the payload is valid.
    pub fn video<T>(
        &mut self,
        h: Handle,
        index: u64,
        read: impl FnMut(&FrameDesc, &[u8]) -> T,
    ) -> Result<T, MediaError> {
        let ask = |file| Request::Video { file, frame: index };
        self.picture(h, index, ask, read)
    }

    /// The objects in frame `index` of a file that has them, handed over as [`MediaClient::video`]
    /// does it.
    pub fn objects<T>(
        &mut self,
        h: Handle,
        index: u64,
        wanted: &Wanted,
        read: impl FnMut(&FrameDesc, &[u8]) -> T,
    ) -> Result<T, MediaError> {
        let ask = |file| Request::Objects {
            file,
            frame: index,
            wanted: wanted.clone(),
        };
        self.picture(h, index, ask, read)
    }

    /// What is at a place of frame `index`, in parts of its size.
    pub fn object_at(
        &mut self,
        h: Handle,
        index: u64,
        set: &str,
        at: [f64; 2],
    ) -> Result<Found, MediaError> {
        let ask = |file| Request::ObjectAt {
            file,
            frame: index,
            set: set.to_owned(),
            at,
        };
        self.with_retry(Some(h), |c| match c.of_frame(h, index, ask)? {
            Response::Object { found } => Ok(found),
            other => Err(c.unexpected(other)),
        })
    }

    /// Asks about a frame, with the file that it needs.
    fn of_frame(
        &mut self,
        h: Handle,
        index: u64,
        ask: impl Fn(u32) -> Request,
    ) -> Result<Response, MediaError> {
        let file = self.remote_id(h)?;
        let slot = &self.files[h.0 as usize];
        let picture = match slot.opts.sequence {
            Some(_) => slot.frame_file(index)?,
            None => None,
        };
        self.payload_request(&ask(file), picture.as_ref())
    }

    fn picture<T>(
        &mut self,
        h: Handle,
        index: u64,
        ask: impl Fn(u32) -> Request,
        mut read: impl FnMut(&FrameDesc, &[u8]) -> T,
    ) -> Result<T, MediaError> {
        let desc = self.with_retry(Some(h), |c| match c.of_frame(h, index, &ask)? {
            Response::Frame { desc } => Ok(desc),
            other => Err(c.unexpected(other)),
        })?;
        let shm = self
            .shm
            .as_ref()
            .ok_or(MediaError::HelperDied("no shared memory".into()))?;
        desc.validate(shm.bytes().len())
            .map_err(|e| MediaError::Protocol(e.to_string()))?;
        Ok(read(&desc, shm.bytes()))
    }

    /// Decode `out.len() / 2` stereo samples at `rate` Hz from sample `start` of the main sound
    /// track.
    pub fn audio(
        &mut self,
        h: Handle,
        start: i64,
        rate: u32,
        out: &mut [f32],
    ) -> Result<(), MediaError> {
        self.tracks(h, None, start, rate, out)
    }

    /// The same of some of the sound tracks together; none named is the main one.
    pub fn tracks(
        &mut self,
        h: Handle,
        tracks: Option<&[u32]>,
        start: i64,
        rate: u32,
        out: &mut [f32],
    ) -> Result<(), MediaError> {
        let count = u32::try_from(out.len() / 2).map_err(|_| MediaError::BadHandle)?;
        let got = self.with_retry(Some(h), |c| {
            let file = c.remote_id(h)?;
            let req = Request::Audio {
                file,
                tracks: tracks.map(<[u32]>::to_vec),
                start,
                count,
                rate,
            };
            match c.payload_request(&req, None)? {
                Response::Audio { count } => Ok(count),
                other => Err(c.unexpected(other)),
            }
        })?;
        let shm = self
            .shm
            .as_ref()
            .ok_or(MediaError::HelperDied("no shared memory".into()))?;
        let n = got as usize * 2;
        if got != count || n * 4 > shm.bytes().len() {
            return Err(MediaError::Protocol("audio sample count".into()));
        }
        for (o, b) in out.iter_mut().zip(shm.bytes()[..n * 4].chunks_exact(4)) {
            *o = f32::from_le_bytes([b[0], b[1], b[2], b[3]]);
        }
        Ok(())
    }

    /// The formats that can be written, by what FFmpeg has on this computer.
    pub fn formats(&mut self) -> Result<Vec<VideoCodec>, MediaError> {
        self.ensure_running()?;
        let t = self.timeouts.open;
        match self.exchange(&Request::Formats, None, t)? {
            Response::Formats { video } => Ok(video),
            other => Err(self.unexpected(other)),
        }
    }

    /// Start writing a movie; for a client made by [`MediaClient::for_writing`]. If the helper
    /// dies of it or never answers, a driver of the graphics card is the usual suspect, and it is
    /// tried once more without. Later nothing is tried again here: the pictures are gone.
    pub fn encode_start(
        &mut self,
        path: &Path,
        mut settings: EncodeSettings,
    ) -> Result<Encoder, MediaError> {
        let first = self.encode_start_once(path, settings.clone());
        match (first, settings.video.as_mut()) {
            (Err(e), Some(v)) if v.hardware && e.may_be_a_driver() => {
                v.hardware = false;
                self.restarts += 1;
                self.encode_start_once(path, settings)
            }
            (r, _) => r,
        }
    }

    fn encode_start_once(
        &mut self,
        path: &Path,
        settings: EncodeSettings,
    ) -> Result<Encoder, MediaError> {
        self.ensure_running()?;
        let req = Request::EncodeStart {
            path: path.to_string_lossy().into_owned(),
            settings,
        };
        let t = self.timeouts.open;
        match self.exchange(&req, None, t)? {
            Response::EncodeStarted {
                id,
                video,
                audio,
                takes,
            } => Ok(Encoder {
                id,
                pid: self.pid(),
                path: path.to_owned(),
                video,
                audio,
                takes,
            }),
            other => Err(self.unexpected(other)),
        }
    }

    /// Start writing a movie out of pieces that were written before, each by an encoder of its own
    /// with the same settings. They are not encoded again. `rate` is that of the pictures.
    pub fn join_start(
        &mut self,
        path: &Path,
        first: &Path,
        rate: [u32; 2],
        audio: Option<AudioEncode>,
    ) -> Result<Encoder, MediaError> {
        self.ensure_running()?;
        let req = Request::JoinStart {
            path: path.to_string_lossy().into_owned(),
            first: first.to_string_lossy().into_owned(),
            rate,
            audio,
        };
        let t = self.timeouts.open;
        match self.exchange(&req, None, t)? {
            Response::EncodeStarted {
                id, video, audio, ..
            } => Ok(Encoder {
                id,
                pid: self.pid(),
                path: path.to_owned(),
                video,
                audio,
                takes: None,
            }),
            other => Err(self.unexpected(other)),
        }
    }

    /// Add the pictures of a piece. Its sound has to be sent before, or all of the piece waits
    /// for it in memory.
    pub fn join_piece(&mut self, e: &Encoder, piece: &Path) -> Result<(), MediaError> {
        self.encoder_alive(e)?;
        let t = self.open_timeout(piece);
        let path = piece.to_string_lossy().into_owned();
        match self.exchange(&Request::JoinPiece { id: e.id, path }, None, t)? {
            Response::Done => Ok(()),
            other => Err(self.unexpected(other)),
        }
    }

    fn encoder_alive(&self, e: &Encoder) -> Result<(), MediaError> {
        if self.pid() == e.pid && e.pid.is_some() {
            Ok(())
        } else {
            Err(MediaError::HelperDied(
                "helper restarted during export".into(),
            ))
        }
    }

    fn shm_for(&mut self, len: u64) -> Result<&mut [u8], MediaError> {
        if self.shm.as_ref().is_none_or(|s| s.len() < len) {
            self.attach(len.max(INITIAL_SHM))?;
        }
        let shm = self
            .shm
            .as_mut()
            .ok_or(MediaError::HelperDied("no shared memory".into()))?;
        Ok(&mut shm.bytes_mut()[..len as usize])
    }

    /// Send one frame: `rgba` holds `width × height × 4` 16-bit values, straight alpha.
    pub fn encode_video(
        &mut self,
        e: &Encoder,
        width: u32,
        height: u32,
        rgba: &[u16],
    ) -> Result<(), MediaError> {
        if rgba.len() != width as usize * height as usize * 4 {
            return Err(MediaError::BadHandle);
        }
        self.encode_video_with(e, width, height, |dst| {
            for (d, s) in dst.chunks_exact_mut(2).zip(rgba) {
                d.copy_from_slice(&s.to_le_bytes());
            }
            Ok(())
        })
    }

    /// The same with a picture that `fill` puts where the helper reads it: 8 bytes a pixel,
    /// little-endian.
    pub fn encode_video_with<E: From<MediaError>>(
        &mut self,
        e: &Encoder,
        width: u32,
        height: u32,
        fill: impl FnOnce(&mut [u8]) -> Result<(), E>,
    ) -> Result<(), E> {
        let len = u64::from(width) * u64::from(height) * 8;
        self.send_picture(e, [width, height], false, len, fill)
    }

    /// The same with a picture as [`Encoder::takes`] says.
    pub fn encode_planes<E: From<MediaError>>(
        &mut self,
        e: &Encoder,
        width: u32,
        height: u32,
        fill: impl FnOnce(&mut [u8]) -> Result<(), E>,
    ) -> Result<(), E> {
        let takes = e.takes.ok_or(MediaError::BadHandle)?;
        let len = takes.len(width, height) as u64;
        self.send_picture(e, [width, height], true, len, fill)
    }

    fn send_picture<E: From<MediaError>>(
        &mut self,
        e: &Encoder,
        [width, height]: [u32; 2],
        planar: bool,
        len: u64,
        fill: impl FnOnce(&mut [u8]) -> Result<(), E>,
    ) -> Result<(), E> {
        self.encoder_alive(e)?;
        fill(self.shm_for(len)?)?;
        let t = self.timeouts.decode;
        let req = Request::EncodeVideo {
            id: e.id,
            width,
            height,
            planar,
        };
        match self.exchange(&req, None, t)? {
            Response::Done => Ok(()),
            other => Err(self.unexpected(other).into()),
        }
    }

    /// Send interleaved stereo samples.
    pub fn encode_audio(&mut self, e: &Encoder, samples: &[f32]) -> Result<(), MediaError> {
        self.encoder_alive(e)?;
        let count = u32::try_from(samples.len() / 2).map_err(|_| MediaError::BadHandle)?;
        let dst = self.shm_for(samples.len() as u64 * 4)?;
        for (d, s) in dst.chunks_exact_mut(4).zip(samples) {
            d.copy_from_slice(&s.to_le_bytes());
        }
        let t = self.timeouts.decode;
        match self.exchange(&Request::EncodeAudio { id: e.id, count }, None, t)? {
            Response::Done => Ok(()),
            other => Err(self.unexpected(other)),
        }
    }

    pub fn encode_finish(&mut self, e: Encoder) -> Result<(), MediaError> {
        self.encoder_alive(&e)?;
        // All of it may be moved to make room for the index at the beginning.
        let t = self.open_timeout(&e.path);
        match self.exchange(&Request::EncodeFinish { id: e.id }, None, t)? {
            Response::Done => Ok(()),
            other => Err(self.unexpected(other)),
        }
    }
}

/// An export in progress inside the helper.
#[derive(Debug)]
pub struct Encoder {
    id: u32,
    pid: Option<u32>,
    path: PathBuf,
    /// Encoders the helper picked.
    pub video: Option<String>,
    pub audio: Option<String>,
    /// How it takes pictures, if the graphics card can make them for it:
    /// [`MediaClient::encode_planes`].
    pub takes: Option<Planar>,
}
