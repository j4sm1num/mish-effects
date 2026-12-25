// SPDX-License-Identifier: GPL-3.0-only
//! Expressions: scripts that give the values of properties (docs/adr/026).
//!
//! [`with`] hands the project to an [`Evaluator`], which gives layers and compositions back
//! with a plain value in the place of every expression. Whatever draws or plays them needs to
//! know nothing of expressions.
#![forbid(unsafe_code)]

mod bake;
pub mod complete;
pub mod engine;
mod fast;
pub mod motion;
pub mod refer;
pub mod rewrite;
pub mod words;

pub use bake::{bake, with_expressions};
pub use engine::{Evaluator, Host, Problem};

use imbl::OrdMap;
use mish_anim::time::{is_active, layer_time};
use mish_anim::transform::{IDENTITY, Mat4, mul, transform_at};
use mish_core::layer::{AutoOrient, props};
use mish_core::property::PropNode;
use mish_core::{Comp, Id, Keyframe, Layer, Project, PropGroup, Time, Value};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, mpsc};
use std::time::{Duration, Instant};

use engine::Pulse;

/// The paths of the properties in `g` whose expressions run.
fn live(g: &PropGroup, at: &mut Vec<String>, out: &mut Vec<Vec<String>>) {
    for (name, node) in &g.0 {
        at.push(name.clone());
        match node {
            PropNode::Prop(p) if p.live_expression().is_some() => out.push(at.clone()),
            PropNode::Prop(_) => {}
            PropNode::Group(g) => live(g, at, out),
        }
        at.pop();
    }
}

fn any_live(g: &PropGroup) -> bool {
    g.0.values().any(|n| match n {
        PropNode::Prop(p) => p.live_expression().is_some(),
        PropNode::Group(g) => any_live(g),
    })
}

/// Which compositions have expressions. Looked at again only where something has changed.
#[derive(Default)]
struct Known {
    project: Project,
    comps: HashMap<Id, (imbl::OrdMap<Id, Layer>, bool)>,
    any: bool,
}

impl Known {
    fn follow(&mut self, project: &Project) -> bool {
        if self.project.items.ptr_eq(&project.items) {
            return self.any;
        }
        self.project = project.clone();
        let mut now = HashMap::new();
        for (id, _, c) in project.comps() {
            let live = match self.comps.get(&id) {
                Some((old, live)) if old.ptr_eq(&c.layers) => *live,
                _ => c.layers.values().any(|l| any_live(&l.props)),
            };
            now.insert(id, (c.layers.clone(), live));
        }
        self.any = now.values().any(|c| c.1);
        self.comps = now;
        self.any
    }
}

/// A job for the thread of the expressions.
type Job = Box<dyn FnOnce(&mut Evaluator) + Send>;

struct Worker {
    jobs: mpsc::Sender<Job>,
    pulse: Arc<Pulse>,
}

/// Threads that were given up and still run.
static LOST: AtomicUsize = AtomicUsize::new(0);
const MAX_LOST: usize = 16;
/// How often to look whether the thread still gets on, and how long it may be found at the
/// same value.
const LOOK: Duration = Duration::from_millis(100);
const PATIENCE: Duration = Duration::from_millis(1200);
/// What counts between two looks at most, for the computer may have been asleep. On a busy one
/// they are further apart than they should be, and that does count.
const MOST: Duration = Duration::from_millis(400);

impl Worker {
    fn start(host: Host) -> Option<Worker> {
        let (jobs, todo) = mpsc::channel::<Job>();
        let pulse = Arc::new(Pulse::default());
        let own = pulse.clone();
        std::thread::Builder::new()
            .name("expressions".into())
            .stack_size(engine::STACK)
            .spawn(move || {
                // Without an engine every job is dropped, and who waits for it sees that.
                if let Ok(mut e) = Evaluator::new(host, own) {
                    todo.into_iter().for_each(|job| job(&mut e));
                }
            })
            .ok()?;
        Some(Worker { jobs, pulse })
    }
}

/// Says when the job of a thread has ended, however it did.
struct Ends(Arc<AtomicBool>, Arc<AtomicBool>);

impl Drop for Ends {
    fn drop(&mut self) {
        self.0.store(true, SeqCst);
        // Whoever gave it up has counted it.
        if self.1.swap(false, SeqCst) {
            LOST.fetch_sub(1, SeqCst);
        }
    }
}

thread_local! {
    static KNOWN: RefCell<Known> = RefCell::default();
    /// Every thread that draws or plays has its own, so none waits for another.
    static WORKER: RefCell<Option<Worker>> = const { RefCell::new(None) };
}

