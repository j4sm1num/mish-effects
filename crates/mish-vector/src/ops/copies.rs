// SPDX-License-Identifier: GPL-3.0-only
//! Copies of shapes, each further along than the one before, and shaking them.

use super::{Wander, count};
use kurbo::Affine;

/// More copies than this are not made.
pub const MAX_COPIES: usize = 10_000;

/// Copies of all that is above. Angles are in degrees, the scale in percent.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Repeater {
    pub copies: f64,
    /// How many steps along the first one is already.
    pub offset: f64,
    /// Each copy lies above the one before it instead of below.
    pub above: bool,
    /// What each step adds.
    pub anchor: [f64; 2],
    pub position: [f64; 2],
    pub scale: [f64; 2],
    pub rotation: f64,
    /// Of the first copy and of the last one, 0 to 1.
    pub start_opacity: f64,
    pub end_opacity: f64,
}

impl Repeater {
    pub fn count(&self) -> usize {
        count(self.copies, MAX_COPIES)
    }

    /// Where copy `i` is.
    pub fn affine(&self, i: usize) -> Affine {
        let k = self.offset + i as f64;
        let grown = self.scale.map(|s| power(s / 100.0, k));
        around(
            self.anchor,
            self.position.map(|v| v * k),
            grown,
            self.rotation * k,
        )
    }

    pub fn opacity(&self, i: usize) -> f64 {
        let last = self.count().saturating_sub(1).max(1);
        let t = i as f64 / last as f64;
        self.start_opacity + (self.end_opacity - self.start_opacity) * t
    }
}

/// Grow by `s` as often as `k` says. What is turned over by every step is so after an odd
/// number of them.
fn power(s: f64, k: f64) -> f64 {
    let size = s.abs().powf(k);
    let over = s < 0.0 && (k.round() as i64) % 2 != 0;
    if over { -size } else { size }
}

/// Scale and turn around `anchor`, then move. Nothing is moved by what is no number.
fn around(anchor: [f64; 2], position: [f64; 2], scale: [f64; 2], degrees: f64) -> Affine {
    let a = Affine::translate((position[0] + anchor[0], position[1] + anchor[1]))
        * Affine::rotate(degrees.to_radians())
        * Affine::scale_non_uniform(scale[0], scale[1])
        * Affine::translate((-anchor[0], -anchor[1]));
    // Copies that grow without end are out of sight long before that.
    let small = |v: &f64| v.is_finite() && v.abs() < 1e9;
    if a.as_coeffs().iter().all(small) {
        a
    } else {
        Affine::scale(0.0)
    }
}

/// Moves, turns and scales each copy about by itself: at most this far.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shake {
    pub anchor: [f64; 2],
    pub position: [f64; 2],
    /// Percent that are added or taken away.
    pub scale: [f64; 2],
    pub rotation: f64,
    pub wander: Wander,
}

impl Shake {
    /// How copy `i` is moved.
    pub fn affine(&self, i: usize) -> Affine {
        let w = |channel: u64, v: f64| self.wander.at(channel, i) * v;
        let position = [w(0, self.position[0]), w(1, self.position[1])];
        // One value for both sides, so that a scale that is the same for both stays so.
        let scale = self.scale.map(|v| (1.0 + w(2, v) / 100.0).max(0.0));
        around(self.anchor, position, scale, w(3, self.rotation))
    }
}
