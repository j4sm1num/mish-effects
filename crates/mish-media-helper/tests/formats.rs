// SPDX-License-Identifier: GPL-3.0-only
//! Every format a movie is written in: a test chart goes in, and FFmpeg's own tools and the
//! helper itself say what came out.

mod common;

use common::*;
use mish_media::client::{HelperCommand, MediaClient, MediaError, OpenOptions};
use mish_media::frame::to_rgba;
use mish_media::proto::{
    AudioCodec, AudioEncode, EncodeSettings, ErrorKind, VideoCodec, VideoEncode, WRITES,
};
use std::path::{Path, PathBuf};
use std::process::Command;

const W: usize = 384;
const H: usize = 288;
/// Side of a patch: six by four of them, and a row below with something that moves.
const PATCH: usize = 64;
const FRAMES: usize = 12;

/// The patches of a colour chart in sRGB: skin, sky, leaves, strong colours and greys.
const CHART: [[u8; 3]; 24] = [
    [115, 82, 68],
    [194, 150, 130],
    [98, 122, 157],
    [87, 108, 67],
    [133, 128, 177],
    [103, 189, 170],
    [214, 126, 44],
    [80, 91, 166],
    [193, 90, 99],
    [94, 60, 108],
    [157, 188, 64],
    [224, 163, 46],
    [56, 61, 150],
    [70, 148, 73],
    [175, 54, 60],
    [231, 199, 31],
    [187, 86, 149],
    [8, 133, 161],
    [243, 243, 242],
    [200, 200, 200],
    [160, 160, 160],
    [122, 122, 121],
    [85, 85, 85],
    [52, 52, 52],
];

/// How opaque a patch is when the format can say so.
fn alpha(codec: VideoCodec, patch: usize) -> u8 {
    match patch {
        _ if !codec.alpha() => 255,
        20 if codec != VideoCodec::Gif => 128,
        21 => 0,
        _ => 255,
    }
}

fn frame(codec: VideoCodec, n: usize) -> Vec<u16> {
    let mut out = Vec::with_capacity(W * H * 4);
    for y in 0..H {
        for x in 0..W {
            let (c, a) = match y / PATCH * 6 + x / PATCH {
                p if p < 24 => (CHART[p], alpha(codec, p)),
                _ if x / 32 == n => ([235; 3], 255),
                _ => ([20; 3], 255),
            };
            out.extend(c.map(|v| u16::from(v) * 257));
            out.push(u16::from(a) * 257);
        }
    }
    out
}

fn writer() -> MediaClient {
    let mut cmd = HelperCommand::new(env!("CARGO_BIN_EXE_mish-media-helper"));
    cmd.args.push(WRITES.into());
    MediaClient::with_command(cmd)
}

fn settings(codec: VideoCodec, rate: u32, hardware: bool) -> EncodeSettings {
    EncodeSettings {
        video: Some(VideoEncode {
            codec,
            width: W as u32,
            height: H as u32,
            rate: [rate, 1],
            pixel_aspect: [1, 1],
            // Enough for a chart: how well an encoder does with less is its own affair.
            bit_rate: Some(8_000_000),
            hardware,
        }),
        audio: None,
    }
}

/// Writes the chart, and says which encoder did it.
fn write(out: &Path, codec: VideoCodec, rate: u32, hardware: bool) -> String {
    write_part(out, codec, rate, hardware, 0..FRAMES)
}

fn write_part(
    out: &Path,
    codec: VideoCodec,
    rate: u32,
    hardware: bool,
    frames: std::ops::Range<usize>,
) -> String {
    let mut c = writer();
    let set = settings(codec, rate, hardware);
    let e = c
        .encode_start(out, set)
        .unwrap_or_else(|e| panic!("{codec:?}: {e}"));
    let name = e.video.clone().expect("an encoder");
    for n in frames {
        c.encode_video(&e, W as u32, H as u32, &frame(codec, n))
            .unwrap_or_else(|e| panic!("{codec:?} with {name}: {e}"));
    }
    c.encode_finish(e)
        .unwrap_or_else(|e| panic!("{codec:?} with {name}: {e}"));
    name
}

