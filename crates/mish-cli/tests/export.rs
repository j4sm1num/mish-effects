// SPDX-License-Identifier: GPL-3.0-only
//! Import and export through the `mish-cli` binary, checked with the reference ffmpeg.
//!
//! A clip with beeps is imported into a composition and exported to H.264 (mp4 + AAC),
//! ProRes 4444 (mov + PCM), 16-bit PNG and WAV. Pictures are compared with the program's
//! own render, sound is checked for beeps at the right instants.

use mish_core::Project;
use mish_core::command::Command;
use mish_core::project::{CompSettings, MotionBlur};
use mish_core::time::{FLICKS_PER_SECOND, FrameRate, Time};
use std::path::{Path, PathBuf};
use std::process::Command as Proc;

const BEEPS: [f64; 2] = [0.4, 1.2];

fn have_tools() -> bool {
    let ff = Proc::new("ffmpeg")
        .arg("-version")
        .output()
        .is_ok_and(|o| o.status.success());
    let helper = Path::new(env!("CARGO_BIN_EXE_mish-cli"))
        .with_file_name(format!("mish-media-helper{}", std::env::consts::EXE_SUFFIX))
        .is_file();
    let required = std::env::var("MISH_REQUIRE_FFMPEG").as_deref() == Ok("1");
    if required {
        assert!(ff, "MISH_REQUIRE_FFMPEG=1 but ffmpeg is not on PATH");
        assert!(helper, "the media helper is not built next to mish-cli");
    }
    if !(ff && helper) {
        eprintln!("skipping: ffmpeg {ff}, helper {helper}");
    }
    ff && helper
}

fn cli(args: &[&str]) -> Result<String, String> {
    let o = Proc::new(env!("CARGO_BIN_EXE_mish-cli"))
        .args(args)
        .output()
        .expect("run mish-cli");
    let err = String::from_utf8_lossy(&o.stderr).into_owned();
    if o.status.success() {
        Ok(err)
    } else {
        Err(err)
    }
}

/// Frames a decoder gets from a movie, edit lists applied (as players show it).
fn decoded_frames(file: &Path) -> u64 {
    let o = Proc::new("ffprobe")
        .args(["-v", "error", "-count_frames", "-select_streams", "v:0"])
        .args(["-show_entries", "stream=nb_read_frames", "-of", "csv=p=0"])
        .arg(file)
        .output()
        .expect("ffprobe");
    String::from_utf8_lossy(&o.stdout)
        .trim()
        .trim_end_matches(',')
        .parse()
        .unwrap_or(0)
}

fn ffmpeg_raw(args: &[&str]) -> Vec<u8> {
    let o = Proc::new("ffmpeg")
        .args(["-v", "error", "-nostdin"])
        .args(args)
        .output()
        .expect("ffmpeg");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    o.stdout
}

fn onsets(samples: &[f32], rate: f64) -> Vec<f64> {
    let mut out = Vec::new();
    let mut quiet = 0usize;
    for (i, s) in samples.chunks_exact(2).enumerate() {
        if s[0].abs() > 0.05 {
            if quiet > (0.1 * rate) as usize || out.is_empty() && i > 0 {
                out.push(i as f64 / rate);
            }
            quiet = 0;
        } else {
            quiet += 1;
        }
    }
    out
}

