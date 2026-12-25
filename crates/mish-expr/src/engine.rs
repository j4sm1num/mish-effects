// SPDX-License-Identifier: GPL-3.0-only
//! The engine that runs expressions, and what it may cost.
//!
//! An expression has no files, no network, no clock and no timers: there is nothing in the
//! engine that could give it any. It stops at a limit of time, of memory and of depth. One
//! that has run out of time or memory is not run again until its text is another one.
//!
//! A value is kept for the time it was worked out for; one that does not depend on time is
//! kept for all. Both are forgotten when the project changes.

use crate::fast;
use crate::motion::{self, LoopKind, Part};
use crate::rewrite::{self, Rewritten};
use mish_anim::time::{comp_time, layer_time};
use mish_anim::transform::{Mat4, Transform};
use mish_anim::value_at;
use mish_core::layer::{AutoOrient, LayerKind, Marker, props};
use mish_core::property::{PropGroup, PropNode};
use mish_core::time::FLICKS_PER_SECOND;
use mish_core::value::BezierPath;
use mish_core::{Comp, Id, Layer, Project, Property, Time, Value, ValueKind};
use rquickjs::context::EvalOptions;
use rquickjs::{
    Array, Context, Ctx, Exception, Function, IntoJs, Object, Persistent, Runtime, Value as Js,
};
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering::Relaxed};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long one value may take, with all it asks for.
pub const TIME_LIMIT: Duration = Duration::from_millis(500);
pub const MEMORY_LIMIT: usize = 64 << 20;
/// Expressions that ask for each other, one within the other.
pub const MAX_ASKED: usize = 1000;
/// The stack of the thread it runs on, and how much of it the engine may use.
pub(crate) const STACK: usize = 32 << 20;
/// NOTE: rquickjs takes anything above 16 MiB for no limit at all.
const STACK_LIMIT: usize = 16 << 20;
/// How often a value is tried when others that it asks for are stopped.
const MAX_TRIES: usize = 8;
/// Values kept at most, and texts.
const MAX_KEPT: usize = 200_000;
const MAX_TEXTS: usize = 5000;

/// With one of these in it, nobody knows what an expression reads.
const OPAQUE: [&str; 2] = ["eval", "Function"];

pub type RectOf = fn(&Project, &Layer, Time) -> Option<[f64; 4]>;

/// What this crate cannot know by itself.
#[derive(Clone, Copy, Debug, Default)]
pub struct Host {
    /// The parameters of an effect of this kind, in the order they have in the window.
    pub params: Option<fn(&str) -> Vec<&'static str>>,
    /// Whether a parameter of an effect of this kind is a check mark, 0 or 1. Other choices
    /// count from 1.
    pub switch: Option<fn(&str, &str) -> bool>,
    /// Left, top, width and height of what a layer shows at a time of its own.
    pub rect: Option<RectOf>,
}

/// What is wrong with an expression.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    pub comp: Id,
    pub layer: Id,
    pub path: Vec<String>,
    pub message: String,
    /// Line and column in its text, from 1, if they are known.
    pub place: Option<(usize, usize)>,
}

impl Problem {
    /// In a line, with names instead of numbers.
    #[must_use]
    pub fn told(&self, project: &Project) -> String {
        let comp = project.items.get(&self.comp).map_or("", |c| &c.name);
        let layer = project.comp(self.comp);
        let layer = layer.and_then(|c| c.layers.get(&self.layer));
        let layer = layer.map_or("", |l| &l.name);
        let place = self.place.map_or(String::new(), |(line, column)| {
            format!(", line {line}, column {column}")
        });
        let path = self.path.join(".");
        let what = &self.message;
        format!("expression in {comp:?}, layer {layer:?}, {path}{place}: {what}")
    }
}

/// A property, by its place in the project.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct Slot {
    comp: Id,
    layer: Id,
    path: Vec<String>,
}

/// What the project has in a slot.
struct Found {
    prop: Property,
    layer: Rc<Layer>,
    /// The third number means nothing: the layer is flat.
    flat: bool,
    /// It is 0 or 1, not a choice counted from 1.
    switch: bool,
    /// The number of its expression's text.
    code: Option<usize>,
}

struct Code {
    text: String,
    made: Option<Rewritten>,
    opaque: bool,
    /// How it is worked out without the engine, if it can be.
    fast: Option<Rc<fast::Program>>,
}

#[derive(Clone, Debug)]
enum Got {
    Value(Value),
    /// Why, and whether it is for a circle.
    Failed(String, bool),
}

/// An expression that runs.
struct Running {
    slot: usize,
    time: Time,
    /// What it gives may be another at another time.
    varies: bool,
    /// It has asked for one that asks for itself in a circle, and fails even if it catches
    /// that: else what it gives would depend on where the circle was entered.
    round: bool,
    /// The first of those running that it could not ask because it runs. If it is not this
    /// one, what this one gives depends on who asked first and is not kept.
    lowest: usize,
}

pub(crate) struct State {
    host: Host,
    /// Whether the fast path is taken, and how many values it gave.
    quick: bool,
    quick_count: usize,
    project: Project,
    slots: Vec<Slot>,
    slot_ids: HashMap<Slot, usize>,
    layers: Vec<(Id, Id)>,
    layer_ids: HashMap<(Id, Id), usize>,
    comps: Vec<Id>,
    comp_ids: HashMap<Id, usize>,
    codes: Vec<Code>,
    code_ids: HashMap<String, usize>,
    /// The properties of a layer that have expressions, and the properties they are from.
    lives: HashMap<(Id, Id), (PropGroup, Lives)>,
    // Until the project changes:
    found: HashMap<usize, Option<Rc<Found>>>,
    shared_layers: HashMap<usize, Rc<Layer>>,
    names: HashMap<Id, Rc<Names>>,
    kept: HashMap<(usize, Time), Got>,
    /// Those that the fast path has failed at.
    pub(crate) slow: HashSet<(usize, Time)>,
    constant: HashMap<usize, Got>,
    problems: BTreeMap<usize, (String, Option<(usize, usize)>)>,
    /// Who asked for whom.
    asked: HashMap<usize, BTreeSet<usize>>,
    /// Those that ran out of time once. The computer may have been asleep.
    late: HashSet<usize>,
    pulse: Arc<Pulse>,
    running: Vec<Running>,
}

/// Slots and paths.
pub(crate) type Lives = Rc<[(usize, Rc<[String]>)]>;

/// The layers of a composition by name and by place.
struct Names {
    by_name: HashMap<String, Id>,
    place: HashMap<Id, usize>,
}

/// Those that ran out of time or memory in any thread. They are not run again until the text
/// is another one.
struct Blocked {
    /// What happened to a property with this text.
    places: BTreeMap<(Slot, String), String>,
    /// How many properties a text was stopped in, and what happened last.
    texts: BTreeMap<String, (usize, String)>,
}

static BLOCKED: Mutex<Blocked> = Mutex::new(Blocked {
    places: BTreeMap::new(),
    texts: BTreeMap::new(),
});
const MAX_BLOCKED: usize = 10_000;
/// A text that was stopped in so many properties is run in no other: a copy in each of a
/// hundred layers would take its whole time a hundred times.
const MAX_COPIES: usize = 3;

fn blocked() -> std::sync::MutexGuard<'static, Blocked> {
    BLOCKED.lock().unwrap_or_else(PoisonError::into_inner)
}

fn block(slot: Slot, text: String, why: &str) {
    let mut all = blocked();
    if all.places.len() >= MAX_BLOCKED {
        all.places.clear();
        all.texts.clear();
    }
    if all
        .places
        .insert((slot, text.clone()), why.to_owned())
        .is_none()
    {
        let known = all.texts.entry(text).or_default();
        *known = (known.0 + 1, why.to_owned());
    }
}

/// What the thread of the expressions does, for those who wait for it. Some of what is built
/// into the engine cannot be interrupted.
#[derive(Debug, Default)]
pub(crate) struct Pulse {
    /// Counts the values that were begun; odd while one is being worked out.
    count: AtomicU64,
    slot: AtomicUsize,
    slots: Mutex<Vec<Slot>>,
}

impl Pulse {
    /// Which value is being worked out now.
    pub(crate) fn busy(&self) -> Option<u64> {
        let n = self.count.load(Relaxed);
        (n % 2 == 1).then_some(n)
    }

