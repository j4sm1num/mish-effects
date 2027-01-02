// SPDX-License-Identifier: GPL-3.0-only
//! Footage sound from the media helper, cached in one-second chunks.
//!
//! Reads block on the helper, so they run on the mixing thread, never on the device
//! callback or the interface thread. Looping footage repeats its sound with its pictures.

use crate::mix::Pcm;
use mish_core::project::{Footage, ItemKind};
use mish_core::{Id, Project};
use mish_media::client::{Handle, MediaClient, OpenOptions};
use mish_media::proto::MediaInfo;
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::{Arc, Mutex};

/// Chunks kept in memory: two minutes of stereo at 48 kHz is about 46 MB.
const MAX_CHUNKS: usize = 120;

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
    chunks: HashMap<(Id, i64), Arc<Vec<f32>>>,
    order: VecDeque<(Id, i64)>,
}

impl Inner {
    /// Forget what was heard of an item.
    fn forget(&mut self, id: Id) {
        self.chunks.retain(|(i, _), _| *i != id);
        self.order.retain(|(i, _)| *i != id);
    }
}

pub struct FootageAudio {
    rate: u32,
    inner: Mutex<Inner>,
}

impl std::fmt::Debug for FootageAudio {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FootageAudio")
            .field("rate", &self.rate)
            .finish()
    }
}

fn source_path(f: &Footage) -> &str {
    match (&f.proxy, f.use_proxy) {
        (Some(p), true) => p,
        _ => &f.path,
    }
}

impl FootageAudio {
    pub fn new(client: MediaClient, rate: u32) -> FootageAudio {
        FootageAudio {
            rate,
            inner: Mutex::new(Inner {
                client,
                items: HashMap::new(),
                chunks: HashMap::new(),
                order: VecDeque::new(),
            }),
        }
    }

    /// Follow the project: new footage is opened on first use, changed footage reopened.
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
            .filter(|(id, e)| {
                current.get(id).is_none_or(|f| {
                    source_path(f) != source_path(&e.footage)
                        || f.path != e.footage.path
                        || f.sequence != e.footage.sequence
                })
            })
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
            inner.forget(id);
        }
        for (id, f) in current {
            match inner.items.get_mut(&id) {
                Some(e) => {
                    let other = e.footage.sound_tracks != f.sound_tracks;
                    e.footage = f.clone();
                    if other {
                        inner.forget(id);
                    }
                }
                None => {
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
    }

    /// Why an item has no sound, if opening it failed.
    pub fn error(&self, item: Id) -> Option<String> {
        self.inner.lock().ok()?.items.get(&item)?.error.clone()
    }

    fn ensure_open(inner: &mut Inner, item: Id) {
        let Some(e) = inner.items.get_mut(&item) else {
            return;
        };
        let path = source_path(&e.footage).to_owned();
        // A file that was missing and has appeared since is opened again.
        if e.error.is_some() && e.missing && Path::new(&path).exists() {
            e.error = None;
            e.missing = false;
        }
        if e.opened.is_none() && e.error.is_none() {
            let opts = OpenOptions {
                sequence: None,
                hardware: false,
            };
            match inner.client.open(Path::new(&path), opts.clone()) {
                // A proxy without sound: the file it stands for is heard, if it is there.
                Ok((h, info)) if info.audio.is_none() && path != e.footage.path => {
                    let own = inner.client.open(Path::new(&e.footage.path), opts);
                    let own = own.ok().filter(|(_, i)| i.audio.is_some());
                    e.opened = Some(match own {
                        Some(own) => {
                            inner.client.close(h);
                            own
                        }
                        None => (h, info),
                    });
                }
                Ok(o) => e.opened = Some(o),
                Err(err) => {
                    e.error = Some(err.to_string());
                    e.missing = !Path::new(&path).exists();
                }
            }
        }
    }

    fn chunk(inner: &mut Inner, rate: u32, item: Id, k: i64) -> Option<Arc<Vec<f32>>> {
        if let Some(c) = inner.chunks.get(&(item, k)) {
            return Some(c.clone());
        }
        Self::ensure_open(inner, item);
        let e = inner.items.get(&item)?;
        let (h, info) = e.opened.as_ref()?;
        info.audio.as_ref()?;
        let h = *h;
        let tracks = mish_media::source::heard_tracks(info, &e.footage);
        let mut buf = vec![0.0f32; 2 * rate as usize];
        if let Err(err) =
            inner
                .client
                .tracks(h, tracks.as_deref(), k * i64::from(rate), rate, &mut buf)
        {
            if let Some(e) = inner.items.get_mut(&item) {
                e.error = Some(err.to_string());
            }
            return None;
        }
        let c = Arc::new(buf);
        inner.chunks.insert((item, k), c.clone());
        inner.order.push_back((item, k));
        while inner.order.len() > MAX_CHUNKS {
            if let Some(old) = inner.order.pop_front() {
                inner.chunks.remove(&old);
            }
        }
        Some(c)
    }
}

impl Pcm for FootageAudio {
    fn follow(&self, project: &Project) {
        self.sync(project);
    }

    fn read(&self, item: Id, start: i64, out: &mut [f32]) -> bool {
        out.fill(0.0);
        let Ok(mut g) = self.inner.lock() else {
            return false;
        };
        let inner = &mut *g;
        Self::ensure_open(inner, item);
        let Some(e) = inner.items.get(&item) else {
            return false;
        };
        let loops = i64::from(e.footage.loops.max(1));
        let rate = i64::from(self.rate);
        // One pass of the footage, in samples (pictures decide its length when present).
        let pass = e.opened.as_ref().map(|(_, info)| {
            let footage = Footage {
                frame_rate: None,
                ..e.footage.clone()
            };
            let secs = info
                .video
                .as_ref()
                .filter(|v| !v.still)
                .map(|v| mish_media::source::video_duration(v, &footage))
                .or(info.audio.as_ref().map(|a| a.duration))
                .unwrap_or(0.0);
            (secs * self.rate as f64).round() as i64
        });
        let n = out.len() / 2;
        let mut any = false;
        let mut i = 0usize;
        while i < n {
            let s = start + i as i64;
            // Map through loops: the file sample, and how many samples stay contiguous.
            let (file_s, run) = match pass {
                Some(p) if p > 0 && loops > 1 && s >= p && s < p * loops => {
                    let f = s.rem_euclid(p);
                    (f, (p - f) as usize)
                }
                Some(p) if p > 0 && loops > 1 && s < p => (s, (p - s) as usize),
                _ => (s, n - i),
            };
            let run = run.min(n - i).max(1);
            let mut j = 0usize;
            while j < run {
                let pos = file_s + j as i64;
                let k = pos.div_euclid(rate);
                let off = pos.rem_euclid(rate) as usize;
                let take = (rate as usize - off).min(run - j);
                if let Some(c) = Self::chunk(inner, self.rate, item, k) {
                    any = true;
                    out[2 * (i + j)..2 * (i + j + take)]
                        .copy_from_slice(&c[2 * off..2 * (off + take)]);
                } else if inner.items.get(&item).is_none_or(|e| e.opened.is_none()) {
                    return false;
                }
                j += take;
            }
            i += run;
        }
        any
    }
}
