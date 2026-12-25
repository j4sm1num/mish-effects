// SPDX-License-Identifier: GPL-3.0-only
//! What expressions give, what they may not do, and what happens when they are wrong.

use mish_core::drawing::Mask;
use mish_core::effect::Effect;
use mish_core::layer::{AutoOrient, LayerKind, Marker, Stretch, props};
use mish_core::project::CompSettings;
use mish_core::property::path;
use mish_core::time::FLICKS_PER_SECOND;
use mish_core::value::BezierPath;
use mish_core::{
    Command, Doc, Expression, FrameRate, Id, Keyframe, Layer, LayerRef, Project, PropGroup,
    Property, Time, Value,
};
use mish_expr::{Evaluator, Host, Problem};
use std::time::{Duration, Instant};

const S: i64 = FLICKS_PER_SECOND;
const OPACITY: [&str; 2] = [props::TRANSFORM, props::OPACITY];
const POSITION: [&str; 2] = [props::TRANSFORM, props::POSITION];

struct World {
    doc: Doc,
    comp: Id,
}

fn secs(t: f64) -> Time {
    Time((t * S as f64).round() as i64)
}

fn host() -> Host {
    Host {
        params: Some(|kind| match kind {
            "drop_shadow" => vec!["color", "opacity", "distance"],
            _ => Vec::new(),
        }),
        rect: Some(|_, layer, _| {
            matches!(layer.kind, LayerKind::Solid { .. }).then_some([1.0, 2.0, 30.0, 40.0])
        }),
    }
}

impl World {
    fn new() -> World {
        let mut doc = Doc::new(Project::new());
        let comp = World::comp(&mut doc, "Main");
        World { doc, comp }
    }

    fn comp(doc: &mut Doc, name: &str) -> Id {
        let id = doc.project().peek_id();
        let rate = FrameRate::new(25, 1).expect("rate");
        doc.apply(Command::AddComp {
            id,
            name: name.into(),
            parent: None,
            settings: CompSettings {
                width: 400,
                height: 300,
                pixel_aspect: [1, 1],
                frame_rate: rate,
                duration: secs(10.0),
                start_time: Time::ZERO,
                background: [0.0; 3],
                motion_blur: Default::default(),
            },
        })
        .expect("comp");
        id
    }

    /// Below the others.
    fn layer(&mut self, name: &str, kind: LayerKind, at: [f64; 2]) -> LayerRef {
        let id = self.doc.project().peek_id();
        let mut l = Layer::new(name, kind, Time::ZERO, secs(10.0));
        let p = path(&POSITION);
        l.props.get_mut(&p).expect("position").value = Value::Vec3([at[0], at[1], 0.0]);
        let index = self
            .doc
            .project()
            .comp(self.comp)
            .expect("comp")
            .order
            .len();
        self.run(Command::AddLayer {
            comp: self.comp,
            id,
            index,
            layer: Box::new(l),
        });
        LayerRef {
            comp: self.comp,
            layer: id,
        }
    }

    fn solid(&mut self, name: &str, at: [f64; 2]) -> LayerRef {
        let kind = LayerKind::Solid {
            color: [1.0; 4],
            width: 100,
            height: 50,
        };
        self.layer(name, kind, at)
    }

    fn run(&mut self, c: Command) {
        self.doc.apply(c).expect("applies");
    }

    fn write(&mut self, at: LayerRef, p: &[&str], text: &str) {
        self.run(Command::SetExpression {
            at,
            path: path(p),
            expression: Some(Expression::new(text)),
        });
    }

    fn keys(&mut self, at: LayerRef, p: &[&str], keys: &[(f64, Value)]) {
        for (t, v) in keys {
            self.run(Command::SetKey {
                at,
                path: path(p),
                key: Keyframe::linear(secs(*t), v.clone(), 1),
            });
        }
    }

    fn ask<R: Send + 'static>(
        &self,
        f: impl Fn(&Project, &mut Evaluator) -> R + Clone + Send + 'static,
    ) -> R {
        mish_expr::with(self.doc.project(), host(), f).expect("there are expressions")
    }

    fn at(&self, at: LayerRef, p: &[&str], t: f64) -> Value {
        let p = path(p);
        self.ask(move |_, e| e.value(at.comp, at.layer, &p, secs(t)).expect("value"))
    }

    fn problems(&self) -> Vec<Problem> {
        self.ask(|_, e| e.problems())
    }
}

fn round(v: Value) -> Vec<f64> {
    let c = v.components();
    c.iter().map(|v| (v * 1e4).round() / 1e4 + 0.0).collect()
}

