// SPDX-License-Identifier: GPL-3.0-only
//! How an expression names a property or a layer: what is written when two are linked.

use crate::engine::{Host, Which, effect_of};
use mish_core::drawing::Shape;
use mish_core::layer::{axis_tag, props};
use mish_core::value::ValueKind;
use mish_core::{Id, Layer, LayerRef, Project};

/// A text as JavaScript writes it.
#[must_use]
pub fn quoted(text: &str) -> String {
    let mut out = String::from("\"");
    for c in text.chars() {
        match c {
            '"' | '\\' => out.extend(['\\', c]),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// `start_opacity` as `startOpacity`.
fn camel(name: &str) -> String {
    let mut out = String::new();
    let mut up = false;
    for c in name.chars() {
        if c == '_' {
            up = true;
        } else if std::mem::take(&mut up) {
            out.extend(c.to_uppercase());
        } else {
            out.push(c);
        }
    }
    out
}

/// One of several by its name, or by its place if that name finds another one.
fn named<'a>(names: impl Iterator<Item = &'a str>, i: usize) -> Option<String> {
    let all: Vec<&str> = names.collect();
    let own = *all.get(i)?;
    let first = all.iter().position(|n| *n == own) == Some(i);
    Some(if first && !own.is_empty() {
        quoted(own)
    } else {
        (i + 1).to_string()
    })
}

/// The layer `to` for an expression of the layer `from`: `thisComp.layer("Name")`.
#[must_use]
pub fn layer(project: &Project, from: LayerRef, to: LayerRef) -> Option<String> {
    let c = project.comp(to.comp)?;
    if from == to {
        return Some("thisLayer".into());
    }
    let comp = if from.comp == to.comp {
        "thisComp".to_owned()
    } else {
        let name = &project.items.get(&to.comp)?.name;
        // There is no other way to name one.
        let first = project.find_comp(name)?.0;
        (first == to.comp).then(|| format!("comp({})", quoted(name)))?
    };
    let i = c.order.iter().position(|l| *l == to.layer)?;
    let names = c.order.iter().map(|l| c.layers.get(l));
    let names = names.map(|l| l.map_or("", |l| l.name.as_str()));
    Some(format!("{comp}.layer({})", named(names, i)?))
}

/// The groups that lead to a shape, and the shape: `content("A").content("B")`.
fn shape<'a>(items: impl Iterator<Item = &'a Shape> + Clone, id: &str) -> Option<String> {
    for (i, s) in items.clone().enumerate() {
        let own = || {
            let names = items.clone().map(|s| s.name.as_str());
            Some(format!("content({})", named(names, i)?))
        };
        if s.id.0.to_string() == id {
            return own();
        }
        if let Some(inner) = s.items().and_then(|all| shape(all.iter(), id)) {
            return Some(format!("{}.{inner}", own()?));
        }
    }
    None
}

/// What a property is called in its layer.
fn inside(l: &Layer, path: &[String]) -> Option<String> {
    l.props.get(path)?;
    let path: Vec<&str> = path.iter().map(String::as_str).collect();
    match path[..] {
        [props::TRANSFORM, name] => Some(match name {
            props::POSITION_X => "transform.xPosition".into(),
            props::POSITION_Y => "transform.yPosition".into(),
            props::POSITION_Z => "transform.zPosition".into(),
            name => format!("transform.{}", camel(name)),
        }),
        [props::TIME_REMAP] => Some("timeRemap".into()),
        [props::AUDIO, props::AUDIO_LEVELS] => Some("audio.audioLevels".into()),
        [
            props::TEXT,
            props::JUSTIFY
            | props::FONT
            | props::WRITING
            | props::LETTER_CASE
            | props::LETTER_POSITION
            | props::FONT_FEATURES,
        ] => None,
        [props::TEXT, name] if axis_tag(name).is_some() => {
            let tag = axis_tag(name).unwrap_or_default();
            Some(format!("text.axis({})", quoted(tag)))
        }
        [props::TEXT, name] => Some(format!("text.{}", camel(name))),
        [props::MASKS, id, name] => {
            let i = l.masks.iter().position(|m| m.id.0.to_string() == id)?;
            let mask = named(l.masks.iter().map(|m| m.name.as_str()), i)?;
            let name = match name {
                props::PATH => "maskPath",
                props::FEATHER => "maskFeather",
                props::OPACITY => "maskOpacity",
                props::EXPANSION => "maskExpansion",
                _ => return None,
            };
            Some(format!("mask({mask}).{name}"))
        }
        [props::SHAPES, id, name] => {
            Some(format!("{}.{}", shape(l.shapes.iter(), id)?, camel(name)))
        }
        [props::EFFECTS, id, name] => {
            let i = l.effects.iter().position(|e| e.id.0.to_string() == id)?;
            let e = &l.effects[i];
            // By the name of its kind, if the user gave it none.
            let own = if e.name.is_empty() { &e.kind } else { &e.name };
            let found = effect_of(l, &Which::Name(own.as_str().into()));
            let effect = if found == Some(i) {
                quoted(own)
            } else {
                (i + 1).to_string()
            };
            Some(format!("effect({effect})({})", quoted(name)))
        }
        _ => None,
    }
}

/// The property `path` of the layer `to` for an expression of the layer `from`. `None` if
/// expressions cannot read it.
#[must_use]
pub fn property(
    project: &Project,
    from: LayerRef,
    to: LayerRef,
    path: &[String],
) -> Option<String> {
    let l = project.comp(to.comp)?.layers.get(&to.layer)?;
    let own = inside(l, path)?;
    if from == to {
        return Some(own);
    }
    Some(format!("{}.{own}", layer(project, from, to)?))
}

/// The kind of a property, and how many numbers an expression sees.
fn kind_of(project: &Project, at: LayerRef, path: &[String]) -> Option<(ValueKind, usize)> {
    let l = project.comp(at.comp)?.layers.get(&at.layer)?;
    let kind = l.props.get(path)?.kind;
    let flat = path.first().is_some_and(|p| p == props::TRANSFORM) && !l.switches.three_d;
    let n = if kind == ValueKind::Vec3 && flat {
        2
    } else {
        kind.dims()
    };
    Some((kind, n))
}

/// The expression that gives the property `from` the value of `to`, or of number `part` of
/// it, whatever kinds they are. `None` if it cannot have that value.
#[must_use]
pub fn link(
    project: &Project,
    from: (LayerRef, &[String]),
    to: (LayerRef, &[String]),
    part: Option<usize>,
) -> Option<String> {
    if from == to {
        return None;
    }
    let (kind, wanted) = kind_of(project, from.0, from.1)?;
    let (other, given) = kind_of(project, to.0, to.1)?;
    let name = property(project, from.0, to.0, to.1)?;
    let is_number = |k| {
        matches!(
            k,
            ValueKind::Scalar
                | ValueKind::Vec2
                | ValueKind::Vec3
                | ValueKind::Color
                | ValueKind::Enum
        )
    };
    let numbers = is_number(kind);
    if !numbers || !is_number(other) {
        let same = kind == other && kind != ValueKind::Gradient;
        return (same || kind == ValueKind::Text && other == ValueKind::Scalar).then_some(name);
    }
    let wanted = wanted.max(1);
    let one = part.filter(|i| given > 1 && *i < given);
    if wanted == 1 {
        return Some(match one.or((given > 1).then_some(0)) {
            Some(i) => format!("{name}[{i}]"),
            None => name,
        });
    }
    if let (None, true) = (one, given > 1) {
        if given >= wanted || kind == ValueKind::Color {
            return Some(name);
        }
        // What there is of it, and the rest as it was.
        let own = (0..wanted).map(|i| match i < given {
            true => format!("v[{i}]"),
            false => format!("value[{i}]"),
        });
        let own: Vec<String> = own.collect();
        return Some(format!("const v = {name};\n[{}]", own.join(", ")));
    }
    let name = one.map_or(name.clone(), |i| format!("{name}[{i}]"));
    // An alpha stays as it was.
    let all = vec!["v"; if kind == ValueKind::Color { 3 } else { wanted }];
    Some(format!("const v = {name};\n[{}]", all.join(", ")))
}

/// The effects of a layer as [`property`] names them, with their parameters.
pub(crate) fn effects(l: &Layer, host: Host) -> Vec<(String, Vec<String>)> {
    let own = l.effects.iter().map(|e| {
        let name = if e.name.is_empty() { &e.kind } else { &e.name };
        let known = host.params.map(|f| f(&e.kind)).unwrap_or_default();
        let known: Vec<String> = known.into_iter().map(str::to_owned).collect();
        (name.clone(), known)
    });
    own.collect()
}

/// The layer called `name`, or at that place from 1 on.
pub(crate) fn find(project: &Project, comp: Id, which: &Which<'_>) -> Option<LayerRef> {
    let c = project.comp(comp)?;
    let layer = match which {
        Which::Place(n) => *c.order.get((n.round() as usize).checked_sub(1)?)?,
        Which::Name(n) => {
            let own = |id: &&Id| c.layers.get(*id).is_some_and(|l| l.name == n.as_ref());
            *c.order.iter().find(own)?
        }
    };
    Some(LayerRef { comp, layer })
}
