// SPDX-License-Identifier: GPL-3.0-only
//! Runs a [`CompPlan`] on the GPU.
//!
//! Each layer is drawn into a composition-space texture by the layer pass, then the blend
//! pass combines it with the composite below into a new texture (ping-pong). Nested
//! compositions render into their own textures with mip levels. Intermediate textures come
//! from a pool; finished composites go into a cache keyed by the plan's hashes, so a later
//! render that shares a prefix of layers starts from the cached composite.

mod cache;
mod drawing;
pub(crate) mod effects;
mod large;
mod picture;

pub use cache::DEFAULT_CACHE_BYTES;
pub use picture::{Image, Pixels, Planes};

use crate::blend::BlendParams;
use crate::plan::{CompPlan, Depth, LayerPlan, MAX_SAMPLES, SourcePlan, TextPlan};
use crate::profile::{Clock, Profile};
use cache::Cache;
pub(crate) use large::piece_side;
use mish_color::{ColorEngine, Conversion, LutFormat};
use mish_core::Id;
use mish_gpu::{Gpu, GpuError};
use mish_vector::kurbo::Affine;
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use wgpu::util::DeviceExt;

const COMMON: &str = include_str!("shaders/common.wgsl");
const LAYER: &str = include_str!("shaders/layer.wgsl");
const BLEND: &str = include_str!("shaders/blend.wgsl");
const MIP: &str = include_str!("shaders/mip.wgsl");
const CONVERT: &str = include_str!("shaders/convert.wgsl");
/// Where the convert pass takes its pixels: from a picture, or from the planes of a frame.
const PICTURE: &str = "
@group(0) @binding(0) var input: texture_2d<f32>;
fn source_pixel(p: vec2<i32>) -> vec4<f32> { return textureLoad(input, p, 0); }
";
const PLANES: &str = include_str!("shaders/planes.wgsl");

#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    #[error(transparent)]
    Plan(#[from] crate::plan::PlanError),
    #[error(transparent)]
    Gpu(#[from] GpuError),
    #[error(transparent)]
    Color(#[from] mish_color::ColorError),
    #[error("the render was cancelled by a newer request")]
    Cancelled,
    #[error("{width}×{height} is larger than this GPU's limit of {max} pixels a side")]
    TooLarge { width: u32, height: u32, max: u32 },
}

/// Where footage frames come from: [`crate::FootageMedia`] decodes them, tests supply them.
pub trait Media {
    fn frame(&self, item: Id, seconds: f64) -> Option<Arc<Image>>;
}

/// No footage at all.
#[derive(Clone, Copy, Debug, Default)]
pub struct NoMedia;

impl Media for NoMedia {
    fn frame(&self, _item: Id, _seconds: f64) -> Option<Arc<Image>> {
        None
    }
}

/// Cancels a render from another thread. A newer request cancels the older one through
/// [`Latest`].
#[derive(Clone, Debug, Default)]
pub struct CancelToken(Arc<AtomicBool>);

impl CancelToken {
    pub fn new() -> CancelToken {
        CancelToken::default()
    }
    pub fn cancel(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::SeqCst)
    }
}

/// Hands out tokens; each new one cancels the one before, so only the latest request for a
/// viewer finishes.
#[derive(Debug, Default)]
pub struct Latest(std::sync::Mutex<CancelToken>);

impl Latest {
    pub fn begin(&self) -> CancelToken {
        let mut cur = self.0.lock().unwrap_or_else(|e| e.into_inner());
        cur.cancel();
        *cur = CancelToken::new();
        cur.clone()
    }
}

/// What a render did, for tests and the performance HUD.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Stats {
    pub layer_passes: u32,
    pub blend_passes: u32,
    pub effect_passes: u32,
    pub comps_rendered: u32,
    pub cache_hits: u32,
    pub textures_created: u32,
    /// Footage frames brought to the graphics card.
    pub uploads: u32,
    pub missing_media: u32,
    /// Times a frame was handed to the graphics card before it was finished.
    pub portions: u32,
    /// Times the engine rebuilt itself after the GPU device was lost.
    pub device_recoveries: u32,
}

/// A rendered composite in the working format, premultiplied.
#[derive(Clone, Debug)]
pub struct Frame {
    pub texture: wgpu::Texture,
    pub width: u32,
    pub height: u32,
    pub depth: Depth,
    pub key: u64,
    /// False if footage could not be read: the frame may look different later.
    pub complete: bool,
}

/// How a frame leaves the working space.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Output {
    pub format: wgpu::TextureFormat,
    pub conversion: Option<Conversion>,
    pub encode_srgb: bool,
    /// Straight alpha, as PNG and most files expect.
    pub straight_alpha: bool,
    /// How a viewer looks at the frame; the default leaves it as rendered.
    pub look: Look,
}

/// Which channel a viewer shows. One channel shows as grey, opaque.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Channel {
    #[default]
    Rgb,
    Red,
    Green,
    Blue,
    Alpha,
}

/// A viewer's way of looking at a frame, applied on output only: exposure in stops on
/// linear light before the display transform, then one channel.
#[derive(Clone, Copy, Debug, Default)]
pub struct Look {
    pub channel: Channel,
    pub exposure: f32,
}

// Exposure compares by its bits, so a look can key caches and frames.
impl PartialEq for Look {
    fn eq(&self, other: &Look) -> bool {
        self.channel == other.channel && self.exposure.to_bits() == other.exposure.to_bits()
    }
}

impl Eq for Look {}

impl std::hash::Hash for Look {
    fn hash<H: std::hash::Hasher>(&self, h: &mut H) {
        self.channel.hash(h);
        self.exposure.to_bits().hash(h);
    }
}

impl Output {
    /// 8-bit straight-alpha output for PNG, using the project's color settings.
    pub fn png(
        project: &mish_core::Project,
        color: &dyn ColorEngine,
    ) -> Result<Output, RenderError> {
        Output::for_project(project, color, wgpu::TextureFormat::Rgba8Unorm)
    }

    pub fn for_project(
        project: &mish_core::Project,
        color: &dyn ColorEngine,
        format: wgpu::TextureFormat,
    ) -> Result<Output, RenderError> {
        Ok(match crate::plan::WorkingColor::of(project) {
            crate::plan::WorkingColor::Unmanaged { linear } => Output {
                format,
                conversion: None,
                encode_srgb: linear,
                straight_alpha: true,
                look: Look::default(),
            },
            crate::plan::WorkingColor::Managed { config, space } => {
                let (display, view) = color.default_display_view(&config)?;
                Output {
                    format,
                    conversion: Some(Conversion::Display {
                        config,
                        from: space,
                        display,
                        view,
                    }),
                    encode_srgb: false,
                    straight_alpha: true,
                    look: Look::default(),
                }
            }
        })
    }
}