fn f32s(b: &[u8]) -> Vec<f32> {
    b.chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

#[test]
fn export_round_trip() {
    if !have_tools() {
        return;
    }
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli-export");
    std::fs::create_dir_all(&dir).unwrap();
    let clip = dir.join("clip.mov");
    let beeps: Vec<String> = BEEPS
        .iter()
        .map(|t| format!("between(t\\,{t}\\,{})", t + 0.1))
        .collect();
    let audio = format!(
        "aevalsrc='0.5*({})*sin(2*PI*1000*t)':s=44100:d=2",
        beeps.join("+")
    );
    let o = Proc::new("ffmpeg")
        .args([
            "-y",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=320x240:r=25:d=2",
            "-f",
            "lavfi",
            "-i",
            &audio,
        ])
        .args(["-c:v", "prores_ks", "-profile:v", "hq", "-c:a", "pcm_s16le"])
        .arg(&clip)
        .output()
        .unwrap();
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));

    // A 320 × 240, 25 fps, 2 s composition.
    let mut doc = mish_core::Doc::new(Project::new());
    doc.apply(Command::AddComp {
        id: mish_core::Id(1),
        name: "Main".into(),
        parent: None,
        settings: CompSettings {
            width: 320,
            height: 240,
            pixel_aspect: [1, 1],
            frame_rate: FrameRate::FPS_25,
            duration: Time(2 * FLICKS_PER_SECOND),
            start_time: Time::ZERO,
            background: [0.0, 0.0, 0.0],
            motion_blur: MotionBlur::default(),
        },
    })
    .unwrap();
    let proj = dir.join("p.mish");
    mish_project::save(doc.project(), &proj).unwrap();
    let p = proj.to_str().unwrap();
    cli(&[
        "import",
        "--project",
        p,
        "--file",
        clip.to_str().unwrap(),
        "--comp",
        "Main",
    ])
    .expect("import");

    // The program's own render of frame 12, 8-bit.
    let png = dir.join("f12.png");
    if let Err(e) = cli(&[
        "render",
        "--project",
        p,
        "--comp",
        "Main",
        "--frame",
        "12",
        "--out",
        png.to_str().unwrap(),
    ]) {
        assert!(
            std::env::var("MISH_REQUIRE_GPU").as_deref() != Ok("1"),
            "render: {e}"
        );
        eprintln!("skipping: no GPU here ({e})");
        return;
    }
    let ours = image::open(&png).unwrap().to_rgba8().into_raw();

    // H.264 + AAC.
    let mp4 = dir.join("out.mp4");
    let log = cli(&[
        "export",
        "--project",
        p,
        "--comp",
        "Main",
        "--out",
        mp4.to_str().unwrap(),
        "--codec",
        "h264",
    ])
    .expect("mp4");
    println!("mp4: {}", log.lines().last().unwrap_or(""));
    // Every frame of the composition is in the movie and plays: the 2 s at 25 fps.
    assert_eq!(decoded_frames(&mp4), 50, "frames that decode");
    let frame_of = |n: u32| {
        let sel = format!("select=eq(n\\,{n})");
        ffmpeg_raw(&[
            "-i",
            mp4.to_str().unwrap(),
            "-vf",
            &sel,
            "-frames:v",
            "1",
            "-f",
            "rawvideo",
            "-pix_fmt",
            "rgba",
            "-",
        ])
    };
    let mse = |raw: &[u8]| {
        raw.iter()
            .zip(&ours)
            .map(|(a, b)| (f64::from(*a) - f64::from(*b)).powi(2))
            .sum::<f64>()
            / raw.len() as f64
    };
    let raw = frame_of(12);
    assert_eq!(raw.len(), ours.len());
    let psnr = 10.0 * (255.0f64 * 255.0 / mse(&raw).max(1e-9)).log10();
    // Colour must not shift: the mean difference per channel stays near zero. What is
    // left is compression and 4:2:0 chroma on the test pattern's sharp colour edges.
    let bias: Vec<f64> = (0..3)
        .map(|c| {
            let d: Vec<f64> = (c..raw.len())
                .step_by(4)
                .map(|i| f64::from(raw[i]) - f64::from(ours[i]))
                .collect();
            d.iter().sum::<f64>() / d.len() as f64
        })
        .collect();
    println!(
        "H.264 frame 12 vs render: PSNR {psnr:.1} dB, mean shift R {:.2} G {:.2} B {:.2}",
        bias[0], bias[1], bias[2]
    );
    assert!(psnr > 25.0, "PSNR {psnr}");
    assert!(bias.iter().all(|b| b.abs() < 1.5), "colour shift {bias:?}");
    // And it is frame 12, not a neighbour.
    assert!(mse(&raw) < mse(&frame_of(11)) && mse(&raw) < mse(&frame_of(13)));
    let pcm = f32s(&ffmpeg_raw(&[
        "-i",
        mp4.to_str().unwrap(),
        "-f",
        "f32le",
        "-ac",
        "2",
        "-",
    ]));
    let got = onsets(&pcm, 48_000.0);
    assert_eq!(got.len(), BEEPS.len(), "beeps in mp4: {got:?}");
    for (g, w) in got.iter().zip(BEEPS) {
        assert!(
            (g - w).abs() < 0.02,
            "mp4 beep at {g}, want {w} (half a frame is 20 ms)"
        );
    }

    // ProRes 4444 + PCM: high quality, so close to the render.
    let mov = dir.join("out.mov");
    cli(&[
        "export",
        "--project",
        p,
        "--comp",
        "Main",
        "--out",
        mov.to_str().unwrap(),
        "--codec",
        "prores4444",
        "--from",
        "10",
        "--to",
        "14",
    ])
    .expect("mov");
    // Frames 10 to 13: four, all of them playable.
    assert_eq!(decoded_frames(&mov), 4, "ProRes frames that decode");
    let raw = ffmpeg_raw(&[
        "-i",
        mov.to_str().unwrap(),
        "-vf",
        "select=eq(n\\,2)",
        "-frames:v",
        "1",
        "-f",
        "rawvideo",
        "-pix_fmt",
        "rgba",
        "-",
    ]);
    let max = raw
        .iter()
        .zip(&ours)
        .map(|(a, b)| a.abs_diff(*b))
        .max()
        .unwrap();
    println!("ProRes 4444 frame 12 vs render: max difference {max}/255");
    assert!(max <= 6, "ProRes differs by {max}");

    // 16-bit PNG equals the 8-bit render within rounding.
    let seq = dir.join("seq_####.png");
    cli(&[
        "export",
        "--project",
        p,
        "--comp",
        "Main",
        "--out",
        seq.to_str().unwrap(),
        "--codec",
        "png16",
        "--from",
        "12",
        "--to",
        "13",
    ])
    .expect("png16");
    let img = image::open(dir.join("seq_0012.png"))
        .unwrap()
        .to_rgba16()
        .into_raw();
    let max16 = img
        .iter()
        .zip(&ours)
        .map(|(a, b)| (f64::from(*a) / 257.0 - f64::from(*b)).abs())
        .fold(0.0, f64::max);
    assert!(max16 <= 0.51, "png16 differs by {max16}");

    // WAV: the beeps at their instants, to the millisecond.
    let wav = dir.join("out.wav");
    cli(&[
        "export",
        "--project",
        p,
        "--comp",
        "Main",
        "--out",
        wav.to_str().unwrap(),
        "--codec",
        "wav",
    ])
    .expect("wav");
    let pcm = f32s(&ffmpeg_raw(&[
        "-i",
        wav.to_str().unwrap(),
        "-f",
        "f32le",
        "-",
    ]));
    let got = onsets(&pcm, 48_000.0);
    assert_eq!(got.len(), BEEPS.len(), "beeps in wav: {got:?}");
    for (g, w) in got.iter().zip(BEEPS) {
        assert!((g - w).abs() < 0.001, "wav beep at {g}, want {w}");
    }
}

