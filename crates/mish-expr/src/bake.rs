// SPDX-License-Identifier: GPL-3.0-only
//! Expressions become keyframes.

use crate::{Evaluator, Host, with};
use mish_anim::time::layer_time;
use mish_core::property::{Expression, temporal_dims};
use mish_core::{Command, Id, Keyframe, LayerRef, Project, Property, Time, Value};

/// Frames of a composition at most: nobody could edit so many keys.
const MAX_FRAMES: i64 = 200_000;

/// The commands that give the properties the values of their expressions at every frame of
/// their compositions. The expressions stay, but do not run any more. A property without one
/// that runs is left out. If an expression fails at any frame nothing is made, and why is
/// told, one line for each.
///
/// The whole composition counts and not only the time a layer is seen: one that is out of
/// sight can still be a parent. Like [`with`] this is not for the thread of a window.
pub fn bake(
    project: &Project,
    host: Host,
    all: &[(LayerRef, Vec<String>)],
) -> Result<Vec<Command>, Vec<String>> {
    let all = all.to_vec();
    let made = with(project, host, move |project, e| {
        let mut commands = Vec::new();
        for (at, path) in &all {
            if let Some(prop) = baked(project, e, *at, path)? {
                commands.push(Command::SetProperty {
                    at: *at,
                    path: path.clone(),
                    prop,
                });
            }
        }
        let wrong = e.problems().into_iter().filter(|p| {
            let own = |(at, path): &(LayerRef, Vec<String>)| {
                (at.comp, at.layer, path) == (p.comp, p.layer, &p.path)
            };
            all.iter().any(own)
        });
        let wrong: Vec<String> = wrong.map(|p| p.told(project)).collect();
        if wrong.is_empty() {
            Ok(commands)
        } else {
            Err(wrong)
        }
    });
    made.unwrap_or_else(|| Ok(Vec::new()))
}

/// The properties of a layer whose expressions run.
pub fn with_expressions(project: &Project, comp: Id, layer: Id) -> Vec<(LayerRef, Vec<String>)> {
    let mut paths = Vec::new();
    if let Some(l) = project.comp(comp).and_then(|c| c.layers.get(&layer)) {
        crate::live(&l.props, &mut Vec::new(), &mut paths);
    }
    let at = LayerRef { comp, layer };
    paths.into_iter().map(|p| (at, p)).collect()
}

fn baked(
    project: &Project,
    e: &mut Evaluator,
    at: LayerRef,
    path: &[String],
) -> Result<Option<Property>, Vec<String>> {
    let Some(comp) = project.comp(at.comp) else {
        return Ok(None);
    };
    let Some(layer) = comp.layers.get(&at.layer) else {
        return Ok(None);
    };
    let Some(old) = layer.props.get(path) else {
        return Ok(None);
    };
    let Some(text) = old.live_expression() else {
        return Ok(None);
    };
    let rate = comp.settings.frame_rate;
    let end = comp.settings.duration;
    let mut values: Vec<(Time, Value)> = Vec::new();
    for frame in 0.. {
        let t = rate.frame_to_time(frame);
        if t >= end && frame > 0 {
            break;
        }
        if frame >= MAX_FRAMES {
            let name = project.items.get(&at.comp).map_or("", |c| &c.name);
            return Err(vec![format!("{name:?} has more than {MAX_FRAMES} frames")]);
        }
        let Some(v) = e.value(at.comp, at.layer, path, t) else {
            return Ok(None);
        };
        values.push((layer_time(layer, t), v));
    }
    // A layer can run backwards, or so fast that two frames are one time in it.
    values.sort_by_key(|v| v.0);
    values.dedup_by_key(|v| v.0);
    let mut prop = Property {
        keys: Default::default(),
        expression: Some(Box::new(Expression {
            text: text.to_owned(),
            enabled: false,
        })),
        ..old.clone()
    };
    let still = values.windows(2).all(|w| w[0].1 == w[1].1);
    if still {
        if let Some((_, v)) = values.pop() {
            prop.value = v;
        }
        return Ok(Some(prop));
    }
    let dims = temporal_dims(prop.kind, prop.spatial);
    let same = |a: Option<&(Time, Value)>, v: &Value| a.is_none_or(|a| a.1 == *v);
    prop.keys = (0..values.len())
        .filter(|&i| {
            // Between two that are the same it says nothing.
            let v = &values[i].1;
            let before = i.checked_sub(1).and_then(|i| values.get(i));
            !(same(before, v) && same(values.get(i + 1), v))
        })
        .map(|i| Keyframe::linear(values[i].0, values[i].1.clone(), dims))
        .collect();
    Ok(Some(prop))
}