/// What `ffprobe` says of the picture, by name.
fn probe(file: &Path, what: &str) -> String {
    let o = Command::new("ffprobe")
        .args(["-v", "error", "-count_frames", "-select_streams", "v:0"])
        .args(["-show_entries", &format!("stream={what}")])
        .args(["-of", "default=nw=1:nk=1"])
        .arg(file)
        .output()
        .expect("ffprobe");
    let said = String::from_utf8_lossy(&o.stderr).into_owned();
    assert!(o.status.success() && said.is_empty(), "{file:?}: {said}");
    String::from_utf8_lossy(&o.stdout).trim().replace('\r', "")
}

fn middle(px: &[[f32; 4]], patch: usize) -> [f32; 4] {
    let (x0, y0) = (patch % 6 * PATCH, patch / 6 * PATCH);
    let mut sum = [0.0; 4];
    for y in y0 + 16..y0 + 48 {
        for x in x0 + 16..x0 + 48 {
            (0..4).for_each(|k| sum[k] += px[y * W + x][k]);
        }
    }
    sum.map(|v| v / 1024.0)
}

/// The patches have their colours, and the picture is the one of its number.
fn check(px: &[[f32; 4]], codec: VideoCodec, n: usize, most: f32, who: &str) {
    assert_eq!(px.len(), W * H, "{who}");
    let mut worst = 0.0f32;
    for (p, want) in CHART.iter().enumerate() {
        let (got, a) = (middle(px, p), f32::from(alpha(codec, p)));
        worst = worst.max((got[3] - a).abs());
        // Of what is not there nobody asks for the colour.
        if a > 0.0 {
            (0..3).for_each(|k| worst = worst.max((got[k] - f32::from(want[k])).abs()));
        }
    }
    println!("{codec:?}, {who}: {worst:.2} of 255");
    assert!(worst <= most, "{codec:?}, {who}: a patch is {worst} off");
    let bright = |i: usize| px[(4 * PATCH + 16) * W + i * 32 + 16][1] > 128.0;
    let lit: Vec<usize> = (0..12).filter(|i| bright(*i)).collect();
    assert_eq!(lit, [n], "{codec:?}, {who}: which frame it is");
}

fn eights(raw: &[u8]) -> Vec<[f32; 4]> {
    let one = |p: &[u8]| std::array::from_fn(|k| f32::from(p[k]));
    raw.chunks_exact(4).map(one).collect()
}

fn path(name: &str) -> PathBuf {
    let out = dir("media-formats").join(name);
    let _ = std::fs::remove_file(&out);
    out
}

/// The name, the codec and the layout that `ffprobe` finds, and how far a colour may be off.
fn expected(codec: VideoCodec) -> (&'static str, &'static str, &'static str, f32) {
    use VideoCodec::*;
    match codec {
        H264 => ("mp4", "h264", "yuv420p", 2.5),
        Hevc => ("mp4", "hevc", "yuv420p", 2.5),
        HevcTen => ("mp4", "hevc", "yuv420p10le", 2.0),
        Av1 => ("mp4", "av1", "yuv420p10le", 2.0),
        Vp9 => ("webm", "vp9", "yuv420p", 2.5),
        ProResProxy | ProResLt | ProRes422 | ProRes422Hq => ("mov", "prores", "yuv422p10le", 1.5),
        ProRes4444 | ProRes4444Xq => ("mov", "prores", "yuva444p12le", 1.5),
        DnxhrLb | DnxhrSq | DnxhrHq => ("mov", "dnxhd", "yuv422p", 2.0),
        DnxhrHqx => ("mov", "dnxhd", "yuv422p10le", 1.5),
        Dnxhr444 => ("mov", "dnxhd", "yuv444p10le", 1.5),
        Gif => ("gif", "gif", "bgra", 0.01),
        Apng => ("apng", "apng", "rgba", 0.01),
        Webp => ("webp", "webp_anim", "argb", 2.5),
    }
}

