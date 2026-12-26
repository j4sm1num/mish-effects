// SPDX-License-Identifier: GPL-3.0-only
//! The window driven frame by frame: files dropped on it, a composition made from them,
//! the project saved and opened again. Needs `ffmpeg` and the media helper; without them
//! it skips, unless `MISH_REQUIRE_FFMPEG=1`.

use super::{Launch, MishApp};
use crate::panels::Request;
use crate::session::Session;
use mish_core::project::ItemKind;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

fn tools() -> bool {
    let ff = std::process::Command::new("ffmpeg")
        .arg("-version")
        .output()
        .is_ok_and(|o| o.status.success());
    let helper = mish_media::client::HelperCommand::locate().is_ok();
    if std::env::var("MISH_REQUIRE_FFMPEG").as_deref() == Ok("1") {
        assert!(ff && helper, "ffmpeg {ff}, media helper {helper}");
    }
    ff && helper
}

struct Window {
    ctx: egui::Context,
    app: MishApp,
    frame: eframe::Frame,
}

impl Window {
    fn new(session: Session) -> Window {
        let ctx = egui::Context::default();
        let cc = eframe::CreationContext::_new_kittest(ctx.clone());
        let app = MishApp::new(
            &cc,
            Launch {
                session: Some(session),
                adapter: "test".into(),
                lang: Some(crate::i18n::Lang::En),
                ..Launch::default()
            },
        );
        Window {
            ctx,
            app,
            frame: eframe::Frame::_new_kittest(),
        }
    }

    fn step(&mut self, input: egui::RawInput) {
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(1440.0, 900.0),
            )),
            ..input
        };
        let mut out = self.ctx.run_ui(input, |ui| {
            eframe::App::ui(&mut self.app, ui, &mut self.frame)
        });
        out.textures_delta.clear();
    }

    /// Frames until background work is done (at most `limit`).
    fn settle(&mut self, limit: Duration) {
        let start = Instant::now();
        while self.app.jobs.busy() && start.elapsed() < limit {
            std::thread::sleep(Duration::from_millis(10));
            self.step(egui::RawInput::default());
        }
        self.step(egui::RawInput::default());
    }
}

#[test]
fn dropped_footage_becomes_a_composition_that_saves_and_opens() {
    if !tools() {
        return;
    }
    let dir = super::scenario::Folder::new("mish-app-flow");
    let clip = dir.join("drop clip.mp4");
    let o = std::process::Command::new("ffmpeg")
        .args(["-y", "-v", "error", "-f", "lavfi", "-i"])
        .arg("testsrc2=s=320x180:r=25:d=2")
        .args(["-f", "lavfi", "-i", "sine=f=440:d=2"])
        .args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-c:a", "aac"])
        .arg(&clip)
        .output()
        .expect("ffmpeg");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));

    let mut w = Window::new(Session::untitled());
    w.step(egui::RawInput::default());
    // Drop the file on the window: it is read in the background and imported.
    w.step(egui::RawInput {
        dropped_files: vec![std::sync::Arc::new(Dropped(clip.clone()))],
        ..Default::default()
    });
    w.settle(Duration::from_secs(30));
    let s = w.app.session.as_ref().expect("session");
    let (item, it) = s
        .doc
        .project()
        .items
        .iter()
        .next()
        .map(|(id, it)| (*id, it.clone()))
        .expect("the dropped file was imported");
    assert_eq!(it.name, "drop clip.mp4");
    let ItemKind::Footage(f) = &it.kind else {
        panic!("not footage: {:?}", it.kind);
    };
    let m = f.meta.clone().expect("meta");
    assert_eq!((m.width, m.height), (320, 180));
    assert!(m.has_audio);
    assert_eq!(w.app.project.main(), Some(item));
    assert_eq!(s.doc.undo_labels().last(), Some("cmd-import"));

    // A composition from it: its size, rate and length, with the clip as a layer.
    w.app.handle_request(Request::CompFromFootage(item));
    w.step(egui::RawInput::default());
    let s = w.app.session.as_ref().expect("session");
    let comp = w.app.active_comp.expect("the new composition is active");
    let c = s.doc.project().comp(comp).expect("comp");
    assert_eq!((c.settings.width, c.settings.height), (320, 180));
    assert_eq!(c.settings.frame_rate, mish_core::time::FrameRate::FPS_25);
    assert_eq!(c.settings.duration_frames(), 50);
    assert_eq!(c.layers.len(), 1);
    assert!(c.layers.values().all(|l| l.switches.audio));

    // Save under a name, open it again in the background.
    let file = dir.join("flow.mish");
    let _ = std::fs::remove_file(&file);
    let s = w.app.session.as_mut().expect("session");
    assert!(s.save_as_now(&file));
    assert!(file.is_file());
    assert!(!w.app.is_dirty());
    w.app.go(super::After::Open(file.clone()));
    w.settle(Duration::from_secs(10));
    let s = w.app.session.as_ref().expect("session");
    assert_eq!(s.path.as_deref(), Some(file.as_path()));
    assert_eq!(s.doc.project().comps().count(), 1);
    assert_eq!(w.app.generation, 1, "a new project generation");
}

