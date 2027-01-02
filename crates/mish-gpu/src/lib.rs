// SPDX-License-Identifier: GPL-3.0-only
//! GPU device, texture pool, pipeline cache and pass graph.
//!
//! Phase 0 provides headless device creation and texture readback. Readback exists for
//! export and tests only: preview must never read frames back (docs/ARCHITECTURE.md).
// Unsafe is permitted here (docs/ARCHITECTURE.md) but every block needs a `// SAFETY:` comment and a test.
#![deny(unsafe_code)]

use std::fmt;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError, mpsc};

/// Which adapter to ask for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AdapterChoice {
    /// The fastest hardware adapter, falling back to a software one if none exists.
    #[default]
    Auto,
    /// Only a software adapter (lavapipe, WARP, llvmpipe).
    Software,
}

#[derive(Debug, thiserror::Error)]
pub enum GpuError {
    #[error("no suitable GPU adapter found: {0}")]
    NoAdapter(String),
    #[error("could not create GPU device: {0}")]
    Device(#[from] wgpu::RequestDeviceError),
    #[error("GPU readback failed: {0}")]
    Readback(String),
    #[error("GPU poll failed: {0}")]
    Poll(#[from] wgpu::PollError),
    #[error("the GPU device was lost; it is recreated on the next frame")]
    Lost,
}

/// Takes finished commands to submit them in order.
type Submitter = Box<dyn Fn(wgpu::CommandBuffer) + Send + Sync>;

/// A headless GPU context: device, queue and what we actually got.
pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub info: wgpu::AdapterInfo,
    /// True when `Auto` could not find hardware and fell back to software.
    /// The UI must show this (docs/ROADMAP.md, phase 2): silent CPU fallback is not allowed.
    pub fell_back: bool,
    /// Set by the driver when the device is lost (driver reset, GPU removed, `destroy`).
    lost: Arc<AtomicBool>,
    /// Who submits; the queue itself without one.
    submitter: Option<Submitter>,
    /// Commands that were given to it and are not done.
    behind: Arc<AtomicUsize>,
}

/// One of those: it is gone once the commands are done, or dropped without being submitted.
struct Behind(Arc<AtomicUsize>);

impl Drop for Behind {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

impl fmt::Debug for Gpu {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Gpu")
            .field("info", &self.info)
            .field("fell_back", &self.fell_back)
            .field("lost", &self.is_lost())
            .finish_non_exhaustive()
    }
}

/// The adapter to use, and whether it is a software one because there is no hardware.
///
/// NOTE: OpenGL is only looked at when nothing else has hardware. wgpu starts every
/// backend it is given, and starting OpenGL next to Vulkan deadlocks NVIDIA's driver on
/// Windows: a thread of the driver ends while it holds the system's library loader and
/// waits, and the thread that opens a Vulkan device waits for that loader.
fn find_adapter(choice: AdapterChoice) -> Result<(wgpu::Adapter, bool), GpuError> {
    let asked_for = wgpu::Backends::from_env();
    let backends = asked_for.unwrap_or(wgpu::Backends::all() - wgpu::Backends::GL);
    if choice == AdapterChoice::Software {
        return match request_adapter(backends, true) {
            Ok(a) => Ok((a, false)),
            Err(e) if asked_for.is_some() => Err(GpuError::NoAdapter(e.to_string())),
            Err(e) => match request_adapter(wgpu::Backends::GL, true) {
                Ok(a) => Ok((a, false)),
                Err(gl) => Err(GpuError::NoAdapter(format!("{e}; OpenGL: {gl}"))),
            },
        };
    }
    let is_hardware = |a: &wgpu::Adapter| a.get_info().device_type != wgpu::DeviceType::Cpu;
    let found = request_adapter(backends, false);
    if asked_for.is_none()
        && !found.as_ref().is_ok_and(is_hardware)
        && let Ok(a) = request_adapter(wgpu::Backends::GL, false)
        && (found.is_err() || is_hardware(&a))
    {
        return Ok((a, false));
    }
    match found {
        Ok(a) => Ok((a, false)),
        Err(hw) => match request_adapter(backends, true) {
            Ok(a) => Ok((a, true)),
            Err(sw) => Err(GpuError::NoAdapter(format!(
                "hardware: {hw}; software: {sw}"
            ))),
        },
    }
}

/// Keeps the drivers of this computer loaded until the process ends. For tests, which open and close
/// devices all the time: without it the drivers are unloaded after each one, which takes most of the
/// time, and on Windows those of NVIDIA and AMD now and then crash.
pub fn keep_drivers() {
    static KEPT: OnceLock<(wgpu::Instance, Vec<wgpu::Adapter>)> = OnceLock::new();
    KEPT.get_or_init(|| {
        let from = wgpu::InstanceDescriptor::new_without_display_handle_from_env();
        let instance = wgpu::Instance::new(from);
        let all = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()));
        (instance, all)
    });
}

