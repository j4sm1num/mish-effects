// SPDX-License-Identifier: GPL-3.0-only
//! Pictures larger than one texture should be, put together from pieces: of footage, of
//! nested compositions, and whole frames on their way to a file.

use super::picture::{self, Image};
use super::{CancelToken, Engine, Held, Look, Media, Output, PORTIONS_AT_ONCE, RenderError, Run};
use super::{full_view, level_view, mip_levels, uniform_entry};
use crate::plan::{FootagePlan, Key, RenderSettings, TiledPlan, region_pixels};
use crate::window::Window;
use mish_core::{Id, Project, Time};
use mish_gpu::{Gpu, GpuError};
use wgpu::util::DeviceExt;

const REDUCE: &str = include_str!("../shaders/reduce.wgsl");

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ReduceU {
    whole: [u32; 2],
    size: [u32; 2],
    piece: [u32; 2],
    corner: [u32; 2],
}

/// Pieces are half as large as what they are put together to: a few of them are in memory
/// at once.
pub(crate) fn piece_side(largest: u32) -> u32 {
    (largest / 2).max(1)
}

pub(super) fn layout() -> [wgpu::BindGroupLayoutEntry; 2] {
    [super::tex_entry(0), uniform_entry(1)]
}

pub(super) fn pipeline(
    d: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    super::pipeline(d, REDUCE, "fs_reduce", &[layout], format)
}

impl Engine {
    /// Hand over what is recorded so far, so that pieces do not pile up in memory.
    pub(super) fn hand_over(&mut self, run: &mut Run<'_>) {
        run.waiting = 0;
        self.stats.portions += 1;
        let next = self.gpu.device.create_command_encoder(&Default::default());
        let commands = std::mem::replace(&mut run.enc, next).finish();
        // NOTE: a window submits by itself and is not waited for: it must not be held up, and
        // its frames are of a few portions.
        run.portions.extend(self.gpu.submit(commands));
        if run.portions.len() > PORTIONS_AT_ONCE {
            // A lost device is noticed where the frame is finished.
            let _ = self.gpu.device.poll(wgpu::PollType::Wait {
                submission_index: run.portions.pop_front(),
                timeout: None,
            });
        }
    }

    /// Wait until all that was handed over is done, so that what it used is given back. A window
    /// is not waited for, see above.
    pub(super) fn catch_up(&mut self, run: &mut Run<'_>) {
        self.pool.made = 0;
        if let Some(last) = run.portions.pop_back() {
            run.portions.clear();
            let _ = self.gpu.device.poll(wgpu::PollType::Wait {
                submission_index: Some(last),
                timeout: None,
            });
        }
    }

