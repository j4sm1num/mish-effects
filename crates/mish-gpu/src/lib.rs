// SPDX-License-Identifier: GPL-3.0-only
//! GPU device, texture pool, pipeline cache and pass graph.
//!
//! Phase 0 provides headless device creation and texture readback. Readback exists for
//! export and tests only: preview must never read frames back (docs/ARCHITECTURE.md).
// Unsafe is permitted here (docs/ARCHITECTURE.md) but every block needs a `// SAFETY:` comment and a test.
#![deny(unsafe_code)]

use std::fmt;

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
}

/// A headless GPU context: device, queue and what we actually got.
#[derive(Debug)]
pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub info: wgpu::AdapterInfo,
    /// True when `Auto` could not find hardware and fell back to software.
    /// The UI must show this (docs/ROADMAP.md, phase 2): silent CPU fallback is not allowed.
    pub fell_back: bool,
}

impl Gpu {
    /// Create a device without a window. Honors `WGPU_BACKEND` and friends.
    pub fn new_headless(choice: AdapterChoice) -> Result<Gpu, GpuError> {
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle_from_env());
        let request = |force_fallback_adapter: bool| {
            pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                force_fallback_adapter,
                compatible_surface: None,
                ..Default::default()
            }))
        };
        let (adapter, fell_back) = match choice {
            AdapterChoice::Software => (
                request(true).map_err(|e| GpuError::NoAdapter(e.to_string()))?,
                false,
            ),
            AdapterChoice::Auto => match request(false) {
                Ok(a) => (a, false),
                Err(hw) => (
                    request(true).map_err(|sw| {
                        GpuError::NoAdapter(format!("hardware: {hw}; software: {sw}"))
                    })?,
                    true,
                ),
            },
        };
        let info = adapter.get_info();
        let (device, queue) =
            pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("mish-headless"),
                ..Default::default()
            }))?;
        Ok(Gpu {
            device,
            queue,
            info,
            fell_back,
        })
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
        let size = texture.size();
        if texture.format().block_copy_size(None) != Some(4) {
            return Err(GpuError::Readback(format!(
                "format {:?} is not 4 bytes per pixel",
                texture.format()
            )));
        }
        let row = size.width as usize * 4;
        let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT as usize);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("readback"),
            size: (padded * size.height as usize) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut enc = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("readback"),
            });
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
        let mut out = Vec::with_capacity(row * size.height as usize);
        for chunk in mapped.chunks(padded) {
            out.extend_from_slice(&chunk[..row]);
        }
        drop(mapped);
        buffer.unmap();
        Ok(out)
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
