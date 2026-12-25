// SPDX-License-Identifier: GPL-3.0-only
//! Exact coverage: for every pixel the area of it that lies inside a path.
//!
//! The curves become lines that are nowhere further than [`FLATNESS`] from them. Each row of
//! pixels falls into clusters of lines that have nothing between them, and each is cut into
//! bands at every end and every crossing of its lines. Inside a band the lines keep their
//! order, so what is inside follows from the winding numbers, and its area from the lines that
//! bound it. Paths that cross or cover themselves come out right, which adding up signed areas
//! alone does not give.

use kurbo::{Affine, BezPath, PathEl, Point};
use mish_core::drawing::FillRule;
use std::ops::Range;
use std::sync::Mutex;

/// How far a line may be from the curve it stands for, in pixels. Another machine may cut a
/// curve elsewhere, so this has to be well within what a pixel may be off, 1/1024.
pub const FLATNESS: f64 = 0.0002;

/// Larger areas than this many pixels are shared among threads, and paths of more parts.
const SHARE: usize = 1 << 19;
const SHARE_PARTS: usize = 1 << 10;

/// So many crossings are looked up in a band; what is left of it is cut into as many slices.
const MOST: usize = 64;

/// A line that goes through more rows than this is looked up by each of them.
const TALL: i64 = 16;

/// A path that takes part in an area, with its own winding rule.
#[derive(Clone, Copy, Debug)]
pub struct Part<'a> {
    pub path: &'a BezPath,
    pub rule: FillRule,
}

/// How much of each pixel is covered, 0 to 1, row by row from the top.
#[derive(Clone, Debug, PartialEq)]
pub struct Coverage {
    /// The pixel its first one is.
    pub x: i32,
    pub y: i32,
    pub width: usize,
    pub height: usize,
    pub data: Vec<f32>,
}

/// A line going down, from `a` to `b`, and how it counts in the winding number. A level one
/// does not count, but what is above it may be another area than what is below.
#[derive(Clone, Copy, Debug)]
struct Line {
    a: Point,
    b: Point,
    winding: i32,
    part: usize,
}

impl Line {
    fn x_at(&self, y: f64) -> f64 {
        let t = (y - self.a.y) / (self.b.y - self.a.y);
        self.a.x + (self.b.x - self.a.x) * t.clamp(0.0, 1.0)
    }

    fn is_level(&self) -> bool {
        self.a.y == self.b.y
    }

    /// How far to the left and to the right it goes between two heights. An end in there is
    /// where it is to the last bit, so that the line that goes on from it touches this one.
    fn reach(&self, top: f64, bottom: f64) -> (f64, f64) {
        let from = if self.a.y >= top {
            self.a.x
        } else {
            self.x_at(top)
        };
        let to = if self.b.y <= bottom {
            self.b.x
        } else {
            self.x_at(bottom)
        };
        (from.min(to), from.max(to))
    }
}

