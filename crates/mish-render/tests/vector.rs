// SPDX-License-Identifier: GPL-3.0-only
//! Shapes and masks against formulas: every expected value here is worked out by hand.
//! Needs a GPU; without one the tests skip, unless MISH_REQUIRE_GPU=1.

mod common;

use common::{B, at, close, render};
use mish_core::drawing::{FillRule, Mask, MaskMode, PaintKind, Shape, ShapeKind};
use mish_core::layer::{LayerKind, Switch, props};
use mish_core::project::{BitDepth, MotionBlur};
use mish_core::property::{Keyframe, PropGroup, PropNode, Property};
use mish_core::value::{BezierPath, Gradient, GradientStop};
use mish_core::{Command, Id, LayerRef, Time, Value};

const S: i64 = mish_core::time::FLICKS_PER_SECOND;

/// What a 16 bit half and a sampled gradient can be off by.
const NEAR: f32 = 1.0 / 1024.0;

fn rect(x0: f64, y0: f64, x1: f64, y1: f64) -> BezierPath {
    BezierPath {
        vertices: vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]],
        in_tangents: vec![[0.0; 2]; 4],
        out_tangents: vec![[0.0; 2]; 4],
        closed: true,
        feather: Vec::new(),
    }
}

/// A mask below those there are.
fn mask(b: &mut B, at: LayerRef, mode: MaskMode, path: BezierPath, set: &[(&str, Value)]) -> Id {
    let id = b.p().peek_id();
    let mut own = Mask::props(path);
    for (name, v) in set {
        own.insert(&[(*name).to_owned()], Property::new(v.clone()));
    }
    let index = b.p().comp(at.comp).expect("comp").layers[&at.layer]
        .masks
        .len();
    b.ap(Command::AddMask {
        at,
        index,
        mask: Mask {
            mode,
            ..Mask::new(id, "m")
        },
        props: own,
    });
    id
}

fn invert(b: &mut B, at: LayerRef, id: Id) {
    let l = &b.p().comp(at.comp).expect("comp").layers[&at.layer];
    let m = l.masks.iter().find(|m| m.id == id).expect("mask").clone();
    let mask = Mask {
        inverted: !m.inverted,
        ..m
    };
    b.ap(Command::SetMask { at, mask });
}

/// A shape at the end of a group or of the layer.
fn shape(
    b: &mut B,
    at: LayerRef,
    parent: Option<Id>,
    kind: ShapeKind,
    set: &[(&str, Value)],
) -> Id {
    let id = b.p().peek_id();
    let mut own = kind.props();
    for (name, v) in set {
        own.get_mut(&[(*name).to_owned()])
            .expect("a property")
            .value = v.clone();
    }
    let mut all = PropGroup::default();
    all.0.insert(id.0.to_string(), PropNode::Group(own));
    let l = &b.p().comp(at.comp).expect("comp").layers[&at.layer];
    let list = match parent {
        None => l.shapes.len(),
        Some(p) => mish_core::drawing::find(&l.shapes, p)
            .and_then(Shape::items)
            .expect("a group")
            .len(),
    };
    b.ap(Command::AddShape {
        at,
        parent,
        index: list,
        shape: Shape::new(id, "s", kind),
        props: all,
    });
    id
}

fn fill() -> ShapeKind {
    ShapeKind::Fill {
        paint: PaintKind::Color,
        rule: FillRule::NonZero,
    }
}

fn color(c: [f64; 4]) -> (&'static str, Value) {
    (props::COLOR, Value::Color(c))
}

