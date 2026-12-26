// SPDX-License-Identifier: GPL-3.0-only
//! Masks, shapes, effects and animators as things to select, copy, move and delete: what the
//! interface does with them, as commands.

use crate::arrange::free_name;
use mish_core::animator::{Animator, Selector};
use mish_core::drawing::{Mask, Shape, ShapeKind, find};
use mish_core::effect::Effect;
use mish_core::layer::props;
use mish_core::property::{PropGroup, PropNode};
use mish_core::value::ValueKind;
use mish_core::{Command, Id, Layer, LayerKind, LayerRef, Project};
use std::collections::BTreeSet;

/// A mask, a shape or an effect of a layer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Item {
    Mask(Id),
    Shape(Id),
    Effect(Id),
    /// An animator of a text, or one of the selectors in it: their ids are of one kind.
    Animator(Id),
}

impl Item {
    pub fn id(self) -> Id {
        match self {
            Item::Mask(id) | Item::Shape(id) | Item::Effect(id) | Item::Animator(id) => id,
        }
    }

    /// The path of its property `name` in the layer.
    pub fn prop(self, name: &str) -> Vec<String> {
        match self {
            Item::Mask(id) => Mask::prop(id, name),
            Item::Shape(id) => Shape::prop(id, name),
            Item::Effect(id) => Effect::prop(id, name),
            Item::Animator(id) => Animator::prop(id, name),
        }
    }

    /// The one that a property belongs to, by the property's path.
    pub fn of(path: &[String]) -> Option<Item> {
        let [all, id, _] = path else { return None };
        let id = Id(id.parse().ok()?);
        match all.as_str() {
            props::MASKS => Some(Item::Mask(id)),
            props::SHAPES => Some(Item::Shape(id)),
            props::EFFECTS => Some(Item::Effect(id)),
            props::ANIMATORS => Some(Item::Animator(id)),
            _ => None,
        }
    }
}

pub fn mask(l: &Layer, id: Id) -> Option<&Mask> {
    l.masks.iter().find(|m| m.id == id)
}

pub fn effect(l: &Layer, id: Id) -> Option<&Effect> {
    l.effects.iter().find(|e| e.id == id)
}

pub fn animator(l: &Layer, id: Id) -> Option<&Animator> {
    l.animators.iter().find(|a| a.id == id)
}

/// A selector and the animator it is in.
pub fn selector(l: &Layer, id: Id) -> Option<(&Animator, &Selector)> {
    let all = l.animators.iter();
    let mut all = all.flat_map(|a| a.selectors.iter().map(move |s| (a, s)));
    all.find(|(_, s)| s.id == id)
}

/// Its name, if the layer has it. That of an effect or a selector is empty until the user gives
/// it one.
pub fn name(l: &Layer, item: Item) -> Option<&str> {
    match item {
        Item::Mask(id) => mask(l, id).map(|m| m.name.as_str()),
        Item::Shape(id) => find(&l.shapes, id).map(|s| s.name.as_str()),
        Item::Effect(id) => effect(l, id).map(|e| e.name.as_str()),
        Item::Animator(id) => {
            let own = animator(l, id).map(|a| a.name.as_str());
            own.or_else(|| selector(l, id).map(|(_, s)| s.name.as_str()))
        }
    }
}

/// Whether it can be changed: masks can be locked one by one.
pub fn is_free(l: &Layer, item: Item) -> bool {
    match item {
        Item::Mask(id) => mask(l, id).is_some_and(|m| !m.locked),
        Item::Shape(id) => find(&l.shapes, id).is_some(),
        Item::Effect(id) => effect(l, id).is_some(),
        Item::Animator(id) => animator(l, id).is_some() || selector(l, id).is_some(),
    }
}

/// The command that gives it a new name.
pub fn rename(at: LayerRef, l: &Layer, item: Item, name: &str) -> Option<Command> {
    let name = name.to_owned();
    match item {
        Item::Mask(id) => mask(l, id).map(|m| Command::SetMask {
            at,
            mask: Mask { name, ..m.clone() },
        }),
        Item::Shape(id) => find(&l.shapes, id).map(|s| Command::SetShape {
            at,
            shape: Shape { name, ..s.clone() },
        }),
        Item::Effect(id) => effect(l, id).map(|e| Command::SetEffect {
            at,
            effect: Effect { name, ..e.clone() },
        }),
        Item::Animator(id) => {
            let mut new = animator(l, id)
                .or_else(|| Some(selector(l, id)?.0))?
                .clone();
            if new.id == id {
                new.name = name;
            } else if let Some(s) = new.selectors.iter_mut().find(|s| s.id == id) {
                s.name = name;
            }
            Some(changed(at, new))
        }
    }
}

/// The command that makes an animator what it is now, with nothing new in it.
pub fn changed(at: LayerRef, animator: Animator) -> Command {
    Command::SetAnimator {
        at,
        animator,
        props: PropGroup::default(),
    }
}

/// The groups around a shape, the outermost first.
pub fn parents(l: &Layer, shape: Id) -> Vec<Id> {
    fn within<'a>(items: impl Iterator<Item = &'a Shape>, id: Id, out: &mut Vec<Id>) -> bool {
        for s in items {
            if s.id == id {
                return true;
            }
            if let Some(inner) = s.items() {
                out.push(s.id);
                if within(inner.iter(), id, out) {
                    return true;
                }
                out.pop();
            }
        }
        false
    }
    let mut out = Vec::new();
    within(l.shapes.iter(), shape, &mut out);
    out
}

/// The group a shape is in, none for the layer's own list, and its place there.
pub fn place(l: &Layer, shape: Id) -> Option<(Option<Id>, usize)> {
    let parent = parents(l, shape).last().copied();
    let i = siblings(l, parent)?.iter().position(|s| *s == shape)?;
    Some((parent, i))
}

