// SPDX-License-Identifier: GPL-3.0-only
//! Finished frames as they are shown, away from the graphics card: packed in main memory,
//! and in files that are still there the next time the program runs. Each has a limit that
//! is never passed.
//!
//! ```text
//! <dir>/lock                          held by the window that uses the folder
//! <dir>/<2 digits>/<key>-<work>.frame one frame; its last change is its last use
//! ```
//!
//! A frame is found by a hash of all that makes it ([`frame_key`]), so an edit does not
//! empty the cache, and undoing it finds the old frames again.

use crate::budget::Budget;
use crate::effects::EffectsPlan;
use crate::engine::Output;
use crate::plan::{CompPlan, Key, LayerPlan, SourcePlan};
use mish_core::project::{Footage, ItemKind};
use mish_core::{Id, Project};
use std::collections::{HashMap, HashSet};
use std::fs::{File, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::SystemTime;

/// Changes when the files or what is hashed change: older ones are not read any more.
const VERSION: u32 = 1;
const MAGIC: [u8; 4] = *b"MFRM";
const HEADER: usize = 32;
/// No frame is larger than this, whatever a damaged file says.
const MAX_SIDE: u32 = 1 << 16;

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    // The accounts are whole between any two statements that can panic.
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

/// An 8-bit RGBA frame, rows without gaps.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picture {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

/// Where a frame is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Memory,
    Disk,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Usage {
    pub memory: u64,
    pub disk: u64,
}

/// A frame packed with LZ4.
#[derive(Debug)]
struct Packed {
    width: u32,
    height: u32,
    /// See [`CompPlan::work`].
    work: f64,
    data: Vec<u8>,
}

impl Packed {
    fn unpack(&self) -> Option<Picture> {
        let len = self.width as usize * self.height as usize * 4;
        let pixels = lz4_flex::block::decompress(&self.data, len).ok()?;
        (pixels.len() == len).then_some(Picture {
            width: self.width,
            height: self.height,
            pixels,
        })
    }
}

#[derive(Debug, Default)]
struct Memory {
    budget: Budget,
    map: HashMap<u64, Arc<Packed>>,
}

impl Memory {
    fn insert(&mut self, key: u64, p: Arc<Packed>) {
        if let Some(gone) = self.budget.insert(key, p.data.len() as u64, p.work) {
            for k in gone {
                self.map.remove(&k);
            }
            self.map.insert(key, p);
        }
    }
}

#[derive(Debug)]
struct Disk {
    dir: PathBuf,
    budget: Budget,
    /// The work of each frame, which is a part of its file's name.
    work: HashMap<u64, u64>,
    /// Another window leaves the folder alone while this is open.
    _lock: File,
}

impl Disk {
    fn path(&self, key: u64, work: u64) -> PathBuf {
        self.dir
            .join(format!("{:02x}", key >> 56))
            .join(format!("{key:016x}-{work}.frame"))
    }

    fn forget(&mut self, key: u64) -> Option<PathBuf> {
        self.budget.remove(key);
        let work = self.work.remove(&key)?;
        Some(self.path(key, work))
    }
}

/// The two levels below the graphics card's memory. Shared by the threads that draw, that
/// keep frames and that show what is kept; no lock is held while a frame is packed or a
/// file is read or written.
#[derive(Debug, Default)]
pub struct Frames {
    memory: Mutex<Memory>,
    disk: Mutex<Option<Disk>>,
    /// Counts changes to what is kept.
    changes: std::sync::atomic::AtomicU64,
}

impl Frames {
    pub fn new(memory: u64) -> Frames {
        Frames {
            memory: Mutex::new(Memory {
                budget: Budget::new(memory),
                map: HashMap::new(),
            }),
            ..Frames::default()
        }
    }

    fn changed(&self) {
        self.changes
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    }

    /// Another number whenever what is kept has changed.
    pub fn changes(&self) -> u64 {
        self.changes.load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Keep frames in a folder too, with those found there. False if another window uses
    /// it: two would not know of each other's files, and together pass the limit.
    pub fn open_disk(&self, dir: &Path, limit: u64) -> io::Result<bool> {
        std::fs::create_dir_all(dir)?;
        let file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(false)
            .open(dir.join("lock"))?;
        match file.try_lock() {
            Ok(()) => {}
            Err(std::fs::TryLockError::WouldBlock) => return Ok(false),
            Err(std::fs::TryLockError::Error(e)) => return Err(e),
        }
        let mut found = Vec::new();
        for sub in std::fs::read_dir(dir)?.flatten() {
            let shard = sub.file_name().to_str().is_some_and(is_shard);
            if !shard || !sub.file_type().is_ok_and(|t| t.is_dir()) {
                continue;
            }
            for f in std::fs::read_dir(sub.path())?.flatten() {
                let Ok(meta) = f.metadata() else { continue };
                match f.file_name().to_str().and_then(parse_name) {
                    Some((key, work)) => {
                        let used = meta.modified().unwrap_or(SystemTime::UNIX_EPOCH);
                        found.push((used, key, work, meta.len()));
                    }
                    // Half a frame, left when the program ended while writing it.
                    None if f.path().extension().is_some_and(|e| e == "part") => {
                        let _ = std::fs::remove_file(f.path());
                    }
                    None => {}
                }
            }
        }
        found.sort_unstable();
        let mut disk = Disk {
            dir: dir.to_owned(),
            budget: Budget::new(limit),
            work: HashMap::new(),
            _lock: file,
        };
        let mut gone = Vec::new();
        for (_, key, work, bytes) in found {
            gone.extend(disk.forget(key).filter(|p| *p != disk.path(key, work)));
            match disk.budget.insert(key, bytes, work as f64) {
                Some(out) => {
                    disk.work.insert(key, work);
                    gone.extend(out.into_iter().filter_map(|k| disk.forget(k)));
                }
                None => gone.push(disk.path(key, work)),
            }
        }
        *lock(&self.disk) = Some(disk);
        self.changed();
        remove_files(&gone);
        Ok(true)
    }

    /// Keep a frame in memory. `work` is what it takes to draw it again.
    pub fn keep(&self, key: u64, p: &Picture, work: f64) {
        let packed = Packed {
            width: p.width,
            height: p.height,
            work,
            data: lz4_flex::block::compress(&p.pixels),
        };
        lock(&self.memory).insert(key, Arc::new(packed));
        self.changed();
    }

    /// Write a frame that is in memory to disk, unless it is there already. True if it
    /// was written.
    pub fn save(&self, key: u64) -> io::Result<bool> {
        let Some(p) = lock(&self.memory).map.get(&key).cloned() else {
            return Ok(false);
        };
        // Whole numbers in the name; a pass over a 4K frame is some millions.
        let work = p.work.clamp(0.0, 1e15) as u64;
        let bytes = (HEADER + p.data.len()) as u64;
        let path = {
            let g = lock(&self.disk);
            let Some(d) = g.as_ref() else {
                return Ok(false);
            };
            if d.budget.contains(key) || bytes > d.budget.limit() {
                return Ok(false);
            }
            d.path(key, work)
        };
        // Room first, so that the files never take more than the limit.
        let gone: Vec<PathBuf> = {
            let mut g = lock(&self.disk);
            let Some(d) = g.as_mut() else {
                return Ok(false);
            };
            let Some(out) = d.budget.insert(key, bytes, work as f64) else {
                return Ok(false);
            };
            d.work.insert(key, work);
            out.into_iter().filter_map(|k| d.forget(k)).collect()
        };
        remove_files(&gone);
        let written = write(&path, &p);
        if written.is_err() {
            if let Some(d) = lock(&self.disk).as_mut() {
                d.forget(key);
            }
            let _ = std::fs::remove_file(path.with_extension("part"));
        }
        self.changed();
        written.map(|()| true)
    }

    /// The frame of a key, from memory or else from disk.
    pub fn get(&self, key: u64) -> Option<Picture> {
        let held = {
            let mut m = lock(&self.memory);
            m.budget.touch(key);
            m.map.get(&key).cloned()
        };
        if let Some(p) = held {
            return p.unpack();
        }
        let path = {
            let mut g = lock(&self.disk);
            let d = g.as_mut()?;
            let work = *d.work.get(&key)?;
            d.budget.touch(key);
            d.path(key, work)
        };
        let read = read(&path).and_then(|p| Some((p.unpack()?, p)));
        let Some((picture, packed)) = read else {
            // Damaged, or deleted by someone: it is drawn again and written anew.
            if let Some(d) = lock(&self.disk).as_mut() {
                d.forget(key);
            }
            let _ = std::fs::remove_file(&path);
            self.changed();
            return None;
        };
        // For the next start, which finds out what was used last from the files.
        if let Ok(f) = OpenOptions::new().write(true).open(&path) {
            let _ = f.set_modified(SystemTime::now());
        }
        lock(&self.memory).insert(key, Arc::new(packed));
        self.changed();
        Some(picture)
    }

    /// Where each of the frames is.
    pub fn places(&self, keys: &[Option<u64>]) -> Vec<Option<Place>> {
        let m = lock(&self.memory);
        let d = lock(&self.disk);
        let of = |k: u64| {
            if m.budget.contains(k) {
                Some(Place::Memory)
            } else {
                d.as_ref()
                    .is_some_and(|d| d.budget.contains(k))
                    .then_some(Place::Disk)
            }
        };
        keys.iter().map(|k| k.and_then(of)).collect()
    }

    /// Count a frame as used now, without unpacking it.
    pub fn touch(&self, key: u64) {
        lock(&self.memory).budget.touch(key);
    }

    /// Bytes a frame takes in memory, if it is there.
    pub fn size(&self, key: u64) -> Option<u64> {
        lock(&self.memory)
            .map
            .get(&key)
            .map(|p| p.data.len() as u64)
    }

    pub fn memory_limit(&self) -> u64 {
        lock(&self.memory).budget.limit()
    }

    pub fn usage(&self) -> Usage {
        Usage {
            memory: lock(&self.memory).budget.bytes(),
            disk: lock(&self.disk).as_ref().map_or(0, |d| d.budget.bytes()),
        }
    }

    pub fn set_memory_limit(&self, bytes: u64) {
        let mut m = lock(&self.memory);
        for k in m.budget.set_limit(bytes) {
            m.map.remove(&k);
        }
        drop(m);
        self.changed();
    }

    /// Deletes what no longer fits, so it can take a while.
    pub fn set_disk_limit(&self, bytes: u64) {
        let gone: Vec<PathBuf> = match lock(&self.disk).as_mut() {
            Some(d) => {
                let out = d.budget.set_limit(bytes);
                out.into_iter().filter_map(|k| d.forget(k)).collect()
            }
            None => return,
        };
        remove_files(&gone);
        self.changed();
    }

    /// Forget everything and delete the files.
    pub fn clear(&self) {
        {
            let mut m = lock(&self.memory);
            m.budget.clear();
            m.map.clear();
        }
        let gone: Vec<PathBuf> = match lock(&self.disk).as_mut() {
            Some(d) => {
                let keys: Vec<u64> = d.budget.keys().collect();
                keys.into_iter().filter_map(|k| d.forget(k)).collect()
            }
            None => Vec::new(),
        };
        remove_files(&gone);
        self.changed();
    }
}

fn remove_files(paths: &[PathBuf]) {
    for p in paths {
        let _ = std::fs::remove_file(p);
    }
}

fn is_shard(name: &str) -> bool {
    name.len() == 2 && u8::from_str_radix(name, 16).is_ok()
}

/// The key and the work in a file's name.
fn parse_name(name: &str) -> Option<(u64, u64)> {
    let (key, work) = name.strip_suffix(".frame")?.split_once('-')?;
    if key.len() != 16 {
        return None;
    }
    Some((u64::from_str_radix(key, 16).ok()?, work.parse().ok()?))
}

/// Eight bytes at a time: a byte at a time is slower than reading the file.
fn checksum(data: &[u8]) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64 ^ data.len() as u64;
    let mix = |h: u64, v: u64| {
        let x = (h ^ v).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        x ^ (x >> 32)
    };
    let (words, rest) = data.as_chunks::<8>();
    for w in words {
        h = mix(h, u64::from_le_bytes(*w));
    }
    for b in rest {
        h = mix(h, u64::from(*b));
    }
    h
}

fn write(path: &Path, p: &Packed) -> io::Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let mut head = Vec::with_capacity(HEADER);
    head.extend(MAGIC);
    head.extend(VERSION.to_le_bytes());
    head.extend(p.width.to_le_bytes());
    head.extend(p.height.to_le_bytes());
    head.extend(p.work.to_le_bytes());
    head.extend(checksum(&p.data).to_le_bytes());
    // Under another name until it is whole.
    let part = path.with_extension("part");
    let mut f = File::create(&part)?;
    f.write_all(&head)?;
    f.write_all(&p.data)?;
    drop(f);
    std::fs::rename(part, path)
}

