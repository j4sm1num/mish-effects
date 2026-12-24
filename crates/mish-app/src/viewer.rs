// SPDX-License-Identifier: GPL-3.0-only
//! The composition viewer: frames are rendered on a worker thread with the window's own
//! GPU device and shown as a texture. Nothing waits for a frame to be read back to the
//! CPU (the Info panel fetches the one pixel under the pointer, and [`crate::keeper`] takes
//! finished frames, both when the GPU is done with them), and the interface thread never
//! waits for a render: it asks for the frame it wants and shows the newest
//! one that is ready.

use crate::adaptive::Adaptive;
use crate::ahead::{self, Ahead, Aim};
use crate::cache_bar::{CacheBar, Mark};
use crate::cache_settings::{Limits, Now};
use crate::keeper::{Copy, Keeper};
use crate::region::{Region, RegionDrag};
use crate::worker::Worker;
use eframe::egui_wgpu;
use eframe::wgpu;
use mish_color::ColorEngine;
use mish_core::{Id, Project};
use mish_render::{
    CancelToken, CompPlan, Engine, FootageMedia, Look, NoMedia, Output, Picture, Place,
    RenderSettings, frame_key,
};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

/// What a frame on screen was made from. A new request is sent only when this changes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FrameKey {
    /// Which project of the window's life this is (ids repeat across projects).
    pub generation: u64,
    pub comp: Id,
    pub frame: i64,
    pub downsample: u32,
    /// Project revision the frame shows.
    pub revision: u64,
    /// Without the composition's background, so its alpha shows.
    pub transparent: bool,
    pub look: Look,
    /// The part of the composition rendered, all of it without one.
    pub region: Option<Region>,
    /// The shaders of the effects, if they are being written.
    pub shaders: u32,
}

struct Job {
    key: FrameKey,
    /// Shown instead if it is kept: the resolution without dragging.
    fine: u32,
    project: Project,
    cancel: CancelToken,
}

/// To the render thread.
enum Ask {
    Frame(Job),
    /// Bytes of GPU memory for finished pictures.
    Limit(u64),
    Clear,
}

/// How long the picture may stand still while newer frames are asked for, before the one
/// being rendered is let through.
const PATIENCE: Duration = Duration::from_millis(120);

/// The renders asked for and not finished. A newer request cancels them, so the frame on
/// screen follows the hand; but when every frame takes longer than the time between
/// requests, as in playback of a heavy composition, none would ever be finished. Then the
/// one in progress is left to finish and is shown late.
#[derive(Debug, Default)]
struct Pending {
    tokens: Vec<CancelToken>,
    /// Since when there is something newer to show than the frame on screen.
    since: Option<Instant>,
}

impl Pending {
    fn ask(&mut self, now: Instant) -> CancelToken {
        let since = *self.since.get_or_insert(now);
        if now.duration_since(since) < PATIENCE {
            self.cancel();
        }
        let t = CancelToken::new();
        self.tokens.push(t.clone());
        t
    }

    /// A frame came; `newest` if nothing newer was asked for.
    fn shown(&mut self, now: Instant, newest: bool) {
        self.since = (!newest).then_some(now);
        // The render thread cancels the tokens of the requests it is done with.
        self.tokens.retain(|t| !t.is_cancelled());
    }

    fn cancel(&mut self) {
        self.tokens.drain(..).for_each(|t| t.cancel());
    }
}

struct Done {
    key: FrameKey,
    /// Of the picture; not always the one asked for.
    downsample: u32,
    /// When drawing began; none for a frame that was kept.
    drawn: Option<Instant>,
    result: Result<(wgpu::Texture, u32, u32), String>,
}

/// From the render thread, in order: a frame comes after the commands that draw it.
enum News {
    /// To submit here: see [`mish_gpu::Gpu::submit_through`].
    Commands(wgpu::CommandBuffer),
    /// A finished frame to keep.
    Keep(Copy),
    Done(Done),
}

/// A rendered frame registered with the window's renderer.
struct Shown {
    key: FrameKey,
    id: egui::TextureId,
    /// Kept alive while egui draws from it.
    texture: wgpu::Texture,
    size: [u32; 2],
}

/// A texel of the frame drawn for a key.
type Texel = (FrameKey, [u32; 2]);