/// The shapes in a group, or in the layer's own list.
fn siblings(l: &Layer, parent: Option<Id>) -> Option<Vec<Id>> {
    let list = match parent {
        Some(id) => find(&l.shapes, id)?.items()?,
        None => &l.shapes,
    };
    Some(list.iter().map(|s| s.id).collect())
}

/// Those of `items` the layer has, masks, effects and animators first, in the order of its lists.
/// Shapes in a group that is among them go with it and are left out, as selectors are whose
/// animator is.
pub fn tops(l: &Layer, items: &BTreeSet<Item>) -> Vec<Item> {
    fn shapes<'a>(
        list: impl Iterator<Item = &'a Shape>,
        items: &BTreeSet<Item>,
        out: &mut Vec<Item>,
    ) {
        for s in list {
            if items.contains(&Item::Shape(s.id)) {
                out.push(Item::Shape(s.id));
            } else if let Some(inner) = s.items() {
                shapes(inner.iter(), items, out);
            }
        }
    }
    let masks = l.masks.iter().map(|m| Item::Mask(m.id));
    let mut out: Vec<Item> = masks.filter(|m| items.contains(m)).collect();
    let effects = l.effects.iter().map(|e| Item::Effect(e.id));
    out.extend(effects.filter(|e| items.contains(e)));
    for a in &l.animators {
        if items.contains(&Item::Animator(a.id)) {
            out.push(Item::Animator(a.id));
        } else {
            let own = a.selectors.iter().map(|s| Item::Animator(s.id));
            out.extend(own.filter(|s| items.contains(s)));
        }
    }
    shapes(l.shapes.iter(), items, &mut out);
    out
}

/// Commands that delete them. Locked masks stay.
pub fn remove(at: LayerRef, l: &Layer, items: &BTreeSet<Item>) -> Vec<Command> {
    let free = tops(l, items).into_iter().filter(|i| is_free(l, *i));
    let mut out: Vec<Command> = free
        .filter_map(|item| match item {
            Item::Mask(mask) => Some(Command::RemoveMask { at, mask }),
            Item::Shape(shape) => Some(Command::RemoveShape { at, shape }),
            Item::Effect(effect) => Some(Command::RemoveEffect { at, effect }),
            Item::Animator(animator) if self::animator(l, animator).is_some() => {
                Some(Command::RemoveAnimator { at, animator })
            }
            Item::Animator(_) => None,
        })
        .collect();
    // Selectors go together, for an animator is changed as a whole.
    for a in &l.animators {
        let goes = |id: Id| items.contains(&Item::Animator(id));
        if !goes(a.id) && a.selectors.iter().any(|s| goes(s.id)) {
            let mut new = a.clone();
            new.selectors.retain(|s| !goes(s.id));
            out.push(changed(at, new));
        }
    }
    out
}

/// Where a mask, a shape, an effect or an animator goes in its list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shift {
    Up,
    Down,
    Top,
    Bottom,
}

/// The order of a list after the `chosen` ones have moved.
fn shifted(list: &[Id], chosen: &[Id], how: Shift) -> Vec<Id> {
    let is = |id: &Id| chosen.contains(id);
    let mut out = list.to_vec();
    match how {
        Shift::Up => {
            for i in 1..out.len() {
                if is(&out[i]) && !is(&out[i - 1]) {
                    out.swap(i, i - 1);
                }
            }
        }
        Shift::Down => {
            for i in (1..out.len()).rev() {
                if is(&out[i - 1]) && !is(&out[i]) {
                    out.swap(i, i - 1);
                }
            }
        }
        // Stable, so that they keep their order.
        Shift::Top => out.sort_by_key(|id| !is(id)),
        Shift::Bottom => out.sort_by_key(is),
    }
    out
}

/// Commands that move them within the lists they are in.
pub fn shift(at: LayerRef, l: &Layer, items: &BTreeSet<Item>, how: Shift) -> Vec<Command> {
    let (mut masks, mut shapes, mut effects) = (Vec::new(), Vec::new(), Vec::new());
    let mut animators = Vec::new();
    for item in tops(l, items).into_iter().filter(|i| is_free(l, *i)) {
        match item {
            Item::Mask(id) => masks.push(id),
            Item::Shape(id) => shapes.push(id),
            Item::Effect(id) => effects.push(id),
            Item::Animator(id) => animators.push(id),
        }
    }
    let mut out = Vec::new();
    let all: Vec<Id> = l.masks.iter().map(|m| m.id).collect();
    reorder(&all, &shifted(&all, &masks, how), |mask, index| {
        out.push(Command::MoveMask { at, mask, index });
    });
    let all: Vec<Id> = l.effects.iter().map(|e| e.id).collect();
    reorder(&all, &shifted(&all, &effects, how), |effect, index| {
        out.push(Command::MoveEffect { at, effect, index });
    });
    let all: Vec<Id> = l.animators.iter().map(|a| a.id).collect();
    reorder(&all, &shifted(&all, &animators, how), |animator, index| {
        out.push(Command::MoveAnimator {
            at,
            animator,
            index,
        });
    });
    for a in &l.animators {
        let all: Vec<Id> = a.selectors.iter().map(|s| s.id).collect();
        let to = shifted(&all, &animators, how);
        if to != all {
            let mut new = a.clone();
            let place = |s: &Selector| to.iter().position(|id| *id == s.id);
            new.selectors.sort_by_key(place);
            out.push(changed(at, new));
        }
    }
    let groups: BTreeSet<Option<Id>> = shapes
        .iter()
        .map(|id| parents(l, *id).last().copied())
        .collect();
    for parent in groups {
        let all = siblings(l, parent).unwrap_or_default();
        reorder(&all, &shifted(&all, &shapes, how), |shape, index| {
            out.push(Command::MoveShape {
                at,
                shape,
                parent,
                index,
            });
        });
    }
    out
}

