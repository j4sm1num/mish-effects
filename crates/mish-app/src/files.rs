// SPDX-License-Identifier: GPL-3.0-only
//! Native file dialogs, and the work that follows them on a background thread: opening a
//! project and reading media files for import. The interface keeps drawing while files
//! are read; results come back through [`Jobs::poll`].

use crate::i18n::tr;
use crate::session::{Access, OpenError, Session};
use mish_core::project::Footage;
use mish_media::client::{MediaClient, OpenOptions};
use mish_project::store::Store;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, Sender};

/// File types offered for import, by extension.
pub const MEDIA: &[&str] = &[
    "mp4", "mov", "m4v", "mkv", "webm", "mxf", "avi", "ts", "m2ts", "mts", "mpg", "mpeg", "png",
    "jpg", "jpeg", "tif", "tiff", "dpx", "exr", "webp", "bmp", "gif", "wav", "aif", "aiff", "mp3",
    "m4a", "aac", "flac", "opus", "ogg",
];

pub fn pick_project() -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title(tr("dialog-open-title"))
        .add_filter(tr("dialog-filter-project"), &["mish"])
        .pick_file()
}

/// Where to save; `title` names a project that has no file yet.
pub fn pick_save(current: Option<&Path>, title: &str) -> Option<PathBuf> {
    let mut d = rfd::FileDialog::new()
        .set_title(tr("dialog-save-title"))
        .add_filter(tr("dialog-filter-project"), &["mish"]);
    match current {
        Some(p) => {
            if let Some(dir) = p.parent() {
                d = d.set_directory(dir);
            }
            if let Some(name) = p.file_name() {
                d = d.set_file_name(name.to_string_lossy());
            }
        }
        None => d = d.set_file_name(format!("{title}.mish")),
    }
    d.save_file().map(|p| {
        if p.extension().is_some() {
            p
        } else {
            p.with_extension("mish")
        }
    })
}

/// Where to write a render: a movie, image sequence or sound file.
pub fn pick_export(name: &str) -> Option<PathBuf> {
    rfd::FileDialog::new()
        .set_title(tr("dialog-export-title"))
        .add_filter("MP4", &["mp4"])
        .add_filter("QuickTime", &["mov"])
        .add_filter("PNG", &["png"])
        .add_filter("OpenEXR", &["exr"])
        .add_filter("WAV", &["wav"])
        .set_file_name(format!("{name}.mp4"))
        .save_file()
}

pub fn pick_media() -> Vec<PathBuf> {
    rfd::FileDialog::new()
        .set_title(tr("dialog-import-title"))
        .add_filter(tr("dialog-filter-media"), MEDIA)
        .add_filter(tr("dialog-filter-all"), &["*"])
        .pick_files()
        .unwrap_or_default()
}

/// A file read for import: its footage item and name, or why it could not be read.
pub type Imported = (PathBuf, Result<(String, Footage), String>);

pub enum Done {
    Opened(PathBuf, Result<Box<Session>, OpenError>),
    /// Projects never saved that a killed program left behind.
    LeftBehind(Vec<Session>),
    Imported(Vec<Imported>),
}

/// Background work started from the interface.
pub struct Jobs {
    tx: Sender<Done>,
    rx: Receiver<Done>,
    ctx: egui::Context,
    running: usize,
}

impl Jobs {
    pub fn new(ctx: egui::Context) -> Jobs {
        let (tx, rx) = mpsc::channel();
        Jobs {
            tx,
            rx,
            ctx,
            running: 0,
        }
    }

    pub fn busy(&self) -> bool {
        self.running > 0
    }

    fn spawn(&mut self, work: impl FnOnce() -> Done + Send + 'static) {
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        self.running += 1;
        let started = std::thread::Builder::new()
            .name("mish-files".into())
            .spawn(move || {
                let _ = tx.send(work());
                ctx.request_repaint();
            });
        if started.is_err() {
            self.running -= 1;
        }
    }

    /// Open a copy of a project that has no file: of `source`, which is `original` or an
    /// earlier version of it.
    pub fn open_copy(
        &mut self,
        source: PathBuf,
        original: PathBuf,
        name: String,
        store: Option<Store>,
    ) {
        self.spawn(move || {
            let r = Session::copy(&source, &original, name, store).map(Box::new);
            Done::Opened(source, r)
        });
    }

    /// Look for projects that were never saved.
    pub fn look_for_unsaved(&mut self, store: Store) {
        self.spawn(move || {
            let places = store.left_behind().into_iter();
            Done::LeftBehind(
                places
                    .filter_map(|p| Session::left_behind(p, store.clone()))
                    .collect(),
            )
        });
    }

    /// Open a project; `saved` leaves out changes a journal has that were not saved.
    pub fn open(&mut self, path: PathBuf, saved: bool, access: Access) {
        self.spawn(move || {
            let open = if saved {
                Session::open_saved
            } else {
                Session::open
            };
            let r = open(&path, &access).map(Box::new);
            Done::Opened(path, r)
        });
    }

    /// Read media files for import. `managed`: the project manages colour, so files'
    /// colour tags are used.
    pub fn import(&mut self, paths: Vec<PathBuf>, managed: bool) {
        self.spawn(move || {
            let mut client = match MediaClient::new() {
                Ok(c) => c,
                Err(e) => {
                    let why = e.to_string();
                    return Done::Imported(
                        paths.into_iter().map(|p| (p, Err(why.clone()))).collect(),
                    );
                }
            };
            Done::Imported(
                paths
                    .into_iter()
                    .map(|p| {
                        let r = read(&mut client, &p, managed);
                        (p, r)
                    })
                    .collect(),
            )
        });
    }

    /// Finished work, newest last.
    pub fn poll(&mut self) -> Vec<Done> {
        let done: Vec<Done> = self.rx.try_iter().collect();
        self.running = self.running.saturating_sub(done.len());
        done
    }
}

fn read(client: &mut MediaClient, path: &Path, managed: bool) -> Result<(String, Footage), String> {
    let abs = std::fs::canonicalize(path).map_err(|e| e.to_string())?;
    let (h, info) = client
        .open(
            &abs,
            OpenOptions {
                sequence: None,
                hardware: false,
            },
        )
        .map_err(|e| e.to_string())?;
    client.close(h);
    let footage = mish_media::source::footage_for(&abs.to_string_lossy(), None, &info, managed);
    let name = abs
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    Ok((name, footage))
}