fn box_of(size: [f64; 2], position: [f64; 2]) -> [(&'static str, Value); 2] {
    [
        (props::SIZE, Value::Vec2(size)),
        (props::POSITION, Value::Vec2(position)),
    ]
}

#[track_caller]
fn check(px: &[f32], w: u32, x: u32, y: u32, want: [f32; 4]) {
    let got = at(px, w, x, y);
    assert!(close(got, want, NEAR), "at {x}, {y}: {got:?}, not {want:?}");
}

#[test]
fn shapes_cover_pixels_exactly_at_any_depth() {
    let Some(mut e) = common::engine() else {
        return;
    };
    for depth in [BitDepth::Eight, BitDepth::Sixteen, BitDepth::ThirtyTwo] {
        let mut b = B::new();
        b.depth(depth, false, None);
        let c = b.comp(24, 16, [0.0; 3]);
        let l = b.layer(c, LayerKind::Shape, [0.0, 0.0]);
        // From 4.5 to 12.25 across, 3 to 9.5 down.
        shape(
            &mut b,
            l,
            None,
            ShapeKind::Rectangle,
            &box_of([7.75, 6.5], [8.375, 6.25]),
        );
        shape(&mut b, l, None, fill(), &[color([1.0, 0.5, 0.0, 1.0])]);
        let (w, px) = render(&mut e, b.p(), c, 0);
        let part = |k: f32| match depth {
            // Eight bit projects round what they blend.
            BitDepth::Eight => [k, 0.5 * k, 0.0].map(|v| (v * 255.0).round() / 255.0),
            _ => [k, 0.5 * k, 0.0],
        };
        let near = if depth == BitDepth::Eight {
            1.1 / 255.0
        } else {
            NEAR
        };
        for (x, y, k) in [
            (8, 5, 1.0),
            (4, 5, 0.5),
            (12, 5, 0.25),
            (8, 9, 0.5),
            (4, 9, 0.25),
            (3, 5, 0.0),
            (13, 5, 0.0),
            (8, 2, 0.0),
        ] {
            let [r, g, bl] = part(k);
            let got = at(&px, w, x, y);
            assert!(
                close(got, [r, g, bl, 1.0], near),
                "{depth:?} {x} {y}: {got:?}"
            );
        }
    }
}

/// Turned and enlarged by its layer, a shape is as sharp as drawn that way.
#[test]
fn shapes_are_sharp_at_any_size() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(64, 64, [0.0; 3]);
    let l = b.layer(c, LayerKind::Shape, [32.0, 32.0]);
    b.set(l, props::SCALE, Value::Vec3([2000.0, 2000.0, 100.0]));
    b.set(l, props::ROTATION_Z, Value::Scalar(45.0));
    shape(
        &mut b,
        l,
        None,
        ShapeKind::Rectangle,
        &box_of([2.0, 2.0], [0.0, 0.0]),
    );
    shape(&mut b, l, None, fill(), &[color([1.0; 4])]);
    let (w, px) = render(&mut e, b.p(), c, 0);
    let sum: f32 = (0..64 * 64).map(|i| px[4 * i]).sum();
    assert!((sum - 1600.0).abs() < 1.0, "{sum}");
    // A square on its corner: along its diagonal the edge halves the pixels.
    check(&px, w, 32, 32, [1.0; 4]);
    let soft = (0..64 * 64)
        .filter(|i| (0.01..0.99).contains(&px[4 * i]))
        .count();
    assert!(soft < 4 * 2 * 30, "a soft edge: {soft} pixels");
}

#[test]
fn gradients_follow_their_line_and_radius() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let ramp = Gradient {
        stops: [
            (0.0, [1.0, 0.0, 0.0, 1.0]),
            (0.5, [0.0, 1.0, 0.0, 1.0]),
            (1.0, [0.0, 0.0, 1.0, 0.5]),
        ]
        .map(|(at, color)| GradientStop { at, color })
        .to_vec(),
    };
    let mut b = B::new();
    b.depth(BitDepth::ThirtyTwo, false, None);
    let c = b.comp(48, 32, [0.0; 3]);
    let l = b.layer(c, LayerKind::Shape, [0.0, 0.0]);
    shape(
        &mut b,
        l,
        None,
        ShapeKind::Rectangle,
        &box_of([48.0, 32.0], [24.0, 16.0]),
    );
    let line = [
        (props::GRADIENT, Value::Gradient(ramp.clone())),
        (props::START, Value::Vec2([8.0, 0.0])),
        (props::END, Value::Vec2([40.0, 0.0])),
    ];
    let paint = |paint| ShapeKind::Fill {
        paint,
        rule: FillRule::NonZero,
    };
    let f = shape(&mut b, l, None, paint(PaintKind::Linear), &line);
    let (w, px) = render(&mut e, b.p(), c, 0);
    let want = |t: f64| {
        let [r, g, bl, a] = ramp.color_at(t);
        // Over black.
        [r * a, g * a, bl * a, 1.0].map(|v| v as f32)
    };
    for x in [0, 7, 8, 13, 23, 24, 31, 39, 45] {
        check(&px, w, x, 9, want((f64::from(x) + 0.5 - 8.0) / 32.0));
    }
    b.ap(Command::RemoveShape { at: l, shape: f });
    let around = [
        (props::GRADIENT, Value::Gradient(ramp.clone())),
        (props::START, Value::Vec2([24.0, 16.0])),
        (props::END, Value::Vec2([24.0, 0.0])),
    ];
    shape(&mut b, l, None, paint(PaintKind::Radial), &around);
    let (w, px) = render(&mut e, b.p(), c, 0);
    for (x, y) in [(24, 16), (30, 16), (30, 24), (24, 1), (1, 1)] {
        let r = (f64::from(x) + 0.5 - 24.0).hypot(f64::from(y) + 0.5 - 16.0);
        check(&px, w, x, y, want(r / 16.0));
    }
}