    /// The one that runs now is to blame, and is not run again.
    pub(crate) fn blame(&self, project: &Project) {
        let slots = self.slots.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(s) = slots.get(self.slot.load(Relaxed)) else {
            return;
        };
        let layer = project.comp(s.comp).and_then(|c| c.layers.get(&s.layer));
        let prop = layer.and_then(|l| l.props.get(&s.path));
        if let Some(text) = prop.and_then(Property::live_expression) {
            block(s.clone(), text.to_owned(), &too_long());
        }
    }
}

fn too_long() -> String {
    format!("stopped: it took longer than {} ms", TIME_LIMIT.as_millis())
}

type Shared = Rc<RefCell<State>>;

pub(crate) fn time_of(seconds: f64) -> Time {
    let f = (seconds * FLICKS_PER_SECOND as f64).round();
    Time(f.clamp(i64::MIN as f64, i64::MAX as f64) as i64)
}

/// Letters and digits only: `Drop Shadow` and `drop_shadow` are the same.
fn bare(name: &str) -> String {
    let all = name.chars().filter(|c| c.is_alphanumeric());
    all.flat_map(char::to_lowercase).collect()
}

fn dims(f: &Found) -> usize {
    match f.prop.kind {
        ValueKind::Vec3 if f.flat => 2,
        k => k.dims(),
    }
}

impl State {
    fn new(host: Host, pulse: Arc<Pulse>) -> State {
        State {
            host,
            quick: true,
            quick_count: 0,
            project: Project::new(),
            slots: Vec::new(),
            slot_ids: HashMap::new(),
            layers: Vec::new(),
            layer_ids: HashMap::new(),
            comps: Vec::new(),
            comp_ids: HashMap::new(),
            codes: Vec::new(),
            code_ids: HashMap::new(),
            lives: HashMap::new(),
            found: HashMap::new(),
            shared_layers: HashMap::new(),
            names: HashMap::new(),
            kept: HashMap::new(),
            slow: HashSet::new(),
            constant: HashMap::new(),
            problems: BTreeMap::new(),
            asked: HashMap::new(),
            late: HashSet::new(),
            pulse,
            running: Vec::new(),
        }
    }

    fn slot(&mut self, s: Slot) -> usize {
        if let Some(h) = self.slot_ids.get(&s) {
            return *h;
        }
        let h = self.slots.len();
        self.slots.push(s.clone());
        let shared = self.pulse.slots.lock();
        shared
            .unwrap_or_else(PoisonError::into_inner)
            .push(s.clone());
        self.slot_ids.insert(s, h);
        h
    }

    fn layer_id(&mut self, comp: Id, layer: Id) -> usize {
        let next = self.layers.len();
        let l = *self.layer_ids.entry((comp, layer)).or_insert(next);
        if l == next {
            self.layers.push((comp, layer));
        }
        l
    }

    fn comp_id(&mut self, comp: Id) -> usize {
        let next = self.comps.len();
        let c = *self.comp_ids.entry(comp).or_insert(next);
        if c == next {
            self.comps.push(comp);
        }
        c
    }

    pub(crate) fn comp(&self, c: usize) -> Option<(Id, &Comp)> {
        let id = *self.comps.get(c)?;
        Some((id, self.project.comp(id)?))
    }

    pub(crate) fn layer(&mut self, l: usize) -> Option<Rc<Layer>> {
        if let Some(l) = self.shared_layers.get(&l) {
            return Some(l.clone());
        }
        let (comp, layer) = *self.layers.get(l)?;
        let found = Rc::new(self.project.comp(comp)?.layers.get(&layer)?.clone());
        self.shared_layers.insert(l, found.clone());
        Some(found)
    }

    fn found(&mut self, h: usize) -> Option<Rc<Found>> {
        if let Some(f) = self.found.get(&h) {
            return f.clone();
        }
        let f = self.find(h).map(Rc::new);
        self.found.insert(h, f.clone());
        f
    }

    fn find(&mut self, h: usize) -> Option<Found> {
        let s = self.slots.get(h)?.clone();
        let l = self.layer_id(s.comp, s.layer);
        let layer = self.layer(l)?;
        let prop = layer.props.get(&s.path)?.clone();
        let code = prop.live_expression().map(|text| {
            if let Some(c) = self.code_ids.get(text) {
                return *c;
            }
            let made = rewrite::rewrite(text);
            let reads = |n: &str| made.as_ref().is_none_or(|m| m.names.contains(n));
            let c = self.codes.len();
            let ours = |n: &str| KNOWN.with(|k| k.borrow().contains(n));
            self.codes.push(Code {
                fast: made
                    .as_ref()
                    .and_then(|_| fast::read(text, &ours))
                    .map(Rc::new),
                text: text.to_owned(),
                opaque: OPAQUE.iter().any(|n| reads(n)),
                made,
            });
            self.code_ids.insert(text.to_owned(), c);
            c
        });
        let transform = s.path.first().is_some_and(|p| p == props::TRANSFORM);
        let switch = match (&s.path[..], self.host.switch) {
            ([first, id, param], Some(is)) if first == props::EFFECTS => {
                let mut all = layer.effects.iter();
                let e = all.find(|e| e.id.0.to_string() == *id);
                e.is_some_and(|e| is(&e.kind, param))
            }
            _ => false,
        };
        Some(Found {
            switch,
            flat: transform && !layer.switches.three_d,
            prop,
            layer,
            code,
        })
    }

    fn names(&mut self, comp: Id) -> Rc<Names> {
        if let Some(n) = self.names.get(&comp) {
            return n.clone();
        }
        let mut n = Names {
            by_name: HashMap::new(),
            place: HashMap::new(),
        };
        if let Some(c) = self.project.comp(comp) {
            for (i, (id, l)) in c.layers_in_order().enumerate() {
                n.place.insert(id, i + 1);
                // Of several with one name the topmost is meant.
                n.by_name.entry(l.name.clone()).or_insert(id);
            }
        }
        let n = Rc::new(n);
        self.names.insert(comp, n.clone());
        n
    }

    fn varies(&mut self) {
        if let Some(r) = self.running.last_mut() {
            r.varies = true;
        }
    }

    /// The value of the keyframes, and whether it may be another at another time.
    pub(crate) fn keyed(&mut self, h: usize, t: Time) -> Option<(Value, bool)> {
        let f = self.found(h)?;
        let v = value_at(&f.prop, layer_time(&f.layer, t));
        Some((v, f.prop.is_animated()))
    }

    fn raw(&mut self, h: usize, t: Time) -> Option<Value> {
        let (v, moves) = self.keyed(h, t)?;
        if moves {
            self.varies();
        }
        Some(v)
    }

    // For the fast path:

    pub(crate) fn program(&mut self, h: usize) -> Option<Rc<fast::Program>> {
        if !self.quick {
            return None;
        }
        let code = self.found(h)?.code?;
        self.codes[code].fast.clone()
    }

    pub(crate) fn has_code(&mut self, h: usize) -> Option<bool> {
        Some(self.found(h)?.code.is_some())
    }

    pub(crate) fn is_switch(&mut self, h: usize) -> bool {
        self.found(h).is_some_and(|f| f.switch)
    }

    pub(crate) fn dims(&mut self, h: usize) -> Option<usize> {
        Some(dims(&*self.found(h)?))
    }

    pub(crate) fn key_count(&mut self, h: usize) -> Option<usize> {
        Some(self.found(h)?.prop.keys.len())
    }

    pub(crate) fn layer_of(&mut self, h: usize) -> Option<usize> {
        let (comp, layer) = self.slots.get(h).map(|s| (s.comp, s.layer))?;
        Some(self.layer_id(comp, layer))
    }

    /// The parent of a layer, if it has one.
    pub(crate) fn parent_of(&mut self, l: usize) -> Option<Option<usize>> {
        let comp = self.layers.get(l)?.0;
        let parent = self.layer(l)?.parent;
        Some(parent.map(|p| self.layer_id(comp, p)))
    }

    pub(crate) fn comp_of(&mut self, l: usize) -> Option<usize> {
        let comp = self.layers.get(l)?.0;
        Some(self.comp_id(comp))
    }

    pub(crate) fn comp_named(&mut self, name: &str) -> Option<usize> {
        let id = self.project.find_comp(name)?.0;
        Some(self.comp_id(id))
    }

    pub(crate) fn index_of(&mut self, l: usize) -> Option<usize> {
        let (comp, id) = *self.layers.get(l)?;
        self.names(comp).place.get(&id).copied()
    }

