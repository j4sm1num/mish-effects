// SPDX-License-Identifier: GPL-3.0-only
//! Picture and sound stay together for ten minutes.
//!
//! Each test movie lasts 10 minutes. Every 10 seconds (a whole number of frames) one
//! frame is white and a 1 kHz beep starts at the same instant; the rest is black and
//! silent. Through the same path playback uses (footage timing, video frames, audio at
//! 48 kHz), the white frame must be the one shown at that time, and the beep must start
//! within half a frame of it, up to the last flash near the 10-minute mark.

mod common;

use common::*;
use mish_core::project::Footage;
use mish_media::client::OpenOptions;
use mish_media::source;
use std::path::PathBuf;

const MINUTES: u32 = 10;

struct Case {
    name: &'static str,
    file: &'static str,
    rate: (u32, u32),
    audio_rate: u32,
    video: Vec<&'static str>,
    audio: Vec<&'static str>,
    /// Extra video filter after the flash (variable frame rate).
    vfilter: Option<&'static str>,
}

fn period_frames(rate: (u32, u32)) -> u64 {
    (10.0 * f64::from(rate.0) / f64::from(rate.1)).round() as u64
}

fn make(c: &Case, opus: &str) -> PathBuf {
    let out = dir("media-sync").join(c.file);
    if out.is_file() {
        return out;
    }
    let m = period_frames(c.rate);
    let p = m as f64 * f64::from(c.rate.1) / f64::from(c.rate.0);
    let secs = MINUTES * 60;
    let mut a = s(&["-f", "lavfi", "-i"]);
    a.push(format!(
        "color=c=black:s=64x64:r={}/{}:d={secs},format=yuv420p,geq=lum='if(eq(mod(N\\,{m})\\,0)\\,235\\,16)':cb=128:cr=128",
        c.rate.0, c.rate.1
    ));
    a.extend(s(&["-f", "lavfi", "-i"]));
    a.push(format!(
        "aevalsrc='0.5*lt(mod(t\\,{p:.12})\\,0.04)*sin(2*PI*1000*t)':s={}:d={secs}",
        c.audio_rate
    ));
    a.extend(s(&["-map", "0:v", "-map", "1:a"]));
    if let Some(f) = c.vfilter {
        a.extend(s(&["-vf", f, "-fps_mode", "passthrough"]));
    }
    a.extend(s(&c.video));
    a.extend(c.audio.iter().map(|x| {
        if *x == "OPUS" {
            opus.to_owned()
        } else {
            (*x).to_owned()
        }
    }));
    a.push(out.to_string_lossy().into_owned());
    ffmpeg(&a);
    out
}

/// Mean luma on an 8-bit scale.
fn mean_luma(d: &mish_media::FrameDesc, p: &[u8]) -> f64 {
    let pl = d.planes[0];
    let bps = d.bytes_per_sample();
    let scale = f64::from(1u32 << (d.bits.min(16) - 8));
    let mut sum = 0.0;
    for y in 0..pl.height as usize {
        for x in 0..pl.width as usize {
            let i = pl.offset as usize + y * pl.stride as usize + x * bps;
            sum += if bps == 1 {
                f64::from(p[i])
            } else {
                f64::from(u16::from_le_bytes([p[i], p[i + 1]])) / scale
            };
        }
    }
    sum / f64::from(pl.width * pl.height)
}