#[test]
fn paints_and_groups_stack_as_they_are_listed() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(32, 32, [0.0; 3]);
    let l = b.layer(c, LayerKind::Shape, [0.0, 0.0]);
    let group = ShapeKind::Group {
        items: Default::default(),
    };
    let half = [
        (props::OPACITY, Value::Scalar(50.0)),
        (props::POSITION, Value::Vec2([8.0, 8.0])),
        (props::SCALE, Value::Vec2([200.0, 100.0])),
    ];
    let g = shape(&mut b, l, None, group, &half);
    shape(
        &mut b,
        l,
        Some(g),
        ShapeKind::Rectangle,
        &box_of([4.0, 8.0], [0.0, 0.0]),
    );
    shape(&mut b, l, Some(g), fill(), &[color([1.0, 0.0, 0.0, 1.0])]);
    // Below the group: it paints its own square and, again, the path of the group.
    shape(
        &mut b,
        l,
        None,
        ShapeKind::Rectangle,
        &box_of([8.0, 8.0], [20.0, 8.0]),
    );
    shape(&mut b, l, None, fill(), &[color([0.0, 0.0, 1.0, 1.0])]);
    let (w, px) = render(&mut e, b.p(), c, 0);
    check(&px, w, 5, 8, [0.5, 0.0, 0.5, 1.0]);
    check(&px, w, 11, 8, [0.5, 0.0, 0.5, 1.0]);
    check(&px, w, 12, 8, [0.0, 0.0, 0.0, 1.0]);
    check(&px, w, 20, 8, [0.0, 0.0, 1.0, 1.0]);
    // Hidden shapes neither draw nor give their path.
    let hidden = Shape {
        visible: false,
        ..Shape::new(
            g,
            "g",
            ShapeKind::Group {
                items: Default::default(),
            },
        )
    };
    b.ap(Command::SetShape {
        at: l,
        shape: hidden,
    });
    let (w, px) = render(&mut e, b.p(), c, 0);
    check(&px, w, 8, 8, [0.0, 0.0, 0.0, 1.0]);
    check(&px, w, 20, 8, [0.0, 0.0, 1.0, 1.0]);
}

/// Each paint is written over the one before. Rounded every time, a hundred of them would
/// be off by what one alone cannot be.
#[test]
fn many_paints_are_as_exact_as_one() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(16, 16, [0.0; 3]);
    let l = b.layer(c, LayerKind::Shape, [0.0, 0.0]);
    let area = box_of([16.0, 16.0], [8.0, 8.0]);
    shape(&mut b, l, None, ShapeKind::Rectangle, &area);
    let paint = |i: usize| {
        let k = i as f64 / 99.0;
        ([0.3 + 0.6 * k, 0.9 - 0.7 * k, 0.55, 1.0], 0.03)
    };
    let mut want = [0.0f64; 3];
    for i in 0..100 {
        let (rgba, part) = paint(i);
        let opacity = (props::OPACITY, Value::Scalar(100.0 * part));
        shape(&mut b, l, None, fill(), &[color(rgba), opacity]);
    }
    // The last one in the list is the lowest.
    for i in (0..100).rev() {
        let (rgba, part) = paint(i);
        for (w, v) in want.iter_mut().zip(rgba) {
            *w = v * part + *w * (1.0 - part);
        }
    }
    let (w, px) = render(&mut e, b.p(), c, 0);
    let [r, g, b] = want.map(|v| v as f32);
    check(&px, w, 8, 8, [r, g, b, 1.0]);
}

#[test]
fn a_stroke_lies_on_both_sides_of_its_path() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(32, 32, [0.0; 3]);
    let l = b.layer(c, LayerKind::Shape, [0.0, 0.0]);
    shape(
        &mut b,
        l,
        None,
        ShapeKind::Rectangle,
        &box_of([16.0, 16.0], [16.0, 16.0]),
    );
    let stroke = ShapeKind::Stroke {
        paint: PaintKind::Color,
        cap: Default::default(),
        join: Default::default(),
        width: Default::default(),
    };
    let wide = [
        color([0.0, 1.0, 0.0, 1.0]),
        (props::STROKE_WIDTH, Value::Scalar(3.0)),
    ];
    shape(&mut b, l, None, stroke, &wide);
    let (w, px) = render(&mut e, b.p(), c, 0);
    // From 6.5 to 9.5 at the left, with sharp corners.
    for (x, g) in [(5, 0.0), (6, 0.5), (7, 1.0), (8, 1.0), (9, 0.5), (10, 0.0)] {
        check(&px, w, x, 16, [0.0, g, 0.0, 1.0]);
    }
    check(&px, w, 7, 7, [0.0, 1.0, 0.0, 1.0]);
    check(&px, w, 6, 6, [0.0, 0.25, 0.0, 1.0]);
}

