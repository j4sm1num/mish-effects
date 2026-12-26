// SPDX-License-Identifier: GPL-3.0-only
//! A text whose lines go along a path, or down.
//!
//! The text is laid out straight, and then every letter is put where its middle comes to on the
//! path, turned with it. A second line goes beside the first one, as far as the lines are apart.
//! Past the ends of an open path the letters go on straight; a closed one goes round.

use crate::{Justify, Laid, Style};
use mish_vector::kurbo::{
    Affine, BezPath, ParamCurve, ParamCurveArclen, ParamCurveDeriv, ParamCurveNearest, PathEl,
    PathSeg, Point, Vec2,
};

const EXACT: f64 = 1e-4;

/// A path for a text, and how it goes along it.
#[derive(Clone, Debug, PartialEq)]
pub struct Track {
    pub path: BezPath,
    /// Where the text may begin and end, from the ends of the path, in pixels along it.
    pub margins: [f64; 2],
    /// The letters stay upright instead of turning with the path.
    pub upright: bool,
    /// The letters are spread over the whole length.
    pub spread: bool,
}

/// Where the letters of a level text go: from the places in that one to those in the layer and
/// back.
#[derive(Clone, Debug)]
pub enum Rails {
    Path(Box<OnPath>),
    /// The lines go down, the first one through this point.
    Down([f64; 2]),
}

/// A text on its path.
#[derive(Clone, Debug)]
pub struct OnPath {
    /// The parts of the path with how far along it each begins.
    segs: Vec<(f64, PathSeg)>,
    long: f64,
    closed: bool,
    upright: bool,
    /// How far along the path the straight text has its origin.
    origin: f64,
    /// For each line, where its letters begin and end, and where along the path that is. Empty
    /// if they are not spread.
    spread: Vec<Vec<[f64; 3]>>,
}

impl Rails {
    /// For a text on a path. None if the path has no length.
    pub fn new(track: &Track, laid: &Laid, justify: Justify) -> Option<Rails> {
        let on = OnPath::new(track, laid, justify)?;
        Some(Rails::Path(Box::new(on)))
    }

    /// For lines that go down. None for a text that has level ones.
    pub fn down(style: &Style) -> Option<Rails> {
        style.vertical.then(|| {
            // From the top right of its box.
            let at = style.seen_frame().map(|[x, y, w, _]| [x + w, y]);
            Rails::Down(at.unwrap_or_default())
        })
    }

    /// From around a place on a line of the level text to where it is in the layer.
    pub fn place(&self, line: usize, x: f64) -> Affine {
        self.place_further(line, x, 0.0)
    }

    /// The same for what has been moved along its line by so much already.
    pub(crate) fn place_further(&self, line: usize, x: f64, by: f64) -> Affine {
        match self {
            Rails::Path(on) => on.place(line, x, by),
            Rails::Down([x, y]) => Affine::new([0.0, 1.0, -1.0, 0.0, *x, *y]),
        }
    }

    /// The place in the level text that is nearest to a point of the layer.
    pub fn straight(&self, p: [f64; 2], laid: &Laid) -> [f64; 2] {
        match self {
            Rails::Path(on) => on.straight(p, laid),
            Rails::Down([x, y]) => [p[1] - y, x - p[0]],
        }
    }
}

