// SPDX-License-Identifier: GPL-3.0-only
//! Audio decoding: formats, sample-exact placement, conversion to 48 kHz.

mod common;

use common::*;
use mish_media::client::OpenOptions;
use std::path::PathBuf;

/// Beeps of 1 kHz, 50 ms long, start at these times.
const BEEPS: [f64; 3] = [0.5, 1.0 + 1.0 / 3.0, 2.25];

fn beeps_expr() -> String {
    let terms: Vec<String> = BEEPS
        .iter()
        .map(|t| format!("between(t\\,{t:.9}\\,{:.9})", t + 0.05))
        .collect();
    format!("0.5*({})*sin(2*PI*1000*t)", terms.join("+"))
}

fn make(name: &str, rate: u32, channels: &str, args: &[&str]) -> PathBuf {
    let out = dir("media-audio").join(name);
    if !out.is_file() {
        let mut a = s(&["-f", "lavfi", "-i"]);
        a.push(format!(
            "aevalsrc='{}|{}':s={rate}:d=3,aformat=channel_layouts={channels}",
            beeps_expr(),
            beeps_expr()
        ));
        a.extend(s(args));
        a.push(out.to_string_lossy().into_owned());
        ffmpeg(&a);
    }
    out
}

/// First sample at or after `from` whose envelope passes 0.1.
fn onset(buf: &[f32], from: usize) -> Option<usize> {
    (from..buf.len() / 2).find(|i| buf[2 * i].abs() > 0.1)
}

#[test]
fn formats_decode_with_beeps_in_place() {
    if !have_ffmpeg() {
        return;
    }
    let enc = encoders();
    let opus = if has_encoder(&enc, "libopus") {
        "libopus"
    } else {
        "opus"
    };
    // (file, tolerance in ms). Lossless files are exact; the detector itself needs up to
    // two samples (0.04 ms) to see a beep that starts at phase 0.
    let files = vec![
        (
            make("s16.wav", 48_000, "stereo", &["-c:a", "pcm_s16le"]),
            0.1,
        ),
        (
            make("s24_96k.wav", 96_000, "stereo", &["-c:a", "pcm_s24le"]),
            0.1,
        ),
        (
            make("mono_44k.aiff", 44_100, "mono", &["-c:a", "pcm_s24be"]),
            0.1,
        ),
        (make("flac.flac", 48_000, "stereo", &["-c:a", "flac"]), 0.06),
        (
            make(
                "lame.mp3",
                44_100,
                "stereo",
                &["-c:a", "libmp3lame", "-b:a", "192k"],
            ),
            3.0,
        ),
        (
            make(
                "aac.m4a",
                48_000,
                "stereo",
                &["-c:a", "aac", "-b:a", "192k"],
            ),
            3.0,
        ),
        (
            make(
                "aac_44k.mp4",
                44_100,
                "stereo",
                &["-c:a", "aac", "-b:a", "128k"],
            ),
            3.0,
        ),
        (
            make(
                "opus.ogg",
                48_000,
                "stereo",
                &["-c:a", opus, "-b:a", "128k"],
            ),
            3.0,
        ),
        (
            make(
                "opus.webm",
                48_000,
                "stereo",
                &["-c:a", opus, "-b:a", "128k"],
            ),
            3.0,
        ),
        (
            make("surround.wav", 48_000, "5.1", &["-c:a", "pcm_s16le"]),
            0.1,
        ),
    ];
    let mut c = client();
    for (f, tol_ms) in &files {
        let (h, info) = c.open(f, OpenOptions::default()).expect("open");
        let a = info.audio.clone().expect("audio");
        assert!(
            (a.duration - 3.0).abs() < 0.05,
            "{}: duration {}",
            f.display(),
            a.duration
        );
        // Whole file at 48 kHz in uneven pieces, as playback would read it.
        let mut buf = vec![0.0f32; 2 * 48_000 * 3];
        let mut pos = 0usize;
        for piece in [1000usize, 4096, 333, 48_000, 17_777].iter().cycle() {
            if pos >= buf.len() / 2 {
                break;
            }
            let n = (*piece).min(buf.len() / 2 - pos);
            c.audio(h, pos as i64, 48_000, &mut buf[2 * pos..2 * (pos + n)])
                .expect("audio");
            pos += n;
        }
        let mut worst: f64 = 0.0;
        for t in BEEPS {
            let from = ((t - 0.1) * 48_000.0) as usize;
            let got = onset(&buf, from).expect("beep found") as f64 / 48_000.0;
            worst = worst.max((got - t).abs() * 1000.0);
        }
        println!(
            "{}: {} {} Hz, beeps off by at most {worst:.3} ms",
            f.display(),
            a.codec,
            a.sample_rate
        );
        assert!(worst <= *tol_ms, "{}: {worst} ms", f.display());
        // Random access gives the same samples as reading in order.
        let mut again = vec![0.0f32; 2 * 2000];
        c.audio(h, 63_000, 48_000, &mut again).expect("seek");
        let same = again
            .iter()
            .zip(&buf[2 * 63_000..2 * 65_000])
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        assert!(
            same < 1e-4,
            "{}: random access differs by {same}",
            f.display()
        );
    }
}