fn read(path: &Path) -> Option<Packed> {
    let mut f = File::open(path).ok()?;
    let mut head = [0u8; HEADER];
    f.read_exact(&mut head).ok()?;
    let u32_at = |i: usize| head[i..].first_chunk().map(|b| u32::from_le_bytes(*b));
    let u64_at = |i: usize| head[i..].first_chunk().map(|b| u64::from_le_bytes(*b));
    let (width, height) = (u32_at(8)?, u32_at(12)?);
    let sides = 1..=MAX_SIDE;
    if head[..4] != MAGIC
        || u32_at(4)? != VERSION
        || !sides.contains(&width)
        || !sides.contains(&height)
    {
        return None;
    }
    let mut data = Vec::new();
    f.read_to_end(&mut data).ok()?;
    (checksum(&data) == u64_at(24)?).then_some(Packed {
        width,
        height,
        work: f64::from_bits(u64_at(16)?),
        data,
    })
}

/// A file, and the numbers of the first and last frame if it stands for a sequence.
type Read = (PathBuf, Option<[u32; 2]>);

/// When files were changed and how long they are, looked up once for each while the
/// program runs: a frame kept from an earlier run must not outlive the file it shows.
#[derive(Debug)]
pub struct Stamps {
    /// The program itself: another build may draw the same project differently.
    program: u64,
    known: Mutex<HashMap<Read, u64>>,
}