/// One pixel on its way from the GPU.
struct Fetch {
    of: Texel,
    buffer: wgpu::Buffer,
    ready: Receiver<Result<(), wgpu::BufferAsyncError>>,
}

pub struct Viewer {
    /// Shaders that are being written.
    pub shaders: crate::shaders::Shaders,
    /// None once the viewer is closing.
    jobs: Option<Sender<Ask>>,
    /// The render thread, waited for on closing.
    thread: Option<Worker>,
    news: Receiver<News>,
    pending: Pending,
    render_state: egui_wgpu::RenderState,
    shown: Option<Shown>,
    /// A copy of a frame, to compare with.
    snapshot: Option<Shown>,
    /// The last request sent.
    asked: Option<FrameKey>,
    fetch: Option<Fetch>,
    /// The last pixel fetched, and where it is from.
    pixel: Option<(Texel, [u8; 4])>,
    pub error: Option<String>,
    bar: CacheBar,
    pub adaptive: Adaptive,
    pub profiler: crate::profiler::Profiler,
    /// The resolution without dragging.
    pub base: u32,
    /// Frames whose drawing is being timed: milliseconds and their resolution.
    times: (Sender<Took>, Receiver<Took>),
    timing: usize,
    ahead: Option<Ahead>,
    /// After the render thread, which gives it frames.
    keeper: Arc<Keeper>,
}

impl Viewer {
    /// Starts the render thread on the window's device. `media` decodes footage; only the
    /// render thread uses it, so the interface never waits for a decoder.
    pub fn new(
        ctx: egui::Context,
        render_state: egui_wgpu::RenderState,
        media: Option<FootageMedia>,
        limits: Limits,
        cache: Option<PathBuf>,
        ahead_media: Option<Option<FootageMedia>>,
    ) -> Viewer {
        let disk = cache.map(|d| (d, limits.disk_bytes()));
        let keeper = Arc::new(Keeper::new(ctx.clone(), limits.memory_bytes(), disk));
        let bar = CacheBar::new(ctx.clone(), keeper.frames.clone(), keeper.stamps.clone());
        let keep = keeper.clone();
        let (jobs, rx) = mpsc::channel::<Ask>();
        let (tx, news) = mpsc::channel::<News>();
        let info = render_state.adapter.get_info();
        let software = info.device_type == wgpu::DeviceType::Cpu;
        // The window's device cannot be recreated from here: if it is lost, the window is
        // gone too, and the engine reports it.
        let engine = |bytes: u64| {
            let gpu = mish_gpu::Gpu::from_parts(
                render_state.device.clone(),
                render_state.queue.clone(),
                info.clone(),
                software,
            );
            let commands = tx.clone();
            let gpu = gpu.submit_through(move |c| {
                let _ = commands.send(News::Commands(c));
            });
            let mut e = Engine::with_gpu(
                gpu,
                Box::new(|| Err(mish_gpu::GpuError::Lost)),
                Arc::new(mish_color::Ocio::new()),
            );
            e.set_cache_budget(bytes);
            e
        };
        let helpers = if ahead_media.is_some() && (!software || cfg!(test)) {
            ahead::threads()
        } else {
            0
        };
        let (main, each) = share(limits.video_bytes(), helpers);
        let mut engine_of_window = engine(main);
        let media_ahead = ahead_media.flatten().map(Arc::new);
        let tools = (0..helpers).map(|_| {
            let (news, ctx) = (tx.clone(), ctx.clone());
            ahead::Tools {
                engine: engine(each),
                keeper: keeper.clone(),
                media: media_ahead.clone(),
                send: Box::new(move |c| {
                    let _ = news.send(News::Keep(c));
                    ctx.request_repaint();
                }),
            }
        });
        let ahead = (helpers > 0).then(|| Ahead::new(tools.collect(), each));
        let spawned = Worker::spawn("mish-viewer-render", move || {
            let engine = &mut engine_of_window;
            while let Ok(first) = rx.recv() {
                // Only the newest request matters.
                let mut job: Option<Job> = None;
                for ask in std::iter::once(first).chain(rx.try_iter()) {
                    match ask {
                        Ask::Frame(newer) => {
                            if let Some(old) = job.replace(newer) {
                                old.cancel.cancel();
                            }
                        }
                        Ask::Limit(bytes) => engine.set_cache_budget(share(bytes, helpers).0),
                        Ask::Clear => engine.clear_cache(),
                    }
                }
                let Some(job) = job.filter(|j| !j.cancel.is_cancelled()) else {
                    continue;
                };
                let start = Instant::now();
                let fine = FrameKey {
                    downsample: job.fine,
                    ..job.key
                };
                let mut downsample = job.key.downsample;
                let kept = (fine != job.key)
                    .then(|| kept(engine, &job.project, &fine, &keep))
                    .flatten();
                let result = match kept {
                    Some(r) => {
                        downsample = job.fine;
                        Ok(r)
                    }
                    None => render(engine, &job, media.as_ref(), &keep),
                };
                if job.cancel.is_cancelled() {
                    continue;
                }
                let mut drawn = None;
                let result = result.map(|(texture, w, h, made)| {
                    drawn = matches!(made, Made::Drawn(_)).then_some(start);
                    if let Made::Drawn(Some(c)) = made {
                        let _ = tx.send(News::Keep(c));
                    }
                    (texture, w, h)
                });
                job.cancel.cancel();
                if tx
                    .send(News::Done(Done {
                        key: job.key,
                        downsample,
                        drawn,
                        result,
                    }))
                    .is_err()
                {
                    break;
                }
                ctx.request_repaint();
            }
        });
        let (thread, error) = match spawned {
            Ok(t) => (Some(t), None),
            Err(e) => (None, Some(e.to_string())),
        };
        Viewer {
            jobs: Some(jobs),
            thread,
            news,
            pending: Pending::default(),
            render_state,
            shown: None,
            snapshot: None,
            shaders: crate::shaders::Shaders::from_env(),
            asked: None,
            fetch: None,
            pixel: None,
            error,
            bar,
            adaptive: Adaptive::default(),
            profiler: Default::default(),
            base: 1,
            times: mpsc::channel(),
            timing: 0,
            ahead,
            keeper,
        }
    }

