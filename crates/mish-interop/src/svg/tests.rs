// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use mish_core::drawing::MaskMode;
use mish_core::drawing::{FillRule, PaintKind};
use mish_core::layer::MatteMode;
use mish_core::project::MotionBlur;
use mish_core::time::FLICKS_PER_SECOND;
use mish_core::{FrameRate, Project};
use mish_vector::kurbo::Affine;
use mish_vector::kurbo::{Point, Vec2};
use mish_vector::scene::GroupTransform;

/// A file of 200 by 100 with `inside` in it.
pub(super) fn svg(inside: &str) -> String {
    format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" xmlns:xlink="http://www.w3.org/1999/xlink" width="200" height="100" viewBox="0 0 200 100">{inside}</svg>"#
    )
}

pub(super) fn like() -> CompSettings {
    CompSettings {
        width: 1,
        height: 1,
        pixel_aspect: [4, 3],
        frame_rate: FrameRate::FPS_25,
        duration: Time(3 * FLICKS_PER_SECOND),
        start_time: Time::ZERO,
        background: [0.5; 3],
        motion_blur: MotionBlur::default(),
    }
}

/// Read a file and put it into an empty project, which has to take all of it.
pub(super) fn put_file(file: &[u8]) -> Result<(Drawing, Project), Error> {
    let mut p = Project::new();
    let comp = p.peek_id();
    let d = read(file, &Names::default())?;
    let pictures = vec![Some(Footage::file("a.png")); d.pictures.len()];
    for c in d.commands(comp, "drawing", None, &like(), &pictures) {
        c.apply(&mut p)
            .unwrap_or_else(|e| panic!("the project refuses {c:?}: {e}"));
    }
    mish_core::validate::project(&p).expect("a sound project");
    let c = p.comp(comp).expect("the composition");
    assert_eq!(c.order.len(), d.layers.len());
    for (id, l) in c.order.iter().zip(&d.layers) {
        assert_eq!(id.0, comp.0 + l.id.0, "the topmost first");
    }
    assert_eq!(p.peek_id().0, comp.0 + d.ids, "as many as it says");
    Ok((d, p))
}

pub(super) fn put(inside: &str) -> Drawing {
    put_file(svg(inside).as_bytes()).expect("reads").0
}

/// The shapes of a layer as text: a line for each, deeper ones further in.
pub(super) fn tree(l: &Drawn) -> String {
    fn go(items: &Vector<Shape>, depth: usize, out: &mut String) {
        for s in items {
            let kind = match &s.kind {
                ShapeKind::Group { .. } => "group",
                ShapeKind::Path => "path",
                ShapeKind::Fill { paint, .. } => match paint {
                    PaintKind::Color => "fill",
                    PaintKind::Linear => "fill linear",
                    PaintKind::Radial => "fill radial",
                },
                ShapeKind::Stroke { .. } => "stroke",
                _ => "other",
            };
            let named = matches!(s.kind, ShapeKind::Group { .. });
            let name = if named {
                format!(" {}", s.name)
            } else {
                String::new()
            };
            out.push_str(&format!("{}{kind}{name}\n", "  ".repeat(depth)));
            if let Some(inner) = s.items() {
                go(inner, depth + 1, out);
            }
        }
    }
    let mut out = String::new();
    go(&l.shapes, 0, &mut out);
    out
}

pub(super) fn find<'a>(l: &'a Drawn, name: &str) -> &'a Shape {
    let all = l.shapes.iter().flat_map(|s| s.walk());
    let mut named = all.filter(|s| s.name == name);
    named.next().unwrap_or_else(|| panic!("no shape {name}"))
}

pub(super) fn value(l: &Drawn, shape: &Shape, name: &str) -> Value {
    let p = l.props.get(&Shape::prop(shape.id, name));
    p.unwrap_or_else(|| panic!("{} has no {name}", shape.name))
        .value
        .clone()
}

pub(super) fn numbers(l: &Drawn, shape: &Shape, name: &str) -> Vec<f64> {
    value(l, shape, name).components()
}

/// The map that the values of a group make.
fn map_of(l: &Drawn, group: &Shape) -> Affine {
    let two = |name| {
        let v = numbers(l, group, name);
        [v[0], v[1]]
    };
    GroupTransform {
        anchor: two(props::ANCHOR),
        position: two(props::POSITION),
        scale: two(props::SCALE),
        rotation: numbers(l, group, props::ROTATION_Z)[0],
        skew: numbers(l, group, props::SKEW)[0],
        skew_axis: numbers(l, group, props::SKEW_AXIS)[0],
    }
    .affine()
}

fn close(a: Affine, b: Affine) -> bool {
    let (a, b) = (a.as_coeffs(), b.as_coeffs());
    a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6)
}

pub(super) fn left_out(d: &Drawing) -> Vec<(What, usize)> {
    d.left_out.iter().map(|l| (l.what, l.times)).collect()
}

