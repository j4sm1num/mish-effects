// SPDX-License-Identifier: GPL-3.0-only
//! Keeps finished frames for later: takes them from the graphics card, packs them into
//! memory and writes them to disk, all in the background.
//!
//! Drawing and the window never wait for it. A frame is copied on the graphics card into
//! a buffer, and the buffer is read whenever the card is done with it; with a few frames
//! on their way already, the next ones are not kept this time. A frame goes to disk a
//! second after it was drawn and only if the project is still the same: what flies by
//! while a value is dragged would wear the disk out for nothing.

use crate::why::why;
use crate::worker::Worker;
use eframe::wgpu;
use mish_render::{Frames, Picture, Stamps};
use std::collections::VecDeque;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// Frames on their way at once. A 4K frame is 33 MB.
const ON_THE_WAY: usize = 6;
/// Threads that pack frames, at most. One needs 50 ms for a 4K frame, and playback brings
/// the next one after 33.
const PACKERS: usize = 3;
/// How long a frame stays only in memory.
const SETTLE: Duration = Duration::from_secs(1);
/// How long closing goes on writing frames.
const CLOSING: Duration = Duration::from_secs(1);

/// A state of the project: which one it is in this window, and its revision.
pub type Edition = (u64, u64);

/// What became of the folder for frames.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum Disk {
    /// There is none, as in tests and screenshots.
    #[default]
    None,
    Ready,
    /// Another window uses it.
    Busy,
    Failed(String),
}

/// One of the frames on their way.
struct Slot(Arc<AtomicUsize>);

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

/// A frame copied into a buffer once its commands have run. The window submits them and
/// then calls [`Copy::read`].
pub struct Copy {
    pub commands: wgpu::CommandBuffer,
    rows: Rows,
    packers: Sender<Option<Rows>>,
}

/// The rows of a frame in a buffer, each padded as the graphics card wants it.
struct Rows {
    buffer: wgpu::Buffer,
    padded: usize,
    width: u32,
    height: u32,
    key: u64,
    work: f64,
    edition: Edition,
    /// Of a frame drawn ahead: dropped with the rest once it is packed.
    packed: Option<Sender<()>>,
    _slot: Slot,
}

impl Copy {
    /// For a frame drawn ahead: disconnected when it is in memory, or given up.
    pub fn watch(&mut self) -> Receiver<()> {
        let (tx, rx) = mpsc::channel();
        self.rows.packed = Some(tx);
        rx
    }

    /// Submit the commands and have the buffer read when they are done.
    pub fn submit(self, queue: &wgpu::Queue) {
        queue.submit([self.commands]);
        let (rows, packers) = (self.rows, self.packers);
        let buffer = rows.buffer.clone();
        buffer.map_async(wgpu::MapMode::Read, .., move |r| {
            if r.is_ok() {
                let _ = packers.send(Some(rows));
            }
        });
    }
}

impl Rows {
    fn picture(&self) -> Option<Picture> {
        let mapped = self.buffer.get_mapped_range(..).ok()?;
        let row = self.width as usize * 4;
        let mut pixels = Vec::with_capacity(row * self.height as usize);
        for r in mapped.chunks(self.padded) {
            pixels.extend_from_slice(&r[..row]);
        }
        Some(Picture {
            width: self.width,
            height: self.height,
            pixels,
        })
    }
}

enum Work {
    Open(PathBuf, u64),
    /// A frame in memory was made or shown: it belongs on disk too.
    Used(u64, Edition),
    DiskLimit(u64),
    Clear,
    Quit,
}

pub struct Keeper {
    pub frames: Arc<Frames>,
    pub stamps: Arc<Stamps>,
    works: Sender<Work>,
    /// Buffers to pack; `None` ends one thread.
    packers: Sender<Option<Rows>>,
    /// Frames in buffers or being packed.
    busy: Arc<AtomicUsize>,
    latest: Arc<Mutex<Edition>>,
    disk: Arc<Mutex<Disk>>,
    threads: Vec<Worker>,
}

fn set<T>(m: &Mutex<T>, v: T) {
    *m.lock().unwrap_or_else(PoisonError::into_inner) = v;
}

fn get<T: Clone>(m: &Mutex<T>) -> T {
    m.lock().unwrap_or_else(PoisonError::into_inner).clone()
}

impl Keeper {
    /// `disk`: the folder for frames and how much it may take.
    pub fn new(ctx: egui::Context, memory: u64, disk: Option<(PathBuf, u64)>) -> Keeper {
        let frames = Arc::new(Frames::new(memory));
        let (works, rx) = mpsc::channel();
        if let Some((dir, limit)) = disk {
            let _ = works.send(Work::Open(dir, limit));
        }
        let (packers, rows) = mpsc::channel();
        let mut k = Keeper {
            frames: frames.clone(),
            stamps: Arc::new(Stamps::new()),
            works,
            packers,
            busy: Arc::default(),
            latest: Arc::default(),
            disk: Arc::default(),
            threads: Vec::new(),
        };
        let (latest, state) = (k.latest.clone(), k.disk.clone());
        let rows = Arc::new(Mutex::new(rows));
        let cores = std::thread::available_parallelism().map_or(1, usize::from);
        // Without threads nothing is kept, and everything else works.
        for _ in 0..PACKERS.min(cores.div_ceil(2)) {
            let (rows, frames) = (rows.clone(), frames.clone());
            let (works, ctx) = (k.works.clone(), ctx.clone());
            let t = Worker::spawn("mish-pack", move || pack(&rows, &frames, &works, &ctx));
            k.threads.extend(t.ok());
        }
        let writer = Worker::spawn("mish-frames", move || {
            run(&rx, &frames, &latest, &state, &ctx);
        });
        k.threads.extend(writer.ok());
        k
    }

