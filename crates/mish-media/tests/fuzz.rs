// SPDX-License-Identifier: GPL-3.0-only
//! Damaged messages: refused, or used without a crash. What the media helper says is not
//! trusted, for a hostile file may have taken it over.

#[path = "../../../tools/fuzz/mod.rs"]
mod fuzz;
mod samples;

use mish_core::project::{CompSettings, FieldMode};
use mish_core::testgen::Rng;
use mish_core::{Command, FrameRate, Project, Time};
use mish_media::frame::to_rgba;
use mish_media::proto::{MediaInfo, Request, Response, read_msg, write_msg};
use mish_media::source;

fn framed(body: &[u8]) -> Vec<u8> {
    [&(body.len() as u32).to_le_bytes(), body].concat()
}

/// All that is done with what a file is said to be, from its import to its frames.
fn import(info: &MediaInfo) {
    let mut p = Project::new();
    let settings = CompSettings {
        width: 64,
        height: 36,
        pixel_aspect: [1, 1],
        frame_rate: FrameRate::FPS_25,
        duration: Time::from_seconds(2),
        start_time: Time::ZERO,
        background: [0.0; 3],
        motion_blur: Default::default(),
    };
    for managed in [false, true] {
        let mut footage = source::footage_for("a.mov", None, info, managed);
        let id = p.peek_id();
        let add = Command::AddFootage {
            id,
            name: "a".into(),
            parent: None,
            footage: footage.clone(),
        };
        if add.apply(&mut p).is_ok() {
            let layer = source::footage_layer("a", id, &footage, &settings);
            assert!(layer.out_point <= settings.duration);
        }
        footage.loops = 3;
        for fields in [FieldMode::Off, FieldMode::UpperFirst] {
            footage.fields = fields;
            for s in [0.0, -1.0, 0.5, 1e9, -1e300, 1e300] {
                if let Some(v) = &info.video {
                    let pick = source::pick(v, &footage, s);
                    assert!(pick.frame < v.frames.max(1), "frame {}", pick.frame);
                }
                source::audio_sample(info, &footage, s, 48_000);
            }
        }
    }
    if let Some(v) = &info.video {
        for (w, h) in [(5, 2), (2, 5)] {
            source::rotate(&[0.0; 4 * 10], w, h, v.rotation);
        }
    }
}

#[test]
fn responses() {
    let good = |_: &mut Rng| {
        let encode = |r| serde_json::to_vec(&r).expect("encode");
        samples::responses().into_iter().map(encode).collect()
    };
    fuzz::run("responses", (20, fuzz::STEPS), good, |body, rng| {
        let msg = match read_msg::<Response>(&mut &framed(body)[..]) {
            Ok(Some(m)) => m,
            _ => return false,
        };
        match &msg {
            Response::Opened { info, .. } => import(info),
            Response::Frame { desc } => {
                let need = desc.payload_len().unwrap_or(0).min(1 << 20);
                let payload = vec![rng.next_u64() as u8; need - rng.below(2).min(need)];
                if desc.validate(payload.len()).is_ok() {
                    let mut out = vec![0.0; desc.width as usize * desc.height as usize * 4];
                    to_rgba(desc, &payload, &mut out).expect("it was found valid");
                }
            }
            _ => {}
        }
        true
    });
}

/// The bytes on the pipe themselves, several messages in a row.
#[test]
fn pipes() {
    let good = |rng: &mut Rng| {
        let mut all = Vec::new();
        for _ in 0..12 {
            let mut pipe = Vec::new();
            for _ in 0..1 + rng.below(4) {
                let some = rng.pick(&samples::requests()).expect("some");
                write_msg(&mut pipe, &some).expect("write");
            }
            all.push(pipe);
        }
        all
    };
    fuzz::run("pipes", (20, fuzz::STEPS), good, |mut bytes, _| {
        loop {
            match read_msg::<Request>(&mut bytes) {
                Ok(Some(msg)) => {
                    let mut again = Vec::new();
                    write_msg(&mut again, &msg).expect("write");
                    let back = read_msg::<Request>(&mut &again[..]).expect("read");
                    assert_eq!(back, Some(msg));
                }
                Ok(None) => return true,
                Err(_) => return false,
            }
        }
    });
}
