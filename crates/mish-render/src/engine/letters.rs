// SPDX-License-Identifier: GPL-3.0-only
//! Letters that each have a colour of their own. A pass over the whole picture for every one
//! would be thousands of them, so they are put together on the CPU, one over the other as the
//! passes would, and go to the graphics card as one picture.

use super::stamps::Stamped;
use crate::vector::Letter;
use mish_core::drawing::FillRule;
use mish_vector::kurbo::{Affine, Shape as _};
use mish_vector::{Coverage, Part, coverage};

/// All of them on a grid of `size` pixels. None if there is nothing to see.
pub(super) fn draw(letters: &[Letter], to_px: Affine, size: [u32; 2]) -> Option<Stamped> {
    let clip = [0, 0, size[0] as i32, size[1] as i32];
    let one = |l: &Letter| {
        let map = to_px * l.to_layer;
        // Most of a long text can be out of sight.
        let b = map.transform_rect_bbox(l.path.bounding_box());
        let away =
            b.x1 <= 0.0 || b.y1 <= 0.0 || b.x0 >= f64::from(size[0]) || b.y0 >= f64::from(size[1]);
        if away {
            return None;
        }
        let part = Part {
            path: &l.path,
            rule: FillRule::NonZero,
        };
        let c = coverage(&[part], map, clip, |i| i[0])?;
        Some((c, l.color.map(|v| v as f32)))
    };
    let threads = super::drawing::workers();
    // Threads cost more than a few letters do.
    let share = letters.len().div_ceil(threads).max(24);
    let drawn: Vec<Option<(Coverage, [f32; 4])>> = std::thread::scope(|s| {
        let some: Vec<_> = letters
            .chunks(share)
            .map(|some| s.spawn(move || some.iter().map(one).collect::<Vec<_>>()))
            .collect();
        let done = some.into_iter().flat_map(|t| match t.join() {
            Ok(all) => all,
            Err(panic) => std::panic::resume_unwind(panic),
        });
        done.collect()
    });
    let drawn: Vec<(Coverage, [f32; 4])> = drawn.into_iter().flatten().collect();
    let ends = |c: &Coverage| [c.x, c.y, c.x + c.width as i32, c.y + c.height as i32];
    let whole = drawn.iter().map(|(c, _)| ends(c)).reduce(|a, b| {
        [
            a[0].min(b[0]),
            a[1].min(b[1]),
            a[2].max(b[2]),
            a[3].max(b[3]),
        ]
    })?;
    let (width, height) = (
        (whole[2] - whole[0]) as usize,
        (whole[3] - whole[1]) as usize,
    );
    let mut data = vec![[0.0f32; 4]; width * height];
    let rows = height.div_ceil(threads).max(64);
    // Every thread has rows of its own, and all letters come over them in their order.
    let paint = |first: usize, out: &mut [[f32; 4]]| {
        let top = whole[1] + first as i32;
        let bottom = top + (out.len() / width) as i32;
        for (c, color) in &drawn {
            let (from, to) = (c.y.max(top), (c.y + c.height as i32).min(bottom));
            for y in from..to {
                let own = &c.data[(y - c.y) as usize * c.width..][..c.width];
                let at = (y - top) as usize * width + (c.x - whole[0]) as usize;
                for (o, part) in out[at..at + c.width].iter_mut().zip(own) {
                    if *part <= 0.0 {
                        continue;
                    }
                    let over = color.map(|v| v * part);
                    let rest = 1.0 - over[3];
                    o.iter_mut().zip(over).for_each(|(u, v)| *u = v + *u * rest);
                }
            }
        }
    };
    std::thread::scope(|s| {
        for (i, out) in data.chunks_mut(rows * width).enumerate() {
            let paint = &paint;
            s.spawn(move || paint(i * rows, out));
        }
    });
    Some(Stamped {
        x: whole[0],
        y: whole[1],
        width,
        height,
        data,
    })
}
