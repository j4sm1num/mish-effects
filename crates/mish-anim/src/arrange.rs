// SPDX-License-Identifier: GPL-3.0-only
//! Copying layers and keyframes, and changing the order of layers, as commands.

use crate::time::{comp_time, layer_time};
use mish_core::layer::{Switch, TrackMatte};
use mish_core::property::Property;
use mish_core::validate::MAX_NAME;
use mish_core::{
    CmdError, Command, Comp, Id, Keyframe, Layer, LayerRef, Project, Time, Value, ValueKind,
};
use std::collections::{BTreeMap, BTreeSet};

/// Commands, and the ids of the layers they add, top first.
pub type Added = (Vec<Command>, Vec<Id>);

/// Layers taken out of a composition, top first.
#[derive(Clone, Debug, PartialEq)]
pub struct LayerClip {
    from: Id,
    layers: Vec<(Id, Layer)>,
}

impl LayerClip {
    pub fn is_empty(&self) -> bool {
        self.layers.is_empty()
    }

    /// The names of the layers, top first.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.layers.iter().map(|(_, l)| l.name.as_str())
    }
}

pub fn copy_layers(comp_id: Id, comp: &Comp, wanted: &BTreeSet<Id>) -> LayerClip {
    LayerClip {
        from: comp_id,
        layers: comp
            .layers_in_order()
            .filter(|(id, _)| wanted.contains(id))
            .map(|(id, l)| (id, l.clone()))
            .collect(),
    }
}

/// Put copied layers into a composition as one block whose top layer is at `index`, at the
/// times they had.
///
/// Among themselves they keep their parents, mattes and other references. Those to layers
/// that were not copied stay when the layers come back to the composition they are from, and
/// are dropped in another one. A name that is taken gets the next free number.
pub fn paste_layers(
    p: &Project,
    comp: Id,
    clip: &LayerClip,
    index: usize,
) -> Result<Added, CmdError> {
    insert(p, comp, clip, |n| index + n)
}

/// A copy right above each of the layers.
pub fn duplicate_layers(p: &Project, comp: Id, wanted: &BTreeSet<Id>) -> Result<Added, CmdError> {
    let c = p.comp(comp).ok_or(CmdError::NotComp(comp))?;
    let clip = copy_layers(comp, c, wanted);
    let places: Vec<usize> = (0..c.order.len())
        .filter(|i| wanted.contains(&c.order[*i]))
        .collect();
    // The copies added so far are all above this layer.
    insert(p, comp, &clip, |n| places[n] + n)
}

fn insert(
    p: &Project,
    comp: Id,
    clip: &LayerClip,
    index: impl Fn(usize) -> usize,
) -> Result<Added, CmdError> {
    let c = p.comp(comp).ok_or(CmdError::NotComp(comp))?;
    let first = p.peek_id().0;
    let new: BTreeMap<Id, Id> = (first..)
        .zip(&clip.layers)
        .map(|(n, (id, _))| (*id, Id(n)))
        .collect();
    // What a reference may point to before the copies exist.
    let there = |id: &Id| clip.from == comp && !new.contains_key(id) && c.layers.contains_key(id);
    let mut names: BTreeSet<String> = c.layers.values().map(|l| l.name.clone()).collect();
    let (mut add, mut link) = (Vec::new(), Vec::new());
    for (n, (id, old)) in clip.layers.iter().enumerate() {
        let id = new[id];
        let at = LayerRef { comp, layer: id };
        let mut l = old.clone();
        l.name = free_name(&old.name, &names);
        names.insert(l.name.clone());
        l.parent = old.parent.filter(there);
        l.track_matte = old.track_matte.filter(|m| there(&m.layer));
        // A locked copy could not be linked: it is locked at the end.
        l.switches.lock = false;
        for (path, prop) in old.props.walk() {
            if prop.kind != ValueKind::Layer {
                continue;
            }
            if let Some(slot) = l.props.get_mut(&path) {
                *slot = pointing(prop, |x| there(&x).then_some(x));
            }
            let linked = pointing(prop, |x| {
                new.get(&x).copied().or_else(|| there(&x).then_some(x))
            });
            if Some(&linked) != l.props.get(&path) {
                link.push(Command::SetProperty {
                    at,
                    path,
                    prop: linked,
                });
            }
        }
        if let Some(parent) = old.parent.and_then(|x| new.get(&x)) {
            link.push(Command::SetParent {
                at,
                parent: Some(*parent),
            });
        }
        if let Some(m) = old.track_matte
            && let Some(layer) = new.get(&m.layer)
        {
            link.push(Command::SetTrackMatte {
                at,
                matte: Some(TrackMatte { layer: *layer, ..m }),
            });
        }
        if old.switches.lock {
            link.push(Command::SetSwitch {
                at,
                switch: Switch::Lock,
                on: true,
            });
        }
        add.push(Command::AddLayer {
            comp,
            id,
            index: index(n),
            layer: Box::new(l),
        });
    }
    // Links after all layers, and locks after the links of the same layer.
    add.extend(link);
    Ok((add, clip.layers.iter().map(|(id, _)| new[id]).collect()))
}