impl Default for Stamps {
    fn default() -> Stamps {
        Stamps::new()
    }
}

fn stamp_file(k: &mut Key, path: &Path) -> Option<()> {
    let meta = std::fs::metadata(path).ok()?;
    let at = meta.modified().ok()?;
    let at = at.duration_since(SystemTime::UNIX_EPOCH).ok()?;
    k.u64(meta.len());
    k.u64(at.as_nanos() as u64);
    Some(())
}

impl Stamps {
    pub fn new() -> Stamps {
        let mut k = Key::new();
        k.str(env!("CARGO_PKG_VERSION"));
        if let Ok(exe) = std::env::current_exe() {
            let _ = stamp_file(&mut k, &exe);
        }
        Stamps {
            program: k.finish(),
            known: Mutex::default(),
        }
    }

    /// `None` while a file is missing.
    fn of(&self, path: &Path, sequence: Option<[u32; 2]>) -> Option<u64> {
        let id = (path.to_owned(), sequence);
        if let Some(s) = lock(&self.known).get(&id) {
            return Some(*s);
        }
        let mut k = Key::new();
        match sequence {
            // Gaps in a sequence are allowed, and are part of what it shows.
            Some([first, last]) => {
                let mut any = false;
                for n in first..=last {
                    let file = mish_core::frames::sequence_frame_path(path, n)?;
                    k.u64(n.into());
                    any |= stamp_file(&mut k, &file).is_some();
                }
                if !any {
                    return None;
                }
            }
            None => stamp_file(&mut k, path)?,
        }
        let s = k.finish();
        lock(&self.known).insert(id, s);
        Some(s)
    }

