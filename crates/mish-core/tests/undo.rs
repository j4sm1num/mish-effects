// SPDX-License-Identifier: GPL-3.0-only
//! Undo returns the exact earlier state after any chain of commands.

use mish_core::testgen::{Rng, command};
use mish_core::validate;
use mish_core::{Doc, Gesture, Project};
use proptest::prelude::*;

fn bytes(p: &Project) -> Vec<u8> {
    serde_json::to_vec(p).expect("a project always serializes")
}

/// Build a project from `n` random commands.
fn random_project(rng: &mut Rng, n: usize) -> Project {
    let mut p = Project::new();
    for _ in 0..n {
        let _ = command(&p, rng).apply(&mut p);
    }
    p
}

fn chain(seed: u64, warmup: usize, steps: usize) -> Result<(), TestCaseError> {
    let mut rng = Rng::new(seed);
    let start = random_project(&mut rng, warmup);
    let start_bytes = bytes(&start);
    let mut doc = Doc::new(start).with_undo_limit(usize::MAX);
    let mut applied = 0usize;
    for _ in 0..steps {
        match rng.below(20) {
            0 => {
                doc.undo();
            }
            1 => {
                doc.redo();
            }
            _ => {
                let cmd = command(doc.project(), &mut rng);
                let before = doc.project().clone();
                match doc.apply(cmd.clone()) {
                    Ok(()) => {
                        applied += 1;
                        if let Err(e) = validate::project(doc.project()) {
                            return Err(TestCaseError::fail(format!(
                                "{cmd:?} left an invalid project: {e}"
                            )));
                        }
                    }
                    Err(_) => prop_assert!(
                        doc.project() == &before,
                        "a failed command changed the project: {cmd:?}"
                    ),
                }
            }
        }
    }
    // The chain may end after some undos: the furthest state is the one redo reaches.
    while doc.redo() {}
    let end_bytes = bytes(doc.project());
    while doc.undo() {}
    prop_assert!(
        bytes(doc.project()) == start_bytes,
        "undo all did not restore the start ({applied} applied)"
    );
    while doc.redo() {}
    prop_assert!(
        bytes(doc.project()) == end_bytes,
        "redo all did not restore the end"
    );
    Ok(())
}

proptest! {
    #![proptest_config(ProptestConfig { cases: 24, failure_persistence: None, ..ProptestConfig::default() })]

    #[test]
    fn undo_after_1000_random_commands_restores_bytes(seed in any::<u64>()) {
        chain(seed, 200, 1000)?;
    }
}

/// A chain that once left a layer order that did not match the layers.
#[test]
fn moving_layers_keeps_the_order_whole() {
    chain(3597863982473512281, 200, 1000).expect("the chain holds");
}

#[test]
fn many_commands_actually_apply() {
    // Guard against a generator that only makes failing commands.
    let mut rng = Rng::new(7);
    let mut p = Project::new();
    let mut ok = 0;
    for _ in 0..2000 {
        if command(&p, &mut rng).apply(&mut p).is_ok() {
            ok += 1;
        }
    }
    let layers: usize = p.comps().map(|(_, _, c)| c.layers.len()).sum();
    assert!(ok > 800, "only {ok} of 2000 commands applied");
    assert!(layers > 10, "only {layers} layers");
}

#[test]
fn a_drag_is_one_undo_step() {
    let mut rng = Rng::new(3);
    let mut doc = Doc::new(random_project(&mut rng, 300));
    let (at, path) = doc
        .project()
        .comps()
        .flat_map(|(cid, _, c)| {
            c.layers
                .iter()
                .filter(|(_, l)| !l.switches.lock)
                .map(move |(id, _)| (cid, *id))
        })
        .map(|(comp, layer)| {
            (
                mish_core::LayerRef { comp, layer },
                mish_core::property::path(&["transform", "opacity"]),
            )
        })
        .next()
        .expect("the random project has an unlocked layer");
    let before = bytes(doc.project());
    let undo_before = doc.undo_labels().count();
    for i in 0..50 {
        let cmd = mish_core::Command::SetValue {
            at,
            path: path.clone(),
            value: mish_core::Value::Scalar(i as f64),
        };
        doc.apply_in(cmd, Some(Gesture(1)))
            .expect("opacity can be set");
    }
    assert_eq!(doc.undo_labels().count(), undo_before + 1);
    doc.undo();
    assert_eq!(bytes(doc.project()), before);
}
