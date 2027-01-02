// SPDX-License-Identifier: GPL-3.0-only
//! What happens on the thread that renders.

use super::item::path_of;
use super::{Item, Msg};
use mish_core::Project;
use mish_export::{ExportError, Go, How, Output, Report};
use std::sync::mpsc::Sender;
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// What is asked of the thread that renders.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Want {
    Run,
    Wait,
    Stop,
    /// The window closes: all stays as it is, to go on in the next one.
    Leave,
}

#[derive(Debug)]
pub(super) struct Gate(Mutex<Want>, Condvar);

impl Gate {
    pub(super) fn new() -> Gate {
        Gate(Mutex::new(Want::Run), Condvar::new())
    }

    pub(super) fn want(&self) -> Want {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn set(&self, w: Want) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = w;
        self.1.notify_all();
    }

    /// What to do next, and how long it took until that was known.
    pub(super) fn pass(&self) -> (Go, Duration) {
        let mut w = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let mut waited = Duration::ZERO;
        if *w == Want::Wait {
            let start = Instant::now();
            while *w == Want::Wait {
                w = self.1.wait(w).unwrap_or_else(PoisonError::into_inner);
            }
            waited = start.elapsed();
        }
        let go = match *w {
            Want::Run | Want::Wait => Go::On,
            Want::Stop => Go::Stop,
            Want::Leave => Go::Leave,
        };
        (go, waited)
    }
}

/// How fast a render is.
struct Pace {
    start: Instant,
    /// Frames that were done before it began.
    first: Option<i64>,
    waited: Duration,
}

impl Pace {
    fn left(&mut self, done: i64, total: i64) -> Option<Duration> {
        let first = *self.first.get_or_insert(done);
        let (made, more) = (done - first, total - done);
        let took = self.start.elapsed().saturating_sub(self.waited);
        // The first frames say little: shaders are made and footage is opened.
        if made < 3 || more <= 0 || took < Duration::from_secs(1) {
            return None;
        }
        Some(took.mul_f64(more as f64 / made as f64))
    }
}

pub(super) fn render(
    engine: &mut mish_render::Engine,
    project: &Project,
    job: &Item,
    tx: &Sender<Msg>,
    ctx: &egui::Context,
    gate: &Gate,
) -> Result<Vec<Report>, ExportError> {
    let files: Vec<Output> = (job.files.iter())
        .map(|f| Output {
            out: path_of(f),
            kind: f.preset.0,
            audio: None,
            transparent: Some(f.transparent),
        })
        .collect();
    for dir in files.iter().filter_map(|f| f.out.parent()) {
        let _ = std::fs::create_dir_all(dir);
    }
    let how = How {
        from: job.range[0],
        to: job.range[1],
        hardware: true,
        allow_missing: job.allow_missing,
    };
    let mut pace = Pace {
        start: Instant::now(),
        first: None,
        waited: Duration::ZERO,
    };
    let mut progress = |done: i64, total: i64| {
        let left = pace.left(done, total);
        let _ = tx.send(Msg::Progress {
            id: job.id,
            done,
            total,
            left,
        });
        ctx.request_repaint();
        let (go, waited) = gate.pass();
        pace.waited += waited;
        go
    };
    mish_export::export_all(engine, project, job.comp, &files, &how, &mut progress)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rest_is_reckoned_from_what_this_run_has_drawn() {
        let mut p = Pace {
            start: Instant::now() - Duration::from_secs(70),
            first: None,
            waited: Duration::ZERO,
        };
        // Of an earlier run.
        assert_eq!(p.left(100, 400), None);
        p.waited = Duration::from_secs(50);
        assert_eq!(p.left(102, 400), None, "too early to tell");
        // Twenty frames in twenty seconds, and the pause does not count.
        let left = p.left(120, 400).expect("told").as_secs_f64();
        assert!((left - 280.0).abs() < 5.0, "{left}");
        assert_eq!(p.left(400, 400), None);
    }

    #[test]
    fn a_gate_holds_until_it_is_told() {
        // On a busy computer the thread may come to the gate late, or only once it is open: then
        // it is held for longer.
        let held = [60, 300, 1500, 6000].map(Duration::from_millis);
        let counted = held.into_iter().any(|held| {
            let g = Gate::new();
            assert_eq!(g.pass(), (Go::On, Duration::ZERO));
            g.set(Want::Wait);
            std::thread::scope(|s| {
                let t = s.spawn(|| g.pass());
                std::thread::sleep(held);
                assert!(!t.is_finished());
                g.set(Want::Leave);
                let (go, waited) = t.join().expect("ends");
                assert_eq!(go, Go::Leave);
                waited > held / 3
            })
        });
        assert!(counted, "the time at the gate is not counted");
    }
}