pub fn working_format(depth: Depth) -> wgpu::TextureFormat {
    match depth {
        Depth::Eight | Depth::Sixteen => wgpu::TextureFormat::Rgba16Float,
        Depth::ThirtyTwo => wgpu::TextureFormat::Rgba32Float,
    }
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct LayerU {
    kind: u32,
    n: u32,
    flags: u32,
    levels: u32,
    solid: [f32; 4],
    size: [f32; 4],
    /// 0 none, 1 by the pixel of the frame, 2 by the place in the source.
    mask: [u32; 4],
    /// The map onto the masks.
    m0: [f32; 4],
    m1: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct SampleU {
    r0: [f32; 4],
    r1: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct BlendU {
    mode: u32,
    seed: u32,
    flags: u32,
    matte_mode: u32,
    origin: [u32; 2],
    pad: [u32; 2],
}

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct ConvU {
    flags: u32,
    /// 0 all, 1 red, 2 green, 3 blue, 4 alpha.
    channel: u32,
    /// Stops.
    exposure: f32,
    pad: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct TexKey {
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
    levels: u32,
}

/// Reuses intermediate textures between passes and frames.
#[derive(Debug, Default)]
struct Pool {
    free: HashMap<TexKey, Vec<wgpu::Texture>>,
    /// Size of the last frame. Another size drops the spare textures: they would hardly
    /// be used again, and every region drawn in the viewer would leave its own behind.
    frame: [u32; 2],
}

/// Passes over a frame that are handed to the graphics card together. The memory of a list of
/// commands is used again and never given back, so one list for all of a frame of a thousand
/// passes would leave every list as large as that, a gigabyte and more.
const PASSES_AT_ONCE: u32 = 64;

/// Portions of a frame that the graphics card may be behind. Each has a list of its own, so a
/// frame of thousands of portions would otherwise leave thousands of lists.
const PORTIONS_AT_ONCE: usize = 8;

const POOL_PER_KEY: usize = 8;
/// Spare textures of more sizes than this are dropped: moving shapes and masks leave one of
/// another size behind with every frame.
const POOL_KEYS: usize = 48;

/// A texture this render holds: back to the pool when done, unless the cache owns it.
#[derive(Debug)]
enum Held {
    Pooled(wgpu::Texture),
    Shared(wgpu::Texture),
}

impl Held {
    fn tex(&self) -> &wgpu::Texture {
        match self {
            Held::Pooled(t) | Held::Shared(t) => t,
        }
    }
}

#[derive(Debug)]
struct FormatPipes {
    layer: wgpu::RenderPipeline,
    blend: wgpu::RenderPipeline,
    mip: wgpu::RenderPipeline,
    reduce: wgpu::RenderPipeline,
}

#[derive(Debug)]
struct ConvertPipe {
    pipeline: wgpu::RenderPipeline,
    /// Bind group 1 with the OCIO resources, if the conversion has any.
    resources: Option<wgpu::BindGroup>,
}

#[derive(Debug)]
struct Layouts {
    layer: wgpu::BindGroupLayout,
    blend: wgpu::BindGroupLayout,
    mip: wgpu::BindGroupLayout,
    reduce: wgpu::BindGroupLayout,
    convert: wgpu::BindGroupLayout,
    planes: wgpu::BindGroupLayout,
}

type GpuFactory = Box<dyn Fn() -> Result<Gpu, GpuError> + Send>;

/// The GPU renderer. Owns the device-dependent state and rebuilds it if the device is lost;
/// the project lives on the CPU and is never affected.
pub struct Engine {
    /// Pictures with a longer side are brought to the graphics card in parts.
    largest: u32,
    gpu: Gpu,
    factory: GpuFactory,
    color: Arc<dyn ColorEngine>,
    layouts: Layouts,
    pipes: HashMap<wgpu::TextureFormat, FormatPipes>,
    converts: HashMap<(Option<Conversion>, wgpu::TextureFormat, bool), Arc<ConvertPipe>>,
    pool: Pool,
    cache: Cache,
    dummy: wgpu::Texture,
    vector: drawing::VectorPipes,
    effects: effects::EffectPipes,
    /// Text masks by text, style and scale, most recently used last.
    texts: Vec<(u64, Arc<mish_text::Raster>)>,
    /// Keep every intermediate composite in the cache (on by default).
    pub cache_prefixes: bool,
    pub stats: Stats,
}

impl std::fmt::Debug for Engine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Engine")
            .field("gpu", &self.gpu.describe().to_string())
            .field("stats", &self.stats)
            .finish_non_exhaustive()
    }
}

fn tex_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn uniform_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

fn layouts(d: &wgpu::Device) -> Layouts {
    let make = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
        d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some(label),
            entries,
        })
    };
    Layouts {
        layer: make(
            "layer",
            &[
                uniform_entry(0),
                uniform_entry(1),
                tex_entry(2),
                tex_entry(3),
                tex_entry(4),
            ],
        ),
        blend: make(
            "blend",
            &[
                uniform_entry(0),
                tex_entry(1),
                tex_entry(2),
                tex_entry(3),
                tex_entry(4),
            ],
        ),
        mip: make("mip", &[tex_entry(0)]),
        reduce: make("reduce", &large::layout()),
        convert: make("convert", &[tex_entry(0), uniform_entry(1)]),
        planes: make("planes", &picture::layout()),
    }
}

fn pipeline(
    d: &wgpu::Device,
    source: &str,
    entry: &str,
    layouts: &[&wgpu::BindGroupLayout],
    format: wgpu::TextureFormat,
) -> wgpu::RenderPipeline {
    let module = d.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some(entry),
        source: wgpu::ShaderSource::Wgsl(format!("{COMMON}\n{source}").into()),
    });
    let groups: Vec<Option<&wgpu::BindGroupLayout>> = layouts.iter().map(|l| Some(*l)).collect();
    let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: Some(entry),
        bind_group_layouts: &groups,
        immediate_size: 0,
    });
    let half = f64::from(u8::from(format == wgpu::TextureFormat::Rgba16Float));
    d.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(entry),
        layout: Some(&pl),
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs_fullscreen"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some(entry),
            compilation_options: wgpu::PipelineCompilationOptions {
                constants: &[("STORE_HALF", half)],
                ..Default::default()
            },
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: None,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

