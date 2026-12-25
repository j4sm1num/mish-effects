// SPDX-License-Identifier: GPL-3.0-only
//! Damaged requests: the helper answers every one that can be read, whatever it asks for.

mod common;
#[path = "../../../tools/fuzz/mod.rs"]
mod fuzz;
#[path = "../../mish-media/tests/samples/mod.rs"]
mod samples;

use common::*;
use mish_core::testgen::Rng;
use mish_media::proto::{Request, Response, WRITES, read_msg};
use mish_media::shm::SharedMem;
use mish_media::wire::{self, Sender};
use std::fs::File;
use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, Stdio};

/// Requests one helper gets, so that files it opened do not pile up.
const PER_HELPER: usize = 150;

struct Helper {
    child: Child,
    to: Sender,
    from: BufReader<ChildStdout>,
    /// The regions it may have open.
    shared: Vec<SharedMem>,
    asked: usize,
}

/// The helper with this for its standard input.
fn spawn(writes: bool, stdin: Stdio) -> (Child, BufReader<ChildStdout>) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_mish-media-helper"));
    // Where Windows finds the libraries of FFmpeg, as the client does it.
    if let Some(dir) = std::env::var_os("FFMPEG_DIR").filter(|_| cfg!(windows)) {
        let path = std::env::var_os("PATH").unwrap_or_default();
        let all = std::env::split_paths(&path).chain([PathBuf::from(dir).join("bin")]);
        command.env("PATH", std::env::join_paths(all).expect("a path"));
    }
    let mut child = command
        .args(writes.then_some(WRITES))
        .stdin(stdin)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("the helper starts");
    let from = BufReader::new(child.stdout.take().expect("stdout"));
    (child, from)
}

impl Helper {
    /// One that reads has the files open, one that writes has begun a movie.
    fn start(writes: bool, files: &[String]) -> Helper {
        let (stdin, pending) = wire::channel().expect("a channel");
        let (mut child, from) = spawn(writes, stdin);
        let to = pending.sender(&mut child).expect("the other end");
        let mut h = Helper {
            child,
            to,
            from,
            shared: Vec::new(),
            asked: 0,
        };
        h.attach(1 << 20);
        if writes {
            let mut all = samples::requests().into_iter();
            let begin = all.find(|r| matches!(r, Request::EncodeStart { .. }));
            let begin = tame(begin.expect("one"), files, &mut Rng::new(0));
            let begun = h.ask(&begin, None);
            assert!(
                matches!(begun, Response::EncodeStarted { id: 1, .. }),
                "{begun:?}"
            );
            return h;
        }
        for path in files {
            let req = Request::Open {
                path: path.clone(),
                sequence: None,
                hardware: false,
            };
            let file = File::open(path).ok();
            // Without this the rest would only show that nothing comes of nothing.
            let answer = h.ask(&req, file.as_ref());
            assert_eq!(
                matches!(answer, Response::Opened { .. }),
                Path::new(path).exists(),
                "{path}: {answer:?}"
            );
        }
        h
    }

    fn attach(&mut self, len: u64) {
        let mem = SharedMem::create(len).expect("shared memory");
        let name = mem.name().to_owned();
        let done = self.ask(&Request::Attach { name, len }, Some(mem.file()));
        self.shared.push(mem);
        assert_eq!(done, Response::Done);
    }