fn round_trip(codec: VideoCodec, hardware: bool) {
    let (ext, name, layout, most) = expected(codec);
    let out = path(&format!("{codec:?}-{hardware}.{ext}"));
    let rate = 25;
    let with = write(&out, codec, rate, hardware);
    println!("{codec:?} with {with}");
    assert_eq!(probe(&out, "codec_name"), name, "{codec:?}");
    let pix = probe(&out, "pix_fmt");
    assert!(pix == layout, "{codec:?}: {pix}");
    assert_eq!(
        probe(&out, "nb_read_frames"),
        FRAMES.to_string(),
        "{codec:?}"
    );
    assert_eq!(probe(&out, "r_frame_rate"), "25/1", "{codec:?}");

    // Another decoder than the one that reads only brightness and colour.
    let mut a = Vec::new();
    if codec == VideoCodec::Vp9 {
        a.extend(s(&["-c:v", "libvpx-vp9"]));
    }
    a.push("-i".into());
    a.push(out.to_string_lossy().into_owned());
    a.extend(s(&[
        "-vf",
        "select=eq(n\\,7)",
        "-sws_flags",
        "accurate_rnd+full_chroma_int",
        "-frames:v",
        "1",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgba",
        "-",
    ]));
    check(&eights(&ffmpeg_out(&a)), codec, 7, most, "ffmpeg");

    let mut c = client();
    let how = OpenOptions {
        sequence: None,
        hardware: false,
    };
    let (h, info) = c
        .open(&out, how)
        .unwrap_or_else(|e| panic!("{codec:?}: {e}"));
    let v = info.video.expect("a picture");
    assert_eq!(v.frames, FRAMES as u64, "{codec:?}");
    assert_eq!(v.alpha, codec.alpha(), "{codec:?}");
    let mut px = vec![0.0; W * H * 4];
    c.video(h, 7, |d, bytes| to_rgba(d, bytes, &mut px))
        .expect("a frame")
        .expect("colours");
    let one = |p: &[f32]| std::array::from_fn(|k| p[k] * 255.0);
    let px: Vec<[f32; 4]> = px.chunks_exact(4).map(one).collect();
    check(&px, codec, 7, most, "the helper");
}

/// The formats that this FFmpeg writes. Those of the build that the program is tested with are
/// all there, but for WebP in one of them.
fn there() -> Vec<VideoCodec> {
    let all = writer().formats().expect("formats");
    for c in VideoCodec::ALL {
        let may_lack = matches!(c, VideoCodec::Webp | VideoCodec::Vp9);
        assert!(all.contains(&c) || may_lack, "{c:?} cannot be written");
    }
    all
}

#[test]
fn a_chart_survives_every_format() {
    if !have_ffmpeg() {
        return;
    }
    for codec in there() {
        round_trip(codec, false);
    }
}

/// With what the graphics card has, or the processor in its place.
#[test]
fn a_chart_survives_the_graphics_card() {
    if !have_ffmpeg() {
        return;
    }
    for codec in [
        VideoCodec::H264,
        VideoCodec::Hevc,
        VideoCodec::HevcTen,
        VideoCodec::Av1,
    ] {
        round_trip(codec, true);
    }
}

/// The moments of the pictures, in the order of the file, and what they decode to.
fn pictures(file: &Path) -> (Vec<String>, Vec<String>) {
    let o = Command::new("ffprobe")
        .args(["-v", "error", "-select_streams", "v:0", "-show_entries"])
        .args(["packet=pts_time,dts_time,duration_time", "-of", "csv=p=0"])
        .arg(file)
        .output()
        .expect("ffprobe");
    let times = String::from_utf8_lossy(&o.stdout).into_owned();
    let mut a = s(&["-i"]);
    a.push(file.to_string_lossy().into_owned());
    a.extend(s(&["-map", "0:v", "-fps_mode", "passthrough"]));
    a.extend(s(&["-f", "framemd5", "-"]));
    let sums = String::from_utf8(ffmpeg_out(&a)).expect("text");
    let sums = sums.lines().filter(|l| !l.starts_with('#'));
    let sum = |l: &str| l.rsplit(',').next().unwrap_or("").trim().to_owned();
    let lines = |t: &str| t.lines().map(|l| l.trim().to_owned()).collect();
    (lines(&times), sums.map(sum).collect())
}