/// Two masks that overlap, the second one in every mode.
#[test]
fn mask_modes_follow_their_formulas() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let (a, m) = (0.8, 0.5);
    type Formula = fn(f32, f32) -> f32;
    let modes: [(MaskMode, Formula); 7] = [
        (MaskMode::None, |a, _| a),
        (MaskMode::Add, |a, m| a + m * (1.0 - a)),
        (MaskMode::Subtract, |a, m| a * (1.0 - m)),
        (MaskMode::Intersect, |a, m| a * m),
        (MaskMode::Lighten, f32::max),
        (MaskMode::Darken, f32::min),
        (MaskMode::Difference, |a, m| (a - m).abs()),
    ];
    for (mode, f) in modes {
        let mut b = B::new();
        let c = b.comp(32, 16, [0.0; 3]);
        let l = b.solid(c, [1.0; 4], 32, 16, [0.0, 0.0]);
        let part = |v: f32| (props::OPACITY, Value::Scalar(f64::from(v) * 100.0));
        mask(
            &mut b,
            l,
            MaskMode::Add,
            rect(4.0, 0.0, 16.0, 16.0),
            &[part(a)],
        );
        let second = mask(&mut b, l, mode, rect(10.0, 0.0, 24.0, 16.0), &[part(m)]);
        for inverted in [false, true] {
            if inverted {
                invert(&mut b, l, second);
            }
            let (w, px) = render(&mut e, b.p(), c, 0);
            // Neither, the first, both, the second.
            for (x, first, other) in [(1, 0.0, 0.0), (6, a, 0.0), (12, a, m), (20, 0.0, m)] {
                let other = if inverted { m - other } else { other };
                let v = f(first, other);
                let got = at(&px, w, x, 8);
                assert!(
                    close(got, [v, v, v, 1.0], NEAR),
                    "{mode:?} at {x}, inverted {inverted}: {got:?}, not {v}"
                );
            }
        }
    }
}

/// The first mask works on the whole layer or on nothing, whatever makes sense for it.
#[test]
fn the_first_mask_begins() {
    let Some(mut e) = common::engine() else {
        return;
    };
    for (mode, inside, outside) in [
        (MaskMode::None, 1.0, 1.0),
        (MaskMode::Add, 1.0, 0.0),
        (MaskMode::Subtract, 0.0, 1.0),
        (MaskMode::Intersect, 1.0, 0.0),
        (MaskMode::Lighten, 1.0, 0.0),
        (MaskMode::Darken, 1.0, 0.0),
        (MaskMode::Difference, 1.0, 0.0),
    ] {
        let mut b = B::new();
        let c = b.comp(16, 16, [0.0; 3]);
        let l = b.solid(c, [1.0; 4], 16, 16, [0.0, 0.0]);
        mask(&mut b, l, mode, rect(4.0, 4.0, 12.5, 12.0), &[]);
        // An open path encloses nothing: it is still being drawn.
        let open = BezierPath {
            closed: false,
            ..rect(0.0, 0.0, 3.0, 3.0)
        };
        mask(&mut b, l, MaskMode::Subtract, open, &[]);
        let (w, px) = render(&mut e, b.p(), c, 0);
        for (x, v) in [(8, inside), (1, outside), (12, (inside + outside) / 2.0)] {
            let got = at(&px, w, x, 8);
            assert!(close(got, [v, v, v, 1.0], NEAR), "{mode:?} at {x}: {got:?}");
        }
    }
}

#[test]
fn feather_is_half_inside_and_half_outside() {
    let Some(mut e) = common::engine() else {
        return;
    };
    // 200 is drawn on a coarser grid than the frame, 20 is not.
    for width in [20.0, 200.0] {
        let mut b = B::new();
        b.depth(BitDepth::ThirtyTwo, false, None);
        let c = b.comp(600, 16, [0.0; 3]);
        let l = b.solid(c, [1.0; 4], 600, 16, [0.0, 0.0]);
        let soft = (props::FEATHER, Value::Vec2([width, 0.0]));
        // Its edges are far from each other, and the top and bottom out of sight.
        mask(
            &mut b,
            l,
            MaskMode::Add,
            rect(300.0, -500.0, 5000.0, 500.0),
            &[soft],
        );
        let (w, px) = render(&mut e, b.p(), c, 0);
        let v = |x: i64| at(&px, w, x as u32, 8)[0];
        let half = width as i64 / 2;
        // As much on one side as is missing on the other.
        for d in [0, 1, half / 2, half - 1] {
            let sum = v(300 + d) + v(299 - d);
            assert!((sum - 1.0).abs() < 2e-3, "{width}, {d}: {sum}");
        }
        assert!(v(299 - half - 1) < 1e-6 && v(300 + half + 1) > 1.0 - 1e-5);
        assert!(v(299 - half + half / 4) > 1e-4, "it begins that far out");
        let rises = (300 - half..300 + half).all(|x| v(x + 1) >= v(x) - 1e-6);
        assert!(rises, "{width}");
        // The bell's formula a quarter of the way in: 1/24 of the integral.
        let quarter = (v(300 - half / 2) + v(299 - half / 2)) / 2.0;
        assert!((quarter - 1.0 / 24.0).abs() < 4e-3, "{width}: {quarter}");
    }
}

