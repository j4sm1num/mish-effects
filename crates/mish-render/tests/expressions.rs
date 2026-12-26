// SPDX-License-Identifier: GPL-3.0-only
//! A frame with expressions is the frame with the same values in keyframes: the plan has the
//! same key, which stands for every pixel. No GPU is needed for that.

mod common;

use common::{B, S};
use mish_core::layer::{LayerKind, MatteMode, Switch, TrackMatte, props};
use mish_core::project::MotionBlur;
use mish_core::property::{Interp, path};
use mish_core::{Command, Expression, Id, Keyframe, LayerRef, Property, Time, Value};
use mish_render::{RenderSettings, expression_problems, plan};
use std::time::{Duration, Instant};

const WHITE: [f64; 4] = [1.0; 4];

fn keys(b: &mut B, at: LayerRef, p: &[&str], all: &[(i64, Value)]) {
    for (frame, v) in all {
        let t = Time(frame * S / 30);
        b.ap(Command::SetKey {
            at,
            path: path(p),
            key: Keyframe::linear(t, v.clone(), 1).with_interp(Interp::Linear),
        });
    }
}

fn write(b: &mut B, at: LayerRef, p: &[&str], text: &str) {
    b.ap(Command::SetExpression {
        at,
        path: path(p),
        expression: Some(Expression::new(text)),
    });
}

fn switch(b: &mut B, at: LayerRef, switch: Switch) {
    b.ap(Command::SetSwitch {
        at,
        switch,
        on: true,
    });
}

/// Moves a property by keyframes, or by an expression that follows a null with those.
struct Mover {
    written: bool,
}

impl Mover {
    fn go(&self, b: &mut B, at: LayerRef, p: &[&str], all: &[(i64, Value)]) {
        let null = b.layer(at.comp, LayerKind::Null, [0.0, 0.0]);
        let name = match all[0].1 {
            Value::Scalar(_) => props::ROTATION_Z,
            _ => props::POSITION,
        };
        keys(b, null, &[props::TRANSFORM, name], all);
        b.ap(Command::RenameLayer {
            at: null,
            name: format!("null {}", null.layer.0),
        });
        if self.written {
            let what = if name == props::POSITION {
                "position"
            } else {
                "rotation"
            };
            let text = format!("thisComp.layer('null {}').{what}", null.layer.0);
            write(b, at, p, &text);
        } else {
            keys(b, at, p, all);
        }
    }
}

const PLACE: [&str; 2] = [props::TRANSFORM, props::POSITION];
const TURN: [&str; 2] = [props::TRANSFORM, props::ROTATION_Z];
const OPACITY: [&str; 2] = [props::TRANSFORM, props::OPACITY];

fn to(x: f64, y: f64) -> Value {
    Value::Vec3([x, y, 0.0])
}

fn far() -> Vec<(i64, Value)> {
    vec![
        (0, to(0.0, 10.0)),
        (7, to(310.0, 40.0)),
        (40, to(20.0, 90.0)),
    ]
}

fn turn() -> Vec<(i64, Value)> {
    vec![(0, Value::Scalar(10.0)), (30, Value::Scalar(95.0))]
}

/// The same scene twice, and the same plans.
fn same(what: &str, build: impl Fn(&mut B, &Mover) -> Id) {
    let make = |written| {
        let mut b = B::new();
        let c = build(&mut b, &Mover { written });
        (b, c)
    };
    let ((moved, c), (written, _)) = (make(false), make(true));
    let mut seen = Vec::new();
    for frame in [0, 1, 5, 7, 20] {
        let t = Time(frame * S / 30);
        for downsample in [1, 3] {
            let s = RenderSettings {
                downsample,
                ..RenderSettings::default()
            };
            let [a, b] = [&moved, &written].map(|b| plan(b.p(), c, t, &s).expect("a plan").key);
            assert_eq!(a, b, "{what}, frame {frame}");
            seen.push(a);
        }
    }
    assert_eq!(expression_problems(written.p()), Vec::<String>::new());
    seen.sort_unstable();
    seen.dedup();
    assert_eq!(seen.len(), 10, "{what}: nothing moves");
}

