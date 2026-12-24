// SPDX-License-Identifier: GPL-3.0-only
//! Damaged projects and journals: an error or a sound project, never a crash.

#[path = "../../../tools/fuzz/mod.rs"]
mod fuzz;

use mish_core::testgen::{Rng, command};
use mish_core::{Doc, Event, Project, validate};
use mish_project::journal::{Journal, journal_path, recover};
use mish_project::{from_bytes, to_bytes};
use std::path::{Path, PathBuf};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mish-fuzz-{}-{name}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("temp dir");
    dir
}

/// A document after random edits, with the events that made it.
fn edited(from: Project, rng: &mut Rng, n: usize) -> Doc {
    let mut doc = Doc::new(from);
    for i in 0..n {
        if i % 13 == 12 {
            doc.undo();
        } else {
            let _ = doc.apply(command(doc.project(), rng));
        }
    }
    doc
}

/// What a project that was let in must be good for: to be saved and opened again.
fn sound(p: &Project, base: &Path) {
    validate::project(p).expect("a valid project");
    let bytes = to_bytes(p, base).expect("it is saved");
    let back = from_bytes(&bytes, base).expect("what was saved opens again");
    let again = to_bytes(&back, base).expect("and is saved again");
    assert!(again == bytes, "changed by saving and opening");
}

#[test]
fn projects() {
    let base = std::env::temp_dir().join("mish-base");
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let read = |f: &str| std::fs::read(root.join(f)).expect(f);
    let files = [
        read("tests/fixtures/schema1.mish"),
        read("../../examples/text.mish"),
        read("../../examples/operations.mish"),
        br#"{"schema":0,"comps":[{"id":"main","name":"Main","width":640,"height":360,"frame_rate":[30000,1001],"duration_frames":300,"background":[0.1,0.2,0.3]}]}"#.to_vec(),
    ];
    let good = |rng: &mut Rng| {
        let mut all = files.to_vec();
        for n in [20, 60, 150] {
            let doc = edited(Project::new(), rng, n);
            all.push(to_bytes(doc.project(), &base).expect("encode"));
        }
        all
    };
    fuzz::run("projects", (6, fuzz::STEPS), good, |bytes, _| {
        let Ok(p) = from_bytes(bytes, &base) else {
            return false;
        };
        sound(&p, &base);
        true
    });
}

/// The changes of a journal one after another, without its file: many more in the same time.
#[test]
fn events() {
    let base = std::env::temp_dir().join("mish-base");
    let start = edited(Project::new(), &mut Rng::new(3), 40);
    let good = |rng: &mut Rng| {
        let mut all = Vec::new();
        while all.len() < 24 {
            let n = 1 + rng.below(6);
            let events = edited(start.project().clone(), rng, n).take_events();
            let lines = events
                .iter()
                .map(|e| serde_json::to_string(e).expect("encode") + "\n");
            let lines: String = lines.collect();
            if !lines.is_empty() {
                all.push(lines.into_bytes());
            }
        }
        all
    };
    fuzz::run("events", (12, fuzz::STEPS), good, |bytes, _| {
        let mut doc = Doc::new(start.project().clone());
        for line in bytes.split_inclusive(|b| *b == b'\n') {
            let before = doc.project().clone();
            let Ok(event) = serde_json::from_slice::<Event>(line) else {
                return false;
            };
            if doc.replay(event).is_err() {
                assert!(*doc.project() == before, "refused, but changed something");
                return false;
            }
        }
        sound(doc.project(), &base);
        true
    });
}

#[test]
fn journals() {
    let dir = scratch("journals");
    let file = dir.join("j.mish");
    let journal = journal_path(&file);
    let saved = {
        let doc = edited(Project::new(), &mut Rng::new(3), 40);
        mish_project::save(doc.project(), &file).expect("save")
    };
    let saved_as = || from_bytes(&saved, &dir).expect("the saved project");
    let good = |rng: &mut Rng| {
        let write = |events: &[Event]| {
            let mut j = Journal::create(&journal, Some(&saved)).expect("journal");
            j.append(events).expect("append");
            std::fs::read(&journal).expect("read")
        };
        [1, 2, 3, 5, 9, 25, 60]
            .map(|n| {
                // Some random commands are refused.
                let mut events = Vec::new();
                while events.is_empty() {
                    events = edited(saved_as(), rng, n).take_events();
                }
                write(&events)
            })
            .to_vec()
    };
    fuzz::run("journals", (6, fuzz::STEPS), good, |bytes, _| {
        std::fs::write(&journal, bytes).expect("write");
        let Some(first) = recover(&file, &journal).expect("the project itself is good") else {
            return false;
        };
        assert!(first.good <= bytes.len() as u64);
        let project = first.doc.project();
        sound(project, &dir);
        // The work goes on from here, and another crash comes.
        drop(Journal::resume(&journal, first.good).expect("resume"));
        let second = recover(&file, &journal)
            .expect("recover")
            .expect("a journal");
        assert_eq!((second.replayed, second.skipped), (first.replayed, 0));
        assert!(
            second.doc.project() == project,
            "recovered as something else"
        );
        // Undo all the way back and forth.
        let mut doc = first.doc.clone();
        while doc.undo() {}
        validate::project(doc.project()).expect("valid after undo");
        first.replayed > 0
    });
    let _ = std::fs::remove_dir_all(dir);
}