/// Runs `f` with what works out the expressions of `project`. `None` if it has none, or if
/// they cannot run at all; then the keyframes count.
///
/// This waits for the expressions: never call it on the thread of a window.
pub fn with<R: Send + 'static>(
    project: &Project,
    host: Host,
    f: impl Fn(&Project, &mut Evaluator) -> R + Clone + Send + 'static,
) -> Option<R> {
    if !KNOWN.with(|k| k.borrow_mut().follow(project)) {
        return None;
    }
    WORKER.with(|w| {
        let mut w = w.borrow_mut();
        // Whoever hangs is known the next time, and the rest is worked out without it.
        while LOST.load(SeqCst) < MAX_LOST {
            if w.is_none() {
                *w = Worker::start(host);
            }
            match ask(w.as_ref()?, project, f.clone()) {
                Answer::Here(r) => return Some(r),
                Answer::Hangs => *w = None,
                Answer::Gone => {
                    // The next time there is another one.
                    *w = None;
                    return None;
                }
            }
        }
        None
    })
}

enum Answer<R> {
    Here(R),
    Hangs,
    Gone,
}

fn ask<R: Send + 'static>(
    w: &Worker,
    project: &Project,
    f: impl FnOnce(&Project, &mut Evaluator) -> R + Send + 'static,
) -> Answer<R> {
    let (tell, answer) = mpsc::sync_channel(1);
    let (ended, lost) = (Arc::<AtomicBool>::default(), Arc::<AtomicBool>::default());
    let ends = Ends(ended.clone(), lost.clone());
    let own = project.clone();
    let job: Job = Box::new(move |e| {
        let _ends = ends;
        e.follow(&own);
        let _ = tell.send(f(&own, e));
    });
    if w.jobs.send(job).is_err() {
        return Answer::Gone;
    }
    let (mut at, mut same, mut last) = (None, Duration::ZERO, Instant::now());
    loop {
        match answer.recv_timeout(LOOK) {
            Ok(r) => return Answer::Here(r),
            Err(mpsc::RecvTimeoutError::Disconnected) => return Answer::Gone,
            Err(mpsc::RecvTimeoutError::Timeout) => {}
        }
        let now = w.pulse.busy();
        let passed = last.elapsed().min(MOST);
        last = Instant::now();
        same = if now.is_some() && now == at {
            same + passed
        } else {
            Duration::ZERO
        };
        at = now;
        if same < PATIENCE {
            continue;
        }
        w.pulse.blame(project);
        LOST.fetch_add(1, SeqCst);
        lost.store(true, SeqCst);
        if ended.load(SeqCst) && lost.swap(false, SeqCst) {
            LOST.fetch_sub(1, SeqCst);
        }
        return Answer::Hangs;
    }
}

/// What is wrong with the expressions this thread has run since the project changed, one
/// line for each property.
pub fn problems(project: &Project, host: Host) -> Vec<String> {
    let all = with(project, host, |project, e| {
        let all = e.problems();
        all.iter().map(|p| p.told(project)).collect()
    });
    all.unwrap_or_default()
}

/// Whether anything in the project has an expression that runs.
pub fn any(project: &Project) -> bool {
    KNOWN.with(|k| k.borrow_mut().follow(project))
}

/// The layers of a composition with plain values, as they were for the last frame.
pub(crate) struct Filled {
    from: OrdMap<Id, Layer>,
    layers: OrdMap<Id, Layer>,
    /// Those with values, in order.
    changed: Vec<Id>,
}

/// Compositions whose layers are kept.
const MAX_FILLED: usize = 64;

/// What an expression gave.
struct Out {
    path: Rc<[String]>,
    value: Value,
    /// Its keys, where it matters how it moves.
    around: Vec<(Time, Value)>,
}

/// Puts plain values in the place of expressions.
fn put(layer: &mut Layer, all: Vec<Out>) {
    for o in all {
        let Some(p) = layer.props.get_mut(&o.path) else {
            continue;
        };
        p.value = o.value;
        p.keys = Default::default();
        p.expression = None;
        let dims = mish_core::property::temporal_dims(p.kind, p.spatial);
        for (t, v) in o.around {
            p.set_key(Keyframe::linear(t, v, dims));
        }
    }
}

fn is_transform(path: &[String]) -> bool {
    path.first().is_some_and(|p| p == props::TRANSFORM)
}

