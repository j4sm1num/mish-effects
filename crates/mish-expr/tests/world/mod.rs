// SPDX-License-Identifier: GPL-3.0-only
//! A small project to write expressions in.
#![allow(dead_code)]

use mish_core::layer::{LayerKind, props};
use mish_core::project::CompSettings;
use mish_core::property::path;
use mish_core::time::FLICKS_PER_SECOND;
use mish_core::{
    Command, Doc, Expression, FrameRate, Id, Keyframe, Layer, LayerRef, Project, Time, Value,
};
use mish_expr::{Evaluator, Host, Problem};

pub const S: i64 = FLICKS_PER_SECOND;
pub const OPACITY: [&str; 2] = [props::TRANSFORM, props::OPACITY];
pub const POSITION: [&str; 2] = [props::TRANSFORM, props::POSITION];

pub struct World {
    pub doc: Doc,
    pub comp: Id,
}

pub fn secs(t: f64) -> Time {
    Time((t * S as f64).round() as i64)
}

pub fn host() -> Host {
    Host {
        params: Some(|kind| match kind {
            "drop_shadow" => vec!["color", "opacity", "distance"],
            "choices" => vec!["way", "on"],
            _ => Vec::new(),
        }),
        switch: Some(|kind, param| (kind, param) == ("choices", "on")),
        rect: Some(|_, layer, _| {
            matches!(layer.kind, LayerKind::Solid { .. }).then_some([1.0, 2.0, 30.0, 40.0])
        }),
    }
}

impl World {
    pub fn new() -> World {
        let mut doc = Doc::new(Project::new());
        let comp = World::comp(&mut doc, "Main");
        World { doc, comp }
    }

    pub fn comp(doc: &mut Doc, name: &str) -> Id {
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
    pub fn layer(&mut self, name: &str, kind: LayerKind, at: [f64; 2]) -> LayerRef {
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

    pub fn solid(&mut self, name: &str, at: [f64; 2]) -> LayerRef {
        let kind = LayerKind::Solid {
            color: [1.0; 4],
            width: 100,
            height: 50,
        };
        self.layer(name, kind, at)
    }

    pub fn run(&mut self, c: Command) {
        self.doc.apply(c).expect("applies");
    }

    pub fn write(&mut self, at: LayerRef, p: &[&str], text: &str) {
        self.run(Command::SetExpression {
            at,
            path: path(p),
            expression: Some(Expression::new(text)),
        });
    }

    pub fn keys(&mut self, at: LayerRef, p: &[&str], keys: &[(f64, Value)]) {
        for (t, v) in keys {
            self.run(Command::SetKey {
                at,
                path: path(p),
                key: Keyframe::linear(secs(*t), v.clone(), 1),
            });
        }
    }

    pub fn ask<R: Send + 'static>(
        &self,
        f: impl Fn(&Project, &mut Evaluator) -> R + Clone + Send + 'static,
    ) -> R {
        mish_expr::with(self.doc.project(), host(), f).expect("there are expressions")
    }

    pub fn at(&self, at: LayerRef, p: &[&str], t: f64) -> Value {
        let p = path(p);
        self.ask(move |_, e| e.value(at.comp, at.layer, &p, secs(t)).expect("value"))
    }

    pub fn problems(&self) -> Vec<Problem> {
        self.ask(|_, e| e.problems())
    }
}

pub fn round(v: Value) -> Vec<f64> {
    let c = v.components();
    c.iter().map(|v| (v * 1e4).round() / 1e4 + 0.0).collect()
}
