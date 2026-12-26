// SPDX-License-Identifier: GPL-3.0-only
//! Model invariants. Commands check them on every change; loading checks the whole project.

use crate::Id;
use crate::animator::{Animator, MAX_ANIMATORS, MAX_SELECTORS};
use crate::command::CmdError;
use crate::drawing::{MAX_SHAPE_DEPTH, Mask};
use crate::effect::{MAX_EFFECTS, is_kind};
use crate::layer::{Layer, LayerKind, Marker, props};
use crate::project::{Comp, CompSettings, Footage, ItemKind, Project, ProjectSettings};
use crate::property::{Expression, MAX_EXPRESSION, MAX_PROP_DEPTH, PropNode, Property, path};
use crate::time::Time;
use crate::value::{Value, ValueKind};
use std::collections::{BTreeMap, BTreeSet};

/// Longest name of an item or a layer, in bytes.
pub const MAX_NAME: usize = 1024;

fn invalid(msg: impl Into<String>) -> CmdError {
    CmdError::Invalid(msg.into())
}

pub fn name(n: &str) -> Result<(), CmdError> {
    if n.len() > MAX_NAME || n.chars().any(char::is_control) {
        return Err(invalid("name is too long or has control characters"));
    }
    Ok(())
}

/// Times come from files: those that calculations could overflow with are refused.
fn times(t: impl IntoIterator<Item = Time>) -> Result<(), CmdError> {
    if t.into_iter()
        .any(|t| t > Time::MAX || t < Time(-Time::MAX.0))
    {
        return Err(invalid("time out of range"));
    }
    Ok(())
}

pub fn project_settings(s: &ProjectSettings) -> Result<(), CmdError> {
    if let Some(w) = &s.working_space {
        name(w)?;
    }
    Ok(())
}

pub fn comp_settings(s: &CompSettings) -> Result<(), CmdError> {
    if s.is_valid() {
        times([s.duration, s.start_time])
    } else {
        Err(invalid("composition settings out of range"))
    }
}

pub fn footage(f: &Footage) -> Result<(), CmdError> {
    if f.path.is_empty() || f.path.contains('\0') {
        return Err(invalid("footage path is empty"));
    }
    if f.loops == 0 || f.pixel_aspect.contains(&0) {
        return Err(invalid("footage loops and pixel aspect must be positive"));
    }
    if let Some([a, b]) = f.sequence
        && a > b
    {
        return Err(invalid("sequence range is reversed"));
    }
    if f.use_proxy
        && f.proxy
            .as_deref()
            .is_none_or(|p| p.is_empty() || p.contains('\0'))
    {
        return Err(invalid("proxy is on but has no file"));
    }
    if let Some(m) = &f.meta
        && (m.duration < Time::ZERO
            || m.width > crate::project::MAX_COMP_SIDE
            || m.height > crate::project::MAX_COMP_SIDE)
    {
        return Err(invalid("footage info out of range"));
    }
    times(f.meta.as_ref().map(|m| m.duration))
}

pub fn markers(m: &[Marker]) -> Result<(), CmdError> {
    for mk in m {
        if mk.duration < Time::ZERO {
            return Err(invalid("marker duration is negative"));
        }
        if mk.comment.len() > 64 * 1024 || mk.comment.contains('\0') {
            return Err(invalid("marker comment is too long or has a NUL character"));
        }
    }
    times(m.iter().flat_map(|m| [m.time, m.duration]))
}

pub fn expression(e: &Expression) -> Result<(), CmdError> {
    if e.text.len() > MAX_EXPRESSION {
        return Err(invalid("an expression is too long"));
    }
    Ok(())
}

pub fn property(prop: &Property) -> Result<(), CmdError> {
    if let Some(e) = &prop.expression {
        expression(e)?;
    }
    if prop.value.kind() != prop.kind || !prop.value.is_valid() {
        return Err(invalid(
            "property value does not match its kind or is not finite",
        ));
    }
    if prop.spatial && !matches!(prop.kind, ValueKind::Vec2 | ValueKind::Vec3) {
        return Err(invalid("only 2D and 3D properties can be spatial"));
    }
    for (i, k) in prop.keys.iter().enumerate() {
        if !k.is_valid(prop.kind, prop.spatial) {
            return Err(invalid(format!("keyframe at {} is invalid", k.time)));
        }
        if i > 0 && prop.keys[i - 1].time >= k.time {
            return Err(invalid("keyframes are not in time order"));
        }
    }
    times(prop.keys.iter().map(|k| k.time))
}