#[test]
fn expansion_moves_the_edge() {
    let Some(mut e) = common::engine() else {
        return;
    };
    for (by, left, right) in [(3.5, 6.5, 21.5), (-3.5, 13.5, 14.5), (-6.0, 14.0, 14.0)] {
        let mut b = B::new();
        let c = b.comp(32, 32, [0.0; 3]);
        let l = b.solid(c, [1.0; 4], 32, 32, [0.0, 0.0]);
        let grow = (props::EXPANSION, Value::Scalar(by));
        mask(
            &mut b,
            l,
            MaskMode::Add,
            rect(10.0, 10.0, 18.0, 22.0),
            &[grow],
        );
        let (w, px) = render(&mut e, b.p(), c, 0);
        let sum: f32 = (0..32).map(|x| at(&px, w, x, 16)[0]).sum();
        assert!((sum - (right - left)).abs() < 0.01, "{by}: {sum}");
        if by > 0.0 {
            let v = at(&px, w, 6, 16)[0];
            assert!((v - 0.5).abs() < NEAR, "{v}");
            // As far from the corner as from the sides, so it is round: a sharp one would
            // cover a quarter of this pixel.
            assert_eq!(at(&px, w, 6, 6)[0], 0.0);
            assert!((0.1..0.9).contains(&at(&px, w, 7, 7)[0]));
        }
    }
}

/// The masks belong to the layer: they move, turn and grow with it.
#[test]
fn masks_go_with_their_layer() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(64, 64, [0.0; 3]);
    let l = b.solid(c, [1.0; 4], 20, 20, [32.0, 32.0]);
    b.set(l, props::SCALE, Value::Vec3([200.0, 200.0, 100.0]));
    b.set(l, props::ROTATION_Z, Value::Scalar(90.0));
    mask(&mut b, l, MaskMode::Add, rect(0.0, 0.0, 10.0, 5.0), &[]);
    let (w, px) = render(&mut e, b.p(), c, 0);
    // x of the layer goes down, y to the left: 10 wide and 20 high, left of the middle. The
    // edge of the solid itself is soft at this size, so not right at it.
    for (x, y, v) in [
        (29, 35, 1.0),
        (22, 51, 1.0),
        (21, 40, 0.0),
        (31, 52, 0.0),
        (33, 40, 0.0),
    ] {
        check(&px, w, x, y, [v, v, v, 1.0]);
    }
}

/// With the shutter open the same drawing is looked up by every sample. While nothing moves
/// that has to look like a still, whatever the layer shows.
#[test]
fn motion_blur_of_things_that_stand_still() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let scene = |blur: bool, kind: u32| {
        let mut b = B::new();
        let c = b.comp(64, 48, [0.1, 0.2, 0.3]);
        b.motion_blur(
            c,
            MotionBlur {
                enabled: blur,
                samples: 5,
                ..MotionBlur::default()
            },
        );
        let l = match kind {
            0 => b.solid(c, [1.0, 0.8, 0.2, 1.0], 40, 30, [12.0, 8.0]),
            1 => {
                let l = b.layer(c, LayerKind::Shape, [30.0, 22.0]);
                shape(
                    &mut b,
                    l,
                    None,
                    ShapeKind::Ellipse,
                    &box_of([36.0, 24.0], [0.0, 0.0]),
                );
                shape(&mut b, l, None, fill(), &[color([1.0, 0.8, 0.2, 1.0])]);
                l
            }
            2 => {
                let text = LayerKind::Text {
                    text: "MM".into(),
                    letters: Default::default(),
                };
                let l = b.layer(c, text, [8.0, 36.0]);
                let size = Property::new(Value::Scalar(30.0));
                let path = mish_core::property::path(&[props::TEXT, props::FONT_SIZE]);
                b.ap(Command::InsertProperty {
                    at: l,
                    path,
                    prop: size,
                });
                l
            }
            _ => {
                let inner = b.comp(40, 30, [0.0; 3]);
                b.solid(inner, [1.0, 0.8, 0.2, 1.0], 40, 30, [0.0, 0.0]);
                b.layer(c, LayerKind::Comp { item: inner }, [12.0, 8.0])
            }
        };
        b.ap(Command::SetSwitch {
            at: l,
            switch: Switch::MotionBlur,
            on: true,
        });
        // A mask with an edge down the middle of what there is, in the layer's own space.
        let x = [20.0, 0.0, 26.0, 20.0][kind as usize];
        mask(&mut b, l, MaskMode::Add, rect(x, -60.0, 90.0, 90.0), &[]);
        let soft = (props::FEATHER, Value::Vec2([0.0, 8.0]));
        let y = [15.0, 0.0, -10.0, 15.0][kind as usize];
        mask(
            &mut b,
            l,
            MaskMode::Intersect,
            rect(-90.0, -60.0, 90.0, y),
            &[soft],
        );
        (b, c)
    };
    for kind in 0..4 {
        let [still, open] = [false, true].map(|blur| {
            let (b, c) = scene(blur, kind);
            render(&mut e, b.p(), c, 3).1
        });
        let far = |i: usize| (still[i] - open[i]).abs();
        let differ = (0..still.len()).filter(|i| far(*i) > 0.02).count();
        // Edges may be a little softer: they were drawn once and looked up again.
        assert!(
            differ < still.len() / 25,
            "source {kind}: {differ} of {}",
            still.len()
        );
        let mean = (0..still.len()).map(far).sum::<f32>() / still.len() as f32;
        assert!(mean < 0.004, "source {kind}: {mean}");
        let seen = still.chunks(4).filter(|p| p[0] > 0.5).count();
        assert!(seen > 40, "source {kind} is there: {seen}");
    }
}

