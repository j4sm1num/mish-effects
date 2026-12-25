// SPDX-License-Identifier: GPL-3.0-only
//! The thread that works out what the expressions of the open composition give now, and what
//! is wrong with them.

use super::Place;
use mish_core::project::Comp;
use mish_core::{Command, Expression, Id, LayerRef, Project, Property, Time, Value};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant};

/// Values are looked at while they run by, and the player needs the computer more.
const WHILE_PLAYING: Duration = Duration::from_millis(100);

/// What an expression gives.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shown {
    /// `None` if it fails at this time: then the property has the value of its keyframes.
    pub value: Option<Value>,
    /// What went wrong, now or at another time that was looked at.
    pub problem: Option<Problem>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub message: String,
    /// Line and column from 1.
    pub place: Option<(usize, usize)>,
}

/// An expression that is being written.
#[derive(Clone, Debug, PartialEq)]
pub struct Draft {
    pub place: Place,
    pub text: String,
}

/// The expressions of a composition at one time.
#[derive(Debug)]
pub struct Seen {
    pub comp: Id,
    pub all: HashMap<Place, Shown>,
    /// The same properties as the picture has them: with plain values, and where a layer
    /// turns along its path, with the way it goes.
    plain: Vec<(Place, Property)>,
    /// The one that was being written then.
    pub draft: Option<(Draft, Shown)>,
}

impl Seen {
    /// The composition as it is drawn. What an expression gives stands in the place of the
    /// expression; without one now, a property is as it is in `comp`.
    pub fn drawn(&self, comp: &Comp) -> Comp {
        let mut out = comp.clone();
        for (place, plain) in &self.plain {
            let old = comp.layers.get(&place.at.layer);
            let old = old.and_then(|l| l.props.get(&place.path));
            if old.is_some_and(|p| p.live_expression().is_some())
                && let Some(l) = out.layers.get_mut(&place.at.layer)
                && let Some(p) = l.props.get_mut(&place.path)
            {
                *p = plain.clone();
            }
        }
        out
    }

    /// The first property of a layer, by its path, whose expression fails, and how many do.
    pub fn wrong(&self, at: LayerRef) -> Option<(&Place, &Problem, usize)> {
        let own = self.all.iter().filter(|(p, _)| p.at == at);
        let wrong = own.filter_map(|(p, s)| Some((p, s.problem.as_ref()?)));
        let wrong: Vec<_> = wrong.collect();
        let first = wrong.iter().min_by_key(|(p, _)| &p.path)?;
        Some((first.0, first.1, wrong.len()))
    }
}

struct Ask {
    project: Project,
    comp: Id,
    t: Time,
    draft: Option<Draft>,
}

impl Ask {
    fn same(&self, project: &Project, comp: Id, t: Time) -> bool {
        self.comp == comp && self.t == t && self.project.items.ptr_eq(&project.items)
    }
}

pub struct Watch {
    /// `None` until something is asked: most projects have no expressions.
    asks: Option<Sender<Ask>>,
    tell: Sender<Seen>,
    answers: Receiver<Seen>,
    asked: Option<Ask>,
    since: Instant,
    seen: Option<Arc<Seen>>,
    waiting: usize,
    ctx: egui::Context,
}

impl Watch {
    pub fn new(ctx: egui::Context) -> Watch {
        let (tell, answers) = mpsc::channel();
        Watch {
            asks: None,
            tell,
            answers,
            asked: None,
            since: Instant::now(),
            seen: None,
            waiting: 0,
            ctx,
        }
    }

    pub fn poll(&mut self) {
        while let Ok(seen) = self.answers.try_recv() {
            self.seen = Some(Arc::new(seen));
            self.waiting = 0;
        }
    }

    /// What is known of this composition, maybe of a moment ago.
    pub fn seen(&self, comp: Id) -> Option<Arc<Seen>> {
        self.seen.clone().filter(|s| s.comp == comp)
    }

    /// The last thing asked for has not been worked out yet.
    #[cfg(test)]
    pub fn busy(&self) -> bool {
        self.waiting > 0
    }

