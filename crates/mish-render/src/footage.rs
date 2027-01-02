// SPDX-License-Identifier: GPL-3.0-only
//! Footage pictures from the media helper.
//!
//! [`FootageMedia`] implements [`Media`] for the engine: it follows the project's footage
//! items, opens files through `mish_media::MediaClient`, applies the footage timing rules
//! (`mish_media::source`) and hands the decoded frames to the engine as they are. Fields are
//! separated and rotated phone video is turned upright on the graphics card. A proxy stays as
//! small as it is and says which size it stands in for, so layers keep their geometry. A
//! file that cannot be read leaves the layer empty and reports why through [`FootageMedia::error`].

use crate::engine::{Image, Media, Planes};
use mish_core::project::{Footage, ItemKind};
use mish_core::{Id, Project};
use mish_effects::RATE;
use mish_media::MediaError;
use mish_media::client::{Handle, MediaClient, OpenOptions};
use mish_media::objects::{Found, Wanted};
use mish_media::proto::{MediaInfo, VideoInfo};
use mish_media::source::{self, Pick};
use std::collections::{HashMap, VecDeque};
use std::path::Path;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// Decoded frames kept for reuse.
const KEEP: usize = 6;
/// But not more than this together, besides the last one: a large photograph is a gigabyte.
const KEEP_BYTES: u64 = 1 << 30;
/// Pictures of objects that are kept: the same frame is asked for again and again while something is
/// chosen in it.
const KEEP_OBJECTS: usize = 3;
/// Seconds of sound that are kept, for effects that show it.
const KEEP_SOUNDS: usize = 32;

struct Entry {
    footage: Footage,
    opened: Option<(Handle, MediaInfo)>,
    /// The file itself, for its sound, where a proxy without any is shown.
    heard: Option<(Handle, MediaInfo)>,
    error: Option<String>,
    /// The error was a missing file: it is tried again once the file is there.
    missing: bool,
}

/// The item, which second of the file, and its samples, left and right in turns.
type Second = ((Id, i64), Arc<Vec<f32>>);

struct Inner {
    client: MediaClient,
    items: HashMap<Id, Entry>,
    hardware: bool,
    /// Seconds of sound, by the item and which one of the file it is.
    sounds: VecDeque<Second>,
}

/// The objects of a frame, and what was asked for.
type Objects = ((Id, Pick, Wanted), Arc<Image>);

/// What can be taken while another thread waits for the helper.
#[derive(Default)]
struct Ready {
    /// How many are kept, if more than [`KEEP`].
    most: usize,
    frames: VecDeque<((Id, Pick), Arc<Image>)>,
    objects: VecDeque<Objects>,
    /// How an open file is read.
    files: HashMap<Id, (VideoInfo, Footage)>,
}

pub struct FootageMedia {
    /// Whoever has both takes this one first.
    inner: Mutex<Inner>,
    ready: Mutex<Ready>,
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
    source_path(a) == source_path(b)
        && a.sequence == b.sequence
        && a.use_proxy == b.use_proxy
        && (!a.use_proxy || a.path == b.path)
        && layer(a) == layer(b)
}

/// The layer that is asked for. A proxy need not have the layers of the file it stands for.
fn layer(f: &Footage) -> Option<&str> {
    f.layer.as_deref().filter(|_| !f.use_proxy)
}

impl Ready {
    fn forget(&mut self, item: Id) {
        self.frames.retain(|((i, _), _)| *i != item);
        self.objects.retain(|((i, ..), _)| *i != item);
        self.files.remove(&item);
    }

    fn frame(&self, item: Id, seconds: f64) -> Option<Arc<Image>> {
        let (video, footage) = self.files.get(&item)?;
        let pick = source::pick(video, footage, seconds);
        let mut all = self.frames.iter();
        all.find(|(k, _)| *k == (item, pick))
            .map(|(_, i)| i.clone())
    }

    fn keep(&mut self, key: (Id, Pick), img: Arc<Image>) {
        self.frames.push_back((key, img));
        let bytes =
            |all: &VecDeque<(_, Arc<Image>)>| all.iter().map(|(_, i)| i.bytes()).sum::<u64>();
        while self.frames.len() > KEEP.max(self.most)
            || self.frames.len() > 1 && bytes(&self.frames) > KEEP_BYTES
        {
            self.frames.pop_front();
        }
    }
}