/// A collapsed composition with a mask is one layer again, and an adjustment layer works
/// only where its masks let it.
#[test]
fn masks_of_collapsed_and_adjustment_layers() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let inner = b.comp(32, 32, [0.0; 3]);
    b.solid(inner, [1.0, 0.0, 0.0, 1.0], 32, 32, [0.0, 0.0]);
    let c = b.comp(32, 32, [0.0; 3]);
    let l = b.layer(c, LayerKind::Comp { item: inner }, [0.0, 0.0]);
    b.ap(Command::SetSwitch {
        at: l,
        switch: Switch::Collapse,
        on: true,
    });
    mask(&mut b, l, MaskMode::Add, rect(0.0, 0.0, 16.0, 32.0), &[]);
    let adjust = b.solid(c, [1.0; 4], 32, 32, [0.0, 0.0]);
    b.ap(Command::SetSwitch {
        at: adjust,
        switch: Switch::Adjustment,
        on: true,
    });
    b.ap(Command::SetBlendMode {
        at: adjust,
        mode: mish_core::layer::BlendMode::Difference,
    });
    mask(
        &mut b,
        adjust,
        MaskMode::Add,
        rect(0.0, 0.0, 32.0, 16.0),
        &[],
    );
    let (w, px) = render(&mut e, b.p(), c, 0);
    check(&px, w, 8, 24, [1.0, 0.0, 0.0, 1.0]);
    check(&px, w, 24, 24, [0.0, 0.0, 0.0, 1.0]);
    check(&px, w, 8, 8, [0.0, 0.0, 0.0, 1.0]);
}

#[test]
fn a_path_that_changes_is_drawn_as_it_is_now() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(32, 16, [0.0; 3]);
    let l = b.solid(c, [1.0; 4], 32, 16, [0.0, 0.0]);
    let m = mask(&mut b, l, MaskMode::Add, rect(0.0, 0.0, 4.0, 16.0), &[]);
    // A second later the same rectangle is wider, with a vertex more.
    let mut wide = rect(0.0, 0.0, 24.0, 16.0);
    wide.vertices.insert(1, [12.0, 0.0]);
    wide.in_tangents.push([0.0; 2]);
    wide.out_tangents.push([0.0; 2]);
    for (t, path) in [(0, rect(0.0, 0.0, 4.0, 16.0)), (S, wide)] {
        b.ap(Command::SetKey {
            at: l,
            path: Mask::prop(m, props::PATH),
            key: Keyframe::linear(Time(t), Value::Path(path), 1),
        });
    }
    let wide = |e: &mut mish_render::Engine, b: &B, frame: i64| {
        let (w, px) = render(e, b.p(), c, frame);
        (0..32).map(|x| at(&px, w, x, 8)[0]).sum::<f32>()
    };
    assert_eq!(wide(&mut e, &b, 0), 4.0);
    // Halfway in time, 30 frames a second.
    assert!((wide(&mut e, &b, 15) - 14.0).abs() < 0.01);
    assert_eq!(wide(&mut e, &b, 30), 24.0);
    assert_eq!(wide(&mut e, &b, 0), 4.0, "and back, from the cache");
}