    pub(crate) fn transform(&mut self, l: usize, name: &str) -> Option<usize> {
        self.prop_at(l, vec![props::TRANSFORM.to_owned(), name.to_owned()])
    }

    /// The slot of a property that is there.
    fn prop_at(&mut self, l: usize, path: Vec<String>) -> Option<usize> {
        let &(comp, layer) = self.layers.get(l)?;
        let h = self.slot(Slot { comp, layer, path });
        self.found(h).map(|_| h)
    }

    /// Nobody waits for `h` who is asked by it, and there are not too many of them.
    pub(crate) fn may_ask(&self, h: usize, more: usize) -> bool {
        self.running.len() + more < MAX_ASKED && self.running.iter().all(|r| r.slot != h)
    }

    pub(crate) fn asks(&mut self, by: usize, h: usize) {
        self.asked.entry(by).or_default().insert(h);
    }

    /// What is kept of a value: nothing, that it failed, or the value and whether it may be
    /// another at another time.
    pub(crate) fn known_value(&self, h: usize, t: Time) -> Option<Option<(Value, bool)>> {
        let varies = !self.constant.contains_key(&h);
        self.known(h, t).map(|got| match got {
            Got::Value(v) => Some((v.clone(), varies)),
            Got::Failed(..) => None,
        })
    }

    /// Keeps what the fast path has worked out.
    pub(crate) fn keep(&mut self, h: usize, t: Time, v: &[f64], varies: bool) -> Option<Value> {
        let f = self.found(h)?;
        let v = from_numbers(&f, t, Some(v)).ok()?;
        self.quick_count += 1;
        self.store(h, t, Got::Value(v.clone()), varies);
        Some(v)
    }

    fn store(&mut self, h: usize, t: Time, got: Got, varies: bool) {
        if self.kept.len() >= MAX_KEPT {
            self.kept.clear();
        }
        if varies {
            self.kept.insert((h, t), got);
        } else {
            self.constant.insert(h, got);
        }
    }

    /// A layer of a composition by its place or its name.
    pub(crate) fn layer_in(&mut self, c: usize, which: &Which<'_>) -> Option<usize> {
        let comp = *self.comps.get(c)?;
        let id = match which {
            Which::Place(n) => {
                let i = (n.round() as usize).checked_sub(1)?;
                self.project.comp(comp)?.order.get(i).copied()?
            }
            Which::Name(n) => self.names(comp).by_name.get(n.as_ref()).copied()?,
        };
        Some(self.layer_id(comp, id))
    }

    /// Chance is another for every property, and the same whenever the project is opened.
    pub(crate) fn seed_of(&self, h: usize, seed: f64) -> u64 {
        let Some(slot) = self.slots.get(h) else {
            return 0;
        };
        let own = [slot.comp.0, slot.layer.0, seed.to_bits()].into_iter();
        let path = slot.path.iter().flat_map(|p| p.bytes()).map(u64::from);
        motion::mix_all(own.chain(path))
    }

    pub(crate) fn chance(&self, h: usize, seed: f64, t: f64, n: f64) -> f64 {
        let own = self.seed_of(h, seed);
        motion::unit(motion::mix_all([own, time_of(t).0 as u64, n.to_bits()]))
    }

    fn known(&self, h: usize, t: Time) -> Option<&Got> {
        self.constant.get(&h).or_else(|| self.kept.get(&(h, t)))
    }

    /// The text it has, and what happened when it had it before, if it is not to run again.
    fn blocked(&mut self, h: usize) -> Option<String> {
        let code = self.found(h)?.code?;
        let all = blocked();
        let text = &self.codes[code].text;
        let (copies, why) = all.texts.get(text)?;
        let here = || all.places.get(&(self.slots[h].clone(), text.clone()));
        match *copies >= MAX_COPIES {
            true => Some(why.clone()),
            false => here().cloned(),
        }
    }

    /// The fast path does not try them again.
    pub(crate) fn leave(&mut self, all: Vec<(usize, Time)>) {
        if self.slow.len() >= MAX_KEPT {
            self.slow.clear();
        }
        self.slow.extend(all);
    }

    /// Its text was stopped in another property.
    fn stopped_before(&mut self, h: usize) -> bool {
        let code = self.found(h).and_then(|f| f.code);
        code.is_some_and(|c| blocked().texts.contains_key(&self.codes[c].text))
    }

    fn block(&mut self, h: usize, why: &str) {
        let Some(code) = self.found(h).and_then(|f| f.code) else {
            return;
        };
        let text = self.codes[code].text.clone();
        block(self.slots[h].clone(), text, why);
        self.problems.insert(h, (why.to_owned(), None));
    }

    fn end(&mut self, got: Got) {
        let Some(r) = self.running.pop() else {
            return;
        };
        let place = self.running.len();
        if let Some(outer) = self.running.last_mut() {
            outer.varies |= r.varies;
            outer.round |= r.round;
            if r.lowest < place {
                outer.lowest = outer.lowest.min(r.lowest);
            }
            self.pulse.slot.store(outer.slot, Relaxed);
        }
        if r.lowest < place {
            return;
        }
        self.store(r.slot, r.time, got, r.varies);
    }

    /// How a property is called in a message.
    fn title(&mut self, h: usize) -> String {
        let Some(s) = self.slots.get(h) else {
            return String::new();
        };
        let path = s.path.join(".");
        let (comp, layer) = (s.comp, s.layer);
        let l = self.project.comp(comp).and_then(|c| c.layers.get(&layer));
        format!("\"{}\", {path}", l.map_or("", |l| &l.name))
    }

    /// Line and column in the text of code `c` of a place the engine tells, which counts in
    /// what the text was turned into.
    fn place(&self, c: usize, line: usize, column: usize) -> Option<(usize, usize)> {
        let code = self.codes.get(c)?;
        let made = code.made.as_ref()?;
        let head = if line == 1 { head_of(made).len() } else { 0 };
        let start: usize = made
            .text
            .split_inclusive('\n')
            .take(line - 1)
            .map(str::len)
            .sum();
        let rest = made.text.get(start..)?;
        let chars = column.saturating_sub(1).saturating_sub(head);
        let within = rest.char_indices().nth(chars).map_or(rest.len(), |c| c.0);
        let mut old = made.old_place(start + within).min(code.text.len());
        // The engine points at the dot, and what is wrong is after it.
        if code.text[old..].starts_with('.') {
            old += 1;
        }
        let before = code.text.get(..old)?;
        let line_start = before.rfind('\n').map_or(0, |i| i + 1);
        Some((
            before.matches('\n').count() + 1,
            before[line_start..].chars().count() + 1,
        ))
    }
}

const PARAMS: &str = "thisProperty, thisLayer, thisComp) {";

/// What is in front of the first line. If the time can be changed, it is not a parameter
/// but a name that looks it up.
fn head_of(made: &Rewritten) -> String {
    let fixed = !made.names.contains("posterizeTime");
    let time = if fixed { "time, value" } else { "$t, $v" };
    let mut head = format!("(function ({time}, {PARAMS}");
    let known = |n: &&String| !KNOWN.with(|k| k.borrow().contains(n.as_str()));
    let loose: Vec<&str> = made
        .loose
        .iter()
        .filter(known)
        .map(String::as_str)
        .collect();
    if !loose.is_empty() {
        head += &format!("var {};", loose.join(","));
    }
    head
}

thread_local! {
    /// The names the prelude gives.
    static KNOWN: RefCell<HashSet<String>> = RefCell::default();
}

fn to_js<'js>(ctx: &Ctx<'js>, v: &Value, dims: usize) -> rquickjs::Result<Js<'js>> {
    let numbers = |c: &[f64]| c.to_vec().into_js(ctx);
    match v {
        Value::Scalar(v) => v.into_js(ctx),
        Value::Vec2(c) => numbers(c),
        Value::Vec3(c) => numbers(&c[..dims.clamp(2, 3)]),
        Value::Color(c) => numbers(c),
        Value::Enum(v) => (f64::from(*v) + 1.0).into_js(ctx),
        Value::Text(t) => t.as_str().into_js(ctx),
        Value::Path(p) => {
            let o = Object::new(ctx.clone())?;
            let points = |p: &[[f64; 2]]| p.iter().map(|p| p.to_vec()).collect::<Vec<_>>();
            o.set("p", points(&p.vertices))?;
            o.set("i", points(&p.in_tangents))?;
            o.set("o", points(&p.out_tangents))?;
            o.set("c", p.closed)?;
            o.into_js(ctx)
        }
        Value::Gradient(_) | Value::Layer(_) => Ok(Js::new_null(ctx.clone())),
    }
}