    /// Change how much finished frames may take.
    pub fn set_limits(&self, l: Limits) {
        self.keeper.set_limits(l.memory_bytes(), l.disk_bytes());
        if let Some(j) = &self.jobs {
            let _ = j.send(Ask::Limit(l.video_bytes()));
        }
        if let Some(a) = &self.ahead {
            a.set_budget(share(l.video_bytes(), 0).1);
        }
    }

    /// Forget every finished frame, on disk too.
    pub fn clear_cache(&self) {
        self.keeper.clear();
        if let Some(j) = &self.jobs {
            let _ = j.send(Ask::Clear);
        }
        if let Some(a) = &self.ahead {
            a.rest();
        }
    }

    /// What finished frames take now.
    pub fn cache(&self) -> Now {
        Now {
            usage: self.keeper.frames.usage(),
            disk: self.keeper.disk(),
        }
    }

    /// Which frames of a composition need not be drawn again.
    pub fn marks(&self, comp: Id) -> &[Mark] {
        self.bar.marks(comp)
    }

    /// Ask for a frame. Does nothing if it is the one already shown or asked for.
    pub fn request(&mut self, project: &Project, key: FrameKey) {
        if self.asked == Some(key) {
            return;
        }
        self.asked = Some(key);
        self.keeper.show((key.generation, key.revision));
        // The marks are of what is there when nothing is dragged.
        let fine = self.base.min(key.downsample);
        self.bar.ask(
            project,
            FrameKey {
                downsample: fine,
                ..key
            },
        );
        let cancel = self.pending.ask(Instant::now());
        let job = Job {
            key,
            fine,
            project: project.clone(),
            cancel,
        };
        if self
            .jobs
            .as_ref()
            .is_some_and(|j| j.send(Ask::Frame(job)).is_err())
        {
            // The thread is gone, so nothing more will come: do not look busy for ever.
            self.jobs = None;
            self.error = Some(crate::i18n::tr("viewer-stopped").to_owned());
        }
    }