fn blur(b: &mut B, c: Id) {
    b.motion_blur(
        c,
        MotionBlur {
            enabled: true,
            shutter_angle: 180.0,
            shutter_phase: -90.0,
            samples: 8,
        },
    );
}

#[test]
fn expressions_draw_what_keyframes_draw() {
    same("a layer", |b, m| {
        let c = b.comp(320, 180, [0.0; 3]);
        let l = b.solid(c, WHITE, 20, 20, [0.0, 0.0]);
        m.go(b, l, &PLACE, &far());
        m.go(b, l, &OPACITY, &turn());
        c
    });
    same("motion blur and a parent", |b, m| {
        let c = b.comp(320, 180, [0.0; 3]);
        blur(b, c);
        let l = b.solid(c, WHITE, 20, 20, [30.0, 0.0]);
        let parent = b.layer(c, LayerKind::Null, [0.0, 0.0]);
        b.ap(Command::SetParent {
            at: l,
            parent: Some(parent.layer),
        });
        m.go(b, parent, &PLACE, &far());
        m.go(b, l, &TURN, &turn());
        switch(b, l, Switch::MotionBlur);
        c
    });
    for collapse in [false, true] {
        same("a nested composition", |b, m| {
            let inner = b.comp(200, 100, [0.0; 3]);
            let c = b.comp(320, 180, [0.0; 3]);
            blur(b, c);
            blur(b, inner);
            let l = b.solid(inner, WHITE, 20, 20, [30.0, 0.0]);
            m.go(b, l, &PLACE, &far());
            switch(b, l, Switch::MotionBlur);
            let n = b.layer(c, LayerKind::Comp { item: inner }, [0.0, 0.0]);
            m.go(b, n, &PLACE, &far());
            switch(b, n, Switch::MotionBlur);
            if collapse {
                switch(b, n, Switch::Collapse);
            }
            c
        });
    }
    same("time remap", |b, m| {
        let inner = b.comp(200, 100, [0.0; 3]);
        let c = b.comp(320, 180, [0.0; 3]);
        let l = b.solid(inner, WHITE, 20, 20, [30.0, 0.0]);
        keys(b, l, &PLACE, &far());
        let n = b.layer(c, LayerKind::Comp { item: inner }, [0.0, 0.0]);
        b.ap(Command::InsertProperty {
            at: n,
            path: path(&[props::TIME_REMAP]),
            prop: Property::new(Value::Scalar(0.0)),
        });
        let time = [(0, Value::Scalar(0.9)), (30, Value::Scalar(0.1))];
        m.go(b, n, &[props::TIME_REMAP], &time);
        c
    });
    same("a matte", |b, m| {
        let c = b.comp(320, 180, [0.0; 3]);
        let matte = b.solid(c, WHITE, 90, 90, [0.0, 0.0]);
        let l = b.solid(c, WHITE, 320, 180, [0.0, 0.0]);
        b.ap(Command::SetTrackMatte {
            at: l,
            matte: Some(TrackMatte {
                layer: matte.layer,
                mode: MatteMode::Alpha,
            }),
        });
        m.go(b, matte, &PLACE, &far());
        c
    });
}

#[test]
fn an_endless_expression_costs_a_moment_and_nothing_else() {
    let mut b = B::new();
    let c = b.comp(320, 180, [0.0; 3]);
    let l = b.solid(c, WHITE, 20, 20, [0.0, 0.0]);
    let mut all = vec![l];
    for _ in 0..100 {
        all.push(b.solid(c, WHITE, 20, 20, [0.0, 0.0]));
    }
    let keyed = plan(b.p(), c, Time::ZERO, &RenderSettings::default()).expect("a plan");
    for l in all {
        write(&mut b, l, &OPACITY, "while (true) {} // of the renderer");
    }
    let start = Instant::now();
    for frame in 0..30 {
        let t = Time(frame * S / 30);
        let p = plan(b.p(), c, t, &RenderSettings::default()).expect("a plan");
        assert_eq!(p.key, keyed.key);
    }
    assert!(start.elapsed() < Duration::from_secs(4));
    let told = expression_problems(b.p());
    assert_eq!(told.len(), 101);
    assert!(told[0].contains("stopped"), "{told:?}");
}