    fn footage(&self, f: &Footage) -> Option<u64> {
        let path = crate::footage::source_path(f);
        self.of(Path::new(path), mish_media::source::opened_sequence(f))
    }
}

/// What a plan draws from outside the project, compositions inside it included.
#[derive(Default)]
struct Outside {
    footage: Vec<Id>,
    /// The colour tables of effects.
    tables: Vec<PathBuf>,
    /// There is a text, which depends on the fonts.
    text: bool,
    /// The keys of the compositions that were looked into. One that is used many times is
    /// looked into once: thirty that each use the next one twice would be a thousand million.
    seen: HashSet<u64>,
}

impl Outside {
    fn look_at(&mut self, e: &EffectsPlan) {
        for path in e.steps.iter().filter_map(|s| s.values.file()) {
            if !self.tables.iter().any(|p| p == path) {
                self.tables.push(path.to_owned());
            }
        }
    }

    fn look(&mut self, ops: &[LayerPlan]) {
        for op in ops {
            if let Some(e) = &op.effects {
                self.look_at(e);
            }
            match &op.source {
                SourcePlan::Footage(f) if !self.footage.contains(&f.item) => {
                    self.footage.push(f.item);
                }
                SourcePlan::Shapes(s) => self.text |= s.text,
                SourcePlan::Comp(c) if self.seen.insert(c.key) => self.look(&c.ops),
                SourcePlan::Group(ops) => self.look(ops),
                SourcePlan::Effects(e) => {
                    self.look_at(e);
                    if let Some(c) = &e.input
                        && self.seen.insert(c.key)
                    {
                        self.look(&c.ops);
                    }
                }
                SourcePlan::Tiled(t) => {
                    for (_, c) in &t.pieces {
                        if self.seen.insert(c.key) {
                            self.look(&c.ops);
                        }
                    }
                }
                _ => {}
            }
            if let Some(m) = &op.matte {
                self.look(std::slice::from_ref(m));
            }
        }
    }
}

