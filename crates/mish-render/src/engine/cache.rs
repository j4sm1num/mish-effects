// SPDX-License-Identifier: GPL-3.0-only
//! Finished pictures in GPU memory, by the hash of what they show.

use std::collections::HashMap;

/// Default cache budget: 1 GiB of GPU memory.
pub const DEFAULT_CACHE_BYTES: u64 = 1 << 30;

/// Finished composites by key, least recently used dropped first.
#[derive(Debug)]
pub(super) struct Cache {
    map: HashMap<u64, (wgpu::Texture, u64)>,
    clock: u64,
    bytes: u64,
    budget: u64,
}

fn texture_bytes(t: &wgpu::Texture) -> u64 {
    let px = u64::from(t.width()) * u64::from(t.height());
    let bpp = u64::from(t.format().block_copy_size(None).unwrap_or(16));
    // A full mip chain adds a third.
    if t.mip_level_count() > 1 {
        px * bpp * 4 / 3
    } else {
        px * bpp
    }
}

impl Cache {
    pub(super) fn new(budget: u64) -> Cache {
        Cache {
            map: HashMap::new(),
            clock: 0,
            bytes: 0,
            budget,
        }
    }

    pub(super) fn budget(&self) -> u64 {
        self.budget
    }

    pub(super) fn set_budget(&mut self, bytes: u64) {
        self.budget = bytes;
        self.evict();
    }

    pub(super) fn get(&mut self, key: u64) -> Option<wgpu::Texture> {
        self.clock += 1;
        let clock = self.clock;
        self.map.get_mut(&key).map(|(t, used)| {
            *used = clock;
            t.clone()
        })
    }

    pub(super) fn insert(&mut self, key: u64, t: wgpu::Texture) {
        let size = texture_bytes(&t);
        if size > self.budget {
            return;
        }
        self.clock += 1;
        if let Some((old, _)) = self.map.insert(key, (t, self.clock)) {
            self.bytes -= texture_bytes(&old);
        }
        self.bytes += size;
        self.evict();
    }

    fn evict(&mut self) {
        while self.bytes > self.budget {
            let Some((&k, _)) = self.map.iter().min_by_key(|(_, (_, used))| *used) else {
                break;
            };
            if let Some((old, _)) = self.map.remove(&k) {
                self.bytes -= texture_bytes(&old);
            }
        }
    }

    pub(super) fn clear(&mut self) {
        self.map.clear();
        self.bytes = 0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_gpu::{AdapterChoice, Gpu};

    /// A side of 8 pixels of 8 bytes each: 512 bytes a picture.
    const SIZE: u64 = 512;

    fn picture(gpu: &Gpu, side: u32) -> wgpu::Texture {
        gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba16Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        })
    }

    #[test]
    fn the_cache_stays_in_its_budget_and_drops_what_was_not_used_longest() {
        let gpu = match Gpu::new_headless(AdapterChoice::Auto) {
            Ok(g) => g,
            Err(e) => {
                assert!(std::env::var_os("MISH_REQUIRE_GPU").is_none(), "{e}");
                return;
            }
        };
        let mut c = Cache::new(3 * SIZE);
        let has = |c: &Cache| {
            let mut keys: Vec<u64> = c.map.keys().copied().collect();
            keys.sort_unstable();
            keys
        };
        for key in 1..=3 {
            c.insert(key, picture(&gpu, 8));
        }
        assert_eq!((has(&c), c.bytes), (vec![1, 2, 3], 3 * SIZE));
        // Looked at again, the oldest is no longer the first to go.
        assert!(c.get(1).is_some());
        c.insert(4, picture(&gpu, 8));
        assert_eq!((has(&c), c.bytes), (vec![1, 3, 4], 3 * SIZE));
        // The same key again takes the place of the old picture.
        c.insert(4, picture(&gpu, 8));
        assert_eq!((has(&c), c.bytes), (vec![1, 3, 4], 3 * SIZE));
        // One that can never fit does not push the others out.
        c.insert(5, picture(&gpu, 16));
        assert_eq!((has(&c), c.bytes), (vec![1, 3, 4], 3 * SIZE));
        c.set_budget(SIZE);
        assert_eq!((has(&c), c.bytes), (vec![4], SIZE));
        c.clear();
        assert_eq!((has(&c), c.bytes), (vec![], 0));
    }
}