fn throw<T>(ctx: &Ctx<'_>, what: &str) -> rquickjs::Result<T> {
    Err(Exception::throw_message(ctx, what))
}

/// The value of property `h` as the engine sees it.
fn show<'js>(s: &Shared, ctx: &Ctx<'js>, h: usize, v: &Value) -> rquickjs::Result<Js<'js>> {
    let mut st = s.borrow_mut();
    let Some(f) = st.found(h) else {
        return throw(ctx, "the property is not there");
    };
    if let Value::Layer(to) = v {
        let comp = st.slots[h].comp;
        let l = to.map_or(-1, |id| st.layer_id(comp, id) as i64);
        let o = Object::new(ctx.clone())?;
        o.set("layer", l as f64)?;
        return o.into_js(ctx);
    }
    if let (Value::Enum(v), true) = (v, f.switch) {
        return f64::from(*v).into_js(ctx);
    }
    to_js(ctx, v, dims(&f))
}

fn raw<'js>(s: &Shared, ctx: Ctx<'js>, h: usize, t: f64) -> rquickjs::Result<Js<'js>> {
    let v = s.borrow_mut().raw(h, time_of(t));
    match v {
        Some(v) => show(s, &ctx, h, &v),
        None => throw(&ctx, "the property is not there"),
    }
}

/// What is known of a value. Nothing: the expression has to run, and counts as running.
fn look<'js>(s: &Shared, ctx: Ctx<'js>, h: usize, t: f64) -> rquickjs::Result<Js<'js>> {
    let t = time_of(t);
    let mut st = s.borrow_mut();
    if let Some(r) = st.running.last() {
        let by = r.slot;
        st.asked.entry(by).or_default().insert(h);
    }
    let Some(f) = st.found(h) else {
        return throw(&ctx, "the property is not there");
    };
    if f.code.is_none() {
        drop(st);
        return raw(s, ctx, h, t.as_seconds_f64());
    }
    if let Some(got) = st.known(h, t).cloned() {
        if !st.constant.contains_key(&h) {
            st.varies();
        }
        return match got {
            Got::Value(v) => {
                drop(st);
                show(s, &ctx, h, &v)
            }
            Got::Failed(why, round) => {
                if let Some(r) = st.running.last_mut() {
                    r.round |= round;
                }
                let why = format!("{}: {why}", st.title(h));
                throw(&ctx, &why)
            }
        };
    }
    if let Some(why) = st.blocked(h) {
        // Whoever asks hears of it, and it is not run.
        st.problems.insert(h, (why.clone(), None));
        st.constant.insert(h, Got::Failed(why.clone(), false));
        return throw(&ctx, &format!("{}: {why}", st.title(h)));
    }
    if let Some(i) = st.running.iter().position(|r| r.slot == h) {
        if let Some(r) = st.running.last_mut() {
            r.lowest = r.lowest.min(i);
            r.round = true;
        }
        let round = format!("{} asks for itself in a circle", st.title(h));
        return throw(&ctx, &round);
    }
    if st.running.len() >= MAX_ASKED {
        // Depends on who asked first: only that one keeps it.
        if let Some(r) = st.running.last_mut() {
            r.lowest = 0;
        }
        return throw(&ctx, "too many expressions ask for one another");
    }
    if let Some((v, varies)) = fast::value(&mut st, h, t) {
        if varies {
            st.varies();
        }
        drop(st);
        return show(s, &ctx, h, &v);
    }
    st.pulse.slot.store(h, Relaxed);
    st.running.push(Running {
        slot: h,
        time: t,
        varies: false,
        round: false,
        lowest: usize::MAX,
    });
    Ok(Js::new_undefined(ctx))
}

/// `this` is the global object, where something could be left.
fn says_this(text: &str) -> bool {
    text.split(|c: char| !c.is_alphanumeric() && c != '_' && c != '$')
        .any(|w| w == "this")
}

fn compile<'js>(s: &Shared, ctx: Ctx<'js>, c: usize) -> rquickjs::Result<Object<'js>> {
    let (text, head, body, mut untidy) = {
        let st = s.borrow();
        let Some(code) = st.codes.get(c) else {
            return throw(&ctx, "the expression is not there");
        };
        let made = code.made.as_ref();
        (
            code.text.clone(),
            made.map(head_of),
            made.map(|m| m.text.clone()),
            code.opaque || made.is_none_or(|m| m.untidy) || says_this(&code.text),
        )
    };
    let options = || {
        let mut o = EvalOptions::default();
        o.strict = false;
        o.filename = Some(format!("expression {c}"));
        o
    };
    let mut run = None;
    if let (Some(head), Some(body)) = (head, body) {
        let whole = format!("{head}{body}\n}})");
        match ctx.eval_with_options::<Function<'js>, _>(whole, options()) {
            Ok(f) => run = Some(f),
            // Its own words for what is wrong come from the text as it was written.
            Err(_) => {
                ctx.catch();
            }
        }
    }
    let run = match run {
        Some(f) => f,
        None => {
            untidy = true;
            if let Some(code) = s.borrow_mut().codes.get_mut(c) {
                (code.made, code.opaque) = (None, true);
            }
            let whole = format!("(function (time, value, {PARAMS} return eval({text:?}) }})");
            ctx.eval_with_options::<Function<'js>, _>(whole, options())?
        }
    };
    let o = Object::new(ctx)?;
    o.set("run", run)?;
    o.set("untidy", untidy)?;
    Ok(o)
}

/// Numbers out of what an expression gave. Texts that are numbers count.
fn numbers(v: &Js<'_>) -> Option<Vec<f64>> {
    let one = |v: &Js<'_>| -> Option<f64> {
        v.as_number()
            .or_else(|| v.as_bool().map(|b| f64::from(u8::from(b))))
            .or_else(|| v.as_string()?.to_string().ok()?.trim().parse().ok())
    };
    match v.as_array() {
        Some(a) => a.iter::<Js<'_>>().take(16).map(|v| one(&v.ok()?)).collect(),
        None => Some(vec![one(v)?]),
    }
}

fn points(o: &Object<'_>, name: &str) -> Option<Vec<[f64; 2]>> {
    let a: Array<'_> = o.get(name).ok()?;
    a.iter::<Js<'_>>()
        .map(|p| {
            let p = numbers(&p.ok()?)?;
            Some([*p.first()?, *p.get(1)?])
        })
        .collect()
}

/// What the expression of property `h` gave, as a value of its kind.
fn from_js(st: &mut State, h: usize, t: Time, v: &Js<'_>) -> Result<Value, String> {
    let f = st.found(h).ok_or("the property is not there")?;
    let kind = f.prop.kind;
    if v.is_undefined() || (v.is_null() && kind != ValueKind::Layer) {
        return Err("the expression gives nothing".into());
    }
    let wrong = |what: &str| Err(format!("the result has to be {what}"));
    let value = match kind {
        ValueKind::Text => {
            let text = match (v.as_string(), v.as_number()) {
                (Some(s), _) => s.to_string().ok(),
                (None, Some(n)) => Some(n.to_string()),
                _ => v.as_bool().map(|b| b.to_string()),
            };
            match text {
                Some(t) => Value::Text(t),
                None => return wrong("a text"),
            }
        }
        ValueKind::Layer => {
            if v.is_null() {
                return Ok(Value::Layer(None));
            }
            let l = v.as_object().and_then(|o| o.get::<_, f64>("$layer").ok());
            match l.and_then(|l| st.layers.get(l as usize)) {
                Some((comp, id)) if *comp == st.slots[h].comp => Value::Layer(Some(*id)),
                _ => return wrong("a layer of this composition"),
            }
        }
        ValueKind::Path => {
            let read = |o: &Object<'_>| {
                Some(BezierPath {
                    vertices: points(o, "p")?,
                    in_tangents: points(o, "i")?,
                    out_tangents: points(o, "o")?,
                    closed: o.get("c").ok()?,
                    feather: Vec::new(),
                })
            };
            match v.as_object().and_then(read) {
                Some(p) => Value::Path(p),
                None => return wrong("a path"),
            }
        }
        ValueKind::Gradient => return Err("gradients have no expressions".into()),
        _ => return from_numbers(&f, t, numbers(v).as_deref()),
    };
    if value.is_valid() {
        Ok(value)
    } else {
        Err("the result is not a number".into())
    }
}

