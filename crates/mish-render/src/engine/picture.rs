// SPDX-License-Identifier: GPL-3.0-only
//! Pictures from footage on their way to the graphics card.
//!
//! A decoded frame goes there as the decoder left it: planes of 8 or 16 bit samples, a few
//! bytes a pixel. The convert pass puts them together and brings them into the working
//! space at once (`shaders/planes.wgsl`). As four floats a pixel the same frame is ten
//! times as large, and the processor would need longer to work it out than to decode it.

use super::{Engine, Held, Layouts, Look, RenderError, Run, full_view, level_view, mip_levels};
use crate::plan::{FootagePlan, Key};
use mish_core::project::AlphaMode;
use mish_media::frame::{Decoding, Family, FrameDesc};
use mish_media::source::{self, Field};
use std::sync::atomic::{AtomicU64, Ordering};
use wgpu::util::DeviceExt;

/// A decoded footage frame: straight or premultiplied RGBA as the footage says.
#[derive(Debug)]
pub struct Image {
    pub width: u32,
    pub height: u32,
    pixels: Pixels,
    /// Its own in this process: the copy on the graphics card is found by it.
    id: u64,
}

#[derive(Clone, Debug)]
pub enum Pixels {
    /// `width × height × 4` values, rows top to bottom.
    Rgba(Vec<f32>),
    Planes(Planes),
}

/// A frame as the decoder left it, and what is to be done to it.
#[derive(Clone, Debug)]
pub struct Planes {
    desc: FrameDesc,
    data: Vec<u8>,
    /// Clockwise, in degrees.
    rotation: u16,
    /// Show only this field; the lines of the other are filled in.
    field: Option<Field>,
}

impl Planes {
    /// `None` if the description does not fit the data.
    pub fn new(
        desc: &FrameDesc,
        payload: &[u8],
        rotation: u16,
        field: Option<Field>,
    ) -> Option<Planes> {
        desc.validate(payload.len()).ok()?;
        let data = payload.get(..desc.payload_len().ok()?)?.to_vec();
        Some(Planes {
            desc: desc.clone(),
            data,
            rotation,
            field,
        })
    }

    /// Size of the picture once it is turned.
    fn size(&self) -> (u32, u32) {
        let (w, h) = (self.desc.width, self.desc.height);
        if self.rotation % 180 == 90 {
            (h, w)
        } else {
            (w, h)
        }
    }

    /// The same picture worked out here instead of in the shader.
    pub fn to_rgba(&self) -> Option<Image> {
        let (mut w, mut h) = (self.desc.width, self.desc.height);
        let mut px = vec![0.0f32; w as usize * h as usize * 4];
        mish_media::to_rgba(&self.desc, &self.data, &mut px).ok()?;
        if let Some(field) = self.field {
            source::separate_field(&mut px, w, h, field);
        }
        if self.rotation != 0 {
            (px, w, h) = source::rotate(&px, w, h, self.rotation);
        }
        Some(Image::new(w, h, px))
    }

    /// Whether the rows can be handed over as they lie: whole samples from one to the next.
    fn even(&self) -> bool {
        let bps = self.desc.bytes_per_sample() as u64;
        self.desc
            .planes
            .iter()
            .all(|p| p.stride.is_multiple_of(bps) && u32::try_from(p.stride).is_ok())
    }
}

impl Image {
    fn with(width: u32, height: u32, pixels: Pixels) -> Image {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        Image {
            width,
            height,
            pixels,
            id: NEXT.fetch_add(1, Ordering::Relaxed),
        }
    }

    pub fn new(width: u32, height: u32, rgba: Vec<f32>) -> Image {
        Image::with(width, height, Pixels::Rgba(rgba))
    }

    /// From the planes of a decoded frame. Rows no texture can take are put together here.
    pub fn from_planes(planes: Planes) -> Option<Image> {
        if !planes.even() {
            return planes.to_rgba();
        }
        let (w, h) = planes.size();
        Some(Image::with(w, h, Pixels::Planes(planes)))
    }

    pub fn pixels(&self) -> &Pixels {
        &self.pixels
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct PlanesU {
    size: [u32; 2],
    shift: [u32; 2],
    luma: [f32; 2],
    chroma: [f32; 2],
    chroma_at: [f32; 2],
    matrix: [f32; 2],
    full: f32,
    kind: u32,
    flags: u32,
    turn: u32,
    field: u32,
    pad: [u32; 3],
}

/// Bindings of the convert pass when it reads planes. Binding 1 is what it has anyway.
pub(super) fn layout() -> [wgpu::BindGroupLayoutEntry; 6] {
    let plane = |binding| wgpu::BindGroupLayoutEntry {
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Uint,
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        ..super::tex_entry(binding)
    };
    [
        plane(0),
        super::uniform_entry(1),
        plane(2),
        plane(3),
        plane(4),
        super::uniform_entry(5),
    ]
}

/// What the convert pass reads.
#[derive(Debug)]
pub(super) enum Source {
    Picture(wgpu::Texture),
    /// Three planes and alpha, and how to read them.
    Planes(Box<[wgpu::TextureView; 4]>, wgpu::Buffer),
}

impl Source {
    pub(super) fn bind(
        &self,
        d: &wgpu::Device,
        layouts: &Layouts,
        convert: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        let view = |binding, view| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        };
        let convert = wgpu::BindGroupEntry {
            binding: 1,
            resource: convert.as_entire_binding(),
        };
        match self {
            Source::Picture(t) => d.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("convert"),
                layout: &layouts.convert,
                entries: &[view(0, &full_view(t)), convert],
            }),
            Source::Planes(views, how) => {
                let [a, b, c, alpha] = &**views;
                d.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("planes"),
                    layout: &layouts.planes,
                    entries: &[
                        view(0, a),
                        convert,
                        view(2, b),
                        view(3, c),
                        view(4, alpha),
                        wgpu::BindGroupEntry {
                            binding: 5,
                            resource: how.as_entire_binding(),
                        },
                    ],
                })
            }
        }
    }
}

