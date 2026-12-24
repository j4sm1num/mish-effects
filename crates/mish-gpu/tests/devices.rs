// SPDX-License-Identifier: GPL-3.0-only
//! Devices opened, used and closed by several threads of one program.

use mish_gpu::{AdapterChoice, Gpu};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::time::Duration;

/// The window, the viewer and the render queue each have a device in one process. A driver
/// that deadlocks there leaves the threads waiting for ever, so this waits with a limit.
// FIXME(TopNots): on a Windows runner (Direct3D 12 without a graphics card) the process ended
// here once with code 0x87D and without a panic, on 2026-12-23; it passed in the runs before and
// after. It looks like an exception from inside Direct3D, and the program opens devices like
// this too.
#[test]
fn threads_open_and_close_devices_side_by_side() {
    if let Err(e) = Gpu::new_headless(AdapterChoice::Auto) {
        let required = std::env::var("MISH_REQUIRE_GPU").as_deref() == Ok("1");
        assert!(!required, "no GPU adapter: {e}");
        eprintln!("skipping: {e} (set MISH_REQUIRE_GPU=1 to fail instead)");
        return;
    }
    let (tx, done) = mpsc::channel();
    let threads: Vec<_> = (0..16)
        .map(|_| {
            let tx = tx.clone();
            std::thread::spawn(move || {
                for _ in 0..2 {
                    let gpu = Gpu::new_headless(AdapterChoice::Auto).expect("opens");
                    let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
                        label: None,
                        size: wgpu::Extent3d {
                            width: 4,
                            height: 4,
                            depth_or_array_layers: 1,
                        },
                        mip_level_count: 1,
                        sample_count: 1,
                        dimension: wgpu::TextureDimension::D2,
                        format: wgpu::TextureFormat::Rgba8Unorm,
                        usage: wgpu::TextureUsages::COPY_SRC,
                        view_formats: &[],
                    });
                    let pixels = gpu.read_texture_rgba8(&texture).expect("reads");
                    drop((texture, gpu));
                    tx.send(pixels).expect("sent");
                }
            })
        })
        .collect();
    drop(tx);
    for n in 0..threads.len() * 2 {
        match done.recv_timeout(Duration::from_secs(120)) {
            Ok(pixels) => assert_eq!(pixels, [0; 4 * 4 * 4]),
            Err(RecvTimeoutError::Timeout) => panic!("stuck after {n} devices"),
            Err(RecvTimeoutError::Disconnected) => break,
        }
    }
    for t in threads {
        t.join().expect("thread");
    }
}
