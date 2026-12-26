// SPDX-License-Identifier: GPL-3.0-only
//! Animators of texts in the window: their names, what can be added to them, and ready ones.

use crate::i18n::{tr, trf};
use crate::icons::Icon;
use crate::widgets;
use egui::Ui;
use mish_anim::drawing::{self, Item};
use mish_core::animator::{Animator, RangeShape, Selector, SelectorKind, Unit};
use mish_core::layer::{props, text_default};
use mish_core::property::{Keyframe, PropGroup, PropNode, Property, path};
use mish_core::value::Value;
use mish_core::{Command, Id, Layer, LayerKind, LayerRef, Time};

/// What an animator can do, by the keys of the names, in the order of the menu.
pub const PROPERTIES: [(&str, &str); 11] = [
    ("prop-position", props::POSITION),
    ("prop-scale", props::SCALE),
    ("prop-rotation", props::ROTATION_Z),
    ("prop-opacity", props::OPACITY),
    ("prop-fill", props::FILL_COLOR),
    ("prop-stroke-color", props::STROKE_COLOR),
    ("prop-more-stroke", props::STROKE_WIDTH),
    ("prop-tracking", props::TRACKING),
    ("prop-anchor", props::ANCHOR),
    ("prop-skew", props::SKEW),
    ("prop-skew-axis", props::SKEW_AXIS),
];

/// The properties of selectors.
const SELECTED: [(&str, &str); 14] = [
    ("prop-range-start", props::START),
    ("prop-range-end", props::END),
    ("prop-range-offset", props::OFFSET),
    ("prop-range-amount", props::AMOUNT),
    ("prop-range-smoothness", props::SMOOTHNESS),
    ("prop-range-ease-high", props::EASE_HIGH),
    ("prop-range-ease-low", props::EASE_LOW),
    ("prop-wiggle-most", props::MAX_AMOUNT),
    ("prop-wiggle-least", props::MIN_AMOUNT),
    ("prop-wiggles", props::WIGGLES),
    ("prop-correlation", props::CORRELATION),
    ("prop-time-phase", props::TIME_PHASE),
    ("prop-space-phase", props::SPACE_PHASE),
    ("prop-seed", props::SEED),
];

/// The key of the name of a property of an animator or a selector.
pub fn prop_key(l: &Layer, id: Id, name: &str) -> &'static str {
    let is = |(_, n): &&(&'static str, &str)| *n == name;
    let Some((_, s)) = drawing::selector(l, id) else {
        return PROPERTIES.iter().find(is).map_or("prop-animators", |p| p.0);
    };
    if let SelectorKind::Range { counted: true, .. } = s.kind {
        // Then it is no percentage.
        match name {
            props::START => return "prop-range-from",
            props::END => return "prop-range-to",
            props::OFFSET => return "prop-range-shift",
            _ => {}
        }
    }
    SELECTED.iter().find(is).map_or("prop-animators", |p| p.0)
}

/// The names of the properties that something of an animator can have, in the order they are
/// shown.
pub fn names(l: &Layer, id: Id) -> Vec<&'static str> {
    match drawing::selector(l, id) {
        Some((_, s)) => s.kind.defaults().into_iter().map(|(n, _)| n).collect(),
        None => PROPERTIES.iter().map(|(_, n)| *n).collect(),
    }
}

/// What it is called: what the user said, or what it is.
pub fn name(l: &Layer, id: Id) -> Option<&str> {
    let own = drawing::name(l, Item::Animator(id))?;
    if !own.is_empty() {
        return Some(own);
    }
    Some(match drawing::selector(l, id).map(|(_, s)| s.kind) {
        Some(SelectorKind::Range { .. }) => tr("animator-range"),
        Some(SelectorKind::Wiggle { .. }) => tr("animator-wiggle"),
        None => tr("animator-name"),
    })
}

pub fn icon(l: &Layer, id: Id) -> Icon {
    match drawing::selector(l, id).map(|(_, s)| s.kind) {
        Some(SelectorKind::Range { .. }) => Icon::SelectorRange,
        Some(SelectorKind::Wiggle { .. }) => Icon::SelectorWiggle,
        None => Icon::Animator,
    }
}

/// Something new for a text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum New {
    /// A property of an animator, by its name.
    Property(&'static str),
    Selector(SelectorKind),
    Preset(Preset),
}

/// Ready animators. All but the last two begin at the current time and leave the text as it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Typewriter,
    FadeLetters,
    FadeWords,
    FadeAtRandom,
    RiseLetters,
    RiseLines,
    Grow,
    SpinIn,
    GatherLetters,
    Wave,
    Shake,
}

