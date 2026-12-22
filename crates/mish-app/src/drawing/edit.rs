// SPDX-License-Identifier: GPL-3.0-only
//! Changing a path: vertices and their tangents.

use mish_core::Property;
use mish_core::value::{BezierPath, Value};
use mish_vector::geometry;
use mish_vector::kurbo::{Affine, CubicBez, ParamCurve, ParamCurveNearest, Point};
use std::collections::BTreeSet;

/// A path whose value and keyframes are all changed in the same way.
pub fn everywhere(prop: &Property, f: impl Fn(&mut BezierPath)) -> Property {
    let mut prop = prop.clone();
    let change = |v: &mut Value| {
        if let Value::Path(p) = v {
            f(p);
        }
    };
    change(&mut prop.value);
    for i in 0..prop.keys.len() {
        if let Some(k) = prop.keys.get_mut(i) {
            change(&mut k.value);
        }
    }
    prop
}

/// The same for a change that adds or takes away vertices: keyframes that have another number
/// of them than `now` are drawn differently and stay.
pub fn vertices_everywhere(
    prop: &Property,
    now: &BezierPath,
    f: impl Fn(&mut BezierPath),
) -> Property {
    let n = now.vertices.len();
    everywhere(prop, |p| {
        if p.vertices.len() == n && p.is_well_formed() {
            f(p);
        }
    })
}

/// A vertex at the end, without tangents.
pub fn append(p: &mut BezierPath, at: [f64; 2]) {
    p.vertices.push(at);
    p.in_tangents.push([0.0; 2]);
    p.out_tangents.push([0.0; 2]);
    if !p.feather.is_empty() {
        p.feather.push(0.0);
    }
}

/// Segment `i` goes from vertex `i` to the next one.
fn segment(p: &BezierPath, i: usize) -> Option<CubicBez> {
    let n = p.vertices.len();
    let last = if p.closed { n } else { n.saturating_sub(1) };
    if i >= last {
        return None;
    }
    let j = (i + 1) % n;
    let at = |v: [f64; 2], t: [f64; 2]| Point::new(v[0] + t[0], v[1] + t[1]);
    let zero = [0.0; 2];
    let (a, b) = (p.vertices[i], p.vertices[j]);
    Some(CubicBez::new(
        at(a, zero),
        at(a, p.out_tangents[i]),
        at(b, p.in_tangents[j]),
        at(b, zero),
    ))
}

/// A vertex on segment `i` at `t` of it; the path keeps its form. Returns its index.
pub fn insert(p: &mut BezierPath, i: usize, t: f64) -> Option<usize> {
    let n = p.vertices.len();
    let seg = segment(p, i)?;
    let j = (i + 1) % n;
    let zero = [0.0; 2];
    let line = p.out_tangents[i] == zero && p.in_tangents[j] == zero;
    // A curve without tangents would not be gone along evenly.
    let at = if line {
        seg.p0.lerp(seg.p3, t)
    } else {
        seg.eval(t)
    };
    let (a, b) = (seg.subsegment(0.0..t), seg.subsegment(t..1.0));
    let from = |a: Point, b: Point| [b.x - a.x, b.y - a.y];
    let (mut tin, mut tout) = (zero, zero);
    if !line {
        p.out_tangents[i] = from(a.p0, a.p1);
        p.in_tangents[j] = from(b.p3, b.p2);
        tin = from(at, a.p2);
        tout = from(at, b.p1);
    }
    if !p.feather.is_empty() {
        let f = p.feather_between(i, j, t);
        p.feather.insert(i + 1, f);
    }
    p.vertices.insert(i + 1, [at.x, at.y]);
    p.in_tangents.insert(i + 1, tin);
    p.out_tangents.insert(i + 1, tout);
    Some(i + 1)
}

pub fn remove(p: &mut BezierPath, which: &BTreeSet<usize>) {
    fn keep<T>(list: &mut Vec<T>, which: &BTreeSet<usize>) {
        let mut i = 0;
        list.retain(|_| {
            i += 1;
            !which.contains(&(i - 1))
        });
    }
    keep(&mut p.vertices, which);
    keep(&mut p.in_tangents, which);
    keep(&mut p.out_tangents, which);
    keep(&mut p.feather, which);
    // One vertex encloses nothing.
    p.closed &= p.vertices.len() > 1;
}

pub fn shift(p: &mut BezierPath, which: Option<&BTreeSet<usize>>, by: [f64; 2]) {
    for (i, v) in p.vertices.iter_mut().enumerate() {
        if which.is_none_or(|w| w.contains(&i)) {
            v[0] += by[0];
            v[1] += by[1];
        }
    }
}