/// A layer with neighbours to ask, and every expression on its opacity.
fn scene() -> (World, LayerRef) {
    let mut w = World::new();
    let null = w.layer("Parent", LayerKind::Null, [100.0, 50.0]);
    let me = w.solid("Me", [10.0, 20.0]);
    let other = w.solid("Other", [30.0, 40.0]);
    let text = LayerKind::Text {
        text: "abc".into(),
        letters: Default::default(),
    };
    w.layer("Words", text, [0.0, 0.0]);
    let turn = path(&[props::TRANSFORM, props::ROTATION_Z]);
    w.run(Command::SetValue {
        at: null,
        path: turn,
        value: Value::Scalar(90.0),
    });
    w.run(Command::SetParent {
        at: me,
        parent: Some(null.layer),
    });
    let v3 = |x: f64, y: f64| Value::Vec3([x, y, 0.0]);
    let moves = [
        (1.0, v3(0.0, 0.0)),
        (2.0, v3(100.0, 0.0)),
        (3.0, v3(100.0, 50.0)),
    ];
    w.keys(other, &POSITION, &moves);
    let own = [(1.0, Value::Scalar(10.0)), (3.0, Value::Scalar(30.0))];
    w.keys(me, &OPACITY, &own);
    w.run(Command::SetLayerMarkers {
        at: other,
        markers: vec![mark(1.0, "one"), mark(4.0, "two")],
    });
    let e = w.doc.project().peek_id();
    let mut group = PropGroup::default();
    let color = Property::new(Value::Color([1.0, 0.5, 0.25, 1.0]));
    group.insert(&path(&["color"]), color);
    group.insert(&path(&["opacity"]), Property::new(Value::Scalar(55.0)));
    group.insert(&path(&["distance"]), Property::new(Value::Scalar(7.0)));
    w.run(Command::AddEffect {
        at: other,
        index: 0,
        effect: Effect::new(e, "drop_shadow"),
        props: group,
    });
    let m = w.doc.project().peek_id();
    let square = BezierPath {
        vertices: vec![[0.0, 0.0], [9.0, 0.0], [9.0, 9.0], [0.0, 9.0]],
        in_tangents: vec![[0.0; 2]; 4],
        out_tangents: vec![[0.0; 2]; 4],
        closed: true,
        feather: Vec::new(),
    };
    w.run(Command::AddMask {
        at: other,
        index: 0,
        mask: Mask::new(m, "Hole"),
        props: Mask::props(square),
    });
    (w, me)
}

fn mark(t: f64, comment: &str) -> Marker {
    Marker {
        time: secs(t),
        duration: secs(0.5),
        comment: comment.into(),
        label: 0,
    }
}