    /// Have the frames around this one ready, unless there is something else to do.
    pub fn look_ahead(
        &self,
        project: &Project,
        key: FrameKey,
        on: bool,
        range: crate::settings::PlayRange,
        playing: bool,
    ) {
        let Some(a) = &self.ahead else { return };
        let c = project.comp(key.comp);
        // First the frame on screen. Without memory there is nowhere to put the others.
        let room = self.keeper.frames.memory_limit() > 0;
        let on = on && room && (playing || !self.busy()) && !self.profiler.is_busy();
        a.aim(
            project,
            c.filter(|_| on).map(|c| {
                let rate = c.settings.frame_rate;
                let now = rate.frame_to_time(key.frame);
                let times = range.of(c.work_area, c.settings.duration, now);
                Aim {
                    key,
                    range: ahead::frames_of(times, rate),
                    playing,
                }
            }),
        );
    }

    /// Measure the layers of the frame on screen, if they are to be shown.
    pub fn measure(
        &mut self,
        ctx: &egui::Context,
        project: &Project,
        key: FrameKey,
        shown: bool,
        calm: bool,
    ) {
        if !shown {
            self.profiler.stop();
            return;
        }
        // A frame in a drag may be a coarse one.
        let key = FrameKey {
            downsample: self.base,
            ..key
        };
        self.profiler.ask(ctx, project, calm.then_some(key));
    }

    /// A frame is being drawn or its layers are being measured.
    pub fn working(&self) -> bool {
        self.busy() || self.profiler.is_busy()
    }

    /// Time a frame until the graphics card is done with it.
    fn time(&mut self, start: Instant, downsample: u32) {
        let tx = self.times.0.clone();
        self.timing += 1;
        self.render_state.queue.on_submitted_work_done(move || {
            let _ = tx.send((start.elapsed().as_secs_f64() * 1000.0, downsample));
        });
    }

    /// Take finished frames; the newest replaces what is shown.
    pub fn poll(&mut self, ctx: &egui::Context) {
        self.shaders.poll(ctx);
        self.poll_fetch();
        if self.keeper.is_busy() || self.timing > 0 {
            // Buffers are handed over only when the device is asked.
            let _ = self.render_state.device.poll(wgpu::PollType::Poll);
            let often = if self.timing > 0 { 4 } else { 10 };
            ctx.request_repaint_after(Duration::from_millis(often));
        }
        while let Ok((ms, downsample)) = self.times.1.try_recv() {
            self.timing -= 1;
            self.adaptive.drawn(ms, downsample, self.base);
        }
        self.bar.poll();
        self.profiler.poll();
        let mut newest = None;
        for news in self.news.try_iter() {
            match news {
                // Of cancelled renders too: what they finished is in the engine's cache.
                News::Commands(c) => {
                    self.render_state.queue.submit([c]);
                }
                News::Keep(c) => c.submit(&self.render_state.queue),
                News::Done(d) => newest = Some(d),
            }
        }
        let Some(d) = newest else {
            return;
        };
        if let Some(start) = d.drawn {
            self.time(start, d.downsample);
        }
        self.pending
            .shown(Instant::now(), self.asked == Some(d.key));
        match d.result {
            Ok((texture, w, h)) => {
                // The output holds display values, and egui draws its textures as they
                // are stored (blending in gamma space): no conversion on the way.
                let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
                let mut renderer = self.render_state.renderer.write();
                let id = match &self.shown {
                    Some(s) => {
                        renderer.update_egui_texture_from_wgpu_texture(
                            &self.render_state.device,
                            &view,
                            wgpu::FilterMode::Linear,
                            s.id,
                        );
                        s.id
                    }
                    None => renderer.register_native_texture(
                        &self.render_state.device,
                        &view,
                        wgpu::FilterMode::Linear,
                    ),
                };
                drop(renderer);
                self.shown = Some(Shown {
                    key: FrameKey {
                        downsample: d.downsample,
                        ..d.key
                    },
                    id,
                    texture,
                    size: [w, h],
                });
                self.error = None;
            }
            Err(e) => self.error = Some(e),
        }
    }

    /// The frame on screen: texture, its key and size in pixels.
    pub fn shown(&self) -> Option<(egui::TextureId, FrameKey, [u32; 2])> {
        self.shown.as_ref().map(|s| (s.id, s.key, s.size))
    }

    #[cfg(test)]
    pub fn adapter(&self) -> String {
        self.render_state.adapter.get_info().name
    }

