// SPDX-License-Identifier: GPL-3.0-only
//! The tabs over the panels: how wide each is, and its name in the room that leaves. The dock
//! would write every name in full, and scroll the ones that do not fit out of sight.

use crate::i18n::tr;
use crate::panels::Panel;
use crate::theme::MEDIUM;
use egui::text::{LayoutJob, TextWrapping};
use egui::{Color32, Context, FontFamily, FontId, Galley};
use egui_dock::DockState;
use std::collections::HashMap;
use std::sync::Arc;

/// The least a tab is wide where there is room for all.
pub const USUAL: f32 = 96.0;
/// And where there is not: a letter or two and the dots. Then the dock scrolls them.
const LEAST: f32 = 36.0;
/// What the dock leaves free at both ends of a name, and of a row of tabs.
const NAME_ENDS: f32 = 16.0;
pub const ROW_ENDS: i8 = 4;

#[derive(Debug)]
pub struct Tab {
    pub width: f32,
    pub name: Arc<Galley>,
    /// It did not fit and has "…" for the rest.
    pub cut: bool,
}

fn name(ctx: &Context, panel: Panel, width: f32) -> (Arc<Galley>, bool) {
    let font = FontId::new(12.0, FontFamily::Name(MEDIUM.into()));
    let wide = |t: &str| {
        let line = |f: &mut egui::epaint::text::FontsView<'_>| {
            f.layout_no_wrap(t.to_owned(), font.clone(), Color32::PLACEHOLDER)
        };
        ctx.fonts_mut(line).size().x
    };
    let whole = tr(panel.title_key());
    let short = crate::i18n::cut_short(whole, |t| wide(t) <= width);
    let turned = short.is_some();
    let name = short.unwrap_or_else(|| whole.to_owned());
    // The dock knows the colour.
    let mut job = LayoutJob::simple_singleline(name, font, Color32::PLACEHOLDER);
    job.wrap = TextWrapping::truncate_at_width(width);
    let name = ctx.fonts_mut(|f| f.layout_job(job));
    let cut = name.elided || turned;
    (name, cut)
}

/// The room of every row of tabs, as of the last frame it was drawn in.
pub fn rooms(dock: &DockState<Panel>) -> Vec<f32> {
    dock.iter_leaves().map(|(_, l)| l.rect.width()).collect()
}

/// The tabs of every panel that has been drawn.
pub fn fitted(ctx: &Context, dock: &DockState<Panel>) -> HashMap<Panel, Tab> {
    let mut all = HashMap::new();
    for (_, leaf) in dock.iter_leaves().filter(|(_, l)| l.rect.is_positive()) {
        let whole = |p: &Panel| name(ctx, *p, f32::INFINITY).0.size().x + NAME_ENDS;
        let needed: Vec<f32> = leaf.tabs.iter().map(whole).collect();
        let room = leaf.rect.width() - 2.0 * f32::from(ROW_ENDS);
        for (p, width) in leaf.tabs.iter().zip(share(&needed, room)) {
            // Rounding must not cut a name that fits.
            let (name, cut) = name(ctx, *p, width - NAME_ENDS + 0.5);
            all.insert(*p, Tab { width, name, cut });
        }
    }
    all
}

/// Divide `room` among tabs that need so much for their names. The longest are shortened
/// first; what is left over makes the short ones wider.
fn share(needed: &[f32], room: f32) -> Vec<f32> {
    let sum = |f: &dyn Fn(f32) -> f32| needed.iter().map(|w| f(*w)).sum::<f32>();
    if sum(&|w| w) <= room {
        let least = most(USUAL, |l| sum(&|w| w.max(l)) <= room);
        return needed.iter().map(|w| w.max(least)).collect();
    }
    let longest = needed.iter().copied().fold(0.0, f32::max);
    let end = most(longest, |l| sum(&|w| w.min(l)) <= room).max(LEAST);
    needed.iter().map(|w| w.min(end)).collect()
}

/// The largest number up to `top` that will do, if every smaller one does.
fn most(top: f32, will_do: impl Fn(f32) -> bool) -> f32 {
    if will_do(top) {
        return top;
    }
    let (mut low, mut high) = (0.0, top);
    for _ in 0..20 {
        let mid = (low + high) / 2.0;
        if will_do(mid) {
            low = mid;
        } else {
            high = mid;
        }
    }
    low
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_names_give_way_first() {
        let near = |a: Vec<f32>, b: &[f32]| {
            let same = a.iter().zip(b).all(|(a, b)| (a - b).abs() < 0.01);
            assert!(same && a.len() == b.len(), "{a:?}, not {b:?}");
        };
        // Room for all: as wide as usual, or as their names.
        near(share(&[50.0, 130.0], 400.0), &[96.0, 130.0]);
        // Less than that, but every name fits.
        near(share(&[50.0, 60.0], 150.0), &[75.0, 75.0]);
        near(share(&[50.0, 130.0], 190.0), &[60.0, 130.0]);
        // Too little: the short one stays whole.
        near(share(&[50.0, 130.0, 110.0], 170.0), &[50.0, 60.0, 60.0]);
        // Never less than can be read; the dock scrolls them.
        near(share(&[50.0, 130.0], 40.0), &[36.0, 36.0]);
        near(share(&[], 100.0), &[]);
    }
}