#[test]
fn lossless_audio_matches_reference_ffmpeg() {
    if !have_ffmpeg() {
        return;
    }
    let f = make("ref.flac", 48_000, "stereo", &["-c:a", "flac"]);
    let mut c = client();
    let (h, _) = c.open(&f, OpenOptions::default()).expect("open");
    let mut ours = vec![0.0f32; 2 * 48_000 * 3];
    c.audio(h, 0, 48_000, &mut ours).expect("audio");
    let mut a = s(&["-i"]);
    a.push(f.to_string_lossy().into_owned());
    a.extend(s(&["-f", "f32le", "-"]));
    let raw = ffmpeg_out(&a);
    let reference: Vec<f32> = raw
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    assert_eq!(reference.len(), ours.len());
    assert_eq!(reference, ours);
}

/// A continuous 440 Hz tone, 3 s.
fn tone(name: &str, rate: u32, args: &[&str]) -> PathBuf {
    let out = dir("media-audio").join(name);
    if !out.is_file() {
        let mut a = s(&["-f", "lavfi", "-i"]);
        a.push(format!(
            "aevalsrc='0.5*sin(2*PI*440*t)|0.5*sin(2*PI*440*t)':s={rate}:d=3"
        ));
        a.extend(s(args));
        a.push(out.to_string_lossy().into_owned());
        ffmpeg(&a);
    }
    out
}