impl Preset {
    pub const ALL: [Preset; 11] = [
        Preset::Typewriter,
        Preset::FadeLetters,
        Preset::FadeWords,
        Preset::FadeAtRandom,
        Preset::RiseLetters,
        Preset::RiseLines,
        Preset::Grow,
        Preset::SpinIn,
        Preset::GatherLetters,
        Preset::Wave,
        Preset::Shake,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Preset::Typewriter => "animator-typewriter",
            Preset::FadeLetters => "animator-fade-letters",
            Preset::FadeWords => "animator-fade-words",
            Preset::FadeAtRandom => "animator-fade-random",
            Preset::RiseLetters => "animator-rise-letters",
            Preset::RiseLines => "animator-rise-lines",
            Preset::Grow => "animator-grow",
            Preset::SpinIn => "animator-spin-in",
            Preset::GatherLetters => "animator-gather",
            Preset::Wave => "animator-wave",
            Preset::Shake => "animator-shake",
        }
    }
}

/// From one value at a time of the layer to another so many seconds later.
fn moving(from: f64, to: f64, start: Time, seconds: f64) -> Property {
    let mut p = Property::new(Value::Scalar(from));
    let long = (seconds * mish_core::time::FLICKS_PER_SECOND as f64) as i64;
    let end = Time(start.0.saturating_add(long));
    p.set_key(Keyframe::linear(start, Value::Scalar(from), 1));
    p.set_key(Keyframe::linear(end, Value::Scalar(to), 1));
    p
}

/// A free name for an animator: "Animator 2".
fn free_name(l: &Layer, key: &str) -> String {
    let taken = |n: &String| l.animators.iter().any(|a| a.name == *n);
    let numbered = |n: i64| {
        let args = [("name", tr(key).into()), ("n", n.into())];
        trf("shape-numbered", &args)
    };
    let free = (1i64..).map(numbered).find(|n| !taken(n));
    free.unwrap_or_default()
}

/// Properties by the ids they belong to, as commands take them.
#[derive(Default)]
struct Groups(PropGroup);

impl Groups {
    fn put(&mut self, id: Id, name: &str, prop: Property) {
        self.0.insert(&path(&[&id.0.to_string(), name]), prop);
    }

    /// All that a selector has, so that there is something to see and to set.
    fn selector(&mut self, s: &Selector) {
        let own = s.kind.defaults().into_iter();
        let own = own.map(|(n, p)| (n.to_owned(), PropNode::Prop(p)));
        let group = PropNode::Group(PropGroup(own.collect()));
        self.0.0.insert(s.id.0.to_string(), group);
    }
}

fn default_of(name: &str) -> Option<Property> {
    let all = Animator::defaults();
    all.into_iter().find(|(n, _)| *n == name).map(|(_, p)| p)
}

/// The command that adds it: to the animator `near`, that one of its selectors is in, or as a
/// new animator. `next` is the first free id, `tau` the current time of the layer.
pub fn add(
    next: Id,
    at: LayerRef,
    l: &Layer,
    near: Option<Id>,
    new: New,
    tau: Time,
) -> Option<(Command, Item)> {
    let near = near.and_then(|id| {
        let own = drawing::animator(l, id);
        own.or_else(|| Some(drawing::selector(l, id)?.0))
    });
    let ids = [next, Id(next.0 + 1)];
    match (new, near) {
        (New::Property(name), Some(a)) => {
            let path = Animator::prop(a.id, name);
            if l.props.get(&path).is_some() {
                return None;
            }
            let prop = default_of(name)?;
            Some((
                Command::InsertProperty { at, path, prop },
                Item::Animator(a.id),
            ))
        }
        (New::Selector(kind), Some(a)) => {
            let mut animator = a.clone();
            let s = Selector::new(next, kind);
            let mut own = Groups::default();
            own.selector(&s);
            animator.selectors.push(s);
            let set = Command::SetAnimator {
                at,
                animator,
                props: own.0,
            };
            Some((set, Item::Animator(next)))
        }
        (new, _) => {
            let mut a = Animator::new(ids[0], ids[1]);
            let mut own = Groups::default();
            match new {
                New::Property(name) => {
                    a.name = free_name(l, "animator-name");
                    own.selector(&a.selectors[0]);
                    own.put(a.id, name, default_of(name)?);
                }
                New::Selector(kind) => {
                    a.name = free_name(l, "animator-name");
                    a.selectors = vec![Selector::new(ids[1], kind)];
                    own.selector(&a.selectors[0]);
                }
                New::Preset(p) => {
                    a.name = free_name(l, p.key());
                    ready(p, l, &mut a, &mut own, tau);
                }
            }
            let item = Item::Animator(a.id);
            let index = l.animators.len();
            let add = Command::AddAnimator {
                at,
                index,
                animator: a,
                props: own.0,
            };
            Some((add, item))
        }
    }
}

