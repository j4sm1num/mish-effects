// SPDX-License-Identifier: GPL-3.0-only
//! The names of fonts in their own letters, for lists of fonts.
//!
//! They are pictures and not fonts of the interface: every font that egui gets makes it read
//! and lay out all of them again, and a list has hundreds.

use egui::{Color32, ColorImage, Context, Id, Rect, TextureHandle, TextureOptions, Ui, pos2, vec2};
use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How large the names are written, in points.
const SIZE: f64 = 15.0;
/// So many are kept; a list shows about ten at once.
const KEPT: usize = 200;
/// What a frame may spend on new ones. A font that is read for the first time takes a while.
const A_FRAME: Duration = Duration::from_millis(6);

struct Picture {
    texture: TextureHandle,
    /// Its left end and its top from the beginning of the line, in points.
    from: [f32; 2],
    /// In points.
    size: [f32; 2],
}

#[derive(Default)]
struct Shelf {
    /// By family and pixels to a hundred points; None if the family cannot write its name.
    made: HashMap<(String, u32), (u64, Option<Picture>)>,
    frame: u64,
    spent: Duration,
}

fn shelf(ctx: &Context) -> Arc<Mutex<Shelf>> {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_default::<Arc<Mutex<Shelf>>>(Id::unique("mish-specimens"))
            .clone()
    })
}

fn draw(ctx: &Context, family: &str, high: f32) -> Option<Picture> {
    let ppp = f64::from(ctx.pixels_per_point());
    let r = mish_text::specimen(family, SIZE * ppp, f64::from(high) * ppp)?;
    let pixels = r.alpha.iter().map(|a| Color32::from_white_alpha(*a));
    let image = ColorImage::new([r.width as usize, r.height as usize], pixels.collect());
    let points = |v: f64| (v / ppp) as f32;
    Some(Picture {
        texture: ctx.load_texture(format!("specimen-{family}"), image, TextureOptions::LINEAR),
        from: r.origin.map(points),
        size: [r.width, r.height].map(|v| points(f64::from(v))),
    })
}

/// Write the family's name into `rect` in its own letters. False if it has none for it, or
/// there was no time yet: then the next frame has it.
pub fn write(ui: &Ui, rect: Rect, family: &str, color: Color32) -> bool {
    let ctx = ui.ctx();
    let shelf = shelf(ctx);
    let mut s = shelf.lock().unwrap_or_else(PoisonError::into_inner);
    let now = ctx.cumulative_frame_nr();
    if s.frame != now {
        s.frame = now;
        s.spent = Duration::ZERO;
    }
    let key = (
        family.to_owned(),
        (ctx.pixels_per_point() * 100.0).round() as u32,
    );
    if !s.made.contains_key(&key) {
        if s.spent >= A_FRAME {
            ctx.request_repaint();
            return false;
        }
        let begun = Instant::now();
        let p = draw(ctx, family, rect.height());
        s.spent += begun.elapsed();
        if s.made.len() >= KEPT {
            // The half that was not seen for longest.
            let mut seen: Vec<u64> = s.made.values().map(|(t, _)| *t).collect();
            seen.sort_unstable();
            let old = seen[seen.len() / 2];
            s.made.retain(|_, (t, _)| *t > old);
        }
        s.made.insert(key.clone(), (now, p));
    }
    let Some((seen, Some(p))) = s.made.get_mut(&key) else {
        return false;
    };
    *seen = now;
    // All names stand on one line, unless one is so high that it would leave the row.
    let line = rect.top() + rect.height() * 0.68;
    let top = (line + p.from[1]).clamp(rect.top(), (rect.bottom() - p.size[1]).max(rect.top()));
    let at = Rect::from_min_size(
        pos2(rect.left() + p.from[0].max(-2.0), top),
        vec2(p.size[0], p.size[1]),
    );
    let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
    ui.painter()
        .with_clip_rect(rect.intersect(ui.clip_rect()))
        .image(p.texture.id(), at, whole, color);
    true
}

/// How many families were written, and how many could not be, for tests.
#[cfg(test)]
pub fn count(ctx: &Context) -> [usize; 2] {
    let shelf = shelf(ctx);
    let s = shelf.lock().unwrap_or_else(PoisonError::into_inner);
    let done = s.made.values().filter(|(_, p)| p.is_some()).count();
    [done, s.made.len() - done]
}
