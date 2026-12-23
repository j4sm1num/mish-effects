// SPDX-License-Identifier: GPL-3.0-only
//! Where the time of a frame goes: each layer drawn and waited for on its own.
//!
//! An engine that profiles waits for the graphics card after every layer, so it needs a
//! device to itself: on the window's device it would hold the window up.

use mish_core::Id;
use std::time::{Duration, Instant};

/// The time of one layer, with what it is made of: its source, masks, matte, and all that
/// a nested composition draws.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LayerTime {
    /// The layer of the profiled composition. The layers of a collapsed composition count
    /// as the layer that holds it.
    pub layer: Id,
    /// Preparation: reading and decoding footage, laying out text, the coverage of paths.
    pub cpu: Duration,
    /// Drawing, from handing the work over until it is done.
    pub gpu: Duration,
}

impl LayerTime {
    pub fn total(&self) -> Duration {
        self.cpu + self.gpu
    }
}

/// A frame taken apart.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Profile {
    /// Bottom layer first; a layer that draws nothing in this frame is not here.
    pub layers: Vec<LayerTime>,
    /// False if footage could not be read.
    pub complete: bool,
}

impl Profile {
    pub fn total(&self) -> Duration {
        self.layers.iter().map(LayerTime::total).sum()
    }

    pub fn of(&self, layer: Id) -> Option<LayerTime> {
        self.layers.iter().copied().find(|t| t.layer == layer)
    }

    fn add(&mut self, t: LayerTime) {
        match self.layers.iter_mut().find(|l| l.layer == t.layer) {
            Some(l) => {
                l.cpu += t.cpu;
                l.gpu += t.gpu;
            }
            None => self.layers.push(t),
        }
    }

    /// The middle of several frames, layer by layer: one frame alone may have been
    /// disturbed. Only layers of the first one.
    pub fn median(all: &[Profile]) -> Profile {
        let Some(first) = all.first() else {
            return Profile::default();
        };
        let layers = first.layers.iter().map(|l| {
            let mut v: Vec<LayerTime> = all.iter().filter_map(|p| p.of(l.layer)).collect();
            v.sort_by_key(LayerTime::total);
            v[v.len() / 2]
        });
        Profile {
            layers: layers.collect(),
            complete: all.iter().all(|p| p.complete),
        }
    }
}

/// The stopwatch of a render.
#[derive(Debug)]
pub(crate) struct Clock {
    pub profile: Profile,
    /// What handing over nothing and waiting for it takes; not the layer's fault.
    pub idle: Duration,
    start: Instant,
}

impl Clock {
    pub fn new(idle: Duration) -> Clock {
        Clock {
            profile: Profile::default(),
            idle,
            start: Instant::now(),
        }
    }

    /// The next layer begins now.
    pub fn restart(&mut self) {
        self.start = Instant::now();
    }

    /// A layer is recorded: `finish` hands it over and waits.
    pub fn lap(&mut self, layer: Id, finish: impl FnOnce()) {
        let cpu = self.start.elapsed();
        let handed = Instant::now();
        finish();
        self.profile.add(LayerTime {
            layer,
            cpu,
            gpu: handed.elapsed().saturating_sub(self.idle),
        });
        self.restart();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t(layer: u64, cpu: u64, gpu: u64) -> LayerTime {
        LayerTime {
            layer: Id(layer),
            cpu: Duration::from_millis(cpu),
            gpu: Duration::from_millis(gpu),
        }
    }

    #[test]
    fn parts_of_a_layer_add_up() {
        let mut p = Profile::default();
        for l in [t(1, 1, 2), t(2, 0, 5), t(1, 10, 20)] {
            p.add(l);
        }
        assert_eq!(p.layers, [t(1, 11, 22), t(2, 0, 5)]);
        assert_eq!(p.total(), Duration::from_millis(38));
    }

    #[test]
    fn the_median_ignores_a_disturbed_frame() {
        let frame = |ms| Profile {
            layers: vec![t(1, 0, ms)],
            complete: true,
        };
        let mut all = [frame(4), frame(90), frame(5)];
        assert_eq!(Profile::median(&all), frame(5));
        // A layer that ended before the other frames has what the first one says.
        all[0].layers.push(t(2, 1, 1));
        assert_eq!(Profile::median(&all).of(Id(2)), Some(t(2, 1, 1)));
        assert_eq!(Profile::median(&[]), Profile::default());
    }
}