#[test]
fn a_dirty_project_asks_before_it_is_replaced() {
    let mut w = Window::new(Session::untitled());
    w.step(egui::RawInput::default());
    w.app.run(crate::actions::Action::NewComp);
    let crate::dialogs::Dialog::Comp(form) = &w.app.dialog else {
        panic!("the composition window opens");
    };
    let form = form.clone();
    w.app.dialog = crate::dialogs::Dialog::None;
    w.app.accept_comp(&form);
    assert!(w.app.is_dirty());
    w.app.run(crate::actions::Action::NewProject);
    assert!(matches!(
        w.app.dialog,
        crate::dialogs::Dialog::Unsaved(super::After::New)
    ));
    // Not saving: a new, empty project.
    w.app.dialog = crate::dialogs::Dialog::None;
    w.app.go(super::After::New);
    let s = w.app.session.as_ref().expect("session");
    assert!(s.doc.project().items.is_empty());
    assert!(s.path.is_none());
}

#[test]
fn space_plays_and_the_playhead_follows() {
    let mut w = Window::new(Session::untitled());
    w.step(egui::RawInput::default());
    w.app.run(crate::actions::Action::NewComp);
    let crate::dialogs::Dialog::Comp(form) = &w.app.dialog else {
        panic!("the composition window opens");
    };
    let form = form.clone();
    w.app.dialog = crate::dialogs::Dialog::None;
    w.app.accept_comp(&form);
    let comp = w.app.active_comp.expect("comp");
    // A press and a release, as a keyboard sends them.
    let space = |w: &mut Window| {
        for pressed in [true, false] {
            w.step(egui::RawInput {
                events: vec![egui::Event::Key {
                    key: egui::Key::Space,
                    physical_key: Some(egui::Key::Space),
                    pressed,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            });
        }
    };
    space(&mut w);
    assert!(w.app.playback.is_some(), "Space starts playback");
    // With a sound card the clock starts with the first buffer; without one, at once.
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(3)
        && w.app.times.get(&comp).copied().unwrap_or(0) < 3
    {
        std::thread::sleep(Duration::from_millis(20));
        w.step(egui::RawInput::default());
    }
    let frame = w.app.times.get(&comp).copied().unwrap_or(0);
    assert!(
        frame >= 3,
        "the playhead moved with playback: frame {frame}"
    );
    space(&mut w);
    assert!(w.app.playback.is_none(), "Space again stops");
    let stopped = w.app.times.get(&comp).copied();
    std::thread::sleep(Duration::from_millis(80));
    w.step(egui::RawInput::default());
    assert_eq!(
        w.app.times.get(&comp).copied(),
        stopped,
        "stopped means stopped"
    );
}

#[test]
fn a_new_text_layer_is_centred_selected_and_editable() {
    use mish_core::layer::props;
    use mish_core::property::path;
    let mut w = Window::new(Session::untitled());
    w.step(egui::RawInput::default());
    w.app.run(crate::actions::Action::NewComp);
    let crate::dialogs::Dialog::Comp(form) = &w.app.dialog else {
        panic!("the composition window opens");
    };
    let form = form.clone();
    w.app.dialog = crate::dialogs::Dialog::None;
    w.app.accept_comp(&form);
    let comp = w.app.active_comp.expect("comp");
    w.app.run(crate::actions::Action::NewText);
    w.step(egui::RawInput::default());
    let s = w.app.session.as_ref().expect("session");
    let c = s.doc.project().comp(comp).expect("comp");
    let (id, l) = c.layers_in_order().next().expect("a layer");
    assert!(matches!(l.kind, mish_core::LayerKind::Text { .. }));
    assert_eq!(
        l.props
            .get(&path(&[props::TRANSFORM, props::POSITION]))
            .map(|p| p.value.clone()),
        Some(mish_core::value::Value::Vec3([960.0, 540.0, 0.0]))
    );
    assert_eq!(
        l.props
            .get(&path(&[props::TEXT, props::JUSTIFY]))
            .map(|p| p.value.clone()),
        Some(mish_core::value::Value::Enum(1))
    );
    assert!(w.app.timelines[&comp].selected.contains(&id));
    // A solid as well: the size of the composition.
    w.app.run(crate::actions::Action::NewSolid);
    let s = w.app.session.as_ref().expect("session");
    let c = s.doc.project().comp(comp).expect("comp");
    let (_, l) = c.layers_in_order().next().expect("a layer");
    assert!(matches!(
        l.kind,
        mish_core::LayerKind::Solid {
            width: 1920,
            height: 1080,
            ..
        }
    ));
}

// NOTE: hung once on the Linux runner (commit 06c16a2), most likely on exit, while the
// queue's thread was still closing its GPU device; it is waited for now (worker.rs).
#[test]
fn the_render_queue_writes_a_movie_in_the_background() {
    let _turn = super::viewer_tests::gpu_turn();
    if !tools()
        || std::env::var_os("MISH_REQUIRE_GPU").is_none()
            && mish_gpu::Gpu::new_headless(mish_gpu::AdapterChoice::Auto).is_err()
    {
        return;
    }
    let dir = super::scenario::Folder::new("mish-app-queue");
    let mut w = Window::new(Session::untitled());
    w.step(egui::RawInput::default());
    w.app.run(crate::actions::Action::NewComp);
    let crate::dialogs::Dialog::Comp(form) = &w.app.dialog else {
        panic!("the composition window opens");
    };
    let mut form = form.clone();
    form.width = 320.0;
    form.height = 180.0;
    form.seconds = 1.0;
    w.app.dialog = crate::dialogs::Dialog::None;
    w.app.accept_comp(&form);
    w.app.run(crate::actions::Action::NewText);
    let comp = w.app.active_comp.expect("comp");
    let out = dir.join("queue.mp4");
    let _ = std::fs::remove_file(&out);
    w.app.queue.add(comp, "q".into(), out.clone(), [0, 30]);
    let project = w
        .app
        .session
        .as_ref()
        .expect("session")
        .doc
        .project()
        .clone();
    w.app.queue.start(&project);
    let start = Instant::now();
    while w.app.queue.rendering() && start.elapsed() < Duration::from_secs(120) {
        std::thread::sleep(Duration::from_millis(20));
        w.step(egui::RawInput::default());
    }
    let state = w.app.queue.items[0].state.clone();
    assert!(matches!(state, crate::queue::State::Done(_)), "{state:?}");
    let o = std::process::Command::new("ffprobe")
        .args(["-v", "error", "-count_frames", "-select_streams", "v:0"])
        .args([
            "-show_entries",
            "stream=nb_read_frames,width,height",
            "-of",
            "csv=p=0",
        ])
        .arg(&out)
        .output()
        .expect("ffprobe");
    let probe = String::from_utf8_lossy(&o.stdout).trim().to_owned();
    assert_eq!(probe, "320,180,30", "{probe}");
}

#[test]
fn the_waveform_of_a_layer_is_read_in_the_background() {
    if !tools() {
        return;
    }
    let dir = super::scenario::Folder::new("mish-app-wave");
    let song = dir.join("half.wav");
    // A tone for one second, then a second of silence.
    let o = std::process::Command::new("ffmpeg")
        .args(["-y", "-v", "error", "-f", "lavfi", "-i"])
        .arg("aevalsrc='0.5*sin(2*PI*440*t)*lt(t,1)':s=48000:d=2")
        .arg(&song)
        .output()
        .expect("ffmpeg");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let mut w = Window::new(Session::untitled());
    w.step(egui::RawInput::default());
    w.app.import(vec![song]);
    w.settle(Duration::from_secs(20));
    let project = |w: &Window| {
        w.app
            .session
            .as_ref()
            .expect("session")
            .doc
            .project()
            .clone()
    };
    let item = *project(&w).items.keys().next().expect("imported");
    w.app.handle_request(Request::CompFromFootage(item));
    let comp = w.app.active_comp.expect("open");
    let layer = project(&w).comp(comp).expect("comp").order[0];
    let st = w.app.timelines.entry(comp).or_default();
    st.expanded.insert(layer);
    let start = Instant::now();
    let wave = loop {
        // Drawing its row is what asks for it.
        w.step(egui::RawInput::default());
        let p = project(&w);
        let wave = w.app.waves.get(&p, item);
        let columns = wave.map(|w| w.columns(0.0, 4800.0, 20));
        if let Some(c) = columns.filter(|c| c[8][1] > 0.4) {
            break c;
        }
        assert!(start.elapsed() < Duration::from_secs(20), "no waveform");
        std::thread::sleep(Duration::from_millis(10));
    };
    assert!(
        wave[2..9]
            .iter()
            .all(|c| (c[1] - 0.5).abs() < 0.01 && c[0] < -0.49)
    );
    assert!(wave[11..].iter().all(|c| c[1].abs() < 0.01));
}

/// Closing the window with changes a crash left behind asks what to do with them, and
/// until there is an answer they stay in the journal.
#[test]
fn recovered_changes_wait_for_an_answer() {
    // Of this run alone: another one may be under way.
    let own = format!("mish-app-recovered-{}", std::process::id());
    let dir = std::env::temp_dir().join(own);
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("film.mish");
    let mut s = Session::untitled();
    assert!(s.save_as_now(&file));
    let saved = std::fs::read(&file).expect("saved");
    let id = s.doc.project().peek_id();
    let folder = mish_core::Command::AddFolder {
        id,
        name: "shots".into(),
        parent: None,
    };
    assert!(s.apply_in(folder, None));
    // As in a crash: the change is in the journal and nothing else was done.
    s.flush_journal();
    drop(s);
    let journal = mish_project::journal::journal_path(&file);
    assert!(journal.exists());

    // For a picture the project is opened as saved, and nothing is touched.
    let plain = Session::open_saved(&file, &crate::session::Access::default()).expect("opens");
    assert!(plain.doc.project().items.is_empty() && !plain.is_dirty());
    drop(plain);
    assert!(journal.exists());

    let mut w =
        Window::new(Session::open(&file, &crate::session::Access::default()).expect("opens"));
    assert_eq!(w.app.session.as_ref().map(Session::is_dirty), Some(true));
    let mut close = egui::RawInput::default();
    let root = close.viewports.entry(egui::ViewportId::ROOT).or_default();
    root.events.push(egui::ViewportEvent::Close);
    w.step(close);
    for _ in 0..20 {
        w.step(egui::RawInput::default());
    }
    assert!(w.app.dialog.is_open() && !w.app.allow_close);
    assert!(journal.exists());
    assert_eq!(std::fs::read(&file).expect("still there"), saved);
    drop(w);
    let _ = std::fs::remove_dir_all(&dir);
}

/// Near enough to see single frames, only a part of the composition is in view: what plays
/// takes the view along, and so do the keys that move the time.
#[test]
fn the_timeline_keeps_the_playhead_in_view() {
    let mut w = Window::new(Session::untitled());
    w.step(egui::RawInput::default());
    w.app.run(crate::actions::Action::NewComp);
    let crate::dialogs::Dialog::Comp(form) = &w.app.dialog else {
        panic!("the composition window opens");
    };
    let form = form.clone();
    w.app.dialog = crate::dialogs::Dialog::None;
    w.app.accept_comp(&form);
    // Without a layer there is no timeline.
    w.app.run(crate::actions::Action::NewNull);
    w.step(egui::RawInput::default());
    let comp = w.app.active_comp.expect("comp");
    w.app.settings.preview.sound = false;
    let st = w.app.timelines.get_mut(&comp).expect("its timeline");
    // At 64 points a frame no screen of a test has more than some twenty.
    (st.px_per_frame, st.start) = (64.0, 0.0);
    w.step(egui::RawInput::default());
    let place = |w: &Window| {
        let st = &w.app.timelines[&comp];
        w.app.times.get(&comp).copied().unwrap_or(0) as f64 - st.start
    };
    w.app.run(crate::actions::Action::Play);
    let start = Instant::now();
    let mut far = 0;
    while start.elapsed() < Duration::from_secs(10) && far < 60 {
        std::thread::sleep(Duration::from_millis(10));
        w.step(egui::RawInput::default());
        far = w.app.times[&comp];
        let at = place(&w);
        assert!(
            (0.0..=22.0).contains(&at),
            "frame {far}: {at} from the left"
        );
    }
    assert!(far >= 60, "it played: {far}");
    w.app.run(crate::actions::Action::Play);
    for (a, what) in [
        (crate::actions::Action::FirstFrame, "the first frame"),
        (crate::actions::Action::LastFrame, "the last frame"),
        (crate::actions::Action::Back10, "ten back"),
        (crate::actions::Action::Back10, "twenty back"),
        (crate::actions::Action::Back10, "thirty back"),
    ] {
        w.app.run(a);
        w.step(egui::RawInput::default());
        let at = place(&w);
        assert!((0.0..=22.0).contains(&at), "{what}: {at} from the left");
    }
    // Playing from a place out of view brings it into view.
    w.app.timelines.get_mut(&comp).expect("timeline").start = 0.0;
    w.app.run(crate::actions::Action::Play);
    w.step(egui::RawInput::default());
    let at = place(&w);
    assert!((0.0..=22.0).contains(&at), "playing: {at} from the left");
}