#[test]
fn expressions_give_what_they_say() {
    let (mut w, me) = scene();
    let mut wrong = Vec::new();
    // All at 2.5 s, where the keys give 25.
    for (text, want) in [
        ("50", 50.0),
        ("time * 10", 25.0),
        ("value + 1", 26.0),
        ("thisProperty.value * 2", 50.0),
        ("valueAtTime(1.5)", 15.0),
        ("valueAtTime(time - 1)", 15.0),
        ("velocity", 10.0),
        ("speedAtTime(5)", 0.0),
        ("numKeys * 10 + key(2).time", 23.0),
        ("key(1).value + nearestKey(2.8).index", 12.0),
        ("if (time > 2) 7; else 8", 7.0),
        ("if (time > 9) 7; else { x = 8; x + 1 }", 9.0),
        ("var a = 5\na * 2", 10.0),
        ("a = 5; b = a + 1; b", 6.0),
        ("for (var i = 0, s = 0; i < 5; i++) s += i; s", 10.0),
        ("const f = (x) => x * x; f(3)", 9.0),
        ("function f(x) { return x + 1 } f(3)", 4.0),
        ("[1, 2, 3].map(x => x * 2).reduce((a, b) => a + b)", 12.0),
        ("parseFloat('12.5')", 12.5),
        ("'42'", 42.0),
        ("true", 1.0),
        ("linear(time, 0, 5, 0, 100)", 50.0),
        ("linear(0.25, 10, 20)", 12.5),
        ("ease(time, 0, 5, 0, 100)", 50.0),
        ("ease(0.25, 0, 100)", 15.625),
        ("easeIn(9, 0, 5, 0, 100) - easeOut(-1, 0, 5, 3, 100)", 97.0),
        ("clamp(time, 0, 1)", 1.0),
        ("length([3, 4]) + length([0, 0], [6, 8])", 15.0),
        ("([1, 2] + [3, 4])[1]", 6.0),
        ("(-[1, 2] * 3)[1] + ([8, 6] / 2)[0]", -2.0),
        ("([5, 7] - [1, 1])[0]", 4.0),
        ("add([1, 2], [3, 4])[0] + dot([1, 2], [3, 4])", 15.0),
        ("cross([1, 0, 0], [0, 1, 0])[2] + normalize([0, 9])[1]", 2.0),
        ("radiansToDegrees(degreesToRadians(30))", 30.0),
        ("Math.round(Math.PI * 100) / 10", 31.4),
        ("index", 2.0),
        ("thisLayer.index + thisComp.numLayers", 6.0),
        ("thisComp.width + height + width", 550.0),
        ("thisComp.layer('Other').index", 3.0),
        ("thisComp.layer(thisLayer, 1).position[0]", 100.0),
        ("thisComp.layer(3).transform.position[1]", 25.0),
        (
            "thisComp.layer(index + 1).position.valueAtTime(1.5)[0]",
            50.0,
        ),
        ("comp('Main').layer('Other').position.velocity[1]", 50.0),
        ("thisComp.layer('Other').position.speedAtTime(1.5)", 100.0),
        ("(thisComp.layer('Other').position + [1, 2])[0]", 101.0),
        ("[x, y] = thisComp.layer('Other').position; y", 25.0),
        (
            "thisComp.layer('Other').effect('Drop Shadow')('Opacity')",
            55.0,
        ),
        ("thisComp.layer('Other').effect(1)(3) * 2", 14.0),
        (
            "thisComp.layer('Other').effect('drop_shadow')('color')[1]",
            0.5,
        ),
        ("thisComp.layer('Other').mask('Hole').maskOpacity", 100.0),
        (
            "thisComp.layer('Other').mask(1).maskPath.points().length",
            4.0,
        ),
        ("thisComp.layer('Other').marker.key('two').time", 4.0),
        ("thisComp.layer('Other').marker.nearestKey(time).index", 1.0),
        ("thisComp.layer('Other').marker.numKeys", 2.0),
        ("thisComp.layer('Words').text.sourceText.length", 3.0),
        ("parent.rotation", 90.0),
        ("hasParent ? parent.index : 0", 1.0),
        ("toComp([0, 0])[0]", 80.0),
        ("toComp([10, 0])[1]", 70.0),
        ("fromComp(toComp([12, 5]))[0]", 12.0),
        ("toCompVec([10, 0])[1]", 10.0),
        ("fromCompVec([0, 10])[0]", 10.0),
        ("toWorld(anchorPoint)[1]", 60.0),
        (
            "sourceRectAtTime().width + sourceRectAtTime(time).top",
            32.0,
        ),
        ("inPoint + outPoint + startTime", 10.0),
        ("thisComp.duration / thisComp.frameDuration", 250.0),
        ("timeToFrames(time)", 62.0),
        ("framesToTime(50)", 2.0),
        ("parseInt(timeToTimecode(3661.5).split(':')[1])", 1.0),
        ("posterizeTime(1); time", 2.0),
        ("posterizeTime(1); value", 20.0),
        ("hslToRgb(rgbToHsl([1, 0.5, 0.25, 1]))[1]", 0.5),
        ("hexToRgb('#ff8000')[1]", 0.502),
        ("loopOut()", 25.0),
        ("switch (index) { case 2: 5; break; default: 6 }", 5.0),
        ("try { nothing.at.all } catch (e) { 3 }", 3.0),
        ("eval('time * 2')", 5.0),
        ("/a(\\d+)/.exec('xa12')[1] / 2", 6.0),
        ("`${time * 2}` * 1", 5.0),
        ("rotation = 5; rotation + 1", 6.0),
        ("({a: 4}).a", 4.0),
        ("new Date(2020, 0, 1).getFullYear()", 2020.0),
        ("50 // half", 50.0),
        ("time > 2 ? 100 : 0;", 100.0),
        ("Math.random() < 1 && random() >= 0 ? 1 : 0", 1.0),
        ("random(5, 5) + random([1, 1], [1, 1])[1]", 6.0),
        ("noise([1, 2]) + noise(4)", 0.0),
        ("temporalWiggle(2, 0)", 25.0),
        ("smooth(0.4, 5)", 25.0),
        ("effect === undefined ? 1 : 2", 2.0),
    ] {
        w.write(me, &OPACITY, text);
        let got = round(w.at(me, &OPACITY, 2.5));
        let problems = w.problems();
        if got != [want] || !problems.is_empty() {
            wrong.push(format!("{text}: {got:?}, not {want}; {problems:?}"));
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}

#[test]
fn vectors_colours_paths_and_texts_are_results_too() {
    let (mut w, me) = scene();
    for (text, want) in [
        ("[1, 2]", vec![1.0, 2.0, 0.0]),
        ("value + [5, 0]", vec![15.0, 20.0, 0.0]),
        ("thisComp.layer('Other').position", vec![100.0, 25.0, 0.0]),
        ("x = wiggle(0, 0)[0]; [x, x]", vec![10.0, 10.0, 0.0]),
        (
            "thisComp.layer('Other').position.loopOut('offset')",
            vec![100.0, 25.0, 0.0],
        ),
        ("value * 2 - [1, 1]", vec![19.0, 39.0, 0.0]),
    ] {
        w.write(me, &POSITION, text);
        assert_eq!(round(w.at(me, &POSITION, 2.5)), want, "{text}");
        assert_eq!(w.problems(), [], "{text}");
    }
    let other = LayerRef {
        layer: Id(me.layer.0 + 1),
        ..me
    };
    let l = w.doc.project().comp(w.comp).expect("comp").layers[&other.layer].clone();
    let (fx, mask) = (l.effects[0].id.0.to_string(), l.masks[0].id.0.to_string());
    let color = [props::EFFECTS, &fx, "color"];
    w.write(other, &color, "[0, value[1] * 2, time]");
    assert_eq!(round(w.at(other, &color, 0.5)), [0.0, 1.0, 0.5, 1.0]);
    let shape = [props::MASKS, &mask, props::PATH];
    let text = "createPath([[0, 0], [time, 1], [2, 2]], [], [], false)";
    w.write(other, &shape, text);
    let Value::Path(p) = w.at(other, &shape, 3.0) else {
        panic!("no path");
    };
    assert_eq!(
        (p.vertices[1], p.vertices.len(), p.closed),
        ([3.0, 1.0], 3, false)
    );
    assert!(p.is_well_formed());
    let words = path(&["extra", "words"]);
    w.run(Command::InsertProperty {
        at: other,
        path: words.clone(),
        prop: Property::new(Value::Text("a".into())),
    });
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    w.write(other, &words, "value + ' ' + timeToCurrentFormat(time)");
    let want = Value::Text("a 00:00:01:05".into());
    assert_eq!(w.at(other, &words, 1.2), want);
    assert_eq!(w.problems(), []);
}

#[test]
fn a_mistake_is_told_with_its_place_and_the_keys_count() {
    let (mut w, me) = scene();
    for (text, says, place) in [
        ("nothing", "nothing", Some((1, 1))),
        ("var a = 1;\n\n  a + nothing(2)", "nothing", Some((3, 7))),
        ("(", "", None),
        ("time +", "", None),
        ("var a = 1;", "nothing", None),
        ("[1, 2]\n'a'", "a number", None),
        ("0 / 0", "not a number", None),
        ("thisComp.layer('Nobody').opacity", "Nobody", Some((1, 10))),
        (
            "thisComp.layer('Other').effect('Blur')",
            "Blur",
            Some((1, 25)),
        ),
        ("throw 'mine'", "mine", None),
        ("throw new Error('mine')", "mine", Some((1, 11))),
        ("new Date()", "clock", None),
        ("Date.now()", "clock", None),
        ("[1, 2] * [3, 4]", "vectors", None),
        ("({})", "a number", None),
        ("loopOut('round')", "cycle", Some((1, 1))),
    ] {
        w.write(me, &OPACITY, text);
        assert_eq!(w.at(me, &OPACITY, 2.5), Value::Scalar(25.0), "{text}");
        let p = w.problems();
        assert_eq!(p.len(), 1, "{text}: {p:?}");
        assert!(p[0].message.contains(says), "{text}: {p:?}");
        assert_eq!((p[0].layer, &p[0].path), (me.layer, &path(&OPACITY)));
        if place.is_some() {
            assert_eq!(p[0].place, place, "{text}: {p:?}");
        }
    }
    // The next text starts anew.
    w.write(me, &OPACITY, "1");
    assert_eq!(w.at(me, &OPACITY, 2.5), Value::Scalar(1.0));
    assert_eq!(w.problems(), []);
}

/// What never ends, eats memory or digs too deep is stopped, others go on, and it is not
/// tried again.
#[test]
fn what_never_ends_is_stopped() {
    let all = [
        "while (true) {}",
        "for (;;);",
        "while (true) { try { while (true) {} } catch (e) {} finally { continue } }",
        "function f() { f() } f()",
        "a = []; while (true) a.push(new Array(100000).fill(1))",
        "s = 'x'; while (true) s += s",
        "'x'.repeat(2 ** 29).length",
        "/(a+)+$/.test('a'.repeat(40) + 'b')",
        "/(.*)*x/.exec('a'.repeat(5000))",
        "[...Array(1e8)].length",
        "Array.from({length: 1e9}, (_, i) => i)",
        "new Array(1e9).fill(0)",
        "Array(1e9).join('ab')",
        // Ends by itself, but too late on most computers.
        "Array(4e7).join('')",
        "new Array(4e9).indexOf(5)",
        "[].concat.apply([], Array(1e7))",
        "BigInt(3) ** BigInt(1e8)",
        "JSON.stringify(Array(5e7))",
        "eval('while (1);')",
        "a = {}; a.a = a; while (1) a = {a}",
        "Array(3e8).sort()",
        "'a'.repeat(1e7).split('')",
        "new Uint8Array(1e9)",
        "x = [1]; for (i of x) x.push(i)",
        "while (1) { try { null.x } catch (e) {} }",
        "'a'.repeat(3e7).indexOf('a'.repeat(1.5e7) + 'b')",
        "Promise.resolve().then(() => {})",
        "(function*() { while (1) yield 1 })().next(); for (;;) {}",
    ];
    // Side by side, for most of them take their whole time.
    std::thread::scope(|s| {
        for part in all.chunks(all.len().div_ceil(6)) {
            s.spawn(move || stopped(part));
        }
    });
}

fn stopped(all: &[&str]) {
    let (mut w, me) = scene();
    let mut good = w.solid("Good", [0.0; 2]);
    w.write(good, &OPACITY, "time * 10");
    for text in all {
        w.write(me, &OPACITY, text);
        let start = Instant::now();
        let v = w.at(me, &OPACITY, 2.5);
        let took = start.elapsed();
        assert_eq!(v, Value::Scalar(25.0), "{text}");
        assert!(took < Duration::from_secs(4), "{text}: {took:?}");
        let problems = w.problems();
        assert_eq!(problems.len(), 1, "{text}");
        // Some fail by themselves within their time, more or less quickly, and may run again.
        let stopped = problems[0].message.starts_with("stopped");
        assert!(stopped || took < Duration::from_secs(1), "{text}: {took:?}");
        let start = Instant::now();
        for t in 0..50 {
            w.at(me, &OPACITY, 3.0 + f64::from(t) * 0.04);
        }
        // Once stopped it does not run again, whatever the time and the rest of the project.
        good = w.solid("Another", [0.0; 2]);
        w.write(good, &OPACITY, "time * 10");
        w.at(me, &OPACITY, 1.0);
        if stopped {
            assert!(start.elapsed() < Duration::from_millis(400), "{text}");
        }
        assert_eq!(w.at(good, &OPACITY, 2.0), Value::Scalar(20.0), "{text}");
    }
    let used = w.ask(|_, e| e.memory());
    assert!(used < 32 << 20, "{used}");
}

#[test]
fn whoever_asks_one_that_never_ends_is_not_to_blame() {
    let (mut w, me) = scene();
    let other = w.solid("Loop", [0.0; 2]);
    w.write(other, &OPACITY, "while (1);");
    w.write(
        me,
        &OPACITY,
        "try { thisComp.layer('Loop').opacity.value } catch (e) { 77 }",
    );
    assert_eq!(w.at(me, &OPACITY, 1.0), Value::Scalar(77.0));
    let p = w.problems();
    assert_eq!(p.len(), 1);
    assert_eq!(p[0].layer, other.layer);
    assert!(p[0].message.contains("500 ms"), "{p:?}");
}

/// Nothing an expression does is seen by another one, or by itself the next time.
#[test]
fn expressions_do_not_see_each_other() {
    let (mut w, me) = scene();
    let other = w.solid("Reader", [0.0; 2]);
    let read = "[typeof leak, typeof Math.leak, typeof [].leak, typeof add, typeof position, \
                typeof Array.prototype.map, typeof globalThis.leak, Math.max(1, 2), typeof host, \
                typeof thisLayer.leak, typeof inner].join() == 'undefined,undefined,undefined,\
                function,object,function,undefined,2,undefined,undefined,undefined' ? 1 : 0";
    w.write(other, &OPACITY, read);
    for bad in [
        "leak = 1",
        "[leak, inner] = [1, 2]; 1",
        "eval('leak = 5'); 1",
        "globalThis.leak = 1",
        "this.leak = 1",
        "Math.leak = 1",
        "Math.max = () => 7; 1",
        "Array.prototype.leak = 1",
        "Array.prototype.map = 1",
        "Object.prototype.leak = 1",
        "[].__proto__.leak = 1; 1",
        "add = 5",
        "position = 5",
        "thisLayer.leak = 1",
        "thisLayer.constructor.prototype.leak = 1",
        "thisLayer.position.constructor.prototype.valueOf = 1",
        "Object.setPrototypeOf(globalThis, {leak: 1}); 1",
        "Object.defineProperty(globalThis, 'add', {value: 1}); 1",
        "delete globalThis.add; 1",
        "Function.prototype.call = 1",
        "(function(){}).constructor('leak = 1')(); 1",
        "Date.prototype.leak = 1",
        "leak = 1; while (1);",
        "leak = 1; thisComp.layer('Reader').opacity.value",
        "leak = 1; throw 1",
    ] {
        w.write(me, &OPACITY, bad);
        // The one that is asked by it as well as one after it.
        w.at(me, &OPACITY, 1.0);
        assert_eq!(w.at(other, &OPACITY, 1.0), Value::Scalar(1.0), "{bad}");
        assert_eq!(w.at(other, &OPACITY, 2.0), Value::Scalar(1.0), "{bad}");
    }
    // Nor is there anything of the outside.
    let names = "['require', 'process', 'fetch', 'XMLHttpRequest', 'setTimeout', 'std', 'os', \
                 'WebAssembly', 'console', 'print', 'performance', 'Worker', 'scriptArgs', \
                 'loadFile', '$262'].filter((n) => n in globalThis).length";
    w.write(me, &OPACITY, names);
    assert_eq!(w.at(me, &OPACITY, 1.0), Value::Scalar(0.0));
    w.write(me, &OPACITY, "import('fs'); 5");
    w.at(me, &OPACITY, 1.0);
    w.write(me, &OPACITY, "5");
    assert_eq!(w.at(me, &OPACITY, 1.0), Value::Scalar(5.0));
}

#[test]
fn circles_are_found_and_chains_are_not() {
    let mut w = World::new();
    let [a, b, c] = ["A", "B", "C"].map(|n| w.solid(n, [0.0; 2]));
    w.write(a, &OPACITY, "thisComp.layer('B').opacity + 1");
    w.write(
        b,
        &OPACITY,
        "thisComp.layer('C').opacity.valueAtTime(time - 1) + 1",
    );
    w.write(c, &OPACITY, "thisComp.layer('A').opacity + 1");
    for l in [a, b, c] {
        assert_eq!(w.at(l, &OPACITY, 1.0), Value::Scalar(100.0));
    }
    let p = w.problems();
    assert_eq!(p.len(), 3);
    assert!(p.iter().all(|p| p.message.contains("circle")), "{p:?}");
    // Catching it does not help: what comes out would depend on who is asked first.
    w.write(
        c,
        &OPACITY,
        "try { thisComp.layer('A').opacity + 1 } catch (e) { 5 }",
    );
    let all = |order: [LayerRef; 3]| {
        let mut w = World {
            doc: Doc::new(w.doc.project().clone()),
            comp: w.comp,
        };
        // Something else, so that nothing is known any more.
        w.solid("New", [0.0; 2]);
        order.map(|l| (l.layer, round(w.at(l, &OPACITY, 1.0))))
    };
    let mut first = all([a, b, c]);
    let mut last = all([c, b, a]);
    first.sort_by_key(|v| v.0);
    last.sort_by_key(|v| v.0);
    assert_eq!(first, last);
    assert!(first.iter().all(|v| v.1 == [100.0]), "{first:?}");
    // An own value is that of the keys, not a circle.
    w.write(
        c,
        &OPACITY,
        "thisProperty + thisLayer.opacity.valueAtTime(0)",
    );
    assert_eq!(w.at(c, &OPACITY, 1.0), Value::Scalar(200.0));
    w.write(c, &OPACITY, "1");
    let asked = w.ask(move |_, e| {
        e.value(a.comp, a.layer, &path(&OPACITY), secs(1.0));
        e.asked(a.comp, a.layer, &path(&OPACITY))
    });
    assert_eq!(asked, [(b.comp, b.layer, path(&OPACITY))]);

    // Every layer goes after the one above it, a little later.
    let mut w = World::new();
    let mut last = w.solid("0", [0.0; 2]);
    let v = |x: f64| Value::Vec3([x, 0.0, 0.0]);
    w.keys(last, &POSITION, &[(0.0, v(0.0)), (10.0, v(1000.0))]);
    for i in 1..400 {
        last = w.solid(&i.to_string(), [0.0; 2]);
        let text = "thisComp.layer(index - 1).position.valueAtTime(time - 0.01) + [1, 0]";
        w.write(last, &POSITION, text);
    }
    assert_eq!(round(w.at(last, &POSITION, 5.0)), [500.0, 0.0, 0.0]);
    assert_eq!(w.problems(), []);
    // One too long is a mistake and not a crash.
    for i in 400..1200 {
        last = w.solid(&i.to_string(), [0.0; 2]);
        w.write(last, &POSITION, "thisComp.layer(index - 1).position");
    }
    w.at(last, &POSITION, 5.0);
    assert!(!w.problems().is_empty());
}

#[test]
fn chance_is_the_same_every_time() {
    let (mut w, me) = scene();
    let other = w.solid("Twin", [10.0, 20.0]);
    let mut seen = Vec::new();
    for text in [
        "wiggle(3, 50)",
        "wiggle(3, 50, 3, 0.7)",
        "seedRandom(5); wiggle(3, 50)",
        "random([10, 20])",
        "random([10, 20], [30, 40])",
        "gaussRandom([10, 20])",
        "seedRandom(3, true); random([9, 9])",
        "[Math.random(), noise(time * 3)]",
    ] {
        for l in [me, other] {
            w.write(l, &POSITION, text);
        }
        let again = World {
            doc: Doc::new(w.doc.project().clone()),
            comp: w.comp,
        };
        for l in [me, other] {
            let v = w.at(l, &POSITION, 1.3);
            let p = path(&POSITION);
            // On another thread, with an engine of its own.
            let project = again.doc.project().clone();
            let there = std::thread::spawn(move || {
                mish_expr::with(&project, host(), move |_, e| {
                    e.value(l.comp, l.layer, &p, secs(1.3))
                })
            });
            assert_eq!(
                there.join().expect("joins"),
                Some(Some(v.clone())),
                "{text}"
            );
            seen.push(format!("{v:?}"));
        }
        let still = w.at(me, &POSITION, 1.3) == w.at(me, &POSITION, 1.4);
        assert_eq!(still, text.contains("true"), "{text}");
    }
    let n = seen.len();
    seen.sort();
    seen.dedup();
    assert_eq!(seen.len(), n, "two are the same");
}

#[test]
fn times_are_those_of_the_composition() {
    let mut w = World::new();
    let l = w.solid("L", [0.0; 2]);
    let keys = [(1.0, Value::Scalar(0.0)), (2.0, Value::Scalar(100.0))];
    w.keys(l, &OPACITY, &keys);
    w.run(Command::SetTiming {
        at: l,
        in_point: Time::ZERO,
        out_point: secs(10.0),
        start_time: secs(6.0),
        stretch: Stretch { num: -2, den: 1 },
    });
    // The keys lie at 4 s and 2 s now.
    for (text, want) in [
        ("key(1).time * 100 + key(1).value", 300.0),
        ("key(2).time", 4.0),
        ("valueAtTime(3)", 50.0),
        ("velocityAtTime(3)", -50.0),
        ("loopOut('cycle')", 75.0),
        ("loopOut('continue')", -25.0),
    ] {
        w.write(l, &OPACITY, text);
        assert_eq!(round(w.at(l, &OPACITY, 4.5)), [want], "{text}");
        assert_eq!(w.problems(), [], "{text}");
    }
}

#[test]
fn layers_come_back_with_plain_values() {
    let (mut w, me) = scene();
    let parent = LayerRef {
        layer: Id(me.layer.0 - 1),
        ..me
    };
    w.write(me, &OPACITY, "time * 10");
    w.write(parent, &POSITION, "[time * 100, 0]");
    let (comp, place) = w.ask(move |p, e| {
        let c = p.comp(me.comp).expect("comp");
        let now = e.comp(me.comp, c, secs(2.0)).expect("something");
        (now, e.place(me.comp, c, me.layer, secs(2.0)))
    });
    let l = &comp.layers[&me.layer];
    let prop = l.props.get(&path(&OPACITY)).expect("there");
    assert!(prop.expression.is_none() && !prop.is_animated());
    assert_eq!(prop.value, Value::Scalar(20.0));
    let (m, opacity) = place;
    assert_eq!(opacity, 20.0);
    assert_eq!(m, mish_anim::world_matrix(&comp, me.layer, secs(2.0)));
    assert_eq!((m[0][3].round(), m[1][3].round()), (180.0, 10.0));
    // Out of sight nothing is worked out, but it can still be a parent.
    let after = w.ask(move |p, e| {
        e.comp(me.comp, p.comp(me.comp).expect("comp"), secs(11.0))
            .is_none()
    });
    assert!(after);

    // A layer that turns where it goes sees where an expression goes.
    w.run(Command::SetAutoOrient {
        at: parent,
        mode: AutoOrient::AlongPath,
    });
    w.write(parent, &POSITION, "[100 * time, 100 * time]");
    let turned = w.ask(move |p, e| {
        let c = p.comp(me.comp).expect("comp");
        e.place(me.comp, c, parent.layer, secs(2.0)).0
    });
    // 90 of its own and 45.
    assert!((turned[0][0] - 135f64.to_radians().cos()).abs() < 1e-6);
    w.write(me, &OPACITY, "toComp([1, 0])[0] - toComp([0, 0])[0]");
    let v = round(w.at(me, &OPACITY, 2.0));
    let want = (-std::f64::consts::FRAC_1_SQRT_2 * 1e4).round() / 1e4;
    assert_eq!(v, [want], "{:?}", w.problems());

    // Without expressions there is nobody to ask.
    let plain = World::new();
    assert!(mish_expr::with(plain.doc.project(), host(), |_, _| ()).is_none());
}

/// A thousand of them on a frame. Run alone and in release, see docs/BENCH.md.
#[test]
#[ignore = "a measurement"]
fn time_of_a_thousand() {
    for (what, text) in [
        ("wiggle", "wiggle(2, 30)"),
        (
            "a sum of vectors",
            "value + [Math.sin(time * 3 + index) * 20, 0]",
        ),
        (
            "follows a neighbour",
            "thisComp.layer('L0').position + [index * 3, 0]",
        ),
        ("does not change", "[index * 10, 50]"),
        ("changed by if", "if (time > 1) [time, 1]; else [0, 0]"),
        ("toComp", "toComp(anchorPoint)"),
    ] {
        let mut w = World::new();
        for i in 0..1001 {
            let l = w.solid(&format!("L{i}"), [0.0; 2]);
            if i > 0 {
                w.write(l, &POSITION, text);
            }
        }
        let id = w.comp;
        let mut took = Vec::new();
        for f in 0..100 {
            let start = Instant::now();
            w.ask(move |p, e| e.comp(id, p.comp(id).expect("comp"), secs(f64::from(f) * 0.04)));
            took.push(start.elapsed().as_secs_f64() * 1e3);
        }
        assert_eq!(w.problems(), []);
        let first = took.remove(0);
        took.sort_by(f64::total_cmp);
        println!(
            "{what}: median {:.2} ms, p99 {:.2} ms, first {first:.1} ms",
            took[49], took[97]
        );
    }
}

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 = mish_expr::motion::mix(self.0.wrapping_add(0x9e37_79b9_7f4a_7c15));
        (self.0 % n as u64) as usize
    }

    fn pick<'a>(&mut self, all: &[&'a str]) -> &'a str {
        all[self.below(all.len())]
    }
}

