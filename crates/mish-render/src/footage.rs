// SPDX-License-Identifier: GPL-3.0-only
//! Footage pictures from the media helper.
//!
//! [`FootageMedia`] implements [`Media`] for the engine: it follows the project's footage
//! items, opens files through `mish_media::MediaClient`, applies the footage timing rules
//! (`mish_media::source`) and hands the decoded frames to the engine as they are. Fields are
//! separated and rotated phone video is turned upright on the graphics card. A proxy is scaled up to the size
//! of the file it stands in for, so layers keep their geometry. A file that cannot be
//! read leaves the layer empty and reports why through [`FootageMedia::error`].

use crate::engine::{Image, Media, Pixels, Planes};
use mish_core::project::{Footage, ItemKind};
use mish_core::{Id, Project};
use mish_media::client::{Handle, MediaClient, OpenOptions};
use mish_media::proto::MediaInfo;
use mish_media::source::{self, Pick};
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Decoded frames kept for reuse (a few: a proxy scaled up takes 16 bytes a pixel).
const KEEP: usize = 6;
/// But not more than this together, besides the last one: a large photograph is a gigabyte.
const KEEP_BYTES: u64 = 1 << 30;

struct Entry {
    footage: Footage,
    opened: Option<(Handle, MediaInfo)>,
    error: Option<String>,
    /// The error was a missing file: it is tried again once the file is there.
    missing: bool,
}

struct Inner {
    client: MediaClient,
    items: HashMap<Id, Entry>,
    frames: VecDeque<((Id, Pick), Arc<Image>)>,
    hardware: bool,
}

pub struct FootageMedia {
    inner: Mutex<Inner>,
}

impl std::fmt::Debug for FootageMedia {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FootageMedia").finish_non_exhaustive()
    }
}

pub(crate) fn source_path(f: &Footage) -> &str {
    match (&f.proxy, f.use_proxy) {
        (Some(p), true) => p,
        _ => &f.path,
    }
}

fn same_file(a: &Footage, b: &Footage) -> bool {
    source_path(a) == source_path(b) && a.sequence == b.sequence && a.use_proxy == b.use_proxy
}

impl FootageMedia {
    pub fn new(client: MediaClient) -> FootageMedia {
        FootageMedia {
            inner: Mutex::new(Inner {
                client,
                items: HashMap::new(),
                frames: VecDeque::new(),
                hardware: true,
            }),
        }
    }

    /// Software decoding only (bit-exact references, machines with flaky drivers).
    pub fn software_only(self) -> FootageMedia {
        if let Ok(mut g) = self.inner.lock() {
            g.hardware = false;
        }
        self
    }

    /// Follow the project's footage items. Changed files are reopened on next use.
    pub fn sync(&self, project: &Project) {
        let Ok(mut g) = self.inner.lock() else {
            return;
        };
        let inner = &mut *g;
        let current: HashMap<Id, &Footage> = project
            .items
            .iter()
            .filter_map(|(id, it)| match &it.kind {
                ItemKind::Footage(f) => Some((*id, f)),
                _ => None,
            })
            .collect();
        let stale: Vec<Id> = inner
            .items
            .iter()
            .filter(|(id, e)| current.get(id).is_none_or(|f| !same_file(f, &e.footage)))
            .map(|(id, _)| *id)
            .collect();
        for id in stale {
            if let Some(Entry {
                opened: Some((h, _)),
                ..
            }) = inner.items.remove(&id)
            {
                inner.client.close(h);
            }
            inner.frames.retain(|((i, _), _)| *i != id);
        }
        for (id, f) in current {
            if let Some(e) = inner.items.get_mut(&id) {
                if e.footage != *f {
                    // Same file, new interpretation: cached pictures may be wrong.
                    inner.frames.retain(|((i, _), _)| *i != id);
                }
                e.footage = f.clone();
            } else {
                inner.items.insert(
                    id,
                    Entry {
                        footage: f.clone(),
                        opened: None,
                        error: None,
                        missing: false,
                    },
                );
            }
        }
    }

    /// Stop the helper process now. The next frame starts a new one (used when the user
    /// cancels everything, and by tests).
    pub fn kill_helper(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.client.kill_helper();
        }
    }

    /// Forget decoded frames (memory pressure, tests).
    pub fn clear_cache(&self) {
        if let Ok(mut g) = self.inner.lock() {
            g.frames.clear();
        }
    }

    /// How many times the helper had to be restarted.
    pub fn helper_restarts(&self) -> u32 {
        self.inner.lock().map_or(0, |g| g.client.restarts())
    }

    /// Why an item shows nothing, if it could not be read.
    pub fn error(&self, item: Id) -> Option<String> {
        self.inner.lock().ok()?.items.get(&item)?.error.clone()
    }

    /// What the file holds, once opened.
    pub fn info(&self, item: Id) -> Option<MediaInfo> {
        let mut g = self.inner.lock().ok()?;
        let inner = &mut *g;
        open(inner, item);
        inner
            .items
            .get(&item)?
            .opened
            .as_ref()
            .map(|(_, i)| i.clone())
    }
}

