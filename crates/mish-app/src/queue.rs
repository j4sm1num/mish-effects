// SPDX-License-Identifier: GPL-3.0-only
//! The render queue: compositions waiting to be written to files, rendered one after
//! another on a background thread with a GPU device of its own, so the window stays
//! responsive. Progress comes back frame by frame; a render can wait and be stopped, and one
//! that was cut off goes on in the next window.

mod item;
mod kept;
mod log;
mod preset;
mod run;
mod told;

use crate::i18n::{tr, trf};
use crate::why::why;
use crate::worker::Worker;
use item::path_of;
pub use item::{File, Item};
use kept::Kept;
use log::Log;
use mish_core::{Id, Project};
use mish_export::{ExportError, Go, Kind, Report};
use mish_media::client::MediaClient;
use mish_media::proto::VideoCodec;
pub use preset::{FILES, NAME, Preset, Set, TEMPLATES, Template};
use run::{Gate, Want, render};
use std::collections::{BTreeMap, HashMap};
use std::error::Error;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};
pub use told::{clock, concern, details, named, told};

/// How it went is kept as it was reported, and said when it is shown: it follows the language
/// of the window.
#[derive(Clone, Debug)]
pub enum State {
    Queued,
    Rendering {
        done: i64,
        total: i64,
        /// How long the rest will take, once that can be told.
        left: Option<Duration>,
    },
    Done(Report),
    Failed(Failure),
    Stopped,
    /// The program ended in the middle of it. It goes on where it was.
    CutOff,
}

impl State {
    fn of(r: Result<Vec<Report>, ExportError>) -> State {
        match r.map(|all| all.into_iter().next()) {
            Ok(Some(r)) => State::Done(r),
            Ok(None) | Err(ExportError::Stopped) => State::Stopped,
            Err(e) => State::Failed(Failure::of(e)),
        }
    }

    pub fn is_queued(&self) -> bool {
        matches!(self, State::Queued)
    }

    /// Whether it is rendered when the queue starts.
    fn waits(&self) -> bool {
        matches!(self, State::Queued | State::CutOff)
    }

    pub fn is_rendering(&self) -> bool {
        matches!(self, State::Rendering { .. })
    }
}

#[derive(Clone, Debug)]
pub enum Failure {
    /// The thread ended in the middle of it.
    Crashed,
    Error(Arc<dyn Error + Send + Sync>),
}

impl Failure {
    pub fn of(e: impl Error + Send + Sync + 'static) -> Failure {
        Failure::Error(Arc::new(e))
    }

    /// The reason, to be put after a colon.
    pub fn told(&self) -> String {
        match self {
            Failure::Crashed => tr("rq-crashed").to_owned(),
            Failure::Error(e) => why(&**e),
        }
    }
}

/// What somebody should know before a render that may take all night.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Concern {
    /// Files of footage that are not there. Their layers would be empty.
    Files(Vec<String>),
    /// Footage whose proxies are rendered, as its own files are not there.
    Proxies(Vec<String>),
    /// Another font stands in for these.
    Fonts(Vec<String>),
    /// Bytes that are needed, about, and that there are on that disk.
    Room { needs: u64, has: u64 },
}

enum Msg {
    /// It, and the frames it is about.
    Started(u64, [i64; 2]),
    Progress {
        id: u64,
        done: i64,
        total: i64,
        left: Option<Duration>,
    },
    Finished(u64, State),
    Idle,
    /// What the encoders on this computer can write.
    Formats(Vec<VideoCodec>),
    /// Renders that an earlier window did not end.
    Left(Vec<(Kept, Item)>),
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
    gate: Arc<Gate>,
    /// Waited for when this is dropped.
    _thread: Worker,
}

