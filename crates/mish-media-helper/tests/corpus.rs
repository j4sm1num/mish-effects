// SPDX-License-Identifier: GPL-3.0-only
//! Decoding against the reference `ffmpeg` on a corpus of generated files.
//!
//! The corpus covers the codecs, containers and image formats of the media phase: H.264,
//! HEVC, AV1, VP9, VP8, ProRes, DNxHR/DNxHD, MJPEG, MPEG-2 in mp4, mov, mkv, webm, mxf
//! and MPEG-TS, plus PNG, JPEG, TIFF, DPX and EXR sequences and stills, constant and
//! variable frame rates, interlaced, rotated and anamorphic video.
//!
//! For every file the first and last frames, then 100 random frames across the corpus,
//! are decoded through the helper in random order (so seeks go both ways) and compared
//! byte for byte with the same frame printed by `ffmpeg` in the same pixel format. The
//! frame count is checked against `ffprobe -count_frames`.

mod common;

use common::*;
use mish_media::client::OpenOptions;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Spec {
    name: String,
    /// File name, or the pattern `name_%04d.ext` for sequences.
    file: String,
    frames: Option<u32>,
    steps: Vec<Vec<String>>,
}

fn src(size: &str, rate: &str, dur: &str) -> Vec<String> {
    vec![
        "-f".into(),
        "lavfi".into(),
        "-i".into(),
        format!("testsrc2=s={size}:r={rate}:d={dur}"),
    ]
}

fn alpha_src(size: &str, rate: &str, dur: &str, fmt: &str, amax: u32) -> Vec<String> {
    let geq = if fmt.starts_with("yuv") {
        format!("geq=lum='lum(X,Y)':cb='cb(X,Y)':cr='cr(X,Y)':a='mod(X*4+N*16,{amax})'")
    } else {
        format!("geq=r='r(X,Y)':g='g(X,Y)':b='b(X,Y)':a='mod(X*4+N*16,{amax})'")
    };
    vec![
        "-f".into(),
        "lavfi".into(),
        "-i".into(),
        format!("testsrc2=s={size}:r={rate}:d={dur},format={fmt},{geq}"),
    ]
}