#[test]
fn a_figure_is_a_group_of_its_paths_its_stroke_and_its_fill() {
    let d = put(
        r##"<rect id="box" x="10" y="10" width="30" height="20" fill="#ff0000" stroke="#000" stroke-width="2"/>
        <path id="ring" fill-rule="evenodd" d="M60 10h30v30h-30z M70 20h10v10h-10z" fill="#00f" fill-opacity="0.25"/>
        <circle id="first-the-line" r="5" fill="#fff" stroke="#000" paint-order="stroke"/>"##,
    );
    assert_eq!(d.size, [200.0, 100.0]);
    assert!(d.left_out.is_empty());
    let [l] = d.layers.as_slice() else {
        panic!("one layer, not {}", d.layers.len())
    };
    // The last of the file is the topmost; a stroke lies over its fill unless it says otherwise.
    let expected = "group first-the-line\n  path\n  fill\n  stroke\n\
                    group ring\n  path\n  path\n  fill\n\
                    group box\n  path\n  stroke\n  fill\n";
    assert_eq!(tree(l), expected);
    let (box_, ring) = (find(l, "box"), find(l, "ring"));
    let parts =
        |s: &'_ Shape| -> Vec<Shape> { s.items().expect("a group").iter().cloned().collect() };
    let (path, stroke, fill) = (&parts(box_)[0], &parts(box_)[1], &parts(box_)[2]);
    let Value::Path(outline) = value(l, path, props::PATH) else {
        panic!("a path")
    };
    assert!(outline.closed && outline.is_well_formed());
    assert_eq!(
        outline.vertices,
        [[10.0, 10.0], [40.0, 10.0], [40.0, 30.0], [10.0, 30.0]]
    );
    assert_eq!(numbers(l, fill, props::COLOR), [1.0, 0.0, 0.0, 1.0]);
    assert_eq!(numbers(l, fill, props::OPACITY), [100.0]);
    assert_eq!(numbers(l, stroke, props::STROKE_WIDTH), [2.0]);
    assert_eq!(numbers(l, stroke, props::DASH), [0.0], "one line");
    let hole = &parts(ring)[2];
    assert!(matches!(
        hole.kind,
        ShapeKind::Fill {
            rule: FillRule::EvenOdd,
            ..
        }
    ));
    assert_eq!(numbers(l, hole, props::OPACITY), [25.0]);
}

#[test]
fn a_group_is_where_the_file_put_it() {
    let maps = [
        (
            "translate(10 20) rotate(30) scale(2 3)",
            Affine::translate((10.0, 20.0))
                * Affine::rotate(30f64.to_radians())
                * Affine::scale_non_uniform(2.0, 3.0),
        ),
        (
            "matrix(0.8 0.2 -0.3 0.9 100 14)",
            Affine::new([0.8, 0.2, -0.3, 0.9, 100.0, 14.0]),
        ),
        ("skewX(25)", Affine::skew(25f64.to_radians().tan(), 0.0)),
        (
            "skewY(-40) translate(3 4)",
            Affine::skew(0.0, (-40f64).to_radians().tan()) * Affine::translate((3.0, 4.0)),
        ),
        ("scale(-1 1)", Affine::scale_non_uniform(-1.0, 1.0)),
        (
            "rotate(200) scale(1 -2)",
            Affine::rotate(200f64.to_radians()) * Affine::scale_non_uniform(1.0, -2.0),
        ),
    ];
    for (text, map) in maps {
        let d = put(&format!(
            r#"<g id="pair" transform="{text}"><rect width="5" height="5"/><circle r="4"/></g>"#
        ));
        let l = &d.layers[0];
        assert_eq!(
            tree(l),
            "group pair\n  group Shape 2\n    path\n    fill\n  group Shape 1\n    path\n    fill\n"
        );
        let got = map_of(l, find(l, "pair"));
        assert!(close(got, map), "{text}: {got:?}, not {map:?}");
    }
    // A figure alone in a group is one group with the name and the place of both.
    let d = put(
        r#"<g id="one" transform="translate(5 6)"><rect transform="scale(2)" width="5" height="5"/></g>"#,
    );
    let l = &d.layers[0];
    assert_eq!(tree(l), "group one\n  path\n  fill\n");
    let map = Affine::translate((5.0, 6.0)) * Affine::scale(2.0);
    assert!(close(map_of(l, find(l, "one")), map));
    // What is pressed flat draws nothing, and is no reason to stop.
    let d = put(
        r#"<g transform="scale(0 1)"><rect width="5" height="5"/></g><rect id="there" width="5" height="5"/>"#,
    );
    assert_eq!(tree(&d.layers[0]), "group there\n  path\n  fill\n");
}

#[test]
fn a_view_box_of_another_size_is_the_place_of_everything() {
    let file = r#"<svg xmlns="http://www.w3.org/2000/svg" width="400" height="100" viewBox="0 0 100 50"><rect id="r" x="10" width="20" height="50"/></svg>"#;
    let (d, _) = put_file(file.as_bytes()).expect("reads");
    assert_eq!(d.size, [400.0, 100.0]);
    let l = &d.layers[0];
    // The view box is fitted in and put in the middle: twice as large, 100 to the right.
    let map = Affine::translate((100.0, 0.0)) * Affine::scale(2.0);
    assert!(
        close(map_of(l, find(l, "r")), map),
        "{:?}",
        map_of(l, find(l, "r"))
    );
}

