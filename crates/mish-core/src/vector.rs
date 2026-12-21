// SPDX-License-Identifier: GPL-3.0-only
//! Removing elements from the model's persistent vectors.

use imbl::Vector;

/// Keep the elements `f` accepts, in order.
///
/// Used instead of `Vector::retain`: in imbl 7.1.0 that one can drop the wrong element
/// once a vector is longer than a chunk (64) and shares its nodes with a clone, as every
/// vector here does with the undo history.
// HACK: around imbl 7.1.0. Once a fixed version is out, call `Vector::retain` again, drop
// this and the entry in clippy.toml, and keep the tests.
// TODO: report the fault to imbl; `moving_layers_keeps_the_order_whole` has a failing chain.
pub fn retain<A: Clone>(v: &mut Vector<A>, mut f: impl FnMut(&A) -> bool) {
    if v.iter().all(&mut f) {
        return;
    }
    *v = v.iter().filter(|a| f(a)).cloned().collect();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testgen::Rng;

    /// The operations the model uses, against a plain `Vec`, with clones held as the
    /// undo history holds them.
    #[test]
    fn vectors_match_a_plain_vec() {
        for seed in 0..60 {
            let mut rng = Rng::new(seed);
            let mut v: Vector<u64> = Vector::new();
            let mut model: Vec<u64> = Vec::new();
            let mut held = Vec::new();
            for step in 0..1500u64 {
                let n = model.len();
                match rng.below(10) {
                    0..=4 => {
                        let i = rng.below(n + 1);
                        v.insert(i, step);
                        model.insert(i, step);
                    }
                    5 if n > 0 => {
                        let i = rng.below(n);
                        assert_eq!(v.remove(i), model.remove(i));
                    }
                    6 if n > 0 => {
                        let i = rng.below(n);
                        v.set(i, step);
                        model[i] = step;
                    }
                    7 if n > 0 => {
                        let gone = model[rng.below(n)];
                        retain(&mut v, |x| *x != gone);
                        model.retain(|x| *x != gone);
                    }
                    8 => {
                        v.iter_mut().for_each(|x| *x += 10_000);
                        model.iter_mut().for_each(|x| *x += 10_000);
                    }
                    _ => {
                        if held.len() > 8 {
                            held.remove(0);
                        }
                        held.push((v.clone(), model.clone()));
                    }
                }
                assert!(v.iter().eq(model.iter()), "seed {seed}, step {step}");
            }
            for (v, model) in &held {
                assert!(v.iter().eq(model.iter()), "seed {seed}: a clone changed");
            }
        }
    }
}
