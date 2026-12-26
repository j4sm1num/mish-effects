// SPDX-License-Identifier: GPL-3.0-only
//! What an editor needs: names of properties that the engine finds, the words there are, and
//! what could be written next.

mod world;

use mish_core::drawing::{
    FillRule, LineCap, LineJoin, Mask, PaintKind, Shape, ShapeKind, StrokeWidth,
};
use mish_core::effect::Effect;
use mish_core::layer::{Layer, LayerKind, props};
use mish_core::property::{Property, path};
use mish_core::value::ValueKind;
use mish_core::{Command, Id, LayerRef, Time, Value};
use mish_expr::{complete, refer, words};
use world::*;

fn put(w: &mut World, comp: Id, layer: Layer) -> LayerRef {
    let id = w.doc.project().peek_id();
    w.run(Command::AddLayer {
        comp,
        id,
        index: 0,
        layer: Box::new(layer),
    });
    LayerRef { comp, layer: id }
}

fn shape(l: &mut Layer, id: u64, name: &str, kind: ShapeKind) -> Shape {
    for (n, prop) in kind.defaults() {
        let p = path(&[props::SHAPES, &id.to_string(), n]);
        l.props.insert(&p, prop);
    }
    Shape::new(Id(id), name, kind)
}

/// A shape layer with every kind of shape in a group in a group, two masks of one name, and
/// effects with and without names.
fn drawn() -> Layer {
    let mut l = Layer::new("Figure \"1\"", LayerKind::Shape, Time::ZERO, secs(10.0));
    let mut items = Vec::new();
    let mut kinds = vec![
        ShapeKind::Rectangle,
        ShapeKind::Ellipse,
        ShapeKind::Polygon { star: true },
        ShapeKind::Path,
        ShapeKind::Fill {
            paint: PaintKind::Color,
            rule: FillRule::NonZero,
        },
        ShapeKind::Stroke {
            paint: PaintKind::Radial,
            cap: LineCap::default(),
            join: LineJoin::default(),
            width: StrokeWidth::TaperAndWave,
        },
    ];
    kinds.extend(ShapeKind::operations());
    for (i, kind) in kinds.into_iter().enumerate() {
        items.push(shape(&mut l, 1000 + i as u64, "Same", kind));
    }
    let inner = ShapeKind::Group {
        items: items.into_iter().collect(),
    };
    let inner = shape(&mut l, 1100, "Inner", inner);
    let outer = ShapeKind::Group {
        items: [inner].into_iter().collect(),
    };
    let outer = shape(&mut l, 1101, "Outer", outer);
    l.shapes.push_back(outer);
    for id in [1200, 1201] {
        l.masks.push_back(Mask::new(Id(id), "Mask"));
        for (n, prop) in Mask::defaults() {
            l.props.insert(&Mask::prop(Id(id), n), prop);
        }
    }
    for (id, name) in [(1300, ""), (1301, ""), (1302, "Mine")] {
        let mut e = Effect::new(Id(id), "drop_shadow");
        e.name = name.into();
        l.effects.push_back(e);
        for n in ["color", "opacity", "distance"] {
            let own = Property::new(Value::Scalar(id as f64));
            l.props.insert(&Effect::prop(Id(id), n), own);
        }
    }
    l
}

