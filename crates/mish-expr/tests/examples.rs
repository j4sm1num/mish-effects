// SPDX-License-Identifier: GPL-3.0-only
//! What people write in expressions all the time, and what comes out: each is compared with a
//! formula that is worked out here, or with what has to be true of it.

mod world;

use mish_core::effect::Effect;
use mish_core::layer::{LayerKind, Marker, props};
use mish_core::property::path;
use mish_core::{Command, LayerRef, PropGroup, Property, Value};
use std::f64::consts::{PI, TAU};
use world::*;

const ROTATION: [&str; 2] = [props::TRANSFORM, props::ROTATION_Z];
const SCALE: [&str; 2] = [props::TRANSFORM, props::SCALE];
const TIMES: [f64; 7] = [0.0, 0.52, 0.72, 1.2, 2.52, 5.0, 9.4];

/// What an example has to give.
enum Check {
    Is(fn(f64) -> Vec<f64>),
    /// At all the times together.
    Holds(fn(&[Vec<f64>]) -> bool),
}

fn is(f: fn(f64) -> Vec<f64>) -> Check {
    Check::Is(f)
}

fn holds(f: fn(&[Vec<f64>]) -> bool) -> Check {
    Check::Holds(f)
}

/// Whether a component is not always the same.
fn moves(all: &[Vec<f64>], i: usize) -> bool {
    all.iter().any(|v| v[i] != all[0][i])
}

/// Where the layer "Leader" is.
fn lead(t: f64) -> [f64; 2] {
    let t = t.clamp(0.0, 2.0);
    [100.0 * t, 50.0 * t]
}

fn at(p: [f64; 2], more: [f64; 2]) -> Vec<f64> {
    vec![p[0] + more[0], p[1] + more[1], 0.0]
}

/// The keys of the rotation: a quarter turn from the first second to the second.
fn turn(t: f64) -> f64 {
    (t - 1.0).clamp(0.0, 1.0) * 90.0
}

fn scene() -> (World, LayerRef) {
    let mut w = World::new();
    let control = w.layer("Control", LayerKind::Null, [0.0; 2]);
    let id = w.doc.project().peek_id();
    let mut group = PropGroup::default();
    group.insert(&path(&["distance"]), Property::new(Value::Scalar(7.0)));
    w.run(Command::AddEffect {
        at: control,
        index: 0,
        effect: Effect::new(id, "drop_shadow"),
        props: group,
    });
    let leader = w.solid("Leader", [0.0; 2]);
    let v3 = |x, y| Value::Vec3([x, y, 0.0]);
    let keys = [(0.0, v3(0.0, 0.0)), (2.0, v3(200.0, 100.0))];
    w.keys(leader, &POSITION, &keys);
    w.run(Command::SetValue {
        at: leader,
        path: path(&SCALE),
        value: Value::Vec3([50.0, 50.0, 100.0]),
    });
    let me = w.solid("Me", [10.0, 20.0]);
    let keys = [(1.0, Value::Scalar(0.0)), (2.0, Value::Scalar(90.0))];
    w.keys(me, &ROTATION, &keys);
    let marked = w.solid("Marked", [300.0, 200.0]);
    let mark = |t| Marker {
        time: secs(t),
        duration: secs(0.0),
        comment: String::new(),
        label: 0,
    };
    w.run(Command::SetLayerMarkers {
        at: marked,
        markers: vec![mark(1.0), mark(4.0)],
    });
    (w, me)
}