/// The same for the kinds that are made of numbers.
fn from_numbers(f: &Found, t: Time, all: Option<&[f64]>) -> Result<Value, String> {
    let kind = f.prop.kind;
    let wrong = |what: &str| Err(format!("the result has to be {what}"));
    let value = match kind {
        ValueKind::Enum => match all {
            Some([n]) if f.switch => Value::Enum((*n != 0.0).into()),
            // Counted from 1, like in the window.
            Some([n]) if *n >= 1.0 && *n <= f64::from(u32::MAX) => {
                Value::Enum(n.round() as u32 - 1)
            }
            _ => return wrong("a number from 1 on"),
        },
        ValueKind::Scalar | ValueKind::Vec2 | ValueKind::Vec3 | ValueKind::Color => {
            let least = match kind {
                // A colour without an alpha keeps the one it has.
                ValueKind::Color => 3,
                _ => dims(f),
            };
            let Some(all) = all.filter(|c| c.len() >= least) else {
                return match least {
                    1 => wrong("a number"),
                    n => wrong(&format!("{n} numbers")),
                };
            };
            let n = all.len().min(kind.dims());
            let mut c = all[..n].to_vec();
            if n < kind.dims() {
                let own = value_at(&f.prop, layer_time(&f.layer, t)).components();
                c.extend(own.get(n..).unwrap_or_default());
            }
            Value::from_components(kind, &c).ok_or("the kind has no numbers")?
        }
        _ => return Err("the kind has no numbers".into()),
    };
    if value.is_valid() {
        Ok(value)
    } else {
        Err("the result is not a number".into())
    }
}

fn done<'js>(s: &Shared, ctx: Ctx<'js>, h: usize, v: Js<'js>) -> rquickjs::Result<Js<'js>> {
    let made = {
        let mut st = s.borrow_mut();
        let Some(t) = st.running.last().map(|r| r.time) else {
            return throw(&ctx, "nothing runs");
        };
        let code = st.found(h).and_then(|f| f.code);
        if code.is_some_and(|c| st.codes[c].opaque || reads_time(&st.codes[c])) {
            st.varies();
        }
        if st.running.last().is_some_and(|r| r.round) {
            return throw(&ctx, "it asks for one that asks for itself in a circle");
        }
        from_js(&mut st, h, t, &v)
    };
    match made {
        Ok(v) => {
            s.borrow_mut().end(Got::Value(v.clone()));
            show(s, &ctx, h, &v)
        }
        Err(why) => throw(&ctx, &why),
    }
}

fn reads_time(c: &Code) -> bool {
    c.made.as_ref().is_none_or(|m| m.names.contains("time"))
}

/// The expression failed. Gives what those who asked for it are told.
fn failed(s: &Shared, h: usize, why: String, stack: &str) -> String {
    let mut st = s.borrow_mut();
    let why: String = why.chars().take(300).collect();
    let code = st.found(h).and_then(|f| f.code);
    let place = code.and_then(|c| {
        let name = format!("expression {c}:");
        let at = stack.find(&name)? + name.len();
        let mut n = stack[at..].split(|c: char| !c.is_ascii_digit());
        let line: usize = n.next()?.parse().ok()?;
        let column = n.next().and_then(|c| c.parse().ok()).unwrap_or(1);
        if st.codes[c].made.is_some() {
            st.place(c, line.max(1), column)
        } else {
            None
        }
    });
    // One that is wrong in itself says where, whatever ran it.
    let place = place.or_else(|| {
        let at = stack.find("<input>:")? + "<input>:".len();
        let mut n = stack[at..].split(|c: char| !c.is_ascii_digit());
        Some((n.next()?.parse().ok()?, n.next()?.parse().ok()?))
    });
    if code.is_some_and(|c| st.codes[c].opaque || reads_time(&st.codes[c])) {
        st.varies();
    }
    let kept = st.running.len().saturating_sub(1);
    if st.running.last().is_some_and(|r| r.lowest >= kept) {
        st.problems.insert(h, (why.clone(), place));
    }
    let round = st.running.last().is_some_and(|r| r.round);
    st.end(Got::Failed(why.clone(), round));
    if st.running.is_empty() {
        return why;
    }
    let title = st.title(h);
    format!("{title}: {why}")
}

/// Width and height of a layer.
pub(crate) fn size_of(st: &State, l: usize, layer: &Layer) -> Option<[f64; 2]> {
    let of = |c: Option<&Comp>| c.map(|c| [c.settings.width, c.settings.height]);
    let own = match &layer.kind {
        LayerKind::Solid { width, height, .. } => Some([*width, *height]),
        LayerKind::Comp { item } => of(st.project.comp(*item)),
        LayerKind::Footage { item } => match st.project.items.get(item).map(|i| &i.kind) {
            Some(mish_core::project::ItemKind::Footage(f)) => {
                f.meta.as_ref().map(|m| [m.width, m.height])
            }
            _ => None,
        },
        // Texts and shapes have no size of their own.
        _ => of(st.project.comp(st.layers.get(l)?.0)),
    };
    Some(own.unwrap_or_default().map(f64::from))
}

fn layer_info<'js>(s: &Shared, ctx: Ctx<'js>, l: usize, what: String) -> rquickjs::Result<Js<'js>> {
    let mut st = s.borrow_mut();
    let Some(layer) = st.layer(l) else {
        return throw(&ctx, "the layer is not there any more");
    };
    let (comp, id) = st.layers[l];
    let size = |st: &State| size_of(st, l, &layer).unwrap_or_default();
    let shown = matches!(
        layer.kind,
        LayerKind::Footage { .. } | LayerKind::Comp { .. }
    );
    match what.as_str() {
        "index" => {
            let place = st.names(comp).place.get(&id).copied();
            (place.unwrap_or(0) as f64).into_js(&ctx)
        }
        "name" => layer.name.as_str().into_js(&ctx),
        "width" => size(&st)[0].into_js(&ctx),
        "height" => size(&st)[1].into_js(&ctx),
        "inPoint" => layer.in_point.as_seconds_f64().into_js(&ctx),
        "outPoint" => layer.out_point.as_seconds_f64().into_js(&ctx),
        "startTime" => layer.start_time.as_seconds_f64().into_js(&ctx),
        "enabled" => layer.switches.visible.into_js(&ctx),
        "hasVideo" => (!matches!(layer.kind, LayerKind::Null)).into_js(&ctx),
        "hasAudio" => shown.into_js(&ctx),
        "threeD" => layer.switches.three_d.into_js(&ctx),
        "alongPath" => (layer.auto_orient == AutoOrient::AlongPath).into_js(&ctx),
        "parent" => {
            let p = layer.parent.map(|p| st.layer_id(comp, p) as f64);
            p.unwrap_or(-1.0).into_js(&ctx)
        }
        "source" => match layer.kind {
            LayerKind::Comp { item } => (st.comp_id(item) as f64).into_js(&ctx),
            _ => (-1.0).into_js(&ctx),
        },
        "text" => match &layer.kind {
            LayerKind::Text { text, .. } => text.as_str().into_js(&ctx),
            _ => Ok(Js::new_null(ctx)),
        },
        _ => Ok(Js::new_undefined(ctx)),
    }
}

fn comp_info<'js>(s: &Shared, ctx: Ctx<'js>, c: usize, what: String) -> rquickjs::Result<Js<'js>> {
    let st = s.borrow();
    let Some((id, comp)) = st.comp(c) else {
        return throw(&ctx, "the composition is not there any more");
    };
    let set = &comp.settings;
    match what.as_str() {
        "name" => {
            let name = st.project.items.get(&id).map_or("", |i| i.name.as_str());
            name.into_js(&ctx)
        }
        "width" => f64::from(set.width).into_js(&ctx),
        "height" => f64::from(set.height).into_js(&ctx),
        "duration" => set.duration.as_seconds_f64().into_js(&ctx),
        "frameDuration" => (1.0 / set.frame_rate.as_f64()).into_js(&ctx),
        "displayStartTime" => set.start_time.as_seconds_f64().into_js(&ctx),
        "pixelAspect" => set.pixel_ratio().into_js(&ctx),
        "numLayers" => (comp.layers.len() as f64).into_js(&ctx),
        "bgColor" => {
            let [r, g, b] = set.background;
            vec![r, g, b, 1.0].into_js(&ctx)
        }
        _ => Ok(Js::new_undefined(ctx)),
    }
}