fn request_adapter(
    backends: wgpu::Backends,
    force_fallback_adapter: bool,
) -> Result<wgpu::Adapter, wgpu::RequestAdapterError> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
        backends,
        ..wgpu::InstanceDescriptor::new_without_display_handle_from_env()
    });
    pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::HighPerformance,
        force_fallback_adapter,
        compatible_surface: None,
        ..Default::default()
    }))
}

impl Gpu {
    /// Create a device without a window. Honors `WGPU_BACKEND` and friends.
    pub fn new_headless(choice: AdapterChoice) -> Result<Gpu, GpuError> {
        // NOTE: devices are opened one at a time. NVIDIA's Vulkan driver on Windows (621.47)
        // sometimes crashes when several threads open them at once.
        static OPENING: Mutex<()> = Mutex::new(());
        let _turn = OPENING.lock().unwrap_or_else(PoisonError::into_inner);
        let (adapter, fell_back) = find_adapter(choice)?;
        let info = adapter.get_info();
        // Compositions go up to 30000 px a side; ask for the largest textures the adapter has
        // instead of the 8192 default.
        let required_limits = wgpu::Limits {
            max_texture_dimension_2d: adapter.limits().max_texture_dimension_2d,
            ..wgpu::Limits::default()
        };
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("mish-headless"),
                required_limits,
                ..Default::default()
            }))?;
        Ok(Gpu::from_parts(device, queue, info, fell_back))
    }

    /// Wrap a device created elsewhere (the window's device in the app).
    pub fn from_parts(
        device: wgpu::Device,
        queue: wgpu::Queue,
        info: wgpu::AdapterInfo,
        fell_back: bool,
    ) -> Gpu {
        let lost = Arc::new(AtomicBool::new(false));
        let flag = lost.clone();
        device
            .set_device_lost_callback(move |_reason, _message| flag.store(true, Ordering::SeqCst));
        Gpu {
            device,
            queue,
            info,
            fell_back,
            lost,
            submitter: None,
            behind: Arc::default(),
        }
    }

    /// Hand commands to `submit` instead of the queue.
    ///
    /// A window's surface can be configured (after a resize, say) only while its device is
    /// idle, and wgpu treats work that another thread submits in that moment as a fatal
    /// error. A thread that draws with a window's device therefore lets the window's own
    /// thread submit. Reading textures back does not go this way: do not mix the two.
    pub fn submit_through(
        mut self,
        submit: impl Fn(wgpu::CommandBuffer) + Send + Sync + 'static,
    ) -> Gpu {
        self.submitter = Some(Box::new(submit));
        self
    }

    /// Run commands on the GPU, after those given before. Returns what to wait for, unless
    /// another thread submits them.
    pub fn submit(&self, commands: wgpu::CommandBuffer) -> Option<wgpu::SubmissionIndex> {
        match &self.submitter {
            Some(submit) => {
                self.behind.fetch_add(1, Ordering::SeqCst);
                let one = Behind(self.behind.clone());
                commands.on_submitted_work_done(move || drop(one));
                submit(commands);
                None
            }
            None => Some(self.queue.submit([commands])),
        }
    }

    /// How many of the commands that another thread submits are not done yet. It learns of them when
    /// the device is polled, by whichever thread.
    pub fn behind(&self) -> usize {
        self.behind.load(Ordering::SeqCst)
    }

    /// True once the device is lost. Everything made on it must be made again.
    pub fn is_lost(&self) -> bool {
        self.lost.load(Ordering::SeqCst)
    }

    /// Largest texture side this device accepts.
    pub fn max_texture_side(&self) -> u32 {
        self.device.limits().max_texture_dimension_2d
    }

    pub fn is_software(&self) -> bool {
        self.info.device_type == wgpu::DeviceType::Cpu
    }

    /// A one-line description for logs and the status bar.
    pub fn describe(&self) -> AdapterSummary<'_> {
        AdapterSummary(self)
    }

    /// Copy a 2D texture with a 4-byte-per-pixel format into tightly packed rows.
    pub fn read_texture_rgba8(&self, texture: &wgpu::Texture) -> Result<Vec<u8>, GpuError> {
        if texture.format().block_copy_size(None) != Some(4) {
            return Err(GpuError::Readback(format!(
                "format {:?} is not 4 bytes per pixel",
                texture.format()
            )));
        }
        self.read_texture_bytes(texture)
    }

    /// Read an RGBA texture (8-bit unorm, 16-bit float or 32-bit float) as f32 values.
    pub fn read_texture_rgba_f32(&self, texture: &wgpu::Texture) -> Result<Vec<f32>, GpuError> {
        let bytes = self.read_texture_bytes(texture)?;
        Ok(match texture.format() {
            wgpu::TextureFormat::Rgba8Unorm => {
                bytes.iter().map(|b| f32::from(*b) / 255.0).collect()
            }
            wgpu::TextureFormat::Rgba16Float => bytes
                .chunks_exact(2)
                .map(|c| f16_to_f32(u16::from_le_bytes([c[0], c[1]])))
                .collect(),
            wgpu::TextureFormat::Rgba32Float => bytes
                .chunks_exact(4)
                .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
                .collect(),
            other => {
                return Err(GpuError::Readback(format!(
                    "cannot read {other:?} as RGBA float"
                )));
            }
        })
    }

    /// Copy mip level 0 of a 2D texture into tightly packed rows.
    pub fn read_texture_bytes(&self, texture: &wgpu::Texture) -> Result<Vec<u8>, GpuError> {
        if self.is_lost() {
            return Err(GpuError::Lost);
        }
        let size = texture.size();
        let bpp = texture.format().block_copy_size(None).ok_or_else(|| {
            GpuError::Readback(format!("format {:?} cannot be copied", texture.format()))
        })?;
        let row = size.width as usize * bpp as usize;
        let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize);
        // A frame of 8K in floats is larger than a buffer may be: a part after the other.
        let most = self.device.limits().max_buffer_size / padded.max(1) as u64;
        let rows = u64::from(size.height).min(most.max(1)) as u32;
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: (padded * rows as usize) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut out = Vec::with_capacity(row * size.height as usize);
        for top in (0..size.height).step_by(rows.max(1) as usize) {
            let high = rows.min(size.height - top);
            let mut enc = self
                .device
                .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                    label: Some("readback"),
                });
            enc.copy_texture_to_buffer(
                wgpu::TexelCopyTextureInfo {
                    origin: wgpu::Origin3d { x: 0, y: top, z: 0 },
                    ..texture.as_image_copy()
                },
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: 0,
                        bytes_per_row: Some(padded as u32),
                        rows_per_image: Some(high),
                    },
                },
                wgpu::Extent3d {
                    height: high,
                    depth_or_array_layers: 1,
                    ..size
                },
            );
            self.queue.submit([enc.finish()]);

            let (tx, rx) = std::sync::mpsc::channel();
            buffer.map_async(wgpu::MapMode::Read, .., move |r| {
                let _ = tx.send(r);
            });
            self.device.poll(wgpu::PollType::wait_indefinitely())?;
            rx.recv()
                .map_err(|e| GpuError::Readback(e.to_string()))?
                .map_err(|e| GpuError::Readback(e.to_string()))?;

            let mapped = buffer
                .get_mapped_range(..)
                .map_err(|e| GpuError::Readback(e.to_string()))?;
            for chunk in mapped.chunks(padded).take(high as usize) {
                out.extend_from_slice(&chunk[..row]);
            }
            drop(mapped);
            buffer.unmap();
        }
        Ok(out)
    }
}

