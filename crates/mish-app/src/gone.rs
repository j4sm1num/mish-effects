// SPDX-License-Identifier: GPL-3.0-only
//! Which files of the project are not there. Disks can be slow or asleep, so they are
//! looked at in the background: when the project uses other files than before, and when
//! the user comes back to the window.

use mish_core::Project;
use mish_core::project::{Footage, ItemKind};
use std::collections::HashSet;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};

pub struct Gone {
    files: HashSet<String>,
    /// The project and its revision whose files were looked at last.
    seen: Option<(u64, u64)>,
    paths: u64,
    running: bool,
    /// Look once more when the running look is over.
    again: bool,
    tx: Sender<HashSet<String>>,
    rx: Receiver<HashSet<String>>,
}

impl Default for Gone {
    fn default() -> Gone {
        let (tx, rx) = mpsc::channel();
        Gone {
            files: HashSet::new(),
            seen: None,
            paths: 0,
            running: false,
            again: false,
            tx,
            rx,
        }
    }
}

fn footage(p: &Project) -> impl Iterator<Item = &Footage> {
    p.items.values().filter_map(|i| match &i.kind {
        ItemKind::Footage(f) => Some(f),
        _ => None,
    })
}

fn paths(p: &Project) -> impl Iterator<Item = &String> {
    footage(p).flat_map(|f| std::iter::once(&f.path).chain(&f.proxy))
}

impl Gone {
    /// Once a frame. `project` tells one project from another.
    pub fn follow(&mut self, ctx: &egui::Context, p: &Project, project: u64, revision: u64) {
        if let Some(files) = self.rx.try_iter().last() {
            self.files = files;
            self.running = false;
        }
        let back = ctx.input(|i| {
            let focus = |e: &egui::Event| matches!(e, egui::Event::WindowFocused(true));
            i.raw.events.iter().any(focus)
        });
        let mut changed = back || self.again;
        if self.seen != Some((project, revision)) {
            self.seen = Some((project, revision));
            let mut h = DefaultHasher::new();
            paths(p).for_each(|p| p.hash(&mut h));
            let paths = h.finish();
            changed |= paths != self.paths;
            self.paths = paths;
        }
        self.again = changed && self.running;
        if !changed || self.running {
            return;
        }
        let all: HashSet<String> = paths(p).cloned().collect();
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        let look = move || {
            let gone = all.into_iter().filter(|p| !Path::new(p).exists());
            let _ = tx.send(gone.collect());
            ctx.request_repaint();
        };
        let thread = std::thread::Builder::new().name("mish-gone".into());
        self.running = thread.spawn(look).is_ok();
    }

    /// The file that is shown for this footage is not there.
    pub fn is_gone(&self, f: &Footage) -> bool {
        let shown = f.proxy.as_ref().filter(|_| f.use_proxy);
        self.files.contains(shown.unwrap_or(&f.path))
    }

    /// How many items have a file, their own or a proxy, that is not there.
    pub fn count(&self, p: &Project) -> usize {
        if self.files.is_empty() {
            return 0;
        }
        let lost = |f: &&Footage| {
            let mut files = std::iter::once(&f.path).chain(&f.proxy);
            files.any(|p| self.files.contains(p))
        };
        footage(p).filter(lost).count()
    }
}