pub fn prop_depth(depth: usize) -> Result<(), CmdError> {
    if depth > MAX_PROP_DEPTH {
        return Err(invalid("properties are nested too deep"));
    }
    Ok(())
}

/// Check one layer of `comp` (which may be an edited copy of the composition `comp_id`).
pub fn layer(p: &Project, comp_id: Id, comp: &Comp, id: Id) -> Result<(), CmdError> {
    let l = comp.layers.get(&id).ok_or(CmdError::NoLayer(comp_id, id))?;
    name(&l.name)?;
    if l.in_point > l.out_point {
        return Err(invalid("in point is after out point"));
    }
    if !l.stretch.is_valid() {
        return Err(invalid("time stretch is out of range"));
    }
    times([l.in_point, l.out_point, l.start_time])?;
    markers(&l.markers.iter().cloned().collect::<Vec<_>>())?;
    // Parent: in this composition, and no loop through the parent chain.
    let mut cur = l.parent;
    let mut steps = 0usize;
    while let Some(par) = cur {
        if par == id || steps > comp.layers.len() {
            return Err(CmdError::Cycle);
        }
        cur = comp
            .layers
            .get(&par)
            .ok_or(CmdError::NoLayer(comp_id, par))?
            .parent;
        steps += 1;
    }
    // Track matte: another layer of this composition, and no loop through matte chains.
    let mut cur = l.track_matte.map(|m| m.layer);
    let mut steps = 0usize;
    while let Some(m) = cur {
        if m == id || steps > comp.layers.len() {
            return Err(CmdError::Cycle);
        }
        cur = comp
            .layers
            .get(&m)
            .ok_or(CmdError::NoLayer(comp_id, m))?
            .track_matte
            .map(|t| t.layer);
        steps += 1;
    }
    match &l.kind {
        LayerKind::Solid {
            color,
            width,
            height,
        } => {
            if !color.iter().all(|c| c.is_finite())
                || !(1..=crate::project::MAX_COMP_SIDE).contains(width)
                || !(1..=crate::project::MAX_COMP_SIDE).contains(height)
            {
                return Err(invalid("solid size or color out of range"));
            }
        }
        LayerKind::Footage { item } | LayerKind::Model { item } => match p.items.get(item) {
            Some(it) if matches!(it.kind, ItemKind::Footage(_)) => {}
            Some(_) => return Err(CmdError::NotFootage(*item)),
            None => return Err(CmdError::NoItem(*item)),
        },
        LayerKind::Comp { item } => {
            match p.items.get(item) {
                Some(it) if matches!(it.kind, ItemKind::Comp(_)) => {}
                Some(_) => return Err(CmdError::NotComp(*item)),
                None => return Err(CmdError::NoItem(*item)),
            }
            if *item == comp_id || p.comp_reaches(*item, comp_id) {
                return Err(CmdError::Cycle);
            }
        }
        LayerKind::Text { text, letters } => {
            if text.contains('\0') {
                return Err(invalid("text has a NUL character"));
            }
            letters.check(text).map_err(invalid)?;
        }
        LayerKind::Null | LayerKind::Shape | LayerKind::Camera { .. } | LayerKind::Light { .. } => {
        }
    }
    masks_and_shapes(l)?;
    effects(l)?;
    layer_props(comp_id, comp, l)
}

