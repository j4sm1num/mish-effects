// SPDX-License-Identifier: GPL-3.0-only
//! ADR 004 experiment: does the pure-Rust `ocio` crate match C++ OpenColorIO?
//!
//! Applies the same transforms from the built-in ACES 2.0 studio config to the same
//! test values, writes the results to `out/ocio-rs.f32`, and times the CPU processor.
//! `py/compare.py` runs the same transforms through PyOpenColorIO (C++ OCIO) and
//! prints the largest difference per transform.
//!
//! Run: `cargo run -p exp-ocio --release -- out/ocio-rs.f32`
//!      `python experiments/exp-ocio/py/compare.py out/ocio-rs.f32`

use ocio::{Config, DisplayViewTransform, Transform, TransformDirection};
use std::io::Write;
use std::time::Instant;

pub const CONFIG: &str = "studio-config-v4.0.0_aces-v2.0_ocio-v2.5";

/// (label, kind, a, b, c): kind "cs" = a -> b, kind "dv" = src a, display b, view c.
pub const CASES: &[(&str, &str, &str, &str, &str)] = &[
    ("ACEScg -> ACEScct", "cs", "ACEScg", "ACEScct", ""),
    (
        "ACEScg -> sRGB Encoded Rec.709",
        "cs",
        "ACEScg",
        "sRGB Encoded Rec.709 (sRGB)",
        "",
    ),
    (
        "ACES 2.0 SDR sRGB",
        "dv",
        "ACEScg",
        "sRGB - Display",
        "ACES 2.0 - SDR 100 nits (Rec.709)",
    ),
    (
        "ACES 2.0 HDR PQ 1000",
        "dv",
        "ACEScg",
        "Rec.2100-PQ - Display",
        "ACES 2.0 - HDR 1000 nits (P3 D65)",
    ),
];

/// 17^3 grid over a log-ish range including negatives and HDR highlights.
fn inputs() -> Vec<f32> {
    let levels: Vec<f32> = (0..17)
        .map(|i| {
            if i == 0 {
                -0.05
            } else {
                0.001 * 2f32.powf(i as f32 * 0.9)
            }
        })
        .collect();
    let mut v = Vec::new();
    for &r in &levels {
        for &g in &levels {
            for &b in &levels {
                v.extend_from_slice(&[r, g, b]);
            }
        }
    }
    v
}

fn processor(cfg: &Config, kind: &str, a: &str, b: &str, c: &str) -> ocio::Result<ocio::Processor> {
    match kind {
        "cs" => cfg.get_processor(a, b),
        _ => cfg.get_processor_for_transform(
            &Transform::DisplayView(DisplayViewTransform::new(a, b, c)),
            TransformDirection::Forward,
        ),
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out_path = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "out/ocio-rs.f32".into());
    let cfg = Config::create_from_builtin_config(CONFIG)?;
    let input = inputs();
    let mut out = Vec::new();
    println!("ocio-rs, config {CONFIG}, {} test colors", input.len() / 3);
    for (label, kind, a, b, c) in CASES {
        let p = processor(&cfg, kind, a, b, c)?;
        let cpu = p.default_cpu_processor();
        let mut px = input.clone();
        cpu.apply_rgb_slice(&mut px);
        out.extend_from_slice(&px);

        // Throughput on a 1080p RGB frame.
        let mut frame: Vec<f32> = input
            .iter()
            .cycle()
            .take(1920 * 1080 * 3)
            .copied()
            .collect();
        let t = Instant::now();
        cpu.apply_rgb_slice(&mut frame);
        let ms = t.elapsed().as_secs_f64() * 1e3;
        std::hint::black_box(&frame);
        println!(
            "  {label:<34} 1080p CPU (1 thread): {ms:>7.1} ms  ({:.0} Mpix/s)",
            2.0736 / (ms / 1e3)
        );
    }
    if let Some(dir) = std::path::Path::new(&out_path).parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut f = std::fs::File::create(&out_path)?;
    for v in &out {
        f.write_all(&v.to_le_bytes())?;
    }
    println!("wrote {out_path}");
    Ok(())
}