fn marker_list<'js>(
    s: &Shared,
    ctx: Ctx<'js>,
    of: usize,
    layer: bool,
) -> rquickjs::Result<Js<'js>> {
    let mut st = s.borrow_mut();
    let mut all: Vec<(f64, f64, String)> = Vec::new();
    let mut add = |m: &Marker, t: Time| {
        all.push((
            t.as_seconds_f64(),
            m.duration.as_seconds_f64(),
            m.comment.clone(),
        ));
    };
    if layer {
        if let Some(l) = st.layer(of) {
            l.markers.iter().for_each(|m| add(m, comp_time(&l, m.time)));
        }
    } else if let Some((_, c)) = st.comp(of) {
        c.markers.iter().for_each(|m| add(m, m.time));
    }
    drop(st);
    all.sort_by(|a, b| a.0.total_cmp(&b.0));
    let out = Array::new(ctx.clone())?;
    for (i, (t, d, text)) in all.into_iter().enumerate() {
        let one = Array::new(ctx.clone())?;
        one.set(0, t)?;
        one.set(1, d)?;
        one.set(2, text)?;
        out.set(i, one)?;
    }
    out.into_js(&ctx)
}

/// One of several: by its place from 1 on, or by its name.
pub(crate) enum Which<'a> {
    Place(f64),
    Name(Cow<'a, str>),
}

fn which(v: &Js<'_>) -> Option<Which<'static>> {
    if let Some(n) = v.as_number() {
        return Some(Which::Place(n));
    }
    let name = v.as_string()?.to_string().ok()?;
    Some(Which::Name(name.into()))
}

/// Which of `names` is meant. A name is as it is written, or nearly so.
fn chosen<'a>(which: &Which<'_>, names: impl Iterator<Item = (&'a str, &'a str)>) -> Option<usize> {
    let all: Vec<(&str, &str)> = names.collect();
    let name = match which {
        Which::Place(n) => {
            let i = (n.round() as usize).checked_sub(1)?;
            return (i < all.len()).then_some(i);
        }
        Which::Name(n) => n.as_ref(),
    };
    let exact = all.iter().position(|(own, _)| *own == name);
    let near = || {
        let name = bare(name);
        all.iter().position(|(_, kind)| bare(kind) == name)
    };
    exact.or_else(near)
}

/// The place of an effect in its layer.
pub(crate) fn effect_of(layer: &Layer, which: &Which<'_>) -> Option<usize> {
    let all = layer.effects.iter();
    chosen(which, all.map(|e| (e.name.as_str(), e.kind.as_str())))
}

/// The slot of a parameter of an effect.
pub(crate) fn param_of(st: &mut State, l: usize, e: usize, of: &Which<'_>) -> Option<usize> {
    let layer = st.layer(l)?;
    let e = layer.effects.get(e)?;
    let id = e.id.0.to_string();
    let known = st.host.params.map(|f| f(&e.kind)).unwrap_or_default();
    let group = layer.props.0.get(props::EFFECTS).and_then(|g| match g {
        PropNode::Group(g) => g.0.get(&id),
        PropNode::Prop(_) => None,
    });
    // One this program does not know has its names in the project.
    let own: Vec<&str> = match group {
        Some(PropNode::Group(g)) if known.is_empty() => g.0.keys().map(String::as_str).collect(),
        _ => known,
    };
    let i = chosen(of, own.iter().map(|n| (*n, *n)))?;
    st.prop_at(l, vec![props::EFFECTS.to_owned(), id, own[i].to_owned()])
}

/// A value that wiggles: component `i` of it, with frequency, octaves, multiplier and time.
pub(crate) fn wiggled(own: u64, amp: &[f64], i: usize, v: f64, how: [f64; 4]) -> f64 {
    let a = amp.get(i).or(amp.last()).copied().unwrap_or(0.0);
    let [freq, octaves, mult, t] = how;
    v + a * motion::wiggle(motion::mix_all([own, i as u64]), freq, octaves, mult, t)
}

/// A property whose keys go on after the last or before the first, repeated from so many
/// keys, or from so much time if `long` is not below 0.
pub(crate) fn looped_of(
    st: &mut State,
    h: usize,
    t: f64,
    after: bool,
    kind: LoopKind,
    keys: f64,
    long: f64,
) -> Option<Value> {
    let f = st.found(h)?;
    // A reversed layer has its last key first.
    let turned = f.layer.stretch.num < 0;
    let part = if long >= 0.0 {
        let stretch = f64::from(f.layer.stretch.den) / f64::from(f.layer.stretch.num);
        Part::For(time_of(long * stretch.abs()))
    } else {
        Part::Keys(keys.max(0.0) as usize)
    };
    let t = layer_time(&f.layer, time_of(t));
    Some(motion::looped(&f.prop, t, after != turned, kind, part))
}

