// SPDX-License-Identifier: GPL-3.0-only
//! Rendering footage while the decoder process is killed under it.
//!
//! The helper is killed before every frame. Each frame must still render, identical to
//! the same frame rendered without interruptions: the program carries on.

mod common;

use mish_core::command::Command;
use mish_core::layer::{Layer, LayerKind, props};
use mish_core::project::{CompSettings, Footage, MotionBlur};
use mish_core::property::path;
use mish_core::time::{FLICKS_PER_SECOND, FrameRate, Time};
use mish_core::value::Value;
use mish_core::{Doc, Id, Project};
use mish_media::client::{HelperCommand, MediaClient};
use mish_render::{FootageMedia, RenderSettings};
use std::path::PathBuf;
use std::process::Command as Proc;

fn helper() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let name = format!("mish-media-helper{}", std::env::consts::EXE_SUFFIX);
    let found = exe
        .ancestors()
        .skip(1)
        .take(2)
        .map(|d| d.join(&name))
        .find(|p| p.is_file());
    if found.is_none() {
        assert!(
            std::env::var("MISH_REQUIRE_FFMPEG").as_deref() != Ok("1"),
            "the media helper is not built"
        );
        eprintln!("skipping: media helper not built");
    }
    found
}

#[test]
fn rendering_survives_a_killed_decoder() {
    let Some(helper) = helper() else { return };
    if !Proc::new("ffmpeg")
        .arg("-version")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        return;
    }
    let Some(mut engine) = common::engine() else {
        return;
    };
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("render-footage");
    std::fs::create_dir_all(&dir).unwrap();
    let clip = dir.join("clip.mp4");
    let o = Proc::new("ffmpeg")
        .args([
            "-y",
            "-v",
            "error",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=s=160x120:r=25:d=2",
        ])
        .args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-g", "10"])
        .arg(&clip)
        .output()
        .unwrap();
    assert!(o.status.success());

    let mut d = Doc::new(Project::new());
    d.apply(Command::AddFootage {
        id: Id(1),
        name: "clip".into(),
        parent: None,
        footage: Footage::file(clip.to_string_lossy()),
    })
    .unwrap();
    d.apply(Command::AddComp {
        id: Id(2),
        name: "Main".into(),
        parent: None,
        settings: CompSettings {
            width: 160,
            height: 120,
            pixel_aspect: [1, 1],
            frame_rate: FrameRate::FPS_25,
            duration: Time(2 * FLICKS_PER_SECOND),
            start_time: Time::ZERO,
            background: [0.0; 3],
            motion_blur: MotionBlur::default(),
        },
    })
    .unwrap();
    let mut layer = Layer::new(
        "clip",
        LayerKind::Footage { item: Id(1) },
        Time::ZERO,
        Time(2 * FLICKS_PER_SECOND),
    );
    for (n, v) in [
        (props::ANCHOR, [80.0, 60.0, 0.0]),
        (props::POSITION, [80.0, 60.0, 0.0]),
    ] {
        layer
            .props
            .get_mut(&path(&[props::TRANSFORM, n]))
            .unwrap()
            .value = Value::Vec3(v);
    }
    d.apply(Command::AddLayer {
        comp: Id(2),
        id: Id(3),
        index: 0,
        layer: Box::new(layer),
    })
    .unwrap();
    let project = d.project().clone();
    let settings = RenderSettings::default();

    let calm = FootageMedia::new(MediaClient::with_command(HelperCommand::new(&helper)));
    calm.sync(&project);
    let rough = FootageMedia::new(MediaClient::with_command(HelperCommand::new(&helper)));
    rough.sync(&project);
    for f in [0i64, 7, 3, 24, 49, 12] {
        let want = engine
            .render_rgba8(&project, Id(2), f, &settings, &calm)
            .unwrap();
        // Nothing cached anywhere: the frame must come from a new decoder process.
        engine.clear_cache();
        rough.clear_cache();
        rough.kill_helper();
        let got = engine
            .render_rgba8(&project, Id(2), f, &settings, &rough)
            .unwrap();
        assert!(want.2.iter().any(|v| *v > 0), "frame {f} is not empty");
        assert_eq!(want.2, got.2, "frame {f} after a killed decoder");
        engine.clear_cache();
    }
    assert!(
        rough.helper_restarts() >= 5,
        "restarts {}",
        rough.helper_restarts()
    );
    println!(
        "6 frames rendered, decoder killed before each; {} restarts",
        rough.helper_restarts()
    );
}

/// Footage whose file is missing is opened once the file is there, without reloading
/// the project: a drive mounted late, a file copied in.
#[test]
fn missing_footage_opens_once_it_appears() {
    let Some(helper) = helper() else { return };
    if !Proc::new("ffmpeg")
        .arg("-version")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        return;
    }
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("render-footage-late");
    std::fs::create_dir_all(&dir).unwrap();
    let clip = dir.join("late.mp4");
    let _ = std::fs::remove_file(&clip);
    let mut d = Doc::new(Project::new());
    d.apply(Command::AddFootage {
        id: Id(1),
        name: "late".into(),
        parent: None,
        footage: Footage::file(clip.to_string_lossy()),
    })
    .unwrap();
    let media = FootageMedia::new(MediaClient::with_command(HelperCommand::new(&helper)));
    media.sync(d.project());
    assert!(media.info(Id(1)).is_none());
    assert!(media.error(Id(1)).is_some(), "the missing file is reported");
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
    let info = media.info(Id(1)).expect("opens once the file exists");
    assert_eq!(info.video.expect("video").width, 64);
    assert!(media.error(Id(1)).is_none());
}