/// Single moves that make `to` out of `from`.
fn reorder(from: &[Id], to: &[Id], mut go: impl FnMut(Id, usize)) {
    let mut now = from.to_vec();
    for (i, id) in to.iter().enumerate() {
        if now[i] != *id
            && let Some(j) = now.iter().position(|x| x == id)
        {
            let moved = now.remove(j);
            now.insert(i, moved);
            go(moved, i);
        }
    }
}

/// Commands that take shapes out of their lists and put them together at `index` in the
/// group `parent`, or in the layer's own list. None if that is in one of them.
pub fn move_into(
    at: LayerRef,
    l: &Layer,
    items: &BTreeSet<Item>,
    parent: Option<Id>,
    index: usize,
) -> Vec<Command> {
    let shapes: Vec<Id> = tops(l, items)
        .into_iter()
        .filter_map(|i| match i {
            Item::Shape(id) => Some(id),
            Item::Mask(_) | Item::Effect(_) | Item::Animator(_) => None,
        })
        .collect();
    let around = parent.map(|p| [parents(l, p), vec![p]].concat());
    if around.is_some_and(|a| a.iter().any(|g| shapes.contains(g))) {
        return Vec::new();
    }
    let Some(mut now) = siblings(l, parent) else {
        return Vec::new();
    };
    let before = now.clone();
    // The one they go above, which stays.
    let mark = now
        .iter()
        .skip(index)
        .find(|s| !shapes.contains(s))
        .copied();
    let mut out = Vec::new();
    for shape in shapes {
        let from = now.iter().position(|s| *s == shape);
        if let Some(i) = from {
            now.remove(i);
        }
        let to = mark.and_then(|m| now.iter().position(|s| *s == m));
        let index = to.unwrap_or(now.len());
        now.insert(index, shape);
        if from != Some(index) {
            out.push(Command::MoveShape {
                at,
                shape,
                parent,
                index,
            });
        }
    }
    if now == before { Vec::new() } else { out }
}

/// The same for masks: together to `index` in the layer's list.
pub fn move_masks(at: LayerRef, l: &Layer, items: &BTreeSet<Item>, index: usize) -> Vec<Command> {
    let all: Vec<Id> = l.masks.iter().map(|m| m.id).collect();
    let moves = |id: &Id| items.contains(&Item::Mask(*id)) && is_free(l, Item::Mask(*id));
    let mut out = Vec::new();
    reorder(&all, &together(&all, moves, index), |mask, index| {
        out.push(Command::MoveMask { at, mask, index });
    });
    out
}

/// The same for effects.
pub fn move_effects(at: LayerRef, l: &Layer, items: &BTreeSet<Item>, index: usize) -> Vec<Command> {
    let all: Vec<Id> = l.effects.iter().map(|e| e.id).collect();
    let moves = |id: &Id| items.contains(&Item::Effect(*id));
    let mut out = Vec::new();
    reorder(&all, &together(&all, moves, index), |effect, index| {
        out.push(Command::MoveEffect { at, effect, index });
    });
    out
}

/// The same for animators. Selectors stay where they are.
pub fn move_animators(
    at: LayerRef,
    l: &Layer,
    items: &BTreeSet<Item>,
    index: usize,
) -> Vec<Command> {
    let all: Vec<Id> = l.animators.iter().map(|a| a.id).collect();
    let moves = |id: &Id| items.contains(&Item::Animator(*id));
    let mut out = Vec::new();
    reorder(&all, &together(&all, moves, index), |animator, index| {
        out.push(Command::MoveAnimator {
            at,
            animator,
            index,
        });
    });
    out
}

/// The list with those that move put together before the one that is at `index` now.
fn together(all: &[Id], moves: impl Fn(&Id) -> bool, index: usize) -> Vec<Id> {
    let (above, below) = all.split_at(index.min(all.len()));
    let part = |list: &[Id], moved: bool| -> Vec<Id> {
        let is = |id: &Id| moves(id) == moved;
        list.iter().copied().filter(is).collect()
    };
    [part(above, false), part(all, true), part(below, false)].concat()
}

/// Masks, shapes, effects and animators taken out of a layer with their properties and keyframes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct DrawClip {
    masks: Vec<(Mask, PropGroup)>,
    shapes: Vec<(Shape, PropGroup)>,
    effects: Vec<(Effect, PropGroup)>,
    /// The properties are in a group for each id.
    animators: Vec<(Animator, PropGroup)>,
}

impl DrawClip {
    /// Effects from elsewhere: new ones, or those of a preset.
    pub fn of_effects(effects: Vec<(Effect, PropGroup)>) -> DrawClip {
        DrawClip {
            effects,
            ..DrawClip::default()
        }
    }

    pub fn effects(&self) -> &[(Effect, PropGroup)] {
        &self.effects
    }

    /// The same without the layers its effects name, but for those that are `there`: an id
    /// means nothing in another composition or project.
    #[must_use]
    pub fn naming(mut self, there: impl Fn(Id) -> bool) -> DrawClip {
        for (_, own) in &mut self.effects {
            let all = own.walk().into_iter();
            let named = all.filter(|(_, prop)| prop.kind == ValueKind::Layer);
            let known = named.map(|(path, prop)| {
                let to = |id| there(id).then_some(id);
                (path, crate::arrange::pointing(prop, to))
            });
            for (path, prop) in known.collect::<Vec<_>>() {
                own.insert(&path, prop);
            }
        }
        self
    }

    pub fn is_empty(&self) -> bool {
        self.masks.is_empty()
            && self.shapes.is_empty()
            && self.effects.is_empty()
            && self.animators.is_empty()
    }

    pub fn names(&self) -> impl Iterator<Item = &str> {
        let masks = self.masks.iter().map(|(m, _)| m.name.as_str());
        let shapes = self.shapes.iter().map(|(s, _)| s.name.as_str());
        let effects = self.effects.iter().map(|(e, _)| match e.name.as_str() {
            "" => e.kind.as_str(),
            name => name,
        });
        let animators = self.animators.iter().map(|(a, _)| a.name.as_str());
        masks.chain(shapes).chain(effects).chain(animators)
    }