    /// The pixels of the frame on screen.
    #[cfg(test)]
    pub fn shown_pixels(&self) -> Vec<u8> {
        let rs = &self.render_state;
        let (device, queue) = (rs.device.clone(), rs.queue.clone());
        let gpu = mish_gpu::Gpu::from_parts(device, queue, rs.adapter.get_info(), false);
        let s = self.shown.as_ref().expect("a frame");
        gpu.read_texture_rgba8(&s.texture).expect("read")
    }

    /// The premultiplied colour of the frame on screen at a composition pixel. It takes a
    /// frame or two to arrive; until then the last one is given. None outside the region
    /// that is rendered.
    pub fn pixel(&mut self, ctx: &egui::Context, comp: [u32; 2], at: [i64; 2]) -> Option<[u8; 4]> {
        let s = self.shown.as_ref()?;
        let px = match s.key.region {
            None => [0, 1].map(|i| {
                let k = f64::from(s.size[i]) / f64::from(comp[i].max(1));
                (((at[i] as f64 + 0.5) * k) as u32).min(s.size[i].saturating_sub(1))
            }),
            Some(r) => {
                let inside = |i: usize| {
                    let from = i64::from(r[i]);
                    (from..from + i64::from(r[i + 2])).contains(&at[i])
                };
                if !(inside(0) && inside(1)) {
                    return None;
                }
                let d = s.key.downsample.max(1);
                let corner = mish_render::region_pixels(comp, s.key.region, d);
                [0, 1].map(|i| {
                    (at[i] as u32 / d)
                        .saturating_sub(corner[i])
                        .min(s.size[i].saturating_sub(1))
                })
            }
        };
        let of = (s.key, px);
        if self.pixel.is_none_or(|(have, _)| have != of) {
            ctx.request_repaint();
            if self.fetch.is_none() {
                self.fetch = Some(self.start_fetch(&s.texture, of));
            }
        }
        self.pixel.map(|(_, c)| c)
    }

    fn start_fetch(&self, texture: &wgpu::Texture, of: Texel) -> Fetch {
        let device = &self.render_state.device;
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("pixel"),
            size: 4,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                origin: wgpu::Origin3d {
                    x: of.1[0],
                    y: of.1[1],
                    z: 0,
                },
                ..texture.as_image_copy()
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout::default(),
            },
            wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
        self.render_state.queue.submit([enc.finish()]);
        let (tx, ready) = mpsc::channel();
        buffer.map_async(wgpu::MapMode::Read, .., move |r| {
            let _ = tx.send(r);
        });
        Fetch { of, buffer, ready }
    }

    fn poll_fetch(&mut self) {
        let Some(f) = &self.fetch else {
            return;
        };
        let _ = self.render_state.device.poll(wgpu::PollType::Poll);
        match f.ready.try_recv() {
            Ok(Ok(())) => {
                if let Ok(m) = f.buffer.get_mapped_range(..)
                    && let Some(c) = m.first_chunk::<4>()
                {
                    self.pixel = Some((f.of, *c));
                }
                self.fetch = None;
            }
            Err(mpsc::TryRecvError::Empty) => {}
            _ => self.fetch = None,
        }
    }

    /// Keep a copy of the frame on screen to compare with. False if there is none.
    pub fn take_snapshot(&mut self) -> bool {
        let Some(s) = &self.shown else {
            return false;
        };
        let device = &self.render_state.device;
        let size = s.texture.size();
        let copy = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("snapshot"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: s.texture.format(),
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let mut enc = device.create_command_encoder(&Default::default());
        enc.copy_texture_to_texture(s.texture.as_image_copy(), copy.as_image_copy(), size);
        self.render_state.queue.submit([enc.finish()]);
        let view = copy.create_view(&wgpu::TextureViewDescriptor::default());
        let mut renderer = self.render_state.renderer.write();
        let id = match &self.snapshot {
            Some(old) => {
                renderer.update_egui_texture_from_wgpu_texture(
                    device,
                    &view,
                    wgpu::FilterMode::Linear,
                    old.id,
                );
                old.id
            }
            None => renderer.register_native_texture(device, &view, wgpu::FilterMode::Linear),
        };
        drop(renderer);
        self.snapshot = Some(Shown {
            key: s.key,
            id,
            texture: copy,
            size: s.size,
        });
        true
    }

    /// The snapshot: texture, the key of the frame it copies, and its size.
    pub fn snapshot(&self) -> Option<(egui::TextureId, FrameKey, [u32; 2])> {
        self.snapshot.as_ref().map(|s| (s.id, s.key, s.size))
    }

    /// True while the frame on screen is not the one last asked for.
    pub fn busy(&self) -> bool {
        self.asked.is_some() && self.shown.as_ref().map(|s| s.key) != self.asked
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        // Cancel the frame in progress and let the thread run out of work, then wait.
        self.pending.cancel();
        self.jobs = None;
        self.ahead = None;
        self.profiler.stop();
        self.thread = None;
        for s in [self.shown.take(), self.snapshot.take()]
            .into_iter()
            .flatten()
        {
            self.render_state.renderer.write().free_texture(&s.id);
        }
    }
}

