// SPDX-License-Identifier: GPL-3.0-only
//! ADR 003 experiment: can wgpu 30 give us an HDR (extended range) window surface?
//!
//! Opens a window, prints the surface formats and color spaces the adapter offers and
//! what the display reports about HDR headroom, then configures an `Rgba16Float`
//! surface with an extended-range color space if one is offered and presents frames
//! with values above 1.0 (a ramp from 0 to 4). Exits after a few frames.
//!
//! Run: `cargo run -p exp-hdr --release` (needs a display; not run in CI).

use std::sync::Arc;
use winit::application::ApplicationHandler;
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::{Window, WindowId};

const SHADER: &str = r#"
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(uv * 2.0 - 1.0, 0.0, 1.0);
}
struct U { width: f32 };
@group(0) @binding(0) var<uniform> u: U;
@fragment fn fs(@builtin(position) p: vec4<f32>) -> @location(0) vec4<f32> {
    let v = 4.0 * p.x / u.width; // 0..4: everything right of the first quarter is above SDR white
    return vec4<f32>(v, v, v, 1.0);
}
"#;

#[derive(Default)]
struct App {
    window: Option<Arc<Window>>,
    frames: u32,
    failures: u32,
    config: Option<wgpu::SurfaceConfiguration>,
    state: Option<(
        wgpu::Surface<'static>,
        wgpu::Device,
        wgpu::Queue,
        wgpu::RenderPipeline,
        wgpu::BindGroup,
    )>,
}

impl ApplicationHandler for App {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.window.is_some() {
            return;
        }
        let window = Arc::new(
            el.create_window(Window::default_attributes().with_title("exp-hdr"))
                .expect("create window"),
        );
        let instance =
            wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle_from_env(
                Box::new(el.owned_display_handle()),
            ));
        let surface = instance.create_surface(window.clone()).expect("surface");
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            compatible_surface: Some(&surface),
            ..Default::default()
        }))
        .expect("adapter");
        let info = adapter.get_info();
        println!("adapter: {} ({:?})", info.name, info.backend);
        let caps = surface.get_capabilities(&adapter);
        println!("formats and color spaces:");
        for fc in &caps.format_capabilities {
            println!("  {:?}: {:?}", fc.format, fc.color_spaces);
        }
        println!(
            "display HDR info: {:#?}",
            surface.display_hdr_info(&adapter)
        );

        let pick = caps
            .format_capabilities
            .iter()
            .find(|fc| fc.format == wgpu::TextureFormat::Rgba16Float)
            .and_then(|fc| {
                [
                    wgpu::SurfaceColorSpace::ExtendedSrgbLinear,
                    wgpu::SurfaceColorSpace::ExtendedSrgb,
                ]
                .into_iter()
                .find(|cs| {
                    cs.to_color_spaces()
                        .is_some_and(|f| fc.color_spaces.contains(f))
                })
                .map(|cs| (fc.format, cs))
            });
        let Some((format, color_space)) = pick else {
            println!("RESULT: no Rgba16Float surface with an extended color space on this system");
            el.exit();
            return;
        };
        let (device, queue) =
            pollster::block_on(adapter.request_device(&Default::default())).expect("device");
        let size = window.inner_size();
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .expect("config");
        config.format = format;
        config.color_space = color_space;
        surface.configure(&device, &config);
        self.config = Some(config.clone());
        println!(
            "RESULT: configured {format:?} with {color_space:?} at {}x{}",
            config.width, config.height
        );

        let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: None,
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: wgpu::VertexState {
                module: &module,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &module,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(format.into())],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let ubuf = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        queue.write_buffer(
            &ubuf,
            0,
            &[(config.width as f32).to_le_bytes(), [0; 4], [0; 4], [0; 4]].concat(),
        );
        let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: ubuf.as_entire_binding(),
            }],
        });
        self.state = Some((surface, device, queue, pipeline, bind));
        window.request_redraw();
        self.window = Some(window);
    }

    fn window_event(&mut self, el: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        match event {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::RedrawRequested => {
                let Some((surface, device, queue, pipeline, bind)) = &self.state else {
                    return;
                };
                let frame = match surface.get_current_texture() {
                    wgpu::CurrentSurfaceTexture::Success(f)
                    | wgpu::CurrentSurfaceTexture::Suboptimal(f) => f,
                    other => {
                        self.failures += 1;
                        let kind = format!("{other:?}");
                        println!(
                            "acquire attempt {}: {}",
                            self.failures,
                            kind.split(['(', ' ']).next().unwrap_or("?")
                        );
                        if let Some(c) = &self.config {
                            surface.configure(device, c);
                        }
                        if self.failures >= 20 {
                            println!("RESULT: gave up acquiring a surface texture");
                            el.exit();
                        } else if let Some(w) = &self.window {
                            w.request_redraw();
                        }
                        return;
                    }
                };
                let view = frame.texture.create_view(&Default::default());
                let mut enc = device.create_command_encoder(&Default::default());
                {
                    let mut pass = enc.begin_render_pass(&wgpu::RenderPassDescriptor {
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &view,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations::default(),
                        })],
                        ..Default::default()
                    });
                    pass.set_pipeline(pipeline);
                    pass.set_bind_group(0, bind, &[]);
                    pass.draw(0..3, 0..1);
                }
                queue.submit([enc.finish()]);
                queue.present(frame);
                self.frames += 1;
                if self.frames >= 30 {
                    println!("presented {} HDR frames without error", self.frames);
                    el.exit();
                } else if let Some(w) = &self.window {
                    w.request_redraw();
                }
            }
            _ => {}
        }
    }
}

fn main() {
    let el = EventLoop::new().expect("event loop");
    let mut app = App::default();
    el.run_app(&mut app).expect("run");
}
