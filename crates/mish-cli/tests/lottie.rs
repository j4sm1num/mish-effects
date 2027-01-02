// SPDX-License-Identifier: GPL-3.0-only
//! Lottie animations as the program draws them, beside what lottie-web draws of the same files.

mod drawn;

use drawn::{Film, apart, engine, there, worst};
use std::path::{Path, PathBuf};

fn files() -> PathBuf {
    match std::env::var_os("MISH_LOTTIE_FILES") {
        Some(dir) => dir.into(),
        None => Path::new(env!("CARGO_MANIFEST_DIR")).join("../mish-interop/tests/lottie"),
    }
}

/// "name-012.png" is frame 12 of "name.json".
fn frames(dir: &Path) -> Vec<(String, i64, PathBuf)> {
    let all = std::fs::read_dir(dir).expect("a folder").flatten();
    let mut all: Vec<_> = all
        .filter_map(|e| {
            let path = e.path();
            let name = path.file_name()?.to_str()?.strip_suffix(".png")?;
            let (name, frame) = name.rsplit_once('-')?;
            Some((name.to_owned(), frame.parse().ok()?, path.clone()))
        })
        .collect();
    all.sort();
    all
}

#[test]
fn animations_look_as_in_the_reference_player() {
    let Some(mut engine) = engine() else { return };
    let dir = files();
    let all = frames(&dir);
    assert!(!all.is_empty());
    let mut wrong = Vec::new();
    let mut last: Option<(String, Film)> = None;
    for (name, frame, png) in all {
        if last.as_ref().is_none_or(|l| l.0 != name) {
            let data = std::fs::read(dir.join(format!("{name}.json"))).expect("the file");
            let film = Film::new(&mut engine, &data);
            println!("{name}: {:?}", film.drawing.left_out);
            last = Some((name.clone(), film));
        }
        let Some((_, film)) = &last else { continue };
        let (a, b) = (film.frame(&mut engine, frame), there(&png));
        let ((mean, far), worst) = (apart(&a, &b, 48), worst(&a, &b));
        println!("  {name} {frame}: mean {mean:.3}, far {far:.5}, worst {worst:.1}");
        // Letters are drawn by the browser there, which thickens them in its own way.
        let most = if name == "text" {
            (1.8, 80.0)
        } else {
            (0.3, 20.0)
        };
        if mean > most.0 || worst > most.1 {
            a.save(&format!("lottie-{name}-{frame:03}.png"));
            wrong.push(format!("{name} {frame}"));
        }
    }
    assert!(wrong.is_empty(), "{wrong:?}");
}

/// Each file read, written and read again looks as it did.
#[test]
fn an_animation_that_is_written_looks_the_same() {
    let Some(mut engine) = engine() else { return };
    let dir = files();
    let mut wrong = Vec::new();
    let mut all = frames(&dir);
    let written = std::env::var_os("MISH_LOTTIE_WRITTEN").map(PathBuf::from);
    all.dedup_by(|a, b| a.0 == b.0);
    for (name, _, _) in all {
        let data = std::fs::read(dir.join(format!("{name}.json"))).expect("the file");
        let film = Film::new(&mut engine, &data);
        let saved = mish_export::lottie(&film.project, film.comp).expect("a composition");
        println!("{name}: {} bytes, lost {:?}", saved.json.len(), saved.lost);
        if let Some(dir) = &written {
            std::fs::write(dir.join(format!("{name}.json")), &saved.json).expect("writes");
        }
        let c = film.project.comp(film.comp).expect("there");
        let long = c.settings.duration.as_seconds_f64() * c.settings.frame_rate.as_f64();
        let parts = [0.0, 0.2, 0.45, 0.7, 0.95].map(|p| (long * p) as i64);
        let before = parts.map(|f| film.frame(&mut engine, f));
        if saved.json.contains("\"layers\":[]") {
            // There was nothing in it that is known.
            continue;
        }
        let again = Film::new(&mut engine, saved.json.as_bytes());
        for (frame, a) in parts.into_iter().zip(&before) {
            let b = again.frame(&mut engine, frame);
            let (mean, worst) = (apart(a, &b, 48).0, worst(a, &b));
            if mean > 0.05 || worst > 3.0 {
                a.save(&format!("lottie-a-{name}-{frame:03}.png"));
                b.save(&format!("lottie-b-{name}-{frame:03}.png"));
                wrong.push(format!("{name} {frame}: mean {mean:.3}, worst {worst:.1}"));
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}