fn install<'js>(ctx: &Ctx<'js>, s: &Shared) -> rquickjs::Result<Object<'js>> {
    let host = Object::new(ctx.clone())?;
    macro_rules! give {
        ($name:literal, |$s:ident $(, $a:ident : $t:ty)*| -> $r:ty $body:block) => {{
            let $s = s.clone();
            let f = move |$($a: $t),*| -> $r { $body };
            host.set($name, Function::new(ctx.clone(), f)?)?;
        }};
    }
    type R<T> = rquickjs::Result<T>;
    give!("time", |s| -> f64 {
        let st = s.borrow();
        st.running.last().map_or(0.0, |r| r.time.as_seconds_f64())
    });
    give!("varying", |s| -> () { s.borrow_mut().varies() });
    give!("raw", |s, c: Ctx<'js>, h: usize, t: f64| -> R<Js<'js>> {
        raw(&s, c, h, t)
    });
    give!("look", |s, c: Ctx<'js>, h: usize, t: f64| -> R<Js<'js>> {
        look(&s, c, h, t)
    });
    give!("compile", |s, c: Ctx<'js>, i: usize| -> R<Object<'js>> {
        compile(&s, c, i)
    });
    give!("done", |s,
                   c: Ctx<'js>,
                   h: usize,
                   v: Js<'js>|
     -> R<Js<'js>> { done(&s, c, h, v) });
    give!("fail", |s, h: usize, why: String, at: String| -> String {
        failed(&s, h, why, &at)
    });
    give!("code", |s, h: usize| -> f64 {
        let code = s.borrow_mut().found(h).and_then(|f| f.code);
        code.map_or(-1.0, |c| c as f64)
    });
    give!("layerOf", |s, h: usize| -> f64 {
        let mut st = s.borrow_mut();
        let of = st.slots.get(h).map(|s| (s.comp, s.layer));
        of.map_or(-1.0, |(c, l)| st.layer_id(c, l) as f64)
    });
    give!("compOf", |s, l: usize| -> f64 {
        let mut st = s.borrow_mut();
        let of = st.layers.get(l).map(|l| l.0);
        of.map_or(-1.0, |c| st.comp_id(c) as f64)
    });
    give!("layer", |s,
                    c: Ctx<'js>,
                    l: usize,
                    w: String|
     -> R<Js<'js>> { layer_info(&s, c, l, w) });
    give!("comp", |s,
                   c: Ctx<'js>,
                   i: usize,
                   w: String|
     -> R<Js<'js>> { comp_info(&s, c, i, w) });
    give!("markers", |s,
                      c: Ctx<'js>,
                      i: usize,
                      l: bool|
     -> R<Js<'js>> { marker_list(&s, c, i, l) });
    give!("prop", |s, l: usize, path: String| -> f64 {
        let path = path.split('/').map(str::to_owned).collect();
        s.borrow_mut().prop_at(l, path).map_or(-1.0, |h| h as f64)
    });
    give!("propName", |s, h: usize| -> String {
        let st = s.borrow();
        let last = st.slots.get(h).and_then(|s| s.path.last().cloned());
        last.unwrap_or_default()
    });
    give!("isLayer", |s, h: usize| -> bool {
        let f = s.borrow_mut().found(h);
        f.is_some_and(|f| matches!(f.prop.value, Value::Layer(_)))
    });
    give!("find", |s, c: usize, name: Js<'js>| -> f64 {
        let l = which(&name).and_then(|w| s.borrow_mut().layer_in(c, &w));
        l.map_or(-1.0, |l| l as f64)
    });
    give!("findComp", |s, name: String| -> f64 {
        let c = s.borrow_mut().comp_named(&name);
        c.map_or(-1.0, |c| c as f64)
    });
    give!("effect", |s, l: usize, name: Js<'js>| -> Option<usize> {
        let layer = s.borrow_mut().layer(l)?;
        effect_of(&layer, &which(&name)?)
    });
    give!("param", |s,
                    l: usize,
                    effect: usize,
                    name: Js<'js>|
     -> f64 {
        let h = which(&name).and_then(|w| param_of(&mut s.borrow_mut(), l, effect, &w));
        h.map_or(-1.0, |h| h as f64)
    });
    give!("mask", |s, l: usize, name: Js<'js>| -> Option<String> {
        let layer = s.borrow_mut().layer(l)?;
        let all = layer
            .masks
            .iter()
            .map(|m| (m.name.as_str(), m.name.as_str()));
        chosen(&which(&name)?, all).map(|i| layer.masks[i].id.0.to_string())
    });
    give!("shape", |s,
                    l: usize,
                    inside: Option<String>,
                    name: Js<'js>|
     -> Option<String> {
        let layer = s.borrow_mut().layer(l)?;
        let items = match inside {
            None => &layer.shapes,
            Some(id) => {
                let mut all = layer.shapes.iter().flat_map(|s| s.walk());
                all.find(|s| s.id.0.to_string() == id)?.items()?
            }
        };
        let all = items.iter().map(|m| (m.name.as_str(), m.name.as_str()));
        chosen(&which(&name)?, all).map(|i| items[i].id.0.to_string())
    });
    give!("shapeName", |s, l: usize, id: String| -> Option<String> {
        let layer = s.borrow_mut().layer(l)?;
        let mut all = layer.shapes.iter().flat_map(|s| s.walk());
        all.find(|s| s.id.0.to_string() == id)
            .map(|s| s.name.clone())
    });
    give!("numKeys", |s, h: usize| -> f64 {
        let f = s.borrow_mut().found(h);
        f.map_or(0.0, |f| f.prop.keys.len() as f64)
    });
    give!("key", |s,
                  c: Ctx<'js>,
                  h: usize,
                  i: f64|
     -> R<Option<Array<'js>>> {
        let Some(f) = s.borrow_mut().found(h) else {
            return Ok(None);
        };
        // Counted along the time of the composition, which a reversed layer runs against.
        let n = f.prop.keys.len();
        let i = i.round() as usize;
        if i < 1 || i > n {
            return Ok(None);
        }
        let i = if f.layer.stretch.num < 0 {
            n - i
        } else {
            i - 1
        };
        let k = &f.prop.keys[i];
        let a = Array::new(c.clone())?;
        a.set(0, comp_time(&f.layer, k.time).as_seconds_f64())?;
        a.set(1, show(&s, &c, h, &k.value)?)?;
        Ok(Some(a))
    });
    give!("random", |s, h: usize, seed: f64, t: f64, n: f64| -> f64 {
        s.borrow().chance(h, seed, t, n)
    });
    give!("noise", |s, x: f64, y: f64, z: f64| -> f64 {
        let _ = &s;
        motion::noise([x, y, z])
    });
    give!("wiggle", |s,
                     c: Ctx<'js>,
                     h: usize,
                     all: rquickjs::function::Rest<Js<'js>>|
     -> R<Js<'js>> {
        let n = |i: usize| all.0.get(i).and_then(Js::as_number).unwrap_or(0.0);
        let amp = all.0.get(2).and_then(numbers).unwrap_or_default();
        let own = s.borrow().seed_of(h, n(0));
        s.borrow_mut().varies();
        let moved = |i: usize, v: f64| wiggled(own, &amp, i, v, [n(1), n(3), n(4), n(5)]);
        match all.0.get(6) {
            Some(v) if v.is_array() => {
                let v = numbers(v).unwrap_or_default();
                let v: Vec<f64> = v
                    .into_iter()
                    .enumerate()
                    .map(|(i, v)| moved(i, v))
                    .collect();
                v.into_js(&c)
            }
            Some(v) if v.is_number() => moved(0, v.as_number().unwrap_or(0.0)).into_js(&c),
            _ => throw(&c, "only numbers wiggle"),
        }
    });
    give!("loop", |s,
                   c: Ctx<'js>,
                   h: usize,
                   t: f64,
                   after: bool,
                   kind: String,
                   keys: f64,
                   long: f64|
     -> R<Js<'js>> {
        let Some(kind) = LoopKind::from_name(&kind) else {
            return throw(&c, "a loop is a cycle, pingpong, offset or continue");
        };
        let v = looped_of(&mut s.borrow_mut(), h, t, after, kind, keys, long);
        match v {
            Some(v) => show(&s, &c, h, &v),
            None => throw(&c, "the property is not there"),
        }
    });
    give!("rect", |s, l: usize, t: f64| -> Option<Vec<f64>> {
        let mut st = s.borrow_mut();
        let layer = st.layer(l)?;
        let rect = st.host.rect?(&st.project, &layer, layer_time(&layer, time_of(t)))?;
        Some(rect.to_vec())
    });
    give!("matrix", |s, all: Vec<Vec<f64>>| -> Vec<Vec<f64>> {
        let _ = &s;
        let [anchor, position, scale, orientation, rotation] =
            [0, 1, 2, 3, 4].map(|i| three(all.get(i)));
        let t = Transform {
            anchor,
            position,
            scale,
            orientation,
            rotation,
            opacity: 100.0,
        };
        t.matrix().map(|r| r.to_vec()).to_vec()
    });
    give!("inverse", |s,
                      m: Vec<Vec<f64>>,
                      p: Vec<f64>,
                      w: f64|
     -> Option<Vec<f64>> {
        let _ = &s;
        let mut own: Mat4 = [[0.0; 4]; 4];
        for (r, row) in own.iter_mut().enumerate() {
            for (c, v) in row.iter_mut().enumerate() {
                *v = *m.get(r)?.get(c)?;
            }
        }
        back(&own, three(Some(&p)), w).map(|p| p.to_vec())
    });
    Ok(host)
}

/// The first three, or 0 where there are none.
fn three(v: Option<&Vec<f64>>) -> [f64; 3] {
    [0, 1, 2].map(|i| v.and_then(|v| v.get(i)).copied().unwrap_or(0.0))
}

/// The point that `m`, which has no perspective, takes to `p`; a direction if `w` is 0.
pub(crate) fn back(m: &Mat4, p: [f64; 3], w: f64) -> Option<[f64; 3]> {
    let [a, b, c] = [0, 1, 2].map(|i| [m[0][i], m[1][i], m[2][i]]);
    let p = [0, 1, 2].map(|i| p[i] - w * m[i][3]);
    let cross = |u: [f64; 3], v: [f64; 3]| {
        [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ]
    };
    let dot = |u: [f64; 3], v: [f64; 3]| u[0] * v[0] + u[1] * v[1] + u[2] * v[2];
    let det = dot(a, cross(b, c));
    let out = [
        dot(p, cross(b, c)) / det,
        dot(p, cross(c, a)) / det,
        dot(p, cross(a, b)) / det,
    ];
    (det != 0.0 && out.iter().all(|v| v.is_finite())).then_some(out)
}

/// Works out the values of properties with expressions. It belongs to one thread, which
/// needs a stack of [`STACK`].
pub struct Evaluator {
    // Before the engine they belong to.
    value: Persistent<Function<'static>>,
    reset: Persistent<Function<'static>>,
    context: Context,
    runtime: Runtime,
    state: Shared,
    deadline: Rc<Cell<Option<Instant>>>,
    pub(crate) filled: HashMap<Id, crate::Filled>,
}

impl std::fmt::Debug for Evaluator {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Evaluator").finish_non_exhaustive()
    }
}

impl Evaluator {
    pub(crate) fn new(host: Host, pulse: Arc<Pulse>) -> Result<Evaluator, String> {
        let runtime = Runtime::new().map_err(|e| e.to_string())?;
        runtime.set_memory_limit(MEMORY_LIMIT);
        runtime.set_max_stack_size(STACK_LIMIT);
        let deadline: Rc<Cell<Option<Instant>>> = Rc::default();
        let until = deadline.clone();
        runtime.set_interrupt_handler(Some(Box::new(move || {
            until.get().is_some_and(|t| Instant::now() >= t)
        })));
        let context = Context::full(&runtime).map_err(|e| e.to_string())?;
        let state: Shared = Rc::new(RefCell::new(State::new(host, pulse)));
        let made = context.with(|ctx| {
            let build = || -> rquickjs::Result<_> {
                let mut o = EvalOptions::default();
                o.strict = false;
                o.filename = Some("prelude".into());
                let prelude: Function<'_> = ctx.eval_with_options(include_str!("prelude.js"), o)?;
                let out: Object<'_> = prelude.call((install(&ctx, &state)?,))?;
                let names: Vec<String> = out.get("names")?;
                let names = names
                    .into_iter()
                    .chain(["time", "value"].map(str::to_owned));
                KNOWN.with(|k| *k.borrow_mut() = names.collect());
                let value: Function<'_> = out.get("value")?;
                let reset: Function<'_> = out.get("reset")?;
                Ok((Persistent::save(&ctx, value), Persistent::save(&ctx, reset)))
            };
            build().map_err(|e| format!("{e}: {}", caught(&ctx)))
        });
        let (value, reset) = made?;
        Ok(Evaluator {
            value,
            reset,
            context,
            runtime,
            state,
            deadline,
            filled: HashMap::new(),
        })
    }

