// SPDX-License-Identifier: GPL-3.0-only
//! The render queue: compositions waiting to be written to files, rendered one after
//! another on a background thread with a GPU device of its own, so the window stays
//! responsive. Progress comes back frame by frame; a render can be stopped.

use crate::i18n::{tr, trf};
use crate::why::why;
use crate::worker::Worker;
use mish_core::{Id, Project};
use mish_export::{Export, Kind, Unfit};
use mish_media::proto::VideoCodec;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};

/// What a queue item is written as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    H264,
    Hevc,
    ProRes422Hq,
    ProRes4444,
    Png,
    Exr,
    Wav,
}

impl Preset {
    pub const ALL: [Preset; 7] = [
        Preset::H264,
        Preset::Hevc,
        Preset::ProRes422Hq,
        Preset::ProRes4444,
        Preset::Png,
        Preset::Exr,
        Preset::Wav,
    ];

    pub fn label_key(self) -> &'static str {
        match self {
            Preset::H264 => "rq-preset-h264",
            Preset::Hevc => "rq-preset-hevc",
            Preset::ProRes422Hq => "rq-preset-prores422",
            Preset::ProRes4444 => "rq-preset-prores4444",
            Preset::Png => "rq-preset-png",
            Preset::Exr => "rq-preset-exr",
            Preset::Wav => "rq-preset-wav",
        }
    }

    pub fn extension(self) -> &'static str {
        match self {
            Preset::H264 | Preset::Hevc => "mp4",
            Preset::ProRes422Hq | Preset::ProRes4444 => "mov",
            Preset::Png => "png",
            Preset::Exr => "exr",
            Preset::Wav => "wav",
        }
    }

    pub fn kind(self) -> Kind {
        match self {
            Preset::H264 => Kind::Movie(VideoCodec::H264),
            Preset::Hevc => Kind::Movie(VideoCodec::Hevc),
            Preset::ProRes422Hq => Kind::Movie(VideoCodec::ProRes422Hq),
            Preset::ProRes4444 => Kind::Movie(VideoCodec::ProRes4444),
            Preset::Png => Kind::Png8,
            Preset::Exr => Kind::Exr,
            Preset::Wav => Kind::Wav,
        }
    }

    /// The preset a file name suggests.
    pub fn for_path(path: &std::path::Path) -> Preset {
        match path
            .extension()
            .map(|e| e.to_string_lossy().to_ascii_lowercase())
            .as_deref()
        {
            Some("mov") => Preset::ProRes422Hq,
            Some("png") => Preset::Png,
            Some("exr") => Preset::Exr,
            Some("wav") => Preset::Wav,
            _ => Preset::H264,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum State {
    Queued,
    Rendering { done: i64, total: i64 },
    Done(String),
    Failed(String),
    Stopped,
}

#[derive(Clone, Debug)]
pub struct Item {
    pub id: u64,
    pub comp: Id,
    pub name: String,
    pub out: PathBuf,
    pub preset: Preset,
    /// Frames `[from, to)`.
    pub range: [i64; 2],
    pub state: State,
}

impl Item {
    /// Why it cannot be rendered as it is set, if so.
    pub fn unfit(&self, project: &Project) -> Option<Unfit> {
        self.preset.kind().unfit(project.comp(self.comp)?)
    }
}

enum Msg {
    Started(u64),
    Progress(u64, i64, i64),
    Finished(u64, Result<String, String>),
    Idle,
}

/// Says that the render thread is done, also when it panics.
struct Leaving {
    tx: Sender<Msg>,
    ctx: egui::Context,
}

impl Drop for Leaving {
    fn drop(&mut self) {
        let _ = self.tx.send(Msg::Idle);
        self.ctx.request_repaint();
    }
}

struct Running {
    stop: Arc<AtomicBool>,
    /// Waited for when this is dropped.
    _thread: Worker,
}

pub struct Queue {
    pub items: Vec<Item>,
    next: u64,
    worker: Option<Running>,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    ctx: egui::Context,
}

impl Queue {
    pub fn new(ctx: egui::Context) -> Queue {
        let (tx, rx) = mpsc::channel();
        Queue {
            items: Vec::new(),
            next: 1,
            worker: None,
            tx,
            rx,
            ctx,
        }
    }

    pub fn add(&mut self, comp: Id, name: String, out: PathBuf, range: [i64; 2]) -> u64 {
        let id = self.next;
        self.next += 1;
        let preset = Preset::for_path(&out);
        self.items.push(Item {
            id,
            comp,
            name,
            out,
            preset,
            range,
            state: State::Queued,
        });
        id
    }

    pub fn rendering(&self) -> bool {
        self.worker.is_some()
    }

    /// Items that would be rendered now: queued, and able to be written as they are set.
    fn ready(&self, project: &Project) -> impl Iterator<Item = &Item> {
        self.items
            .iter()
            .filter(|i| i.state == State::Queued && i.unfit(project).is_none())
    }

    pub fn can_start(&self, project: &Project) -> bool {
        self.ready(project).next().is_some()
    }

    /// Render every item of `project` that is ready, in order.
    pub fn start(&mut self, project: &Project) {
        if self.worker.is_some() {
            return;
        }
        let jobs: Vec<Item> = self.ready(project).cloned().collect();
        if jobs.is_empty() {
            return;
        }
        let project = project.clone();
        let ids: Vec<u64> = jobs.iter().map(|j| j.id).collect();
        let started = self.launch(move |tx, ctx, flag| {
            let engine = mish_render::Engine::new(
                mish_gpu::AdapterChoice::Auto,
                Arc::new(mish_color::Ocio::new()),
            );
            let mut engine = match engine {
                Ok(e) => Some(e),
                Err(e) => {
                    for j in &jobs {
                        let _ = tx.send(Msg::Finished(j.id, Err(why(&e))));
                    }
                    None
                }
            };
            for job in jobs {
                let Some(engine) = engine.as_mut() else { break };
                if flag.load(Ordering::Relaxed) {
                    let _ = tx.send(Msg::Finished(job.id, Err(mish_export::STOPPED.into())));
                    continue;
                }
                let _ = tx.send(Msg::Started(job.id));
                ctx.request_repaint();
                let x = Export {
                    kind: job.preset.kind(),
                    from: job.range[0],
                    to: job.range[1],
                    hardware: true,
                    audio: None,
                    allow_missing: false,
                };
                let mut progress = |done: i64, total: i64| {
                    let _ = tx.send(Msg::Progress(job.id, done, total));
                    ctx.request_repaint();
                    !flag.load(Ordering::Relaxed)
                };
                let out = if matches!(job.preset, Preset::Png | Preset::Exr) {
                    numbered(&job.out)
                } else {
                    job.out.clone()
                };
                if let Some(dir) = out.parent() {
                    let _ = std::fs::create_dir_all(dir);
                }
                let r = mish_export::export(engine, &project, job.comp, &out, &x, &mut progress);
                let _ = tx.send(Msg::Finished(job.id, r));
                ctx.request_repaint();
            }
        });
        if let Err(e) = started {
            for id in ids {
                self.set(id, State::Failed(why(&e)));
            }
        }
    }

    fn launch(
        &mut self,
        work: impl FnOnce(&Sender<Msg>, &egui::Context, &AtomicBool) + Send + 'static,
    ) -> std::io::Result<()> {
        let stop = Arc::new(AtomicBool::new(false));
        let flag = stop.clone();
        let leaving = Leaving {
            tx: self.tx.clone(),
            ctx: self.ctx.clone(),
        };
        let thread = Worker::spawn("mish-render-queue", move || {
            // Dropped after everything the work owns, its device too: whoever hears the
            // news may exit.
            let leaving = leaving;
            work(&leaving.tx, &leaving.ctx, &flag);
        })?;
        self.worker = Some(Running {
            stop,
            _thread: thread,
        });
        Ok(())
    }

    pub fn stop(&self) {
        if let Some(w) = &self.worker {
            w.stop.store(true, Ordering::Relaxed);
        }
    }

    /// Take the worker's news.
    pub fn poll(&mut self) {
        for m in self.rx.try_iter().collect::<Vec<_>>() {
            match m {
                Msg::Started(id) => self.set(id, State::Rendering { done: 0, total: 0 }),
                Msg::Progress(id, done, total) => self.set(id, State::Rendering { done, total }),
                Msg::Finished(id, Ok(what)) => self.set(id, State::Done(written(&what))),
                Msg::Finished(id, Err(e)) if e == mish_export::STOPPED => {
                    self.set(id, State::Stopped)
                }
                Msg::Finished(id, Err(e)) => self.set(id, State::Failed(failed(e))),
                Msg::Idle => {
                    self.worker = None;
                    // Begun and never finished: the thread panicked.
                    for i in &mut self.items {
                        if matches!(i.state, State::Rendering { .. }) {
                            i.state = State::Failed(tr("rq-crashed").to_owned());
                        }
                    }
                }
            }
        }
    }

    fn set(&mut self, id: u64, s: State) {
        if let Some(i) = self.items.iter_mut().find(|i| i.id == id) {
            i.state = s;
        }
    }

    pub fn remove(&mut self, id: u64) {
        self.items
            .retain(|i| i.id != id || matches!(i.state, State::Rendering { .. }));
    }
}

impl Drop for Queue {
    fn drop(&mut self) {
        self.stop();
    }
}

// TODO: `mish_export` says how it went as English text, for the command line. As data (frames,
// encoders, warnings, the footage it could not read) nothing would have to be taken apart here.

/// What an export wrote, in the language of the interface: "25 frames with h264 + aac".
fn written(what: &str) -> String {
    let (done, warning) = match what.split_once("; warning: ") {
        Some((done, w)) => (done, Some(w)),
        None => (what, None),
    };
    let (count, with) = match done.split_once(" with ") {
        Some((count, with)) => (count, Some(with)),
        None => (done, None),
    };
    let frames = count.strip_suffix(" frames").and_then(|n| n.parse().ok());
    let mut said = match (frames, count.strip_suffix(" s of audio")) {
        (Some(n), _) => trf("comp-frames", &[("n", i64::into(n))]),
        (None, Some(seconds)) => format!("{seconds}{}", tr("unit-seconds")),
        (None, None) => count.to_owned(),
    };
    if let Some(with) = with {
        said = format!("{said}, {with}");
    }
    if let Some(w) = warning {
        said = format!("{said}; {w}");
    }
    said
}

/// Why an export failed. Without its footage it does not start, and what the command line can
/// do about that is of no use in the window.
fn failed(e: String) -> String {
    let files = e
        .strip_prefix("footage cannot be read")
        .and_then(|rest| rest.split_once(":\n"));
    let Some((_, files)) = files else { return e };
    let names = files.lines().map(|l| {
        let l = l.trim();
        l.split_once(": ").map_or(l, |(name, _)| name)
    });
    let names = names.collect::<Vec<_>>().join(", ");
    trf("rq-missing", &[("files", names.into())])
}

/// An image sequence's file pattern: `name_#####.ext`.
fn numbered(out: &std::path::Path) -> PathBuf {
    if out.to_string_lossy().contains('#') {
        return out.to_path_buf();
    }
    let stem = out
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    let ext = out
        .extension()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_default();
    out.with_file_name(format!("{stem}_#####.{ext}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait(q: &mut Queue) {
        // NOTE: a panic prints where it came from, and to find that out took 16 s on a busy
        // Windows runner. This is only here so that a queue that hangs does not hang the test.
        let start = std::time::Instant::now();
        while q.rendering() && start.elapsed().as_secs() < 90 {
            std::thread::sleep(std::time::Duration::from_millis(2));
            q.poll();
        }
        assert!(!q.rendering(), "the queue is free again");
    }

    #[test]
    fn a_render_that_panics_fails_and_frees_the_queue() {
        let mut q = Queue::new(egui::Context::default());
        let a = q.add(Id(1), "a".into(), "a.mp4".into(), [0, 10]);
        q.add(Id(1), "b".into(), "b.mp4".into(), [0, 10]);
        q.launch(move |tx, _, _| {
            let _ = tx.send(Msg::Started(a));
            let _ = tx.send(Msg::Progress(a, 3, 10));
            panic!("a test of a render that panics");
        })
        .expect("thread");
        wait(&mut q);
        assert!(matches!(&q.items[0].state, State::Failed(why) if !why.is_empty()));
        assert_eq!(q.items[1].state, State::Queued, "can be rendered next");
    }

    #[test]
    fn how_an_export_went_is_said_in_the_language_of_the_window() {
        let frames = |n: i64| trf("comp-frames", &[("n", n.into())]);
        assert_eq!(written("1 frames"), frames(1));
        assert_eq!(
            written("25 frames with h264 + aac"),
            format!("{}, h264 + aac", frames(25))
        );
        assert_eq!(
            written("1.5 s of audio; warning: too loud"),
            format!("1.5{}; too loud", tr("unit-seconds"))
        );
        assert_eq!(written("something else"), "something else");

        for e in [
            "footage cannot be read (use --allow-missing to render without it):\n  a.mov: gone\n  b.png: broken",
            "footage cannot be read at frame 7:\n  a.mov: gone\n  b.png: broken",
        ] {
            let said = failed(e.to_owned());
            assert_eq!(said, trf("rq-missing", &[("files", "a.mov, b.png".into())]));
            assert!(!said.contains("--allow-missing"));
        }
        assert_eq!(failed("no disk".into()), "no disk");
    }

    #[test]
    fn presets_follow_file_names() {
        assert_eq!(
            Preset::for_path(std::path::Path::new("a.mov")),
            Preset::ProRes422Hq
        );
        assert_eq!(
            Preset::for_path(std::path::Path::new("a.MP4")),
            Preset::H264
        );
        assert_eq!(Preset::for_path(std::path::Path::new("a.exr")), Preset::Exr);
        for p in Preset::ALL {
            assert_eq!(
                Preset::for_path(&PathBuf::from(format!("x.{}", p.extension()))).extension(),
                p.extension()
            );
        }
        assert_eq!(
            numbered(std::path::Path::new("/o/f.png")),
            PathBuf::from("/o/f_#####.png")
        );
    }
}