/// What only the renderer knows.
#[test]
fn expressions_can_ask_for_parameters_and_sizes() {
    let mut b = B::new();
    let c = b.comp(320, 180, [0.0; 3]);
    let l = b.solid(c, WHITE, 120, 20, [0.0, 0.0]);
    let id = b.p().peek_id();
    let d = mish_effects::find("glow").expect("the glow");
    b.ap(Command::AddEffect {
        at: l,
        index: 0,
        effect: mish_core::effect::Effect::new(id, d.id),
        props: d.props([120.0, 20.0]),
    });
    let text = "effect('Glow')(1).value + sourceRectAtTime().width";
    write(&mut b, l, &OPACITY, text);
    let first = d.params[0].default_value([120.0, 20.0]).components()[0];
    let got = mish_expr::with(b.p(), mish_render::plan::host(), move |_, e| {
        e.value(c, l.layer, &path(&OPACITY), Time::ZERO)
    });
    assert_eq!(expression_problems(b.p()), Vec::<String>::new());
    assert_eq!(got, Some(Some(Value::Scalar(first + 120.0))));
}

/// A text that changes: by keyframes that hold, and as a counter that an expression makes. Each
/// frame has the plan of the same text written into its layer.
#[test]
fn a_text_changes_over_time() {
    let texts = |b: &mut B, c: Id, text: &str| {
        let id = b.p().peek_id();
        let l = mish_core::Layer::text("t", text, "IBM Plex Sans", 40.0, Time::ZERO, Time(9 * S));
        b.ap(Command::AddLayer {
            comp: c,
            id,
            index: 0,
            layer: Box::new(l),
        });
        LayerRef { comp: c, layer: id }
    };
    let plan_at = |b: &B, c: Id, frame: i64| {
        let t = Time(frame * S / 30);
        let p = plan(b.p(), c, t, &RenderSettings::default()).expect("a plan");
        p.key
    };
    let source = [props::TEXT, props::SOURCE_TEXT];
    let written = |text: &str| {
        let mut b = B::new();
        let c = b.comp(320, 180, [0.0; 3]);
        texts(&mut b, c, text);
        plan_at(&b, c, 0)
    };
    let mut b = B::new();
    let c = b.comp(320, 180, [0.0; 3]);
    let at = texts(&mut b, c, "One");
    let l = b.p().comp(c).expect("comp").layers[&at.layer].clone();
    for command in mish_anim::text::toggle(at, &l, Time::ZERO) {
        b.ap(command);
    }
    let l = b.p().comp(c).expect("comp").layers[&at.layer].clone();
    let two = mish_anim::text::write(at, &l, Time(S), "Two".into(), Default::default());
    two.into_iter().for_each(|command| b.ap(command));
    assert_eq!(plan_at(&b, c, 0), written("One"));
    assert_eq!(plan_at(&b, c, 29), written("One"));
    assert_eq!(plan_at(&b, c, 30), written("Two"));
    // A counter, with what the text has at that time in it.
    write(&mut b, at, &source, "value + ' ' + timeToFrames(time)");
    assert_eq!(plan_at(&b, c, 0), written("One 0"));
    assert_eq!(plan_at(&b, c, 42), written("Two 42"));
    // Another layer reads what is shown, not what was written first.
    let mut b2 = B::new();
    let c2 = b2.comp(320, 180, [0.0; 3]);
    let first = texts(&mut b2, c2, "One");
    b2.ap(Command::RenameLayer {
        at: first,
        name: "first".into(),
    });
    let kind = Property::new(Value::Text("Shown".into()));
    b2.ap(Command::InsertProperty {
        at: first,
        path: path(&source),
        prop: kind,
    });
    write(
        &mut b2,
        first,
        &[props::TRANSFORM, props::ROTATION_Z],
        "text.sourceText.length",
    );
    let turned = plan_at(&b2, c2, 0);
    b2.ap(Command::SetExpression {
        at: first,
        path: path(&[props::TRANSFORM, props::ROTATION_Z]),
        expression: None,
    });
    b2.ap(Command::SetValue {
        at: first,
        path: path(&[props::TRANSFORM, props::ROTATION_Z]),
        value: Value::Scalar(5.0),
    });
    assert_eq!(plan_at(&b2, c2, 0), turned);
}