/// What a frame of the viewer draws.
pub fn plan_of(p: &Project, key: &FrameKey) -> Result<CompPlan, String> {
    let c = p.comp(key.comp).ok_or("no such composition")?;
    let t = c.settings.frame_rate.frame_to_time(key.frame);
    let settings = RenderSettings {
        downsample: key.downsample.max(1),
        motion_blur: true,
        guides: true,
        transparent: key.transparent,
        region: key.region,
        ..RenderSettings::default()
    };
    mish_render::plan(p, key.comp, t, &settings).map_err(|e| e.to_string())
}

/// How the viewer shows finished frames.
pub fn output_of(p: &Project, key: &FrameKey, color: &dyn ColorEngine) -> Result<Output, String> {
    let mut out = Output::for_project(p, color, wgpu::TextureFormat::Rgba8Unorm)
        .map_err(|e| e.to_string())?;
    // Premultiplied, as egui blends.
    out.straight_alpha = false;
    out.look = key.look;
    Ok(out)
}

/// Video memory for the window's engine, and for each of those that render ahead.
fn share(bytes: u64, helpers: usize) -> (u64, u64) {
    let each = bytes / 4;
    (bytes - each * helpers as u64, each)
}

/// Milliseconds a frame took, and its resolution.
type Took = (f64, u32);

/// How a frame came about.
enum Made {
    /// It was kept.
    Found,
    /// Drawn now, with a copy to keep.
    Drawn(Option<Copy>),
}

/// A frame and its size.
type Rendered = (wgpu::Texture, u32, u32, Made);

/// A finished frame out of memory or from the disk, if there is one.
fn kept(engine: &Engine, p: &Project, key: &FrameKey, keeper: &Keeper) -> Option<Rendered> {
    let plan = plan_of(p, key).ok()?;
    let out = output_of(p, key, engine.color()).ok()?;
    let id = frame_key(p, &plan, &out, &keeper.stamps)?;
    let f = keeper.frames.get(id)?;
    keeper.used(id, (key.generation, key.revision));
    Some((upload(engine.gpu(), &f), f.width, f.height, Made::Found))
}

fn render(
    engine: &mut Engine,
    job: &Job,
    media: Option<&FootageMedia>,
    keeper: &Keeper,
) -> Result<Rendered, String> {
    let p = &job.project;
    let plan = plan_of(p, &job.key)?;
    let out = output_of(p, &job.key, engine.color())?;
    let key = frame_key(p, &plan, &out, &keeper.stamps);
    let edition = (job.key.generation, job.key.revision);
    // Quicker from the graphics card's own memory, if it is there.
    if !engine.holds(&plan)
        && let Some(k) = key
        && let Some(kept) = keeper.frames.get(k)
    {
        keeper.used(k, edition);
        return Ok((
            upload(engine.gpu(), &kept),
            kept.width,
            kept.height,
            Made::Found,
        ));
    }
    // Out of the graphics card's memory it takes no time, which says nothing.
    let held = engine.holds(&plan);
    let frame = match media {
        Some(m) => {
            m.sync(p);
            engine.render_plan(&plan, m, &job.cancel)
        }
        None => engine.render_plan(&plan, &NoMedia, &job.cancel),
    }
    .map_err(|e| e.to_string())?;
    let tex = engine.output(&frame, &out).map_err(|e| e.to_string())?;
    let copy = match key.filter(|_| frame.complete) {
        Some(k) if keeper.frames.places(&[key]) == [Some(Place::Memory)] => {
            keeper.used(k, edition);
            None
        }
        Some(k) => keeper.copy(&engine.gpu().device, &tex, k, plan.work(), edition),
        None => None,
    };
    let made = if held && copy.is_none() {
        Made::Found
    } else {
        Made::Drawn(copy)
    };
    Ok((tex, frame.width, frame.height, made))
}