/// Buffers that pictures were read into, for the next ones: of a large picture a new one takes the
/// system several milliseconds.
pub type Spare = Arc<Mutex<Vec<wgpu::Buffer>>>;

/// More than these are not kept, whatever their sizes are.
const SPARE: usize = 12;

fn used(spare: &Spare, len: u64) -> Option<wgpu::Buffer> {
    let mut all = spare.lock().unwrap_or_else(PoisonError::into_inner);
    let at = all.iter().position(|b| b.size() == len)?;
    Some(all.remove(at))
}

/// For the next one of its size. The one that waits longest has to go.
fn give_back(spare: &Spare, buffer: wgpu::Buffer) {
    let mut all = spare.lock().unwrap_or_else(PoisonError::into_inner);
    if all.len() >= SPARE {
        all.remove(0);
    }
    all.push(buffer);
}

/// A plane of a picture that goes to a texture: where it is in the bytes, and how far its rows are
/// apart.
#[derive(Debug)]
pub struct Upload<'a> {
    pub to: &'a wgpu::Texture,
    pub bytes: &'a [u8],
    pub stride: usize,
}

impl Gpu {
    /// Copy planes to their textures, before all commands that are submitted later. The buffers
    /// between are used again: `write_texture` takes new memory each time, and for a 4K frame the
    /// system needs longer to give it than the copy takes. False if this device cannot do that, or
    /// if there is too little in `bytes`; then nothing was copied.
    pub fn upload(&self, planes: &[Upload<'_>], spare: &Spare) -> bool {
        const ROW: usize = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize;
        if self.submitter.is_some() || self.is_lost() {
            return false;
        }
        // Where each begins, the length of its rows, and how far those are apart in between.
        let mut places = Vec::with_capacity(planes.len());
        let mut len = 0;
        for p in planes {
            let size = p.to.size();
            let Some(bytes) = p.to.format().block_copy_size(None) else {
                return false;
            };
            let row = size.width as usize * bytes as usize;
            let rows = size.height as usize;
            let there = p.stride * rows.saturating_sub(1) + row;
            if row == 0 || rows == 0 || p.stride < row || p.bytes.len() < there {
                return false;
            }
            let padded = row.next_multiple_of(ROW);
            places.push((len, row, padded));
            len += padded * rows;
        }
        if len == 0 || len as u64 > self.device.limits().max_buffer_size {
            return false;
        }
        let buffer = used(spare, len as u64).unwrap_or_else(|| {
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("upload"),
                size: len as u64,
                usage: wgpu::BufferUsages::MAP_WRITE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: true,
            })
        });
        let Ok(mut mapped) = buffer.get_mapped_range_mut(..) else {
            return false;
        };
        for (p, (at, row, padded)) in planes.iter().zip(&places) {
            for (i, from) in p.bytes.chunks(p.stride).enumerate() {
                if i == p.to.height() as usize {
                    break;
                }
                let at = at + i * padded;
                mapped.slice(at..at + row).copy_from_slice(&from[..*row]);
            }
        }
        drop(mapped);
        buffer.unmap();
        let mut enc = self.device.create_command_encoder(&Default::default());
        for (p, (at, _, padded)) in planes.iter().zip(&places) {
            enc.copy_buffer_to_texture(
                wgpu::TexelCopyBufferInfo {
                    buffer: &buffer,
                    layout: wgpu::TexelCopyBufferLayout {
                        offset: *at as u64,
                        bytes_per_row: Some(*padded as u32),
                        rows_per_image: Some(p.to.height()),
                    },
                },
                p.to.as_image_copy(),
                p.to.size(),
            );
        }
        self.queue.submit([enc.finish()]);
        // It can be written to again once the graphics card has read it.
        let (own, spare) = (buffer.clone(), spare.clone());
        buffer.map_async(wgpu::MapMode::Write, .., move |r| {
            if r.is_ok() {
                give_back(&spare, own);
            }
        });
        true
    }
}

