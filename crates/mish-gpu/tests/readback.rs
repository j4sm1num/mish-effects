// SPDX-License-Identifier: GPL-3.0-only
//! Textures that do not fit into one buffer are read in parts.

use mish_gpu::{AdapterChoice, Gpu};

#[test]
fn a_texture_larger_than_a_buffer_is_read_whole() {
    let gpu = match Gpu::new_headless(AdapterChoice::Auto) {
        Ok(g) => g,
        Err(e) if std::env::var_os("MISH_REQUIRE_GPU").is_none() => {
            eprintln!("skipping: {e}");
            return;
        }
        Err(e) => panic!("{e}"),
    };
    // Just over the limit, and rows that need padding.
    let width = 8191u32;
    let row = width as usize * 16;
    let most = gpu.device.limits().max_buffer_size;
    let height = (most / row as u64 + 9) as u32;
    let size = wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let t = gpu.device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba32Float,
        usage: wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let mut data = vec![0u8; row * height as usize];
    for (y, r) in data.chunks_exact_mut(row).enumerate() {
        r[..4].copy_from_slice(&(y as f32).to_le_bytes());
        r[row - 4..].copy_from_slice(&(-(y as f32)).to_le_bytes());
    }
    gpu.queue.write_texture(
        t.as_image_copy(),
        &data,
        wgpu::TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(row as u32),
            rows_per_image: None,
        },
        size,
    );
    let got = gpu.read_texture_bytes(&t).expect("read");
    assert!(got == data, "the same bytes");
}