/// A kept frame back on the graphics card.
fn upload(gpu: &mish_gpu::Gpu, p: &Picture) -> wgpu::Texture {
    let size = wgpu::Extent3d {
        width: p.width,
        height: p.height,
        depth_or_array_layers: 1,
    };
    let t = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: Some("kept frame"),
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8Unorm,
        usage: wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC
            | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    gpu.queue.write_texture(
        t.as_image_copy(),
        &p.pixels,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(p.width * 4),
            rows_per_image: Some(p.height),
        },
        size,
    );
    // The pixels wait for the next commands, and are not freed before. The window may not
    // draw for long, minimized for one, so do not leave it to that.
    let none = gpu.device.create_command_encoder(&Default::default());
    gpu.submit(none.finish());
    t
}

/// Zoom and pan of the viewer, in screen points per composition pixel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    /// `None` fits the composition to the panel.
    pub zoom: Option<f32>,
    /// Offset of the composition's centre from the panel's centre, in points.
    pub pan: egui::Vec2,
    /// Size of the viewing area when last drawn, for zoom commands from the keyboard.
    pub panel: egui::Vec2,
    /// Channel and exposure.
    pub look: Look,
    /// The transparency grid: the composition without its background.
    pub transparent: bool,
    pub grid: bool,
    pub safe: bool,
    /// Rulers, which also let guides be added, moved and removed.
    pub rulers: bool,
    /// Comparing with the snapshot: where the split is across the image, 0..1.
    pub compare: Option<f32>,
    /// A guide being dragged.
    pub guide_drag: Option<crate::viewport::GuideDrag>,
    /// The part of the composition to render.
    pub region: Option<Region>,
    /// The next drag on the image draws a region.
    pub region_tool: bool,
    pub region_drag: Option<RegionDrag>,
}

impl Default for View {
    fn default() -> View {
        View {
            zoom: None,
            pan: egui::Vec2::ZERO,
            panel: egui::vec2(800.0, 600.0),
            look: Look::default(),
            transparent: false,
            grid: false,
            safe: false,
            rulers: false,
            compare: None,
            guide_drag: None,
            region: None,
            region_tool: false,
            region_drag: None,
        }
    }
}

pub const ZOOM_STEPS: [f32; 13] = [
    0.03125, 0.0625, 0.125, 0.25, 0.333, 0.5, 0.666, 1.0, 1.5, 2.0, 4.0, 8.0, 16.0,
];

impl View {
    /// Fit the composition again; the view's other settings stay.
    pub fn fit(&mut self) {
        self.zoom = None;
        self.pan = egui::Vec2::ZERO;
    }

    /// Points per composition pixel for a panel of `avail` points, where `ppp` is the
    /// screen's pixels per point. A zoom of 1.0 shows one composition pixel per screen
    /// pixel. Down the screen, that is: across it is `pixel` times as much, the width of a
    /// pixel for its height.
    pub fn scale(&self, comp: [u32; 2], pixel: f32, avail: egui::Vec2, ppp: f32) -> f32 {
        match self.zoom {
            Some(z) => z / ppp,
            None => {
                let margin = 24.0;
                let sx = (avail.x - margin).max(16.0) / (comp[0].max(1) as f32 * pixel);
                let sy = (avail.y - margin).max(16.0) / comp[1].max(1) as f32;
                sx.min(sy)
            }
        }
    }

    /// The zoom on screen, as a fraction of 100 %.
    pub fn zoom_of(&self, comp: [u32; 2], pixel: f32, avail: egui::Vec2, ppp: f32) -> f32 {
        self.scale(comp, pixel, avail, ppp) * ppp
    }

    /// Next zoom step in or out from the current zoom.
    pub fn step(&self, current: f32, inward: bool) -> f32 {
        if inward {
            ZOOM_STEPS
                .iter()
                .copied()
                .find(|z| *z > current * 1.001)
                .unwrap_or(ZOOM_STEPS[ZOOM_STEPS.len() - 1])
        } else {
            ZOOM_STEPS
                .iter()
                .rev()
                .copied()
                .find(|z| *z < current * 0.999)
                .unwrap_or(ZOOM_STEPS[0])
        }
    }