fn full_view(t: &wgpu::Texture) -> wgpu::TextureView {
    t.create_view(&Default::default())
}

fn level_view(t: &wgpu::Texture, level: u32) -> wgpu::TextureView {
    t.create_view(&wgpu::TextureViewDescriptor {
        base_mip_level: level,
        mip_level_count: Some(1),
        ..Default::default()
    })
}

fn draw(
    enc: &mut wgpu::CommandEncoder,
    pipeline: &wgpu::RenderPipeline,
    groups: &[&wgpu::BindGroup],
    target: &wgpu::TextureView,
    clear: wgpu::Color,
) {
    let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(clear),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    for (i, g) in groups.iter().enumerate() {
        pass.set_bind_group(i as u32, *g, &[]);
    }
    pass.draw(0..3, 0..1);
}

fn clear_only(enc: &mut wgpu::CommandEncoder, target: &wgpu::TextureView, c: wgpu::Color) {
    let _pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("clear"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(c),
                store: wgpu::StoreOp::Store,
            },
        })],
        ..Default::default()
    });
}

fn mip_levels(w: u32, h: u32) -> u32 {
    32 - w.max(h).max(1).leading_zeros()
}

/// One render's scratch state.
struct Run<'a> {
    enc: wgpu::CommandEncoder,
    media: &'a dyn Media,
    cancel: &'a CancelToken,
    /// Some footage could not be read. What is drawn from then on may lack it and is not
    /// kept: the plan's keys do not know, and the footage may be there next time.
    incomplete: bool,
    /// Times the layers of the composition rendered, but not those inside them.
    clock: Option<Clock>,
    /// Pictures of compositions that several layers show, until the render ends. The cache
    /// may have no room for them, and does not take incomplete ones; drawing them again for
    /// every layer would take for ever where they are nested.
    comps: HashMap<u64, wgpu::Texture>,
    /// Passes over the frame that are recorded but not handed over.
    waiting: u32,
    /// Portions that are handed over, the oldest first.
    portions: std::collections::VecDeque<wgpu::SubmissionIndex>,
}

impl Engine {
    /// A headless engine on a new device.
    pub fn new(
        choice: mish_gpu::AdapterChoice,
        color: Arc<dyn ColorEngine>,
    ) -> Result<Engine, RenderError> {
        let factory: GpuFactory = Box::new(move || Gpu::new_headless(choice));
        let gpu = factory()?;
        Ok(Engine::with_gpu(gpu, factory, color))
    }