/// A picture on its way from the graphics card. Whoever made it can go on, and another thread
/// takes it when it is there.
#[derive(Debug)]
pub struct Reading {
    device: wgpu::Device,
    lost: Arc<AtomicBool>,
    after: wgpu::SubmissionIndex,
    buffer: wgpu::Buffer,
    mapped: mpsc::Receiver<Result<(), wgpu::BufferAsyncError>>,
    spare: Spare,
    row: usize,
    padded: usize,
    rows: usize,
}

impl Gpu {
    /// Copy a 2D texture and begin to read it. Nothing if it does not fit into one buffer, or if
    /// another thread submits the commands of this device: [`Gpu::read_texture_bytes`] reads those.
    pub fn start_reading(
        &self,
        texture: &wgpu::Texture,
        spare: &Spare,
    ) -> Result<Option<Reading>, GpuError> {
        if self.is_lost() {
            return Err(GpuError::Lost);
        }
        let size = texture.size();
        let format = texture.format();
        let bytes = format
            .block_copy_size(None)
            .ok_or_else(|| GpuError::Readback(format!("format {format:?} cannot be copied")))?;
        let row = size.width as usize * bytes as usize;
        let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize);
        let rows = size.height as usize;
        let len = (padded * rows) as u64;
        if self.submitter.is_some() || len == 0 || len > self.device.limits().max_buffer_size {
            return Ok(None);
        }
        let buffer = self.buffer_to_read(len, spare);
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded as u32),
                    rows_per_image: Some(size.height),
                },
            },
            wgpu::Extent3d {
                depth_or_array_layers: 1,
                ..size
            },
        );
        Ok(Some(self.read_after(
            enc,
            buffer,
            spare,
            [row, padded, rows],
        )))
    }

    /// The same with the first `len` bytes of a buffer, a multiple of four. `enc` has the commands
    /// that fill it.
    pub fn start_reading_buffer(
        &self,
        mut enc: wgpu::CommandEncoder,
        from: &wgpu::Buffer,
        len: u64,
        spare: &Spare,
    ) -> Result<Option<Reading>, GpuError> {
        if self.is_lost() {
            return Err(GpuError::Lost);
        }
        if self.submitter.is_some() || len == 0 || len > self.device.limits().max_buffer_size {
            return Ok(None);
        }
        let buffer = self.buffer_to_read(len, spare);
        enc.copy_buffer_to_buffer(from, 0, &buffer, 0, len);
        let len = len as usize;
        Ok(Some(self.read_after(enc, buffer, spare, [len, len, 1])))
    }

    fn buffer_to_read(&self, len: u64, spare: &Spare) -> wgpu::Buffer {
        used(spare, len).unwrap_or_else(|| {
            self.device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("reading"),
                size: len,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            })
        })
    }

    fn read_after(
        &self,
        enc: wgpu::CommandEncoder,
        buffer: wgpu::Buffer,
        spare: &Spare,
        [row, padded, rows]: [usize; 3],
    ) -> Reading {
        let after = self.queue.submit([enc.finish()]);
        let (tx, mapped) = mpsc::channel();
        buffer.map_async(wgpu::MapMode::Read, .., move |r| {
            let _ = tx.send(r);
        });
        Reading {
            device: self.device.clone(),
            lost: self.lost.clone(),
            after,
            buffer,
            mapped,
            spare: spare.clone(),
            row,
            padded,
            rows,
        }
    }
}