    /// Put a piece into the window's picture. `corner`: its first pixel in the whole one.
    #[allow(clippy::too_many_arguments)]
    fn reduce(
        &mut self,
        piece: &wgpu::Texture,
        corner: [u32; 2],
        w: &Window,
        to: [u32; 4],
        target: &wgpu::Texture,
        first: bool,
        run: &mut Run<'_>,
    ) {
        let d = &self.gpu.device;
        let u = ReduceU {
            whole: w.whole,
            size: w.size,
            piece: corner,
            corner: [w.rect[0], w.rect[1]],
        };
        let buf = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("reduce"),
            contents: bytemuck::bytes_of(&u),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let group = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("reduce"),
            layout: &self.layouts.reduce,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&full_view(piece)),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: buf.as_entire_binding(),
                },
            ],
        });
        let view = level_view(target, 0);
        let pipe = &self.pipes(target.format()).reduce;
        let load = if first {
            wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
        } else {
            wgpu::LoadOp::Load
        };
        let mut pass = run.enc.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("reduce"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(pipe);
        pass.set_bind_group(0, &group, &[]);
        pass.set_scissor_rect(to[0] - w.rect[0], to[1] - w.rect[1], to[2], to[3]);
        pass.draw(0..3, 0..1);
    }

    /// The part of a large footage frame that a layer shows, in the working space with mip
    /// levels.
    pub(super) fn large_footage(
        &mut self,
        img: &Image,
        f: &FootagePlan,
        flags: u32,
        w: &Window,
        format: wgpu::TextureFormat,
        run: &mut Run<'_>,
    ) -> Result<Option<Held>, RenderError> {
        let key = {
            let mut k = Key::new();
            k.str("part of a footage picture");
            k.u64(picture::key(img, f, flags, format));
            for v in w.size.iter().chain(&w.rect) {
                k.u64((*v).into());
            }
            k.finish()
        };
        if let Some(t) = self.cache.get(key) {
            return Ok(Some(Held::Shared(t)));
        }
        let [_, _, wide, high] = w.rect;
        let t = self.acquire(wide, high, format, mip_levels(wide, high));
        for (i, p) in w.pieces(piece_side(self.largest)).iter().enumerate() {
            if run.cancel.is_cancelled() {
                return Err(RenderError::Cancelled);
            }
            let Some(part) = self.upload_part(img, p.from) else {
                return Ok(None);
            };
            let [pw, ph] = part.size;
            let piece = self.acquire(pw, ph, format, 1);
            let look = (flags, Look::default());
            let target = full_view(&piece);
            self.convert_into(&part.source, &target, &f.conversion, look, format, run)?;
            self.reduce(&piece, part.corner, w, p.to, &t, i == 0, run);
            self.release(Held::Pooled(piece));
            self.hand_over(run);
        }
        self.gen_mips(&t, format, run);
        if !self.cache_prefixes {
            return Ok(Some(Held::Pooled(t)));
        }
        let work = f64::from(wide) * f64::from(high);
        self.cache.insert(key, t.clone(), work);
        Ok(Some(Held::Shared(t)))
    }

    /// The part of a large nested composition that a layer shows, with mip levels.
    pub(super) fn large_comp(
        &mut self,
        c: &TiledPlan,
        format: wgpu::TextureFormat,
        run: &mut Run<'_>,
    ) -> Result<Held, RenderError> {
        let key = c.key ^ 0x4d49_5053;
        if let Some(t) = run.comps.get(&key) {
            return Ok(Held::Shared(t.clone()));
        }
        if let Some(t) = self.cache.get(key) {
            self.stats.cache_hits += 1;
            return Ok(Held::Shared(t));
        }
        let w = &c.window;
        let [_, _, wide, high] = w.rect;
        let t = self.acquire(wide, high, format, mip_levels(wide, high));
        for (i, (p, plan)) in c.pieces.iter().enumerate() {
            let piece = self.render_comp(plan, run)?;
            let corner = [p.from[0], p.from[1]];
            self.reduce(piece.tex(), corner, w, p.to, &t, i == 0, run);
            self.release(piece);
            self.hand_over(run);
        }
        self.gen_mips(&t, format, run);
        if run.incomplete {
            // Not for the cache, but other layers may show it as well.
            run.comps.insert(key, t.clone());
        } else {
            self.cache.insert(key, t.clone(), c.work());
        }
        Ok(Held::Shared(t))
    }

    /// Render a frame of any size and read it, in parts if it is large.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn read_frame<T: Copy + Default>(
        &mut self,
        project: &Project,
        comp: Id,
        t: Time,
        settings: &RenderSettings,
        media: &dyn Media,
        out: &Output,
        read: impl Fn(&Gpu, &wgpu::Texture) -> Result<Vec<T>, GpuError>,
    ) -> Result<(u32, u32, Vec<T>), RenderError> {
        let c = project
            .comp(comp)
            .ok_or(crate::plan::PlanError::NoComp(comp))?;
        let d = settings.downsample.max(1);
        let size = [c.settings.width, c.settings.height];
        let [left, top, width, height] = region_pixels(size, settings.region, d);
        let mut part = |region| -> Result<(u32, Vec<T>), RenderError> {
            let s = RenderSettings {
                region,
                ..settings.clone()
            };
            let f = self.render(project, comp, t, &s, media, &CancelToken::new())?;
            let tex = self.output(&f, out)?;
            Ok((f.width, read(&self.gpu, &tex)?))
        };
        if width.max(height) <= settings.largest {
            return Ok((width, height, part(settings.region)?.1));
        }
        let side = piece_side(settings.largest);
        let row = width as usize * 4;
        let mut all = vec![T::default(); row * height as usize];
        for y in (0..height).step_by(side as usize) {
            for x in (0..width).step_by(side as usize) {
                let (w, h) = (side.min(width - x), side.min(height - y));
                let region = [left + x, top + y, w, h].map(|v| v * d);
                let (got, px) = part(Some(region))?;
                let rows = px.chunks_exact(got as usize * 4);
                for (i, from) in rows.enumerate() {
                    let at = (y as usize + i) * row + x as usize * 4;
                    all[at..at + from.len()].copy_from_slice(from);
                }
            }
        }
        Ok((width, height, all))
    }
}