impl Evaluator {
    /// What the expressions `wanted` of a layer give at composition time `t`.
    fn worked_out(
        &mut self,
        (comp, id): (Id, Id),
        layer: &Layer,
        t: Time,
        wanted: fn(&[String]) -> bool,
    ) -> Vec<Out> {
        let lives = self.lives(comp, id, &layer.props, |props| {
            let mut paths = Vec::new();
            live(props, &mut Vec::new(), &mut paths);
            paths
        });
        let mut out = Vec::with_capacity(lives.len());
        for (h, path) in lives.iter().filter(|l| wanted(&l.1)) {
            let Some(value) = self.value_in(*h, t) else {
                continue;
            };
            let place = path.last().is_some_and(|n| n.starts_with(props::POSITION));
            let mut around = Vec::new();
            if layer.auto_orient == AutoOrient::AlongPath && is_transform(path) && place {
                // Which way a position goes can only be seen a little before and after.
                let step = mish_core::time::FLICKS_PER_SECOND / 1000;
                around.push((layer_time(layer, t), value.clone()));
                for by in [-step, step] {
                    let t = Time(t.0.saturating_add(by));
                    around.extend(self.value_in(*h, t).map(|v| (layer_time(layer, t), v)));
                }
            }
            out.push(Out {
                path: path.clone(),
                value,
                around,
            });
        }
        out
    }

    /// The layer at composition time `t`, with plain values in the place of the expressions
    /// `wanted`. `None` if it has none of them.
    fn plain(
        &mut self,
        at: (Id, Id),
        layer: &Layer,
        t: Time,
        wanted: fn(&[String]) -> bool,
    ) -> Option<Layer> {
        let all = self.worked_out(at, layer, t, wanted);
        if all.is_empty() {
            return None;
        }
        let mut out = layer.clone();
        put(&mut out, all);
        Some(out)
    }

    /// The composition at a time of its own, with plain values in its layers that are there
    /// at that time. `None` if there is nothing to put in.
    pub fn comp(&mut self, id: Id, comp: &Comp, t: Time) -> Option<Comp> {
        // The layers of the last frame are written over: once that frame is planned nobody
        // else has them, and nothing is copied. Most of the time went there.
        let last = self.filled.remove(&id);
        let last = last.filter(|f| f.from.ptr_eq(&comp.layers));
        let mut now = last.unwrap_or_else(|| Filled {
            from: comp.layers.clone(),
            layers: comp.layers.clone(),
            changed: Vec::new(),
        });
        let before = std::mem::take(&mut now.changed);
        for (layer, l) in comp.layers.iter().filter(|(_, l)| is_active(l, t)) {
            let all = self.worked_out((id, *layer), l, t, |_| true);
            if all.is_empty() {
                continue;
            }
            if let Some(l) = now.layers.get_mut(layer) {
                put(l, all);
            }
            now.changed.push(*layer);
        }
        // Those that are not there at this time are as they were written. Both lists are in
        // the order of the layers.
        for gone in before {
            if now.changed.binary_search(&gone).is_err()
                && let Some(l) = comp.layers.get(&gone)
            {
                now.layers.insert(gone, l.clone());
            }
        }
        if now.changed.is_empty() {
            return None;
        }
        let out = Comp {
            layers: now.layers.clone(),
            ..comp.clone()
        };
        if self.filled.len() >= MAX_FILLED {
            self.filled.clear();
        }
        self.filled.insert(id, now);
        Some(out)
    }

    /// A layer with plain values.
    pub fn layer(&mut self, comp: Id, id: Id, layer: &Layer, t: Time) -> Option<Layer> {
        self.plain((comp, id), layer, t, |_| true)
    }

    /// Where a layer is in its composition, and its opacity in percent, both with the
    /// expressions of its transform and of those of its parents.
    pub fn place(&mut self, comp_id: Id, comp: &Comp, id: Id, t: Time) -> (Mat4, f64) {
        let (mut m, mut opacity) = (IDENTITY, 100.0);
        let mut next = Some(id);
        // Like `world_matrix`, which cannot ask for expressions.
        for i in 0..=comp.layers.len() {
            let Some((id, layer)) = next.and_then(|id| Some((id, comp.layers.get(&id)?))) else {
                break;
            };
            let now = self.plain((comp_id, id), layer, t, is_transform);
            let own = transform_at(now.as_ref().unwrap_or(layer), layer_time(layer, t));
            if i == 0 {
                opacity = own.opacity;
            }
            m = mul(&own.matrix(), &m);
            next = layer.parent;
        }
        (m, opacity)
    }

    /// The time in the source of a layer, in seconds.
    pub fn source_seconds(&mut self, comp: Id, id: Id, layer: &Layer, t: Time) -> f64 {
        let remap = |p: &[String]| p.first().is_some_and(|p| p == props::TIME_REMAP);
        let now = self.plain((comp, id), layer, t, remap);
        mish_anim::source_seconds(now.as_ref().unwrap_or(layer), t)
    }
}