fn open(inner: &mut Inner, item: Id) {
    let hardware = inner.hardware;
    let Some(e) = inner.items.get_mut(&item) else {
        return;
    };
    let path = source_path(&e.footage).to_owned();
    if e.opened.is_some() {
        return;
    }
    if e.error.is_some() {
        // A file that was missing and has appeared since (copied in, drive mounted)
        // is opened again; other failures stay until the footage changes.
        if !(e.missing && Path::new(&path).exists()) {
            return;
        }
        e.error = None;
        e.missing = false;
    }
    let opts = OpenOptions {
        sequence: source::opened_sequence(&e.footage),
        hardware,
    };
    match inner.client.open(Path::new(&path), opts) {
        Ok(o) if o.1.video.is_some() => e.opened = Some(o),
        Ok(_) => e.error = Some(format!("{path} has no pictures")),
        Err(err) => {
            e.error = Some(err.to_string());
            e.missing = !Path::new(&path).exists();
        }
    }
}

/// Bilinear resize of straight RGBA (proxies up to their original size).
fn resize(px: &[f32], w: u32, h: u32, nw: u32, nh: u32) -> Vec<f32> {
    let mut out = vec![0.0; nw as usize * nh as usize * 4];
    let (sx, sy) = (f64::from(w) / f64::from(nw), f64::from(h) / f64::from(nh));
    for y in 0..nh as usize {
        let fy = ((y as f64 + 0.5) * sy - 0.5).clamp(0.0, f64::from(h - 1));
        let (y0, ty) = (fy.floor() as usize, (fy - fy.floor()) as f32);
        let y1 = (y0 + 1).min(h as usize - 1);
        for x in 0..nw as usize {
            let fx = ((x as f64 + 0.5) * sx - 0.5).clamp(0.0, f64::from(w - 1));
            let (x0, tx) = (fx.floor() as usize, (fx - fx.floor()) as f32);
            let x1 = (x0 + 1).min(w as usize - 1);
            for c in 0..4 {
                let at = |xx: usize, yy: usize| px[(yy * w as usize + xx) * 4 + c];
                let top = at(x0, y0) + (at(x1, y0) - at(x0, y0)) * tx;
                let bot = at(x0, y1) + (at(x1, y1) - at(x0, y1)) * tx;
                out[(y * nw as usize + x) * 4 + c] = top + (bot - top) * ty;
            }
        }
    }
    out
}

/// A proxy as large as the file it stands in for.
// TODO(TopNots): of a picture of 20 000 pixels a side this is 6 GB. The layer could scale the
// proxy instead, if the plan knew its size.
fn fitted(img: Image, target: Option<(u32, u32)>) -> Option<Image> {
    let Some((w, h)) = target.filter(|t| *t != (img.width, img.height)) else {
        return Some(img);
    };
    let img = match img.pixels() {
        Pixels::Planes(p) => p.to_rgba()?,
        Pixels::Rgba(_) => img,
    };
    let Pixels::Rgba(px) = img.pixels() else {
        return None;
    };
    Some(Image::new(w, h, resize(px, img.width, img.height, w, h)))
}

impl Media for FootageMedia {
    fn frame(&self, item: Id, seconds: f64) -> Option<Arc<Image>> {
        let mut g = self.inner.lock().ok()?;
        let inner = &mut *g;
        open(inner, item);
        let e = inner.items.get(&item)?;
        let (h, info) = e.opened.as_ref()?;
        let video = info.video.as_ref()?;
        let pick = source::pick(video, &e.footage, seconds);
        if let Some((_, img)) = inner.frames.iter().find(|(k, _)| *k == (item, pick)) {
            return Some(img.clone());
        }
        let h = *h;
        let rotation = video.rotation;
        let target = e
            .footage
            .meta
            .as_ref()
            .filter(|m| e.footage.use_proxy && m.width > 0 && m.height > 0)
            .map(|m| (m.width, m.height));
        let decoded = inner.client.video(h, pick.frame, |desc, payload| {
            let planes = Planes::new(desc, payload, rotation, pick.field)?;
            Image::from_planes(planes).and_then(|i| fitted(i, target))
        });
        let img = match decoded {
            Ok(Some(v)) => Arc::new(v),
            Ok(None) => {
                if let Some(e) = inner.items.get_mut(&item) {
                    e.error = Some("frame layout not understood".into());
                }
                return None;
            }
            Err(err) => {
                if let Some(e) = inner.items.get_mut(&item) {
                    e.error = Some(err.to_string());
                }
                return None;
            }
        };
        if let Some(e) = inner.items.get_mut(&item) {
            e.error = None;
        }
        inner.frames.push_back(((item, pick), img.clone()));
        let bytes =
            |all: &VecDeque<(_, Arc<Image>)>| all.iter().map(|(_, i)| i.bytes()).sum::<u64>();
        while inner.frames.len() > KEEP
            || inner.frames.len() > 1 && bytes(&inner.frames) > KEEP_BYTES
        {
            inner.frames.pop_front();
        }
        Some(img)
    }
}