pub struct Queue {
    pub items: Vec<Item>,
    next: u64,
    worker: Option<Running>,
    /// Asked for with the first item. Nothing is left out before it is known.
    formats: Option<Vec<VideoCodec>>,
    asking: Option<Worker>,
    /// Where renders under way are noted, and the notes of those of an earlier window.
    notes: Option<PathBuf>,
    left: HashMap<u64, Kept>,
    looking: Option<Worker>,
    pub log: Log,
    /// Said before the start, and waiting for an answer.
    pub concerns: Vec<Concern>,
    began: Option<Instant>,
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
            formats: None,
            asking: None,
            notes: None,
            left: HashMap::new(),
            looking: None,
            log: Log::default(),
            concerns: Vec::new(),
            began: None,
            tx,
            rx,
            ctx,
        }
    }

    /// Keep notes and the log in this folder, and take over what an earlier window left there.
    pub fn keep_in(&mut self, dir: &Path) {
        let dir = dir.join("renders");
        let _ = std::fs::create_dir_all(&dir);
        self.log = Log::at(dir.join("log.txt"));
        self.notes = Some(dir.clone());
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        self.looking = Worker::spawn("mish-renders", move || {
            let found = kept::left_behind(&dir);
            if !found.is_empty() {
                let _ = tx.send(Msg::Left(found));
                ctx.request_repaint();
            }
        })
        .ok();
    }

    pub fn add(&mut self, comp: Id, name: String, out: PathBuf, range: [i64; 2]) -> u64 {
        self.ask_formats();
        let id = self.number();
        self.items.push(Item::new(id, comp, name, out, range));
        id
    }

    /// Another project is about to be opened: what is in the queue stays with this one, which is in
    /// the file `home`.
    pub fn stay_with(&mut self, project: &Project, home: Option<&Path>) {
        let mut shared = None;
        for i in self.items.iter_mut().filter(|i| i.own.is_none()) {
            let own = shared.get_or_insert_with(|| Arc::new(project.clone()));
            i.own = Some(own.clone());
            i.home = home.map(Path::to_path_buf);
        }
    }

    /// This project was opened from the file `home`: what belongs to it follows it again. A
    /// composition that was never saved is not in it, and its render keeps what it has.
    pub fn come_home(&mut self, project: &Project, home: &Path) {
        let back = |i: &&mut Item| i.home.as_deref() == Some(home);
        for i in self.items.iter_mut().filter(back) {
            if project.comp(i.comp).is_some() {
                (i.own, i.home) = (None, None);
            }
        }
    }

    fn number(&mut self) -> u64 {
        self.next += 1;
        self.next - 1
    }

    fn ask_formats(&mut self) {
        if self.asking.is_some() {
            return;
        }
        let (tx, ctx) = (self.tx.clone(), self.ctx.clone());
        self.asking = Worker::spawn("mish-formats", move || {
            // If it cannot be asked it cannot write either, and says so then.
            if let Ok(all) = MediaClient::for_writing().and_then(|mut c| c.formats()) {
                let _ = tx.send(Msg::Formats(all));
                ctx.request_repaint();
            }
        })
        .ok();
    }

    /// Whether this computer can write it. A copy of FFmpeg may lack an encoder.
    pub fn offers(&self, p: Preset) -> bool {
        match (p.0, &self.formats) {
            (Kind::Movie(c), Some(all)) => all.contains(&c),
            _ => true,
        }
    }

    /// The thread has work, also if that waits.
    pub fn rendering(&self) -> bool {
        self.worker.is_some()
    }

    pub fn paused(&self) -> bool {
        let w = self.worker.as_ref();
        w.is_some_and(|w| w.gate.want() == Want::Wait)
    }

    /// It needs the graphics card now.
    pub fn busy(&self) -> bool {
        self.rendering() && !self.paused()
    }

    /// Items that would be rendered now, as they are set.
    fn ready<'a>(&'a self, open: Option<&'a Project>) -> impl Iterator<Item = &'a Item> {
        self.items.iter().filter(move |i| {
            i.state.waits() && i.project(open).is_some() && i.unfit(open).is_none()
        })
    }

    pub fn can_start<'a>(&self, open: impl Into<Option<&'a Project>>) -> bool {
        self.ready(open.into()).next().is_some()
    }

    /// What should be known before the start. `gone` says which files of the open project are not
    /// there and which fonts; for a render of another one they are looked for here and now.
    pub fn look(&self, open: Option<&Project>, gone: &crate::gone::Gone) -> Vec<Concern> {
        let (mut files, mut proxies, mut fonts) = (Vec::new(), Vec::new(), Vec::new());
        // The same number of free bytes is the same disk.
        let mut disks: BTreeMap<u64, u64> = BTreeMap::new();
        for i in self.ready(open) {
            let Some(p) = i.project(open) else { continue };
            for id in mish_export::used_footage(p, i.comp) {
                let Some(item) = p.items.get(&id) else {
                    continue;
                };
                let mish_core::project::ItemKind::Footage(f) = &item.kind else {
                    continue;
                };
                let lost =
                    |file: &str| gone.is_lost(file) || i.own.is_some() && !Path::new(file).exists();
                if crate::gone::leaves_hole(f, lost) {
                    files.push(item.name.to_string());
                } else if lost(&f.path) {
                    proxies.push(item.name.to_string());
                }
            }
            for c in mish_export::used_comps(p, i.comp, |_| true) {
                let used = c.layers.values().flat_map(crate::gone::fonts_of);
                let lacks = |f: &&String| {
                    gone.fonts().contains(*f) || i.own.is_some() && !mish_text::is_available(f)
                };
                fonts.extend(used.filter(lacks).cloned());
            }
            let Some(c) = p.comp(i.comp) else { continue };
            for f in &i.files {
                let [from, to] = i.frames(open);
                let needs = mish_export::room_needed(f.preset.0, c, to - from);
                let dir = f.out.parent().unwrap_or(Path::new(""));
                if let Some(has) = mish_media::disk::room(dir) {
                    *disks.entry(has).or_default() += needs;
                }
            }
        }
        let mut all = Vec::new();
        for (names, concern) in [
            (&mut files, Concern::Files as fn(_) -> _),
            (&mut proxies, Concern::Proxies),
            (&mut fonts, Concern::Fonts),
        ] {
            names.sort();
            names.dedup();
            if !names.is_empty() {
                all.push(concern(std::mem::take(names)));
            }
        }
        let short = disks.into_iter().filter(|(has, needs)| has < needs);
        all.extend(short.map(|(has, needs)| Concern::Room { needs, has }));
        all
    }

    /// Start as it is, whatever was said: layers without their footage come out empty.
    pub fn start_anyway(&mut self, open: Option<&Project>) {
        let asked = std::mem::take(&mut self.concerns);
        if asked.iter().any(|c| matches!(c, Concern::Files(_))) {
            for i in self.items.iter_mut().filter(|i| i.state.waits()) {
                i.allow_missing = true;
            }
        }
        self.start(open);
    }

    /// Render every item that is ready, in order: those of `open`, and those that were cut off.
    pub fn start<'a>(&mut self, open: impl Into<Option<&'a Project>>) {
        if self.worker.is_some() {
            return;
        }
        let open = open.into();
        self.concerns.clear();
        let ready: Vec<Item> = self.ready(open).cloned().collect();
        if ready.is_empty() {
            return;
        }
        let shared = open.map(|p| Arc::new(p.clone()));
        let job = |mut i: Item| {
            let p = i.own.clone().or_else(|| shared.clone())?;
            (i.range, i.rate) = (i.frames(Some(&p)), None);
            Some((i, p))
        };
        let jobs: Vec<(Item, Arc<Project>)> = ready.into_iter().filter_map(job).collect();
        let ids: Vec<u64> = jobs.iter().map(|(i, _)| i.id).collect();
        for i in self.items.iter_mut().filter(|i| ids.contains(&i.id)) {
            i.begun = true;
            i.made = Some(i.frames(open));
        }
        // The thread writes notes of its own.
        for id in &ids {
            self.left.remove(id);
        }
        let notes = self.notes.clone();
        let started = self.launch(move |tx, ctx, gate| {
            // First of all, so that none is forgotten if the program ends in an earlier one.
            let mut kept: Vec<Option<Kept>> = (jobs.iter())
                .map(|(i, p)| Kept::write(notes.as_ref()?, i, p).ok())
                .collect();
            let engine = mish_render::Engine::new(
                mish_gpu::AdapterChoice::Auto,
                Arc::new(mish_color::Ocio::new()),
            );
            let mut engine = match engine {
                Ok(e) => e,
                Err(e) => {
                    let failed = State::Failed(Failure::of(e));
                    for (j, _) in &jobs {
                        let _ = tx.send(Msg::Finished(j.id, failed.clone()));
                    }
                    return;
                }
            };
            for ((job, project), kept) in jobs.iter().zip(&mut kept) {
                let state = match gate.pass().0 {
                    Go::Leave => return,
                    Go::Stop => State::Stopped,
                    Go::On => {
                        let _ = tx.send(Msg::Started(job.id, job.range));
                        ctx.request_repaint();
                        let r = render(&mut engine, project, job, tx, ctx, gate);
                        if gate.want() == Want::Leave {
                            return;
                        }
                        State::of(r)
                    }
                };
                // One that failed can go on if it had come to something.
                let some = || job.files.iter().any(|f| mish_export::waits(&path_of(f)));
                let over = !matches!(state, State::Failed(_)) || !some();
                if let Some(k) = kept.take().filter(|_| over) {
                    k.remove();
                }
                let _ = tx.send(Msg::Finished(job.id, state));
                ctx.request_repaint();
            }
        });
        if let Err(e) = started {
            let failed = State::Failed(Failure::of(e));
            for id in ids {
                self.set(id, failed.clone());
            }
        }
    }

    fn launch(
        &mut self,
        work: impl FnOnce(&Sender<Msg>, &egui::Context, &Gate) + Send + 'static,
    ) -> std::io::Result<()> {
        let gate = Arc::new(Gate::new());
        let own = gate.clone();
        let leaving = Leaving {
            tx: self.tx.clone(),
            ctx: self.ctx.clone(),
        };
        let thread = Worker::spawn("mish-render-queue", move || {
            // Dropped after everything the work owns, its device too: whoever hears the
            // news may exit.
            let leaving = leaving;
            work(&leaving.tx, &leaving.ctx, &own);
        })?;
        self.worker = Some(Running {
            gate,
            _thread: thread,
        });
        Ok(())
    }

    fn want(&self, w: Want) {
        if let Some(r) = &self.worker {
            r.gate.set(w);
        }
    }

    pub fn stop(&self) {
        self.want(Want::Stop);
    }

    /// Nothing more is drawn until it goes on.
    pub fn pause(&self) {
        self.want(Want::Wait);
    }

    pub fn go_on(&self) {
        self.want(Want::Run);
    }

    /// Take the worker's news.
    pub fn poll(&mut self) {
        for m in self.rx.try_iter().collect::<Vec<_>>() {
            match m {
                Msg::Started(id, [from, to]) => {
                    self.began = Some(Instant::now());
                    self.set(
                        id,
                        State::Rendering {
                            done: 0,
                            total: 0,
                            left: None,
                        },
                    );
                    self.tell(id, |i| {
                        let about = [
                            ("name", i.name.as_str().into()),
                            ("files", i.outs().into()),
                            ("from", from.into()),
                            ("to", (to - 1).into()),
                        ];
                        trf("rq-log-start", &about)
                    });
                }
                Msg::Progress {
                    id,
                    done,
                    total,
                    left,
                } => self.set(id, State::Rendering { done, total, left }),
                Msg::Finished(id, state) => {
                    self.set(id, state);
                    self.tell_end(id);
                }
                Msg::Formats(all) => self.formats = Some(all),
                Msg::Left(found) => {
                    self.ask_formats();
                    for (kept, mut item) in found {
                        item.id = self.number();
                        self.left.insert(item.id, kept);
                        self.items.push(item);
                    }
                }
                Msg::Idle => {
                    self.worker = None;
                    // Begun and never finished: the thread panicked.
                    let lost = self.items.iter_mut().filter(|i| i.state.is_rendering());
                    let mut ids = Vec::new();
                    for i in lost {
                        i.state = State::Failed(Failure::Crashed);
                        ids.push(i.id);
                    }
                    ids.into_iter().for_each(|id| self.tell_end(id));
                }
            }
        }
    }

    fn tell(&mut self, id: u64, what: impl Fn(&Item) -> String) {
        if let Some(i) = self.items.iter().find(|i| i.id == id) {
            self.log.add(&what(i));
        }
    }

    fn tell_end(&mut self, id: u64) {
        let took = self.began.take().map(|b| clock(b.elapsed()));
        let mut more = Vec::new();
        if let Some(i) = self.items.iter().find(|i| i.id == id)
            && let State::Done(r) = &i.state
        {
            more = details(r);
        }
        self.tell(id, |i| {
            let how = said(&i.state);
            let name = i.name.as_str();
            match (&took, &i.state) {
                (Some(t), State::Done(_)) => trf(
                    "rq-log-done",
                    &[
                        ("name", name.into()),
                        ("how", how.into()),
                        ("time", t.as_str().into()),
                    ],
                ),
                _ => trf("rq-log-end", &[("name", name.into()), ("how", how.into())]),
            }
        });
        more.iter().for_each(|m| self.log.add(m));
    }

    fn set(&mut self, id: u64, s: State) {
        if let Some(i) = self.items.iter_mut().find(|i| i.id == id) {
            i.state = s;
        }
    }

    /// Take it out of the queue, with what it left on the disk if it did not end.
    pub fn remove(&mut self, id: u64) {
        let here = self.items.iter().position(|i| i.id == id);
        let Some(n) = here.filter(|n| !self.items[*n].state.is_rendering()) else {
            return;
        };
        let item = self.items.remove(n);
        self.left.remove(&id);
        let unfinished = matches!(item.state, State::CutOff | State::Failed(_) | State::Queued);
        if item.begun && unfinished {
            if let Some(dir) = &self.notes {
                kept::forget(dir, &item.files);
            }
            for f in &item.files {
                mish_export::forget(&path_of(f));
            }
        }
    }
}

