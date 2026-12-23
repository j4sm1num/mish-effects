// SPDX-License-Identifier: GPL-3.0-only
//! The interface's frame time with a large timeline: the whole window (menus, dock,
//! panels, the timeline with 500 layers) is laid out and tessellated frame after frame
//! while the timeline scrolls and the playhead moves. Budget (docs/ARCHITECTURE.md):
//! p99 under 8 ms. The budget is asserted in release builds, where it is meaningful:
//!
//! `cargo test --release -p mish-app perf -- --nocapture`

use crate::app::{Launch, MishApp};
use crate::session::Session;
use mish_core::command::Command;
use mish_core::layer::{Layer, LayerKind, props};
use mish_core::project::{CompSettings, MotionBlur};
use mish_core::property::{Keyframe, path};
use mish_core::time::{FLICKS_PER_SECOND, FrameRate, Time};
use mish_core::value::Value;
use mish_core::{Doc, Id, Project};
use std::time::{Duration, Instant};

fn project(layers: usize) -> Project {
    let mut doc = Doc::new(Project::new());
    let comp = Id(1);
    let fr = FrameRate::FPS_30;
    doc.apply(Command::AddComp {
        id: comp,
        name: "Busy".into(),
        parent: None,
        settings: CompSettings {
            width: 1920,
            height: 1080,
            pixel_aspect: [1, 1],
            frame_rate: fr,
            duration: Time(60 * FLICKS_PER_SECOND),
            start_time: Time::ZERO,
            background: [0.1; 3],
            motion_blur: MotionBlur::default(),
        },
    })
    .expect("comp");
    for i in 0..layers {
        let start = fr.frame_to_time((i as i64 * 7) % 1200);
        let mut l = Layer::new(
            format!("Layer {}", i + 1),
            LayerKind::Null,
            start,
            Time(start.0 + 20 * FLICKS_PER_SECOND),
        );
        l.label = (i % 9) as u8;
        // Some layers are animated, so the bars carry key marks.
        if i % 3 == 0 {
            let p = l
                .props
                .get_mut(&path(&[props::TRANSFORM, props::OPACITY]))
                .expect("opacity");
            for k in 0..4 {
                p.set_key(Keyframe::linear(
                    fr.frame_to_time(k * 30),
                    Value::Scalar(25.0 * k as f64),
                    1,
                ));
            }
        }
        doc.apply(Command::AddLayer {
            comp,
            id: Id(i as u64 + 10),
            index: i,
            layer: Box::new(l),
        })
        .expect("layer");
    }
    doc.project().clone()
}

fn percentile(sorted: &[Duration], p: f64) -> Duration {
    let i = ((sorted.len() as f64 - 1.0) * p).round() as usize;
    sorted[i.min(sorted.len() - 1)]
}

#[test]
fn a_timeline_of_500_layers_stays_within_the_frame_budget() {
    let dir = std::env::temp_dir().join("mish-perf");
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("500-layers.mish");
    mish_project::save(&project(500), &file).expect("save");
    let session = Session::open(&file, &crate::session::Access::default()).expect("open");

    let ctx = egui::Context::default();
    let cc = eframe::CreationContext::_new_kittest(ctx.clone());
    let mut app = MishApp::new(
        &cc,
        Launch {
            session: Some(session),
            store: None,
            cache: None,
            ahead: false,
            in_use: None,
            adapter: "test".into(),
            screenshot: None,
            theme: None,
            workspace: None,
            lang: Some(crate::i18n::Lang::En),
            show: None,
            comp: None,
            frame: None,
            layer: None,
            overlays: Vec::new(),
        },
    );
    let mut frame = eframe::Frame::_new_kittest();
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(1440.0, 900.0));
    // A point over the timeline's rows (the timeline fills the lower right).
    let over_rows = egui::pos2(1000.0, 760.0);
    let measured = if cfg!(debug_assertions) { 40 } else { 600 };
    let mut times = Vec::with_capacity(measured);
    for n in 0..(measured + 20) {
        let mut events = vec![egui::Event::PointerMoved(over_rows)];
        // Scroll down through the stack and back, and step the playhead.
        let down = (n / 150) % 2 == 0;
        events.push(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, if down { -48.0 } else { 48.0 }),
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
            source: egui::MouseWheelSource::Wheel,
        });
        events.push(egui::Event::Key {
            key: egui::Key::ArrowRight,
            physical_key: Some(egui::Key::ArrowRight),
            pressed: true,
            repeat: false,
            modifiers: egui::Modifiers::NONE,
        });
        let input = egui::RawInput {
            screen_rect: Some(screen),
            events,
            ..Default::default()
        };
        let t0 = Instant::now();
        let mut out = ctx.run_ui(input, |ui| eframe::App::ui(&mut app, ui, &mut frame));
        let prims = ctx.tessellate(std::mem::take(&mut out.shapes), out.pixels_per_point);
        let dt = t0.elapsed();
        // Font atlas updates go to the GPU in the real window; here they are dropped.
        out.textures_delta.clear();
        let vertices: usize = prims
            .iter()
            .map(|p| match &p.primitive {
                egui::epaint::Primitive::Mesh(m) => m.vertices.len(),
                _ => 0,
            })
            .sum();
        if n == 20 || n == 150 || n == measured + 19 {
            println!("frame {n}: {} primitives, {vertices} vertices", prims.len());
        }
        assert!(
            vertices > 5_000,
            "the window was not drawn: {vertices} vertices"
        );
        if n >= 20 {
            times.push(dt);
        }
    }
    // The work really happened: the stack scrolled and the playhead moved.
    let (scroll, frame_now) = app.timeline_probe().expect("a timeline was shown");
    println!("timeline scrolled to {scroll} pt, playhead at frame {frame_now}");
    assert!(frame_now >= measured as i64, "the playhead moved");
    times.sort();
    let (p50, p99, max) = (
        percentile(&times, 0.5),
        percentile(&times, 0.99),
        times[times.len() - 1],
    );
    println!(
        "500 layers, {} frames: p50 {:.2} ms, p99 {:.2} ms, max {:.2} ms",
        times.len(),
        p50.as_secs_f64() * 1000.0,
        p99.as_secs_f64() * 1000.0,
        max.as_secs_f64() * 1000.0
    );
    if !cfg!(debug_assertions) {
        assert!(
            p99 < Duration::from_millis(8),
            "p99 {p99:?} over the 8 ms budget"
        );
    }
}