/// What is written with signs gives what JavaScript gives, for plain numbers.
#[test]
fn arithmetic_is_that_of_javascript() {
    fn sum(r: &mut Rng, depth: usize) -> String {
        if depth == 0 {
            return r
                .pick(&[
                    "1", "2.5", "a", "b", "-3", "f(2)", "c[1]", "o.x", "'7'", "a++",
                ])
                .into();
        }
        let [x, y] = [0, 1].map(|_| sum(r, depth - 1));
        match r.below(8) {
            0 => format!("({x})"),
            1 => format!("-({x})"),
            2 => format!("({x} > {y} ? {x} : {y})"),
            3 => format!("[{x}, {y}][{}]", r.below(2)),
            _ => {
                let sign = r.pick(&["+", "-", "*", "/", "%", "**", "<", "|", "&&", ","]);
                format!("(({x}) {sign} ({y}))")
            }
        }
    }
    let (mut w, me) = scene();
    let mut r = Rng(1);
    let head = "var a = 4, b = 0.5, c = [3, 9], o = {x: 6}; function f(x) { return x * a + b }";
    let mut sums = Vec::new();
    for _ in 0..400 {
        sums.push(sum(&mut r, 3));
    }
    for part in sums.chunks(20) {
        // Side by side in one text: one with signs of ours, one that is not looked into.
        let one = |s: &String| format!("(function() {{ {head}; return String({s}) }})()");
        let ours: Vec<String> = part.iter().map(one).collect();
        let plain: Vec<String> = part.iter().map(|s| format!("eval({:?})", one(s))).collect();
        let text = format!(
            "x = [{}]; y = [{}]; i = x.findIndex((v, i) => v !== y[i]); i",
            ours.join(","),
            plain.join(",")
        );
        w.write(me, &OPACITY, &text);
        let i = round(w.at(me, &OPACITY, 1.0))[0];
        assert_eq!(w.problems(), [], "{text}");
        assert!(i < 0.0, "{}", part[i.max(0.0) as usize]);
    }
}