/// Paths without an area, and numbers nobody means to give.
#[test]
fn degenerate_shapes_and_masks_draw_nothing_and_break_nothing() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let line = BezierPath {
        vertices: vec![[2.0, 2.0], [9.0, 9.0]],
        in_tangents: vec![[0.0; 2]; 2],
        out_tangents: vec![[0.0; 2]; 2],
        closed: true,
        feather: Vec::new(),
    };
    let dot = BezierPath {
        vertices: vec![[5.0, 5.0]],
        in_tangents: vec![[0.0; 2]],
        out_tangents: vec![[0.0; 2]],
        closed: true,
        feather: Vec::new(),
    };
    let huge = rect(-1e12, -1e12, 1e12, 1e12);
    for (path, left) in [
        (line, 0.0),
        (dot, 0.0),
        (BezierPath::default(), 1.0),
        (huge, 1.0),
    ] {
        for feather in [0.0, 5.0, 1e9] {
            let mut b = B::new();
            let c = b.comp(16, 16, [0.0; 3]);
            let l = b.solid(c, [1.0; 4], 16, 16, [0.0, 0.0]);
            let soft = (props::FEATHER, Value::Vec2([feather; 2]));
            mask(&mut b, l, MaskMode::Add, path.clone(), &[soft]);
            let (w, px) = render(&mut e, b.p(), c, 0);
            let v = at(&px, w, 8, 8)[0];
            assert!((v - left).abs() < 0.01, "{path:?} {feather}: {v}");
        }
    }
    let mut b = B::new();
    let c = b.comp(16, 16, [0.0; 3]);
    let l = b.layer(c, LayerKind::Shape, [0.0, 0.0]);
    shape(
        &mut b,
        l,
        None,
        ShapeKind::Rectangle,
        &box_of([0.0, 9.0], [8.0, 8.0]),
    );
    let many = [
        (props::POINTS, Value::Scalar(1e15)),
        (props::OUTER_RADIUS, Value::Scalar(0.0)),
    ];
    shape(&mut b, l, None, ShapeKind::Polygon { star: true }, &many);
    shape(&mut b, l, None, fill(), &[color([1.0; 4])]);
    let (_, px) = render(&mut e, b.p(), c, 0);
    assert!(px.chunks(4).all(|p| p[0] == 0.0));
}

/// The edge of a mask fades out as far as its vertices say, on the screen too: also of a
/// layer that is scaled, and together with a feather of the whole mask.
#[test]
fn a_mask_is_soft_by_its_vertices() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let left = |far: f64| 1.0 - (3.0 * far * far - 2.0 * far.powi(3));
    let mut soft = rect(20.0, 20.0, 44.0, 44.0);
    (0..4).for_each(|i| soft.set_feather(i, 8.0));
    let mut b = B::new();
    let c = b.comp(64, 64, [0.0; 3]);
    let l = b.solid(c, [1.0; 4], 64, 64, [0.0, 0.0]);
    let m = mask(&mut b, l, MaskMode::Add, soft.clone(), &[]);
    let (w, px) = render(&mut e, b.p(), c, 0);
    let red = |px: &[f32], x: usize, y: usize| f64::from(px[(y * w as usize + x) * 4]);
    for d in 0..10 {
        let want = left(((d as f64 + 0.5) / 8.0).min(1.0));
        for got in [red(&px, 32, 19 - d), red(&px, 44 + d, 32)] {
            assert!((got - want).abs() < 0.01, "{d}: {got}, not {want}");
        }
    }
    assert_eq!(red(&px, 32, 32), 1.0);
    // Half as large, half as far.
    b.set(l, props::SCALE, Value::Vec3([50.0, 50.0, 100.0]));
    let (_, px) = render(&mut e, b.p(), c, 0);
    let got = red(&px, 16, 8);
    assert!((got - left(1.5 / 4.0)).abs() < 0.01, "{got}");
    b.set(l, props::SCALE, Value::Vec3([100.0; 3]));
    // Inverted it is what was missing before.
    let whole = |b: &mut B, on: f64| {
        b.ap(Command::SetValue {
            at: l,
            path: Mask::prop(m, props::FEATHER),
            value: Value::Vec2([on; 2]),
        });
    };
    let before = render(&mut e, b.p(), c, 0).1;
    whole(&mut b, 6.0);
    let (_, both) = render(&mut e, b.p(), c, 0);
    // Softer still: the middle of the fading stays, its ends go further.
    assert!(red(&both, 32, 11) > red(&before, 32, 11));
    assert!((red(&both, 32, 16) - red(&before, 32, 16)).abs() < 0.05);
}