impl Reading {
    /// How many bytes there are, without anything between the rows.
    pub fn len(&self) -> usize {
        self.row * self.rows
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Wait until the picture is there and copy it to `out`, which has [`Reading::len`] bytes.
    pub fn finish(self, out: &mut [u8]) -> Result<(), GpuError> {
        if out.len() != self.len() {
            return Err(GpuError::Readback("another size".into()));
        }
        let failed = |e: &dyn fmt::Display| match self.lost.load(Ordering::SeqCst) {
            true => GpuError::Lost,
            false => GpuError::Readback(e.to_string()),
        };
        self.device.poll(wgpu::PollType::Wait {
            submission_index: Some(self.after.clone()),
            timeout: None,
        })?;
        self.mapped
            .recv()
            .map_err(|e| failed(&e))?
            .map_err(|e| failed(&e))?;
        let mapped = self.buffer.get_mapped_range(..).map_err(|e| failed(&e))?;
        for (to, from) in out
            .chunks_exact_mut(self.row)
            .zip(mapped.chunks(self.padded))
        {
            to.copy_from_slice(&from[..self.row]);
        }
        drop(mapped);
        self.buffer.unmap();
        give_back(&self.spare, self.buffer.clone());
        Ok(())
    }
}

/// Single to half precision, round to nearest even; overflow gives infinity.
pub fn f32_to_f16(v: f32) -> u16 {
    let bits = v.to_bits();
    let sign = ((bits >> 16) & 0x8000) as u16;
    let exp = ((bits >> 23) & 0xff) as i32;
    let man = bits & 0x7f_ffff;
    if exp == 0xff {
        return sign | 0x7c00 | if man != 0 { 0x200 } else { 0 };
    }
    let e = exp - 127 + 15;
    if e >= 0x1f {
        return sign | 0x7c00;
    }
    if e <= 0 {
        if e < -10 {
            return sign;
        }
        // Subnormal half: shift the mantissa with its implicit bit.
        let m = man | 0x80_0000;
        let shift = (14 - e) as u32;
        let half = m >> shift;
        let rem = m & ((1 << shift) - 1);
        let mid = 1 << (shift - 1);
        let round = u32::from(rem > mid || (rem == mid && half & 1 == 1));
        return sign | (half + round) as u16;
    }
    let half = ((e as u32) << 10) | (man >> 13);
    let rem = man & 0x1fff;
    let round = u32::from(rem > 0x1000 || (rem == 0x1000 && half & 1 == 1));
    // A carry out of the mantissa correctly bumps the exponent (up to infinity).
    sign | (half + round) as u16
}

/// Round a value to the nearest half-precision value.
pub fn round_to_f16(v: f32) -> f32 {
    f16_to_f32(f32_to_f16(v))
}

/// IEEE 754 half to single precision (readback of 16-bit float textures).
pub fn f16_to_f32(h: u16) -> f32 {
    let sign = u32::from(h >> 15) << 31;
    let exp = u32::from((h >> 10) & 0x1f);
    let man = u32::from(h & 0x3ff);
    let bits = match (exp, man) {
        (0, 0) => sign,
        (0, m) => {
            // Subnormal: normalise.
            let shift = m.leading_zeros() - 21;
            let m = (m << shift) & 0x3ff;
            sign | ((113 - shift) << 23) | (m << 13)
        }
        (31, 0) => sign | 0x7f80_0000,
        (31, m) => sign | 0x7f80_0000 | (m << 13),
        (e, m) => sign | ((e + 112) << 23) | (m << 13),
    };
    f32::from_bits(bits)
}

#[cfg(test)]
mod tests {
    use super::f16_to_f32;