    pub fn disk(&self) -> Disk {
        get(&self.disk)
    }

    /// The state of the project that is on screen now.
    pub fn show(&self, e: Edition) {
        set(&self.latest, e);
    }

    /// Something is between the graphics card and memory.
    pub fn is_busy(&self) -> bool {
        self.busy.load(Ordering::SeqCst) > 0
    }

    pub fn used(&self, key: u64, edition: Edition) {
        let _ = self.works.send(Work::Used(key, edition));
    }

    pub fn set_limits(&self, memory: u64, disk: u64) {
        self.frames.set_memory_limit(memory);
        let _ = self.works.send(Work::DiskLimit(disk));
    }

    pub fn clear(&self) {
        let _ = self.works.send(Work::Clear);
    }

    /// Commands that copy a finished frame out, unless enough are on their way.
    pub fn copy(
        &self,
        device: &wgpu::Device,
        texture: &wgpu::Texture,
        key: u64,
        work: f64,
        edition: Edition,
    ) -> Option<Copy> {
        if self.threads.is_empty() || self.busy.fetch_add(1, Ordering::SeqCst) >= ON_THE_WAY {
            self.busy.fetch_sub(1, Ordering::SeqCst);
            return None;
        }
        let slot = Slot(self.busy.clone());
        let size = texture.size();
        let padded = (size.width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("kept frame"),
            size: u64::from(padded) * u64::from(size.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(size.height),
                },
            },
            size,
        );
        Some(Copy {
            commands: enc.finish(),
            rows: Rows {
                buffer,
                padded: padded as usize,
                width: size.width,
                height: size.height,
                key,
                work,
                edition,
                packed: None,
                _slot: slot,
            },
            packers: self.packers.clone(),
        })
    }
}

impl Drop for Keeper {
    fn drop(&mut self) {
        // Buffers never read still hold a sender, so the channels do not close by themselves.
        for _ in &self.threads {
            let _ = self.packers.send(None);
        }
        let _ = self.works.send(Work::Quit);
    }
}

fn pack(
    rows: &Mutex<Receiver<Option<Rows>>>,
    frames: &Frames,
    works: &Sender<Work>,
    ctx: &egui::Context,
) {
    loop {
        // One waits for the next buffer, the others for their turn.
        let next = rows.lock().unwrap_or_else(PoisonError::into_inner).recv();
        let Ok(Some(rows)) = next else { return };
        if let Some(p) = rows.picture() {
            frames.keep(rows.key, &p, rows.work);
            // Frames drawn ahead go to the disk once they are looked at: a pause after every
            // edit would write the whole composition again.
            if rows.packed.is_none() {
                let _ = works.send(Work::Used(rows.key, rows.edition));
            }
        }
        drop(rows);
        ctx.request_repaint();
    }
}

fn run(
    rx: &Receiver<Work>,
    frames: &Frames,
    latest: &Mutex<Edition>,
    state: &Mutex<Disk>,
    ctx: &egui::Context,
) {
    // Waiting to be written, the oldest first.
    let mut later: VecDeque<(Instant, u64, Edition)> = VecDeque::new();
    let save = |key: u64, edition: Edition| {
        if edition != get(latest) {
            return;
        }
        match (frames.save(key), get(state)) {
            // A full disk, most likely. The next frame may fit again.
            (Err(e), _) => set(state, Disk::Failed(why(&e))),
            // Only of a folder that was opened: without one, saving does nothing.
            (Ok(true), Disk::Failed(_)) => set(state, Disk::Ready),
            _ => {}
        }
    };
    loop {
        let wait = later.front().map_or(Duration::from_secs(3600), |(at, ..)| {
            at.saturating_duration_since(Instant::now())
        });
        match rx.recv_timeout(wait) {
            Ok(Work::Open(dir, limit)) => set(
                state,
                match frames.open_disk(&dir, limit) {
                    Ok(true) => Disk::Ready,
                    Ok(false) => Disk::Busy,
                    Err(e) => Disk::Failed(why(&e)),
                },
            ),
            Ok(Work::Used(key, edition)) => {
                later.push_back((Instant::now() + SETTLE, key, edition));
            }
            Ok(Work::DiskLimit(bytes)) => frames.set_disk_limit(bytes),
            Ok(Work::Clear) => {
                later.clear();
                frames.clear();
                ctx.request_repaint();
            }
            Ok(Work::Quit) | Err(RecvTimeoutError::Disconnected) => break,
            Err(RecvTimeoutError::Timeout) => {}
        }
        // One at a time: frames that come in must not wait long.
        if later.front().is_some_and(|(at, ..)| *at <= Instant::now())
            && let Some((_, key, edition)) = later.pop_front()
        {
            save(key, edition);
        }
    }
    let end = Instant::now() + CLOSING;
    for (_, key, edition) in later {
        if Instant::now() >= end {
            break;
        }
        save(key, edition);
    }
}

/// Where the system keeps what programs can make again.
pub fn folder() -> Option<PathBuf> {
    let absolute = |name: &str| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
    };
    let base = if cfg!(windows) {
        absolute("LOCALAPPDATA")
    } else if cfg!(target_os = "macos") {
        absolute("HOME").map(|h| h.join("Library").join("Caches"))
    } else {
        absolute("XDG_CACHE_HOME").or_else(|| absolute("HOME").map(|h| h.join(".cache")))
    };
    base.map(|b| b.join("mish-effects").join("frames"))
}