/// A hash of everything a finished frame depends on, the footage files, the fonts and the
/// program included, so it is right in a later run too. `None` if a file is missing: the frame
/// is not worth keeping.
pub fn frame_key(project: &Project, plan: &CompPlan, out: &Output, stamps: &Stamps) -> Option<u64> {
    let mut k = Key::new();
    k.u64(VERSION.into());
    k.u64(stamps.program);
    k.u64(plan.picture_key());
    k.str(&format!("{out:?}"));
    if let crate::plan::WorkingColor::Managed { config, .. } =
        crate::plan::WorkingColor::of(project)
        && Path::new(&config).is_absolute()
    {
        k.u64(stamps.of(Path::new(&config), None)?);
    }
    let mut outside = Outside::default();
    outside.look(&plan.ops);
    for id in outside.footage {
        let ItemKind::Footage(f) = &project.items.get(&id)?.kind else {
            return None;
        };
        k.u64(stamps.footage(f)?);
    }
    for path in &outside.tables {
        k.u64(stamps.of(path, None)?);
    }
    if outside.text {
        k.u64(mish_text::stamp());
    }
    Some(k.finish())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{RenderSettings, plan};
    use mish_core::layer::LayerKind;
    use mish_core::project::{CompSettings, MotionBlur};
    use mish_core::{Command, FrameRate, Layer, Time};

    /// The fonts count for a text however deep it is.
    #[test]
    fn a_text_inside_other_compositions_is_found() {
        let mut p = Project::default();
        let end = Time::from_seconds(1);
        for n in 1..=3 {
            let add = Command::AddComp {
                id: Id(n),
                name: format!("{n}"),
                parent: None,
                settings: CompSettings {
                    width: 64,
                    height: 64,
                    pixel_aspect: [1, 1],
                    frame_rate: FrameRate::FPS_25,
                    duration: end,
                    start_time: Time::ZERO,
                    background: [0.0; 3],
                    motion_blur: MotionBlur::default(),
                },
            };
            add.apply(&mut p).expect("a composition");
        }
        // The first is in the second, that is in the third.
        for n in 1..=2 {
            let kind = LayerKind::Comp { item: Id(n) };
            let add = Command::AddLayer {
                comp: Id(n + 1),
                id: Id(10 + n),
                index: 0,
                layer: Box::new(Layer::new("inside", kind, Time::ZERO, end)),
            };
            add.apply(&mut p).expect("a layer");
        }
        let text = |p: &Project| {
            let plan = plan(p, Id(3), Time::ZERO, &RenderSettings::default()).expect("a plan");
            let mut outside = Outside::default();
            outside.look(&plan.ops);
            outside.text
        };
        assert!(!text(&p));
        let font = mish_text::DEFAULT_FONT;
        let add = Command::AddLayer {
            comp: Id(1),
            id: Id(20),
            index: 0,
            layer: Box::new(Layer::text("t", "Hi", font, 40.0, Time::ZERO, end)),
        };
        add.apply(&mut p).expect("a text");
        assert!(text(&p));
    }
}
