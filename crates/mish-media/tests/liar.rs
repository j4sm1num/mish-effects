// SPDX-License-Identifier: GPL-3.0-only
//! A helper that has been taken over and says anything: the client gives an error or an
//! answer that holds, and does so in time. The test starts itself as that helper, so it
//! has a `main` of its own.

#[path = "../../../tools/fuzz/mod.rs"]
mod fuzz;
mod samples;

use mish_core::testgen::Rng;
use mish_media::client::{HelperCommand, MediaClient, OpenOptions, Timeouts};
use mish_media::frame::to_rgba;
use mish_media::proto::*;
use std::io::{Write, stdin, stdout};
use std::path::Path;
use std::time::{Duration, Instant};

const LIE: &str = "MISH_TEST_LIE";

fn main() {
    if let Ok(seed) = std::env::var(LIE) {
        return lie(seed.parse().expect("a number"));
    }
    // What test runners ask of a test program.
    let args: Vec<String> = std::env::args().skip(1).collect();
    let has = |a: &str| args.iter().any(|b| b == a);
    if has("--list") {
        if !has("--ignored") {
            println!("liar: test");
        }
        return;
    }
    let named = args.iter().filter(|a| !a.starts_with('-'));
    if named.clone().count() > 0 && !named.clone().any(|a| "liar".contains(a.as_str())) {
        return;
    }
    listen();
    println!("test liar ... ok");
}

/// The helper. It tells the truth for a while, so that all requests are reached.
fn lie(seed: u64) {
    let mut rng = Rng::new(seed);
    let (mut input, mut output) = (stdin().lock(), stdout().lock());
    let all = samples::responses();
    let bodies: Vec<_> = all
        .iter()
        .map(|r| serde_json::to_vec(r).expect("r"))
        .collect();
    let mut honest = rng.below(8);
    while let Ok(Some(req)) = read_msg::<Request>(&mut input) {
        let of = |f: fn(&Response) -> bool| all.iter().position(f).unwrap_or(0);
        let right = match req {
            Request::Hello { .. } => 0,
            Request::Attach { .. } | Request::Close { .. } => of(|r| *r == Response::Done),
            Request::EncodeVideo { .. } | Request::EncodeAudio { .. } => {
                of(|r| *r == Response::Done)
            }
            Request::EncodeFinish { .. } => of(|r| *r == Response::Done),
            Request::Open { .. } => of(|r| matches!(r, Response::Opened { .. })),
            Request::Video { .. } => of(|r| matches!(r, Response::Frame { .. })) + rng.below(4),
            Request::Audio { .. } => of(|r| matches!(r, Response::Audio { .. })),
            Request::EncodeStart { .. } => of(|r| matches!(r, Response::EncodeStarted { .. })),
        };
        let mut body = bodies[right].clone();
        let mut times = 1;
        if honest > 0 {
            honest -= 1;
        } else {
            match rng.below(20) {
                0 => return,
                1 => body = bodies[rng.below(bodies.len())].clone(),
                // One answer more than was asked for: those after it are late by one.
                2 => times = 2,
                3 if rng.chance(20) => std::thread::sleep(Duration::from_secs(3)),
                4 => {
                    let _ = output.write_all(&rng.next_u64().to_le_bytes());
                }
                _ => {
                    let other = &bodies[rng.below(bodies.len())];
                    body = fuzz::damage(&body, other, &mut rng);
                }
            }
        }
        for _ in 0..times {
            let _ = output.write_all(&(body.len() as u32).to_le_bytes());
            let _ = output.write_all(&body);
        }
        if output.flush().is_err() {
            return;
        }
    }
}

/// The client. What the fuzzer damages here is only the number the helper starts from.
fn listen() {
    let exe = std::env::current_exe().expect("this program");
    let good = |rng: &mut Rng| vec![rng.next_u64().to_string().into_bytes()];
    // The client opens the file itself before it asks, so it has to be there.
    let (mut opened, mut frames) = (0, 0);
    fuzz::run("liar", (1, 60), good, |_, rng| {
        let mut command = HelperCommand::new(&exe);
        command.env = vec![(LIE.into(), rng.next_u64().to_string())];
        let mut c = MediaClient::with_command(command);
        c.timeouts = Timeouts {
            start: Duration::from_secs(5),
            open: Duration::from_secs(2),
            decode: Duration::from_secs(2),
        };
        let begun = Instant::now();
        if let Ok((h, _)) = c.open(&exe, OpenOptions::default()) {
            opened += 1;
            for i in 0..4 {
                let frame = c.video(h, i, |desc, bytes| {
                    let size = desc.width as usize * desc.height as usize * 4;
                    let mut out = vec![0.0; size];
                    to_rgba(desc, bytes, &mut out).expect("the client found it valid");
                });
                frames += u32::from(frame.is_ok());
                let mut sound = [0.0; 128];
                let _ = c.audio(h, i as i64 * 64, 48_000, &mut sound);
            }
            c.close(h);
        }
        let settings = EncodeSettings {
            video: None,
            audio: Some(AudioEncode {
                codec: AudioCodec::Aac,
                rate: 48_000,
            }),
        };
        if let Ok(e) = c.encode_start(Path::new("a.mp4"), settings) {
            let _ = c.encode_video(&e, 4, 2, &[0; 32]);
            let _ = c.encode_audio(&e, &[0.0; 64]);
            let _ = c.encode_finish(e);
        }
        assert!(begun.elapsed() < Duration::from_secs(60), "too patient");
        true
    });
    assert!(opened > 0 && frames > 0, "{opened} opened, {frames} frames");
}