#[test]
fn ten_minutes_stay_within_half_a_frame() {
    if !have_ffmpeg() {
        return;
    }
    let enc = encoders();
    let opus = if has_encoder(&enc, "libopus") {
        "libopus"
    } else {
        "opus"
    };
    let x264 = [
        "-c:v",
        "libx264",
        "-preset",
        "ultrafast",
        "-g",
        "60",
        "-bf",
        "2",
    ];
    let cases = vec![
        Case {
            name: "mp4 H.264 + AAC, 29.97 fps, 48 kHz",
            file: "sync_h264_aac.mp4",
            rate: (30000, 1001),
            audio_rate: 48_000,
            video: x264.to_vec(),
            audio: vec!["-c:a", "aac", "-b:a", "96k"],
            vfilter: None,
        },
        Case {
            name: "mov ProRes + PCM, 23.976 fps, 44.1 kHz",
            file: "sync_prores_pcm.mov",
            rate: (24000, 1001),
            audio_rate: 44_100,
            video: vec!["-c:v", "prores_ks", "-profile:v", "proxy"],
            audio: vec!["-c:a", "pcm_s16le"],
            vfilter: None,
        },
        Case {
            name: "mkv HEVC + Opus, 25 fps",
            file: "sync_hevc_opus.mkv",
            rate: (25, 1),
            audio_rate: 48_000,
            video: vec![
                "-c:v",
                "libx265",
                "-preset",
                "ultrafast",
                "-x265-params",
                "log-level=error",
            ],
            audio: vec!["-c:a", "OPUS", "-b:a", "64k"],
            vfilter: None,
        },
        Case {
            name: "webm VP9 + Opus, 24 fps",
            file: "sync_vp9_opus.webm",
            rate: (24, 1),
            audio_rate: 48_000,
            video: vec![
                "-c:v",
                "libvpx-vp9",
                "-deadline",
                "realtime",
                "-cpu-used",
                "8",
            ],
            audio: vec!["-c:a", "OPUS", "-b:a", "64k"],
            vfilter: None,
        },
        Case {
            name: "mov H.264 variable rate (phone) + AAC 44.1 kHz, 60 fps",
            file: "sync_phone_vfr.mov",
            rate: (60, 1),
            audio_rate: 44_100,
            video: [&x264[..], &["-video_track_timescale", "600"]].concat(),
            audio: vec!["-c:a", "aac", "-b:a", "96k"],
            vfilter: Some("select='not(eq(mod(n\\,7)\\,3))+eq(mod(n\\,600)\\,0)'"),
        },
        Case {
            name: "MPEG-TS H.264 + AAC, 59.94 fps",
            file: "sync_ts.ts",
            rate: (60000, 1001),
            audio_rate: 48_000,
            video: x264.to_vec(),
            audio: vec!["-c:a", "aac", "-b:a", "96k"],
            vfilter: None,
        },
    ];
    let mut c = client();
    let mut report = Vec::new();
    for case in &cases {
        let path = make(case, opus);
        let (h, info) = c
            .open(
                &path,
                OpenOptions {
                    sequence: None,
                    hardware: false,
                },
            )
            .expect("open");
        let v = info.video.clone().expect("video");
        assert!(info.audio.is_some(), "{}: audio", case.name);
        let footage = Footage::file(path.to_string_lossy());
        let fps = f64::from(case.rate.0) / f64::from(case.rate.1);
        let m = period_frames(case.rate);
        let period = m as f64 / fps;
        let half_frame = 0.5 / fps;
        let flashes = ((f64::from(MINUTES) * 60.0 - 1.0) / period) as u64;
        let mut worst: f64 = 0.0;
        for k in 0..=flashes {
            let t = k as f64 * period;
            // The white frame is the one shown at t, and the frame before it is black.
            let at = source::pick(&v, &footage, t).frame;
            let lum = c.video(h, at, mean_luma).expect("frame");
            assert!(
                lum > 128.0,
                "{}: flash {k} at {t:.4} s not shown (frame {at}, luma {lum})",
                case.name
            );
            if k > 0 {
                let before = source::pick(&v, &footage, t - half_frame).frame;
                let lum = c.video(h, before, mean_luma).expect("frame");
                assert!(
                    lum < 64.0,
                    "{}: frame before flash {k} is not black",
                    case.name
                );
            }
            // The beep, as playback reads it: 48 kHz from the footage's sample position.
            let start = source::audio_sample(&info, &footage, t - 0.25, 48_000);
            let mut buf = vec![0.0f32; 2 * 24_000];
            c.audio(h, start, 48_000, &mut buf).expect("audio");
            let onset = (0..buf.len() / 2)
                .find(|i| buf[2 * i].abs() > 0.05)
                .unwrap_or_else(|| panic!("{}: beep {k} missing", case.name));
            let heard = (start + onset as i64) as f64 / 48_000.0;
            let off = heard - t;
            worst = worst.max(off.abs());
            assert!(
                off.abs() < half_frame,
                "{}: beep {k} at {t:.3} s is {:.2} ms off (half a frame is {:.2} ms)",
                case.name,
                off * 1000.0,
                half_frame * 1000.0
            );
        }
        report.push(format!(
            "{}: {} flashes over {MINUTES} min, worst offset {:.3} ms ({:.3} of a frame){}",
            case.name,
            flashes + 1,
            worst * 1000.0,
            worst * fps,
            if v.times.is_some() {
                ", variable frame rate"
            } else {
                ""
            }
        ));
    }
    for r in &report {
        println!("{r}");
    }
}