fn examples() -> Vec<([&'static str; 2], &'static str, &'static str, Check)> {
    vec![
        (
            ROTATION,
            "turns evenly",
            r#"time * 90"#,
            is(|t| vec![t * 90.0]),
        ),
        (
            ROTATION,
            "the hand of a clock",
            r#"Math.floor(time) * 6"#,
            is(|t| vec![t.floor() * 6.0]),
        ),
        (
            ROTATION,
            "turns in steps",
            r#"step = 0.5; Math.floor(time / step) * 45"#,
            is(|t| vec![(t * 2.0).floor() * 45.0]),
        ),
        (
            ROTATION,
            "a pendulum that comes to rest",
            r#"swing = 45; speed = 3; decay = 0.5;
swing * Math.cos(time * speed) * Math.exp(-time * decay)"#,
            is(|t| vec![45.0 * (t * 3.0).cos() * (-t * 0.5).exp()]),
        ),
        (
            ROTATION,
            "swings on after its last key",
            r#"n = 0;
if (numKeys > 0) {
  n = nearestKey(time).index;
  if (key(n).time > time) n--;
}
if (n > 0) {
  t = time - key(n).time;
  v = velocityAtTime(key(n).time - 0.001);
  value + v * 0.05 * Math.sin(t * 4 * Math.PI) / Math.exp(5 * t);
} else value;"#,
            is(|t| {
                let s = t - 2.0;
                let more = 4.5 * (s * 4.0 * PI).sin() / (5.0 * s).exp();
                vec![turn(t) + if s >= 0.0 { more } else { 0.0 }]
            }),
        ),
        (
            ROTATION,
            "keys in a circle",
            r#"loopOut("cycle")"#,
            is(|t| vec![if t < 2.0 { turn(t) } else { t.fract() * 90.0 }]),
        ),
        (
            ROTATION,
            "keys there and back",
            r#"loopOut("pingpong")"#,
            is(|t| {
                let k = (t - 1.0).max(0.0) % 2.0;
                vec![if k > 1.0 { 2.0 - k } else { k } * 90.0]
            }),
        ),
        (
            ROTATION,
            "keys on top of each other",
            r#"loopOut("offset")"#,
            is(|t| vec![(t - 1.0).max(0.0) * 90.0]),
        ),
        (
            ROTATION,
            "goes on as fast as it was",
            r#"loopOut("continue")"#,
            is(|t| vec![(t - 1.0).max(0.0) * 90.0]),
        ),
        (
            ROTATION,
            "looks at another layer",
            r#"d = thisComp.layer("Leader").position - position;
radiansToDegrees(Math.atan2(d[1], d[0]))"#,
            is(|t| {
                let [x, y] = lead(t);
                vec![(y - 20.0).atan2(x - 10.0).to_degrees()]
            }),
        ),
        (
            ROTATION,
            "a wheel that rolls",
            r#"r = 50;
thisComp.layer("Leader").position[0] / (2 * Math.PI * r) * 360"#,
            is(|t| vec![lead(t)[0] / (100.0 * PI) * 360.0]),
        ),
        (
            ROTATION,
            "a full turn between two markers",
            r#"m = thisComp.layer("Marked").marker;
linear(time, m.key(1).time, m.key(2).time, 0, 360)"#,
            is(|t| vec![((t - 1.0) / 3.0).clamp(0.0, 1.0) * 360.0]),
        ),
        (
            ROTATION,
            "a function and a loop",
            r#"function square(x) { return x * x; }
var sum = 0;
for (var i = 1; i <= 3; i++) sum += square(i) * time;
sum"#,
            is(|t| vec![14.0 * t]),
        ),
        (
            POSITION,
            "up and down",
            r#"amp = 30; freq = 0.5;
value + [0, amp * Math.sin(freq * time * 2 * Math.PI)]"#,
            is(|t| vec![10.0, 20.0 + 30.0 * (PI * t).sin(), 0.0]),
        ),
        (
            POSITION,
            "around the middle",
            r#"r = 80; a = time * 2;
middle = [thisComp.width / 2, thisComp.height / 2];
middle + [Math.cos(a), Math.sin(a)] * r"#,
            is(|t| {
                let (y, x) = (t * 2.0).sin_cos();
                vec![200.0 + 80.0 * x, 150.0 + 80.0 * y, 0.0]
            }),
        ),
        (
            POSITION,
            "a figure of eight",
            r#"value + [Math.sin(time) * 60, Math.sin(time * 2) * 30]"#,
            is(|t| vec![10.0 + t.sin() * 60.0, 20.0 + (t * 2.0).sin() * 30.0, 0.0]),
        ),
        (
            POSITION,
            "follows a little later",
            r#"thisComp.layer("Leader").position.valueAtTime(time - 0.4)"#,
            is(|t| at(lead(t - 0.4), [0.0; 2])),
        ),
        (
            POSITION,
            "each one later than the last",
            r#"delay = 0.1 * index;
thisComp.layer("Leader").position.valueAtTime(time - delay)"#,
            is(|t| at(lead(t - 0.3), [0.0; 2])),
        ),
        (
            POSITION,
            "some frames later",
            r#"thisComp.layer("Leader").position.valueAtTime(time - framesToTime(5)) + [20, 0]"#,
            is(|t| at(lead(t - 0.2), [20.0, 0.0])),
        ),
        (
            POSITION,
            "beside the layer above",
            r#"thisComp.layer(index - 1).position + [15, 15]"#,
            is(|t| at(lead(t), [15.0; 2])),
        ),
        (
            POSITION,
            "between two layers",
            r#"(thisComp.layer("Leader").position + thisComp.layer("Marked").position) / 2"#,
            is(|t| {
                let [x, y] = lead(t);
                vec![(x + 300.0) / 2.0, (y + 200.0) / 2.0, 0.0]
            }),
        ),
        (
            POSITION,
            "places in a grid",
            r#"columns = 2; i = index - 1;
[50 + (i % columns) * 60, 40 + Math.floor(i / columns) * 60]"#,
            is(|_| vec![50.0, 100.0, 0.0]),
        ),
        (
            POSITION,
            "in the corner",
            r#"margin = 10;
[thisComp.width - width / 2 - margin, thisComp.height - height / 2 - margin]"#,
            is(|_| vec![340.0, 265.0, 0.0]),
        ),
        (
            POSITION,
            "a mirror",
            r#"p = thisComp.layer("Leader").position;
[thisComp.width - p[0], p[1]]"#,
            is(|t| vec![400.0 - lead(t)[0], lead(t)[1], 0.0]),
        ),
        (
            POSITION,
            "follows to the side only",
            r#"[thisComp.layer("Leader").position[0], value[1]]"#,
            is(|t| vec![lead(t)[0], 20.0, 0.0]),
        ),
        (
            POSITION,
            "far away it moves less",
            r#"value + (thisComp.layer("Leader").position - [200, 150]) * 0.25"#,
            is(|t| {
                let [x, y] = lead(t);
                vec![10.0 + (x - 200.0) / 4.0, 20.0 + (y - 150.0) / 4.0, 0.0]
            }),
        ),
        (
            POSITION,
            "slides in",
            r#"linear(time, inPoint, inPoint + 1, [-100, value[1]], value)"#,
            is(|t| vec![-100.0 + 110.0 * t.min(1.0), 20.0, 0.0]),
        ),
        (
            POSITION,
            "leaves softly",
            r#"ease(time, outPoint - 1, outPoint, value, [500, value[1]])"#,
            is(|t| {
                let k = (t - 9.0).clamp(0.0, 1.0);
                vec![10.0 + 490.0 * k * k * (3.0 - 2.0 * k), 20.0, 0.0]
            }),
        ),
        (
            POSITION,
            "thrown",
            r#"v = [50, -60]; g = 100; t = time - inPoint;
value + v * t + [0, g * t * t / 2]"#,
            is(|t| vec![10.0 + 50.0 * t, 20.0 - 60.0 * t + 50.0 * t * t, 0.0]),
        ),
        (
            POSITION,
            "pinned to another layer",
            r#"l = thisComp.layer("Leader");
l.toComp([10, 5])"#,
            is(|t| at(lead(t), [5.0, 2.5])),
        ),
        (
            POSITION,
            "arrays as in any script",
            r#"[0, 1].map(i => thisComp.layer("Leader").position[i] * 2)"#,
            is(|t| at(lead(t), lead(t))),
        ),
        (
            POSITION,
            "somewhere, and it stays there",
            r#"seedRandom(index, true);
random([0, 0], [400, 300])"#,
            holds(|all| {
                all.iter().all(|v| *v == all[0])
                    && (0.0..400.0).contains(&all[0][0])
                    && (0.0..300.0).contains(&all[0][1])
            }),
        ),
        (
            POSITION,
            "a shake",
            r#"wiggle(3, 20)"#,
            holds(|all| {
                let near =
                    |v: &Vec<f64>| (v[0] - 10.0).abs() <= 20.0 && (v[1] - 20.0).abs() <= 20.0;
                all.iter().all(near) && moves(all, 0) && moves(all, 1)
            }),
        ),
        (
            POSITION,
            "a shake to the side",
            r#"[wiggle(3, 20)[0], value[1]]"#,
            holds(|all| moves(all, 0) && !moves(all, 1) && all[0][1] == 20.0),
        ),
        (
            POSITION,
            "a shake in steps",
            r#"posterizeTime(2);
wiggle(5, 30)"#,
            holds(|all| moves(all, 0) && all[1] == all[2] && all[2] != all[3]),
        ),
        (
            POSITION,
            "a shake that begins later",
            r#"time < 1 ? value : wiggle(3, 20)"#,
            holds(|all| all[0] == [10.0, 20.0, 0.0] && all[1] == all[0] && moves(all, 0)),
        ),
        (
            POSITION,
            "a shake without an end",
            r#"freq = 1; amp = 50; loop = 2;
t = time % loop;
a = wiggle(freq, amp, 1, 0.5, t);
b = wiggle(freq, amp, 1, 0.5, t - loop);
linear(t, 0, loop, a, b)"#,
            holds(|all| moves(all, 0) && all[1] == all[4]),
        ),
        (
            OPACITY,
            "fades in",
            r#"linear(time, inPoint, inPoint + 1, 0, 100)"#,
            is(|t| vec![t.min(1.0) * 100.0]),
        ),
        (
            OPACITY,
            "fades in and out",
            r#"f = 1;
Math.min(linear(time, inPoint, inPoint + f, 0, 100), linear(time, outPoint - f, outPoint, 100, 0))"#,
            is(|t| vec![t.min(10.0 - t).min(1.0) * 100.0]),
        ),
        (
            OPACITY,
            "blinks",
            r#"Math.floor(time * 4) % 2 == 0 ? 100 : 0"#,
            is(|t| {
                vec![if (t * 4.0).floor() % 2.0 == 0.0 {
                    100.0
                } else {
                    0.0
                }]
            }),
        ),
        (
            OPACITY,
            "blinks with a wave",
            r#"if (Math.sin(time * 10) > 0) {
  100
} else {
  0
}"#,
            is(|t| vec![if (t * 10.0).sin() > 0.0 { 100.0 } else { 0.0 }]),
        ),
        (
            OPACITY,
            "a pulse",
            r#"50 + 50 * Math.cos(time * Math.PI)"#,
            is(|t| vec![50.0 + 50.0 * (t * PI).cos()]),
        ),
        (
            OPACITY,
            "comes with a marker",
            r#"m = thisComp.layer("Marked").marker;
n = 0;
if (m.numKeys > 0) {
  n = m.nearestKey(time).index;
  if (m.key(n).time > time) n--;
}
n > 0 ? 100 : 0"#,
            is(|t| vec![if t >= 1.0 { 100.0 } else { 0.0 }]),
        ),
        (
            OPACITY,
            "waits for another layer",
            r#"time > thisComp.layer("Leader").inPoint + 2 ? 100 : 20"#,
            is(|t| vec![if t > 2.0 { 100.0 } else { 20.0 }]),
        ),
        (
            OPACITY,
            "fainter with the distance",
            r#"d = length(position, thisComp.layer("Leader").position);
linear(d, 0, 200, 100, 0)"#,
            is(|t| {
                let [x, y] = lead(t);
                vec![100.0 - ((x - 10.0).hypot(y - 20.0) / 2.0).min(100.0)]
            }),
        ),
        (
            OPACITY,
            "from a control on another layer",
            r#"thisComp.layer("Control").effect("Drop Shadow")("distance") * 10"#,
            is(|_| vec![70.0]),
        ),
        (
            OPACITY,
            "a countdown",
            r#"100 - Math.floor(time) * 10"#,
            is(|t| vec![100.0 - t.floor() * 10.0]),
        ),
        (
            OPACITY,
            "seconds out of a timecode",
            r#"parseInt(timeToTimecode(time, 25).split(":")[2], 10)"#,
            is(|t| vec![t.floor()]),
        ),
        (
            SCALE,
            "breathes",
            r#"s = 100 + Math.sin(time * 2 * Math.PI) * 10;
[s, s]"#,
            is(|t| vec![100.0 + (t * TAU).sin() * 10.0; 2]),
        ),
        (
            SCALE,
            "turns over",
            r#"[value[0] * (Math.floor(time) % 2 == 0 ? 1 : -1), value[1]]"#,
            is(|t| {
                vec![
                    if t.floor() % 2.0 == 0.0 {
                        100.0
                    } else {
                        -100.0
                    },
                    100.0,
                ]
            }),
        ),
        (
            SCALE,
            "as large as before, but squashed",
            r#"x = 100 + Math.sin(time * 5) * 20;
[x, 100 * 100 / x]"#,
            is(|t| {
                let x = 100.0 + (t * 5.0).sin() * 20.0;
                vec![x, 10000.0 / x]
            }),
        ),
        (
            SCALE,
            "pops up",
            r#"t = time - inPoint;
s = 100 * (1 - Math.exp(-6 * t) * Math.cos(t * 12));
[s, s]"#,
            is(|t| vec![100.0 * (1.0 - (-6.0 * t).exp() * (t * 12.0).cos()); 2]),
        ),
        (
            SCALE,
            "stays as large as it was",
            r#"p = thisComp.layer("Leader").scale;
[value[0] / p[0] * 100, value[1] / p[1] * 100]"#,
            is(|_| vec![200.0, 200.0]),
        ),
    ]
}

#[test]
fn everyday_expressions_are_right() {
    let all = examples();
    assert!(all.len() >= 50);
    let mut wrong = Vec::new();
    for (p, name, text, check) in all {
        let (mut w, me) = scene();
        w.write(me, &p, text);
        let got: Vec<Vec<f64>> = TIMES.map(|t| w.at(me, &p, t).components()).to_vec();
        for problem in w.problems() {
            wrong.push(format!("{name}: {}", problem.message));
        }
        match check {
            Check::Is(f) => {
                for (t, got) in TIMES.iter().zip(&got) {
                    let want = f(*t);
                    let near = |(a, b): (&f64, &f64)| (a - b).abs() < 1e-6;
                    if got.len() < want.len() || !want.iter().zip(got).all(near) {
                        wrong.push(format!("{name} at {t}: {got:?}, not {want:?}"));
                    }
                }
            }
            Check::Holds(f) if !f(&got) => wrong.push(format!("{name}: {got:?}")),
            Check::Holds(_) => {}
        }
    }
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
