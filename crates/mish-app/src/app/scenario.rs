// SPDX-License-Identifier: GPL-3.0-only
//! The scenario of the 0.1 milestone, played through the interface the way a person
//! would: import a video, make a composition from it, add a title, animate its position
//! with easing, render an MP4. Controls are found by their accessible names (what a
//! screen reader says), so the test also proves the interface can be read aloud; the
//! harness fails on any control without a name.
//!
//! Only the operating system's file dialogs are skipped: the video is dropped on the
//! window, and the render goes to a file given to the queue directly.
//!
//! Needs ffmpeg, the media helper and a GPU (for the render); without them it skips,
//! unless MISH_REQUIRE_FFMPEG=1.

use super::{Launch, MishApp};
use crate::i18n::Lang;
use crate::session::Session;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use mish_core::layer::props;
use mish_core::property::path;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Debug)]
pub(super) struct Dropped(pub(super) PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

/// A folder of one test in one run, gone when the test is over, also if it failed: tests may
/// run twice at the same time, and must not find each other's files.
pub(crate) struct Folder(PathBuf);

impl Folder {
    pub(crate) fn new(name: &str) -> Folder {
        let dir = std::env::temp_dir().join(format!("{name}-{}", std::process::id()));
        // One of an earlier run with this number.
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("a folder");
        Folder(dir)
    }
}

impl std::ops::Deref for Folder {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(super) fn ready() -> bool {
    let ff = std::process::Command::new("ffmpeg")
        .arg("-version")
        .output()
        .is_ok_and(|o| o.status.success());
    let helper = mish_media::client::HelperCommand::locate().is_ok();
    let gpu = mish_gpu::Gpu::new_headless(mish_gpu::AdapterChoice::Auto).is_ok();
    if std::env::var("MISH_REQUIRE_FFMPEG").as_deref() == Ok("1") {
        assert!(ff && helper, "ffmpeg {ff}, media helper {helper}");
    }
    if std::env::var("MISH_REQUIRE_GPU").as_deref() == Ok("1") {
        assert!(gpu, "no GPU adapter");
    }
    ff && helper && gpu
}

/// Frames until `done` holds, at most `limit`.
pub(super) fn wait(h: &mut Harness<'_, MishApp>, limit: Duration, done: impl Fn(&MishApp) -> bool) {
    let start = Instant::now();
    while !done(h.state()) && start.elapsed() < limit {
        std::thread::sleep(Duration::from_millis(15));
        h.step();
    }
    h.run_steps(2);
}

/// A colour's position in an RGB frame: the mean x of pixels close to white.
fn white_centre(rgb: &[u8], w: usize) -> f64 {
    let (mut sum, mut n) = (0.0, 0.0);
    for (i, p) in rgb.chunks_exact(3).enumerate() {
        if p.iter().all(|c| *c > 230) {
            sum += (i % w) as f64;
            n += 1.0;
        }
    }
    if n > 0.0 { sum / n } else { -1.0 }
}

#[test]
fn import_title_animate_and_render() {
    let _turn = super::viewer_tests::gpu_turn();
    if !ready() {
        return;
    }
    let dir = Folder::new("mish-scenario");
    // A dark clip, so the white title stands out in the render.
    let clip = dir.join("clip.mp4");
    let o = std::process::Command::new("ffmpeg")
        .args(["-y", "-v", "error", "-f", "lavfi", "-i"])
        .arg("color=c=0x102030:s=640x360:r=25:d=2")
        .args(["-c:v", "libx264", "-pix_fmt", "yuv420p"])
        .arg(&clip)
        .output()
        .expect("ffmpeg");
    assert!(o.status.success());

    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| {
            MishApp::new(
                cc,
                Launch {
                    session: Some(Session::untitled()),
                    adapter: "test".into(),
                    lang: Some(Lang::En),
                    ..Launch::default()
                },
            )
        });
    h.run_steps(3);

    // 1. Import: the video dropped on the window.
    h.input_mut()
        .dropped_files
        .push(std::sync::Arc::new(Dropped(clip.clone())));
    h.step();
    wait(&mut h, Duration::from_secs(30), |a| {
        !a.jobs.busy()
            && a.session
                .as_ref()
                .is_some_and(|s| !s.doc.project().items.is_empty())
    });

    // 2. A composition from it, from the footage's context menu.
    h.get_by_label("clip.mp4").click_secondary();
    h.run_steps(2);
    h.get_by_label("New Composition from Footage").click();
    h.run_steps(3);
    let comp = h.state().active_comp.expect("the new composition is open");

    // 3. A title, from the Layer menu.
    h.get_by_label("Layer").click();
    h.run_steps(2);
    h.get_by_label("New Text Layer").click();
    h.run_steps(3);

    // 4. Position animated: a keyframe at the start, the last frame, a new X.
    h.get_by_label("Animate Position").click();
    h.run_steps(2);
    // The End key: the last frame (the test window has no GPU viewer with its buttons).
    h.key_press(egui::Key::End);
    h.run_steps(2);
    assert_eq!(
        h.state().times.get(&comp).copied(),
        Some(49),
        "at the last frame"
    );
    let x = h.get_by_label("Position X");
    x.click();
    h.run_steps(2);
    h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
    h.event(egui::Event::Text("480".into()));
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    {
        let s = h.state().session.as_ref().expect("session");
        let c = s.doc.project().comp(comp).expect("comp");
        let (_, title) = c.layers_in_order().next().expect("title");
        let pos = title
            .props
            .get(&path(&[props::TRANSFORM, props::POSITION]))
            .expect("position");
        let frames: Vec<i64> = pos
            .keys
            .iter()
            .map(|k| c.settings.frame_rate.time_to_frame(k.time))
            .collect();
        assert_eq!(
            frames,
            vec![0, 49],
            "keyframes after typing X: {:?}",
            pos.keys.iter().map(|k| k.value.clone()).collect::<Vec<_>>()
        );
    }
    // Eased: both keys selected in the timeline, then Ease In and Out.
    h.get_by_label("Show the properties of Title").click();
    h.run_steps(2);
    h.get_by_label("Position keyframe at frame 0").click();
    h.run_steps(1);
    h.get_by_label("Position keyframe at frame 49")
        .click_modifiers(egui::Modifiers::SHIFT);
    h.run_steps(1);
    h.get_by_label("Animation").click();
    h.run_steps(2);
    h.get_by_label("Ease In and Out").click();
    h.run_steps(3);
    {
        let s = h.state().session.as_ref().expect("session");
        let c = s.doc.project().comp(comp).expect("comp");
        let (_, title) = c.layers_in_order().next().expect("the title is on top");
        assert!(matches!(title.kind, mish_core::LayerKind::Text { .. }));
        let pos = title
            .props
            .get(&path(&[props::TRANSFORM, props::POSITION]))
            .expect("position");
        assert_eq!(pos.keys.len(), 2, "two keyframes");
        assert!(
            pos.keys
                .iter()
                .all(|k| k.in_interp == mish_core::property::Interp::Bezier),
            "both eased"
        );
    }

    // 5. Render: the queue writes an MP4 (its file chosen without the system dialog).
    let out = dir.join("scenario.mp4");
    let _ = std::fs::remove_file(&out);
    h.state_mut()
        .queue
        .add(comp, "Main".into(), out.clone(), [0, 50]);
    h.get_by_label("Render Queue").click();
    h.run_steps(2);
    h.get_by_label("Render").click();
    h.run_steps(2);
    wait(&mut h, Duration::from_secs(180), |a| !a.queue.rendering());
    let state = h.state().queue.items[0].state.clone();
    assert!(matches!(state, crate::queue::State::Done(_)), "{state:?}");

    // The movie: every frame, and the title moving left with the animation.
    let frames = String::from_utf8_lossy(
        &std::process::Command::new("ffprobe")
            .args(["-v", "error", "-count_frames", "-select_streams", "v:0"])
            .args(["-show_entries", "stream=nb_read_frames", "-of", "csv=p=0"])
            .arg(&out)
            .output()
            .expect("ffprobe")
            .stdout,
    )
    .trim()
    .to_owned();
    assert_eq!(frames, "50");
    let frame = |n: u32| {
        std::process::Command::new("ffmpeg")
            .args(["-v", "error", "-i"])
            .arg(&out)
            .args(["-vf", &format!("select=eq(n\\,{n})"), "-frames:v", "1"])
            .args(["-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
            .output()
            .expect("ffmpeg")
            .stdout
    };
    let (first, mid, last) = (
        white_centre(&frame(0), 640),
        white_centre(&frame(12), 640),
        white_centre(&frame(49), 640),
    );
    assert!(
        first > 0.0 && last > 0.0,
        "the title is visible: {first}, {last}"
    );
    // The title is centred on x = 320 at the start and on 480 at the end.
    assert!((first - 320.0).abs() < 12.0, "start {first}");
    assert!((last - 480.0).abs() < 12.0, "end {last}");
    // Eased: a quarter of the way in, it has moved much less than a quarter.
    let quarter = (mid - first) / (last - first);
    assert!(quarter > 0.0 && quarter < 0.2, "eased start: {quarter:.3}");
}