/// Export does not quietly render holes where footage should be.
#[test]
fn export_stops_when_footage_is_missing() {
    if !have_tools() {
        return;
    }
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli-export-missing");
    std::fs::create_dir_all(&dir).unwrap();
    let clip = dir.join("gone.mp4");
    let o = Proc::new("ffmpeg")
        .args([
            "-y",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=64x48:r=25:d=1",
        ])
        .args(["-c:v", "libx264", "-pix_fmt", "yuv420p"])
        .arg(&clip)
        .output()
        .unwrap();
    assert!(o.status.success());
    let mut doc = mish_core::Doc::new(Project::new());
    doc.apply(Command::AddComp {
        id: mish_core::Id(1),
        name: "Main".into(),
        parent: None,
        settings: CompSettings {
            width: 64,
            height: 48,
            pixel_aspect: [1, 1],
            frame_rate: FrameRate::FPS_25,
            duration: Time(FLICKS_PER_SECOND),
            start_time: Time::ZERO,
            background: [0.0, 0.0, 0.0],
            motion_blur: MotionBlur::default(),
        },
    })
    .unwrap();
    let proj = dir.join("p.mish");
    mish_project::save(doc.project(), &proj).unwrap();
    let p = proj.to_str().unwrap();
    cli(&[
        "import",
        "--project",
        p,
        "--file",
        clip.to_str().unwrap(),
        "--comp",
        "Main",
    ])
    .expect("import");
    std::fs::remove_file(&clip).unwrap();
    let out = dir.join("f.png");
    let args = [
        "export",
        "--project",
        p,
        "--comp",
        "Main",
        "--out",
        out.to_str().unwrap(),
        "--codec",
        "png",
        "--from",
        "0",
        "--to",
        "2",
    ];
    let e = cli(&args).expect_err("export with missing footage fails");
    assert!(e.contains("cannot be read") && e.contains("gone"), "{e}");
    let mut allowed = args.to_vec();
    allowed.push("--allow-missing");
    match cli(&allowed) {
        Ok(log) => assert!(log.contains("without footage"), "{log}"),
        // No GPU here: the render itself cannot run, which is not what this tests.
        Err(e) => assert!(
            std::env::var("MISH_REQUIRE_GPU").as_deref() != Ok("1")
                && !e.contains("cannot be read"),
            "{e}"
        ),
    }
}