    /// Say what is on the screen. Asks only if that is new.
    pub fn want(
        &mut self,
        project: &Project,
        comp: Id,
        t: Time,
        draft: Option<Draft>,
        playing: bool,
    ) {
        if let Some(last) = &self.asked
            && last.same(project, comp, t)
            && last.draft == draft
        {
            return;
        }
        if draft.is_none() && !mish_expr::any(project) {
            self.asked = None;
            self.seen = None;
            return;
        }
        if playing && draft.is_none() && self.since.elapsed() < WHILE_PLAYING {
            return;
        }
        let ask = || Ask {
            project: project.clone(),
            comp,
            t,
            draft: draft.clone(),
        };
        let start = || start(self.tell.clone(), self.ctx.clone());
        let asks = self.asks.get_or_insert_with(start);
        if asks.send(ask()).is_err() {
            // It is started again with the next question.
            self.asks = None;
            return;
        }
        self.asked = Some(ask());
        self.since = Instant::now();
        self.waiting += 1;
    }
}

fn start(tell: Sender<Seen>, ctx: egui::Context) -> Sender<Ask> {
    let (asks, all) = mpsc::channel::<Ask>();
    let run = move || {
        while let Ok(mut ask) = all.recv() {
            // Only the last question matters.
            while let Ok(next) = all.try_recv() {
                ask = next;
            }
            if tell.send(look(&ask)).is_err() {
                return;
            }
            ctx.request_repaint();
        }
    };
    // Without the thread nothing is shown and the sender says that nobody listens.
    let _ = std::thread::Builder::new()
        .name("expression values".into())
        .spawn(run);
    asks
}

fn look(ask: &Ask) -> Seen {
    let (comp, t) = (ask.comp, ask.t);
    let mut places = Vec::new();
    if let Some(c) = ask.project.comp(comp) {
        for layer in &c.order {
            let own = mish_expr::with_expressions(&ask.project, comp, *layer);
            places.extend(own.into_iter().map(|(at, path)| Place { at, path }));
        }
    }
    let draft = ask.draft.clone().and_then(|d| {
        let mut p = ask.project.clone();
        let (at, path) = (d.place.at, d.place.path.clone());
        let expression = Some(Expression::new(&d.text));
        let set = Command::SetExpression {
            at,
            path,
            expression,
        };
        // A layer that is locked keeps what it has.
        set.apply(&mut p).ok()?;
        let shown = values(&p, vec![d.place.clone()], t).remove(&d.place);
        Some((d, shown.unwrap_or_default()))
    });
    let all = values(&ask.project, places.clone(), t);
    Seen {
        comp,
        all,
        plain: plain(&ask.project, places, t),
        draft,
    }
}

/// The properties with plain values. `places` has those of a layer one after the other.
fn plain(project: &Project, places: Vec<Place>, t: Time) -> Vec<(Place, Property)> {
    if places.is_empty() {
        return Vec::new();
    }
    let host = mish_render::plan::host();
    let made = mish_expr::with(project, host, move |project, e| {
        let mut out = Vec::with_capacity(places.len());
        for own in places.chunk_by(|a, b| a.at == b.at) {
            let at = own[0].at;
            let layer = project.comp(at.comp).and_then(|c| c.layers.get(&at.layer));
            let now = layer.and_then(|l| e.layer(at.comp, at.layer, l, t));
            let Some(now) = now else { continue };
            for p in own {
                out.extend(now.props.get(&p.path).map(|prop| (p.clone(), prop.clone())));
            }
        }
        out
    });
    made.unwrap_or_default()
}

fn values(project: &Project, places: Vec<Place>, t: Time) -> HashMap<Place, Shown> {
    if places.is_empty() {
        return HashMap::new();
    }
    let host = mish_render::plan::host();
    let made = mish_expr::with(project, host, move |_, e| {
        let values = places.iter().map(|p| {
            let value = e.given(p.at.comp, p.at.layer, &p.path, t);
            (
                p.clone(),
                Shown {
                    value,
                    problem: None,
                },
            )
        });
        let mut all: HashMap<Place, Shown> = values.collect();
        for wrong in e.problems() {
            let (comp, layer) = (wrong.comp, wrong.layer);
            let place = Place {
                at: LayerRef { comp, layer },
                path: wrong.path,
            };
            if let Some(s) = all.get_mut(&place) {
                s.problem = Some(Problem {
                    message: wrong.message,
                    place: wrong.place,
                });
            }
        }
        all
    });
    made.unwrap_or_default()
}
