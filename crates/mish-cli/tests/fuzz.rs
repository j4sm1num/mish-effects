// SPDX-License-Identifier: GPL-3.0-only
//! A damaged project that still opens is also planned and heard without a crash.

#[path = "../../../tools/fuzz/mod.rs"]
mod fuzz;

use mish_audio::mix::{Mixer, NoPcm};
use mish_core::testgen::{Rng, command};
use mish_core::{Project, Time};
use mish_project::{from_bytes, to_bytes};
use mish_render::plan::{RenderSettings, plan};
use std::path::Path;

#[test]
fn opened() {
    let base = std::env::temp_dir().join("mish-base");
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let names = ["text", "operations", "masks", "compositing", "layers"];
    let files = names.map(|n| std::fs::read(examples.join(format!("{n}.mish"))).expect(n));
    let good = |rng: &mut Rng| {
        let mut all = files.to_vec();
        for n in [20, 60, 150, 300] {
            let mut p = Project::new();
            for _ in 0..n {
                let _ = command(&p, rng).apply(&mut p);
            }
            all.push(to_bytes(&p, &base).expect("encode"));
        }
        all
    };
    let mixer = Mixer::new(48_000).expect("a rate");
    fuzz::run("opened", (3, fuzz::STEPS), good, |bytes, rng| {
        let Ok(p) = from_bytes(bytes, &base) else {
            return false;
        };
        let comps: Vec<_> = p
            .comps()
            .map(|(id, _, c)| (id, c.settings.clone()))
            .collect();
        for (id, s) in comps.into_iter().take(6) {
            let some = Time(rng.next_u64() as i64 % s.duration.0.max(1));
            for t in [Time::ZERO, s.start_time, some, s.duration] {
                // Too many layers are refused; that is an answer.
                if let Ok(plan) = plan(&p, id, t, &RenderSettings::default()) {
                    let _ = (plan.work(), plan.picture_key());
                }
                let mut sound = [0.0; 512];
                mixer.render(&p, id, mixer.sample_at(t), &mut sound, &NoPcm);
            }
        }
        true
    });
}
