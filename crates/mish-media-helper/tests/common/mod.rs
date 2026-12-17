// SPDX-License-Identifier: GPL-3.0-only
//! Shared pieces of the media tests: the reference `ffmpeg`, generated test files and a
//! client wired to the helper built with these tests.
#![allow(dead_code)]

use mish_media::client::{HelperCommand, MediaClient};
use std::path::{Path, PathBuf};
use std::process::Command;

pub fn client() -> MediaClient {
    MediaClient::with_command(HelperCommand::new(env!("CARGO_BIN_EXE_mish-media-helper")))
}

/// True when the reference `ffmpeg` and `ffprobe` are on PATH. Without them the media
/// tests skip, unless `MISH_REQUIRE_FFMPEG=1` (CI) makes that a failure.
pub fn have_ffmpeg() -> bool {
    let ok = Command::new("ffmpeg")
        .arg("-version")
        .output()
        .is_ok_and(|o| o.status.success());
    if !ok {
        assert!(
            std::env::var("MISH_REQUIRE_FFMPEG").as_deref() != Ok("1"),
            "MISH_REQUIRE_FFMPEG=1 but ffmpeg is not on PATH"
        );
        eprintln!("ffmpeg not found: skipping");
    }
    ok
}

pub fn encoders() -> String {
    let o = Command::new("ffmpeg")
        .args(["-hide_banner", "-encoders"])
        .output()
        .expect("ffmpeg -encoders");
    String::from_utf8_lossy(&o.stdout).into_owned()
}

pub fn has_encoder(list: &str, name: &str) -> bool {
    list.lines()
        .any(|l| l.split_whitespace().nth(1) == Some(name))
}

/// Runs `ffmpeg` with `args`; panics with its error output on failure.
pub fn ffmpeg(args: &[String]) {
    let o = Command::new("ffmpeg")
        .args(["-y", "-hide_banner", "-v", "error", "-nostdin"])
        .args(args)
        .output()
        .expect("run ffmpeg");
    assert!(
        o.status.success(),
        "ffmpeg {} failed:\n{}",
        args.join(" "),
        String::from_utf8_lossy(&o.stderr)
    );
}

/// Output of `ffmpeg` as bytes.
pub fn ffmpeg_out(args: &[String]) -> Vec<u8> {
    let o = Command::new("ffmpeg")
        .args(["-hide_banner", "-v", "error", "-nostdin"])
        .args(args)
        .output()
        .expect("run ffmpeg");
    assert!(
        o.status.success(),
        "ffmpeg {} failed:\n{}",
        args.join(" "),
        String::from_utf8_lossy(&o.stderr)
    );
    o.stdout
}

pub fn dir(name: &str) -> PathBuf {
    let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    std::fs::create_dir_all(&d).expect("test dir");
    d
}

pub fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| (*x).to_owned()).collect()
}

/// The swscale flags the helper uses for layout changes, so references match exactly.
pub const SWS: &str = "neighbor+bitexact+accurate_rnd+full_chroma_int+full_chroma_inp";

/// The reference picture: frame `n` of `file` (or the image `file` itself) in pixel
/// format `pix`, tightly packed planes.
pub fn reference_frame(file: &Path, n: Option<u64>, pix: &str) -> Vec<u8> {
    let mut a = s(&["-noautorotate", "-i"]);
    a.push(file.to_string_lossy().into_owned());
    a.extend(s(&["-map", "0:v:0"]));
    if let Some(n) = n {
        a.extend(s(&["-vf"]));
        a.push(format!("select=eq(n\\,{n})"));
        a.extend(s(&["-fps_mode", "passthrough"]));
    }
    a.extend(s(&[
        "-frames:v",
        "1",
        "-sws_flags",
        SWS,
        "-pix_fmt",
        pix,
        "-f",
        "rawvideo",
        "-",
    ]));
    ffmpeg_out(&a)
}

/// Copies the planes of a frame into one tight buffer.
pub fn pack(desc: &mish_media::FrameDesc, payload: &[u8]) -> Vec<u8> {
    let bps = desc.bytes_per_sample();
    let mut out = Vec::new();
    for p in &desc.planes {
        let row = p.width as usize * bps;
        for y in 0..p.height as usize {
            let o = p.offset as usize + y * p.stride as usize;
            out.extend_from_slice(&payload[o..o + row]);
        }
    }
    out
}

/// Small deterministic generator.
pub struct Rng(pub u64);

impl Rng {
    pub fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
    pub fn below(&mut self, n: u64) -> u64 {
        if n == 0 { 0 } else { self.next() % n }
    }
}