impl OnPath {
    fn new(track: &Track, laid: &Laid, justify: Justify) -> Option<OnPath> {
        let mut segs = Vec::new();
        let mut long = 0.0;
        for s in track.path.segments() {
            let own = s.arclen(EXACT);
            if own.is_finite() && own > 1e-9 {
                segs.push((long, s));
                long += own;
            }
        }
        if segs.is_empty() {
            return None;
        }
        let [first, last] = track.margins;
        let end = long + last;
        let origin = match justify.alone() {
            Justify::Center => (first + end) / 2.0,
            Justify::Right => end,
            _ => first,
        };
        let closed = track.path.elements().last() == Some(&PathEl::ClosePath);
        let spread = |line: &crate::Line| {
            let spots = &line.spots;
            let (Some(a), Some(z)) = (spots.first(), spots.last()) else {
                return Vec::new();
            };
            // Around a loop there is one more, between the last letter and the first.
            let gaps = (spots.len() - usize::from(!closed)).max(1) as f64;
            let more = (end - first - (z.right - a.left)) / gaps;
            let each = spots.iter().enumerate();
            each.map(|(i, s)| [s.left, s.right, first + s.left - a.left + more * i as f64])
                .collect()
        };
        Some(OnPath {
            closed,
            segs,
            long,
            upright: track.upright,
            origin,
            spread: match track.spread {
                true => laid.lines.iter().map(spread).collect(),
                false => Vec::new(),
            },
        })
    }

    /// How far along the path a place on a line is.
    fn along(&self, line: usize, x: f64) -> f64 {
        let Some(all) = self.spread.get(line).filter(|all| !all.is_empty()) else {
            return self.origin + x;
        };
        let i = all.partition_point(|s| s[0] <= x).saturating_sub(1);
        all[i][2] + x - all[i][0]
    }

    /// The point of the path so far along it, and the direction there.
    fn at(&self, s: f64) -> (Point, Vec2) {
        let s = if self.closed {
            s.rem_euclid(self.long)
        } else {
            s
        };
        let on = s.clamp(0.0, self.long);
        let i = self.segs.partition_point(|(from, _)| *from <= on);
        let (from, seg) = &self.segs[i.saturating_sub(1)];
        let t = seg.inv_arclen(on - from, EXACT).clamp(0.0, 1.0);
        let along = direction(seg, t);
        (seg.eval(t) + along * (s - on), along)
    }

    /// What has been moved along its line by so much already goes on by it.
    fn place(&self, line: usize, x: f64, by: f64) -> Affine {
        let (p, along) = self.at(self.along(line, x) + by);
        let x = x + by;
        let turn = match self.upright {
            true => Affine::IDENTITY,
            false => Affine::new([along.x, along.y, -along.y, along.x, 0.0, 0.0]),
        };
        Affine::translate(p.to_vec2()) * turn * Affine::translate((-x, 0.0))
    }

    fn straight(&self, [x, y]: [f64; 2], laid: &Laid) -> [f64; 2] {
        let p = Point::new(x, y);
        let each = self.segs.iter().map(|(from, seg)| {
            let n = seg.nearest(p, EXACT);
            (n.distance_sq, from, seg, n.t)
        });
        let Some((_, from, seg, t)) = each.min_by(|a, b| a.0.total_cmp(&b.0)) else {
            return [x, y];
        };
        let along = direction(seg, t);
        let off = p - seg.eval(t);
        // Past the ends it goes on straight, and beside the path is above or below the line.
        let mut s = from + seg.subsegment(0.0..t).arclen(EXACT);
        let past = off.dot(along);
        if !self.closed && (s <= EXACT && past < 0.0 || s >= self.long - EXACT && past > 0.0) {
            s += past;
        }
        let down = off.dot(Vec2::new(-along.y, along.x));
        let under = |l: &crate::Line| down <= l.baseline + l.below;
        let last = laid.lines.len().saturating_sub(1);
        let line = laid.lines.iter().position(under).unwrap_or(last);
        let x = match self.spread.get(line).filter(|all| !all.is_empty()) {
            Some(all) => {
                let i = all.partition_point(|o| o[2] <= s).saturating_sub(1);
                (all[i][0] + s - all[i][2]).min(all[i][1])
            }
            None if self.closed => {
                // Of the places a loop apart, the one with letters.
                let ends = laid.lines.get(line).map_or([0.0; 2], |l| [l.left, l.right]);
                let near = |x: f64| (ends[0] - x).max(x - ends[1]).max(0.0);
                let all = [-1.0, 0.0, 1.0].map(|n| s - self.origin + n * self.long);
                let best = all.into_iter().min_by(|a, b| near(*a).total_cmp(&near(*b)));
                best.unwrap_or(s - self.origin)
            }
            None => s - self.origin,
        };
        [x, down]
    }
}

