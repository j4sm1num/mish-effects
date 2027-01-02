// SPDX-License-Identifier: GPL-3.0-only
//! Which files, fonts and colour tables of the project are not there. Disks can be slow or asleep, so they
//! are looked at in the background: when the project uses other files or fonts than before,
//! and when the user comes back to the window.

use crate::effects::table;
use mish_core::layer::props;
use mish_core::project::{Footage, ItemKind};
use mish_core::property::path;
use mish_core::{Layer, LayerKind, Project, Value};
use std::collections::hash_map::DefaultHasher;
use std::collections::{BTreeSet, HashSet};
use std::hash::{Hash, Hasher};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};

/// What was not found.
#[derive(Debug, Default)]
struct Lost {
    files: HashSet<String>,
    fonts: BTreeSet<String>,
    tables: table::Bad,
}

pub struct Gone {
    lost: Lost,
    /// The project and its revision whose files were looked at last.
    seen: Option<(u64, u64)>,
    paths: u64,
    running: bool,
    /// Look once more when the running look is over.
    again: bool,
    tx: Sender<Lost>,
    rx: Receiver<Lost>,
}

impl Default for Gone {
    fn default() -> Gone {
        let (tx, rx) = mpsc::channel();
        Gone {
            lost: Lost::default(),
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

/// The fonts a layer is set in, one for each keyframe if they change, and those of its parts.
pub fn fonts_of(l: &Layer) -> Vec<&String> {
    let LayerKind::Text { letters, .. } = &l.kind else {
        return Vec::new();
    };
    let prop = l.props.get(&path(&[props::TEXT, props::FONT]));
    let whole = prop.into_iter().flat_map(|prop| {
        let own = std::iter::once(&prop.value).filter(|_| prop.keys.is_empty());
        prop.keys.iter().map(|k| &k.value).chain(own)
    });
    let parts = letters
        .spans()
        .iter()
        .filter_map(|s| s.own.get(props::FONT));
    whole
        .chain(parts)
        .filter_map(|v| match v {
            Value::Text(font) => Some(font),
            _ => None,
        })
        .collect()
}

fn fonts(p: &Project) -> impl Iterator<Item = &String> {
    p.comps()
        .flat_map(|(_, _, c)| c.layers.values())
        .flat_map(fonts_of)
}

/// There is nothing to render this footage from: a render takes the file itself, and the proxy only
/// in its place. `lost` says which files are not there.
pub fn leaves_hole(f: &Footage, lost: impl Fn(&str) -> bool) -> bool {
    lost(&f.path) && lost(shown(f))
}

/// The file that is shown for footage: its own, or a proxy.
fn shown(f: &Footage) -> &String {
    let proxy = f.proxy.as_ref().filter(|_| f.use_proxy);
    proxy.unwrap_or(&f.path)
}

impl Gone {
    /// Once a frame. `project` tells one project from another.
    pub fn follow(&mut self, ctx: &egui::Context, p: &Project, project: u64, revision: u64) {
        if let Some(lost) = self.rx.try_iter().last() {
            table::tell(ctx, lost.tables.clone());
            self.lost = lost;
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
            fonts(p).for_each(|f| f.hash(&mut h));
            table::all(p).for_each(|t| t.hash(&mut h));
            let paths = h.finish();
            changed |= paths != self.paths;
            self.paths = paths;
        }
        self.again = changed && self.running;
        if !changed || self.running {
            return;
        }
        let all: HashSet<String> = paths(p).cloned().collect();
        let set: BTreeSet<String> = fonts(p).cloned().collect();
        let tables: BTreeSet<String> = table::all(p).cloned().collect();
        let (tx, ctx) = (self.tx.clone(), ctx.clone());
        let look = move || {
            let files = all.into_iter().filter(|p| !Path::new(p).exists());
            let fonts = set.into_iter().filter(|f| !mish_text::is_available(f));
            let bad = tables
                .into_iter()
                .filter_map(|t| table::look(&t).map(|why| (t, why)));
            let _ = tx.send(Lost {
                tables: std::sync::Arc::new(bad.collect()),
                files: files.collect(),
                fonts: fonts.collect(),
            });
            ctx.request_repaint();
        };
        let thread = std::thread::Builder::new().name("mish-gone".into());
        self.running = thread.spawn(look).is_ok();
    }

    /// The file that is shown for this footage is not there.
    pub fn is_gone(&self, f: &Footage) -> bool {
        self.lost.files.contains(shown(f))
    }

    /// A file of the project is not there.
    pub fn is_lost(&self, file: &str) -> bool {
        self.lost.files.contains(file)
    }

    /// The fonts of the project that are not on this computer.
    pub fn fonts(&self) -> &BTreeSet<String> {
        &self.lost.fonts
    }

    /// How many items have a file, their own or a proxy, that is not there.
    pub fn count(&self, p: &Project) -> usize {
        if self.lost.files.is_empty() {
            return 0;
        }
        let lost = |f: &&Footage| {
            let mut files = std::iter::once(&f.path).chain(&f.proxy);
            files.any(|p| self.lost.files.contains(p))
        };
        footage(p).filter(lost).count()
    }
}