/// The coverage of the area where `inside` holds, given whether a place is inside each of
/// the `parts`. `to_px` takes the paths into pixels; of those only the ones in `clip` count
/// (left, top, right and bottom). None if it is empty.
///
/// `inside` has to be false outside of all parts: the rest is not looked at.
pub fn coverage(
    parts: &[Part<'_>],
    to_px: Affine,
    clip: [i32; 4],
    inside: impl Fn(&[bool]) -> bool + Sync,
) -> Option<Coverage> {
    let mut paths = Vec::new();
    for p in parts {
        let path = to_px * p.path;
        // None if it is not made of numbers.
        paths.push(path.is_finite().then_some(path)?);
    }
    let many = paths.iter().map(|p| p.elements().len()).sum::<usize>() > SHARE_PARTS;
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    let near = |v: f64, lo: i32, hi: i32| v.clamp(f64::from(lo), f64::from(hi)) as i32;
    // The rows there can be anything in.
    let boxes = paths.iter().map(|p| p.control_box());
    let all = boxes.reduce(|a, b| a.union(b))?;
    let rows = [
        near(all.y0.floor(), clip[1], clip[3]),
        near(all.y1.ceil(), clip[1], clip[3]),
    ];
    let pieces = pieces(&paths, if many { threads * 2 } else { 1 });
    let sorted: Vec<Sorted> = side_by_side(pieces, if many { threads } else { 1 }, |piece| {
        Sorted::new(&paths, &piece, rows)
    });
    let bound = |i: usize, f: fn(f64, f64) -> f64, none: f64| {
        sorted.iter().map(|s| s.bounds[i]).fold(none, f)
    };
    let left = bound(0, f64::min, f64::INFINITY);
    let top = bound(1, f64::min, f64::INFINITY);
    let right = bound(2, f64::max, f64::NEG_INFINITY);
    let bottom = bound(3, f64::max, f64::NEG_INFINITY);
    let (x0, x1) = (
        near(left.floor(), clip[0], clip[2]),
        near(right.ceil(), clip[0], clip[2]),
    );
    // A point on a curve can be out of the box around it by the last bit of its number.
    let (y0, y1) = (
        near(top.floor(), rows[0], rows[1]),
        near(bottom.ceil(), rows[0], rows[1]),
    );
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let (width, height) = ((x1 - x0) as usize, (y1 - y0) as usize);
    let rules: Vec<FillRule> = parts.iter().map(|p| p.rule).collect();
    let mut data = vec![0f32; width * height];
    let share = many || width * height > SHARE;
    // In more pieces than there are threads: some rows have far more in them than others.
    let some = if share {
        height.div_ceil(threads * 4)
    } else {
        height
    };
    let pieces = data.chunks_mut(some * width).enumerate().collect();
    side_by_side(pieces, if share { threads } else { 1 }, |(i, out)| {
        let mut row = Row::new(&rules, x0, width);
        for (j, out) in out.chunks_exact_mut(width).enumerate() {
            let y = y0 + (i * some + j) as i32;
            row.draw(
                sorted.iter().flat_map(|s| s.row(y)),
                f64::from(y),
                &inside,
                out,
            );
        }
    });
    Some(Coverage {
        x: x0,
        y: y0,
        width,
        height,
        data,
    })
}

/// What `work` makes of each of the `tasks`, in their order, by so many threads.
fn side_by_side<T: Send, R: Send>(
    tasks: Vec<T>,
    threads: usize,
    work: impl Fn(T) -> R + Sync,
) -> Vec<R> {
    if threads <= 1 || tasks.len() <= 1 {
        return tasks.into_iter().map(work).collect();
    }
    let n = threads.min(tasks.len());
    let tasks = Mutex::new(tasks.into_iter().enumerate());
    let run = || {
        let mut done = Vec::new();
        loop {
            // Nothing panics while it is locked.
            let task = tasks.lock().ok().and_then(|mut t| t.next());
            let Some((i, task)) = task else { return done };
            done.push((i, work(task)));
        }
    };
    let mut all: Vec<(usize, R)> = std::thread::scope(|s| {
        let threads: Vec<_> = (0..n).map(|_| s.spawn(run)).collect();
        let each = threads.into_iter().flat_map(|t| match t.join() {
            Ok(done) => done,
            Err(panic) => std::panic::resume_unwind(panic),
        });
        each.collect()
    });
    all.sort_unstable_by_key(|(i, _)| *i);
    all.into_iter().map(|(_, r)| r).collect()
}

/// Some of the closed shapes of the paths: which path, and which of its elements.
type Piece = Vec<(usize, Range<usize>)>;

/// All of the paths in about `n` pieces of the same size.
fn pieces(paths: &[BezPath], n: usize) -> Vec<Piece> {
    let all: usize = paths.iter().map(|p| p.elements().len()).sum();
    let enough = all.div_ceil(n.max(1)).max(1);
    let (mut out, mut last, mut size) = (Vec::new(), Vec::new(), 0);
    for (i, p) in paths.iter().enumerate() {
        let els = p.elements();
        let mut from = 0;
        for to in 1..=els.len() {
            let ends = to == els.len() || matches!(els[to], PathEl::MoveTo(_));
            if ends && (size + to - from >= enough || to == els.len()) {
                last.push((i, from..to));
                size += to - from;
                from = to;
            }
            if size >= enough {
                out.push(std::mem::take(&mut last));
                size = 0;
            }
        }
    }
    out.push(last);
    out
}

/// The lines of a piece by the rows of pixels they go through.
struct Sorted {
    /// The first row there is.
    first: i32,
    /// Where the lines of each row begin; one more than there are rows.
    starts: Vec<usize>,
    lines: Vec<Line>,
    tall: Vec<Line>,
    /// Left, top, right and bottom of all that are not level.
    bounds: [f64; 4],
}

impl Sorted {
    fn new(paths: &[BezPath], piece: &Piece, [first, end]: [i32; 2]) -> Sorted {
        let mut all = Vec::new();
        for (part, elements) in piece {
            flatten(&paths[*part], elements.clone(), *part, &mut all);
        }
        let mut bounds = [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ];
        for l in all.iter().filter(|l| !l.is_level()) {
            bounds[0] = bounds[0].min(l.a.x.min(l.b.x));
            bounds[1] = bounds[1].min(l.a.y);
            bounds[2] = bounds[2].max(l.a.x.max(l.b.x));
            bounds[3] = bounds[3].max(l.b.y);
        }
        // The rows that a line goes through, none if it only touches them.
        let through = |l: &Line| {
            let from = l.a.y.floor().max(f64::from(first)) as i64;
            let to = l.b.y.ceil().min(f64::from(end)) as i64;
            from - i64::from(first)..to - i64::from(first)
        };
        let rows = (end - first).max(0) as usize;
        let mut starts = vec![0; rows + 1];
        let mut tall = Vec::new();
        for l in &all {
            let r = through(l);
            if r.end - r.start > TALL {
                tall.push(*l);
            } else {
                r.for_each(|y| starts[y as usize + 1] += 1);
            }
        }
        for y in 0..rows {
            starts[y + 1] += starts[y];
        }
        let mut next = starts.clone();
        let nothing = Line {
            a: Point::ZERO,
            b: Point::ZERO,
            winding: 0,
            part: 0,
        };
        let mut lines = vec![nothing; starts[rows]];
        for l in &all {
            let r = through(l);
            if r.end - r.start <= TALL {
                for y in r {
                    lines[next[y as usize]] = *l;
                    next[y as usize] += 1;
                }
            }
        }
        Sorted {
            first,
            starts,
            lines,
            tall,
            bounds,
        }
    }

    /// All lines that go through a row.
    fn row(&self, y: i32) -> impl Iterator<Item = &Line> {
        let i = (y - self.first) as usize;
        let (top, bottom) = (f64::from(y), f64::from(y) + 1.0);
        let tall = self.tall.iter();
        let tall = tall.filter(move |l| l.a.y < bottom && l.b.y > top);
        self.lines[self.starts[i]..self.starts[i + 1]]
            .iter()
            .chain(tall)
    }
}

/// The lines of some of the shapes of a path, every one of them closed.
fn flatten(path: &BezPath, elements: Range<usize>, part: usize, out: &mut Vec<Line>) {
    let (mut start, mut at) = (Point::ZERO, Point::ZERO);
    let mut line = |a: Point, b: Point| {
        let (a, b, winding) = if a.y <= b.y { (a, b, 1) } else { (b, a, -1) };
        if a != b {
            out.push(Line {
                a,
                b,
                winding,
                part,
            });
        }
    };
    // Curves far larger than any frame get coarser lines, or there would be no end of them.
    let size = path.control_box().size();
    let flatness = FLATNESS.max(size.width.max(size.height) / 1e7);
    let elements = path.elements()[elements].iter().copied();
    kurbo::flatten(elements, flatness, |el| match el {
        PathEl::MoveTo(p) => {
            line(at, start);
            (start, at) = (p, p);
        }
        PathEl::LineTo(p) => {
            line(at, p);
            at = p;
        }
        PathEl::ClosePath => {
            line(at, start);
            at = start;
        }
        // A flattened path has lines only.
        PathEl::QuadTo(..) | PathEl::CurveTo(..) => {}
    });
    line(at, start);
}

/// Working memory for one row of pixels after another.
struct Row<'a> {
    rules: &'a [FillRule],
    left: f64,
    /// Changes of the coverage from pixel to pixel.
    change: Vec<f64>,
    /// Left of the cluster that is drawn.
    before: Vec<i32>,
    winding: Vec<i32>,
    is_in: Vec<bool>,
    /// The lines of the row with their reach, from the left.
    spans: Vec<(f64, f64, Line)>,
    /// Those of a cluster, from the top.
    falling: Vec<Line>,
    /// Those in the band.
    live: Vec<Line>,
    cuts: Vec<f64>,
    order: Vec<(f64, f64, Line)>,
}

