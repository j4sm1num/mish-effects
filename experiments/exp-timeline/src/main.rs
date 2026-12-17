// SPDX-License-Identifier: GPL-3.0-only
//! ADR 002 experiment: can egui carry a timeline with 500 and 1000 layers within the
//! 8 ms p99 UI frame budget (docs/ARCHITECTURE.md)?
//!
//! Headless: runs the real egui layout + tessellation on the CPU for a 1920x1080 window
//! while scrolling through the whole list. GPU raster time is not included; it is
//! measured separately once the timeline widget exists (phase 4).
//!
//! Two variants: `virtual` lays out only the visible rows (`ScrollArea::show_rows`);
//! `naive` lays out every row and lets egui clip.
//!
//! Run: `cargo run -p exp-timeline --release`

use egui::{Color32, Pos2, Rect, Sense, Stroke, Vec2};
use std::time::Instant;

const ROW_H: f32 = 22.0;
const FRAMES: usize = 600;

struct Layer {
    name: String,
    in_out: (f32, f32),
    keys: Vec<f32>,
    solo: bool,
    shy: bool,
}

fn layers(n: usize) -> Vec<Layer> {
    (0..n)
        .map(|i| {
            let s = (i * 37 % 100) as f32 / 100.0;
            Layer {
                name: format!("Layer {i:04} · Shape"),
                in_out: (s * 0.3, 0.6 + s * 0.4),
                keys: (0..6)
                    .map(|k| (s * 0.3 + k as f32 * 0.1).min(1.0))
                    .collect(),
                solo: i % 7 == 0,
                shy: i % 11 == 0,
            }
        })
        .collect()
}

fn row(ui: &mut egui::Ui, l: &Layer) {
    ui.horizontal(|ui| {
        ui.set_height(ROW_H);
        let mut solo = l.solo;
        let mut shy = l.shy;
        ui.checkbox(&mut solo, "");
        ui.checkbox(&mut shy, "");
        ui.add_sized([180.0, ROW_H], egui::Label::new(&l.name).truncate());
        let (rect, _resp) = ui.allocate_exact_size(
            Vec2::new(ui.available_width(), ROW_H - 4.0),
            Sense::click_and_drag(),
        );
        let p = ui.painter_at(rect);
        let x = |t: f32| rect.left() + t * rect.width();
        p.rect_filled(
            Rect::from_x_y_ranges(x(l.in_out.0)..=x(l.in_out.1), rect.y_range()),
            3.0,
            Color32::from_rgb(0x2B, 0x5A, 0x5C),
        );
        for &k in &l.keys {
            let c = Pos2::new(x(k), rect.center().y);
            let r = 5.0;
            p.add(egui::Shape::convex_polygon(
                vec![
                    c + Vec2::new(0.0, -r),
                    c + Vec2::new(r, 0.0),
                    c + Vec2::new(0.0, r),
                    c + Vec2::new(-r, 0.0),
                ],
                Color32::from_rgb(0xE6, 0xFF, 0x5C),
                Stroke::NONE,
            ));
        }
    });
}

fn run(n: usize, virtualized: bool) -> Vec<f64> {
    let ctx = egui::Context::default();
    let data = layers(n);
    let total = n as f32 * (ROW_H + ctx.global_style().spacing.item_spacing.y);
    let mut times = Vec::with_capacity(FRAMES);
    for f in 0..FRAMES {
        let offset = (f as f32 / FRAMES as f32) * (total - 900.0).max(0.0);
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(1920.0, 1080.0))),
            time: Some(f as f64 / 60.0),
            ..Default::default()
        };
        let t = Instant::now();
        let out = ctx.run_ui(input, |ui| {
            egui::CentralPanel::default().show(ui, |ui| {
                let area = egui::ScrollArea::vertical()
                    .vertical_scroll_offset(offset)
                    .auto_shrink(false);
                if virtualized {
                    area.show_rows(ui, ROW_H, data.len(), |ui, range| {
                        for l in &data[range] {
                            row(ui, l);
                        }
                    });
                } else {
                    area.show(ui, |ui| {
                        for l in &data {
                            row(ui, l);
                        }
                    });
                }
            });
        });
        let prims = ctx.tessellate(out.shapes, out.pixels_per_point);
        std::hint::black_box(prims);
        if f >= 10 {
            times.push(t.elapsed().as_secs_f64() * 1000.0);
        }
    }
    times.sort_by(f64::total_cmp);
    times
}

fn pct(sorted: &[f64], p: f64) -> f64 {
    sorted[((sorted.len() - 1) as f64 * p).round() as usize]
}

fn main() {
    println!(
        "{:<8} {:<8} {:>8} {:>8} {:>8}   (CPU layout + tessellation, ms)",
        "layers", "mode", "p50", "p99", "max"
    );
    for n in [500, 1000, 5000] {
        for (virt, name) in [(true, "virtual"), (false, "naive")] {
            let t = run(n, virt);
            println!(
                "{n:<8} {name:<8} {:>8.3} {:>8.3} {:>8.3}",
                pct(&t, 0.5),
                pct(&t, 0.99),
                t.last().copied().unwrap_or(0.0)
            );
        }
    }
}