/// Which way a part of a path goes at `t`, one long.
fn direction(seg: &PathSeg, t: f64) -> Vec2 {
    let slope = match seg {
        PathSeg::Line(l) => l.p1 - l.p0,
        PathSeg::Quad(q) => q.deriv().eval(t).to_vec2(),
        PathSeg::Cubic(c) => c.deriv().eval(t).to_vec2(),
    };
    let slope = if slope.hypot() > 1e-9 {
        slope
    } else {
        // A handle without a length: as it goes on a little further.
        seg.eval((t + 1e-3).min(1.0)) - seg.eval((t - 1e-3).max(0.0))
    };
    let long = slope.hypot();
    if long > 1e-12 {
        slope / long
    } else {
        Vec2::new(1.0, 0.0)
    }
}

/// If a letter stands upright where lines go down: signs of Chinese, Japanese and Korean, their
/// punctuation, and emoji. The others lie on their side, as in books.
pub(crate) fn stands(c: char) -> bool {
    matches!(u32::from(c),
        0x1100..=0x11FF | 0x2460..=0x24FF | 0x2600..=0x27BF | 0x2E80..=0xA4CF
            | 0xA960..=0xA97F | 0xAC00..=0xD7FF | 0xF900..=0xFAFF | 0xFE10..=0xFE1F
            | 0xFE30..=0xFE6F | 0xFF01..=0xFF60 | 0xFFE0..=0xFFE7 | 0x1F000..=0x1FAFF
            | 0x20000..=0x3FFFD)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Animator, Style, animated, layout};
    use mish_vector::geometry::{self, Line};
    use mish_vector::kurbo::Shape as _;

    fn style(justify: Justify) -> Style {
        Style {
            size: 40.0,
            justify,
            ..Style::default()
        }
    }

    fn line_of(points: &[(f64, f64)]) -> BezPath {
        let mut p = BezPath::new();
        p.move_to(points[0]);
        points[1..].iter().for_each(|q| p.line_to(*q));
        p
    }

    fn track(path: BezPath) -> Track {
        Track {
            path,
            margins: [0.0; 2],
            upright: false,
            spread: false,
        }
    }

    /// The middle of each letter's box, and the box.
    fn boxes(text: &str, s: &Style, t: Option<&Track>) -> Vec<mish_vector::kurbo::Rect> {
        let none = Line {
            width: 0.0,
            ..Line::default()
        };
        let all = animated(text, s, &[none], 1.0, &[] as &[Animator], t);
        let seen = all.iter().filter_map(|m| {
            let path = m.to_layer * &**m.letter.as_ref()?;
            (!path.elements().is_empty()).then(|| path.bounding_box())
        });
        seen.collect()
    }

    /// On a level line the text is as it would be there anyway, for every justification.
    #[test]
    fn a_level_path_changes_nothing_but_the_place() {
        for (justify, x) in [
            (Justify::Left, 100.0),
            (Justify::Center, 350.0),
            (Justify::Right, 600.0),
        ] {
            let s = style(justify);
            let text = "Along it\ngoes this";
            let t = track(line_of(&[(100.0, 50.0), (300.0, 50.0), (600.0, 50.0)]));
            for (a, b) in boxes(text, &s, None).iter().zip(boxes(text, &s, Some(&t))) {
                let want = *a + Vec2::new(x, 50.0);
                let far = [
                    b.x0 - want.x0,
                    b.y0 - want.y0,
                    b.x1 - want.x1,
                    b.y1 - want.y1,
                ];
                assert!(far.iter().all(|d| d.abs() < 1e-3), "{justify:?}: {far:?}");
            }
        }
    }

    #[test]
    fn letters_turn_with_the_path_or_stay_upright() {
        let s = style(Justify::Left);
        // Straight down.
        let mut t = track(line_of(&[(10.0, 0.0), (10.0, 500.0)]));
        let flat = boxes("HH", &s, None);
        let turned = boxes("HH", &s, Some(&t));
        assert!((turned[0].width() - flat[0].height()).abs() < 1e-6);
        // What was up points to the right.
        assert!((turned[0].x0 - 10.0).abs() < 1e-6 && turned[1].y0 > turned[0].y1);
        t.upright = true;
        let up = boxes("HH", &s, Some(&t));
        assert!((up[0].width() - flat[0].width()).abs() < 1e-6);
        let step = up[1].center().y - up[0].center().y;
        assert!((step - (flat[1].center().x - flat[0].center().x)).abs() < 1e-3);
    }

    #[test]
    fn margins_and_spreading_use_the_length() {
        let s = style(Justify::Left);
        let mut t = track(line_of(&[(0.0, 0.0), (400.0, 0.0)]));
        let plain = boxes("HHHH", &s, None);
        t.margins = [30.0, -50.0];
        let moved = boxes("HHHH", &s, Some(&t));
        assert!((moved[0].x0 - plain[0].x0 - 30.0).abs() < 1e-3);
        t.spread = true;
        let wide = boxes("HHHH", &s, Some(&t));
        assert!((wide[0].x0 - moved[0].x0).abs() < 1e-3);
        // The last one ends as far before the margin as it stands from its own edge.
        let side = plain[0].x0;
        assert!((wide[3].x1 - (350.0 - side)).abs() < 1.0, "{:?}", wide[3]);
        let gaps: Vec<f64> = wide.windows(2).map(|w| w[1].x0 - w[0].x0).collect();
        assert!(gaps.iter().all(|g| (g - gaps[0]).abs() < 1e-3), "{gaps:?}");
    }

    /// Around a circle every letter is as far from the middle, and a loop later it is the same.
    #[test]
    fn a_closed_path_goes_round() {
        let s = style(Justify::Left);
        let t = track(geometry::ellipse([400.0, 400.0], [0.0, 0.0]));
        let around = boxes("HHHHHHHH", &s, Some(&t));
        let first = around[0].center().to_vec2().hypot();
        for b in &around {
            assert!((b.center().to_vec2().hypot() - first).abs() < 2.0, "{b:?}");
        }
        assert!(first > 200.0, "they stand on the outside");
        let long = t.path.perimeter(1e-6);
        // Spread around it, the last one is as far from the first as all are from each other.
        let even = Track {
            spread: true,
            ..t.clone()
        };
        let even = boxes("HHHHHHHH", &s, Some(&even));
        let apart = |i: usize| (even[i].center() - even[(i + 1) % 8].center()).hypot();
        for i in 0..8 {
            assert!((apart(i) - apart(0)).abs() < 1.0, "{i}: {}", apart(i));
        }
        let later = Track {
            margins: [long, 0.0],
            ..t
        };
        for (a, b) in around.iter().zip(boxes("HHHHHHHH", &s, Some(&later))) {
            assert!((a.center() - b.center()).hypot() < 1e-2);
        }
    }

    /// Past its ends an open path goes on straight, and a path without a length is none.
    #[test]
    fn short_paths_and_none() {
        let s = style(Justify::Left);
        let short = track(line_of(&[(0.0, 0.0), (1.0, 0.0)]));
        let flat = boxes("HHHH", &s, None);
        for (a, b) in flat.iter().zip(boxes("HHHH", &s, Some(&short))) {
            assert!((a.x0 - b.x0).abs() < 1e-3);
        }
        let point = track(line_of(&[(5.0, 5.0), (5.0, 5.0)]));
        assert_eq!(boxes("HH", &s, Some(&point)), boxes("HH", &s, None));
        assert_eq!(
            boxes("HH", &s, Some(&track(BezPath::new()))),
            boxes("HH", &s, None)
        );
    }

    /// Lines go down from the right, in a box from its top right corner.
    #[test]
    fn lines_go_down_and_the_way_back_is_right() {
        let mut s = style(Justify::Left);
        s.vertical = true;
        let text = "HH\nH";
        let flat = boxes(
            text,
            &Style {
                vertical: false,
                ..s.clone()
            },
            None,
        );
        let down = boxes(text, &s, None);
        // Latin letters lie on their side: what was to the right is below.
        for (a, b) in flat.iter().zip(&down) {
            let want = [-a.y1, a.x0, -a.y0, a.x1];
            let far = [
                b.x0 - want[0],
                b.y0 - want[1],
                b.x1 - want[2],
                b.y1 - want[3],
            ];
            assert!(far.iter().all(|d| d.abs() < 1e-6), "{b:?}, not {want:?}");
        }
        assert!(down[2].x1 < down[0].x0, "the second line is to the left");
        s.frame = Some([50.0, 20.0, 200.0, 70.0]);
        let laid = layout("HH HH HH", &s);
        assert!(laid.lines.len() > 1, "it breaks at the height");
        let boxed = boxes("HH HH HH", &s, None);
        assert!(
            boxed
                .iter()
                .all(|b| b.y0 >= 20.0 && b.y1 <= 90.0 && b.x1 <= 250.0)
        );
        let rails = Rails::down(&s).expect("they go down");
        let p = rails.place(0, 0.0) * Point::new(12.0, -5.0);
        let back = rails.straight([p.x, p.y], &laid);
        assert!((back[0] - 12.0).abs() < 1e-9 && (back[1] + 5.0).abs() < 1e-9);
        // Into a box and out of it nothing moves.
        let plain = Style {
            frame: None,
            ..s.clone()
        };
        let around = crate::frame_around(text, &plain);
        let framed = Style {
            frame: Some(around),
            ..plain.clone()
        };
        for (a, b) in boxes(text, &plain, None)
            .iter()
            .zip(boxes(text, &framed, None))
        {
            assert!((a.center() - b.center()).hypot() < 1e-6);
        }
        let out = crate::unframed(text, &framed);
        assert!(
            out.origin.iter().all(|v| v.abs() < 1e-6),
            "{:?}",
            out.origin
        );
    }

    /// Signs that are read upright stand, whatever is beside them.
    #[test]
    fn signs_of_the_east_stand() {
        assert!(stands('字') && stands('ひ') && stands('한') && stands('！'));
        assert!(stands('\u{1F600}') && !stands('A') && !stands('я') && !stands('1'));
    }

    /// A point goes to its place in the straight text and back.
    #[test]
    fn the_way_back_leads_to_the_same_place() {
        let mut curve = BezPath::new();
        curve.move_to((0.0, 0.0));
        curve.curve_to((100.0, -150.0), (300.0, 150.0), (500.0, 20.0));
        let text = "Written here\ntwo";
        for closed in [false, true] {
            for spread in [false, true] {
                let path = match closed {
                    true => geometry::ellipse([420.0, 300.0], [10.0, 20.0]),
                    false => curve.clone(),
                };
                let t = Track {
                    spread,
                    margins: [12.0, 0.0],
                    ..track(path)
                };
                let s = style(Justify::Left);
                let laid = layout(text, &s);
                let rails = Rails::new(&t, &laid, s.justify).expect("a path");
                for spot in &laid.lines[0].spots {
                    let x = spot.left + 1.0;
                    let p = rails.place(0, x) * Point::new(x, -4.0);
                    let [bx, by] = rails.straight([p.x, p.y], &laid);
                    assert!((bx - x).abs() < 0.05, "{closed} {spread}: {bx}, not {x}");
                    assert!((by + 4.0).abs() < 0.05, "{by}");
                }
            }
        }
    }
}