impl<'a> Row<'a> {
    fn new(rules: &'a [FillRule], left: i32, width: usize) -> Row<'a> {
        Row {
            rules,
            left: f64::from(left),
            change: vec![0.0; width + 1],
            before: vec![0; rules.len()],
            winding: vec![0; rules.len()],
            is_in: vec![false; rules.len()],
            spans: Vec::new(),
            falling: Vec::new(),
            live: Vec::new(),
            cuts: Vec::new(),
            order: Vec::new(),
        }
    }

    /// Draw the row of pixels below height `y`, given the lines that go through it.
    fn draw<'l>(
        &mut self,
        lines: impl Iterator<Item = &'l Line>,
        y: f64,
        inside: &impl Fn(&[bool]) -> bool,
        out: &mut [f32],
    ) {
        let mut spans = std::mem::take(&mut self.spans);
        spans.clear();
        spans.extend(lines.map(|l| {
            let (left, right) = l.reach(y, y + 1.0);
            (left, right, *l)
        }));
        if spans.is_empty() {
            self.spans = spans;
            return;
        }
        self.change.fill(0.0);
        self.before.fill(0);
        // They come shape by shape, so many are in order already.
        spans.sort_by(|p, q| p.0.total_cmp(&q.0));
        // Lines that reach over each other are drawn together. Between two clusters there is
        // no line at any height of the row, so the winding number there is one all the way.
        let end = self.left + out.len() as f64;
        let mut rest = &spans[..];
        while let Some((left, right, _)) = rest.first().filter(|s| s.0 < end) {
            debug_assert!(left <= right);
            let mut right = *right;
            let mut n = 1;
            while let Some(next) = rest.get(n).filter(|s| s.0 <= right) {
                right = right.max(next.1);
                n += 1;
            }
            let (cluster, others) = rest.split_at(n);
            self.cluster(cluster, y, inside);
            rest = others;
        }
        self.spans = spans;
        let mut sum = 0.0;
        for (o, c) in out.iter_mut().zip(&self.change) {
            sum += c;
            *o = sum.clamp(0.0, 1.0) as f32;
        }
    }