/// What a render that was stopped in the middle relies on: pieces that were written by encoders
/// of their own become one movie, the pictures as they are in the pieces and each at its time.
fn pieces_become_one_movie(codec: VideoCodec, hardware: bool) {
    // Not a whole number of milliseconds, which is what WebM counts.
    let rate = 30;
    let (ext, name, layout, _) = expected(codec);
    let called = |n: &str| path(&format!("join-{codec:?}-{hardware}-{n}.{ext}"));
    let whole = called("whole");
    let with = write(&whole, codec, rate, hardware);
    let pieces: Vec<PathBuf> = [0..5, 5..10, 10..FRAMES]
        .into_iter()
        .enumerate()
        .map(|(n, part)| {
            let out = called(&n.to_string());
            write_part(&out, codec, rate, hardware, part);
            out
        })
        .collect();
    let joined = called("joined");
    let sound = match ext {
        "mp4" => AudioCodec::Aac,
        "mov" => AudioCodec::Pcm24,
        _ => AudioCodec::Opus,
    };
    let audio = Some(AudioEncode {
        codec: sound,
        rate: 48_000,
    });
    let mut c = writer();
    let e = c
        .join_start(&joined, &pieces[0], [rate, 1], audio)
        .unwrap_or_else(|e| panic!("{codec:?}: {e}"));
    for (p, frames) in pieces.iter().zip([5, 5, 2]) {
        c.encode_audio(&e, &vec![0.1; frames * 1600 * 2])
            .expect("sound");
        c.join_piece(&e, p)
            .unwrap_or_else(|e| panic!("{codec:?} with {with}: {e}"));
    }
    c.encode_finish(e)
        .unwrap_or_else(|e| panic!("{codec:?} with {with}: {e}"));

    let who = format!("{codec:?} with {with}");
    let (times, sums) = pictures(&joined);
    let (want, _) = pictures(&whole);
    assert_eq!(times.len(), FRAMES, "{who}");
    // In what order an encoder keeps its pictures is its own affair, and may be another
    // at a seam: when they are shown is not.
    let shown = |all: &[String]| {
        let first = |l: &String| l.split(',').next().unwrap_or("").to_owned();
        let mut all: Vec<String> = all.iter().map(first).collect();
        all.sort();
        all
    };
    assert_eq!(shown(&times), shown(&want), "{who}");
    let own: Vec<String> = pieces.iter().flat_map(|p| pictures(p).1).collect();
    assert_eq!(sums, own, "{who}: the pictures of the pieces");
    for what in ["codec_name", "codec_tag_string", "pix_fmt", "r_frame_rate"] {
        assert_eq!(probe(&joined, what), probe(&whole, what), "{who}: {what}");
    }
    for what in ["sample_aspect_ratio", "color_space", "color_range"] {
        assert_eq!(probe(&joined, what), probe(&whole, what), "{who}: {what}");
    }
    assert_eq!(probe(&joined, "codec_name"), name, "{who}");
    assert_eq!(probe(&joined, "pix_fmt"), layout, "{who}");
    let (_, info) = client()
        .open(
            &joined,
            OpenOptions {
                sequence: None,
                hardware: false,
            },
        )
        .expect("opens");
    let v = info.video.expect("pictures");
    assert_eq!((v.frames, v.alpha), (FRAMES as u64, codec.alpha()), "{who}");
    let sound = info.audio.expect("sound");
    assert!((sound.duration - 0.4).abs() < 0.03, "{who}: {sound:?}");
    println!("{who}");
}

#[test]
fn pieces_of_the_processor_become_one_movie() {
    if !have_ffmpeg() {
        return;
    }
    for codec in there().into_iter().filter(|c| !c.is_picture()) {
        pieces_become_one_movie(codec, false);
    }
}

#[test]
fn pieces_of_the_graphics_card_become_one_movie() {
    if !have_ffmpeg() {
        return;
    }
    for codec in [
        VideoCodec::H264,
        VideoCodec::Hevc,
        VideoCodec::HevcTen,
        VideoCodec::Av1,
    ] {
        pieces_become_one_movie(codec, true);
    }
}

/// A piece of another encoder would not decode, so it is refused.
#[test]
fn a_piece_of_something_else_is_refused() {
    if !have_ffmpeg() {
        return;
    }
    let (a, b) = (path("piece-a.mp4"), path("piece-b.mp4"));
    write(&a, VideoCodec::H264, 25, false);
    write(&b, VideoCodec::Hevc, 25, false);
    let mut c = writer();
    let e = c.join_start(&path("piece-all.mp4"), &a, [25, 1], None);
    let e = e.expect("start");
    c.join_piece(&e, &a).expect("its own");
    assert!(c.join_piece(&e, &b).is_err());
    assert!(c.join_piece(&e, &path("piece-none.mp4")).is_err());
}

