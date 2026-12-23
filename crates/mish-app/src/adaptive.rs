// SPDX-License-Identifier: GPL-3.0-only
//! A lower resolution while something is dragged, if frames take too long to follow the
//! hand; the full one again as soon as the button is let go.

use mish_core::Id;
use std::collections::VecDeque;

/// A frame that is seen later than this lags behind the hand: 33 ms, and what the screen
/// adds before the end of a frame is noticed.
const LAGS: f64 = 40.0;
/// Never coarser than an eighth.
const COARSEST: u32 = 8;
/// Frames the estimate is made from; one alone may have had shaders to build.
const RECENT: usize = 3;

/// What a drag changes: the composition, the project's revision and the current frame.
pub type Point = (Id, u64, i64);

#[derive(Debug, Default)]
pub struct Adaptive {
    /// What was there when the button went down.
    held: Option<Point>,
    /// Something has changed since.
    dragging: bool,
    factor: u32,
    /// Frames in a row that lagged at the resolution of now.
    late: u32,
    /// How long the last frames would have taken at full resolution, and of what.
    recent: VecDeque<f64>,
    of: Option<Id>,
}

/// Pixels grow with the square of the side.
fn area(downsample: u32) -> f64 {
    f64::from(downsample).powi(2)
}

impl Adaptive {
    pub fn is_dragging(&self) -> bool {
        self.dragging
    }

    /// The resolution to render at, where `base` is the one without dragging.
    pub fn resolution(&mut self, down: bool, now: Point, base: u32) -> u32 {
        if self.of != Some(now.0) {
            self.of = Some(now.0);
            self.recent.clear();
        }
        if !down {
            self.held = None;
            self.dragging = false;
            return base;
        }
        let held = *self.held.get_or_insert(now);
        if !self.dragging && held != now {
            self.dragging = true;
            self.late = 0;
            self.factor = self.guess(base);
        }
        if self.dragging {
            (base * self.factor).min(COARSEST.max(base))
        } else {
            base
        }
    }

    fn guess(&self, base: u32) -> u32 {
        let mut v: Vec<f64> = self.recent.iter().copied().collect();
        v.sort_by(f64::total_cmp);
        let Some(full) = v.get(v.len().saturating_sub(1) / 2) else {
            return 1;
        };
        let mut f = 1;
        while base * f < COARSEST && full / area(base * f) > LAGS {
            f *= 2;
        }
        f
    }

    /// A frame was drawn at `downsample` in `ms`.
    pub fn drawn(&mut self, ms: f64, downsample: u32, base: u32) {
        // A coarse frame says little about a full one: what it waits for besides drawing
        // would be counted many times over.
        if downsample == base {
            self.recent.push_back(ms * area(downsample));
            if self.recent.len() > RECENT {
                self.recent.pop_front();
            }
        }
        if !self.dragging || downsample != base * self.factor {
            return;
        }
        self.late = if ms > LAGS { self.late + 1 } else { 0 };
        // Not finer again before the end: the picture would flicker.
        if self.late >= 2 && base * self.factor < COARSEST {
            self.factor *= 2;
            self.late = 0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const C: Id = Id(1);

    /// The composition is on screen, and nothing is held.
    fn started() -> Adaptive {
        let mut a = Adaptive::default();
        a.resolution(false, (C, 0, 0), 1);
        a
    }

    #[test]
    fn quick_frames_stay_sharp() {
        let mut a = started();
        a.drawn(12.0, 1, 1);
        assert_eq!(a.resolution(true, (C, 1, 0), 1), 1);
        assert_eq!(a.resolution(true, (C, 2, 0), 1), 1);
        assert!(a.is_dragging());
    }

    #[test]
    fn slow_frames_are_coarser_only_while_dragging() {
        let mut a = started();
        assert_eq!(a.resolution(false, (C, 1, 0), 1), 1);
        for _ in 0..3 {
            a.drawn(130.0, 1, 1);
        }
        // A press alone changes nothing.
        assert_eq!(a.resolution(true, (C, 1, 0), 1), 1);
        assert_eq!(a.resolution(true, (C, 2, 0), 1), 2);
        // Moving through time is dragging as well.
        assert_eq!(a.resolution(false, (C, 2, 0), 1), 1);
        assert_eq!(a.resolution(true, (C, 2, 0), 1), 1);
        assert_eq!(a.resolution(true, (C, 2, 5), 1), 2);
        assert_eq!(a.resolution(false, (C, 2, 5), 1), 1);
        assert!(!a.is_dragging());
    }

    #[test]
    fn it_goes_down_step_by_step_and_not_below_an_eighth() {
        let mut a = started();
        a.resolution(true, (C, 1, 0), 2);
        assert_eq!(a.resolution(true, (C, 2, 0), 2), 2);
        // One late frame may be an accident.
        a.drawn(90.0, 2, 2);
        assert_eq!(a.resolution(true, (C, 3, 0), 2), 2);
        a.drawn(90.0, 2, 2);
        assert_eq!(a.resolution(true, (C, 4, 0), 2), 4);
        for _ in 0..9 {
            let d = a.resolution(true, (C, 5, 0), 2);
            a.drawn(90.0, d, 2);
        }
        assert_eq!(a.resolution(true, (C, 6, 0), 2), 8);
    }

    #[test]
    fn coarse_frames_do_not_make_the_next_drag_coarser() {
        let mut a = started();
        a.drawn(100.0, 1, 1);
        for revision in 1..9 {
            let d = a.resolution(true, (C, revision, 0), 1);
            assert_eq!(d, if revision == 1 { 1 } else { 2 });
            if d > 1 {
                a.drawn(30.0, d, 1);
            }
        }
        a.resolution(false, (C, 9, 0), 1);
        a.resolution(true, (C, 9, 0), 1);
        assert_eq!(a.resolution(true, (C, 10, 0), 1), 2);
    }

    #[test]
    fn one_slow_frame_does_not_decide() {
        let mut a = started();
        for ms in [900.0, 10.0, 11.0] {
            a.drawn(ms, 1, 1);
        }
        a.resolution(true, (C, 1, 0), 1);
        assert_eq!(a.resolution(true, (C, 2, 0), 1), 1);
    }
}