/// Masks, shapes and animators have ids and names of their own, and nothing else is among their
/// properties. One that is missing counts as its default.
fn masks_and_shapes(l: &Layer) -> Result<(), CmdError> {
    let mut known: BTreeMap<(&str, String), Vec<(&str, Property)>> = BTreeMap::new();
    let mut add = |all, id: Id, own| {
        if id == Id(0) || id == Id(u64::MAX) || known.insert((all, id.0.to_string()), own).is_some()
        {
            return Err(CmdError::IdInUse(id));
        }
        Ok(())
    };
    for m in &l.masks {
        name(&m.name)?;
        add(props::MASKS, m.id, Mask::defaults().into())?;
    }
    if !l.shapes.is_empty() && l.kind != LayerKind::Shape {
        return Err(invalid("shapes on a layer of another kind"));
    }
    for top in &l.shapes {
        if top.depth() > MAX_SHAPE_DEPTH {
            return Err(invalid("shapes are nested too deep"));
        }
        for s in top.walk() {
            name(&s.name)?;
            add(props::SHAPES, s.id, s.kind.defaults())?;
        }
    }
    if !l.animators.is_empty() && !matches!(l.kind, LayerKind::Text { .. }) {
        return Err(invalid("animators on a layer that is not a text"));
    }
    if l.text_path.is_some() && !matches!(l.kind, LayerKind::Text { .. }) {
        return Err(invalid("a path for a text on a layer without one"));
    }
    if l.animators.len() > MAX_ANIMATORS {
        return Err(invalid("too many animators on a text"));
    }
    for a in &l.animators {
        name(&a.name)?;
        add(props::ANIMATORS, a.id, Animator::defaults())?;
        if a.selectors.len() > MAX_SELECTORS {
            return Err(invalid("too many selectors in an animator"));
        }
        for s in &a.selectors {
            name(&s.name)?;
            add(props::ANIMATORS, s.id, s.kind.defaults())?;
        }
    }
    for all in [props::MASKS, props::SHAPES, props::ANIMATORS] {
        let group = match l.props.0.get(all) {
            None => continue,
            Some(PropNode::Group(g)) => g,
            Some(PropNode::Prop(_)) => return Err(invalid(format!("{all} is not a group"))),
        };
        for (id, node) in &group.0 {
            let (Some(own), PropNode::Group(g)) = (known.get(&(all, id.clone())), node) else {
                return Err(invalid(format!("{all}.{id} belongs to nothing")));
            };
            for (n, node) in &g.0 {
                let like = own.iter().find(|(o, _)| o == n).map(|(_, p)| p);
                let fits = match (like, node) {
                    (Some(a), PropNode::Prop(b)) => a.kind == b.kind && a.spatial == b.spatial,
                    _ => false,
                };
                if !fits {
                    return Err(invalid(format!("{all}.{id}.{n} does not fit there")));
                }
            }
        }
    }
    Ok(())
}

/// Effects have ids of their own, and nothing else is among their parameters. Which ones an
/// effect has is not known here: any that are properties will do.
fn effects(l: &Layer) -> Result<(), CmdError> {
    let all = props::EFFECTS;
    if l.effects.len() > MAX_EFFECTS {
        return Err(invalid("too many effects on a layer"));
    }
    let mut known = BTreeSet::new();
    for e in &l.effects {
        name(&e.name)?;
        if !is_kind(&e.kind) {
            return Err(invalid("an effect has no proper kind"));
        }
        if e.id == Id(0) || e.id == Id(u64::MAX) || !known.insert(e.id.0.to_string()) {
            return Err(CmdError::IdInUse(e.id));
        }
    }
    let group = match l.props.0.get(all) {
        None => return Ok(()),
        Some(PropNode::Group(g)) => g,
        Some(PropNode::Prop(_)) => return Err(invalid(format!("{all} is not a group"))),
    };
    for (id, node) in &group.0 {
        let (true, PropNode::Group(own)) = (known.contains(id), node) else {
            return Err(invalid(format!("{all}.{id} belongs to nothing")));
        };
        for (n, node) in &own.0 {
            if !is_kind(n) || !matches!(node, PropNode::Prop(_)) {
                return Err(invalid(format!("{all}.{id}.{n} does not fit there")));
            }
        }
    }
    Ok(())
}