impl FootageMedia {
    fn ready(&self) -> MutexGuard<'_, Ready> {
        self.ready.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn new(client: MediaClient) -> FootageMedia {
        FootageMedia {
            inner: Mutex::new(Inner {
                client,
                items: HashMap::new(),
                hardware: true,
                sounds: VecDeque::new(),
            }),
            ready: Mutex::default(),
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
        let mut ready = self.ready();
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
            if let Some(e) = inner.items.remove(&id) {
                for (h, _) in e.opened.into_iter().chain(e.heard) {
                    inner.client.close(h);
                }
            }
            inner.sounds.retain(|((i, _), _)| *i != id);
            ready.forget(id);
        }
        for (id, f) in current {
            if let Some(e) = inner.items.get_mut(&id) {
                if e.footage != *f {
                    // Same file, new interpretation: cached pictures may be wrong.
                    ready.forget(id);
                }
                if e.footage.sound_tracks != f.sound_tracks {
                    inner.sounds.retain(|((i, _), _)| *i != id);
                }
                e.footage = f.clone();
            } else {
                inner.items.insert(
                    id,
                    Entry {
                        footage: f.clone(),
                        opened: None,
                        heard: None,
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
        let mut ready = self.ready();
        ready.frames.clear();
        ready.objects.clear();
    }

    /// Keep so many decoded frames, for somebody who asks for them before they are needed. The
    /// limit of memory stays.
    pub fn keep_at_least(&self, frames: usize) {
        self.ready().most = frames;
    }

    /// How many times the helper had to be restarted.
    pub fn helper_restarts(&self) -> u32 {
        self.inner.lock().map_or(0, |g| g.client.restarts())
    }

    /// Why an item shows nothing, if it could not be read.
    pub fn error(&self, item: Id) -> Option<String> {
        self.inner.lock().ok()?.items.get(&item)?.error.clone()
    }

    /// The sets of objects in a frame, and which object of `set` is at a place, in parts of the
    /// picture. None if the frame could not be read.
    pub fn object_at(&self, item: Id, seconds: f64, set: &str, at: [f64; 2]) -> Option<Found> {
        let mut g = self.inner.lock().ok()?;
        let inner = &mut *g;
        let (h, pick, _) = picked(inner, item, seconds)?;
        inner.client.object_at(h, pick.frame, set, at).ok()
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
    let sound = e.footage.meta.as_ref().is_some_and(|m| !m.has_video);
    let layer = layer(&e.footage);
    match inner.client.open_layer(Path::new(&path), opts, layer) {
        Ok(o) if sound || o.1.video.is_some() => {
            if o.1.audio.is_none() && path != e.footage.path {
                let opts = OpenOptions {
                    sequence: None,
                    hardware: false,
                };
                let own = inner.client.open(Path::new(&e.footage.path), opts);
                e.heard = own.ok().filter(|(_, i)| i.audio.is_some());
            }
            e.opened = Some(o);
        }
        Ok(_) => e.error = Some(format!("{path} has no pictures")),
        Err(err) => {
            e.error = Some(err.to_string());
            e.missing = !Path::new(&path).exists();
        }
    }
}

/// The open file of an item, which frame of it is there at a time, and how it is turned.
fn picked(inner: &mut Inner, item: Id, seconds: f64) -> Option<(Handle, Pick, u16)> {
    open(inner, item);
    let e = inner.items.get(&item)?;
    let (h, info) = e.opened.as_ref()?;
    let video = info.video.as_ref()?;
    let pick = source::pick(video, &e.footage, seconds);
    Some((*h, pick, video.rotation))
}

/// One second of a file's sound. None if it has none, an error if it cannot be read.
fn second(inner: &mut Inner, item: Id, k: i64) -> Result<Option<Arc<Vec<f32>>>, ()> {
    if let Some((_, s)) = inner.sounds.iter().find(|(own, _)| *own == (item, k)) {
        return Ok(Some(s.clone()));
    }
    let Some(e) = inner.items.get(&item) else {
        return Err(());
    };
    let Some((h, info)) = e.heard.as_ref().or(e.opened.as_ref()) else {
        return Err(());
    };
    if info.audio.is_none() {
        return Ok(None);
    }
    let mut px = vec![0.0; 2 * RATE as usize];
    let start = k.saturating_mul(i64::from(RATE));
    let tracks = source::heard_tracks(info, &e.footage);
    let read = inner
        .client
        .tracks(*h, tracks.as_deref(), start, RATE, &mut px);
    read.map_err(drop)?;
    let made = Arc::new(px);
    inner.sounds.push_back(((item, k), made.clone()));
    if inner.sounds.len() > KEEP_SOUNDS {
        inner.sounds.pop_front();
    }
    Ok(Some(made))
}

impl Media for FootageMedia {
    fn sound(&self, item: Id, start: i64, out: &mut [f32]) -> bool {
        out.fill(0.0);
        let Ok(mut g) = self.inner.lock() else {
            return false;
        };
        let inner = &mut *g;
        open(inner, item);
        let Some(e) = inner.items.get(&item) else {
            return true;
        };
        let Some((_, info)) = e.heard.as_ref().or(e.opened.as_ref()) else {
            return false;
        };
        // Footage that loops sounds again with its pictures, as in the mix.
        let own = Footage {
            frame_rate: None,
            ..e.footage.clone()
        };
        let video = info.video.as_ref().filter(|v| !v.still);
        let long = video.map(|v| source::video_duration(v, &own));
        let long = long.or(info.audio.as_ref().map(|a| a.duration));
        let pass = (long.unwrap_or(0.0) * f64::from(RATE)).round() as i64;
        let all = pass.saturating_mul(i64::from(own.loops.max(1)));
        let rate = i64::from(RATE);
        let mut last: Option<(i64, Arc<Vec<f32>>)> = None;
        for (i, o) in out.chunks_exact_mut(2).enumerate() {
            let mut s = start.saturating_add(i as i64);
            if own.loops > 1 && pass <= s && s < all {
                s %= pass;
            }
            let (k, at) = (s.div_euclid(rate), s.rem_euclid(rate) as usize);
            if last.as_ref().is_none_or(|(own, _)| *own != k) {
                match second(inner, item, k) {
                    Ok(Some(made)) => last = Some((k, made)),
                    Ok(None) => return true,
                    Err(()) => return false,
                }
            }
            if let Some((_, px)) = &last {
                o.copy_from_slice(&px[2 * at..2 * at + 2]);
            }
        }
        true
    }

    fn objects(&self, item: Id, seconds: f64, wanted: &Wanted) -> Option<Arc<Image>> {
        let mut g = self.inner.lock().ok()?;
        let inner = &mut *g;
        let (h, pick, rotation) = picked(inner, item, seconds)?;
        let key = (item, pick, wanted.clone());
        if let Some((_, img)) = self.ready().objects.iter().find(|(k, _)| *k == key) {
            return Some(img.clone());
        }
        let read = inner
            .client
            .objects(h, pick.frame, wanted, |desc, payload| {
                Planes::new(desc, payload, rotation, pick.field).and_then(Image::from_planes)
            });
        let img = match read {
            Ok(img) => img?,
            // It has none, and will have none the next time.
            Err(MediaError::Helper { .. }) => Image::new(1, 1, vec![0.0; 4]),
            Err(_) => return None,
        };
        let img = Arc::new(img);
        let mut ready = self.ready();
        ready.objects.push_back((key, img.clone()));
        if ready.objects.len() > KEEP_OBJECTS {
            ready.objects.pop_front();
        }
        Some(img)
    }

    fn frame(&self, item: Id, seconds: f64) -> Option<Arc<Image>> {
        if let Some(img) = self.ready().frame(item, seconds) {
            return Some(img);
        }
        let mut g = self.inner.lock().ok()?;
        let inner = &mut *g;
        open(inner, item);
        let e = inner.items.get(&item)?;
        let (h, info) = e.opened.as_ref()?;
        let video = info.video.as_ref()?;
        let pick = source::pick(video, &e.footage, seconds);
        {
            // Another thread may have asked for it meanwhile.
            let mut ready = self.ready();
            let file = (video.clone(), e.footage.clone());
            ready.files.insert(item, file);
            if let Some(img) = ready.frame(item, seconds) {
                return Some(img);
            }
        }
        let h = *h;
        let rotation = video.rotation;
        let target = e
            .footage
            .meta
            .as_ref()
            .filter(|m| e.footage.use_proxy && m.width > 0 && m.height > 0)
            .map(|m| (m.width, m.height));
        // A picture of film has a field of another frame, which comes first.
        let other = match pick.woven {
            Some((frame, field)) => {
                let read = inner.client.video(h, frame, |desc, payload| {
                    (desc.clone(), payload.to_vec(), field)
                });
                read.map(Some)
            }
            None => Ok(None),
        };
        let decoded = other.and_then(|other| {
            inner.client.video(h, pick.frame, |desc, payload| {
                let mut planes = Planes::new(desc, payload, rotation, pick.field)?;
                if let Some((desc, payload, field)) = &other {
                    planes.weave(desc, payload, *field)?;
                }
                let img = Image::from_planes(planes)?;
                Some(match target {
                    Some((w, h)) => img.standing_for(w, h),
                    None => img,
                })
            })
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
        self.ready().keep((item, pick), img.clone());
        Some(img)
    }
}
