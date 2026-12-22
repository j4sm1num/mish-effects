// SPDX-License-Identifier: GPL-3.0-only
//! Model invariants. Commands check them on every change; loading checks the whole project.

use crate::Id;
use crate::command::CmdError;
use crate::layer::{Layer, LayerKind, Marker, props};
use crate::project::{Comp, CompSettings, Footage, ItemKind, Project, ProjectSettings};
use crate::property::{Property, path};
use crate::time::Time;
use crate::value::{Value, ValueKind};
use std::collections::BTreeSet;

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

pub fn property(prop: &Property) -> Result<(), CmdError> {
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
        LayerKind::Text { text } => {
            if text.contains('\0') {
                return Err(invalid("text has a NUL character"));
            }
        }
        LayerKind::Null | LayerKind::Shape | LayerKind::Camera { .. } | LayerKind::Light { .. } => {
        }
    }
    layer_props(comp_id, comp, l)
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
    if ids.last().is_some_and(|max| max.0 >= p.next_id) {
        return Err(invalid("next_id is not above every id in use"));
    }
    Ok(())
}
