// SPDX-License-Identifier: GPL-3.0-only
//! The line along the top of the timeline's ruler: bright over the frames that are in
//! memory and play at once, dim over those on disk.
//!
//! A frame is kept under a hash of all it shows, so the hash of every frame of the
//! composition is worked out, on a thread of its own, whenever the project or the way it
//! is viewed changes.

use crate::theme::Palette;
use crate::viewer::{self, FrameKey};
use crate::worker::Worker;
use egui::{CornerRadius, Painter, Rect, pos2};
use mish_core::{Id, Project};
use mish_render::{Frames, Place, Stamps};
use std::ops::Range;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

/// How long the project has to stay as it is before the hashes are worked out.
const QUIET: Duration = Duration::from_millis(120);
/// How often what is ready is shown.
const REPORT: Duration = Duration::from_millis(150);

/// Frames next to each other that are kept in the same place.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    pub frames: Range<i64>,
    pub place: Place,
}

struct Question {
    /// Of any frame of the composition.
    of: FrameKey,
    project: Project,
    frames: i64,
}

struct Answer {
    of: FrameKey,
    keys: Vec<Option<u64>>,
}

pub struct CacheBar {
    questions: Option<Sender<Question>>,
    answers: Receiver<Answer>,
    frames: Arc<Frames>,
    asked: Option<FrameKey>,
    keys: Vec<Option<u64>>,
    /// The state of the cache the marks were made from.
    seen: Option<u64>,
    marks: Vec<Mark>,
    _thread: Option<Worker>,
}

impl CacheBar {
    pub fn new(ctx: egui::Context, frames: Arc<Frames>, stamps: Arc<Stamps>) -> CacheBar {
        let (questions, rx) = mpsc::channel();
        let (tx, answers) = mpsc::channel();
        let thread = Worker::spawn("mish-cache-bar", move || work(&rx, &tx, &stamps, &ctx));
        CacheBar {
            questions: Some(questions),
            answers,
            frames,
            asked: None,
            keys: Vec::new(),
            seen: None,
            marks: Vec::new(),
            _thread: thread.ok(),
        }
    }

    /// The composition and the way it is viewed now.
    pub fn ask(&mut self, project: &Project, key: FrameKey) {
        let of = FrameKey { frame: 0, ..key };
        if self.asked == Some(of) {
            return;
        }
        self.asked = Some(of);
        // What was kept shows something else now, until the hashes say otherwise.
        self.keys.clear();
        self.seen = None;
        let frames = project
            .comp(key.comp)
            .map_or(0, |c| c.settings.duration_frames());
        if let Some(q) = &self.questions {
            let _ = q.send(Question {
                of,
                project: project.clone(),
                frames,
            });
        }
    }

    /// Take what the thread found and look up what is kept.
    pub fn poll(&mut self) {
        for a in self.answers.try_iter() {
            if self.asked == Some(a.of) {
                self.keys = a.keys;
                self.seen = None;
            }
        }
        let now = self.frames.changes();
        if self.seen != Some(now) {
            self.seen = Some(now);
            self.marks = marks(&self.frames.places(&self.keys));
        }
    }

    /// The marks of a composition; none if it is not the one viewed.
    pub fn marks(&self, comp: Id) -> &[Mark] {
        match self.asked {
            Some(k) if k.comp == comp => &self.marks,
            _ => &[],
        }
    }
}

impl Drop for CacheBar {
    fn drop(&mut self) {
        self.questions = None;
    }
}

fn marks(places: &[Option<Place>]) -> Vec<Mark> {
    let mut out: Vec<Mark> = Vec::new();
    for (i, place) in (0i64..).zip(places) {
        let Some(place) = *place else { continue };
        match out.last_mut() {
            Some(m) if m.place == place && m.frames.end == i => m.frames.end = i + 1,
            _ => out.push(Mark {
                frames: i..i + 1,
                place,
            }),
        }
    }
    out
}

fn work(rx: &Receiver<Question>, tx: &Sender<Answer>, stamps: &Stamps, ctx: &egui::Context) {
    let color = mish_color::Ocio::new();
    let mut next = rx.recv().ok();
    while let Some(q) = next.take() {
        // While a value is dragged the question changes with every frame.
        if let Ok(newer) = rx.recv_timeout(QUIET) {
            next = Some(newer);
            continue;
        }
        next = answer(&q, rx, tx, &color, stamps, ctx).or_else(|| rx.recv().ok());
    }
}

/// A newer question, if one came before the end.
fn answer(
    q: &Question,
    rx: &Receiver<Question>,
    tx: &Sender<Answer>,
    color: &mish_color::Ocio,
    stamps: &Stamps,
    ctx: &egui::Context,
) -> Option<Question> {
    let out = viewer::output_of(&q.project, &q.of, color).ok()?;
    let mut keys = Vec::new();
    let mut told = Instant::now();
    for frame in 0..q.frames {
        if let Ok(newer) = rx.try_recv() {
            return Some(newer);
        }
        let plan = viewer::plan_of(&q.project, &FrameKey { frame, ..q.of });
        keys.push(
            plan.ok()
                .and_then(|p| mish_render::frame_key(&q.project, &p, &out, stamps)),
        );
        if told.elapsed() >= REPORT || frame + 1 == q.frames {
            told = Instant::now();
            let keys = keys.clone();
            let _ = tx.send(Answer { of: q.of, keys });
            ctx.request_repaint();
        }
    }
    None
}

/// Draw the marks along the top of the ruler. `x_of` gives the place of a frame's start.
pub fn paint(
    marks: &[Mark],
    painter: &Painter,
    ruler: Rect,
    p: &Palette,
    x_of: impl Fn(f64) -> f32,
) {
    for m in marks {
        let (a, b) = (x_of(m.frames.start as f64), x_of(m.frames.end as f64));
        if b < ruler.left() || a > ruler.right() {
            continue;
        }
        let r = Rect::from_min_max(pos2(a, ruler.top()), pos2(b, ruler.top() + 2.0));
        let c = match m.place {
            Place::Memory => p.accent,
            Place::Disk => p.accent.gamma_multiply(0.4),
        };
        painter.rect_filled(r, CornerRadius::ZERO, c);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_side_by_side_make_one_mark() {
        let (m, d) = (Some(Place::Memory), Some(Place::Disk));
        let got = marks(&[m, m, d, None, d, d, m]);
        let want = [
            (0..2, Place::Memory),
            (2..3, Place::Disk),
            (4..6, Place::Disk),
            (6..7, Place::Memory),
        ];
        assert_eq!(got, want.map(|(frames, place)| Mark { frames, place }));
        assert!(marks(&[]).is_empty());
    }
}