    /// Change the zoom keeping the composition point under `anchor` (relative to the
    /// panel's centre, in points) where it is.
    pub fn zoom_at(&mut self, from: f32, to: f32, anchor: egui::Vec2, ppp: f32) {
        let (s0, s1) = (from / ppp, to / ppp);
        // The composition point under the anchor: (anchor - pan) / s0.
        self.pan = anchor - (anchor - self.pan) * (s1 / s0);
        self.zoom = Some(to);
    }
}

/// The resolution to render at so that the frame fits a texture: `wanted` or a coarser one.
pub fn fitting_downsample(size: [u32; 2], region: Option<Region>, wanted: u32) -> u32 {
    let mut d = wanted.max(1);
    loop {
        let [_, _, w, h] = mish_render::region_pixels(size, region, d);
        if w.max(h) <= mish_render::LARGEST {
            return d;
        }
        d *= 2;
    }
}

/// Render resolution for a zoom: the largest power of two not finer than the screen,
/// up to 1/8 (fewer pixels while zoomed out, full detail at 100 % and above).
pub fn auto_downsample(zoom: f32) -> u32 {
    let mut d = 1;
    while d < 8 && zoom * (d * 2) as f32 <= 1.0 + 1e-4 {
        d *= 2;
    }
    d
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn heavy_frames_are_shown_while_newer_ones_are_asked_for() {
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut p = Pending::default();
        // Dragging: the newer request wins.
        let a = p.ask(at(0));
        let b = p.ask(at(33));
        assert!(a.is_cancelled() && !b.is_cancelled());
        // Nothing came for a while: the frame in progress is left alone.
        let c = p.ask(at(PATIENCE.as_millis() as u64 + 10));
        assert!(!b.is_cancelled() && !c.is_cancelled());
        // It is shown late, and the wait starts over for the next one.
        b.cancel();
        p.shown(at(200), false);
        assert_eq!(p.tokens.len(), 1);
        let d = p.ask(at(233));
        assert!(c.is_cancelled() && !d.is_cancelled());
        // Closing stops everything.
        p.cancel();
        assert!(d.is_cancelled());
    }

    #[test]
    fn zoom_keeps_the_point_under_the_cursor() {
        let mut v = View {
            zoom: Some(0.5),
            pan: egui::vec2(10.0, -4.0),
            ..View::default()
        };
        let ppp = 2.0;
        let anchor = egui::vec2(120.0, 40.0);
        let before = (anchor - v.pan) / (0.5 / ppp);
        v.zoom_at(0.5, 2.0, anchor, ppp);
        let after = (anchor - v.pan) / (2.0 / ppp);
        assert!((before - after).length() < 1e-3, "{before:?} {after:?}");
    }

    #[test]
    fn zoom_steps_and_resolution() {
        let v = View::default();
        assert_eq!(v.step(1.0, true), 1.5);
        assert_eq!(v.step(1.0, false), 0.666);
        assert_eq!(v.step(0.7, false), 0.666);
        assert_eq!(v.step(16.0, true), 16.0);
        assert_eq!(fitting_downsample([8192, 100], None, 1), 1);
        assert_eq!(fitting_downsample([20_000, 100], None, 1), 4);
        assert_eq!(fitting_downsample([20_000, 100], None, 8), 8);
        let part = Some([9000, 0, 1000, 100]);
        assert_eq!(fitting_downsample([20_000, 100], part, 1), 1);
        assert_eq!(auto_downsample(1.0), 1);
        assert_eq!(auto_downsample(2.0), 1);
        assert_eq!(auto_downsample(0.5), 2);
        assert_eq!(auto_downsample(0.4), 2);
        assert_eq!(auto_downsample(0.25), 4);
        assert_eq!(auto_downsample(0.01), 8);
    }

    #[test]
    fn fit_fills_the_panel() {
        let v = View::default();
        let s = v.scale([1920, 1080], 1.0, egui::vec2(984.0, 600.0), 2.0);
        assert!((s - 0.5).abs() < 1e-3, "{s}");
    }
}