/// Players have to know the shape of the pixels, or the picture comes out squeezed.
#[test]
fn exported_video_says_the_shape_of_its_pixels() {
    if !have_tools() {
        return;
    }
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli-export-pixels");
    std::fs::create_dir_all(&dir).unwrap();
    let mut doc = mish_core::Doc::new(Project::new());
    doc.apply(Command::AddComp {
        id: mish_core::Id(1),
        name: "Main".into(),
        parent: None,
        settings: CompSettings {
            width: 720,
            height: 576,
            pixel_aspect: [16, 11],
            frame_rate: FrameRate::FPS_25,
            duration: Time(FLICKS_PER_SECOND / 5),
            start_time: Time::ZERO,
            background: [0.2, 0.4, 0.6],
            motion_blur: MotionBlur::default(),
        },
    })
    .unwrap();
    let proj = dir.join("p.mish");
    mish_project::save(doc.project(), &proj).unwrap();
    for (file, codec) in [("a.mp4", "h264"), ("b.mov", "prores422")] {
        let out = dir.join(file);
        let (proj, out) = (proj.to_str().unwrap(), out.to_str().unwrap());
        let args = ["export", "--project", proj, "--comp", "Main", "--out", out];
        cli(&[&args[..], &["--codec", codec]].concat()).expect(codec);
        let o = Proc::new("ffprobe")
            .args(["-v", "error", "-select_streams", "v:0", "-of", "csv=p=0"])
            .args(["-show_entries", "stream=sample_aspect_ratio", out])
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&o.stdout);
        assert_eq!(said.trim(), "16:11", "{file}");
    }
}

/// A film that is there is replaced only by a whole one, and a film that cannot be written
/// is refused before anything is touched.
#[test]
fn an_export_that_does_not_finish_leaves_the_old_file_alone() {
    use mish_export::{Export, Kind, STOPPED};
    use mish_media::proto::VideoCodec;
    if !have_tools() {
        return;
    }
    let engine = mish_render::Engine::new(
        mish_gpu::AdapterChoice::Auto,
        std::sync::Arc::new(mish_color::Ocio::new()),
    );
    let mut engine = match engine {
        Ok(e) => e,
        Err(e) => {
            let required = std::env::var("MISH_REQUIRE_GPU").as_deref() == Ok("1");
            assert!(!required, "MISH_REQUIRE_GPU=1 but {e}");
            eprintln!("skipping: {e}");
            return;
        }
    };
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("cli-export-part");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let mut doc = mish_core::Doc::new(Project::new());
    for (id, width) in [(1, 320), (2, 321)] {
        doc.apply(Command::AddComp {
            id: mish_core::Id(id),
            name: format!("{width}"),
            parent: None,
            settings: CompSettings {
                width,
                height: 240,
                pixel_aspect: [1, 1],
                frame_rate: FrameRate::FPS_25,
                duration: Time(FLICKS_PER_SECOND),
                start_time: Time::ZERO,
                background: [0.2, 0.4, 0.6],
                motion_blur: MotionBlur::default(),
            },
        })
        .unwrap();
    }
    let mut export = |comp: u64, kind: Kind, out: &Path, stop_at: i64| {
        let x = Export {
            kind,
            from: 0,
            to: 25,
            hardware: false,
            audio: None,
            allow_missing: false,
        };
        let mut go = |done: i64, _| done < stop_at;
        let comp = mish_core::Id(comp);
        mish_export::export(&mut engine, doc.project(), comp, out, &x, &mut go)
    };
    let h264 = Kind::Movie(VideoCodec::H264);
    let film = dir.join("film.mp4");
    let old = b"the old film";
    std::fs::write(&film, old).unwrap();

    let e = export(2, h264, &film, 100).unwrap_err();
    assert!(e.contains("321") && e.contains("even"), "{e}");
    assert_eq!(export(1, h264, &film, 10).unwrap_err(), STOPPED);
    // There is no such folder: the encoder fails.
    assert!(export(1, h264, &dir.join("none").join("film.mp4"), 100).is_err());
    assert_eq!(std::fs::read(&film).unwrap(), old);
    let names = || std::fs::read_dir(&dir).unwrap().count();
    assert_eq!(names(), 1, "nothing is left beside it");

    export(1, h264, &film, 100).expect("whole");
    assert_eq!(decoded_frames(&film), 25);

    // With no film there, the beginning of one is kept, and nothing at all is not.
    let short = dir.join("short.mp4");
    assert_eq!(export(1, h264, &short, 0).unwrap_err(), STOPPED);
    assert!(!short.exists());
    assert_eq!(export(1, h264, &short, 10).unwrap_err(), STOPPED);
    assert_eq!(decoded_frames(&short), 10);
    // Other kinds have no trouble with odd sides.
    let mov = dir.join("odd.mov");
    export(2, Kind::Movie(VideoCodec::ProRes422), &mov, 100).expect("odd sides");
    assert_eq!(decoded_frames(&mov), 25);
    let wav = dir.join("sound.wav");
    assert_eq!(export(1, Kind::Wav, &wav, 0).unwrap_err(), STOPPED);
    export(1, Kind::Wav, &wav, 100).expect("sound");
    assert_eq!(names(), 4);
}