#[test]
fn nonsense_does_no_harm() {
    let words = [
        "a",
        "value",
        "time",
        "position",
        "thisComp",
        "thisLayer",
        "layer",
        "(",
        ")",
        "[",
        "]",
        "{",
        "}",
        ";",
        "\n",
        ",",
        ".",
        "+",
        "-",
        "*",
        "/",
        "=",
        "==",
        "=>",
        "?",
        ":",
        "1",
        "0",
        "'s'",
        "`${",
        "`",
        "if",
        "else",
        "for",
        "var",
        "let",
        "const",
        "function",
        "return",
        "new",
        "this",
        "try",
        "catch",
        "throw",
        "class",
        "async",
        "await",
        "yield",
        "delete",
        "typeof",
        "in",
        "of",
        "...",
        "null",
        "wiggle(1, 2)",
        "valueAtTime",
        "(1)",
        "globalThis",
        "Math",
        "key(1)",
        "é",
        "\u{1F600}",
        "\\u0061",
        "/x/",
        "//",
        "/*",
        "*/",
        "eval",
        "loopOut",
        "effect",
        "parent",
    ];
    std::thread::scope(|s| {
        for seed in 0..4 {
            s.spawn(move || {
                let mut r = Rng(seed);
                let (mut w, me) = scene();
                let good = w.solid("Good", [0.0; 2]);
                w.write(good, &POSITION, "[time, wiggle(0, 0)[1]] + [1, 0]");
                for _ in 0..500 {
                    let n = 1 + r.below(12);
                    let text: Vec<&str> = (0..n).map(|_| r.pick(&words)).collect();
                    let text = text.join([" ", ""][r.below(2)]);
                    // An empty one is none.
                    if text.trim().is_empty() {
                        continue;
                    }
                    w.write(me, &POSITION, &text);
                    let v = w.at(me, &POSITION, 1.0);
                    assert!(v.is_valid(), "{text:?}");
                    let v = round(w.at(good, &POSITION, 1.0));
                    assert_eq!(v, [2.0, 0.0, 0.0], "{text:?}");
                }
            });
        }
    });
}