    /// Lines that no other of the row comes near, between heights `y` and `y + 1`.
    fn cluster(&mut self, lines: &[(f64, f64, Line)], y: f64, inside: &impl Fn(&[bool]) -> bool) {
        let mut falling = std::mem::take(&mut self.falling);
        let mut live = std::mem::take(&mut self.live);
        falling.clear();
        live.clear();
        falling.extend(lines.iter().map(|s| s.2).filter(|l| !l.is_level()));
        falling.sort_unstable_by(|p, q| p.a.y.total_cmp(&q.a.y));
        self.cuts.clear();
        let ends = falling.iter().flat_map(|l| [l.a.y, l.b.y]);
        self.cuts.extend(ends.filter(|e| *e > y && *e < y + 1.0));
        self.cuts.extend([y, y + 1.0]);
        self.cuts.sort_unstable_by(f64::total_cmp);
        self.cuts.dedup();
        let mut next = 0;
        for i in 1..self.cuts.len() {
            let (from, to) = (self.cuts[i - 1], self.cuts[i]);
            live.retain(|l| l.b.y > from);
            while let Some(l) = falling.get(next).filter(|l| l.a.y <= from) {
                live.push(*l);
                next += 1;
            }
            self.band(&live, from, to, inside, 0);
        }
        // The same at any height, so also at the last.
        for l in &live {
            self.before[l.part] += l.winding;
        }
        self.falling = falling;
        self.live = live;
    }