impl Drop for Queue {
    fn drop(&mut self) {
        self.want(Want::Leave);
    }
}

/// How it is, in a line.
pub fn said(s: &State) -> String {
    match s {
        State::Queued => tr("rq-queued").to_owned(),
        State::Rendering { .. } => tr("rq-starting").to_owned(),
        State::Done(r) => trf("rq-done", &[("what", told(r).into())]),
        State::Failed(why) => trf("rq-failed", &[("why", why.told().into())]),
        State::Stopped => tr("rq-stopped").to_owned(),
        State::CutOff => tr("rq-cut-off").to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_export::Wrote;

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
            let _ = tx.send(Msg::Started(a, [0, 10]));
            let _ = tx.send(Msg::Progress {
                id: a,
                done: 3,
                total: 10,
                left: None,
            });
            panic!("a test of a render that panics");
        })
        .expect("thread");
        wait(&mut q);
        let State::Failed(why) = &q.items[0].state else {
            panic!("{:?}", q.items[0].state);
        };
        assert_eq!(why.told(), tr("rq-crashed"));
        assert!(q.items[1].state.is_queued(), "can be rendered next");
    }

    /// A render that was stopped did not fail.
    #[test]
    fn how_an_export_ended_is_told_from_its_error() {
        let wrote = Wrote::Frames(1);
        let report = Report {
            wrote,
            warnings: Vec::new(),
        };
        assert!(matches!(State::of(Ok(vec![report])), State::Done(_)));
        assert!(matches!(
            State::of(Err(ExportError::Stopped)),
            State::Stopped
        ));
        let State::Failed(why) = State::of(Err(ExportError::NoComp)) else {
            panic!("it failed");
        };
        assert_eq!(why.told(), tr("why-no-comp"));
    }

    #[test]
    fn presets_follow_file_names() {
        assert_eq!(
            Preset::for_path(std::path::Path::new("a.mov")),
            Preset::PRORES_422_HQ
        );
        assert_eq!(
            Preset::for_path(std::path::Path::new("a.MP4")),
            Preset::H264
        );
        assert_eq!(
            Preset::for_path(std::path::Path::new("a.exr")),
            Preset(Kind::Exr)
        );
        let all = || Preset::GROUPS.into_iter().flatten().copied();
        // All that there is, each once and by a name of its own.
        for (name, kind) in mish_export::KINDS {
            assert_eq!(all().filter(|p| p.0 == kind).count(), 1, "{name}");
        }
        let names: std::collections::BTreeSet<_> = all().map(Preset::label_key).collect();
        assert_eq!(names.len(), all().count());
        for p in all() {
            let file = std::path::Path::new("a").with_extension(p.extension());
            assert_eq!(Preset::for_path(&file).extension(), p.extension(), "{p:?}");
        }
    }
}