    /// An engine on an existing device; `factory` makes a new one if it is lost.
    pub fn with_gpu(gpu: Gpu, factory: GpuFactory, color: Arc<dyn ColorEngine>) -> Engine {
        let layouts = layouts(&gpu.device);
        let dummy = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("dummy"),
            size: wgpu::Extent3d {
                width: 1,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        });
        let vector = drawing::VectorPipes::new(&gpu.device);
        let effects = effects::EffectPipes::new(&gpu.device);
        Engine {
            largest: crate::window::LARGEST,
            gpu,
            factory,
            color,
            layouts,
            vector,
            effects,
            pipes: HashMap::new(),
            converts: HashMap::new(),
            pool: Pool::default(),
            cache: Cache::new(DEFAULT_CACHE_BYTES),
            dummy,
            texts: Vec::new(),
            cache_prefixes: true,
            stats: Stats::default(),
        }
    }

    pub fn gpu(&self) -> &Gpu {
        &self.gpu
    }

    pub fn color(&self) -> &dyn ColorEngine {
        &*self.color
    }

    pub fn set_cache_budget(&mut self, bytes: u64) {
        self.cache.set_budget(bytes);
    }

    /// Bytes of memory that drawn text takes.
    pub fn text_bytes(&self) -> usize {
        self.texts.iter().map(|(_, r)| r.alpha.len()).sum()
    }

    /// Bytes of GPU memory the cache takes.
    pub fn cache_bytes(&self) -> u64 {
        self.cache.bytes()
    }

    /// Take pictures in parts from this side on instead of [`crate::LARGEST`]: tests compare
    /// small pictures drawn both ways.
    pub fn set_largest(&mut self, side: u32) {
        self.largest = side.max(1);
        self.cache.clear();
    }

    pub fn clear_cache(&mut self) {
        self.cache.clear();
    }

    /// Rebuild everything on a new device if the current one was lost.
    fn ensure_device(&mut self) -> Result<(), RenderError> {
        // Callbacks, the device-lost one included, run when the device is polled.
        let _ = self.gpu.device.poll(wgpu::PollType::Poll);
        if !self.gpu.is_lost() {
            return Ok(());
        }
        let gpu = (self.factory)()?;
        let stats = self.stats;
        let factory = std::mem::replace(&mut self.factory, Box::new(|| Err(GpuError::Lost)));
        let cache_prefixes = self.cache_prefixes;
        let budget = self.cache.budget();
        let largest = self.largest;
        *self = Engine::with_gpu(gpu, factory, self.color.clone());
        self.cache_prefixes = cache_prefixes;
        self.cache.set_budget(budget);
        self.largest = largest;
        self.stats = stats;
        self.stats.device_recoveries += 1;
        Ok(())
    }

    fn pipes(&mut self, format: wgpu::TextureFormat) -> &FormatPipes {
        let d = &self.gpu.device;
        let l = &self.layouts;
        self.pipes.entry(format).or_insert_with(|| FormatPipes {
            layer: pipeline(d, LAYER, "fs_layer", &[&l.layer], format),
            blend: pipeline(d, BLEND, "fs_blend", &[&l.blend], format),
            mip: pipeline(d, MIP, "fs_mip", &[&l.mip], format),
            reduce: large::pipeline(d, &l.reduce, format),
        })
    }

    fn convert_pipe(
        &mut self,
        conv: &Option<Conversion>,
        format: wgpu::TextureFormat,
        planes: bool,
    ) -> Result<Arc<ConvertPipe>, RenderError> {
        if let Some(p) = self.converts.get(&(conv.clone(), format, planes)) {
            return Ok(p.clone());
        }
        let input = if planes { PLANES } else { PICTURE };
        let d = &self.gpu.device;
        let (source, resources_layout, resources) = match conv {
            None => (
                format!(
                    "{input}\n{CONVERT}\nfn mish_convert(px: vec4<f32>) -> vec4<f32> {{ return px; }}\n"
                ),
                None,
                None,
            ),
            Some(c) => {
                let sh = self.color.shader(c, "mish_ocio", 1, 1)?;
                let mut entries = Vec::new();
                let mut views = Vec::new();
                for t in &sh.textures {
                    let dim = match t.dimensions {
                        1 => wgpu::TextureDimension::D1,
                        2 => wgpu::TextureDimension::D2,
                        _ => wgpu::TextureDimension::D3,
                    };
                    let format = match t.format {
                        LutFormat::R32Float => wgpu::TextureFormat::R32Float,
                        LutFormat::Rgba32Float => wgpu::TextureFormat::Rgba32Float,
                    };
                    let tex = d.create_texture_with_data(
                        &self.gpu.queue,
                        &wgpu::TextureDescriptor {
                            label: Some("ocio-lut"),
                            size: wgpu::Extent3d {
                                width: t.width,
                                height: t.height,
                                depth_or_array_layers: t.depth,
                            },
                            mip_level_count: 1,
                            sample_count: 1,
                            dimension: dim,
                            format,
                            usage: wgpu::TextureUsages::TEXTURE_BINDING,
                            view_formats: &[],
                        },
                        wgpu::util::TextureDataOrder::LayerMajor,
                        &t.data,
                    );
                    entries.push(wgpu::BindGroupLayoutEntry {
                        binding: t.binding,
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Texture {
                            sample_type: wgpu::TextureSampleType::Float { filterable: false },
                            view_dimension: match t.dimensions {
                                1 => wgpu::TextureViewDimension::D1,
                                2 => wgpu::TextureViewDimension::D2,
                                _ => wgpu::TextureViewDimension::D3,
                            },
                            multisampled: false,
                        },
                        count: None,
                    });
                    views.push((t.binding, tex.create_view(&Default::default())));
                }
                let uniform = sh.uniform_binding.map(|b| {
                    entries.push(uniform_entry(b));
                    let mut data = sh.uniforms.clone();
                    data.resize(data.len().max(16).next_multiple_of(16), 0);
                    (
                        b,
                        d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                            label: Some("ocio-uniforms"),
                            contents: &data,
                            usage: wgpu::BufferUsages::UNIFORM,
                        }),
                    )
                });
                let layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                    label: Some("ocio"),
                    entries: &entries,
                });
                let mut bind = Vec::new();
                for (b, v) in &views {
                    bind.push(wgpu::BindGroupEntry {
                        binding: *b,
                        resource: wgpu::BindingResource::TextureView(v),
                    });
                }
                if let Some((b, buf)) = &uniform {
                    bind.push(wgpu::BindGroupEntry {
                        binding: *b,
                        resource: buf.as_entire_binding(),
                    });
                }
                let group = (!entries.is_empty()).then(|| {
                    d.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("ocio"),
                        layout: &layout,
                        entries: &bind,
                    })
                });
                let src = format!(
                    "{}\n{input}\n{CONVERT}\nfn mish_convert(px: vec4<f32>) -> vec4<f32> {{ return mish_ocio(px); }}\n",
                    sh.wgsl
                );
                (src, group.as_ref().map(|_| layout), group)
            }
        };
        let mut groups = vec![if planes {
            &self.layouts.planes
        } else {
            &self.layouts.convert
        }];
        if let Some(l) = &resources_layout {
            groups.push(l);
        }
        let p = Arc::new(ConvertPipe {
            pipeline: pipeline(d, &source, "fs_convert", &groups, format),
            resources,
        });
        self.converts
            .insert((conv.clone(), format, planes), p.clone());
        Ok(p)
    }

    fn acquire(
        &mut self,
        width: u32,
        height: u32,
        format: wgpu::TextureFormat,
        levels: u32,
    ) -> wgpu::Texture {
        let key = TexKey {
            width,
            height,
            format,
            levels,
        };
        if let Some(t) = self.pool.free.get_mut(&key).and_then(Vec::pop) {
            return t;
        }
        self.stats.textures_created += 1;
        self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("pool"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        })
    }

    fn release(&mut self, h: Held) {
        if let Held::Pooled(t) = h {
            let key = TexKey {
                width: t.width(),
                height: t.height(),
                format: t.format(),
                levels: t.mip_level_count(),
            };
            if self.pool.free.len() >= POOL_KEYS && !self.pool.free.contains_key(&key) {
                self.pool.free.clear();
            }
            let v = self.pool.free.entry(key).or_default();
            if v.len() < POOL_PER_KEY {
                v.push(t);
            }
        }
    }

    /// Render a composition at a time. Cancelling the token stops it between layers.
    pub fn render(
        &mut self,
        project: &mish_core::Project,
        comp: Id,
        t: mish_core::Time,
        settings: &crate::plan::RenderSettings,
        media: &dyn Media,
        cancel: &CancelToken,
    ) -> Result<Frame, RenderError> {
        let plan = crate::plan::plan(project, comp, t, settings)?;
        self.render_plan(&plan, media, cancel)
    }

    /// Render a plan built by [`crate::plan::plan`].
    pub fn render_plan(
        &mut self,
        plan: &CompPlan,
        media: &dyn Media,
        cancel: &CancelToken,
    ) -> Result<Frame, RenderError> {
        self.render_timed(plan, media, cancel, None).map(|(f, _)| f)
    }

    /// Render a plan from nothing, layer by layer, and say how long each one took. Waits
    /// for the graphics card, so this engine must not draw for a window.
    pub fn profile(
        &mut self,
        plan: &CompPlan,
        media: &dyn Media,
        cancel: &CancelToken,
    ) -> Result<Profile, RenderError> {
        self.ensure_device()?;
        self.cache.clear();
        let idle = (0..3).map(|_| {
            let start = std::time::Instant::now();
            let enc = self.gpu.device.create_command_encoder(&Default::default());
            self.finish(enc);
            start.elapsed()
        });
        let clock = Clock::new(idle.min().unwrap_or_default());
        let (frame, clock) = self.render_timed(plan, media, cancel, Some(clock))?;
        let mut profile = clock.map(|c| c.profile).unwrap_or_default();
        profile.complete = frame.complete;
        Ok(profile)
    }

    /// Hand commands over and wait until they are done.
    fn finish(&self, enc: wgpu::CommandEncoder) {
        self.gpu.submit(enc.finish());
        // A lost device is noticed with the next frame.
        let _ = self.gpu.device.poll(wgpu::PollType::wait_indefinitely());
    }

    fn render_timed(
        &mut self,
        plan: &CompPlan,
        media: &dyn Media,
        cancel: &CancelToken,
        clock: Option<Clock>,
    ) -> Result<(Frame, Option<Clock>), RenderError> {
        self.ensure_device()?;
        let max = self.gpu.max_texture_side();
        if plan.width > max || plan.height > max {
            return Err(RenderError::TooLarge {
                width: plan.width,
                height: plan.height,
                max,
            });
        }
        if self.pool.frame != [plan.width, plan.height] {
            self.pool.frame = [plan.width, plan.height];
            self.pool.free.clear();
        }
        let mut run = Run {
            enc: self.gpu.device.create_command_encoder(&Default::default()),
            media,
            cancel,
            incomplete: false,
            clock,
            comps: HashMap::new(),
            waiting: 0,
            portions: Default::default(),
        };
        let held = self.render_comp(plan, &mut run);
        // Also after a cancellation or an error: the cache already has the composites
        // finished before it, and without these commands they would stay blank.
        self.gpu.submit(run.enc.finish());
        let held = held?;
        let complete = !run.incomplete;
        let texture = held.tex().clone();
        let frame = Frame {
            texture,
            width: plan.width,
            height: plan.height,
            depth: plan.depth,
            key: plan.picture_key(),
            complete,
        };
        Ok((frame, run.clock))
    }

    /// The finished picture of a plan is in GPU memory: rendering it draws nothing.
    pub fn holds(&self, plan: &CompPlan) -> bool {
        self.cache.contains(plan.picture_key())
    }

    fn render_comp(&mut self, plan: &CompPlan, run: &mut Run<'_>) -> Result<Held, RenderError> {
        let format = working_format(plan.depth);
        let keys = plan.prefix_keys();
        let work = plan.prefix_work();
        let (w, h) = (plan.width, plan.height);
        // Start from the longest prefix already rendered.
        let mut start = 0;
        let mut acc: Option<Held> = None;
        for i in (0..keys.len()).rev() {
            if let Some(t) = self.cache.get(keys[i]) {
                self.stats.cache_hits += 1;
                acc = Some(Held::Shared(t));
                start = i;
                break;
            }
        }
        let mut acc = match acc {
            Some(a) => a,
            None => {
                let t = self.acquire(w, h, format, 1);
                let mut bg = plan.background;
                if plan.depth == Depth::Eight {
                    bg = bg.map(|v| (v * 255.0 + 0.5).floor() / 255.0);
                }
                if format == wgpu::TextureFormat::Rgba16Float {
                    // As `stored` of the shaders does it.
                    bg = bg.map(|v| f64::from(mish_gpu::round_to_f16(v as f32)));
                }
                clear_only(
                    &mut run.enc,
                    &full_view(&t),
                    wgpu::Color {
                        r: bg[0],
                        g: bg[1],
                        b: bg[2],
                        a: bg[3],
                    },
                );
                if self.cache_prefixes {
                    self.cache.insert(keys[0], t.clone(), work[0]);
                    Held::Shared(t)
                } else {
                    Held::Pooled(t)
                }
            }
        };
        if start < plan.ops.len() {
            self.stats.comps_rendered += 1;
        }
        // Compositions in the layers do not see it.
        let mut clock = run.clock.take();
        if let Some(c) = &mut clock {
            self.flush(run);
            c.restart();
        }
        for (i, op) in plan.ops.iter().enumerate().skip(start) {
            if run.cancel.is_cancelled() {
                self.release(acc);
                return Err(RenderError::Cancelled);
            }
            let next = match self.apply_op(op, acc.tex(), w, h, format, run) {
                Ok(n) => n,
                Err(e) => {
                    self.release(acc);
                    return Err(e);
                }
            };
            let old = std::mem::replace(&mut acc, next);
            self.release(old);
            if run.waiting >= PASSES_AT_ONCE {
                self.hand_over(run);
                // Lists that are done can be used again.
                let _ = self.gpu.device.poll(wgpu::PollType::Poll);
            }
            if (self.cache_prefixes || i + 1 == plan.ops.len())
                && !run.incomplete
                && let Held::Pooled(t) = &acc
            {
                let t = t.clone();
                self.cache.insert(keys[i + 1], t.clone(), work[i + 1]);
                acc = Held::Shared(t);
            }
            if let Some(c) = &mut clock {
                c.lap(op.row, || self.flush(run));
            }
        }
        run.clock = clock;
        Ok(acc)
    }

    /// Have what is recorded so far done.
    fn flush(&self, run: &mut Run<'_>) {
        let next = self.gpu.device.create_command_encoder(&Default::default());
        self.finish(std::mem::replace(&mut run.enc, next));
    }

    /// The layer drawn and matted on its own, in composition space.
    fn layer_alone(
        &mut self,
        op: &LayerPlan,
        below: &wgpu::Texture,
        w: u32,
        h: u32,
        format: wgpu::TextureFormat,
        run: &mut Run<'_>,
    ) -> Result<Held, RenderError> {
        let adjusted = match &op.effects {
            Some(e) => Some(self.adjusted(e, below, format, run)?),
            None => None,
        };
        let under = adjusted.as_ref().map_or(below, Held::tex);
        let l = self.layer_pass(op, under, false, [w, h], format, run)?;
        if let Some(a) = adjusted {
            self.release(a);
        }
        let Some(m) = &op.matte else {
            return Ok(l);
        };
        let mt = self.layer_alone(m, below, w, h, format, run)?;
        let empty = self.acquire(w, h, format, 1);
        clear_only(&mut run.enc, &full_view(&empty), wgpu::Color::TRANSPARENT);
        let params = BlendParams {
            mode: crate::blend::BlendMode::Normal,
            ..op.blend
        };
        let out = self.blend_pass(&params, &empty, l.tex(), Some(mt.tex()), None, format, run);
        self.release(Held::Pooled(empty));
        self.release(l);
        self.release(mt);
        Ok(out)
    }

    fn apply_op(
        &mut self,
        op: &LayerPlan,
        below: &wgpu::Texture,
        w: u32,
        h: u32,
        format: wgpu::TextureFormat,
        run: &mut Run<'_>,
    ) -> Result<Held, RenderError> {
        let adjusted = match &op.effects {
            Some(e) => Some(self.adjusted(e, below, format, run)?),
            None => None,
        };
        let under = adjusted.as_ref().map_or(below, Held::tex);
        // Laid over what is below, half of it would add to it: it takes its place instead.
        let replaces = op.adjustment && op.blend.mode == crate::blend::BlendMode::Normal;
        let l = self.layer_pass(op, under, replaces, [w, h], format, run)?;
        let matte = match &op.matte {
            Some(m) => Some(self.layer_alone(m, below, w, h, format, run)?),
            None => None,
        };
        let out = self.blend_pass(
            &op.blend,
            below,
            l.tex(),
            matte.as_ref().map(Held::tex),
            replaces.then_some(under),
            format,
            run,
        );
        self.release(l);
        for t in matte.into_iter().chain(adjusted) {
            self.release(t);
        }
        Ok(out)
    }

    /// `instead`: what comes in place of `below` as far as `layer` covers it.
    #[allow(clippy::too_many_arguments)]
    fn blend_pass(
        &mut self,
        p: &BlendParams,
        below: &wgpu::Texture,
        layer: &wgpu::Texture,
        matte: Option<&wgpu::Texture>,
        instead: Option<&wgpu::Texture>,
        format: wgpu::TextureFormat,
        run: &mut Run<'_>,
    ) -> Held {
        self.stats.blend_passes += 1;
        run.waiting += 1;
        let out = self.acquire(below.width(), below.height(), format, 1);
        let u = BlendU {
            mode: p.mode.index(),
            seed: p.seed,
            flags: u32::from(p.preserve_transparency)
                | u32::from(p.clamp) << 1
                | u32::from(p.quantize8) << 2
                | u32::from(p.matte.is_some() && matte.is_some()) << 3
                | u32::from(instead.is_some()) << 4,
            matte_mode: p.matte.map_or(0, |m| m as u32),
            origin: p.origin,
            pad: [0; 2],
        };
        let d = &self.gpu.device;
        let buf = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("blend"),
            contents: bytemuck::bytes_of(&u),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let views = [
            full_view(below),
            full_view(layer),
            full_view(matte.unwrap_or(&self.dummy)),
            full_view(instead.unwrap_or(&self.dummy)),
        ];
        let group = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("blend"),
            layout: &self.layouts.blend,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: buf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&views[0]),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&views[1]),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&views[2]),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&views[3]),
                },
            ],
        });
        let target = full_view(&out);
        let pipe = &self.pipes(format).blend;
        draw(
            &mut run.enc,
            pipe,
            &[&group],
            &target,
            wgpu::Color::TRANSPARENT,
        );
        Held::Pooled(out)
    }

    /// Draw a layer's source into composition space, or only how much of each pixel it covers.
    fn layer_pass(
        &mut self,
        op: &LayerPlan,
        below: &wgpu::Texture,
        coverage: bool,
        [w, h]: [u32; 2],
        format: wgpu::TextureFormat,
        run: &mut Run<'_>,
    ) -> Result<Held, RenderError> {
        // From the pixels the source was planned in to those of the picture there is of it:
        // a scale each way, and what is taken away then. Text may be drawn smaller than
        // planned, and of a large picture there is a part.
        let mut fix: Option<([f64; 2], [f64; 2])> = None;
        let (kind, src, solid, size) = match &op.source {
            SourcePlan::Solid {
                color,
                width,
                height,
            } => (
                0u32,
                None,
                color.map(|v| v as f32),
                [*width as f32, *height as f32, 0.0, 0.0],
            ),
            SourcePlan::Comp(c) => (1, Some(self.comp_source(c, run)?), [0.0; 4], [0.0; 4]),
            SourcePlan::Tiled(t) => {
                fix = Some(t.window.map());
                (
                    1,
                    Some(self.large_comp(t, format, run)?),
                    [0.0; 4],
                    [0.0; 4],
                )
            }
            SourcePlan::Footage(f) => match self.footage_source(f, op, [w, h], format, run)? {
                Some(picture::Shown::Nothing) => (0, None, [0.0; 4], [0.0; 4]),
                Some(picture::Shown::Whole(t)) => (1, Some(t), [0.0; 4], [0.0; 4]),
                Some(picture::Shown::Part(t, window)) => {
                    fix = Some(window.map());
                    (1, Some(t), [0.0; 4], [0.0; 4])
                }
                None => {
                    self.stats.missing_media += 1;
                    run.incomplete = true;
                    (0, None, [0.0; 4], [0.0; 4])
                }
            },
            SourcePlan::Text(t) => match self.text_source(t, format, run)? {
                Some((tex, raster)) => {
                    let k = raster.scale / t.scale;
                    fix = Some(([k; 2], raster.origin.map(|o| o * raster.scale)));
                    (1, Some(tex), [0.0; 4], [0.0; 4])
                }
                None => (0, None, [0.0; 4], [0.0; 4]),
            },
            SourcePlan::Shapes(s) => {
                let t = self.shape_source(s, format, run);
                (1, Some(t), [0.0; 4], [0.0; 4])
            }
            SourcePlan::Effects(e) => {
                let mips = op.samples.iter().any(|s| s.lod > 0.0);
                let t = self.effects_source(e, None, mips, format, run)?;
                (1, Some(t), [0.0; 4], [0.0; 4])
            }
            SourcePlan::Group(ops) => {
                let depth = depth_of(format, op.blend);
                let ops = ops.clone();
                let group = CompPlan::new(op.key, op.layer, [w, h], [0.0; 4], ops, depth);
                (2, Some(self.render_comp(&group, run)?), [0.0; 4], [0.0; 4])
            }
        };
        let masks = op.masks.as_ref().map(|m| self.mask_picture(m, run));
        self.stats.layer_passes += 1;
        run.waiting += 1;
        let n = op.samples.len().min(MAX_SAMPLES);
        let levels = src.as_ref().map_or(1, |s| s.tex().mip_level_count());
        let u = LayerU {
            kind,
            n: n as u32,
            flags: u32::from(op.adjustment) | u32::from(coverage) << 1,
            levels,
            solid,
            size,
            mask: [0; 4],
            m0: [0.0; 4],
            m1: [0.0; 4],
        };
        let mut u = u;
        if let Some(m) = &op.masks {
            let map = match m.lookup {
                crate::vector::Lookup::Pixel([x, y]) => {
                    u.mask[0] = 1;
                    Affine::translate((-x, -y))
                }
                crate::vector::Lookup::Source(map) => {
                    u.mask[0] = 2;
                    // From the pixels of the picture back to those it was planned in.
                    match fix {
                        Some((k, corner)) => {
                            map * Affine::scale_non_uniform(1.0 / k[0], 1.0 / k[1])
                                * Affine::translate((corner[0], corner[1]))
                        }
                        None => map,
                    }
                }
            };
            (u.m0, u.m1) = drawing::rows(map);
        }
        let mut samples = [SampleU {
            r0: [0.0; 4],
            r1: [0.0; 4],
        }; MAX_SAMPLES];
        for (dst, s) in samples.iter_mut().zip(&op.samples) {
            let mut inv = s.inv;
            let mut lod = s.lod;
            if let Some((k, corner)) = fix {
                for (i, v) in inv.iter_mut().enumerate() {
                    *v *= k[i / 3];
                }
                inv[2] -= corner[0];
                inv[5] -= corner[1];
                // A smaller picture has fewer texels.
                lod = (lod + k[0].max(k[1]).log2()).max(0.0);
            }
            let m = inv.map(|v| v as f32);
            dst.r0 = [m[0], m[1], m[2], s.opacity as f32];
            dst.r1 = [m[3], m[4], m[5], lod as f32];
        }
        let d = &self.gpu.device;
        let ubuf = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("layer"),
            contents: bytemuck::bytes_of(&u),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let sbuf = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("samples"),
            contents: bytemuck::cast_slice(&samples),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let src_view = full_view(src.as_ref().map_or(&self.dummy, Held::tex));
        let below_view = full_view(below);
        let mask_view = full_view(masks.as_ref().map_or(&self.dummy, Held::tex));
        let group = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("layer"),
            layout: &self.layouts.layer,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: ubuf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: sbuf.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&src_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&below_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&mask_view),
                },
            ],
        });
        let out = self.acquire(w, h, format, 1);
        let target = full_view(&out);
        let pipe = &self.pipes(format).layer;
        draw(
            &mut run.enc,
            pipe,
            &[&group],
            &target,
            wgpu::Color::TRANSPARENT,
        );
        for h in src.into_iter().chain(masks) {
            self.release(h);
        }
        Ok(Held::Pooled(out))
    }

    /// A nested composition with mip levels, from the cache if it is there.
    fn comp_source(&mut self, c: &Arc<CompPlan>, run: &mut Run<'_>) -> Result<Held, RenderError> {
        let key = c.key ^ 0x4d49_5053;
        if let Some(t) = run.comps.get(&key) {
            return Ok(Held::Shared(t.clone()));
        }
        if let Some(t) = self.cache.get(key) {
            self.stats.cache_hits += 1;
            return Ok(Held::Shared(t));
        }
        let flat = self.render_comp(c, run)?;
        let format = working_format(c.depth);
        let mipped = self.with_mips(flat.tex(), format, run);
        self.release(flat);
        let shared = Arc::strong_count(c) > 1;
        if shared {
            run.comps.insert(key, mipped.clone());
        }
        if run.incomplete {
            return Ok(if shared {
                Held::Shared(mipped)
            } else {
                Held::Pooled(mipped)
            });
        }
        self.cache.insert(key, mipped.clone(), c.work());
        Ok(Held::Shared(mipped))
    }

    fn with_mips(
        &mut self,
        src: &wgpu::Texture,
        format: wgpu::TextureFormat,
        run: &mut Run<'_>,
    ) -> wgpu::Texture {
        let (w, h) = (src.width(), src.height());
        let levels = mip_levels(w, h);
        let t = self.acquire(w, h, format, levels);
        run.enc.copy_texture_to_texture(
            src.as_image_copy(),
            t.as_image_copy(),
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.gen_mips(&t, format, run);
        t
    }

    fn gen_mips(&mut self, t: &wgpu::Texture, format: wgpu::TextureFormat, run: &mut Run<'_>) {
        for level in 1..t.mip_level_count() {
            let prev = level_view(t, level - 1);
            let group = self
                .gpu
                .device
                .create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("mip"),
                    layout: &self.layouts.mip,
                    entries: &[wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&prev),
                    }],
                });
            let target = level_view(t, level);
            let pipe = &self.pipes(format).mip;
            draw(
                &mut run.enc,
                pipe,
                &[&group],
                &target,
                wgpu::Color::TRANSPARENT,
            );
        }
    }

    /// A text layer's mask, coloured, in the working format with mip levels. `None` for
    /// text without visible glyphs.
    fn text_source(
        &mut self,
        t: &TextPlan,
        format: wgpu::TextureFormat,
        run: &mut Run<'_>,
    ) -> Result<Option<(Held, Arc<mish_text::Raster>)>, RenderError> {
        const KEEP: usize = 64;
        /// Of all of them together: a title over a whole wall is as much alone.
        const KEEP_BYTES: usize = 64 << 20;
        let key = {
            let mut k = crate::plan::Key::new();
            k.str(&t.text);
            let (font, numbers) = t.style.key();
            k.str(font);
            k.f64s(&numbers);
            k.f64s(&[t.scale]);
            k.finish()
        };
        let raster = match self.texts.iter().position(|(k, _)| *k == key) {
            Some(i) => {
                let hit = self.texts.remove(i);
                let r = hit.1.clone();
                self.texts.push(hit);
                r
            }
            None => {
                let r = Arc::new(mish_text::rasterize(&t.text, &t.style, t.scale));
                self.texts.push((key, r.clone()));
                while self.texts.len() > 1
                    && (self.texts.len() > KEEP || self.text_bytes() > KEEP_BYTES)
                {
                    self.texts.remove(0);
                }
                r
            }
        };
        if raster.width == 0 || raster.height == 0 {
            return Ok(None);
        }
        let c = t.color.map(|v| v as f32);
        let pixels: Vec<f32> = raster
            .alpha
            .iter()
            .flat_map(|a| {
                let k = f32::from(*a) / 255.0;
                [c[0] * k, c[1] * k, c[2] * k, c[3] * k]
            })
            .collect();
        let d = &self.gpu.device;
        let raw = d.create_texture_with_data(
            &self.gpu.queue,
            &wgpu::TextureDescriptor {
                label: Some("text"),
                size: wgpu::Extent3d {
                    width: raster.width,
                    height: raster.height,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba32Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            bytemuck::cast_slice(&pixels),
        );
        let levels = mip_levels(raster.width, raster.height);
        let tex = self.acquire(raster.width, raster.height, format, levels);
        // Already premultiplied and in working space.
        let look = Look::default();
        let raw = picture::Source::Picture(raw);
        self.convert_into(&raw, &level_view(&tex, 0), &None, (0, look), format, run)?;
        self.gen_mips(&tex, format, run);
        Ok(Some((Held::Pooled(tex), raster)))
    }

    fn convert_into(
        &mut self,
        src: &picture::Source,
        target: &wgpu::TextureView,
        conv: &Option<Conversion>,
        (flags, look): (u32, Look),
        format: wgpu::TextureFormat,
        run: &mut Run<'_>,
    ) -> Result<(), RenderError> {
        let pipe = self.convert_pipe(conv, format, matches!(src, picture::Source::Planes(..)))?;
        let channel = match look.channel {
            Channel::Rgb => 0,
            Channel::Red => 1,
            Channel::Green => 2,
            Channel::Blue => 3,
            Channel::Alpha => 4,
        };
        let d = &self.gpu.device;
        let buf = d.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("convert"),
            contents: bytemuck::bytes_of(&ConvU {
                flags,
                channel,
                exposure: look.exposure,
                pad: 0,
            }),
            usage: wgpu::BufferUsages::UNIFORM,
        });
        let group = src.bind(d, &self.layouts, &buf);
        let mut groups = vec![&group];
        if let Some(r) = &pipe.resources {
            groups.push(r);
        }
        draw(
            &mut run.enc,
            &pipe.pipeline,
            &groups,
            target,
            wgpu::Color::TRANSPARENT,
        );
        Ok(())
    }

    /// Convert a frame for output (file or screen).
    pub fn output(&mut self, frame: &Frame, out: &Output) -> Result<wgpu::Texture, RenderError> {
        self.ensure_device()?;
        let t = self.gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("output"),
            size: wgpu::Extent3d {
                width: frame.width,
                height: frame.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: out.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let clamp = matches!(out.format, wgpu::TextureFormat::Rgba8Unorm);
        // Unmanaged and not linear: the working values are sRGB-encoded, so exposure
        // decodes them first to act on light.
        let encoded = out.conversion.is_none() && !out.encode_srgb;
        let flags = u32::from(out.encode_srgb) << 3
            | u32::from(out.straight_alpha) << 4
            | u32::from(clamp) << 5
            | u32::from(encoded) << 6;
        let media = NoMedia;
        let cancel = CancelToken::new();
        let mut run = Run {
            enc: self.gpu.device.create_command_encoder(&Default::default()),
            media: &media,
            cancel: &cancel,
            incomplete: false,
            clock: None,
            comps: HashMap::new(),
            waiting: 0,
            portions: Default::default(),
        };
        self.convert_into(
            &picture::Source::Picture(frame.texture.clone()),
            &full_view(&t),
            &out.conversion,
            (flags, out.look),
            out.format,
            &mut run,
        )?;
        self.gpu.submit(run.enc.finish());
        Ok(t)
    }

    /// Render one frame and return 8-bit straight RGBA for a PNG.
    pub fn render_rgba8(
        &mut self,
        project: &mish_core::Project,
        comp: Id,
        frame: i64,
        settings: &crate::plan::RenderSettings,
        media: &dyn Media,
    ) -> Result<(u32, u32, Vec<u8>), RenderError> {
        let c = project
            .comp(comp)
            .ok_or(crate::plan::PlanError::NoComp(comp))?;
        let t = c.settings.frame_rate.frame_to_time(frame);
        let out = Output::png(project, &*self.color)?;
        self.read_frame(project, comp, t, settings, media, &out, |gpu, tex| {
            gpu.read_texture_rgba8(tex)
        })
    }

    /// Render one frame for a file: straight RGBA as `f32` in the output encoding (the
    /// project's display transform or sRGB), unclamped. Movies, 16-bit PNG and EXR take it.
    pub fn render_output_f32(
        &mut self,
        project: &mish_core::Project,
        comp: Id,
        frame: i64,
        settings: &crate::plan::RenderSettings,
        media: &dyn Media,
    ) -> Result<(u32, u32, Vec<f32>), RenderError> {
        let c = project
            .comp(comp)
            .ok_or(crate::plan::PlanError::NoComp(comp))?;
        let t = c.settings.frame_rate.frame_to_time(frame);
        let out = Output::for_project(project, &*self.color, wgpu::TextureFormat::Rgba32Float)?;
        self.read_frame(project, comp, t, settings, media, &out, |gpu, tex| {
            gpu.read_texture_rgba_f32(tex)
        })
    }

    /// Read a frame's working pixels as f32 RGBA (tests, EXR export).
    pub fn read_f32(&self, frame: &Frame) -> Result<Vec<f32>, RenderError> {
        Ok(self.gpu.read_texture_rgba_f32(&frame.texture)?)
    }

    /// Blend two images with one set of parameters: the blend pass alone, for the tests
    /// against the CPU reference and for the fidelity report. Inputs are premultiplied RGBA
    /// f32, `width × height × 4` values each.
    #[allow(clippy::too_many_arguments)]
    pub fn blend_images(
        &mut self,
        p: &BlendParams,
        width: u32,
        height: u32,
        below: &[f32],
        layer: &[f32],
        matte: Option<&[f32]>,
        depth: Depth,
    ) -> Result<Vec<f32>, RenderError> {
        self.ensure_device()?;
        let upload = |data: &[f32]| {
            self.gpu.device.create_texture_with_data(
                &self.gpu.queue,
                &wgpu::TextureDescriptor {
                    label: Some("blend-input"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba32Float,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                bytemuck::cast_slice(data),
            )
        };
        let b = upload(below);
        let l = upload(layer);
        let m = matte.map(upload);
        let media = NoMedia;
        let cancel = CancelToken::new();
        let mut run = Run {
            enc: self.gpu.device.create_command_encoder(&Default::default()),
            media: &media,
            cancel: &cancel,
            incomplete: false,
            clock: None,
            comps: HashMap::new(),
            waiting: 0,
            portions: Default::default(),
        };
        let out = self.blend_pass(p, &b, &l, m.as_ref(), None, working_format(depth), &mut run);
        self.gpu.submit(run.enc.finish());
        let px = self.gpu.read_texture_rgba_f32(out.tex())?;
        self.release(out);
        Ok(px)
    }

    /// Give back the memory of textures that wait to be used again.
    pub fn drop_spares(&mut self) {
        self.pool.free.clear();
    }

    /// How many textures wait in the pool to be used again.
    pub fn spare_textures(&self) -> usize {
        self.pool.free.values().map(Vec::len).sum()
    }

    /// Destroy the device, as a driver reset would. For tests of the recovery path.
    pub fn simulate_device_loss(&self) {
        self.gpu.device.destroy();
    }
}

fn depth_of(format: wgpu::TextureFormat, b: BlendParams) -> Depth {
    match format {
        wgpu::TextureFormat::Rgba32Float => Depth::ThirtyTwo,
        _ if b.quantize8 => Depth::Eight,
        _ => Depth::Sixteen,
    }
}
