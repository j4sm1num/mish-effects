// SPDX-License-Identifier: GPL-3.0-only
//! Proxies made in the background, one after another. Work goes on meanwhile, with the files
//! themselves; when a proxy is done its footage is shown from it.

use crate::files::Progress;
use crate::gone::Gone;
use crate::worker::Worker;
use mish_core::Id;
use mish_core::project::Footage;
use mish_export::ExportError;
use mish_export::proxy::{self, FOLDER, Made};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

/// What is to be made.
#[derive(Clone, Debug)]
pub struct Job {
    /// Which project it is of, as the window counts them.
    pub project: u64,
    pub item: Id,
    /// Of the item, for messages.
    pub name: String,
    /// As it was when the proxy was asked for.
    pub footage: Footage,
    /// Where the folder for proxies may be, the best place first.
    pub places: Vec<PathBuf>,
}

#[derive(Debug, Default)]
struct Shared {
    done: AtomicU64,
    all: AtomicU64,
    stop: AtomicBool,
}

struct Running {
    job: Job,
    shared: Arc<Shared>,
    news: Receiver<Result<Made, ExportError>>,
    /// Waited for when this is dropped.
    _worker: Worker,
}

pub struct Proxies {
    ctx: egui::Context,
    waiting: VecDeque<Job>,
    running: Option<Running>,
}

/// The first of these places that can be written in, with the folder made there. A card from a
/// camera or a disk of the network often cannot.
fn place(places: &[PathBuf]) -> Result<PathBuf, ExportError> {
    let mut why = std::io::Error::from(std::io::ErrorKind::NotFound);
    for p in places {
        let dir = p.join(FOLDER);
        let new = !dir.exists();
        let probe = dir.join(format!(".{}", std::process::id()));
        let tried = std::fs::create_dir_all(&dir).and_then(|()| std::fs::File::create(&probe));
        match tried {
            Ok(file) => {
                drop(file);
                let _ = std::fs::remove_file(probe);
                return Ok(dir);
            }
            Err(e) => why = e,
        }
        if new {
            // Only if nothing is in it.
            let _ = std::fs::remove_dir(&dir);
        }
    }
    Err(why.into())
}

/// Whether a proxy can be made of this footage: a film or a sequence that is there, and has none
/// or one that is not there any more.
pub fn wanted(f: &Footage, gone: &Gone) -> bool {
    let moves = f.meta.as_ref().is_none_or(|m| m.has_video && !m.still);
    let none = f.proxy.as_ref().is_none_or(|p| gone.is_lost(p));
    moves && none && !gone.is_lost(&f.path)
}

/// Takes away a proxy that nobody uses: one that was just made.
pub fn discard(made: &Path) {
    let folder = made
        .parent()
        .filter(|_| mish_core::frames::is_picture(made));
    let _ = match folder {
        Some(pictures) => std::fs::remove_dir_all(pictures),
        None => std::fs::remove_file(made),
    };
}

impl Proxies {
    pub fn new(ctx: egui::Context) -> Proxies {
        Proxies {
            ctx,
            waiting: VecDeque::new(),
            running: None,
        }
    }

    /// Whether a proxy of this item is being made or waits for it.
    pub fn has(&self, item: Id) -> bool {
        let now = self.running.iter().map(|r| &r.job);
        now.chain(&self.waiting).any(|j| j.item == item)
    }

    pub fn add(&mut self, job: Job) {
        self.waiting.push_back(job);
    }

    /// What is being made, how far it is, and how many wait.
    pub fn now(&self) -> Option<(&str, Progress, usize)> {
        let r = self.running.as_ref()?;
        let progress = Progress {
            done: r.shared.done.load(Ordering::Relaxed),
            all: r.shared.all.load(Ordering::Relaxed),
        };
        Some((&r.job.name, progress, self.waiting.len()))
    }

    /// Ends all of it. The one being made says so when it has ended.
    pub fn stop(&mut self) {
        self.waiting.clear();
        if let Some(r) = &self.running {
            r.shared.stop.store(true, Ordering::Relaxed);
        }
    }

    /// Once a frame: what has ended since, and the next one begins.
    pub fn poll(&mut self) -> Option<(Job, Result<Made, ExportError>)> {
        let over = match &self.running {
            Some(r) => match r.news.try_recv() {
                Ok(made) => Some(made),
                Err(mpsc::TryRecvError::Empty) => return None,
                // The thread is gone without a word.
                Err(mpsc::TryRecvError::Disconnected) => {
                    Some(Err(std::io::Error::other("the thread ended").into()))
                }
            },
            None => None,
        };
        let over = over.and_then(|made| Some((self.running.take()?.job, made)));
        let failed = self.waiting.pop_front().and_then(|job| self.start(job));
        // If both ended at once the older news goes first; the other one could not begin.
        over.or(failed)
    }

    fn start(&mut self, job: Job) -> Option<(Job, Result<Made, ExportError>)> {
        let shared = Arc::new(Shared::default());
        let (tx, news) = mpsc::channel();
        let (own, ctx, of) = (shared.clone(), self.ctx.clone(), job.clone());
        let worker = Worker::spawn("mish-proxies", move || {
            let mut shown = Instant::now();
            let mut on = |done, all| {
                own.done.store(done, Ordering::Relaxed);
                own.all.store(all, Ordering::Relaxed);
                if shown.elapsed() > Duration::from_millis(200) {
                    shown = Instant::now();
                    ctx.request_repaint();
                }
                !own.stop.load(Ordering::Relaxed)
            };
            let made = place(&of.places).and_then(|dir| proxy::make(&of.footage, &dir, &mut on));
            // Nobody may be there to hear of it: the window was closed, or has another project.
            if own.stop.load(Ordering::Relaxed)
                && let Ok(made) = &made
            {
                discard(&made.path);
                let _ = tx.send(Err(ExportError::Stopped));
            } else {
                let _ = tx.send(made);
            }
            ctx.request_repaint();
        });
        match worker {
            Ok(worker) => {
                self.running = Some(Running {
                    job,
                    shared,
                    news,
                    _worker: worker,
                });
                None
            }
            Err(e) => Some((job, Err(e.into()))),
        }
    }
}

impl Drop for Proxies {
    fn drop(&mut self) {
        self.stop();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_place_that_can_be_written_in_is_taken() {
        let dir = std::env::temp_dir().join(format!("mish-place-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        // No folder can be made in a file.
        let file = dir.join("file");
        std::fs::write(&file, b"").expect("write");
        let found = place(&[file.clone(), dir.clone()]).expect("a place");
        assert_eq!(found, dir.join(FOLDER));
        assert_eq!(std::fs::read_dir(&found).expect("read").count(), 0);
        assert!(place(&[file]).is_err());
        std::fs::remove_dir_all(&dir).expect("remove");
    }
}