fn specs(enc: &str) -> Vec<Spec> {
    let mut v = Vec::new();
    let mut add = |name: &str, file: &str, frames: Option<u32>, steps: Vec<Vec<String>>| {
        v.push(Spec {
            name: name.into(),
            file: file.into(),
            frames,
            steps,
        });
    };
    let one = |input: Vec<String>, args: &[&str]| {
        let mut a = input;
        a.extend(s(args));
        a.push("{out}".into());
        vec![a]
    };
    let sz = "160x120";
    let x264 = ["-c:v", "libx264", "-preset", "veryfast"];
    let cat = |a: &[&str], b: &[&str]| -> Vec<String> { s(a).into_iter().chain(s(b)).collect() };
    let one_s = |input: Vec<String>, args: Vec<String>| {
        let mut a = input;
        a.extend(args);
        a.push("{out}".into());
        vec![a]
    };

    // H.264
    add(
        "h264 mp4 B-frames",
        "h264.mp4",
        None,
        one_s(
            src(sz, "24", "2"),
            cat(&x264, &["-pix_fmt", "yuv420p", "-g", "24", "-bf", "3"]),
        ),
    );
    add(
        "h264 mov",
        "h264.mov",
        None,
        one_s(
            src(sz, "25", "2"),
            cat(&x264, &["-pix_fmt", "yuv420p", "-g", "20"]),
        ),
    );
    add(
        "h264 mkv",
        "h264.mkv",
        None,
        one_s(
            src(sz, "30", "2"),
            cat(&x264, &["-pix_fmt", "yuv420p", "-g", "30"]),
        ),
    );
    add(
        "h264 high10",
        "h264_10.mp4",
        None,
        one_s(
            src(sz, "24", "1.5"),
            cat(&x264, &["-pix_fmt", "yuv420p10le", "-g", "12"]),
        ),
    );
    add(
        "h264 4:2:2",
        "h264_422.mkv",
        None,
        one_s(
            src(sz, "24", "1.5"),
            cat(&x264, &["-pix_fmt", "yuv422p", "-g", "12"]),
        ),
    );
    add(
        "h264 4:4:4",
        "h264_444.mp4",
        None,
        one_s(
            src(sz, "24", "1.5"),
            cat(&x264, &["-pix_fmt", "yuv444p", "-g", "12"]),
        ),
    );
    add(
        "h264 intra",
        "h264_intra.mp4",
        None,
        one_s(
            src(sz, "24", "1"),
            cat(&x264, &["-pix_fmt", "yuv420p", "-g", "1"]),
        ),
    );
    add(
        "h264 one GOP",
        "h264_longgop.mp4",
        None,
        one_s(
            src(sz, "30", "4"),
            cat(
                &x264,
                &[
                    "-pix_fmt",
                    "yuv420p",
                    "-g",
                    "300",
                    "-bf",
                    "3",
                    "-x264-params",
                    "scenecut=0",
                ],
            ),
        ),
    );
    add(
        "h264 interlaced",
        "h264_tff.mp4",
        None,
        one_s(
            src(sz, "25", "1.5"),
            cat(
                &x264,
                &["-pix_fmt", "yuv420p", "-x264-params", "interlaced=1:tff=1"],
            ),
        ),
    );
    add(
        "h264 VFR",
        "h264_vfr.mp4",
        None,
        one_s(
            src(sz, "60", "2"),
            cat(
                &[
                    "-vf",
                    "select='not(eq(mod(n\\,5)\\,1))*not(eq(mod(n\\,7)\\,3))'",
                    "-fps_mode",
                    "passthrough",
                ],
                &cat(&x264, &["-pix_fmt", "yuv420p"])
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>(),
            ),
        ),
    );
    {
        let mut first = src(sz, "60", "2");
        first.extend(cat(
            &[
                "-vf",
                "select='not(eq(mod(n\\,4)\\,2))'",
                "-fps_mode",
                "passthrough",
                "-video_track_timescale",
                "600",
            ],
            &x264,
        ));
        first.extend(s(&["-pix_fmt", "yuv420p", "{tmp}"]));
        let second = s(&[
            "-display_rotation:v:0",
            "90",
            "-i",
            "{tmp}",
            "-c",
            "copy",
            "{out}",
        ]);
        add(
            "h264 phone VFR rotated",
            "h264_phone.mov",
            None,
            vec![first, second],
        );
    }
    add(
        "h264 29.97",
        "h264_2997.mp4",
        None,
        one_s(
            src(sz, "30000/1001", "2"),
            cat(&x264, &["-pix_fmt", "yuv420p", "-g", "15"]),
        ),
    );
    add(
        "h264 23.976",
        "h264_23976.mov",
        None,
        one_s(
            src(sz, "24000/1001", "2"),
            cat(&x264, &["-pix_fmt", "yuv420p", "-g", "12"]),
        ),
    );
    add(
        "h264 59.94 mkv",
        "h264_5994.mkv",
        None,
        one_s(
            src(sz, "60000/1001", "1.5"),
            cat(&x264, &["-pix_fmt", "yuv420p", "-g", "30"]),
        ),
    );
    add(
        "h264 MPEG-TS",
        "h264.ts",
        None,
        one_s(
            src(sz, "25", "2"),
            cat(&x264, &["-pix_fmt", "yuv420p", "-g", "25"]),
        ),
    );
    add(
        "h264 anamorphic odd size",
        "h264_odd.mp4",
        None,
        one_s(
            src("162x98", "24", "1"),
            cat(
                &["-vf", "setsar=4/3"],
                &cat(&x264, &["-pix_fmt", "yuv420p"])
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>(),
            ),
        ),
    );
    add(
        "h264 edit list offset",
        "h264_offset.mp4",
        None,
        one_s(
            src(sz, "24", "1"),
            cat(&x264, &["-pix_fmt", "yuv420p", "-output_ts_offset", "1.5"]),
        ),
    );

    // A recording cut in the middle of a group of pictures: the first pictures refer to
    // a keyframe (and parameter sets) that are not in the file, and never decode.
    {
        let mut first = src(sz, "24", "2");
        first.extend(cat(
            &x264,
            &["-pix_fmt", "yuv420p", "-g", "12", "-bf", "0", "{tmp}"],
        ));
        let second = s(&[
            "-i",
            "{tmp}",
            "-ss",
            "0.3",
            "-c",
            "copy",
            "-copyinkf",
            "-f",
            "mpegts",
            "{out}",
        ]);
        add(
            "h264 ts cut mid-GOP",
            "h264_cut.ts",
            None,
            vec![first, second],
        );
    }

    // HEVC
    let x265 = [
        "-c:v",
        "libx265",
        "-preset",
        "ultrafast",
        "-x265-params",
        "log-level=error",
    ];
    add(
        "hevc mp4",
        "hevc.mp4",
        None,
        one_s(
            src(sz, "24", "2"),
            cat(&x265, &["-pix_fmt", "yuv420p", "-tag:v", "hvc1"]),
        ),
    );
    add(
        "hevc main10",
        "hevc_10.mp4",
        None,
        one_s(
            src(sz, "24", "1.5"),
            cat(&x265, &["-pix_fmt", "yuv420p10le", "-tag:v", "hvc1"]),
        ),
    );
    add(
        "hevc 4:2:2 10-bit",
        "hevc_422.mkv",
        None,
        one_s(
            src(sz, "24", "1.5"),
            cat(&x265, &["-pix_fmt", "yuv422p10le"]),
        ),
    );
    add(
        "hevc 4:4:4",
        "hevc_444.mov",
        None,
        one_s(src(sz, "24", "1.5"), cat(&x265, &["-pix_fmt", "yuv444p"])),
    );
    // Starts at an open-GOP keyframe (CRA): the leading pictures that refer back past it
    // are dropped by the decoder.
    {
        let mut first = src(sz, "24", "3");
        first.extend(cat(
            &[
                "-c:v",
                "libx265",
                "-preset",
                "ultrafast",
                "-x265-params",
                "log-level=error:open-gop=1:keyint=12:min-keyint=12:bframes=3:scenecut=0",
            ],
            &["-pix_fmt", "yuv420p", "{tmp}"],
        ));
        let second = s(&["-ss", "1.1", "-i", "{tmp}", "-c", "copy", "{out}"]);
        add("hevc from a CRA", "hevc_cra.mkv", None, vec![first, second]);
    }
    add(
        "hevc VFR",
        "hevc_vfr.mov",
        None,
        one_s(
            src(sz, "60", "2"),
            cat(
                &[
                    "-vf",
                    "select='not(eq(mod(n\\,3)\\,1))'",
                    "-fps_mode",
                    "passthrough",
                    "-video_track_timescale",
                    "600",
                ],
                &cat(&x265, &["-pix_fmt", "yuv420p"])
                    .iter()
                    .map(String::as_str)
                    .collect::<Vec<_>>(),
            ),
        ),
    );
    add(
        "hevc HDR PQ",
        "hevc_pq.mp4",
        None,
        one_s(
            src(sz, "24", "1"),
            cat(
                &x265,
                &[
                    "-pix_fmt",
                    "yuv420p10le",
                    "-color_primaries",
                    "bt2020",
                    "-color_trc",
                    "smpte2084",
                    "-colorspace",
                    "bt2020nc",
                    "-tag:v",
                    "hvc1",
                ],
            ),
        ),
    );

    // AV1
    let av1: Vec<&str> = if has_encoder(enc, "libsvtav1") {
        vec!["-c:v", "libsvtav1", "-preset", "12"]
    } else if has_encoder(enc, "libaom-av1") {
        vec!["-c:v", "libaom-av1", "-cpu-used", "8", "-row-mt", "1"]
    } else {
        vec!["-c:v", "librav1e", "-speed", "10"]
    };
    add(
        "av1 mp4",
        "av1.mp4",
        None,
        one_s(
            src(sz, "24", "1.5"),
            cat(&av1, &["-pix_fmt", "yuv420p", "-g", "24"]),
        ),
    );
    add(
        "av1 10-bit mkv",
        "av1_10.mkv",
        None,
        one_s(
            src(sz, "24", "1.5"),
            cat(&av1, &["-pix_fmt", "yuv420p10le", "-g", "24"]),
        ),
    );
    add(
        "av1 webm",
        "av1.webm",
        None,
        one_s(
            src(sz, "30", "1.5"),
            cat(&av1, &["-pix_fmt", "yuv420p", "-g", "30"]),
        ),
    );

    // VP9, VP8
    let vp9 = [
        "-c:v",
        "libvpx-vp9",
        "-deadline",
        "realtime",
        "-cpu-used",
        "8",
        "-b:v",
        "500k",
    ];
    add(
        "vp9 webm",
        "vp9.webm",
        None,
        one_s(
            src(sz, "24", "1.5"),
            cat(&vp9, &["-pix_fmt", "yuv420p", "-g", "24"]),
        ),
    );
    add(
        "vp9 10-bit",
        "vp9_10.webm",
        None,
        one_s(
            src(sz, "24", "1.5"),
            cat(&vp9, &["-pix_fmt", "yuv420p10le"]),
        ),
    );
    add(
        "vp9 4:4:4 mkv",
        "vp9_444.mkv",
        None,
        one_s(src(sz, "24", "1.5"), cat(&vp9, &["-pix_fmt", "yuv444p"])),
    );
    add(
        "vp8 webm",
        "vp8.webm",
        None,
        one(
            src(sz, "24", "1.5"),
            &["-c:v", "libvpx", "-deadline", "realtime", "-b:v", "500k"],
        ),
    );

    // ProRes
    let pr = |p: &str| {
        vec![
            "-c:v".to_owned(),
            "prores_ks".to_owned(),
            "-profile:v".to_owned(),
            p.to_owned(),
        ]
    };
    for (name, file, prof) in [
        ("prores proxy", "prores_proxy.mov", "proxy"),
        ("prores lt", "prores_lt.mov", "lt"),
        ("prores 422", "prores_422.mov", "standard"),
        ("prores 422 hq", "prores_hq.mov", "hq"),
    ] {
        let mut a = src(sz, "24", "1");
        a.extend(pr(prof));
        a.push("{out}".into());
        add(name, file, None, vec![a]);
    }
    {
        let mut a = alpha_src(sz, "24", "1", "yuva444p10le", 1024);
        a.extend(pr("4444"));
        a.extend(s(&["-pix_fmt", "yuva444p10le", "{out}"]));
        add("prores 4444 alpha", "prores_4444a.mov", None, vec![a]);
        let mut b = src(sz, "24", "1");
        b.extend(pr("4444xq"));
        b.extend(s(&["-pix_fmt", "yuv444p10le", "{out}"]));
        add("prores 4444 xq", "prores_xq.mov", None, vec![b]);
    }

    // DNxHR / DNxHD
    let dnx = "256x144";
    add(
        "dnxhr lb mxf",
        "dnxhr_lb.mxf",
        None,
        one(
            src(dnx, "25", "0.6"),
            &[
                "-c:v",
                "dnxhd",
                "-profile:v",
                "dnxhr_lb",
                "-pix_fmt",
                "yuv422p",
            ],
        ),
    );
    add(
        "dnxhr sq mov",
        "dnxhr_sq.mov",
        None,
        one(
            src(dnx, "24", "0.6"),
            &[
                "-c:v",
                "dnxhd",
                "-profile:v",
                "dnxhr_sq",
                "-pix_fmt",
                "yuv422p",
            ],
        ),
    );
    add(
        "dnxhr hqx mxf",
        "dnxhr_hqx.mxf",
        None,
        one(
            src(dnx, "25", "0.6"),
            &[
                "-c:v",
                "dnxhd",
                "-profile:v",
                "dnxhr_hqx",
                "-pix_fmt",
                "yuv422p10le",
            ],
        ),
    );
    add(
        "dnxhr 444 mov",
        "dnxhr_444.mov",
        None,
        one(
            src(dnx, "24", "0.6"),
            &[
                "-c:v",
                "dnxhd",
                "-profile:v",
                "dnxhr_444",
                "-pix_fmt",
                "yuv444p10le",
            ],
        ),
    );
    add(
        "dnxhd 1080p mxf",
        "dnxhd.mxf",
        None,
        one(
            src("1920x1080", "24000/1001", "0.25"),
            &["-c:v", "dnxhd", "-b:v", "36M", "-pix_fmt", "yuv422p"],
        ),
    );

    // MJPEG, MPEG-2
    add(
        "mjpeg mov",
        "mjpeg.mov",
        None,
        one(
            src(sz, "24", "1"),
            &["-c:v", "mjpeg", "-pix_fmt", "yuvj420p", "-q:v", "3"],
        ),
    );
    add(
        "mjpeg 4:2:2 mkv",
        "mjpeg_422.mkv",
        None,
        one(
            src(sz, "24", "1"),
            &["-c:v", "mjpeg", "-pix_fmt", "yuvj422p", "-q:v", "3"],
        ),
    );
    add(
        "mpeg2 mxf",
        "mpeg2.mxf",
        None,
        one(
            src("352x288", "25", "1"),
            &[
                "-c:v",
                "mpeg2video",
                "-pix_fmt",
                "yuv420p",
                "-b:v",
                "4M",
                "-g",
                "12",
                "-bf",
                "2",
            ],
        ),
    );
    add(
        "mpeg2 interlaced mkv",
        "mpeg2_tff.mkv",
        None,
        one(
            src("352x288", "25", "1"),
            &[
                "-c:v",
                "mpeg2video",
                "-pix_fmt",
                "yuv420p",
                "-flags",
                "+ilme+ildct",
                "-vf",
                "setfield=tff",
                "-b:v",
                "4M",
            ],
        ),
    );

    // Image sequences (12 frames, numbered from 1).
    let seq = |input: Vec<String>, args: &[&str]| {
        let mut a = input;
        a.extend(s(args));
        a.extend(s(&["-start_number", "1", "{out}"]));
        vec![a]
    };
    let ss = "160x120";
    add(
        "png rgb",
        "png_rgb_%04d.png",
        Some(12),
        seq(src(ss, "12", "1"), &["-pix_fmt", "rgb24"]),
    );
    add(
        "png rgba",
        "png_rgba_%04d.png",
        Some(12),
        seq(alpha_src(ss, "12", "1", "rgba", 256), &["-pix_fmt", "rgba"]),
    );
    add(
        "png 16-bit",
        "png16_%04d.png",
        Some(12),
        seq(src(ss, "12", "1"), &["-pix_fmt", "rgba64be"]),
    );
    add(
        "png grey",
        "png_gray_%04d.png",
        Some(12),
        seq(src(ss, "12", "1"), &["-pix_fmt", "gray"]),
    );
    add(
        "png palette",
        "png_pal_%04d.png",
        Some(12),
        seq(
            src(ss, "12", "1"),
            &["-vf", "split[a][b];[a]palettegen[p];[b][p]paletteuse"],
        ),
    );
    add(
        "png grey alpha",
        "png_ya_%04d.png",
        Some(12),
        seq(alpha_src(ss, "12", "1", "rgba", 256), &["-pix_fmt", "ya8"]),
    );
    add(
        "jpeg 4:2:0",
        "jpeg_%04d.jpg",
        Some(12),
        seq(src(ss, "12", "1"), &["-pix_fmt", "yuvj420p", "-q:v", "2"]),
    );
    add(
        "jpeg 4:4:4",
        "jpeg444_%04d.jpg",
        Some(12),
        seq(src(ss, "12", "1"), &["-pix_fmt", "yuvj444p", "-q:v", "2"]),
    );
    add(
        "jpeg grey",
        "jpeg_gray_%04d.jpg",
        Some(12),
        seq(src(ss, "12", "1"), &["-pix_fmt", "gray", "-q:v", "2"]),
    );
    add(
        "tiff rgb",
        "tiff_%04d.tif",
        Some(12),
        seq(src(ss, "12", "1"), &["-pix_fmt", "rgb24"]),
    );
    add(
        "tiff 16-bit deflate",
        "tiff16_%04d.tif",
        Some(12),
        seq(
            alpha_src(ss, "12", "1", "rgba64le", 65536),
            &["-pix_fmt", "rgba64le", "-compression_algo", "deflate"],
        ),
    );
    add(
        "dpx 10-bit",
        "dpx10_%04d.dpx",
        Some(12),
        seq(src(ss, "12", "1"), &["-pix_fmt", "gbrp10le"]),
    );
    add(
        "dpx 16-bit",
        "dpx16_%04d.dpx",
        Some(12),
        seq(src(ss, "12", "1"), &["-pix_fmt", "rgb48le"]),
    );
    add(
        "exr half",
        "exr_half_%04d.exr",
        Some(12),
        seq(
            src(ss, "12", "1"),
            &["-c:v", "exr", "-format", "half", "-pix_fmt", "gbrapf32le"],
        ),
    );
    add(
        "exr float zip",
        "exr_float_%04d.exr",
        Some(12),
        seq(
            src(ss, "12", "1"),
            &[
                "-c:v",
                "exr",
                "-format",
                "float",
                "-compression",
                "zip1",
                "-pix_fmt",
                "gbrpf32le",
            ],
        ),
    );

    // Stills.
    add(
        "png still",
        "still.png",
        None,
        one(src("200x150", "1", "1"), &["-frames:v", "1"]),
    );
    add(
        "jpeg still",
        "still.jpg",
        None,
        one(src("200x150", "1", "1"), &["-frames:v", "1", "-q:v", "2"]),
    );
    add(
        "exr still",
        "still.exr",
        None,
        one(
            src("200x150", "1", "1"),
            &["-frames:v", "1", "-c:v", "exr", "-pix_fmt", "gbrpf32le"],
        ),
    );
    v
}