/// Move vertices by a map; their tangents are turned and scaled along, and how far the edge
/// is soft there grows with the area.
pub fn transform(p: &mut BezierPath, which: &BTreeSet<usize>, by: &Affine) {
    let c = by.as_coeffs();
    let along = |v: [f64; 2]| [c[0] * v[0] + c[2] * v[1], c[1] * v[0] + c[3] * v[1]];
    let n = p.vertices.len();
    for i in which.iter().copied().filter(|i| *i < n) {
        let [x, y] = along(p.vertices[i]);
        p.vertices[i] = [x + c[4], y + c[5]];
        p.in_tangents[i] = along(p.in_tangents[i]);
        p.out_tangents[i] = along(p.out_tangents[i]);
        if !p.feather.is_empty() {
            p.feather[i] *= by.determinant().abs().sqrt();
        }
    }
}

pub fn has_tangents(p: &BezierPath, i: usize) -> bool {
    let set = |list: &[[f64; 2]]| list.get(i).is_some_and(|t| *t != [0.0; 2]);
    set(&p.in_tangents) || set(&p.out_tangents)
}

/// The path goes straight on at the vertex, or has no tangents there: moving one of them
/// turns the other.
pub fn is_smooth(p: &BezierPath, i: usize) -> bool {
    let (Some(a), Some(b)) = (p.in_tangents.get(i), p.out_tangents.get(i)) else {
        return false;
    };
    let (la, lb) = (a[0].hypot(a[1]), b[0].hypot(b[1]));
    let dot = a[0] * b[0] + a[1] * b[1];
    // Within a tenth of a degree or so.
    la + lb == 0.0 || la * lb > 0.0 && dot < -0.999_998 * la * lb
}

/// Give a vertex one tangent; on a smooth one the other keeps its length and turns along, and
/// is as long if it had none.
pub fn set_tangent(p: &mut BezierPath, i: usize, out: bool, to: [f64; 2], smooth: bool) {
    let (this, other) = if out {
        (&mut p.out_tangents, &mut p.in_tangents)
    } else {
        (&mut p.in_tangents, &mut p.out_tangents)
    };
    let (Some(this), Some(other)) = (this.get_mut(i), other.get_mut(i)) else {
        return;
    };
    *this = to;
    let long = to[0].hypot(to[1]);
    if smooth && long > 0.0 {
        let was = other[0].hypot(other[1]);
        let k = if was > 0.0 { was / long } else { 1.0 };
        *other = [-to[0] * k, -to[1] * k];
    }
}

/// A corner loses its tangents.
pub fn make_corner(p: &mut BezierPath, i: usize) {
    for list in [&mut p.in_tangents, &mut p.out_tangents] {
        if let Some(t) = list.get_mut(i) {
            *t = [0.0; 2];
        }
    }
}

/// A smooth vertex gets tangents along the line between its neighbours, a third of the way
/// to each.
pub fn make_smooth(p: &mut BezierPath, i: usize) {
    let n = p.vertices.len();
    if i >= n || n < 2 {
        return;
    }
    let near = |d: usize| {
        let j = (i + d) % n;
        (p.closed || if d == 1 { i + 1 < n } else { i > 0 }).then(|| p.vertices[j])
    };
    let at = p.vertices[i];
    let (before, after) = (near(n - 1).unwrap_or(at), near(1).unwrap_or(at));
    let along = [after[0] - before[0], after[1] - before[1]];
    let long = along[0].hypot(along[1]);
    if long <= 0.0 {
        return;
    }
    let toward = |to: [f64; 2], sign: f64| {
        let k = sign * (to[0] - at[0]).hypot(to[1] - at[1]) / 3.0 / long;
        [along[0] * k, along[1] * k]
    };
    let (tin, tout) = (toward(before, -1.0), toward(after, 1.0));
    p.in_tangents[i] = tin;
    p.out_tangents[i] = tout;
}

/// The same path from its other end.
pub fn reverse(p: &mut BezierPath) {
    p.vertices.reverse();
    p.in_tangents.reverse();
    p.out_tangents.reverse();
    p.feather.reverse();
    std::mem::swap(&mut p.in_tangents, &mut p.out_tangents);
}