/// Every property gets a value of its own, and the engine finds it under its name: from its
/// own layer, from another one, and from another composition.
#[test]
fn names_lead_to_their_properties() {
    let mut w = World::new();
    let main = w.comp;
    let other = World::comp(&mut w.doc, "Other \\ one");
    let mut text = Layer::text("Words", "abc", "f", 20.0, Time::ZERO, secs(10.0)).with_audio();
    for axis in ["axis_wght", "axis_GRAD"] {
        let prop = mish_core::Property::new(Value::Scalar(0.0));
        text.props.insert(&path(&["text", axis]), prop);
    }
    let figure = put(&mut w, main, drawn());
    let words_ = put(&mut w, main, text);
    // The second of its name is found by its place.
    let twin = Layer::new("Words", LayerKind::Null, Time::ZERO, secs(10.0));
    put(&mut w, main, twin);
    let asks = [w.solid("Asks", [0.0, 0.0]), {
        let l = Layer::new("Far", LayerKind::Null, Time::ZERO, secs(10.0));
        put(&mut w, other, l)
    }];
    let opacity = path(&OPACITY);
    let mut n = 0;
    for of in [figure, words_] {
        let l = w.doc.project().comp(main).expect("comp").layers[&of.layer].clone();
        let all: Vec<_> = l
            .props
            .walk()
            .into_iter()
            .map(|(p, prop)| (p, prop.kind))
            .collect();
        for (p, kind) in all {
            let numbers = matches!(kind, ValueKind::Scalar | ValueKind::Vec2 | ValueKind::Vec3);
            let own = refer::property(w.doc.project(), of, of, &p);
            if !numbers {
                continue;
            }
            assert!(own.is_some(), "{p:?}");
            n += 1;
            let wanted = f64::from(n % 50) + 1.0;
            let value = Value::from_components(kind, &[wanted, 2.0, 3.0][..kind.dims()]);
            w.run(Command::SetValue {
                at: of,
                path: p.clone(),
                value: value.expect("numbers"),
            });
            for from in asks
                .into_iter()
                .chain([of].into_iter().filter(|_| p != opacity))
            {
                let link = refer::link(w.doc.project(), (from, &opacity), (of, &p), None);
                let link = link.unwrap_or_else(|| panic!("{p:?}"));
                w.write(from, &OPACITY, &link);
                assert_eq!(round(w.at(from, &OPACITY, 1.0)), [wanted], "{link}");
                assert_eq!(w.problems(), [], "{link}");
                w.run(Command::SetExpression {
                    at: from,
                    path: opacity.clone(),
                    expression: None,
                });
                w.write(asks[0], &["transform", "rotation"], "0");
            }
        }
    }
    assert!(n > 80, "{n}");
    let p = w.doc.project();
    let name = |path: &[String]| refer::property(p, figure, figure, path);
    let distance = |id| Effect::prop(Id(id), "distance");
    assert_eq!(
        name(&distance(1300)).as_deref(),
        Some("effect(\"drop_shadow\")(\"distance\")")
    );
    assert_eq!(
        name(&distance(1301)).as_deref(),
        Some("effect(2)(\"distance\")")
    );
    assert_eq!(
        name(&distance(1302)).as_deref(),
        Some("effect(\"Mine\")(\"distance\")")
    );
    let size = path(&[props::SHAPES, "1000", props::POSITION]);
    let far = refer::property(p, asks[1], figure, &size);
    assert_eq!(
        far.as_deref().map(|s| s.split(".content").next()),
        Some(Some("comp(\"Main\").layer(\"Figure \\\"1\\\"\")"))
    );
}

#[test]
fn a_link_fits_the_kind_of_the_property() {
    let mut w = World::new();
    let a = w.solid("A", [10.0, 20.0]);
    let b = w.solid("B", [0.0, 0.0]);
    let scale = [props::TRANSFORM, props::SCALE];
    let link = |w: &World, from: &[&str], to: &[&str], part| {
        refer::link(w.doc.project(), (b, &path(from)), (a, &path(to)), part)
    };
    let text = link(&w, &POSITION, &POSITION, None).expect("fits");
    assert_eq!(text, "thisComp.layer(\"A\").transform.position");
    w.write(b, &POSITION, &text);
    assert_eq!(round(w.at(b, &POSITION, 0.0))[..2], [10.0, 20.0]);
    // One of two, for a number.
    for (part, wanted) in [(None, 10.0), (Some(1), 20.0)] {
        let text = link(&w, &OPACITY, &POSITION, part).expect("fits");
        w.write(b, &OPACITY, &text);
        assert_eq!(round(w.at(b, &OPACITY, 0.0)), [wanted], "{text}");
    }
    // A number for both, and one of two for both.
    let text = link(&w, &scale, &OPACITY, None).expect("fits");
    w.write(b, &scale, &text);
    assert_eq!(round(w.at(b, &scale, 0.0))[..2], [100.0, 100.0], "{text}");
    let text = link(&w, &scale, &POSITION, Some(1)).expect("fits");
    w.write(b, &scale, &text);
    assert_eq!(round(w.at(b, &scale, 0.0))[..2], [20.0, 20.0], "{text}");
    assert_eq!(w.problems(), []);
    // Not to itself.
    let p = path(&OPACITY);
    assert_eq!(refer::link(w.doc.project(), (a, &p), (a, &p), None), None);
}

