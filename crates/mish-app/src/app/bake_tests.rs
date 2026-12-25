// SPDX-License-Identifier: GPL-3.0-only
//! Expressions that become keyframes from the menu.

use super::{Launch, MishApp};
use crate::actions::Action;
use crate::i18n::Lang;
use crate::session::Session;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use mish_core::layer::props;
use mish_core::layer::{Layer, LayerKind};
use mish_core::property::path;
use mish_core::{Command, Expression, Id, LayerRef, Property, Time};
use std::time::{Duration, Instant};

const COMP: Id = Id(1);
const CLIP: Id = Id(2);

/// A ten-second composition at 29.97 with one layer.
fn window() -> Harness<'static, MishApp> {
    let mut s = Session::untitled();
    let settings = crate::dialogs::default_comp();
    let end = settings.duration;
    s.apply_in(
        Command::AddComp {
            id: COMP,
            name: "Main".into(),
            parent: None,
            settings,
        },
        None,
    );
    let kind = LayerKind::Solid {
        color: [0.9, 0.3, 0.2, 1.0],
        width: 640,
        height: 360,
    };
    s.apply_in(
        Command::AddLayer {
            comp: COMP,
            id: CLIP,
            index: 0,
            layer: Box::new(Layer::new("Clip", kind, Time::ZERO, end)),
        },
        None,
    );
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| {
            MishApp::new(
                cc,
                Launch {
                    session: Some(s),
                    adapter: "test".into(),
                    lang: Some(Lang::En),
                    frame: Some(100),
                    ..Launch::default()
                },
            )
        });
    h.run_steps(3);
    h
}

const AT: LayerRef = LayerRef {
    comp: COMP,
    layer: CLIP,
};

fn write(h: &mut Harness<'_, MishApp>, text: &str) {
    let s = h.state_mut().session.as_mut().expect("session");
    s.apply_in(
        Command::SetExpression {
            at: AT,
            path: path(&[props::TRANSFORM, props::OPACITY]),
            expression: Some(Expression::new(text)),
        },
        None,
    );
}

fn opacity(h: &Harness<'_, MishApp>) -> Property {
    let s = h.state().session.as_ref().expect("session");
    let l = &s.doc.project().comp(COMP).expect("comp").layers[&CLIP];
    let p = l.props.get(&path(&[props::TRANSFORM, props::OPACITY]));
    p.expect("opacity").clone()
}

fn choose(h: &mut Harness<'_, MishApp>) {
    h.get_by_label("Animation").click();
    h.run_steps(4);
    h.get_by_label("Bake Expressions to Keyframes").click();
    h.run_steps(2);
}

fn wait(h: &mut Harness<'_, MishApp>) {
    let start = Instant::now();
    while h.state().jobs.busy() {
        assert!(start.elapsed() < Duration::from_secs(20));
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
    }
    h.run_steps(3);
}

#[test]
fn expressions_become_keys_and_come_back_by_undo() {
    let mut h = window();
    write(&mut h, "time * 10");
    // Nothing is selected.
    assert!(!h.state().enabled(Action::BakeExpressions));
    let st = h.state_mut().timelines.entry(COMP).or_default();
    st.selected.insert(CLIP);
    choose(&mut h);
    wait(&mut h);
    let p = opacity(&h);
    assert_eq!(p.keys.len(), 300);
    assert!(p.expression.as_ref().is_some_and(|e| !e.enabled));
    assert_eq!(h.state().notice, None);
    // There is nothing more to bake.
    assert!(!h.state().enabled(Action::BakeExpressions));
    h.state_mut().run(Action::Undo);
    let p = opacity(&h);
    assert!(p.keys.is_empty() && p.live_expression() == Some("time * 10"));

    // A wrong one makes nothing, and the status says why.
    write(&mut h, "time * nothing");
    choose(&mut h);
    wait(&mut h);
    assert!(opacity(&h).keys.is_empty());
    let notice = h.state().notice.clone().unwrap_or_default();
    assert!(notice.contains("nothing is not defined"), "{notice}");

    // Keys of an expression that is another one by now are not put in.
    write(&mut h, "time");
    h.state_mut().run(Action::BakeExpressions);
    write(&mut h, "time * 2");
    wait(&mut h);
    let p = opacity(&h);
    assert!(p.keys.is_empty() && p.live_expression() == Some("time * 2"));
    let notice = h.state().notice.clone().unwrap_or_default();
    assert!(notice.contains("changed"), "{notice}");
}