    /// Between heights `from` and `to`, where no line begins or ends: all go through.
    fn band(
        &mut self,
        lines: &[Line],
        from: f64,
        to: f64,
        inside: &impl Fn(&[bool]) -> bool,
        depth: usize,
    ) {
        let mut order = std::mem::take(&mut self.order);
        order.clear();
        order.extend(lines.iter().map(|l| (l.x_at(from), l.x_at(to), *l)));
        order.sort_by(|p, q| p.0.total_cmp(&q.0).then(p.1.total_cmp(&q.1)));
        // Lines in another order at the bottom have crossed: cut where the first two did.
        let mut cross = to;
        for (p, q) in order.iter().zip(order.iter().skip(1)) {
            if p.1 > q.1 {
                let (gap, end) = (q.0 - p.0, p.1 - q.1);
                cross = cross.min(from + (to - from) * gap / (gap + end));
            }
        }
        // Closer than this to an end, what is lost is less than a float can tell.
        let least = 1e-9;
        if cross < to - least && depth >= MOST {
            // Where so many cross, one after the other takes too long. In thin slices the order
            // is wrong only for a moment.
            self.order = order;
            let at = |i: usize| from + (to - from) * i as f64 / MOST as f64;
            for i in 0..MOST {
                self.band_uncrossed(lines, at(i), at(i + 1), inside);
            }
            return;
        }
        if cross < to - least {
            self.order = order;
            // Right at the crossing both are at one place, in either order.
            let cross = cross.max(from + least);
            self.band_uncrossed(lines, from, cross, inside);
            self.band(lines, cross, to, inside, depth + 1);
            return;
        }
        self.sum(&order, to - from, inside);
        self.order = order;
    }

    fn band_uncrossed(
        &mut self,
        lines: &[Line],
        from: f64,
        to: f64,
        inside: &impl Fn(&[bool]) -> bool,
    ) {
        let mut order = std::mem::take(&mut self.order);
        order.clear();
        order.extend(lines.iter().map(|l| (l.x_at(from), l.x_at(to), *l)));
        // By the middle: at the crossing itself two are the same.
        order.sort_by(|p, q| (p.0 + p.1).total_cmp(&(q.0 + q.1)));
        self.sum(&order, to - from, inside);
        self.order = order;
    }

    /// Whether a part is inside where its winding number is this.
    fn is_inside(&self, part: usize) -> bool {
        match self.rules[part] {
            FillRule::NonZero => self.winding[part] != 0,
            FillRule::EvenOdd => self.winding[part] & 1 != 0,
        }
    }

    /// Walk over the lines from the left; those where inside begins or ends bound the area.
    fn sum(&mut self, order: &[(f64, f64, Line)], height: f64, inside: &impl Fn(&[bool]) -> bool) {
        self.winding.copy_from_slice(&self.before);
        for part in 0..self.rules.len() {
            self.is_in[part] = self.is_inside(part);
        }
        let mut was = inside(&self.is_in);
        for (x0, x1, l) in order {
            self.winding[l.part] += l.winding;
            self.is_in[l.part] = self.is_inside(l.part);
            let is = inside(&self.is_in);
            if is != was {
                let sign = if is { height } else { -height };
                self.edge(x0 - self.left, x1 - self.left, sign);
                was = is;
            }
        }
    }

    /// Everything right of a line from `x0` to `x1` counts, `height` being how high it is,
    /// or how much is taken away.
    fn edge(&mut self, x0: f64, x1: f64, height: f64) {
        let width = (self.change.len() - 1) as f64;
        let (a, b) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        if a >= width {
            return;
        }
        if b <= 0.0 {
            self.change[0] += height;
            return;
        }
        let long = b - a;
        if long < 1e-12 {
            self.column(a, a, height);
            return;
        }
        // The parts beyond the sides, then column by column.
        let (inner, outer) = (a.max(0.0), b.min(width));
        self.change[0] += height * (inner - a) / long;
        let mut x = inner;
        while x < outer {
            let next = (x.floor() + 1.0).min(outer);
            self.column(x, next, height * (next - x) / long);
            x = next;
        }
    }