    #[test]
    fn half_conversion() {
        assert_eq!(f16_to_f32(0x3c00), 1.0);
        assert_eq!(f16_to_f32(0xc000), -2.0);
        assert_eq!(f16_to_f32(0x7bff), 65504.0);
        assert_eq!(f16_to_f32(0x0001), 2f32.powi(-24));
        assert_eq!(f16_to_f32(0x3555), 0.333_251_95);
        assert!(f16_to_f32(0x7c00).is_infinite());
    }

    #[test]
    fn half_round_trip_is_exact_for_every_half() {
        use super::f32_to_f16;
        for h in 0..=u16::MAX {
            let f = f16_to_f32(h);
            if f.is_nan() {
                continue;
            }
            assert_eq!(f32_to_f16(f), h, "{h:#06x} {f}");
        }
        assert_eq!(f32_to_f16(1.0 + 2f32.powi(-11)), 0x3c00, "ties to even");
        assert_eq!(
            f32_to_f16(1.0 + 3.0 * 2f32.powi(-11)),
            0x3c02,
            "ties to even, up"
        );
        assert_eq!(f32_to_f16(1e6), 0x7c00);
    }
}

/// Display helper for [`Gpu::describe`].
#[derive(Debug)]
pub struct AdapterSummary<'a>(&'a Gpu);

impl fmt::Display for AdapterSummary<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let i = &self.0.info;
        write!(f, "{} ({:?}, {:?})", i.name, i.backend, i.device_type)?;
        if self.0.fell_back {
            f.write_str(" [software fallback: no hardware adapter]")?;
        }
        Ok(())
    }
}