fn texture(
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
) -> wgpu::TextureDescriptor<'static> {
    wgpu::TextureDescriptor {
        label: Some("footage"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    }
}

impl Engine {
    /// A footage frame in the working space with its mip levels. It stays in the cache, so
    /// a layer that moves over a still, or is edited, does not bring it here every time.
    pub(super) fn footage_source(
        &mut self,
        f: &FootagePlan,
        format: wgpu::TextureFormat,
        run: &mut Run<'_>,
    ) -> Result<Option<Held>, RenderError> {
        let Some(img) = run.media.frame(f.item, f.seconds) else {
            return Ok(None);
        };
        let flags = match f.alpha {
            AlphaMode::Straight => 1,
            AlphaMode::Premultiplied => 0,
            AlphaMode::Ignore => 2,
        } | if f.linearize { 4 } else { 0 };
        let key = {
            let mut k = Key::new();
            k.str("footage picture");
            k.u64(img.id);
            k.u64(flags.into());
            k.str(&format!("{format:?} {:?}", f.conversion));
            k.finish()
        };
        if let Some(t) = self.cache.get(key) {
            return Ok(Some(Held::Shared(t)));
        }
        let Some(raw) = self.upload_image(&img) else {
            return Ok(None);
        };
        let levels = mip_levels(img.width, img.height);
        let t = self.acquire(img.width, img.height, format, levels);
        let target = level_view(&t, 0);
        let look = (flags, Look::default());
        self.convert_into(&raw, &target, &f.conversion, look, format, run)?;
        self.gen_mips(&t, format, run);
        if !self.cache_prefixes {
            return Ok(Some(Held::Pooled(t)));
        }
        // Worth less than anything drawn: the frames of a film that plays are used once
        // and are the first to make room.
        let work = f64::from(img.width) * f64::from(img.height);
        self.cache.insert(key, t.clone(), work);
        Ok(Some(Held::Shared(t)))
    }

    /// Textures are new every time: what is written to one happens before the commands of
    /// this frame, so one from the pool could still be in use by them.
    fn upload_image(&mut self, img: &Image) -> Option<Source> {
        if img.width == 0 || img.height == 0 {
            return None;
        }
        self.stats.uploads += 1;
        let d = &self.gpu.device;
        let planes = match &img.pixels {
            Pixels::Planes(p) => p,
            Pixels::Rgba(px) => {
                if px.len() != img.width as usize * img.height as usize * 4 {
                    return None;
                }
                return Some(Source::Picture(d.create_texture_with_data(
                    &self.gpu.queue,
                    &texture(img.width, img.height, wgpu::TextureFormat::Rgba32Float),
                    wgpu::util::TextureDataOrder::LayerMajor,
                    bytemuck::cast_slice(px),
                )));
            }
        };
        let desc = &planes.desc;
        let format = match desc.bytes_per_sample() {
            1 => wgpu::TextureFormat::R8Uint,
            2 => wgpu::TextureFormat::R16Uint,
            // Floats by their bits.
            _ => wgpu::TextureFormat::R32Uint,
        };
        let mut views = Vec::with_capacity(4);
        for p in &desc.planes {
            let t = d.create_texture(&texture(p.width, p.height, format));
            self.gpu.queue.write_texture(
                t.as_image_copy(),
                planes.data.get(p.offset as usize..)?,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(u32::try_from(p.stride).ok()?),
                    rows_per_image: None,
                },
                t.size(),
            );
            views.push(full_view(&t));
        }
        let how = Decoding::of(desc);
        let u = PlanesU {
            size: [desc.width, desc.height],
            shift: desc.chroma_shift.map(u32::from),
            luma: how.luma,
            chroma: how.chroma,
            chroma_at: how.chroma_offset,
            matrix: how.matrix.unwrap_or_default(),
            full: how.full,
            kind: match (desc.family, how.matrix) {
                (Family::Gray, _) => 1,
                (_, Some(_)) => 2,
                (_, None) => 0,
            },
            flags: u32::from(desc.alpha) | u32::from(desc.bits == 32) << 1,
            turn: match planes.rotation {
                90 => 1,
                180 => 2,
                270 => 3,
                _ => 0,
            },
            field: match planes.field {
                None => 0,
                Some(Field::Top) => 1,
                Some(Field::Bottom) => 2,
            },
            pad: [0; 3],
        };
        let how = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("planes"),
            contents: bytemuck::bytes_of(&u),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let first = views.first()?.clone();
        let last = views.last()?.clone();
        // Planes a frame lacks are never read, but something has to be bound.
        let at = |i: usize| views.get(i).unwrap_or(&first).clone();
        Some(Source::Planes(Box::new([at(0), at(1), at(2), last]), how))
    }
}