/// The place on the path nearest to `q` where `to_screen` maps it to: its segment, how far
/// along, and the distance there.
pub fn nearest(p: &BezierPath, to_screen: Affine, q: Point) -> Option<(usize, f64, f64)> {
    let on_screen = to_screen * geometry::bezier(p);
    let all = on_screen.segments().enumerate();
    let near = all.map(|(i, s)| {
        let n = s.nearest(q, 1e-3);
        (i, n.t, n.distance_sq.sqrt())
    });
    near.min_by(|a, b| a.2.total_cmp(&b.2))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::{Keyframe, Time};

    /// An arch from (0, 0) over (100, 0), and back along straight lines through (50, 80).
    fn arch() -> BezierPath {
        BezierPath {
            vertices: vec![[0.0, 0.0], [100.0, 0.0], [50.0, 80.0]],
            in_tangents: vec![[0.0; 2], [-20.0, -40.0], [0.0; 2]],
            out_tangents: vec![[20.0, -40.0], [0.0; 2], [0.0; 2]],
            closed: true,
            feather: Vec::new(),
        }
    }

    /// The farthest that points of one path are from the other.
    fn apart(a: &BezierPath, b: &BezierPath) -> f64 {
        let on = geometry::bezier(b);
        let far = |q: Point| {
            let near = on.segments().map(|s| s.nearest(q, 1e-9).distance_sq);
            near.fold(f64::INFINITY, f64::min).sqrt()
        };
        let a = geometry::bezier(a);
        let points = a
            .segments()
            .flat_map(|s| (0..=16).map(move |i| s.eval(f64::from(i) / 16.0)));
        points.map(far).fold(0.0, f64::max)
    }

    #[test]
    fn a_new_vertex_does_not_change_the_form() {
        for (seg, t) in [(0, 0.3), (0, 0.75), (1, 0.5), (2, 0.1)] {
            let mut p = arch();
            assert_eq!(insert(&mut p, seg, t), Some(seg + 1));
            assert!(p.is_well_formed() && p.vertices.len() == 4);
            assert!(apart(&p, &arch()) < 1e-6 && apart(&arch(), &p) < 1e-6);
        }
        let mut open = arch();
        open.closed = false;
        assert_eq!(insert(&mut open, 2, 0.5), None, "nothing closes it");
    }

    #[test]
    fn the_nearest_place_is_where_a_vertex_would_go() {
        let zoom = Affine::translate((10.0, 5.0)) * Affine::scale(3.0);
        for (q, seg) in [([75.0, 40.0], 1), ([20.0, 33.0], 2), ([50.0, -35.0], 0)] {
            let on_screen = zoom * Point::from((q[0], q[1]));
            let (i, t, far) = nearest(&arch(), zoom, on_screen).expect("near");
            assert_eq!(i, seg);
            let mut p = arch();
            let n = insert(&mut p, i, t).expect("in");
            let v = p.vertices[n];
            let d = (zoom * Point::new(v[0], v[1])).distance(on_screen);
            assert!((d - far).abs() < 1e-2, "{d} and {far}");
        }
        assert!(nearest(&BezierPath::default(), zoom, Point::ZERO).is_none());
    }

    #[test]
    fn vertices_go_and_paths_turn_round() {
        let mut p = arch();
        remove(&mut p, &[1].into());
        assert_eq!(p.vertices, [[0.0, 0.0], [50.0, 80.0]]);
        assert_eq!(p.out_tangents[0], [20.0, -40.0]);
        assert!(p.closed);
        remove(&mut p, &[0].into());
        assert!(!p.closed);
        let mut p = arch();
        reverse(&mut p);
        assert!(apart(&p, &arch()) < 1e-9);
        assert_eq!(p.in_tangents[2], [20.0, -40.0]);
    }

    #[test]
    fn corners_and_smooth_vertices() {
        let mut p = arch();
        p.closed = false;
        assert!(is_smooth(&p, 2) && !has_tangents(&p, 2));
        assert!(!is_smooth(&p, 1), "one tangent alone");
        make_smooth(&mut p, 1);
        assert!(is_smooth(&p, 1) && has_tangents(&p, 1));
        // Along the line between its neighbours, a third of the way to each.
        let t = p.in_tangents[1];
        assert!((t[0].hypot(t[1]) - 100.0 / 3.0).abs() < 1e-9);
        assert!((t[0] * 80.0 - t[1] * 50.0).abs() < 1e-9 && t[0] < 0.0);
        // An end has one neighbour only: its tangent points there.
        make_smooth(&mut p, 0);
        assert_eq!(p.in_tangents[0], [0.0; 2]);
        make_corner(&mut p, 1);
        assert!(!has_tangents(&p, 1));
        set_tangent(&mut p, 1, true, [3.0, 4.0], true);
        assert_eq!(p.in_tangents[1], [-3.0, -4.0]);
        set_tangent(&mut p, 1, false, [0.0, 10.0], true);
        assert_eq!(p.out_tangents[1], [0.0, -5.0], "it keeps its length");
        set_tangent(&mut p, 1, true, [1.0, 1.0], false);
        assert_eq!(p.in_tangents[1], [0.0, 10.0]);
        assert!(!is_smooth(&p, 1));
    }

    #[test]
    fn keyframes_drawn_differently_stay() {
        let mut prop = Property::new(Value::Path(arch()));
        prop.set_key(Keyframe::linear(Time(0), Value::Path(arch()), 1));
        let mut other = arch();
        append(&mut other, [7.0, 7.0]);
        prop.set_key(Keyframe::linear(Time(9), Value::Path(other.clone()), 1));
        let next = vertices_everywhere(&prop, &arch(), |p| {
            remove(p, &[0].into());
        });
        let count = |v: &Value| match v {
            Value::Path(p) => p.vertices.len(),
            _ => 0,
        };
        let keys: Vec<usize> = next.keys.iter().map(|k| count(&k.value)).collect();
        assert_eq!((count(&next.value), keys), (2, vec![2, 4]));
        let open = everywhere(&prop, |p| p.closed = false);
        assert!(
            open.keys
                .iter()
                .all(|k| matches!(&k.value, Value::Path(p) if !p.closed))
        );
    }
}