/// A layer property with every layer it names replaced.
pub(crate) fn pointing(prop: &Property, to: impl Fn(Id) -> Option<Id>) -> Property {
    let map = |v: &Value| match v {
        Value::Layer(id) => Value::Layer(id.and_then(&to)),
        other => other.clone(),
    };
    let mut out = prop.clone();
    out.value = map(&prop.value);
    for k in out.keys.iter_mut() {
        k.value = map(&k.value);
    }
    out
}

/// `name`, or with the next number that nobody has: "Title", "Title 2", "Title 3".
pub(crate) fn free_name(name: &str, taken: &BTreeSet<String>) -> String {
    if !taken.contains(name) {
        return name.to_owned();
    }
    let stem = name.trim_end_matches(|c: char| c.is_ascii_digit());
    let (stem, from) = match name[stem.len()..].parse::<u64>() {
        Ok(n) if stem.ends_with(' ') && n < u64::MAX => (stem.trim_end(), n + 1),
        _ => (name, 2),
    };
    (from..)
        .map(|n| format!("{stem} {n}"))
        .find(|n| !taken.contains(n))
        .filter(|n| n.len() <= MAX_NAME)
        .unwrap_or_else(|| name.to_owned())
}

/// Move layers together to where the layer number `gap` is now: 0 puts them on top, the
/// number of layers under all others. They keep their order; locked ones stay.
pub fn reorder_layers(comp_id: Id, comp: &Comp, wanted: &BTreeSet<Id>, gap: usize) -> Vec<Command> {
    let moves = |id: &Id| movable(comp, wanted, id);
    let mut now: Vec<Id> = comp.order.iter().copied().collect();
    let below = now.iter().skip(gap).find(|id| !moves(id)).copied();
    let mut out = Vec::new();
    for id in now.clone().into_iter().filter(|id| moves(id)) {
        let from = now.iter().position(|x| *x == id).unwrap_or(0);
        now.remove(from);
        let to = below
            .and_then(|b| now.iter().position(|x| *x == b))
            .unwrap_or(now.len());
        now.insert(to, id);
        if to != from {
            out.push(moved(comp_id, id, to));
        }
    }
    // Several that go one by one to where they are.
    if now.iter().eq(&comp.order) {
        out.clear();
    }
    out
}

/// Move each of the layers one place up or down; those already at the end stay in order.
pub fn shift_layers(comp_id: Id, comp: &Comp, wanted: &BTreeSet<Id>, down: bool) -> Vec<Command> {
    let mut now: Vec<Id> = comp.order.iter().copied().collect();
    let n = now.len();
    let places: Vec<usize> = if down {
        (0..n).rev().collect()
    } else {
        (0..n).collect()
    };
    let mut out = Vec::new();
    for i in places {
        let to = if down { i + 1 } else { i.wrapping_sub(1) };
        // Next to the end, or to one that could not move either.
        if to >= n || !movable(comp, wanted, &now[i]) || movable(comp, wanted, &now[to]) {
            continue;
        }
        out.push(moved(comp_id, now[i], to));
        now.swap(i, to);
    }
    out
}