#[test]
fn a_gradient_keeps_its_bands_under_any_map() {
    let by = Affine::new([2.0, 0.5, -1.0, 3.0, 10.0, 20.0]);
    let (from, along) = (Point::new(1.0, 2.0), Vec2::new(3.0, 1.0));
    let (a, b) = paint::ends(by, from, along).expect("it has a length");
    for p in [(0.0, 0.0), (1.0, 2.0), (4.0, 3.0), (-7.0, 5.5), (2.5, -9.0)] {
        let p = Point::new(p.0, p.1);
        let there = (p - from).dot(along) / along.hypot2();
        let q = by * p;
        let here = (q - a).dot(b - a) / (b - a).hypot2();
        assert!((there - here).abs() < 1e-9, "{p:?}: {there} and {here}");
    }
    assert!(paint::ends(by, from, Vec2::ZERO).is_none());
    // In a file: the ends of a gradient measured by the box of its figure.
    let d = put(
        r##"<defs><linearGradient id="g" x1="0" y1="0" x2="1" y2="0"><stop offset="0" stop-color="#f00"/><stop offset="1" stop-color="#00f" stop-opacity="0.5"/></linearGradient></defs>
        <rect id="r" x="10" y="20" width="100" height="40" fill="url(#g)"/>"##,
    );
    let l = &d.layers[0];
    assert_eq!(tree(l), "group r\n  path\n  fill linear\n");
    let fill = &find(l, "r").items().expect("a group")[1];
    let (start, end) = (numbers(l, fill, props::START), numbers(l, fill, props::END));
    assert!(
        (start[0] - 10.0).abs() < 1e-6 && (end[0] - 110.0).abs() < 1e-6,
        "{start:?} {end:?}"
    );
    assert!((start[1] - end[1]).abs() < 1e-6, "it goes straight across");
    let Value::Gradient(g) = value(l, fill, props::GRADIENT) else {
        panic!("a gradient")
    };
    assert!(g.is_well_formed());
    assert_eq!(g.stops[1].color, [0.0, 0.0, 1.0, 0.5]);
}

#[test]
fn a_radial_gradient_that_is_not_round_has_a_space_of_its_own() {
    let defs = r##"<defs><radialGradient id="g" cx="0.5" cy="0.5" r="0.5"><stop offset="0" stop-color="#fff"/><stop offset="1" stop-color="#f00"/></radialGradient></defs>"##;
    // A square box: round, and nothing is needed.
    let d = put(&format!(
        r#"{defs}<rect id="r" x="10" y="10" width="40" height="40" fill="url(#g)"/>"#
    ));
    let l = &d.layers[0];
    assert!(close(map_of(l, find(l, "r")), Affine::IDENTITY));
    let fill = &find(l, "r").items().expect("a group")[1];
    assert_eq!(numbers(l, fill, props::START), [30.0, 30.0]);
    assert_eq!(numbers(l, fill, props::END), [50.0, 30.0]);
    // A wide box: the group is stretched, and the path is pressed together in it by as much.
    let d = put(&format!(
        r#"{defs}<rect id="r" x="10" y="10" width="80" height="40" fill="url(#g)"/>"#
    ));
    let l = &d.layers[0];
    assert_eq!(tree(l), "group r\n  path\n  fill radial\n");
    let group = find(l, "r");
    let map = map_of(l, group);
    assert!(!close(map, Affine::IDENTITY));
    let Value::Path(outline) = value(l, &group.items().expect("a group")[0], props::PATH) else {
        panic!("a path")
    };
    let first = map * Point::new(outline.vertices[0][0], outline.vertices[0][1]);
    assert!((first - Point::new(10.0, 10.0)).hypot() < 1e-6, "{first:?}");
    assert!(d.left_out.is_empty());
    // With a line the paths are there twice: the line must not be stretched with the fill.
    let d = put(&format!(
        r#"{defs}<rect id="r" x="10" y="10" width="80" height="40" fill="url(#g)" stroke="black"/>"#
    ));
    let l = &d.layers[0];
    assert_eq!(
        tree(l),
        "group r\n  group Stroke\n    path\n    stroke\n  group Fill\n    path\n    fill radial\n"
    );
    // On a line it cannot be kept, and that is said.
    let d = put(&format!(
        r#"{defs}<rect id="r" x="10" y="10" width="80" height="40" fill="none" stroke="url(#g)"/>"#
    ));
    assert_eq!(left_out(&d), [(What::StretchedLine, 1)]);
}