/// Make an animator into a ready one.
fn ready(p: Preset, l: &Layer, a: &mut Animator, own: &mut Groups, tau: Time) {
    let size = match l.props.get(&path(&[props::TEXT, props::FONT_SIZE])) {
        Some(p) => Some(mish_anim::value_at(p, tau)),
        None => text_default(props::FONT_SIZE),
    };
    let em = match size {
        Some(Value::Scalar(v)) => v,
        _ => 96.0,
    };
    let letters = match &l.kind {
        LayerKind::Text { text, .. } => text.chars().filter(|c| !c.is_control()).count(),
        _ => 0,
    };
    let (n, two) = (Value::Scalar, |x: f64, y: f64| Value::Vec2([x, y]));
    // Pixels are easier to read when they are whole.
    let up = |part: f64| two(0.0, (em * part).round());
    let hidden = (props::OPACITY, n(0.0));
    let values = match p {
        Preset::Typewriter | Preset::FadeLetters | Preset::FadeWords | Preset::FadeAtRandom => {
            vec![hidden]
        }
        Preset::RiseLetters | Preset::RiseLines => vec![hidden, (props::POSITION, up(0.6))],
        Preset::Grow => vec![(props::SCALE, two(0.0, 0.0))],
        Preset::SpinIn => vec![
            hidden,
            (props::SCALE, two(30.0, 30.0)),
            (props::ROTATION_Z, n(-90.0)),
        ],
        // What it has changes over time.
        Preset::GatherLetters => Vec::new(),
        Preset::Wave => vec![(props::POSITION, up(-0.35))],
        Preset::Shake => vec![(props::POSITION, up(0.08)), (props::ROTATION_Z, n(6.0))],
    };
    for (name, v) in values {
        own.put(a.id, name, Property::new(v));
    }
    if p == Preset::Shake {
        a.selectors = vec![Selector::new(a.selectors[0].id, SelectorKind::WIGGLE)];
        own.selector(&a.selectors[0]);
        return;
    }
    // Letters that are selected are not there yet, or not in their place.
    let ramp = SelectorKind::Range {
        shape: RangeShape::RampUp,
        counted: false,
        shuffled: false,
    };
    let s = &mut a.selectors[0];
    let id = s.id;
    s.kind = match p {
        Preset::Typewriter | Preset::GatherLetters => SelectorKind::RANGE,
        Preset::FadeAtRandom => SelectorKind::Range {
            shape: RangeShape::Square,
            counted: false,
            shuffled: true,
        },
        Preset::Wave => SelectorKind::Range {
            shape: RangeShape::Smooth,
            counted: false,
            shuffled: false,
        },
        _ => ramp,
    };
    s.unit = match p {
        Preset::FadeWords => Unit::Words,
        Preset::RiseLines => Unit::Lines,
        Preset::Typewriter => Unit::Letters,
        _ => Unit::LettersWithoutSpaces,
    };
    own.selector(s);
    match p {
        Preset::Typewriter => {
            let seconds = (letters as f64 * 0.06).clamp(0.5, 20.0);
            own.put(id, props::START, moving(0.0, 100.0, tau, seconds));
            own.put(id, props::SMOOTHNESS, Property::new(n(0.0)));
        }
        Preset::FadeAtRandom => {
            own.put(id, props::START, moving(0.0, 100.0, tau, 1.5));
        }
        Preset::GatherLetters => {
            // All of them come together, and are clear by the middle of it.
            own.put(a.id, props::TRACKING, moving(500.0, 0.0, tau, 1.6));
            own.put(a.id, props::OPACITY, moving(0.0, 100.0, tau, 0.8));
        }
        Preset::Wave => {
            own.put(id, props::END, Property::new(n(40.0)));
            own.put(id, props::OFFSET, moving(-40.0, 100.0, tau, 1.5));
        }
        _ => own.put(id, props::OFFSET, moving(-100.0, 100.0, tau, 1.5)),
    }
}

