// SPDX-License-Identifier: GPL-3.0-only
//! PSD files as the program draws them once they are layers, beside the whole picture that
//! Photoshop has put into the same file.

mod drawn;

use drawn::{Picture, apart, engine, ours, worst};
use mish_interop::svg::{Names, What};
use std::path::{Path, PathBuf};

fn files() -> PathBuf {
    match std::env::var_os("MISH_PSD_FILES") {
        Some(dir) => dir.into(),
        None => Path::new(env!("CARGO_MANIFEST_DIR")).join("../mish-interop/tests/psd"),
    }
}

fn all(dir: &Path, out: &mut Vec<PathBuf>) {
    for e in std::fs::read_dir(dir).expect("a folder").flatten() {
        let path = e.path();
        if path.is_dir() {
            all(&path, out);
        } else if path.extension().is_some_and(|x| x == "psd" || x == "psb") {
            out.push(path);
        }
    }
}

/// The whole picture of the file, on white.
fn theirs(data: &[u8]) -> Option<Picture> {
    let png = mish_interop::psd::flattened(data)?;
    let p = image::load_from_memory(&png)
        .expect("a picture")
        .to_rgba32f();
    let (width, height) = (p.width(), p.height());
    let on_white = |p: &image::Rgba<f32>| {
        let [r, g, b, a] = p.0;
        let [r, g, b] = [r, g, b].map(|v| ((v * a + 1.0 - a) * 255.0).round() as u8);
        [r, g, b, 255]
    };
    Some(Picture {
        width,
        height,
        rgba: p.pixels().flat_map(on_white).collect(),
    })
}

/// What of a file the program says it has left out.
fn said(name: &str) -> &'static [What] {
    match name {
        "clipping-color-overlay-half" => &[What::Style],
        "curves" => &[What::Adjustment],
        "4x4_8bit_grayscale" | "combine-group" | "masks3" | "stroke-outer" => &[What::Painted],
        _ => &[],
    }
}

/// What a file may differ by: the mean difference of a channel, of 255, and that in the worst
/// piece of 8 by 8 pixels. Edges of shapes are as soft as each program makes them.
const MEAN: f64 = 0.7;
const MOST: f64 = 2.0;

#[test]
fn layers_look_as_the_whole_picture() {
    let Some(mut engine) = engine() else { return };
    let root = files();
    let other = std::env::var_os("MISH_PSD_FILES").is_some();
    let mut here = Vec::new();
    all(&root, &mut here);
    here.sort();
    assert!(here.len() > 20, "the files are there");
    let mut wrong = Vec::new();
    for path in here {
        let name = path.strip_prefix(&root).expect("in it").with_extension("");
        let name = name.to_string_lossy().replace(['\\', '/'], "-");
        let data = std::fs::read(&path).expect("the file");
        if other && mish_interop::read(&data, &Names::default()).is_err() {
            println!("{name}: not read");
            continue;
        }
        let (a, drawing) = ours(&mut engine, &data);
        let Some(b) = theirs(&data) else {
            assert!(other, "{name} has no whole picture");
            println!("{name}: no whole picture");
            continue;
        };
        let left: Vec<What> = drawing.left_out.iter().map(|l| l.what).collect();
        let (mean, _) = apart(&a, &b, 24);
        let worst = worst(&a, &b);
        let line = format!("{name}: mean {mean:.3}, worst {worst:.1}, left out {left:?}");
        println!("{line}");
        let listed = other || left == said(&name);
        if !listed || mean > MEAN || worst > MOST {
            a.save(&format!("psd-{name}-ours.png"));
            b.save(&format!("psd-{name}-whole.png"));
            wrong.push(line);
        }
    }
    // Of the files of others not all have what the program knows: they are only looked at.
    let tmp = env!("CARGO_TARGET_TMPDIR");
    assert!(
        other || wrong.is_empty(),
        "not the same picture, see {tmp}:\n{}",
        wrong.join("\n")
    );
}
