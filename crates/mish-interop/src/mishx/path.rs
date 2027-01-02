// SPDX-License-Identifier: GPL-3.0-only
//! Paths of masks.

use mish_core::value::BezierPath;
use serde::Deserialize;
use serde_json::Value as Json;

type Point = [f64; 2];

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields, default)]
struct Shape {
    closed: bool,
    vertices: Vec<Point>,
    in_tangents: Vec<Point>,
    out_tangents: Vec<Point>,
    /// Places where the edge is soft, each on a segment: how far, which segment, and how much
    /// of the way along it.
    feather_radii: Vec<f64>,
    feather_seg_locs: Vec<f64>,
    feather_rel_seg_locs: Vec<f64>,
}

/// The path, with a vertex wherever its edge is soft by a width of its own. None if it cannot
/// be read.
pub fn read(json: &Json) -> Option<BezierPath> {
    let s = Shape::deserialize(json).ok()?;
    let p = BezierPath {
        vertices: s.vertices,
        in_tangents: s.in_tangents,
        out_tangents: s.out_tangents,
        closed: s.closed,
        ..BezierPath::default()
    };
    let n = p.vertices.len() as f64;
    let places = s.feather_seg_locs.iter().zip(&s.feather_rel_seg_locs);
    let mut soft: Vec<(f64, f64)> = places
        .map(|(segment, along)| segment + along)
        .zip(s.feather_radii)
        .filter(|(at, _)| (0.0..=n).contains(at))
        .map(|(at, far)| (if at == n { 0.0 } else { at }, far))
        .collect();
    soft.sort_by(|a, b| a.0.total_cmp(&b.0));
    soft.dedup_by(|a, b| a.0 == b.0);
    let p = match soft.is_empty() || !p.is_well_formed() {
        true => p,
        false => soften(&p, &soft),
    };
    p.is_well_formed().then_some(p)
}

fn mix(a: Point, b: Point, t: f64) -> Point {
    [0, 1].map(|k| a[k] + (b[k] - a[k]) * t)
}

fn less(a: Point, b: Point) -> Point {
    [0, 1].map(|k| a[k] - b[k])
}

/// The same path that is soft as far as `soft` says at places counted in segments from its
/// start. In between it goes evenly from one to the next.
fn soften(p: &BezierPath, soft: &[(f64, f64)]) -> BezierPath {
    let n = p.vertices.len();
    let mut out = BezierPath {
        closed: p.closed,
        ..BezierPath::default()
    };
    let add = |out: &mut BezierPath, at: f64, v: Point, into: Point| {
        out.vertices.push(v);
        out.in_tangents.push(into);
        out.out_tangents.push([0.0; 2]);
        out.feather.push(width(soft, at, n as f64, p.closed));
    };
    let leave = |out: &mut BezierPath, t: Point| {
        if let Some(last) = out.out_tangents.last_mut() {
            *last = t;
        }
    };
    // The handle that the next vertex gets from the segment before it.
    let mut into = p.in_tangents.first().copied().unwrap_or_default();
    for i in 0..n {
        let start = i as f64;
        add(&mut out, start, p.vertices[i], into);
        let j = (i + 1) % n;
        if j == 0 && !p.closed {
            return out;
        }
        // What is left of the segment, cut at every place on it.
        let (a, d) = (p.vertices[i], p.vertices[j]);
        let sum = |a: Point, b: Point| [a[0] + b[0], a[1] + b[1]];
        let mut left = [a, sum(a, p.out_tangents[i]), sum(d, p.in_tangents[j]), d];
        let mut from = 0.0;
        let along = soft.iter().map(|s| s.0 - start);
        for at in along.filter(|at| *at > 0.0 && *at < 1.0) {
            let t = (at - from) / (1.0 - from);
            let [a, b, c, d] = left;
            let (ab, bc, cd) = (mix(a, b, t), mix(b, c, t), mix(c, d, t));
            let (abc, bcd) = (mix(ab, bc, t), mix(bc, cd, t));
            let cut = mix(abc, bcd, t);
            leave(&mut out, less(ab, a));
            add(&mut out, start + at, cut, less(abc, cut));
            left = [cut, bcd, cd, d];
            from = at;
        }
        leave(&mut out, less(left[1], left[0]));
        into = less(left[2], left[3]);
    }
    if let Some(first) = out.in_tangents.first_mut() {
        *first = into;
    }
    out
}

/// How soft the edge is at a place, `n` segments being the whole path.
fn width(soft: &[(f64, f64)], at: f64, n: f64, closed: bool) -> f64 {
    let (Some(first), Some(last)) = (soft.first(), soft.last()) else {
        return 0.0;
    };
    let after = soft.partition_point(|s| s.0 <= at);
    let (a, b) = match (
        after.checked_sub(1).and_then(|i| soft.get(i)),
        soft.get(after),
    ) {
        (Some(a), Some(b)) => (*a, *b),
        // Over the start of the path.
        (None, _) if closed => ((last.0 - n, last.1), *first),
        (_, None) if closed => (*last, (first.0 + n, first.1)),
        (None, _) => return first.1,
        (_, None) => return last.1,
    };
    a.1 + (b.1 - a.1) * (at - a.0) / (b.0 - a.0)
}