/// What can be added: to the animator that `near` is or is in, or to the text.
pub fn menu(ui: &mut Ui, l: &Layer, near: Option<Id>) -> Option<New> {
    let mut chosen = None;
    widgets::menu_frame(ui, 220.0);
    let mut entry = |ui: &mut Ui, key: &str, ready: bool, new: New| {
        if widgets::menu_item(ui, tr(key), None, ready).clicked() {
            chosen = Some(new);
            ui.close();
        }
    };
    let near = near.and_then(|id| {
        let own = drawing::animator(l, id);
        own.or_else(|| Some(drawing::selector(l, id)?.0))
    });
    if near.is_none() {
        for p in Preset::ALL {
            entry(ui, p.key(), true, New::Preset(p));
        }
        ui.separator();
    }
    for (key, name) in PROPERTIES {
        let there = near.is_some_and(|a| l.props.get(&Animator::prop(a.id, name)).is_some());
        entry(ui, key, !there, New::Property(name));
    }
    if near.is_some() {
        ui.separator();
        entry(
            ui,
            "animator-range",
            true,
            New::Selector(SelectorKind::RANGE),
        );
        entry(
            ui,
            "animator-wiggle",
            true,
            New::Selector(SelectorKind::WIGGLE),
        );
    }
    chosen
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::Doc;

    /// The layer of a project after a command, for a text of three words.
    fn with(new: &[(Option<u64>, New)]) -> Layer {
        let (mut doc, at) = crate::items::tests::text_doc("One two six");
        for (near, new) in new {
            let p = doc.project();
            let l = p.comp(at.comp).expect("comp").layers[&at.layer].clone();
            let near = near.map(|n| l.animators.iter().flat_map(|a| a.ids()).nth(n as usize));
            let near = near.map(|n| n.expect("there"));
            let made = add(p.peek_id(), at, &l, near, *new, Time(100));
            let (command, item) = made.expect("something to add");
            Doc::apply(&mut doc, command).expect("applies");
            let l = &doc.project().comp(at.comp).expect("comp").layers[&at.layer];
            assert!(name(l, item.id()).is_some_and(|n| !n.is_empty()));
        }
        doc.project().comp(at.comp).expect("comp").layers[&at.layer].clone()
    }

    #[test]
    fn properties_and_selectors_are_added_one_by_one() {
        let l = with(&[
            (None, New::Property(props::OPACITY)),
            (Some(0), New::Property(props::ROTATION_Z)),
            // Near its selector is the same animator.
            (Some(1), New::Selector(SelectorKind::WIGGLE)),
            (None, New::Property(props::SCALE)),
        ]);
        let names: Vec<&str> = l.animators.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, ["Animator 1", "Animator 2"]);
        let a = &l.animators[0];
        assert_eq!(a.selectors.len(), 2);
        for name in [props::OPACITY, props::ROTATION_Z] {
            assert!(l.props.get(&Animator::prop(a.id, name)).is_some());
        }
        let seed = Animator::prop(a.selectors[1].id, props::SEED);
        assert!(l.props.get(&seed).is_some());
        // What is there already is not added again.
        let at = LayerRef {
            comp: Id(1),
            layer: Id(2),
        };
        let again = New::Property(props::OPACITY);
        assert!(add(Id(99), at, &l, Some(a.id), again, Time::ZERO).is_none());
        for id in a.ids() {
            for n in super::names(&l, id) {
                let key = prop_key(&l, id, n);
                assert_ne!(tr(key), key, "{key} has a name");
            }
        }
    }

    /// Every ready one is hidden or moved at its start, and leaves the text alone at its end.
    #[test]
    fn ready_animators_end_with_the_text_as_it_is() {
        for p in Preset::ALL {
            assert_ne!(tr(p.key()), p.key());
            let l = with(&[(None, New::Preset(p))]);
            assert!(l.animators[0].name.starts_with(tr(p.key())), "{p:?}");
            let keys = l.props.walk().into_iter().flat_map(|(_, p)| p.keys.iter());
            let ends: Vec<Time> = keys.map(|k| k.time).collect();
            let LayerKind::Text { text, .. } = &l.kind else {
                panic!("a text");
            };
            let bounds = |t: Time| mish_render::vector::text_bounds(&l, text, t);
            let mut plain = l.clone();
            plain.animators.clear();
            let still = mish_render::vector::text_bounds(&plain, text, Time::ZERO);
            let still = still.expect("letters");
            if p == Preset::Shake {
                assert!(ends.is_empty());
                assert_ne!(bounds(Time(100)), bounds(Time(900_000_000)));
                continue;
            }
            let last = *ends.iter().max().expect("keyframes");
            assert_eq!(ends.iter().min(), Some(&Time(100)), "{p:?} begins now");
            let end = bounds(last).expect("letters");
            let far = [
                end.x0 - still.x0,
                end.y0 - still.y0,
                end.x1 - still.x1,
                end.y1 - still.y1,
            ];
            assert!(
                far.iter().all(|d| d.abs() < 0.01),
                "{p:?}: {end:?}, not {still:?}"
            );
        }
    }
}
