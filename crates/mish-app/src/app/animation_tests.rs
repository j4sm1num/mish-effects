// SPDX-License-Identifier: GPL-3.0-only
//! Lottie animations in the window: one is written, its losses are said, and it is opened again.

use super::arrange_tests::{COMP, Window, window};
use crate::actions::Action;
use crate::dialogs::Dialog;
use egui_kittest::kittest::Queryable;
use mish_core::layer::{Layer, LayerKind};
use mish_core::{Command, Id, Time};
use mish_interop::lottie::save::Lost;
use std::time::{Duration, Instant};

fn apply(h: &mut Window, c: Command) {
    let s = h.state_mut().session.as_mut().expect("session");
    assert!(s.apply_in(c, None));
    h.run_steps(2);
}

fn settle(h: &mut Window) {
    let start = Instant::now();
    while h.state().jobs.busy() && start.elapsed() < Duration::from_secs(30) {
        h.run_steps(1);
        std::thread::sleep(Duration::from_millis(5));
    }
    h.run_steps(3);
}

#[test]
fn a_composition_goes_out_and_comes_back() {
    let dir = std::env::temp_dir().join(format!("mish-lottie-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let file = dir.join("moving.json");
    let mut h = window();
    assert!(h.state().enabled(Action::ExportLottie));
    let solid = LayerKind::Solid {
        color: [0.2, 0.6, 0.8, 1.0],
        width: 300,
        height: 200,
    };
    let card = Id(40);
    apply(
        &mut h,
        Command::AddLayer {
            comp: COMP,
            id: card,
            index: 0,
            layer: Box::new(Layer::new(
                "Card",
                solid.clone(),
                Time::ZERO,
                crate::dialogs::default_comp().duration,
            )),
        },
    );

    h.state_mut().write_lottie(file.clone());
    assert!(!h.state().enabled(Action::ExportLottie), "one at a time");
    settle(&mut h);
    let said = h.state().notice.clone().expect("it is said");
    assert!(said.contains("moving.json"), "{said}");
    assert!(!h.state().dialog.is_open(), "nothing is lost");

    // With a layer that the format does not have.
    let at = mish_core::LayerRef {
        comp: COMP,
        layer: card,
    };
    let set = Command::SetBlendMode {
        at,
        mode: mish_core::layer::BlendMode::Dissolve,
    };
    apply(&mut h, set);
    h.state_mut().write_lottie(file.clone());
    settle(&mut h);
    let Dialog::Lost(l) = &h.state().dialog else {
        panic!("nothing is said: {:?}", h.state().notice);
    };
    assert_eq!((l.list.len(), l.list[0].0), (1, Lost::Blending));
    h.get_by_label_contains("Blending modes that the format does not have");
    h.get_by_label("OK").click();
    h.run_steps(2);

    h.state_mut().import(vec![file.clone()]);
    settle(&mut h);
    let p = h.state().session.as_ref().expect("session").doc.project();
    let (_, _, c) = p.find_comp("moving").expect("the composition");
    let back: Vec<_> = c.layers.values().map(|l| (&*l.name, &l.kind)).collect();
    assert_eq!(
        back,
        [("Card", &solid)],
        "what shows nothing is not in the file"
    );

    // A folder that is not there.
    h.state_mut().write_lottie(dir.join("none").join("a.json"));
    settle(&mut h);
    let said = h.state().notice.clone().expect("it is said");
    assert!(said.contains("could not be written"), "{said}");
    std::fs::remove_dir_all(&dir).expect("cleans up");
}