#[test]
fn what_is_transparent_as_a_whole_is_a_layer() {
    // Two fills over each other.
    let d = put(
        r##"<rect id="below" width="9" height="9"/><g id="pair" opacity="0.5"><rect width="50" height="50" fill="red"/><rect x="20" width="50" height="50" fill="blue"/></g><rect id="above" width="9" height="9"/>"##,
    );
    let names: Vec<(&str, f64)> = d
        .layers
        .iter()
        .map(|l| (l.name.as_str(), l.opacity))
        .collect();
    assert_eq!(names, [("Shapes 3", 1.0), ("pair", 0.5), ("Shapes 1", 1.0)]);
    assert_eq!(tree(&d.layers[0]), "group above\n  path\n  fill\n");
    let pair = &d.layers[1];
    assert_eq!(
        numbers(pair, find(pair, "pair"), props::OPACITY),
        [100.0],
        "not twice"
    );
    assert!(d.left_out.is_empty());
    // One fill is as transparent as its group, and a fill with its line is not.
    let d = put(r##"<g opacity="0.5"><rect id="one" width="50" height="50" fill="red"/></g>"##);
    assert_eq!(d.layers.len(), 1);
    assert_eq!(d.layers[0].opacity, 1.0);
    assert_eq!(
        numbers(&d.layers[0], find(&d.layers[0], "one"), props::OPACITY),
        [50.0]
    );
    let d = put(
        r##"<rect id="lined" width="50" height="50" fill="red" stroke="blue" opacity="0.5"/>"##,
    );
    assert_eq!((d.layers.len(), d.layers[0].opacity), (1, 0.5));
    // A transparent group in a transparent group: the outer one is a picture of its own.
    let d = put(
        r##"<g id="outer" opacity="0.8"><rect width="90" height="40"/><g id="inner" opacity="0.5"><rect width="40" height="20" fill="red"/><rect x="30" width="40" height="20" fill="blue"/></g></g>"##,
    );
    let names: Vec<(&str, f64)> = d
        .layers
        .iter()
        .map(|l| (l.name.as_str(), l.opacity))
        .collect();
    assert_eq!(names, [("outer", 0.8)]);
    let [sheet] = d.sheets.as_slice() else {
        panic!("one sheet, not {}", d.sheets.len())
    };
    assert_eq!(d.layers[0].kind, Kind::Sheet(sheet.id));
    let names: Vec<(&str, f64)> = sheet
        .layers
        .iter()
        .map(|l| (l.name.as_str(), l.opacity))
        .collect();
    assert_eq!(names, [("inner", 0.5), ("Shapes 1", 1.0)]);
    assert!(d.left_out.is_empty());
}

#[test]
fn a_group_blended_in_another_way_is_a_layer() {
    let d = put(
        r##"<rect width="200" height="100" fill="#888"/><g id="darker" style="mix-blend-mode:multiply"><rect width="50" height="50" fill="red"/></g>"##,
    );
    let modes: Vec<(&str, BlendMode)> = d
        .layers
        .iter()
        .map(|l| (l.name.as_str(), l.blend))
        .collect();
    assert_eq!(
        modes,
        [
            ("darker", BlendMode::Multiply),
            ("Shapes 1", BlendMode::Normal)
        ]
    );
    assert!(d.left_out.is_empty());
}

#[test]
fn a_clip_is_the_masks_of_a_layer() {
    let defs = r##"<defs>
        <clipPath id="frame"><rect width="200" height="100"/></clipPath>
        <clipPath id="two"><circle cx="50" cy="50" r="30"/><rect x="100" width="50" height="50"/></clipPath>
        <clipPath id="half" clip-path="url(#two)"><rect width="200" height="40"/></clipPath>
        <clipPath id="moved" transform="translate(100 0)"><rect width="10" height="10"/></clipPath>
        <clipPath id="holed"><path d="M0 0h90v90h-90z M20 20h50v50h-50z" clip-rule="evenodd"/></clipPath>
    </defs>"##;
    // The frame of the picture cuts nothing: the composition ends there anyway.
    let d = put(&format!(
        r#"{defs}<g clip-path="url(#frame)"><rect id="a" width="10" height="10"/></g>"#
    ));
    assert_eq!((d.layers.len(), d.layers[0].masks.len()), (1, 0));
    // Two outlines clip together; what is not clipped stays in layers of its own, in order.
    let d = put(&format!(
        r#"{defs}<rect id="a" width="10" height="10"/><g id="cut" clip-path="url(#two)"><rect width="200" height="100"/></g><rect id="e" width="10" height="10"/>"#
    ));
    let masks: Vec<usize> = d.layers.iter().map(|l| l.masks.len()).collect();
    assert_eq!(masks, [0, 2, 0]);
    let cut = &d.layers[1];
    assert_eq!(cut.name, "cut");
    assert!(cut.masks.iter().all(|m| m.mode == MaskMode::Add));
    // A clip of a clip cuts what the other left; the one of several outlines comes first.
    let d = put(&format!(
        r#"{defs}<rect id="r" width="200" height="100" clip-path="url(#half)"/>"#
    ));
    let modes: Vec<MaskMode> = d.layers[0].masks.iter().map(|m| m.mode).collect();
    assert_eq!(modes, [MaskMode::Add, MaskMode::Add, MaskMode::Intersect]);
    // A clip is where its own transform and that of what it cuts put it.
    let d = put(&format!(
        r#"{defs}<g transform="translate(0 50)"><rect id="r" width="200" height="50" clip-path="url(#moved)"/></g>"#
    ));
    let l = &d.layers[0];
    let Some(Value::Path(outline)) = l
        .props
        .get(&Mask::prop(l.masks[0].id, props::PATH))
        .map(|p| p.value.clone())
    else {
        panic!("a mask with a path")
    };
    assert_eq!(outline.vertices[0], [100.0, 50.0]);
    assert_eq!(outline.vertices[2], [110.0, 60.0]);
    // A hole in a clip cannot be said with masks that add up: the clip is a layer that cuts.
    let d = put(&format!(
        r#"{defs}<rect id="r" width="200" height="100" clip-path="url(#holed)"/>"#
    ));
    assert!(d.left_out.is_empty());
    let [cut, r] = d.layers.as_slice() else {
        panic!("two layers, not {}", d.layers.len())
    };
    assert_eq!((cut.seen, r.seen, r.masks.len()), (false, true, 0));
    let matte = r.matte.expect("a matte");
    assert_eq!((matte.layer, matte.mode), (cut.id, MatteMode::Alpha));
    // A clip of nothing hides everything in it, and nothing else.
    let d = put(&format!(
        r#"{defs}<clipPath id="none"/><rect id="gone" width="9" height="9" clip-path="url(#none)"/><rect id="there" width="9" height="9"/>"#
    ));
    assert_eq!(tree(&d.layers[0]), "group there\n  path\n  fill\n");
}

#[test]
fn an_open_clip_and_one_of_two_points_cut_as_closed_ones() {
    let mask = |outline: &str| {
        let d = put(&format!(
            r#"<clipPath id="c">{outline}</clipPath><rect id="r" width="200" height="100" clip-path="url(#c)"/>"#
        ));
        assert!(d.left_out.is_empty(), "{outline}");
        let l = &d.layers[0];
        assert_eq!(l.masks.len(), 1, "{outline}");
        let p = l.props.get(&Mask::prop(l.masks[0].id, props::PATH));
        let Some(Value::Path(p)) = p.map(|p| p.value.clone()) else {
            panic!("a mask with a path")
        };
        assert!(p.closed && p.is_well_formed(), "{outline}");
        p
    };
    assert_eq!(mask(r#"<path d="M10 10H90V90H10"/>"#).vertices.len(), 4);
    // The end is where it began, without saying that it is closed.
    assert_eq!(mask(r#"<path d="M10 10H90V90H10V10"/>"#).vertices.len(), 4);
    let leaf = mask(r#"<path d="M0 0C20-30 80-30 100 0C80 30 20 30 0 0Z"/>"#);
    assert_eq!(leaf.vertices.len(), 2);
    assert_eq!(leaf.in_tangents[0], [20.0, 30.0]);
    // A line has nothing inside it: what it clips is gone.
    let d = put(
        r#"<clipPath id="c"><path d="M0 0L90 90"/></clipPath><rect width="9" height="9" clip-path="url(#c)"/><rect id="there" width="9" height="9"/>"#,
    );
    assert_eq!(tree(&d.layers[0]), "group there\n  path\n  fill\n");
}

#[test]
fn a_clip_in_a_moved_group_is_moved_with_it() {
    let d = put(
        r#"<clipPath id="c"><rect width="10" height="10"/></clipPath>
        <g id="outer" transform="translate(50 20) scale(2)"><rect id="a" width="5" height="5"/>
        <g id="inner" transform="translate(5 0)"><rect id="b" width="5" height="5"/><rect id="r" width="40" height="40" clip-path="url(#c)"/></g></g>"#,
    );
    let l = d
        .layers
        .iter()
        .find(|l| !l.masks.is_empty())
        .expect("a clip");
    let p = l.props.get(&Mask::prop(l.masks[0].id, props::PATH));
    let Some(Value::Path(p)) = p.map(|p| p.value.clone()) else {
        panic!("a mask with a path")
    };
    let corners = [p.vertices[0], p.vertices[2]];
    assert_eq!(corners, [[60.0, 20.0], [80.0, 40.0]]);
    // The frame of a symbol is where the symbol is, and it cuts.
    let d = put(
        r##"<symbol id="s"><circle r="40"/></symbol><use xlink:href="#s" transform="translate(50 50)"/>"##,
    );
    assert_eq!(d.layers[0].masks.len(), 1, "not the frame of the picture");
}

#[test]
fn what_blends_in_a_group_of_its_own_stays_there() {
    let red =
        r#"<rect id="red" width="60" height="60" fill="red" style="mix-blend-mode:multiply"/>"#;
    let grey = r##"<rect width="100" height="100" fill="#888"/>"##;
    let modes = |inside: &str| {
        let d = put(inside);
        let modes: Vec<BlendMode> = d.layers.iter().map(|l| l.blend).collect();
        (modes, left_out(&d))
    };
    // Alone in its group it has nothing to blend with.
    let (got, left) = modes(&format!(r#"{grey}<g style="isolation:isolate">{red}</g>"#));
    assert_eq!(got, [BlendMode::Normal; 2]);
    assert!(left.is_empty());
    // So it has as the first of the picture.
    assert_eq!(modes(red).0, [BlendMode::Normal]);
    // With something else of its group it is a picture of its own, and blends only there.
    let (got, left) = modes(&format!(
        r#"{grey}<g style="isolation:isolate"><g opacity="0.5"><rect width="9" height="9"/>{red}</g></g>"#
    ));
    assert_eq!(got, [BlendMode::Normal; 2]);
    assert!(left.is_empty(), "{left:?}");
    // Without a group of its own it blends with all that is under it.
    let (got, left) = modes(&format!("{grey}<g>{red}</g>"));
    assert_eq!(got, [BlendMode::Multiply, BlendMode::Normal]);
    assert!(left.is_empty());
}

#[test]
fn a_small_file_does_not_grow_without_a_limit() {
    let reading = |file: &str| read(file.as_bytes(), &Names::default());
    let of = |dtd: &str, inside: &str| format!("<!DOCTYPE svg [{dtd}]>{}", svg(inside));
    // As Illustrator does it: a name for a namespace.
    let plain = of(
        r#"<!ENTITY ns "http://www.w3.org/2000/svg"><!ENTITY wide '40'>"#,
        r#"<rect xmlns="&ns;" width="&wide;" height="5"/>"#,
    );
    assert!(reading(&plain).is_ok());
    // Entities in entities, a long one named often, and one of many elements.
    let nested = of(
        &format!(
            r#"<!ENTITY b "{}"><!ENTITY a "{}">"#,
            "<g/>".repeat(15_000),
            "&b;".repeat(255)
        ),
        &"&a;".repeat(100),
    );
    assert!(matches!(reading(&nested), Err(Error::NotSvg(_))));
    let long = of(
        &format!(r#"<!ENTITY a "{}">"#, "x".repeat(100_000)),
        &"<g id=\"&a;\"/>".repeat(1000),
    );
    assert!(matches!(reading(&long), Err(Error::TooLarge(_))));
    let many = of(
        &format!(r#"<!ENTITY a "{}">"#, "<g/>".repeat(10_000)),
        &"&a;".repeat(1000),
    );
    assert!(matches!(reading(&many), Err(Error::NotSvg(_))));
    // A clip of many points for many layers in many groups.
    let points: String = (0..20_000)
        .map(|i| format!("L{} {}", i % 200, i % 97))
        .collect();
    let file = svg(&format!(
        r#"<clipPath id="c"><path d="M0 0{points}"/></clipPath>{}{}{}"#,
        r#"<g clip-path="url(#c)">"#.repeat(100),
        r#"<rect width="9" height="9"/><rect width="9" height="9" style="mix-blend-mode:screen"/>"#
            .repeat(100),
        "</g>".repeat(100),
    ));
    let d = reading(&file).expect("reads");
    assert!(
        d.left_out.iter().any(|l| l.what == What::Clip),
        "and says so"
    );
    let points: usize = d.layers.iter().map(|l| l.masks.len() * 20_000).sum();
    assert!(points <= 2 * MAX_CLIP_POINTS, "{points}");
    // Flat, far past the limit.
    let flat = svg(&r#"<rect width="1" height="1"/>"#.repeat(MAX_SHAPES * 2));
    assert_eq!(reading(&flat), Err(Error::TooManyShapes));
}

#[test]
fn numbers_no_project_takes_are_refused_here() {
    let deep = format!(
        r#"{}<rect width="5" height="5"/>{}"#,
        r#"<g transform="scale(1e38 2e-7)">"#.repeat(8),
        "</g>".repeat(8)
    );
    // Either it is no drawing, or the project takes what comes of it.
    if let Err(e) = put_file(svg(&deep).as_bytes()) {
        assert!(matches!(e, Error::NotSvg(_) | Error::Empty), "{e}");
    }
    let wide = r#"<svg xmlns="http://www.w3.org/2000/svg" width="40000" height="10"><rect width="5" height="5"/></svg>"#;
    assert!(matches!(put_file(wide.as_bytes()), Err(Error::TooWide)));
}

#[test]
fn a_file_copied_from_a_page_has_no_namespace() {
    // The font comes with the program: with one that is not here the text would be outlines.
    let file = r#"<svg width="100" height="100"><rect width="9" height="9"/><text id="t" y="20" font-family="IBM Plex Sans">hi</text></svg>"#;
    let (d, _) = put_file(file.as_bytes()).expect("reads");
    assert_eq!(d.layers.len(), 2, "the figure and the text");
}

#[test]
fn a_line_keeps_its_ends_its_corners_and_its_dashes() {
    let d = put(
        r##"<path id="a" d="M0 0L50 50" fill="none" stroke="#000" stroke-width="3.5" stroke-linecap="round" stroke-linejoin="bevel" stroke-miterlimit="7" stroke-dasharray="12 6" stroke-dashoffset="4"/>
        <path id="b" d="M0 0L50 50" fill="none" stroke="#000" stroke-dasharray="5 0"/>
        <path id="c" d="M0 0L50 50" fill="none" stroke="#000" stroke-dasharray="8 2 1 2"/>"##,
    );
    let l = &d.layers[0];
    let line = |name: &str| find(l, name).items().expect("a group")[1].clone();
    let a = line("a");
    assert!(matches!(
        a.kind,
        ShapeKind::Stroke {
            cap: mish_core::drawing::LineCap::Round,
            join: mish_core::drawing::LineJoin::Bevel,
            ..
        }
    ));
    for (name, want) in [
        (props::STROKE_WIDTH, 3.5),
        (props::MITER_LIMIT, 7.0),
        (props::DASH, 12.0),
        (props::GAP, 6.0),
        (props::DASH_OFFSET, 4.0),
    ] {
        assert_eq!(numbers(l, &a, name), [want], "{name}");
    }
    // Dashes without gaps are one line; here a dash without a gap would have one as long.
    assert_eq!(numbers(l, &line("b"), props::DASH), [0.0]);
    // Dashes of two lengths are two lines, each with the other one in its gap.
    let items = find(l, "c").items().expect("a group").clone();
    let said = |i: usize, name: &str| numbers(l, &items[i], name)[0];
    let dashes: Vec<[f64; 3]> = (1..items.len())
        .map(|i| [props::DASH, props::GAP, props::DASH_OFFSET].map(|n| said(i, n)))
        .collect();
    assert_eq!(dashes, [[8.0, 5.0, 0.0], [1.0, 12.0, -10.0]]);
    assert!(d.left_out.is_empty());
    let many: String = (1..40).map(|i| format!("{i} ")).collect();
    let d = put(&format!(
        r##"<path id="a" d="M0 0L50 50" fill="none" stroke="#000" stroke-dasharray="{many}"/>"##
    ));
    assert_eq!(left_out(&d), [(What::Dashes, 1)]);
}

#[test]
fn what_does_not_come_over_is_counted() {
    let d = put(r##"<defs>
            <filter id="f"><feTurbulence baseFrequency="0.1" result="n"/><feDisplacementMap in="SourceGraphic" in2="n" scale="5"/></filter>
            <radialGradient id="off" cx="0.5" cy="0.5" r="0.5" fx="0.2" fy="0.2" spreadMethod="reflect"><stop offset="0" stop-color="#fff"/><stop offset="1"/></radialGradient>
        </defs>
        <text x="10" y="20" font-family="No Such Font">words</text>
        <text id="leaning" x="10" y="20" rotate="20" font-family="IBM Plex Sans">words</text>
        <image id="photo" width="10" height="10" xlink:href="data:image/png;base64,iVBORw0KGgo="/>
        <image width="10" height="10" xlink:href="/etc/hosts"/>
        <rect id="soft" width="40" height="40" filter="url(#f)"/>
        <rect id="lit" width="40" height="40" fill="url(#off)"/>"##);
    assert_eq!(
        left_out(&d),
        [
            (What::Text, 1),
            (What::Font, 1),
            (What::Picture, 2),
            (What::Filter, 1),
            (What::FocalPoint, 1),
            (What::Spread, 1),
        ]
    );
    let named = |what| {
        d.left_out
            .iter()
            .find(|l| l.what == what)
            .map(|l| l.at.as_str())
    };
    assert_eq!(named(What::Font), Some("No Such Font"));
    assert_eq!(named(What::Text), Some("leaning"));
    assert_eq!(named(What::Filter), Some("soft"));
    // They are there all the same, without their extras.
    let l = &d.layers[0];
    assert!(tree(l).starts_with("group lit\n  path\n  fill radial\ngroup soft\n  path\n  fill\n"));
}

#[test]
fn a_box_that_a_filter_paints_over_is_drawn_as_it_says() {
    let d = put(r##"<defs>
            <filter id="flood"><feFlood flood-color="#0a0"/></filter>
            <filter id="clouds"><feTurbulence baseFrequency="0.1"/></filter>
            <filter id="soft" x="-1" y="-1" width="3" height="3"><feGaussianBlur stdDeviation="3"/></filter>
        </defs>
        <rect id="soft-one" width="40" height="40" filter="url(#soft)"/>
        <rect id="stand-in" width="200" height="100" filter="url(#flood)"/>
        <rect id="gone" width="200" height="100" filter="url(#clouds)"/>"##);
    assert_eq!(left_out(&d), [(What::Filter, 1)]);
    let [flood, soft] = d.layers.as_slice() else {
        panic!("two layers, not {}", d.layers.len())
    };
    assert_eq!(soft.effects[0].kind, "gaussian_blur");
    assert_eq!((flood.name.as_str(), flood.effects.len()), ("stand-in", 0));
    let green = flood.shapes[0].items().expect("a group")[1].clone();
    let color = numbers(flood, &green, props::COLOR);
    let near = |(a, b): (&f64, f64)| (a - b).abs() < 1e-6;
    assert!(
        color.iter().zip([0.0, 2.0 / 3.0, 0.0, 1.0]).all(near),
        "{color:?}"
    );
}

#[test]
fn names_are_those_of_the_file_or_those_given() {
    let names = Names {
        layer: "Фигуры",
        group: "Группа",
        shape: "Фигура",
        path: "Контур",
        fill: "Заливка",
        stroke: "Обводка",
        clip: "Обрезка",
        ..Names::default()
    };
    let file = svg(
        r#"<rect width="5" height="5" stroke="black"/><g transform="translate(1 1)"><rect width="5" height="5"/><rect width="5" height="5"/></g><rect id="  named&#10;twice " width="5" height="5"/>"#,
    );
    let d = read(file.as_bytes(), &names).expect("reads");
    let l = &d.layers[0];
    assert_eq!(l.name, "Фигуры");
    let all: Vec<&str> = l
        .shapes
        .iter()
        .flat_map(|s| s.walk())
        .map(|s| s.name.as_str())
        .collect();
    assert_eq!(
        all,
        [
            "namedtwice",
            "Контур",
            "Заливка",
            "Группа",
            "Фигура 3",
            "Контур",
            "Заливка",
            "Фигура 2",
            "Контур",
            "Заливка",
            "Фигура 1",
            "Контур",
            "Обводка",
            "Заливка"
        ]
    );
    // Ids count from that of the composition, none twice.
    let mut ids: Vec<u64> = l
        .shapes
        .iter()
        .flat_map(|s| s.walk())
        .map(|s| s.id.0)
        .collect();
    ids.push(l.id.0);
    ids.sort_unstable();
    assert_eq!(ids.first(), Some(&1));
    assert_eq!(ids.last(), Some(&(d.ids - 1)));
    assert!(ids.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn numbers_do_not_grow_digits_on_the_way() {
    for (given, want) in [
        (0.1f32, 0.1),
        (12345.678, 12345.68),
        (-0.000123, -0.000123),
        (1e30, 1e30),
        (0.0, 0.0),
        (f32::NAN, 0.0),
    ] {
        assert_eq!(paint::wide(given), want);
    }
    let d = put(r#"<rect id="r" x="0.1" y="0.7" width="33.3" height="1.05"/>"#);
    let l = &d.layers[0];
    let Value::Path(outline) = value(l, &find(l, "r").items().expect("a group")[0], props::PATH)
    else {
        panic!("a path")
    };
    assert_eq!(outline.vertices[0], [0.1, 0.7]);
    assert_eq!(outline.vertices[2], [33.4, 1.75]);
}

#[test]
fn a_file_that_is_no_drawing_is_refused_with_a_reason() {
    let reading = |file: &[u8]| read(file, &Names::default()).map(|_| ());
    assert!(matches!(reading(b""), Err(Error::NotSvg(_))));
    assert!(matches!(
        reading(b"not a drawing at all"),
        Err(Error::NotSvg(_))
    ));
    assert!(matches!(
        reading(b"<html><body/></html>"),
        Err(Error::NotSvg(_))
    ));
    assert_eq!(reading(&[0x1f, 0x8b, 8, 0, 0, 0]), Err(Error::Packed));
    let no_size = r#"<svg xmlns="http://www.w3.org/2000/svg" width="0" height="10"><rect width="5" height="5"/></svg>"#;
    assert_eq!(reading(no_size.as_bytes()), Err(Error::NoSize));
    assert_eq!(reading(svg("").as_bytes()), Err(Error::Empty));
    assert_eq!(
        reading(svg(r#"<rect width="5" height="5" fill="none"/>"#).as_bytes()),
        Err(Error::Empty)
    );
    // Nested deeper than any drawing is.
    let deep = format!(
        "{}<rect width='5' height='5'/>{}",
        "<g>".repeat(5000),
        "</g>".repeat(5000)
    );
    assert!(matches!(
        reading(svg(&deep).as_bytes()),
        Err(Error::NotSvg(_))
    ));
    // More shapes than a timeline could show.
    let many = r#"<rect width="5" height="5" stroke="black"/>"#.repeat(MAX_SHAPES / 4 + 1);
    assert_eq!(reading(svg(&many).as_bytes()), Err(Error::TooManyShapes));
}

#[test]
fn groups_nested_deeper_than_shapes_can_be_are_put_together() {
    let deep = format!(
        "{}<rect id='r' width='5' height='5'/><rect width='5' height='5'/>{}",
        (0..60)
            .map(|i| format!("<g id='g{i}' transform='translate(1 0)'>"))
            .collect::<String>(),
        "</g>".repeat(60)
    );
    let (d, _) = put_file(svg(&deep).as_bytes()).expect("reads");
    let l = &d.layers[0];
    let depth = l.shapes.iter().map(Shape::depth).max().unwrap_or(0);
    assert!(depth <= mish_core::drawing::MAX_SHAPE_DEPTH, "{depth}");
    // Where it is does not depend on how many groups were kept.
    let mut map = Affine::IDENTITY;
    let mut list = &l.shapes;
    while let Some(group) = list.iter().find(|s| s.walk().iter().any(|s| s.name == "r")) {
        map *= map_of(l, group);
        if group.name == "r" {
            break;
        }
        list = group.items().expect("a group");
    }
    assert!(close(map, Affine::translate((60.0, 0.0))), "{map:?}");
}

/// A generator of numbers that gives the same ones every time.
struct Dice(u64);

impl Dice {
    fn roll(&mut self, below: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6364136223846793005)
            .wrapping_add(1442695040888963407);
        ((self.0 >> 33) as usize) % below.max(1)
    }
}

#[test]
fn a_damaged_file_does_not_end_the_program() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/svg");
    let mut whole = 0;
    for name in [
        "shapes",
        "gradients",
        "groups",
        "clips",
        "opacity",
        "cairo/opacity",
    ] {
        let file = std::fs::read(dir.join(format!("{name}.svg"))).expect("the file");
        put_file(&file).unwrap_or_else(|e| panic!("{name}: {e}"));
        // Cut off anywhere.
        let step = (file.len() / 120).max(1);
        for end in (0..file.len()).step_by(step) {
            whole += usize::from(put_file(&file[..end]).is_ok());
        }
        // Bytes changed, taken out and put in twice.
        let mut dice = Dice(name.len() as u64);
        for _ in 0..150 {
            let mut bad = file.clone();
            for _ in 0..1 + dice.roll(4) {
                let at = dice.roll(bad.len());
                match dice.roll(3) {
                    0 => {
                        bad[at] = {
                            let from = b"<>\"'/=#0-9e. \x00\xff";
                            from[dice.roll(from.len())]
                        }
                    }
                    1 => {
                        let to = (at + dice.roll(40)).min(bad.len());
                        bad.drain(at..to);
                    }
                    _ => {
                        let to = (at + dice.roll(200)).min(bad.len());
                        let again = bad[at..to].to_vec();
                        bad.splice(at..at, again);
                    }
                }
            }
            whole += usize::from(put_file(&bad).is_ok());
        }
    }
    assert!(whole > 50, "some of them are still drawings: {whole}");
    // Numbers that are none, or larger than any picture.
    for inside in [
        r#"<rect x="NaN" y="1e999" width="-5" height="inf"/>"#,
        r#"<rect width="1e38" height="1e38"/><circle r="1e-40"/>"#,
        r#"<g transform="matrix(1e30 0 0 1e30 1e38 1e38)"><rect width="5" height="5"/></g>"#,
        r#"<g transform="matrix(1e-30 0 0 1e-30 0 0)"><rect width="5" height="5" stroke="red"/></g>"#,
        r#"<path d="M0 0 L 1e38 1e38 C nan nan 5 5 6 6 Z" stroke="red" stroke-width="1e38" stroke-dasharray="1e-30 1e-30"/>"#,
        r##"<defs><linearGradient id="g" x1="0" x2="0"><stop offset="5"/><stop offset="-2" stop-opacity="9"/></linearGradient></defs><rect width="5" height="5" fill="url(#g)"/>"##,
        r##"<defs><g id="a"><use xlink:href="#b"/></g><g id="b"><use xlink:href="#a"/></g></defs><use xlink:href="#a"/><rect width="5" height="5"/>"##,
        r##"<defs><clipPath id="c" clip-path="url(#c)"><rect width="5" height="5"/></clipPath></defs><rect width="9" height="9" clip-path="url(#c)"/>"##,
    ] {
        let _ = put_file(svg(inside).as_bytes());
    }
}