    fn of(l: &Layer, item: Item) -> DrawClip {
        let mut clip = DrawClip::default();
        match item {
            Item::Mask(id) => {
                let own = own_props(l, props::MASKS, id);
                clip.masks.extend(mask(l, id).map(|m| (m.clone(), own)));
            }
            Item::Shape(id) => {
                if let Some(s) = find(&l.shapes, id) {
                    clip.shapes.push((s.clone(), tree_props(l, s)));
                }
            }
            Item::Effect(id) => {
                let own = own_props(l, props::EFFECTS, id);
                clip.effects.extend(effect(l, id).map(|e| (e.clone(), own)));
            }
            Item::Animator(id) => {
                if let Some(a) = animator(l, id) {
                    let mut all = PropGroup::default();
                    for id in a.ids() {
                        let own = own_props(l, props::ANIMATORS, id);
                        all.0.insert(id.0.to_string(), PropNode::Group(own));
                    }
                    clip.animators.push((a.clone(), all));
                }
            }
        }
        clip
    }

    /// Copies with ids from `next` on.
    fn fresh(&self, next: &mut u64) -> DrawClip {
        let mut id = || {
            *next += 1;
            Id(*next - 1)
        };
        let masks = self.masks.iter().map(|(m, own)| {
            let mask = Mask {
                id: id(),
                ..m.clone()
            };
            (mask, own.clone())
        });
        let masks = masks.collect();
        let shapes = self.shapes.iter().map(|(s, own)| {
            let mut new = PropGroup::default();
            let s = renumber(s, own, &mut id, &mut new);
            (s, new)
        });
        let shapes = shapes.collect();
        let effects = self.effects.iter().map(|(e, own)| {
            let e = Effect {
                id: id(),
                ..e.clone()
            };
            (e, own.clone())
        });
        let effects = effects.collect();
        let animators = self.animators.iter().map(|(a, own)| {
            let mut a = a.clone();
            let mut new = PropGroup::default();
            let ids = std::iter::once(&mut a.id).chain(a.selectors.iter_mut().map(|s| &mut s.id));
            for to in ids {
                let from = std::mem::replace(to, id());
                if let Some(g) = own.0.get(&from.0.to_string()) {
                    new.0.insert(to.0.to_string(), g.clone());
                }
            }
            (a, new)
        });
        DrawClip {
            animators: animators.collect(),
            effects,
            shapes,
            masks,
        }
    }
}

/// The properties of a mask or a shape alone.
fn own_props(l: &Layer, all: &str, id: Id) -> PropGroup {
    match l.props.0.get(all) {
        Some(PropNode::Group(g)) => match g.0.get(&id.0.to_string()) {
            Some(PropNode::Group(own)) => own.clone(),
            _ => PropGroup::default(),
        },
        _ => PropGroup::default(),
    }
}

/// The properties of a shape and of all in it, a group for each by its id.
fn tree_props(l: &Layer, s: &Shape) -> PropGroup {
    let mut out = PropGroup::default();
    for s in s.walk() {
        let own = own_props(l, props::SHAPES, s.id);
        out.0.insert(s.id.0.to_string(), PropNode::Group(own));
    }
    out
}

/// The same shape with new ids throughout; `new` gets the properties under them.
fn renumber(s: &Shape, own: &PropGroup, id: &mut impl FnMut() -> Id, new: &mut PropGroup) -> Shape {
    let mut out = s.clone();
    out.id = id();
    if let Some(g) = own.0.get(&s.id.0.to_string()) {
        new.0.insert(out.id.0.to_string(), g.clone());
    }
    if let ShapeKind::Group { items } = &s.kind {
        let items = items.iter().map(|s| renumber(s, own, id, new)).collect();
        out.kind = ShapeKind::Group { items };
    }
    out
}

/// What is chosen in a layer, to be pasted later.
pub fn copy(l: &Layer, items: &BTreeSet<Item>) -> DrawClip {
    let mut clip = DrawClip::default();
    for item in tops(l, items) {
        let one = DrawClip::of(l, item);
        clip.masks.extend(one.masks);
        clip.shapes.extend(one.shapes);
        clip.effects.extend(one.effects);
        clip.animators.extend(one.animators);
    }
    clip
}

/// Commands, and the masks, shapes, effects and animators they add.
pub type Added = (Vec<Command>, Vec<Item>);

/// Puts what it is given into a layer, with new ids and names that are not taken.
struct Inserter<'a> {
    at: LayerRef,
    l: &'a Layer,
    next: u64,
    names: BTreeSet<String>,
    out: Added,
}