fn layer_props(comp_id: Id, comp: &Comp, l: &Layer) -> Result<(), CmdError> {
    let t = |n: &str| path(&[props::TRANSFORM, n]);
    let joined = l.props.get(&t(props::POSITION));
    let split: Vec<_> = [props::POSITION_X, props::POSITION_Y, props::POSITION_Z]
        .iter()
        .map(|n| l.props.get(&t(n)))
        .collect();
    let ok = if l.position_separated {
        joined.is_none()
            && split
                .iter()
                .all(|p| p.is_some_and(|p| p.kind == ValueKind::Scalar && !p.spatial))
    } else {
        joined.is_some_and(|p| p.kind == ValueKind::Vec3 && p.spatial)
            && split.iter().all(Option::is_none)
    };
    if !ok {
        return Err(invalid(
            "position properties do not match the separate-dimensions flag",
        ));
    }
    if let Some(tr) = l.props.get(&path(&[props::TIME_REMAP]))
        && tr.kind != ValueKind::Scalar
    {
        return Err(invalid("time remap must be a scalar"));
    }
    if let Some(text) = l.props.get(&path(&[props::TEXT, props::SOURCE_TEXT]))
        && text.kind != ValueKind::Text
    {
        return Err(invalid("the text of a layer must be a text"));
    }
    prop_depth(l.props.depth())?;
    for (path, prop) in l.props.walk() {
        property(prop).map_err(|e| invalid(format!("{}: {e}", path.join("."))))?;
        if prop.kind == ValueKind::Layer {
            for v in std::iter::once(&prop.value).chain(prop.keys.iter().map(|k| &k.value)) {
                if let Value::Layer(Some(target)) = v
                    && !comp.layers.contains_key(target)
                {
                    return Err(CmdError::NoLayer(comp_id, *target));
                }
            }
        }
    }
    Ok(())
}

/// Check the whole project: ids, folders, compositions, layers, nesting.
pub fn project(p: &Project) -> Result<(), CmdError> {
    project_settings(&p.settings)?;
    let mut ids = BTreeSet::new();
    for (id, it) in &p.items {
        name(&it.name)?;
        if !ids.insert(*id) || id.0 == 0 {
            return Err(CmdError::IdInUse(*id));
        }
        if let Some(par) = it.parent {
            match p.items.get(&par) {
                Some(f) if matches!(f.kind, ItemKind::Folder) => {}
                Some(_) => return Err(CmdError::NotFolder(par)),
                None => return Err(CmdError::NoItem(par)),
            }
            // Folder chains end at the root.
            let mut cur = Some(par);
            let mut steps = 0usize;
            while let Some(c) = cur {
                if c == *id || steps > p.items.len() {
                    return Err(CmdError::Cycle);
                }
                cur = p.items.get(&c).and_then(|i| i.parent);
                steps += 1;
            }
        }
        match &it.kind {
            ItemKind::Folder => {}
            ItemKind::Footage(f) => footage(f)?,
            ItemKind::Comp(c) => comp_settings(&c.settings)?,
        }
    }
    for (cid, _, c) in p.comps() {
        let [a, b] = c.work_area;
        if !(Time::ZERO <= a && a <= b && b <= c.settings.duration) {
            return Err(invalid("work area outside the composition"));
        }
        markers(&c.markers.iter().cloned().collect::<Vec<_>>())?;
        let order: BTreeSet<Id> = c.order.iter().copied().collect();
        if order.len() != c.order.len()
            || order.len() != c.layers.len()
            || !order.iter().all(|i| c.layers.contains_key(i))
        {
            return Err(invalid("layer order does not match the layers"));
        }
        for lid in c.layers.keys() {
            if !ids.insert(*lid) || lid.0 == 0 {
                return Err(CmdError::IdInUse(*lid));
            }
            layer(p, cid, c, *lid)?;
        }
    }
    // Masks, shapes and effects take their ids from the same source, so that a new one is free.
    let drawn = p
        .comps()
        .flat_map(|(_, _, c)| c.layers.values())
        .flat_map(|l| {
            let shapes = l.shapes.iter().flat_map(|s| s.walk()).map(|s| s.id);
            let effects = l.effects.iter().map(|e| e.id);
            l.masks.iter().map(|m| m.id).chain(shapes).chain(effects)
        });
    let last = drawn.chain(ids.last().copied()).max();
    if last.is_some_and(|max| max.0 >= p.next_id) {
        return Err(invalid("next_id is not above every id in use"));
    }
    Ok(())
}