fn movable(comp: &Comp, wanted: &BTreeSet<Id>, id: &Id) -> bool {
    wanted.contains(id) && comp.layers.get(id).is_some_and(|l| !l.switches.lock)
}

fn moved(comp: Id, layer: Id, index: usize) -> Command {
    Command::MoveLayer {
        at: LayerRef { comp, layer },
        index,
    }
}

/// A keyframe by its place: layer, property path and time in the layer.
pub type KeyPlace = (Id, Vec<String>, Time);

/// Keyframes taken out of a composition.
#[derive(Clone, Debug, PartialEq)]
pub struct KeyClip {
    /// The layers they are from, top first.
    layers: Vec<Id>,
    keys: Vec<CopiedKey>,
}

#[derive(Clone, Debug, PartialEq)]
struct CopiedKey {
    /// Number of its layer in `KeyClip::layers`.
    layer: usize,
    path: Vec<String>,
    /// Composition time after the first of the keys.
    after: Time,
    spatial: bool,
    key: Keyframe,
}

impl KeyClip {
    pub fn len(&self) -> usize {
        self.keys.len()
    }

    pub fn is_empty(&self) -> bool {
        self.keys.is_empty()
    }
}

pub fn copy_keys(comp: &Comp, places: impl IntoIterator<Item = KeyPlace>) -> KeyClip {
    let mut found = Vec::new();
    for (id, path, tau) in places {
        if let Some(l) = comp.layers.get(&id)
            && let Some(prop) = l.props.get(&path)
            && let Some(i) = prop.key_at(tau)
        {
            found.push((
                id,
                path,
                comp_time(l, tau),
                prop.spatial,
                prop.keys[i].clone(),
            ));
        }
    }
    let first = found.iter().map(|f| f.2).min().unwrap_or(Time::ZERO);
    let layers: Vec<Id> = comp
        .order
        .iter()
        .copied()
        .filter(|id| found.iter().any(|f| f.0 == *id))
        .collect();
    KeyClip {
        keys: found
            .into_iter()
            .filter_map(|(id, path, t, spatial, key)| {
                Some(CopiedKey {
                    layer: layers.iter().position(|x| *x == id)?,
                    path,
                    after: Time(t.0 - first.0),
                    spatial,
                    key,
                })
            })
            .collect(),
        layers,
    }
}

/// Put copied keyframes on the same properties of `targets` (top first), the first of them
/// at composition time `t`.
///
/// Keyframes of one layer go to every target. Those of several layers go to as many
/// targets, from the top down. Otherwise they return to the layers they are from. Locked
/// layers and properties of another kind are passed over. Also gives where the keyframes
/// are now.
pub fn paste_keys(
    comp_id: Id,
    comp: &Comp,
    clip: &KeyClip,
    targets: &[Id],
    t: Time,
) -> (Vec<Command>, Vec<KeyPlace>) {
    let pairs: Vec<(usize, Id)> = if clip.layers.len() == 1 && !targets.is_empty() {
        targets.iter().map(|id| (0, *id)).collect()
    } else if clip.layers.len() == targets.len() {
        targets.iter().copied().enumerate().collect()
    } else {
        clip.layers.iter().copied().enumerate().collect()
    };
    let (mut commands, mut places) = (Vec::new(), Vec::new());
    for (n, id) in pairs {
        let Some(l) = comp.layers.get(&id).filter(|l| !l.switches.lock) else {
            continue;
        };
        for k in clip.keys.iter().filter(|k| k.layer == n) {
            let fits = |p: &Property| p.kind == k.key.value.kind() && p.spatial == k.spatial;
            if !l.props.get(&k.path).is_some_and(fits) {
                continue;
            }
            let time = layer_time(l, Time(t.0.saturating_add(k.after.0)));
            commands.push(Command::SetKey {
                at: LayerRef {
                    comp: comp_id,
                    layer: id,
                },
                path: k.path.clone(),
                key: Keyframe {
                    time,
                    ..k.key.clone()
                },
            });
            places.push((id, k.path.clone(), time));
        }
    }
    (commands, places)
}