impl Inserter<'_> {
    fn new<'a>(p: &Project, at: LayerRef, l: &'a Layer) -> Inserter<'a> {
        let shapes = l.shapes.iter().flat_map(Shape::walk);
        let names = l.masks.iter().map(|m| m.name.clone());
        let names = names.chain(l.effects.iter().map(|e| e.name.clone()));
        let names = names.chain(l.animators.iter().map(|a| a.name.clone()));
        Inserter {
            at,
            l,
            next: p.peek_id().0,
            names: names.chain(shapes.map(|s| s.name.clone())).collect(),
            out: Added::default(),
        }
    }

    fn name(&mut self, name: &str) -> String {
        let name = free_name(name, &self.names);
        self.names.insert(name.clone());
        name
    }

    fn put(
        &mut self,
        clip: &DrawClip,
        mask_at: usize,
        shape_at: (Option<Id>, usize),
        effect_at: usize,
        animator_at: usize,
    ) {
        let at = self.at;
        let DrawClip {
            masks,
            shapes,
            effects,
            animators,
        } = clip.fresh(&mut self.next);
        // Only texts have letters to move.
        let text = matches!(self.l.kind, LayerKind::Text { .. });
        for (n, (mut animator, props)) in animators.into_iter().enumerate().filter(|_| text) {
            if !animator.name.is_empty() {
                animator.name = self.name(&animator.name);
            }
            self.out.1.push(Item::Animator(animator.id));
            self.out.0.push(Command::AddAnimator {
                at,
                index: animator_at + n,
                animator,
                props,
            });
        }
        for (n, (mut effect, props)) in effects.into_iter().enumerate() {
            // Without a name of its own it is called what its kind is called.
            if !effect.name.is_empty() {
                effect.name = self.name(&effect.name);
            }
            self.out.1.push(Item::Effect(effect.id));
            self.out.0.push(Command::AddEffect {
                at,
                index: effect_at + n,
                effect,
                props,
            });
        }
        for (n, (mut mask, props)) in masks.into_iter().enumerate() {
            mask.name = self.name(&mask.name);
            // It could not be placed otherwise.
            mask.locked = false;
            self.out.1.push(Item::Mask(mask.id));
            self.out.0.push(Command::AddMask {
                at,
                index: mask_at + n,
                mask,
                props,
            });
        }
        // Only shape layers have shapes.
        if self.l.kind != LayerKind::Shape {
            return;
        }
        let (parent, first) = shape_at;
        for (n, (mut shape, props)) in shapes.into_iter().enumerate() {
            shape.name = self.name(&shape.name);
            self.out.1.push(Item::Shape(shape.id));
            self.out.0.push(Command::AddShape {
                at,
                parent,
                index: first + n,
                shape,
                props,
            });
        }
    }
}

/// Put copied masks after the last chosen one, or after all, and copied shapes above the
/// topmost chosen one, or on top of all. Effects go after the last chosen one, or after all.
pub fn paste(
    p: &Project,
    at: LayerRef,
    l: &Layer,
    clip: &DrawClip,
    chosen: &BTreeSet<Item>,
) -> Added {
    let c = p.comp(at.comp);
    let there = |id| c.is_some_and(|c| c.layers.contains_key(&id));
    let clip = &clip.clone().naming(there);
    let chosen = tops(l, chosen);
    let after = l
        .masks
        .iter()
        .rposition(|m| chosen.contains(&Item::Mask(m.id)));
    let above = chosen.iter().find_map(|i| match i {
        Item::Shape(id) => place(l, *id),
        Item::Mask(_) | Item::Effect(_) | Item::Animator(_) => None,
    });
    let last = l
        .effects
        .iter()
        .rposition(|e| chosen.contains(&Item::Effect(e.id)));
    let animator = l
        .animators
        .iter()
        .rposition(|a| a.ids().any(|id| chosen.contains(&Item::Animator(id))));
    let mut to = Inserter::new(p, at, l);
    to.put(
        clip,
        after.map_or(l.masks.len(), |i| i + 1),
        above.unwrap_or((None, 0)),
        last.map_or(l.effects.len(), |i| i + 1),
        animator.map_or(l.animators.len(), |i| i + 1),
    );
    to.out
}

/// A copy of each: masks and effects right after it, as they work in turn, and shapes right
/// above it.
pub fn duplicate(p: &Project, at: LayerRef, l: &Layer, items: &BTreeSet<Item>) -> Added {
    let mut to = Inserter::new(p, at, l);
    // From the end, so that the places of the others stay what they are.
    for item in tops(l, items).into_iter().rev() {
        let clip = DrawClip::of(l, item);
        match item {
            Item::Mask(id) => {
                let i = l.masks.iter().position(|m| m.id == id).unwrap_or(0);
                to.put(&clip, i + 1, (None, 0), 0, 0);
            }
            Item::Shape(id) => {
                let i = place(l, id).unwrap_or((None, 0));
                to.put(&clip, 0, i, 0, 0);
            }
            Item::Effect(id) => {
                let i = l.effects.iter().position(|e| e.id == id).unwrap_or(0);
                to.put(&clip, 0, (None, 0), i + 1, 0);
            }
            Item::Animator(id) => {
                // A selector alone stays the only one of its kind.
                let i = l.animators.iter().position(|a| a.id == id);
                if let Some(i) = i {
                    to.put(&clip, 0, (None, 0), 0, i + 1);
                }
            }
        }
    }
    to.out.1.reverse();
    to.out
}

/// Put the chosen shapes into a new group where the topmost of them is.
pub fn group(
    p: &Project,
    at: LayerRef,
    l: &Layer,
    items: &BTreeSet<Item>,
    name: String,
) -> Option<(Vec<Command>, Item)> {
    let shapes = tops(l, items).into_iter().filter_map(|i| match i {
        Item::Shape(id) => Some(id),
        Item::Mask(_) | Item::Effect(_) | Item::Animator(_) => None,
    });
    let shapes: Vec<Id> = shapes.collect();
    let (parent, index) = place(l, *shapes.first()?)?;
    let kind = ShapeKind::Group {
        items: Default::default(),
    };
    let id = p.peek_id();
    let mut own = PropGroup::default();
    own.0
        .insert(id.0.to_string(), PropNode::Group(kind.props()));
    let mut out = vec![Command::AddShape {
        at,
        parent,
        index,
        shape: Shape::new(id, name, kind),
        props: own,
    }];
    for (index, shape) in shapes.into_iter().enumerate() {
        out.push(Command::MoveShape {
            at,
            shape,
            parent: Some(id),
            index,
        });
    }
    Some((out, Item::Shape(id)))
}