/// The lists for the editor name what is there, and nothing else.
#[test]
fn every_word_is_there() {
    let mut w = World::new();
    let a = w.solid("A", [0.0, 0.0]);
    let bare = |s: &str| s.trim_end_matches('(').to_owned();
    let check = |w: &mut World, of: &str, name: &str| {
        // One that fails is there as well: this layer has no parent.
        let text = format!("let r = 1; try {{ r = {of} ? 1 : 0; }} catch (e) {{ r = 1; }} r");
        w.write(a, &OPACITY, &text);
        assert_eq!(round(w.at(a, &OPACITY, 0.0)), [1.0], "{of}: {name}");
    };
    for (object, all) in [
        ("thisComp", words::COMP),
        ("thisLayer", words::LAYER),
        ("transform", words::TRANSFORM),
        ("thisProperty", words::PROPERTY),
        ("thisLayer.text", words::TEXT),
        ("thisLayer.audio", words::AUDIO),
        ("marker", words::MARKERS),
    ] {
        for name in all {
            check(&mut w, &format!("'{}' in {object}", bare(name)), name);
        }
    }
    for name in words::plain() {
        check(
            &mut w,
            &format!("typeof {} !== 'undefined'", bare(name)),
            name,
        );
        let calls = name.ends_with('(');
        if words::GLOBAL.contains(&name) && name != "value" {
            let is = format!("(typeof {} === 'function') === {calls}", bare(name));
            check(&mut w, &is, name);
        }
    }
    // The check itself finds what is missing.
    w.write(a, &OPACITY, "typeof wobble !== 'undefined' ? 1 : 0");
    assert_eq!(round(w.at(a, &OPACITY, 0.0)), [0.0]);
}

#[test]
fn what_can_come_next() {
    let mut w = World::new();
    let main = w.comp;
    let figure = put(&mut w, main, drawn());
    let a = w.solid("Box", [0.0, 0.0]);
    let p = w.doc.project();
    let next = |src: &str| -> Vec<String> {
        let all = complete::complete(p, host(), a, src, src.len());
        let all = all.map(|c| c.all).unwrap_or_default();
        all.into_iter().map(|c| c.name).collect()
    };
    assert_eq!(next("wig"), ["wiggle(", "temporalWiggle("]);
    assert_eq!(next("1 + thisL"), ["thisLayer"]);
    assert_eq!(next("thisComp.lay")[0], "layer(");
    assert_eq!(next("thisComp.layer(\""), ["Figure \"1\"", "Box"]);
    assert_eq!(next("thisComp.layer('bo"), ["Box"]);
    let of = "thisComp.layer(\"Figure \\\"1\\\"\").";
    assert_eq!(next(&format!("{of}effect(\"")), ["drop_shadow", "Mine"]);
    assert_eq!(next(&format!("{of}effect(3)(\"d")), ["distance"]);
    assert_eq!(next(&format!("{of}mask(\"")), ["Mask"]);
    assert_eq!(
        next(&format!("{of}transform.pos")),
        ["position", "xPosition", "yPosition", "zPosition"]
    );
    assert_eq!(
        next(&format!("{of}transform.position.val")),
        ["value", "valueAtTime("]
    );
    assert_eq!(next("comp(\""), ["Main"]);
    // Nothing to say: in a comment, after a number, in the text of another call, at the end
    // of a whole word, after what nobody knows.
    for src in [
        "", "// wig", "/* wig", "12", "alert(\"", "time", "x.", "1 + ", "`${", "a[0].",
    ] {
        assert_eq!(next(src), Vec::<String>::new(), "{src:?}");
    }
    // The quote that is there already is not written again.
    let src = "effect(\"m\")";
    let c = complete::complete(p, host(), figure, src, 9).expect("something");
    assert_eq!((c.from, c.all[0].text.as_str()), (8, "Mine"));
    let c = complete::complete(p, host(), figure, "effect('m", 9).expect("something");
    assert_eq!(c.all[0].text, "Mine'");
    // Whatever is typed, nothing breaks.
    let long = format!("{of}effect(3)('x') ? [я, {{a: )}}] : comp('').layer(9).source.");
    for i in 0..=long.len() {
        for from in 0..i {
            if let Some(part) = long.get(from..i) {
                let _ = complete::complete(p, host(), a, part, part.len());
            }
        }
    }
}