/// Matroska and WebM stamp audio blocks to the millisecond, coarser than a sample. The
/// blocks must still join without gaps or overlaps: a lossless file decodes exactly as
/// the reference does, and lossy ones have no jumps a 440 Hz tone cannot make.
#[test]
fn matroska_audio_is_continuous() {
    if !have_ffmpeg() {
        return;
    }
    let mut c = client();
    // Lossless: exact against the reference decoder, read in uneven pieces.
    let f = tone("tone_flac.mkv", 48_000, &["-c:a", "flac"]);
    let (h, _) = c.open(&f, OpenOptions::default()).expect("open");
    let mut ours = vec![0.0f32; 2 * 48_000 * 3];
    let mut pos = 0usize;
    for piece in [1000usize, 4096, 333, 48_000, 17_777].iter().cycle() {
        if pos >= ours.len() / 2 {
            break;
        }
        let n = (*piece).min(ours.len() / 2 - pos);
        c.audio(h, pos as i64, 48_000, &mut ours[2 * pos..2 * (pos + n)])
            .expect("audio");
        pos += n;
    }
    let mut a = s(&["-i"]);
    a.push(f.to_string_lossy().into_owned());
    a.extend(s(&["-f", "f32le", "-"]));
    let reference: Vec<f32> = ffmpeg_out(&a)
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]]))
        .collect();
    let n = reference.len().min(ours.len());
    let worst = ours[..n]
        .iter()
        .zip(&reference[..n])
        .map(|(x, y)| (x - y).abs())
        .fold(0.0, f32::max);
    assert_eq!(
        worst, 0.0,
        "FLAC in Matroska differs from ffmpeg by {worst}"
    );

    // Lossy codecs, native and resampled (44.1 kHz read at 48 kHz).
    let enc = encoders();
    let mut lossy = vec![
        tone("tone_aac.mkv", 48_000, &["-c:a", "aac", "-b:a", "192k"]),
        tone("tone_aac_44k.mkv", 44_100, &["-c:a", "aac", "-b:a", "192k"]),
    ];
    if has_encoder(&enc, "libmp3lame") {
        lossy.push(tone("tone_mp3.mkv", 44_100, &["-c:a", "libmp3lame"]));
    }
    if has_encoder(&enc, "libvorbis") {
        lossy.push(tone("tone_vorbis.webm", 48_000, &["-c:a", "libvorbis"]));
    } else if has_encoder(&enc, "vorbis") {
        lossy.push(tone(
            "tone_vorbis.webm",
            48_000,
            &["-c:a", "vorbis", "-strict", "-2", "-ac", "2"],
        ));
    }
    for f in lossy {
        let (h, _) = c.open(&f, OpenOptions::default()).expect("open");
        let mut buf = vec![0.0f32; 2 * 48_000 * 3];
        let mut pos = 0usize;
        for piece in [1024usize, 4800, 700, 24_000].iter().cycle() {
            if pos >= buf.len() / 2 {
                break;
            }
            let n = (*piece).min(buf.len() / 2 - pos);
            c.audio(h, pos as i64, 48_000, &mut buf[2 * pos..2 * (pos + n)])
                .expect("audio");
            pos += n;
        }
        // Skip the codec's fade-in at the very start and the end.
        let left: Vec<f32> = buf.iter().step_by(2).copied().collect();
        let (from, to) = (4800, left.len() - 4800);
        let jump = left[from..to]
            .windows(2)
            .map(|w| (w[1] - w[0]).abs())
            .fold(0.0, f32::max);
        // A 440 Hz tone of amplitude 0.5 moves at most 0.029 per sample at 48 kHz.
        // Random access lands every sample where reading in order put it.
        let mut again = vec![0.0f32; 2 * 2000];
        c.audio(h, 63_000, 48_000, &mut again).expect("seek");
        let same = again
            .iter()
            .zip(&buf[2 * 63_000..2 * 65_000])
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        println!(
            "{}: largest step {jump:.4}, random access differs by {same:.6}",
            f.display()
        );
        assert!(
            jump < 0.06,
            "{}: step of {jump} between samples",
            f.display()
        );
        assert!(
            same < 1e-4,
            "{}: random access differs by {same}",
            f.display()
        );
    }
}

/// A damaged file whose sound goes on ten hours later. The gap was kept as samples once:
/// 14 GB of them.
#[test]
fn a_jump_in_time_is_silence_and_takes_no_memory() {
    if !have_ffmpeg() {
        return;
    }
    const RATE: i64 = 48_000;
    let jump = 10 * 3600 * RATE;
    let file = dir("media-audio").join("jump.mka");
    let mut a = s(&["-f", "lavfi", "-i", "aevalsrc=0.5|0.5:s=48000:d=2"]);
    // Matroska counts milliseconds, and the filter does so too.
    a.extend(s(&["-c:a", "pcm_s16le", "-bsf:a"]));
    a.push(format!("setts=ts=TS+if(gte(TS*TB\\,1)\\,{jump}\\,0)"));
    a.push(file.to_string_lossy().into_owned());
    ffmpeg(&a);
    let mut c = client();
    let (h, _) = c.open(&file, OpenOptions::default()).expect("open");
    let mut read = |from: i64| {
        let mut out = vec![9.0; 2 * RATE as usize / 2];
        c.audio(h, from, RATE as u32, &mut out).expect("sound");
        let loud = |v: &f32| (v - 0.5).abs() < 0.01;
        let quiet = |v: &f32| *v == 0.0;
        (
            out.iter().filter(|v| loud(v)).count(),
            out.iter().filter(|v| quiet(v)).count(),
        )
    };
    let all = RATE as usize;
    assert_eq!(read(0), (all, 0));
    // Over the edge, inside, and where it goes on.
    let (loud, quiet) = read(3 * RATE / 4);
    assert!(
        loud + quiet == all && loud > all / 3 && quiet > all / 3,
        "{loud} {quiet}"
    );
    assert_eq!(read(2 * RATE), (0, all));
    assert_eq!(read(jump / 2), (0, all));
    assert_eq!(read(jump + 5 * RATE / 4), (all, 0));
    assert_eq!(read(0), (all, 0));
    for edge in [i64::MIN, i64::MAX] {
        assert_eq!(read(edge), (0, all));
    }
}