    /// Everything after this is asked of `project`.
    pub(crate) fn follow(&mut self, project: &Project) {
        let mut st = self.state.borrow_mut();
        if st.project.items.ptr_eq(&project.items) {
            return;
        }
        st.project = project.clone();
        st.found.clear();
        st.shared_layers.clear();
        st.names.clear();
        st.kept.clear();
        st.slow.clear();
        st.constant.clear();
        st.problems.clear();
        st.asked.clear();
        // Layers that are gone.
        if st.lives.len() > MAX_TEXTS {
            st.lives.clear();
        }
        let all = st.codes.len() > MAX_TEXTS || st.slots.len() > MAX_KEPT;
        if all {
            // Somebody has been typing for long.
            let (host, pulse, project) = (st.host, st.pulse.clone(), project.clone());
            let quick = st.quick;
            let shared = pulse.slots.lock();
            shared.unwrap_or_else(PoisonError::into_inner).clear();
            *st = State {
                project,
                quick,
                ..State::new(host, pulse)
            };
        }
        drop(st);
        self.context.with(|ctx| {
            let reset = self.reset.clone().restore(&ctx);
            let _ = reset.and_then(|f| f.call::<_, ()>((all,)));
        });
    }

    /// The value of a property at a time of its composition; that of its keyframes if the
    /// expression fails.
    pub fn value(&mut self, comp: Id, layer: Id, path: &[String], t: Time) -> Option<Value> {
        let h = self.state.borrow_mut().slot(Slot {
            comp,
            layer,
            path: path.to_vec(),
        });
        self.value_in(h, t)
    }

    /// What the expression of a property gives at a time of its composition. `None` if it has
    /// none that runs, or if that fails.
    pub fn given(&mut self, comp: Id, layer: Id, path: &[String], t: Time) -> Option<Value> {
        self.value(comp, layer, path, t)?;
        let path = path.to_vec();
        let mut st = self.state.borrow_mut();
        let h = st.slot(Slot { comp, layer, path });
        match st.known(h, t)? {
            Got::Value(v) => Some(v.clone()),
            Got::Failed(..) => None,
        }
    }

    /// The properties of a layer that have expressions, which `find` finds. They are looked
    /// for again only when its properties have changed.
    pub(crate) fn lives(
        &mut self,
        comp: Id,
        layer: Id,
        props: &PropGroup,
        find: impl FnOnce(&PropGroup) -> Vec<Vec<String>>,
    ) -> Lives {
        let mut st = self.state.borrow_mut();
        if let Some((of, all)) = st.lives.get(&(comp, layer))
            && of.0.ptr_eq(&props.0)
        {
            return all.clone();
        }
        let all = find(props).into_iter().map(|path| {
            let shared = path.as_slice().into();
            (st.slot(Slot { comp, layer, path }), shared)
        });
        let all: Lives = all.collect();
        st.lives.insert((comp, layer), (props.clone(), all.clone()));
        all
    }

    pub(crate) fn value_in(&mut self, h: usize, t: Time) -> Option<Value> {
        self.state.borrow_mut().found(h)?.code?;
        // Whoever is stopped in it is not asked again, and those who need it get an answer.
        for tries in 0.. {
            let known = self.state.borrow().known(h, t).cloned();
            match known {
                Some(Got::Value(v)) => return Some(v),
                Some(Got::Failed(..)) => break,
                None => {}
            }
            if let Some((v, _)) = fast::value(&mut self.state.borrow_mut(), h, t) {
                return Some(v);
            }
            if tries == MAX_TRIES {
                // Every time another one was running when the time was over. None of them is
                // to blame, but there is no value: that has to be told.
                let mut st = self.state.borrow_mut();
                st.problems.insert(h, (too_long(), None));
                st.constant.insert(h, Got::Failed(too_long(), false));
                break;
            }
            if !self.run(h, t) {
                break;
            }
        }
        let mut st = self.state.borrow_mut();
        st.raw(h, t)
    }

    /// Runs the expression. False if it is not worth trying again.
    fn run(&mut self, h: usize, t: Time) -> bool {
        let pulse = self.state.borrow().pulse.clone();
        self.deadline.set(Some(Instant::now() + TIME_LIMIT));
        pulse.count.fetch_add(1, Relaxed);
        let r = self.context.with(|ctx| {
            let f = self
                .value
                .clone()
                .restore(&ctx)
                .map_err(|e| e.to_string())?;
            f.call::<_, ()>((h, t.as_seconds_f64()))
                .map_err(|_| caught(&ctx))
        });
        pulse.count.fetch_add(1, Relaxed);
        let late = self
            .deadline
            .replace(None)
            .is_some_and(|t| Instant::now() >= t);
        let mut st = self.state.borrow_mut();
        let ended = st.running.is_empty();
        if ended && !late {
            // It has a value or failed in the usual way, and that is kept.
            return r.is_ok() || st.known(h, t).is_some();
        }
        // What cannot be interrupted may end by itself, but too late: it would take as long
        // for every frame or after every change of the project.
        let by = st.running.last().map_or(h, |r| r.slot);
        st.running.clear();
        if ended {
            st.kept.remove(&(h, t));
            st.constant.remove(&h);
            st.problems.remove(&h);
        }
        if late && st.late.insert(by) && !st.stopped_before(by) {
            return true;
        }
        let why = match r {
            Err(why) if !late => why,
            _ => too_long(),
        };
        st.block(by, &why);
        drop(st);
        self.runtime.run_gc();
        by != h
    }

    /// What went wrong since the project changed.
    pub fn problems(&self) -> Vec<Problem> {
        let st = self.state.borrow();
        let all = st.problems.iter().map(|(h, (message, place))| {
            let s = &st.slots[*h];
            Problem {
                comp: s.comp,
                layer: s.layer,
                path: s.path.clone(),
                message: message.clone(),
                place: *place,
            }
        });
        all.collect()
    }

    /// The properties that the expression of this one has asked for since the project
    /// changed: composition, layer and path.
    pub fn asked(&self, comp: Id, layer: Id, path: &[String]) -> Vec<(Id, Id, Vec<String>)> {
        let st = self.state.borrow();
        let s = Slot {
            comp,
            layer,
            path: path.to_vec(),
        };
        let all = st.slot_ids.get(&s).and_then(|h| st.asked.get(h));
        let all = all.into_iter().flatten().map(|h| &st.slots[*h]);
        all.map(|s| (s.comp, s.layer, s.path.clone())).collect()
    }

    /// Whether common forms are worked out without the engine. For tests: the values are the
    /// same.
    #[doc(hidden)]
    pub fn set_fast(&mut self, on: bool) {
        let mut st = self.state.borrow_mut();
        st.quick = on;
        st.kept.clear();
        st.slow.clear();
        st.constant.clear();
        st.problems.clear();
    }

    /// How many values were worked out without the engine.
    #[doc(hidden)]
    pub fn fast_count(&self) -> usize {
        self.state.borrow().quick_count
    }

    /// Bytes the engine holds now.
    pub fn memory(&self) -> usize {
        self.runtime.memory_usage().malloc_size.max(0) as usize
    }
}

/// The words of the exception that is there.
fn caught(ctx: &Ctx<'_>) -> String {
    let e = ctx.catch();
    let text = e.as_exception().and_then(Exception::message);
    text.or_else(|| e.as_string()?.to_string().ok())
        .unwrap_or_else(|| "the expression failed".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_prelude_runs() {
        let made = std::thread::Builder::new().stack_size(STACK);
        let made = made.spawn(|| Evaluator::new(Host::default(), Arc::default()).err());
        let wrong = made.expect("starts").join().expect("ends");
        assert_eq!(wrong, None);
    }
}