/// Take the shapes of the chosen groups out of them, to where the groups were. The transforms
/// of the groups go with the groups.
pub fn ungroup(at: LayerRef, l: &Layer, items: &BTreeSet<Item>) -> Added {
    let mut out = Added::default();
    // From the end, as in `duplicate`.
    for item in tops(l, items).into_iter().rev() {
        let Item::Shape(id) = item else { continue };
        let inner = find(&l.shapes, id).and_then(Shape::items);
        let (Some(inner), Some((parent, index))) = (inner, place(l, id)) else {
            continue;
        };
        for s in inner.iter().rev() {
            out.0.push(Command::MoveShape {
                at,
                shape: s.id,
                parent,
                index,
            });
            out.1.push(Item::Shape(s.id));
        }
        out.0.push(Command::RemoveShape { at, shape: id });
    }
    out.1.reverse();
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::project::{CompSettings, MotionBlur};
    use mish_core::value::BezierPath;
    use mish_core::{Doc, FrameRate, Keyframe, Property, Time, Value};

    const AT: LayerRef = LayerRef {
        comp: Id(1),
        layer: Id(2),
    };

    fn shape(id: u64, kind: ShapeKind) -> Shape {
        Shape::new(Id(id), format!("Shape {id}"), kind)
    }

    /// Masks 10, 11 and 12; shapes 20 { 21, 22 { 23 }, 24 }, 30, 31.
    fn project() -> Project {
        let mut p = Project::new();
        let mut l = Layer::new("L", LayerKind::Shape, Time::ZERO, Time(1000));
        for id in 10..13 {
            l.masks.push_back(Mask::new(Id(id), format!("Mask {id}")));
        }
        let group = |items: Vec<Shape>| ShapeKind::Group {
            items: items.into_iter().collect(),
        };
        let inner = shape(22, group(vec![shape(23, ShapeKind::Path)]));
        let outer = vec![
            shape(21, ShapeKind::Ellipse),
            inner,
            shape(24, ShapeKind::Rectangle),
        ];
        l.shapes = [
            shape(20, group(outer)),
            shape(30, ShapeKind::Ellipse),
            shape(31, ShapeKind::Ellipse),
        ]
        .into_iter()
        .collect();
        for s in l
            .shapes
            .iter()
            .flat_map(Shape::walk)
            .cloned()
            .collect::<Vec<_>>()
        {
            for (n, prop) in s.kind.defaults() {
                l.props.insert(&Shape::prop(s.id, n), prop);
            }
        }
        for id in 10..13 {
            for (n, prop) in Mask::defaults() {
                l.props.insert(&Mask::prop(Id(id), n), prop);
            }
        }
        let commands = [
            Command::AddComp {
                id: AT.comp,
                name: "C".into(),
                parent: None,
                settings: CompSettings {
                    width: 100,
                    height: 100,
                    pixel_aspect: [1, 1],
                    frame_rate: FrameRate::FPS_25,
                    duration: Time(1000),
                    start_time: Time::ZERO,
                    background: [0.0; 3],
                    motion_blur: MotionBlur::default(),
                },
            },
            Command::AddLayer {
                comp: AT.comp,
                id: AT.layer,
                index: 0,
                layer: Box::new(l),
            },
        ];
        for c in commands {
            c.apply(&mut p).expect("setup");
        }
        p
    }

    fn layer(p: &Project) -> &Layer {
        &p.comp(AT.comp).expect("comp").layers[&AT.layer]
    }

    /// The layer after `commands`.
    fn after(p: &Project, commands: Vec<Command>) -> Project {
        let mut p = p.clone();
        for c in commands {
            c.apply(&mut p).unwrap_or_else(|e| panic!("{c:?}: {e}"));
        }
        p
    }

    fn masks(l: &Layer) -> Vec<u64> {
        l.masks.iter().map(|m| m.id.0).collect()
    }

    /// Shapes as text: groups with what is in them.
    fn tree(l: &Layer) -> String {
        fn one(s: &Shape) -> String {
            match s.items() {
                Some(inner) => {
                    let inner: Vec<String> = inner.iter().map(one).collect();
                    format!("{}({})", s.id.0, inner.join(" "))
                }
                None => s.id.0.to_string(),
            }
        }
        l.shapes.iter().map(one).collect::<Vec<_>>().join(" ")
    }

    fn set(shapes: &[u64]) -> BTreeSet<Item> {
        shapes.iter().map(|id| Item::Shape(Id(*id))).collect()
    }

    fn mask_set(masks: &[u64]) -> BTreeSet<Item> {
        masks.iter().map(|id| Item::Mask(Id(*id))).collect()
    }

    #[test]
    fn properties_know_whose_they_are() {
        let p = project();
        for (path, _) in layer(&p).props.walk() {
            match Item::of(&path) {
                Some(i) => {
                    assert_eq!(i.prop(&path[2]), path);
                    assert!(name(layer(&p), i).is_some());
                }
                None => assert_eq!(path[0], props::TRANSFORM),
            }
        }
        assert_eq!(parents(layer(&p), Id(23)), [Id(20), Id(22)]);
        assert_eq!(place(layer(&p), Id(24)), Some((Some(Id(20)), 2)));
        assert_eq!(place(layer(&p), Id(31)), Some((None, 2)));
        assert_eq!(place(layer(&p), Id(99)), None);
    }

    #[test]
    fn a_group_takes_its_shapes_along() {
        let p = project();
        let l = layer(&p);
        assert_eq!(
            tops(l, &set(&[23, 20, 31])),
            [20, 31].map(|i| Item::Shape(Id(i)))
        );
        let q = after(&p, remove(AT, l, &set(&[23, 20, 31])));
        assert_eq!(tree(layer(&q)), "30");
        let mut both = set(&[23]);
        both.extend(mask_set(&[11]));
        let q = after(&p, remove(AT, l, &both));
        assert_eq!(masks(layer(&q)), [10, 12]);
        assert_eq!(tree(layer(&q)), "20(21 22() 24) 30 31");
    }

    #[test]
    fn locked_masks_stay_as_they_are() {
        let p = project();
        let lock = Command::SetMask {
            at: AT,
            mask: Mask {
                locked: true,
                ..mask(layer(&p), Id(11)).expect("mask").clone()
            },
        };
        let p = after(&p, vec![lock]);
        let all = mask_set(&[10, 11]);
        assert_eq!(remove(AT, layer(&p), &all).len(), 1);
        assert!(shift(AT, layer(&p), &mask_set(&[11]), Shift::Up).is_empty());
    }

    #[test]
    fn items_move_in_their_lists() {
        let p = project();
        let l = layer(&p);
        let moved = |items: BTreeSet<Item>, how| after(&p, shift(AT, l, &items, how));
        for (chosen, how, wanted) in [
            (&[12][..], Shift::Up, [10, 12, 11]),
            (&[10], Shift::Up, [10, 11, 12]),
            (&[11, 12], Shift::Up, [11, 12, 10]),
            (&[10, 11], Shift::Down, [12, 10, 11]),
            (&[10, 12], Shift::Bottom, [11, 10, 12]),
            (&[12], Shift::Top, [12, 10, 11]),
        ] {
            let q = moved(mask_set(chosen), how);
            assert_eq!(masks(layer(&q)), wanted, "{chosen:?} {how:?}");
        }
        let q = moved(set(&[24, 30]), Shift::Up);
        assert_eq!(tree(layer(&q)), "30 20(21 24 22(23)) 31");
        assert!(shift(AT, l, &set(&[20]), Shift::Up).is_empty(), "on top");
    }

    #[test]
    fn shapes_are_dropped_between_others_and_into_groups() {
        let p = project();
        let l = layer(&p);
        let to = |items: &[u64], parent: Option<u64>, index| {
            let c = move_into(AT, l, &set(items), parent.map(Id), index);
            tree(layer(&after(&p, c)))
        };
        assert_eq!(to(&[31], None, 0), "31 20(21 22(23) 24) 30");
        assert_eq!(to(&[30, 31], Some(22), 1), "20(21 22(23 30 31) 24)");
        assert_eq!(to(&[21, 24], None, 3), "20(22(23)) 30 31 21 24");
        assert_eq!(to(&[21, 24], Some(20), 1), "20(21 24 22(23)) 30 31");
        // To where it is, and into itself.
        for (items, parent, index) in [(20, None, 0), (20, None, 1), (20, Some(Id(22)), 0)] {
            assert!(move_into(AT, l, &set(&[items]), parent, index).is_empty());
        }
        let order = |items: &[u64], index| {
            masks(layer(&after(
                &p,
                move_masks(AT, l, &mask_set(items), index),
            )))
        };
        assert_eq!(order(&[10], 3), [11, 12, 10]);
        assert_eq!(order(&[10, 12], 2), [11, 10, 12]);
        assert_eq!(order(&[11], 1), [10, 11, 12]);
    }

    #[test]
    fn copies_have_their_own_ids_names_and_keyframes() {
        let mut p = project();
        let path = Shape::prop(Id(23), props::PATH);
        let key = Keyframe::linear(Time(7), Value::Path(BezierPath::default()), 1);
        p = after(
            &p,
            vec![Command::SetKey {
                at: AT,
                path: path.clone(),
                key,
            }],
        );
        let first = p.peek_id().0;
        let (commands, new) = duplicate(&p, AT, layer(&p), &set(&[22, 30]));
        let q = after(&p, commands);
        let l = layer(&q);
        // 30 first, as it is lower.
        let [a, b, c] = [first, first + 1, first + 2];
        assert_eq!(tree(l), format!("20(21 {b}({c}) 22(23) 24) {a} 30 31"));
        assert_eq!(new, [b, a].map(|i| Item::Shape(Id(i))));
        assert_eq!(name(l, Item::Shape(Id(b))), Some("Shape 25"));
        let keys = |id| {
            l.props
                .get(&Shape::prop(Id(id), props::PATH))
                .map(|p| p.keys.len())
        };
        assert_eq!([keys(23), keys(c)], [Some(1); 2]);

        let clip = copy(l, &mask_set(&[10, 11]));
        assert_eq!(clip.names().collect::<Vec<_>>(), ["Mask 10", "Mask 11"]);
        let (commands, new) = paste(&q, AT, l, &clip, &mask_set(&[11]));
        let q = after(&q, commands);
        let ids: Vec<u64> = new.iter().map(|i| i.id().0).collect();
        assert_eq!(masks(layer(&q)), [10, 11, ids[0], ids[1], 12]);
        assert_eq!(name(layer(&q), new[0]), Some("Mask 13"));
    }

    #[test]
    fn shapes_only_go_into_shape_layers() {
        let p = project();
        let mut clip = copy(layer(&p), &set(&[30]));
        clip.masks = copy(layer(&p), &mask_set(&[10])).masks;
        let other = Layer::new("n", LayerKind::Null, Time::ZERO, Time(1));
        let (commands, new) = paste(&p, AT, &other, &clip, &BTreeSet::new());
        assert_eq!((commands.len(), new.len()), (1, 1), "the mask alone");
    }

    #[test]
    fn groups_are_made_and_taken_apart() {
        let p = project();
        let new = p.peek_id().0;
        let (commands, item) =
            group(&p, AT, layer(&p), &set(&[24, 31]), "G".into()).expect("a group");
        assert_eq!(item, Item::Shape(Id(new)));
        let q = after(&p, commands);
        assert_eq!(tree(layer(&q)), format!("20(21 22(23) {new}(24 31)) 30"));
        let (commands, out) = ungroup(AT, layer(&q), &[item, Item::Shape(Id(30))].into());
        assert_eq!(out, [24, 31].map(|i| Item::Shape(Id(i))));
        let q = after(&q, commands);
        assert_eq!(tree(layer(&q)), "20(21 22(23) 24 31) 30");
        assert!(group(&p, AT, layer(&p), &mask_set(&[10]), "G".into()).is_none());
    }

    /// The layer an effect names is another one, or none, where the effect is pasted.
    #[test]
    fn a_pasted_effect_names_no_layer_that_is_not_there() {
        let p = project();
        let named = |to| {
            let mut l = layer(&p).clone();
            l.effects.push_back(Effect::new(Id(50), "layer_control"));
            let prop = mish_core::Property::new(Value::Layer(Some(Id(to))));
            l.props.insert(&Effect::prop(Id(50), "layer"), prop);
            let clip = copy(&l, &[Item::Effect(Id(50))].into());
            let (commands, new) = paste(&p, AT, layer(&p), &clip, &BTreeSet::new());
            let q = after(&p, commands);
            let Some(Item::Effect(id)) = new.first() else {
                panic!("an effect");
            };
            let prop = layer(&q).props.get(&Effect::prop(*id, "layer"));
            prop.expect("its layer").value.clone()
        };
        assert_eq!(named(AT.layer.0), Value::Layer(Some(AT.layer)));
        assert_eq!(named(77), Value::Layer(None));
    }

    /// A text with two animators, 10 with a range 11 and a wiggle 12, and 20 with a range 21.
    fn text() -> Doc {
        use mish_core::animator::SelectorKind;
        let mut l = Layer::text("t", "abc", "f", 40.0, Time::ZERO, Time(1000));
        let mut a = Animator::new(Id(10), Id(11));
        a.name = "Rise".into();
        a.selectors
            .push(Selector::new(Id(12), SelectorKind::WIGGLE));
        l.animators.push_back(a);
        l.animators.push_back(Animator::new(Id(20), Id(21)));
        for (id, name) in [
            (10, props::ROTATION_Z),
            (11, props::START),
            (12, props::SEED),
        ] {
            let mut prop = Property::new(Value::Scalar(id as f64));
            prop.set_key(Keyframe::linear(Time(5), Value::Scalar(1.0), 1));
            l.props.insert(&Animator::prop(Id(id), name), prop);
        }
        doc_with(l)
    }

    /// The composition of the others with this layer instead of theirs.
    fn doc_with(l: Layer) -> Doc {
        let mut doc = Doc::new(project());
        doc.apply(Command::RemoveLayer { at: AT }).expect("setup");
        doc.apply(Command::AddLayer {
            comp: AT.comp,
            id: AT.layer,
            index: 0,
            layer: Box::new(l),
        })
        .expect("setup");
        doc
    }

    fn layer_of(doc: &Doc) -> Layer {
        layer(doc.project()).clone()
    }

    fn all_of(items: &[u64]) -> BTreeSet<Item> {
        items.iter().map(|i| Item::Animator(Id(*i))).collect()
    }

    fn run(doc: &mut Doc, commands: Vec<Command>) -> Layer {
        for c in commands {
            doc.apply(c).expect("applies");
        }
        layer_of(doc)
    }

    #[test]
    fn animators_go_with_their_selectors() {
        let mut doc = text();
        let l = layer_of(&doc);
        assert_eq!(
            tops(&l, &all_of(&[10, 11, 21])),
            [10, 21].map(|i| Item::Animator(Id(i)))
        );
        // Two selectors of one animator are taken out in one go; their keyframes go too.
        let gone = remove(AT, &l, &all_of(&[11, 12]));
        assert_eq!(gone.len(), 1);
        let l = run(&mut doc, gone);
        assert!(l.animators[0].selectors.is_empty());
        assert!(l.props.get(&Animator::prop(Id(11), props::START)).is_none());
        assert!(
            l.props
                .get(&Animator::prop(Id(10), props::ROTATION_Z))
                .is_some()
        );
        doc.undo();
        // A copy has ids and a name of its own, and all the keyframes.
        let l = layer_of(&doc);
        let clip = copy(&l, &all_of(&[10, 12]));
        let (commands, new) = paste(doc.project(), AT, &l, &clip, &all_of(&[11]));
        let l = run(&mut doc, commands);
        let ids: Vec<u64> = l.animators.iter().map(|a| a.id.0).collect();
        assert_eq!((ids[0], ids[2], l.animators.len()), (10, 20, 3));
        assert_eq!(new, [Item::Animator(l.animators[1].id)]);
        assert_eq!(l.animators[1].name, "Rise 2");
        let seed = l.animators[1].selectors[1].id;
        assert_ne!(seed, Id(12));
        let prop = l
            .props
            .get(&Animator::prop(seed, props::SEED))
            .expect("copied");
        assert_eq!((prop.keys.len(), &prop.value), (1, &Value::Scalar(12.0)));
        doc.undo();
        let l = layer_of(&doc);
        let (commands, _) = duplicate(doc.project(), AT, &l, &all_of(&[20]));
        assert_eq!(run(&mut doc, commands).animators.len(), 3);
        doc.undo();
        // Other layers have nothing to animate.
        let null = Layer::new("n", LayerKind::Null, Time::ZERO, Time(1));
        assert!(
            paste(doc.project(), AT, &null, &clip, &BTreeSet::new())
                .0
                .is_empty()
        );
    }

    #[test]
    fn animators_and_selectors_change_places_and_names() {
        let mut doc = text();
        let l = layer_of(&doc);
        let l = {
            let moves = shift(AT, &l, &all_of(&[12, 20]), Shift::Up);
            run(&mut doc, moves)
        };
        let order: Vec<u64> = l
            .animators
            .iter()
            .flat_map(|a| a.ids().map(|i| i.0))
            .collect();
        assert_eq!(order, [20, 21, 10, 12, 11]);
        let l = {
            let moves = move_animators(AT, &l, &all_of(&[20]), 2);
            run(&mut doc, moves)
        };
        assert_eq!(l.animators[1].id, Id(20));
        let mut names = |item: u64, to: &str| {
            let l = layer_of(&doc);
            let c = rename(AT, &l, Item::Animator(Id(item)), to).expect("a command");
            let l = run(&mut doc, vec![c]);
            name(&l, Item::Animator(Id(item))).map(str::to_owned)
        };
        assert_eq!(names(12, "Shake").as_deref(), Some("Shake"));
        assert_eq!(names(20, "Fall").as_deref(), Some("Fall"));
        assert!(rename(AT, &l, Item::Animator(Id(99)), "x").is_none());
    }
}