#[test]
fn a_check_mark_is_one_or_nothing() {
    let mut w = World::new();
    let a = w.solid("A", [0.0, 0.0]);
    let mut l = w.doc.project().comp(w.comp).expect("comp").layers[&a.layer].clone();
    l.effects.push_back(Effect::new(Id(900), "choices"));
    for (n, v) in [("on", 1), ("way", 1)] {
        let own = Property::new(Value::Enum(v));
        l.props.insert(&Effect::prop(Id(900), n), own);
    }
    let main = w.comp;
    let b = put(&mut w, main, l);
    // With the engine and without it.
    for text in [
        "effect('choices')('on') * 10 + effect('choices')('way')",
        "(() => effect('choices')('on') * 10 + effect('choices')('way'))()",
    ] {
        w.write(b, &OPACITY, text);
        assert_eq!(round(w.at(b, &OPACITY, 0.0)), [12.0], "{text}");
    }
    let id = "900";
    for (text, wanted) in [("false", 0), ("0", 0), ("7", 1), ("time < 5", 1)] {
        w.write(b, &[props::EFFECTS, id, "on"], text);
        let got = w.at(b, &[props::EFFECTS, id, "on"], 1.0);
        assert_eq!(got, Value::Enum(wanted), "{text}");
    }
}

/// A property that names a layer is that layer for an expression.
#[test]
fn the_layer_chosen_in_an_effect_is_a_layer() {
    let mut w = World::new();
    let comp = w.comp;
    let far = put(
        &mut w,
        comp,
        Layer::new("Far", LayerKind::Null, Time::ZERO, secs(10.0)),
    );
    let mut l = Layer::new("Holder", LayerKind::Null, Time::ZERO, secs(10.0));
    l.effects.push_back(Effect::new(Id(900), "layer_control"));
    let held = Property::new(Value::Layer(Some(far.layer)));
    l.props.insert(&Effect::prop(Id(900), "layer"), held);
    put(&mut w, comp, l);
    let text = "thisComp.layer(\"Holder\").effect(\"Layer Control\")(\"layer\").index * 10";
    let far = far.layer;
    let path = path(&[props::TRANSFORM, props::OPACITY]);
    w.run(Command::SetExpression {
        at: LayerRef { comp, layer: far },
        path: path.clone(),
        expression: Some(mish_core::Expression::new(text)),
    });
    let place = w
        .doc
        .project()
        .comp(comp)
        .expect("comp")
        .order
        .iter()
        .position(|l| *l == far);
    let wanted = (place.expect("there") + 1) as f64 * 10.0;
    let next = |src: &str| {
        let at = LayerRef { comp, layer: far };
        let c = complete::complete(w.doc.project(), host(), at, src, src.len());
        c.map(|c| c.all[0].name.clone())
    };
    let held = "thisComp.layer(\"Holder\").effect(1)(\"layer\").inP";
    assert_eq!(next(held).as_deref(), Some("inPoint"));
    let v = mish_expr::with(w.doc.project(), host(), move |_, e| {
        e.given(comp, far, &path, Time::ZERO)
    });
    assert_eq!(v.flatten(), Some(Value::Scalar(wanted)));
}