struct Item {
    name: String,
    /// The file the client opens: the movie, still, or first frame of a sequence.
    path: PathBuf,
    sequence: Option<u32>,
}

fn frame_file(it: &Item, n: u64) -> PathBuf {
    match it.sequence {
        Some(_) => {
            mish_media::source::sequence_frame_path(&it.path, 1 + n as u32).expect("seq path")
        }
        None => it.path.clone(),
    }
}

fn build_corpus() -> Vec<Item> {
    let enc = encoders();
    let dir = dir("media-corpus");
    let specs = specs(&enc);
    let version = String::from_utf8_lossy(&ffmpeg_out(&s(&["-version"])))
        .lines()
        .next()
        .unwrap_or("")
        .to_owned();
    let stamp = format!(
        "{version}\n{}",
        specs
            .iter()
            .map(|s| format!("{}|{:?}", s.file, s.steps))
            .collect::<Vec<_>>()
            .join("\n")
    );
    let stamp_path = dir.join("stamp.txt");
    let fresh = std::fs::read_to_string(&stamp_path).ok().as_deref() == Some(stamp.as_str());
    let mut items = Vec::new();
    for sp in &specs {
        let out = dir.join(&sp.file);
        let first = match sp.frames {
            Some(_) => mish_media::source::sequence_frame_path(
                &dir.join(sp.file.replace("%04d", "0001")),
                1,
            )
            .expect("pattern"),
            None => out.clone(),
        };
        if !fresh || !first.is_file() {
            let tmp = dir.join(format!("tmp_{}", sp.file.replace('%', "")));
            for step in &sp.steps {
                let args: Vec<String> = step
                    .iter()
                    .map(|a| {
                        a.replace("{out}", &out.to_string_lossy())
                            .replace("{tmp}", &tmp.to_string_lossy())
                    })
                    .collect();
                ffmpeg(&args);
            }
        }
        items.push(Item {
            name: sp.name.clone(),
            path: first,
            sequence: sp.frames,
        });
    }
    std::fs::write(&stamp_path, stamp).expect("stamp");
    items
}

