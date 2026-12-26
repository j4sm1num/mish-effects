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
fn gap(wide: f64) -> Option<Vec<f64>> {
    let gap = wide / 16.0;
    (gap > 1.5).then(|| steps(gap))
}

/// One pass of `fs_line`: even over `long` pixels to either side, in steps of `gap`.
fn stroke(input: Input, dir: [f64; 2], long: f64, gap: f64, small: u32) -> Pass {
    Pass {
        inputs: vec![input],
        shrink: small,
        numbers: [dir[0] as f32, dir[1] as f32, long as f32, gap as f32],
        work: 2.0 * long / gap + 2.0,
        ..Pass::new("fs_line")
    }
}

/// The passes for an even blur of `long` pixels to either side along `dir`, which is one long.
pub fn line(dir: [f64; 2], long: f64) -> Vec<Pass> {
    if long <= 32.0 {
        return vec![stroke(Input::Source, dir, long, 1.0, 1)];
    }
    let steps = steps((2.0 * long).sqrt().max(2.0 * long / 90.0));
    let (mut all, close) = together(Input::Source, 0, dir, &steps, 1);
    all.push(stroke(close, dir, long, steps[steps.len() - 1], 1));
    all
}

/// Steps that grow up to about `gap` pixels, each a whole number of times as long as the one
/// before, so that they meet without a seam. The first is short enough to be looked at pixel by
/// pixel, and none has more than a hundred of the ones before in it.
fn steps(gap: f64) -> Vec<f64> {
    if gap <= 90.0 {
        return vec![gap.ceil()];
    }
    let mut all = steps(gap.sqrt().max(gap / 90.0));
    let last = all[all.len() - 1];
    all.push((gap / last).ceil() * last);
    all
}

/// The passes that bring together what lies between the last of `steps`, on a picture that is
/// `small` times smaller and in its pixels. `made` is how many passes there are before. A layer can be drawn very much wider than it is: however long the steps are, no pass
/// reads a pixel more than about a hundred times.
fn together(
    input: Input,
    made: usize,
    dir: [f64; 2],
    steps: &[f64],
    small: u32,
) -> (Vec<Pass>, Input) {
    let (mut all, mut from, mut before) = (Vec::new(), input, 1.0);
    for &step in steps {
        all.push(stroke(from, dir, step / 2.0, before, small));
        from = Input::Pass(made + all.len() - 1);
        before = step;
    }
    (all, from)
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
        if let Some(steps) = gap(wide) {
            let gap = steps[steps.len() - 1];
            let (more, last) = together(from, made + all.len(), dir.map(f64::from), &steps, small);
            all.extend(more);
            from = last;
            wide = (wide * wide - gap * gap / 12.0).sqrt();
            step = gap;
        }
        let bell = Pass {
            inputs: vec![from],
            shrink: small,
            numbers: [dir[0], dir[1], wide as f32, step as f32],
            work: 2.0 * (6.0 * wide).min(96.0) + 1.0,
            ..Pass::new("fs_bell")
        };
        all.push(bell);
        from = Input::Pass(made + all.len() - 1);
    }
    (all, from)
}

/// What a picture that fills `area` fills when it is blurred, and what is needed of it for
/// `area`.
pub fn around(area: Area, radius: [f64; 2]) -> Area {
    // The filter that makes it large again reads two pixels farther.
    let small = f64::from(shrink(radius));
    let more =
        |r: f64| 3.0 * small + gap(r * DEVIATION / small).map_or(0.0, |g| g[g.len() - 1] * small);
    grown(area, radius.map(|r| r.max(0.0) + more(r)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `fs_line` makes of a row of pixels.
    fn run(row: &[f64], p: &Pass) -> Vec<f64> {
        let (gap, r) = (p.numbers[3] as i64, f64::from(p.numbers[2] / p.numbers[3]));
        let n = r.ceil() as i64;
        let all: Vec<(i64, f64)> = (-n..=n)
            .map(|i| (i * gap, (r + 0.5 - i.abs() as f64).clamp(0.0, 1.0)))
            .collect();
        let sum: f64 = all.iter().map(|(_, w)| w).sum();
        let at = |i: i64| usize::try_from(i).ok().and_then(|i| row.get(i)).copied();
        let of = |x: i64| {
            all.iter()
                .map(|(d, w)| at(x + d).unwrap_or(0.0) * w)
                .sum::<f64>()
        };
        (0..row.len() as i64).map(|x| of(x) / sum).collect()
    }

    /// A point becomes an even line of its length, by however many passes.
    #[test]
    fn a_long_line_is_even_and_as_long_as_it_should_be() {
        let mut lengths = vec![(20.0, 1), (300.0, 2), (4000.0, 2), (20_000.0, 3)];
        lengths.extend((0..12).map(|i| (4100.0 + 977.0 * f64::from(i), 3)));
        for (long, passes) in lengths {
            let all = line([1.0, 0.0], long);
            assert_eq!(all.len(), passes, "{long}");
            let far = long as usize * 2;
            let mut row = vec![0.0; 2 * far + 1];
            row[far] = 1.0;
            for (i, p) in all.iter().enumerate() {
                let input = i.checked_sub(1).map_or(Input::Source, Input::Pass);
                assert_eq!(p.inputs, [input]);
                assert!(p.work <= 100.0, "{long}: {}", p.work);
                row = run(&row, p);
            }
            let whole: f64 = row.iter().sum();
            assert!((whole - 1.0).abs() < 1e-6, "{long}: {whole}");
            // Within its ends it is even, up to a step of the last pass, and beyond is nothing.
            let edge = f64::from(all[passes - 1].numbers[3]) + 2.0;
            for (i, v) in row.iter().enumerate() {
                let x = (i as f64 - far as f64).abs();
                let even = v * (2.0 * long);
                if x < long - edge {
                    assert!((even - 1.0).abs() < 0.06, "{long} at {x}: {even}");
                } else if x > long + edge {
                    assert_eq!(*v, 0.0, "{long} at {x}");
                }
            }
        }
    }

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