/// A GIF has no moments between hundredths of a second, and nothing shows one of them as such.
#[test]
fn a_fast_gif_leaves_frames_out_and_keeps_its_time() {
    if !have_ffmpeg() {
        return;
    }
    let out = path("fast.gif");
    write(&out, VideoCodec::Gif, 60, false);
    let o = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-show_entries",
            "packet=pts_time,duration_time",
        ])
        .args(["-of", "csv=p=0"])
        .arg(&out)
        .output()
        .expect("ffprobe");
    let said = String::from_utf8_lossy(&o.stdout).into_owned();
    let all: Vec<[f64; 2]> = said
        .lines()
        .map(|l| {
            let mut v = l.split(',').map(|v| v.parse().expect("a time"));
            [v.next().expect("when"), v.next().expect("how long")]
        })
        .collect();
    assert!(all.iter().all(|[_, d]| *d > 0.0199), "{all:?}");
    let [at, d] = all[all.len() - 1];
    assert!((at + d - 0.2).abs() < 0.021, "{all:?}");
}

#[test]
fn a_format_is_refused_in_files_that_cannot_have_it() {
    let refused = |name: &str, codec, audio: Option<AudioCodec>| {
        let set = EncodeSettings {
            audio: audio.map(|codec| AudioEncode {
                codec,
                rate: 48_000,
            }),
            ..settings(codec, 25, false)
        };
        let out = path(name);
        assert!(writer().encode_start(&out, set).is_err(), "{name}");
        assert!(!out.exists(), "{name}");
    };
    refused("no.mp4", VideoCodec::Vp9, None);
    refused("no.mp4", VideoCodec::DnxhrHq, None);
    refused("no.mov", VideoCodec::Gif, None);
    refused("no.gif", VideoCodec::Gif, Some(AudioCodec::Pcm16));
    refused("no.webm", VideoCodec::Av1, Some(AudioCodec::Aac));
    refused("no.mov", VideoCodec::H264, Some(AudioCodec::Opus));
}

/// A driver that takes the helper down costs the graphics card and not the export.
#[cfg(debug_assertions)]
#[test]
fn an_encoder_that_crashes_is_done_without() {
    if !have_ffmpeg() {
        return;
    }
    let mut cmd = HelperCommand::new(env!("CARGO_BIN_EXE_mish-media-helper"));
    cmd.args.push(WRITES.into());
    cmd.env
        .push(("MISH_MEDIA_HELPER_CRASH_ON_HARDWARE".into(), "1".into()));
    let mut c = MediaClient::with_command(cmd);
    let out = path("crash.mp4");
    let e = c.encode_start(&out, settings(VideoCodec::H264, 25, true));
    let e = e.expect("the processor does it");
    assert!(e.video.as_deref().is_some_and(|v| v.starts_with("lib")));
    c.encode_finish(e).expect("finish");
    assert_eq!(c.restarts(), 1);
}

/// Whoever draws has to know whether another encoder would help: not with a file that cannot be
/// written.
#[cfg(debug_assertions)]
#[test]
fn an_encoder_that_fails_in_the_middle_is_told_from_a_file_that_does() {
    if !have_ffmpeg() {
        return;
    }
    let list = path("failing-card.txt");
    std::fs::write(&list, "3\n").expect("written");
    let mut cmd = HelperCommand::new(env!("CARGO_BIN_EXE_mish-media-helper"));
    cmd.args.push(WRITES.into());
    let list = list.to_string_lossy().into_owned();
    cmd.env
        .push(("MISH_MEDIA_HELPER_FAILING_CARD".into(), list));
    let mut c = MediaClient::with_command(cmd);
    let out = path("failing-card.mp4");
    let e = c.encode_start(&out, settings(VideoCodec::H264, 25, true));
    let e = e.expect("it opens");
    assert_eq!(e.video.as_deref(), Some("failing_card"));
    let (w, h) = (W as u32, H as u32);
    let mut send = |n| c.encode_video(&e, w, h, &frame(VideoCodec::H264, n));
    send(0).expect("the first");
    send(1).expect("the second");
    let why = send(2).expect_err("the third");
    let MediaError::Helper { kind, .. } = &why else {
        panic!("{why}");
    };
    assert_eq!(*kind, ErrorKind::Encoder);
    assert!(why.may_be_a_driver());

    let nowhere = path("no-such-folder").join("a.mp4");
    let why = writer().encode_start(&nowhere, settings(VideoCodec::H264, 25, false));
    let why = why.expect_err("there is no such folder");
    assert!(!why.may_be_a_driver(), "{why}");
}