/// A mask whose path changes with every frame, in 4K, is ready within a frame of 30 a
/// second. Measured in release builds, where it says something:
///
/// `cargo test --release -p mish-render --test vector -- --nocapture in_4k`
#[test]
fn an_animated_mask_in_4k_keeps_up() {
    if cfg!(debug_assertions) {
        return;
    }
    let Some(mut e) = common::engine() else {
        return;
    };
    let gear = |deep: f64| {
        let corner = |i: usize| {
            let a = i as f64 / 40.0 * std::f64::consts::TAU;
            let r = if i.is_multiple_of(2) {
                1000.0
            } else {
                700.0 * deep
            };
            [1920.0 + r * 1.7 * a.cos(), 1080.0 + r * a.sin()]
        };
        BezierPath {
            vertices: (0..40).map(corner).collect(),
            in_tangents: vec![[20.0, -20.0]; 40],
            out_tangents: vec![[-20.0, 20.0]; 40],
            closed: true,
            feather: Vec::new(),
        }
    };
    for (what, feather, blur, by_vertex) in [
        ("sharp", 0.0, false, 0.0),
        ("feather of 40 px", 40.0, false, 0.0),
        ("feather of 400 px", 400.0, false, 0.0),
        ("sharp, 16 samples of motion blur", 0.0, true, 0.0),
        ("soft by vertex, up to 200 px", 0.0, false, 200.0),
    ] {
        let gear = |deep: f64| {
            let mut p = gear(deep);
            for i in 0..40 {
                p.set_feather(i, by_vertex * (i % 5) as f64 / 4.0);
            }
            p
        };
        let mut b = B::new();
        let c = b.comp(3840, 2160, [0.0; 3]);
        b.motion_blur(
            c,
            MotionBlur {
                enabled: blur,
                ..MotionBlur::default()
            },
        );
        let l = b.solid(c, [1.0, 0.5, 0.2, 1.0], 3840, 2160, [0.0, 0.0]);
        b.ap(Command::SetSwitch {
            at: l,
            switch: Switch::MotionBlur,
            on: true,
        });
        b.key(l, props::POSITION, Time(0), Value::Vec3([0.0; 3]));
        b.key(l, props::POSITION, Time(S), Value::Vec3([900.0, 0.0, 0.0]));
        let soft = (props::FEATHER, Value::Vec2([feather; 2]));
        let m = mask(&mut b, l, MaskMode::Add, gear(1.0), &[soft]);
        for (t, deep) in [(0, 1.0), (S, 0.4)] {
            b.ap(Command::SetKey {
                at: l,
                path: Mask::prop(m, props::PATH),
                key: Keyframe::linear(Time(t), Value::Path(gear(deep)), 1),
            });
        }
        keeps_up(&mut e, &b, c, what);
    }
}

/// Render the first frames of a composition and hold the time each takes to the budget.
fn keeps_up(e: &mut mish_render::Engine, b: &B, c: Id, what: &str) {
    let mut times = Vec::new();
    for frame in 0..24 {
        let t = mish_core::FrameRate::FPS_30.frame_to_time(frame);
        let start = std::time::Instant::now();
        let (s, none) = (Default::default(), mish_render::CancelToken::new());
        let f = e.render(b.p(), c, t, &s, &mish_render::NoMedia, &none);
        f.expect("render");
        let done = wgpu::PollType::wait_indefinitely();
        e.gpu().device.poll(done).expect("the GPU answers");
        // The first frames make pipelines and textures.
        if frame > 3 {
            times.push(start.elapsed().as_secs_f64() * 1000.0);
        }
    }
    times.sort_by(f64::total_cmp);
    let (median, worst) = (times[times.len() / 2], times[times.len() - 1]);
    println!("{what}: median {median:.1} ms, worst {worst:.1} ms");
    // A software GPU is not what this is about.
    if !e.gpu().describe().to_string().contains("Cpu") {
        assert!(median < 33.0, "{what}: {median:.1} ms");
    }
}

/// Four figures as large as the frame, each filled and stroked, all changing: the budget is
/// that of a frame at 30 fps.
#[test]
fn animated_shapes_in_4k_keep_up() {
    if cfg!(debug_assertions) {
        return;
    }
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(3840, 2160, [0.0; 3]);
    let l = b.layer(c, LayerKind::Shape, [1920.0, 1080.0]);
    for i in 0..4 {
        let group = ShapeKind::Group {
            items: Default::default(),
        };
        let g = shape(&mut b, l, None, group, &[]);
        let ellipse = shape(&mut b, l, Some(g), ShapeKind::Ellipse, &[]);
        for (t, size) in [(0, 2000.0), (S, 3600.0 - 300.0 * f64::from(i))] {
            b.ap(Command::SetKey {
                at: l,
                path: Shape::prop(ellipse, props::SIZE),
                key: Keyframe::linear(Time(t), Value::Vec2([size, size * 0.55]), 2),
            });
        }
        let line = ShapeKind::Stroke {
            paint: PaintKind::Color,
            cap: Default::default(),
            join: Default::default(),
            width: Default::default(),
        };
        let width = (props::STROKE_WIDTH, Value::Scalar(40.0));
        shape(&mut b, l, Some(g), line, &[color([1.0; 4]), width]);
        let part = (props::OPACITY, Value::Scalar(50.0));
        shape(
            &mut b,
            l,
            Some(g),
            fill(),
            &[color([0.2, 0.5, 0.9, 1.0]), part],
        );
    }
    keeps_up(&mut e, &b, c, "four figures, filled and stroked");
}