fn probe_frames(path: &Path) -> u64 {
    let o = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-count_frames",
            "-select_streams",
            "v:0",
            "-show_entries",
            "stream=nb_read_frames",
            "-of",
            "csv=p=0",
        ])
        .arg(path)
        .output()
        .expect("ffprobe");
    String::from_utf8_lossy(&o.stdout)
        .trim()
        .trim_end_matches(',')
        .parse()
        .unwrap_or(0)
}

#[test]
fn random_frames_match_reference_ffmpeg() {
    if !have_ffmpeg() {
        return;
    }
    let items = build_corpus();
    assert!(items.len() >= 60, "corpus has {} files", items.len());
    let mut c = common::client();
    let mut opened = Vec::new();
    for it in &items {
        let opts = OpenOptions {
            sequence: it.sequence.map(|n| [1, n]),
            hardware: false,
        };
        let (h, info) = c
            .open(&it.path, opts)
            .unwrap_or_else(|e| panic!("{}: {e}", it.name));
        let v = info
            .video
            .clone()
            .unwrap_or_else(|| panic!("{}: no video", it.name));
        if it.sequence.is_none() && !v.still {
            let want = probe_frames(&it.path);
            assert_eq!(v.frames, want, "{}: frame count", it.name);
        }
        opened.push((h, v));
    }
    let seed = std::env::var("MISH_SEED")
        .ok()
        .and_then(|s| s.parse().ok())
        .unwrap_or(0x5eed_f00d_u64);
    let mut rng = Rng(seed);
    let mut picks: Vec<(usize, u64)> = Vec::new();
    for (i, (_, v)) in opened.iter().enumerate() {
        picks.push((i, 0));
        picks.push((i, v.frames - 1));
    }
    for _ in 0..100 {
        let i = rng.below(items.len() as u64) as usize;
        picks.push((i, rng.below(opened[i].1.frames)));
    }
    // Shuffle so each file is visited out of order.
    for k in (1..picks.len()).rev() {
        picks.swap(k, rng.below(k as u64 + 1) as usize);
    }
    let mut bad = Vec::new();
    let mut formats = std::collections::BTreeSet::new();
    for (i, n) in &picks {
        let (h, v) = &opened[*i];
        let it = &items[*i];
        let (desc, ours) = c
            .video(*h, *n, |d, p| (d.clone(), pack(d, p)))
            .unwrap_or_else(|e| panic!("{} frame {n}: {e}", it.name));
        formats.insert(desc.pix_fmt.clone());
        assert_eq!(desc.index, *n, "{}: frame number", it.name);
        let file = frame_file(it, *n);
        let refn = if it.sequence.is_some() || v.still {
            None
        } else {
            Some(*n)
        };
        let want = reference_frame(&file, refn, &desc.pix_fmt);
        if want != ours {
            let diff = want.iter().zip(&ours).filter(|(a, b)| a != b).count();
            bad.push(format!(
                "{} frame {n} ({}): {} of {} bytes differ, lengths {} / {}",
                it.name,
                desc.pix_fmt,
                diff,
                want.len(),
                want.len(),
                ours.len()
            ));
        }
    }
    println!(
        "{} files, {} frames compared (100 random, seed {seed:#x}), formats: {}",
        items.len(),
        picks.len(),
        formats.into_iter().collect::<Vec<_>>().join(" ")
    );
    assert!(bad.is_empty(), "mismatches:\n{}", bad.join("\n"));
}
