// SPDX-License-Identifier: GPL-3.0-only
//! A soft blur for effects that need one: a bell curve of any width, on a picture that is made
//! smaller first where nobody can tell.

use crate::{Area, Input, Pass, grown};

/// Its deviation is this part of the radius: at the radius it ends.
const DEVIATION: f64 = 1.0 / 3.0;

/// How many times smaller the picture is made. What is left of the bell is wide enough for
/// its shape, and for the pixels not to show when it is made large again.
fn shrink(radius: [f64; 2]) -> u32 {
    small(radius, 4.0)
}

/// The same with a bell that is at least `least` pixels of the smaller picture wide.
fn small(radius: [f64; 2], least: f64) -> u32 {
    let wide = radius[0].min(radius[1]) * DEVIATION;
    let fits = [16, 8, 4, 2]
        .into_iter()
        .find(|s| wide >= least * f64::from(*s));
    fits.unwrap_or(1)
}

/// A pass that halves the picture, which is `size` times smaller then.
fn half(size: u32, from: Input) -> Pass {
    Pass {
        shrink: size,
        inputs: vec![from],
        ..Pass::new("fs_half")
    }
}

/// Blurs one picture by several radii.
#[derive(Debug, Default)]
pub struct Several {
    /// All passes so far, those of the effect as well.
    pub passes: Vec<Pass>,
    /// The picture made 2, 4, 8 and 16 times smaller, as far as it was needed.
    halves: Vec<Input>,
}

impl Several {
    /// The source blurred by a radius, to be read with `soft..`. It is made smaller sooner than
    /// for one blur alone: with a bell of one pixel the pixels still do not show.
    pub fn blurred(&mut self, radius: [f64; 2]) -> Input {
        if radius.iter().all(|r| *r <= 0.0) {
            return Input::Source;
        }
        let small = small(radius, 1.0);
        let steps = small.trailing_zeros() as usize;
        while self.halves.len() < steps {
            let from = self.halves.last().copied().unwrap_or(Input::Source);
            self.passes.push(half(2 << self.halves.len(), from));
            self.halves.push(Input::Pass(self.passes.len() - 1));
        }
        let from = steps
            .checked_sub(1)
            .map_or(Input::Source, |i| self.halves[i]);
        let (more, to) = bells(from, self.passes.len(), radius, small);
        self.passes.extend(more);
        to
    }
}

/// The steps that `fs_bell` makes, if they are so large that what lies between them has to be
/// brought together first: only along one axis is a blur so wide on a picture so large.
fn gap(wide: f64) -> Option<f64> {
    let gap = wide / 16.0;
    (gap > 1.5).then_some(gap.ceil())
}

/// The passes for an even blur of `long` pixels to either side along `dir`, which is one long.
pub fn line(dir: [f64; 2], long: f64) -> Vec<Pass> {
    let pass = |input, long: f64, gap: f64| Pass {
        inputs: vec![input],
        numbers: [dir[0] as f32, dir[1] as f32, long as f32, gap as f32],
        work: 2.0 * long / gap + 2.0,
        ..Pass::new("fs_line")
    };
    if long <= 32.0 {
        return vec![pass(Input::Source, long, 1.0)];
    }
    let gap = (2.0 * long).sqrt().max(2.0 * long / 90.0).ceil();
    vec![
        pass(Input::Source, gap / 2.0, 1.0),
        pass(Input::Pass(0), long, gap),
    ]
}

/// The passes that blur `input`, and what the last of them made. `made` is how many passes
/// the effect has before them. The result is to be read with `soft..`, for it may be smaller.
/// The radius is how far a pixel reaches across and down.
pub fn passes(input: Input, made: usize, radius: [f64; 2]) -> (Vec<Pass>, Input) {
    let mut all: Vec<Pass> = Vec::new();
    let mut from = input;
    if radius.iter().all(|r| *r <= 0.0) {
        return (all, from);
    }
    let small = shrink(radius);
    let mut size = 2;
    while size <= small {
        all.push(half(size, from));
        from = Input::Pass(made + all.len() - 1);
        size *= 2;
    }
    let (more, to) = bells(from, made + all.len(), radius, small);
    all.extend(more);
    (all, to)
}

/// The bells across and down on a picture that is `small` times smaller already.
fn bells(input: Input, made: usize, radius: [f64; 2], small: u32) -> (Vec<Pass>, Input) {
    let mut all: Vec<Pass> = Vec::new();
    let mut from = input;
    let mut add = |all: &mut Vec<Pass>, p: Pass| {
        all.push(Pass {
            inputs: vec![from],
            ..p
        });
        from = Input::Pass(made + all.len() - 1);
    };
    let s = f64::from(small);
    // Making it smaller and large again blurs a little too.
    let known = if small > 1 {
        (s * s - 1.0) / 12.0 + s * s / 3.0
    } else {
        0.0
    };
    for (dir, r) in [([1.0, 0.0], radius[0]), ([0.0, 1.0], radius[1])] {
        let wide = r.max(0.0) * DEVIATION;
        let mut wide = (wide * wide - known).max(0.0).sqrt() / s;
        // Whole pixels are read faster.
        let mut step = if wide <= 16.0 { 1.0 } else { 0.0 };
        if let Some(gap) = gap(wide) {
            let line = Pass {
                shrink: small,
                numbers: [dir[0], dir[1], (gap / 2.0) as f32, 1.0],
                work: gap + 2.0,
                ..Pass::new("fs_line")
            };
            add(&mut all, line);
            wide = (wide * wide - gap * gap / 12.0).sqrt();
            step = gap;
        }
        let bell = Pass {
            shrink: small,
            numbers: [dir[0], dir[1], wide as f32, step as f32],
            work: 2.0 * (6.0 * wide).min(96.0) + 1.0,
            ..Pass::new("fs_bell")
        };
        add(&mut all, bell);
    }
    (all, from)
}

/// What a picture that fills `area` fills when it is blurred, and what is needed of it for
/// `area`.
pub fn around(area: Area, radius: [f64; 2]) -> Area {
    // The filter that makes it large again reads two pixels farther.
    let small = f64::from(shrink(radius));
    let more = |r: f64| 3.0 * small + gap(r * DEVIATION / small).map_or(0.0, |g| g * small);
    grown(area, radius.map(|r| r.max(0.0) + more(r)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wide_blur_works_on_a_small_picture() {
        for (radius, small, passes_there) in
            [(0.0, 1, 0), (20.0, 1, 2), (24.0, 2, 3), (900.0, 16, 6)]
        {
            let (all, last) = passes(Input::Source, 1, [radius; 2]);
            assert_eq!(all.len(), passes_there, "{radius}");
            let Some(end) = all.last() else {
                assert_eq!(last, Input::Source);
                continue;
            };
            assert_eq!((end.shrink, last), (small, Input::Pass(passes_there)));
            assert_eq!(all[0].inputs, [Input::Source]);
            assert!(
                all[1..]
                    .iter()
                    .zip(1..)
                    .all(|(p, i)| p.inputs == [Input::Pass(i)])
            );
        }
    }
}