    fn ask(&mut self, req: &Request, file: Option<&File>) -> Response {
        self.asked += 1;
        let sent = self.to.send(req, file);
        match sent.and_then(|()| read_msg::<Response>(&mut self.from)) {
            Ok(Some(r)) => r,
            other => panic!("{other:?}, {:?}, after {req:?}", self.child.wait()),
        }
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Requests are read and written only where the test may.
fn tame(req: Request, files: &[String], rng: &mut Rng) -> Request {
    match req {
        Request::Open { sequence, .. } => Request::Open {
            path: rng.pick(files).expect("files"),
            sequence,
            hardware: false,
        },
        Request::EncodeStart { path, mut settings } => {
            let ext = if path.ends_with("mov") { "mov" } else { "mp4" };
            if let Some(v) = &mut settings.video {
                v.hardware = false;
                // Large ones only take long.
                (v.width, v.height) = (v.width % 700, v.height % 700);
            }
            let name = format!("out-{}.{ext}", rng.below(4));
            let path = dir("media-fuzz").join(name).to_string_lossy().into_owned();
            Request::EncodeStart { path, settings }
        }
        r => r,
    }
}

#[test]
fn requests() {
    if !have_ffmpeg() {
        return;
    }
    let dir = dir("media-fuzz");
    let mut files = Vec::new();
    for (name, args) in [
        ("a.mp4", "-c:v libx264 -pix_fmt yuv420p -c:a aac"),
        ("a.mkv", "-c:v ffv1 -c:a flac"),
        ("a.wav", "-vn -c:a pcm_s16le"),
        ("a.mp3", "-vn"),
        ("a_%03d.png", "-an -frames:v 5"),
    ] {
        let out = dir.join(name);
        let mut all = s(&["-f", "lavfi", "-i", "testsrc2=s=64x36:r=25:d=1"]);
        all.extend(s(&["-f", "lavfi", "-i", "sine=r=48000:d=1", "-shortest"]));
        all.extend(args.split(' ').map(str::to_owned));
        all.push(out.to_string_lossy().into_owned());
        ffmpeg(&all);
        files.push(out.to_string_lossy().replace("%03d", "002"));
    }
    files.push(dir.join("missing.mov").to_string_lossy().into_owned());
    let encode = |r: Request| serde_json::to_vec(&r).expect("encode");
    let good = |_: &mut Rng| {
        let mut all: Vec<_> = samples::requests().into_iter().map(encode).collect();
        // More of what reads files.
        for file in 1..=5 {
            all.push(encode(Request::Video { file, frame: 7 }));
            for rate in [48_000, 44_100, 8_000] {
                all.push(encode(Request::Audio {
                    file,
                    start: 24_000,
                    count: 1000,
                    rate,
                }));
            }
        }
        all
    };
    // One that reads and one that writes.
    let mut helpers: [Option<Helper>; 2] = [None, None];
    fuzz::run("requests", (3, fuzz::STEPS), good, |body, rng| {
        let Ok(req) = serde_json::from_slice::<Request>(body) else {
            // It cannot know where the next one starts: it ends, but does not crash.
            if rng.chance(1) {
                let (mut child, mut from) = spawn(false, Stdio::piped());
                let len = (body.len() as u32).to_le_bytes();
                let mut to = child.stdin.take().expect("stdin");
                let _ = to.write_all(&[&len, body].concat());
                assert!(matches!(read_msg::<Response>(&mut from), Ok(None)));
                assert_eq!(child.wait().expect("ended").code(), Some(1));
            }
            return false;
        };
        let req = tame(req, &files, rng);
        let encodes = matches!(
            req,
            Request::EncodeStart { .. }
                | Request::EncodeVideo { .. }
                | Request::EncodeAudio { .. }
                | Request::EncodeFinish { .. }
        );
        // Now and then the one that has to refuse.
        let writes = encodes != rng.chance(5);
        let helper = &mut helpers[usize::from(writes)];
        if helper.as_ref().is_none_or(|h| h.asked > PER_HELPER) {
            *helper = None;
            *helper = Some(Helper::start(writes, &files));
        }
        let h = helper.as_mut().expect("just started");
        // The file that goes with it: the right one, or any, or none.
        let file = match &req {
            Request::Open { path, .. } => File::open(path).ok(),
            // The memory it has, whatever length the request says it is of.
            Request::Attach { .. } => h.shared.last().and_then(|m| m.file().try_clone().ok()),
            _ => rng.pick(&files).and_then(|f| File::open(f).ok()),
        };
        let file = file.filter(|_| !rng.chance(5));
        match (h.ask(&req, file.as_ref()), &req) {
            (Response::Frame { desc }, _) => {
                let have = h.shared.last().map_or(0, |m| m.bytes().len());
                desc.validate(have).expect("a frame that is there");
            }
            (Response::Audio { count }, Request::Audio { count: asked, .. }) => {
                assert_eq!(count, *asked);
            }
            (Response::NeedSpace { len }, _) => h.attach(len.clamp(1, 64 << 20)),
            _ => {}
        }
        true
    });
}