    /// The part of a line that is in one column of pixels.
    fn column(&mut self, x0: f64, x1: f64, height: f64) {
        let i = x0.floor();
        let right = (x0 + x1) / 2.0 - i;
        let i = i as usize;
        self.change[i] += height * (1.0 - right);
        if let Some(c) = self.change.get_mut(i + 1) {
            *c += height * right;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    const ALL: [i32; 4] = [-1000, -1000, 1000, 1000];

    fn one(path: &BezPath, rule: FillRule) -> Option<Coverage> {
        let part = Part { path, rule };
        coverage(&[part], Affine::IDENTITY, ALL, |i| i[0])
    }

    fn polygon(points: &[[f64; 2]]) -> BezPath {
        let mut p = BezPath::new();
        for (i, [x, y]) in points.iter().enumerate() {
            if i == 0 {
                p.move_to((*x, *y));
            } else {
                p.line_to((*x, *y));
            }
        }
        p.close_path();
        p
    }

    /// The outline of the tip of a star falls into a thousand pieces, more or less of them
    /// with the last bit of its numbers, which depends on the system. The pixels must not.
    #[test]
    fn sharp_tips_of_lines_do_not_depend_on_the_last_bit() {
        use crate::geometry::{Line, Polygon, outline, polygon};
        use mish_core::drawing::LineJoin;
        const SCALE: f64 = 0.25;
        const FINER: i32 = 8;
        let line = Line {
            width: 10.0,
            join: LineJoin::Round,
            ..Line::default()
        };
        let drawn = |rotation: f64, size: f64, finer: i32| {
            let star = polygon(&Polygon {
                points: 5.0,
                center: [0.0; 2],
                rotation,
                outer: 150.0 * size,
                outer_roundness: 18.0,
                inner: Some([72.0 * size, 0.0]),
            });
            let scale = SCALE * f64::from(finer);
            let line = outline(&star, &line, scale);
            let part = Part {
                path: &line,
                rule: FillRule::NonZero,
            };
            let all = ALL.map(|v| v * finer);
            coverage(&[part], Affine::scale(scale), all, |i| i[0]).expect("a star")
        };
        for rotation in [0.0, 24.0, 40.0] {
            let c = drawn(rotation, 1.0, 1);
            let fine = drawn(rotation, 1.0, FINER);
            let exact = |x: i32, y: i32| {
                let of = |i: i32| at(&fine, x * FINER + i % FINER, y * FINER + i / FINER);
                (0..FINER * FINER).map(of).sum::<f32>() / (FINER * FINER) as f32
            };
            let others: Vec<Coverage> = (1..12)
                .map(|k| drawn(rotation, 1.0 + f64::from(k - 6) * 3e-15, 1))
                .collect();
            for y in c.y..c.y + c.height as i32 {
                for x in c.x..c.x + c.width as i32 {
                    let (v, e) = (at(&c, x, y), exact(x, y));
                    let place = format!("at ({x}, {y}), turned by {rotation}");
                    assert!((v - e).abs() < 1.0 / 2048.0, "{v}, not {e}, {place}");
                    for o in &others {
                        let o = at(o, x, y);
                        assert!((v - o).abs() < 1.0 / 2048.0, "{v} or {o} {place}");
                    }
                }
            }
        }
    }

    fn at(c: &Coverage, x: i32, y: i32) -> f32 {
        let (i, j) = (x - c.x, y - c.y);
        if i < 0 || j < 0 || i >= c.width as i32 || j >= c.height as i32 {
            return 0.0;
        }
        c.data[j as usize * c.width + i as usize]
    }

    fn area(c: &Coverage) -> f64 {
        c.data.iter().map(|v| f64::from(*v)).sum()
    }

    #[test]
    fn a_rectangle_covers_parts_of_pixels() {
        let c = one(
            &polygon(&[[1.25, 2.5], [4.5, 2.5], [4.5, 4.0], [1.25, 4.0]]),
            FillRule::NonZero,
        )
        .expect("covers");
        assert_eq!((c.x, c.y, c.width, c.height), (1, 2, 4, 2));
        let want = [0.375, 0.5, 0.5, 0.25, 0.75, 1.0, 1.0, 0.5];
        for (a, b) in c.data.iter().zip(want) {
            assert!((a - b).abs() < 1e-6, "{:?}", c.data);
        }
    }

    #[test]
    fn a_circle_has_its_area() {
        let circle = kurbo::Shape::to_path(&kurbo::Circle::new((20.3, 19.6), 15.0), 1e-6);
        let c = one(&circle, FillRule::NonZero).expect("covers");
        let want = std::f64::consts::PI * 225.0;
        assert!((area(&c) - want).abs() < 0.08, "{} {want}", area(&c));
        assert_eq!(at(&c, 20, 19), 1.0);
    }

    /// A star drawn in one line is hollow with the even-odd rule. With the other one it is
    /// full, and where it covers itself nothing counts twice.
    #[test]
    fn paths_that_cross_themselves() {
        let tip = |i: usize| {
            let a = (i * 2 % 5) as f64 * std::f64::consts::TAU / 5.0;
            [30.0 + 25.0 * a.sin(), 30.0 - 25.0 * a.cos()]
        };
        let star = polygon(&[0, 1, 2, 3, 4].map(tip));
        let full = one(&star, FillRule::NonZero).expect("covers");
        let hollow = one(&star, FillRule::EvenOdd).expect("covers");
        assert_eq!((at(&full, 30, 30), at(&hollow, 30, 30)), (1.0, 0.0));
        // Known areas of a pentagram and the pentagon inside it.
        let r2 = 25.0 * 25.0;
        let (star, inner) = (1.122_569_941 * r2, 0.346_893_19 * r2);
        assert!((area(&full) - star).abs() < 0.02, "{} {star}", area(&full));
        let difference = area(&full) - area(&hollow);
        assert!((difference - inner).abs() < 0.02, "{difference} {inner}");
        // Twice the same outline is the same area, also at its edge.
        let mut twice = polygon(&[[2.3, 2.3], [9.6, 3.1], [5.0, 8.8]]);
        let once = one(&twice, FillRule::NonZero).expect("covers");
        twice.extend(twice.clone());
        assert_eq!(one(&twice, FillRule::NonZero), Some(once));
    }

    #[test]
    fn areas_are_joined_and_cut() {
        let (a, b) = (
            polygon(&[[0.0, 0.0], [6.5, 0.0], [6.5, 4.0], [0.0, 4.0]]),
            // Wound the other way round: that must not take anything away.
            polygon(&[[4.0, 0.0], [4.0, 4.0], [9.0, 4.0], [9.0, 0.0]]),
        );
        let parts = [&a, &b].map(|path| Part {
            path,
            rule: FillRule::NonZero,
        });
        let go = |f: fn(&[bool]) -> bool| {
            let c = coverage(&parts, Affine::IDENTITY, ALL, f);
            c.map_or(0.0, |c| area(&c))
        };
        assert!((go(|i| i[0] || i[1]) - 36.0).abs() < 1e-5);
        assert!((go(|i| i[0] && !i[1]) - 16.0).abs() < 1e-5);
        assert!((go(|i| i[0] && i[1]) - 10.0).abs() < 1e-5);
        assert!((go(|i| i[0] != i[1]) - 26.0).abs() < 1e-5);
    }

    #[test]
    fn what_is_left_of_the_clip_still_counts() {
        let big = polygon(&[[-5e6, -4e6], [6e6, -4e6], [6e6, 3e6], [-5e6, 3e6]]);
        let part = Part {
            path: &big,
            rule: FillRule::NonZero,
        };
        let c = coverage(&[part], Affine::IDENTITY, [10, 20, 14, 23], |i| i[0]);
        let c = c.expect("covers");
        assert_eq!((c.x, c.y, c.width, c.height), (10, 20, 4, 3));
        assert!(c.data.iter().all(|v| *v == 1.0), "{:?}", c.data);
    }

    /// Threads share large areas; the result does not depend on it.
    #[test]
    fn large_areas_are_the_same_as_small_ones() {
        let c = kurbo::Shape::to_path(&kurbo::Circle::new((600.5, 500.2), 480.0), 1e-4);
        let part = Part {
            path: &c,
            rule: FillRule::NonZero,
        };
        let go = |clip| coverage(&[part], Affine::IDENTITY, clip, |i| i[0]).expect("covers");
        let whole = go([0, 0, 1200, 1000]);
        assert!(whole.width * whole.height > SHARE);
        for y in (20..980).step_by(97) {
            let strip = go([0, y, 1200, y + 1]);
            for x in 120..1080 {
                assert_eq!(at(&whole, x, y), at(&strip, x, y), "{x} {y}");
            }
        }
    }

    /// Points of this curve are lower than its end by the last bit, and that one is where a
    /// row of pixels ends.
    #[test]
    fn a_curve_may_leave_its_box_by_the_last_bit() {
        let mut level = BezPath::new();
        level.move_to((0.0, 10.0));
        level.curve_to((-15.0, 10.0), (0.0, 10.0), (0.0, 10.0));
        level.close_path();
        let mut lines = Vec::new();
        flatten(&level, 0..level.elements().len(), 0, &mut lines);
        assert!(lines.iter().any(|l| l.b.y > 10.0), "{lines:?}");
        assert!(one(&level, FillRule::NonZero).map_or(0.0, |c| area(&c)) < 1e-9);
        let square = polygon(&[[2.0, 4.0], [9.0, 4.0], [9.0, 10.0], [2.0, 10.0]]);
        let parts = [&square, &level].map(|path| Part {
            path,
            rule: FillRule::NonZero,
        });
        let c = coverage(&parts, Affine::IDENTITY, ALL, |i| i[0] || i[1]).expect("a square");
        assert!((area(&c) - 42.0).abs() < 1e-6);
    }

    #[test]
    fn paths_without_an_area_cover_nothing() {
        let mut only_moves = BezPath::new();
        only_moves.move_to((3.0, 3.0));
        only_moves.move_to((5.0, 9.0));
        for p in [
            BezPath::new(),
            only_moves,
            polygon(&[[3.0, 3.0]]),
            polygon(&[[3.0, 3.0], [3.0, 3.0], [3.0, 3.0]]),
            polygon(&[[3.0, 3.0], [9.0, 7.0]]),
            polygon(&[[3.0, 3.0], [9.0, 3.0], [5.0, 3.0]]),
            polygon(&[[f64::NAN, 3.0], [9.0, 3.0], [5.0, 9.0]]),
            polygon(&[[f64::INFINITY, 3.0], [9.0, 3.0], [5.0, 9.0]]),
        ] {
            for rule in [FillRule::NonZero, FillRule::EvenOdd] {
                let covered = one(&p, rule).map_or(0.0, |c| area(&c));
                assert!(covered < 1e-9, "{p:?}: {covered}");
            }
        }
    }

    /// Whether a point is inside, by counting what a ray to the left crosses.
    fn winding(points: &[[f64; 2]], x: f64, y: f64) -> i32 {
        let n = points.len();
        (0..n)
            .map(|i| {
                let ([ax, ay], [bx, by]) = (points[i], points[(i + 1) % n]);
                let crosses = (ay <= y) != (by <= y);
                if !crosses || ax + (y - ay) / (by - ay) * (bx - ax) > x {
                    0
                } else if by > ay {
                    1
                } else {
                    -1
                }
            })
            .sum()
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(64))]

        /// Any polygon, crossing itself as it likes, against counting points in each pixel.
        #[test]
        fn coverage_is_the_share_of_points_inside(
            points in proptest::collection::vec([0.0f64..12.0, 0.0f64..12.0], 1..9),
            even in any::<bool>(),
        ) {
            const N: usize = 40;
            let rule = if even { FillRule::EvenOdd } else { FillRule::NonZero };
            let c = one(&polygon(&points), rule);
            for y in 0..12 {
                for x in 0..12 {
                    let hit = |i: usize| {
                        let sub = |k: usize| (k as f64 + 0.5) / N as f64;
                        let (px, py) = (f64::from(x) + sub(i % N), f64::from(y) + sub(i / N));
                        let w = winding(&points, px, py);
                        if even { w & 1 != 0 } else { w != 0 }
                    };
                    let want = (0..N * N).filter(|i| hit(*i)).count() as f64 / (N * N) as f64;
                    let got = f64::from(c.as_ref().map_or(0.0, |c| at(c, x, y)));
                    // Counting points is the rough one: a line passes by up to 1/N of them.
                    prop_assert!((got - want).abs() < 0.06, "{x} {y}: {got} {want}");
                }
            }
        }

        /// Whatever numbers a file has, there is an answer, and it is a share.
        #[test]
        fn wild_paths_are_safe(
            points in proptest::collection::vec(
                [prop_oneof![-1e12f64..1e12, -20.0f64..20.0], prop_oneof![-1e12f64..1e12, -20.0f64..20.0]],
                0..12,
            ),
        ) {
            let mut p = BezPath::new();
            for (i, c) in points.chunks(3).enumerate() {
                let q = |i: usize| Point::from((c[i % c.len()][0], c[i % c.len()][1]));
                if i == 0 { p.move_to(q(0)); }
                p.curve_to(q(0), q(1), q(2));
            }
            let part = Part { path: &p, rule: FillRule::NonZero };
            if let Some(c) = coverage(&[part], Affine::IDENTITY, [-8, -8, 8, 8], |i| i[0]) {
                prop_assert!(c.data.iter().all(|v| (0.0..=1.0).contains(v)));
            }
        }
    }
}
