// SPDX-License-Identifier: GPL-3.0-only
//! Frame from snapshot: render graph, blending, masks, cache.
//!
//! `render(snapshot, comp, time, quality) -> texture` is a pure function (docs/ARCHITECTURE.md).
//! Phase 0 renders only the composition background, through the same two stages the
//! real renderer will use: a working texture in `rgba16float` with premultiplied alpha,
//! then an output pass that quantizes to 8 bits.
#![forbid(unsafe_code)]

use mish_core::Comp;
use mish_core::Time;
use mish_gpu::Gpu;

/// Internal working format (docs/ARCHITECTURE.md: 16 or 32 bit float, premultiplied alpha).
pub const WORKING_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// Output format for PNG export.
pub const OUTPUT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

const SHADER: &str = include_str!("shaders/phase0.wgsl");

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FillParams {
    color: [f32; 4],
}

/// Pipelines that live as long as the device.
#[derive(Debug)]
pub struct Renderer {
    fill: wgpu::RenderPipeline,
    fill_layout: wgpu::BindGroupLayout,
    output: wgpu::RenderPipeline,
    output_layout: wgpu::BindGroupLayout,
}

impl Renderer {
    pub fn new(gpu: &Gpu) -> Renderer {
        let d = &gpu.device;
        let module = d.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("phase0"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let fill_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("fill"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let output_layout = d.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("output"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: false },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            }],
        });
        let pipeline = |layout: &wgpu::BindGroupLayout, entry: &str, format| {
            let pl = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(entry),
                bind_group_layouts: &[Some(layout)],
                immediate_size: 0,
            });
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
                    compilation_options: Default::default(),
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
        };
        Renderer {
            fill: pipeline(&fill_layout, "fs_fill", WORKING_FORMAT),
            output: pipeline(&output_layout, "fs_output", OUTPUT_FORMAT),
            fill_layout,
            output_layout,
        }
    }

    /// Render `comp` at `time` into a new working texture.
    pub fn render(&self, gpu: &Gpu, comp: &Comp, _time: Time) -> wgpu::Texture {
        let d = &gpu.device;
        let target = texture(d, comp, WORKING_FORMAT, "working");
        let [r, g, b] = comp.settings.background.map(|v| v as f32);
        let params = FillParams {
            color: [r, g, b, 1.0],
        };
        let buf = d.create_buffer(&wgpu::BufferDescriptor {
            label: Some("fill-params"),
            size: std::mem::size_of::<FillParams>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        gpu.queue.write_buffer(&buf, 0, bytemuck::bytes_of(&params));
        let bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("fill"),
            layout: &self.fill_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buf.as_entire_binding(),
            }],
        });
        self.draw(gpu, &self.fill, &bind, &target);
        target
    }

    /// Quantize a working texture to 8 bits per channel for export.
    pub fn to_output(&self, gpu: &Gpu, working: &wgpu::Texture) -> wgpu::Texture {
        let d = &gpu.device;
        let size = working.size();
        let out = d.create_texture(&wgpu::TextureDescriptor {
            label: Some("output"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: OUTPUT_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = working.create_view(&Default::default());
        let bind = d.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("output"),
            layout: &self.output_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(&view),
            }],
        });
        self.draw(gpu, &self.output, &bind, &out);
        out
    }

    fn draw(
        &self,
        gpu: &Gpu,
        pipeline: &wgpu::RenderPipeline,
        bind: &wgpu::BindGroup,
        target: &wgpu::Texture,
    ) {
        let view = target.create_view(&Default::default());
        let mut enc = gpu.device.create_command_encoder(&Default::default());
        {
            let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, bind, &[]);
            pass.draw(0..3, 0..1);
        }
        gpu.queue.submit([enc.finish()]);
    }
}

fn texture(
    d: &wgpu::Device,
    comp: &Comp,
    format: wgpu::TextureFormat,
    label: &str,
) -> wgpu::Texture {
    d.create_texture(&wgpu::TextureDescriptor {
        label: Some(label),
        size: wgpu::Extent3d {
            width: comp.settings.width,
            height: comp.settings.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

/// Render one frame of `comp` and return tightly packed RGBA8 pixels.
pub fn render_frame_rgba8(
    gpu: &Gpu,
    renderer: &Renderer,
    comp: &Comp,
    frame: i64,
) -> Result<Vec<u8>, mish_gpu::GpuError> {
    let time = comp.settings.frame_rate.frame_to_time(frame);
    let working = renderer.render(gpu, comp, time);
    let out = renderer.to_output(gpu, &working);
    gpu.read_texture_rgba8(&out)
}
