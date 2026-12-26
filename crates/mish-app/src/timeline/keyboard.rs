// SPDX-License-Identifier: GPL-3.0-only
//! What the timeline's drags do, as commands for the keyboard: going from layer to layer
//! and from keyframe to keyframe, moving keyframes, and moving or trimming layers to the
//! current time.

use super::*;

/// How a layer meets the current time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Retime {
    /// The layer moves so that it starts here.
    StartHere,
    /// The layer moves so that this is its last frame.
    EndHere,
    TrimStart,
    TrimEnd,
}

/// Select the layer above or below the selected one; the topmost or lowest without one.
pub fn step_layer(comp: &Comp, st: &mut TimelineState, down: bool) {
    let layers: Vec<Id> = rows(comp, st)
        .into_iter()
        .filter(|r| r.kind == RowKind::Layer)
        .map(|r| r.layer)
        .collect();
    let at = |id: &Id| layers.iter().position(|l| l == id);
    // From where the selection was last changed, or from its end in that direction.
    let from = st
        .anchor
        .filter(|a| st.selected.contains(a))
        .and_then(|a| at(&a))
        .or_else(|| {
            let all = st.selected.iter().filter_map(at);
            if down { all.max() } else { all.min() }
        });
    let to = match (from, down) {
        (None, true) => 0,
        (None, false) => layers.len().saturating_sub(1),
        (Some(i), true) => i + 1,
        (Some(i), false) => i.wrapping_sub(1),
    };
    if let Some(id) = layers.get(to) {
        select(st, *id, &[], egui::Modifiers::NONE);
        st.reveal = Some(*id);
    }
}

/// The nearest frame with a keyframe after `frame`, or before it: on the selected layers,
/// or on all of them if none is selected.
pub fn key_frame(comp: &Comp, st: &TimelineState, frame: i64, forward: bool) -> Option<i64> {
    let fr = comp.settings.frame_rate;
    let frames = comp
        .layers
        .iter()
        .filter(|(id, _)| st.selected.is_empty() || st.selected.contains(id))
        .flat_map(|(_, l)| {
            all_props(l)
                .into_iter()
                .filter_map(|(_, p)| l.props.get(&p))
                .flat_map(|p| p.keys.iter())
                .map(|k| fr.time_to_frame(comp_time(l, k.time)))
        })
        .filter(|f| *f >= 0 && *f < comp.settings.duration_frames());
    if forward {
        frames.filter(|f| *f > frame).min()
    } else {
        frames.filter(|f| *f < frame).max()
    }
}

/// Every property with a selected key, as it is now. Those of locked layers stay out of it: one
/// of them would have the whole change refused, also for the others.
pub(super) fn with_selected_keys(
    comp: &Comp,
    keys: &BTreeSet<KeyRef>,
) -> Vec<(Id, Vec<String>, Property)> {
    let mut out: Vec<(Id, Vec<String>, Property)> = Vec::new();
    for r in keys {
        if out.iter().any(|(a, b, _)| *a == r.layer && *b == r.path) {
            continue;
        }
        let layer = comp.layers.get(&r.layer).filter(|l| !l.switches.lock);
        if let Some(p) = layer.and_then(|l| l.props.get(&r.path)) {
            out.push((r.layer, r.path.clone(), p.clone()));
        }
    }
    out
}

/// The times from which the picked keys of a property move; none for those that stay.
fn origins(prop: &Property, picked: impl Fn(Time) -> bool) -> Vec<Option<Time>> {
    let all = prop.keys.iter().all(|k| picked(k.time));
    let times = mish_anim::key_times(prop);
    let from = |(k, reached): (&mish_core::Keyframe, Time)| {
        let own = if k.roving && !all { reached } else { k.time };
        picked(k.time).then_some(own)
    };
    prop.keys.iter().zip(times).map(from).collect()
}

/// How far the keys `picked` can go of `delta` frames: none leaves the composition. One that is
/// outside already may come nearer, but goes no farther.
pub(super) fn within(
    comp: &Comp,
    orig: &[(Id, Vec<String>, Property)],
    picked: &BTreeSet<KeyRef>,
    delta: i64,
) -> i64 {
    let fr = comp.settings.frame_rate;
    let last = (comp.settings.duration_frames() - 1).max(0);
    let mut ends: Option<[i64; 2]> = None;
    for (layer, path, prop) in orig {
        let Some(l) = comp.layers.get(layer) else {
            continue;
        };
        let picked = |t: Time| {
            let own = |r: &&KeyRef| r.layer == *layer && &r.path == path && r.time == t;
            picked.iter().any(|r| own(&r))
        };
        for from in origins(prop, picked).into_iter().flatten() {
            let f = fr.time_to_frame(comp_time(l, from));
            let [a, b] = ends.unwrap_or([f, f]);
            ends = Some([a.min(f), b.max(f)]);
        }
    }
    let Some([first, end]) = ends else {
        return delta;
    };
    delta.clamp((-first).min(0), (last - end).max(0))
}

/// The command that moves the keys `picked` in `orig` by `delta` frames. Moved keys land
/// on top of others at the same time, as in a paste.
pub(super) fn moved_keys(
    comp_id: Id,
    comp: &Comp,
    orig: &[(Id, Vec<String>, Property)],
    picked: &BTreeSet<KeyRef>,
    delta: i64,
) -> Option<Command> {
    let fr = comp.settings.frame_rate;
    let mut commands = Vec::new();
    for (layer, path, prop) in orig {
        let Some(l) = comp.layers.get(layer) else {
            continue;
        };
        let picked = |t: Time| {
            picked
                .iter()
                .any(|r| r.layer == *layer && &r.path == path && r.time == t)
        };
        let mut next = prop.clone();
        mish_core::vector::retain(&mut next.keys, |k| !picked(k.time));
        for (mut k, from) in prop.keys.iter().cloned().zip(origins(prop, picked)) {
            let Some(from) = from else { continue };
            // A roving keyframe has no time of its own; moved without the others, it gets
            // the one at which it was reached.
            k.roving &= prop.keys.iter().all(|k| picked(k.time));
            k.time = shift_key(l, from, delta, fr);
            next.set_key(k);
        }
        commands.push(Command::SetProperty {
            at: LayerRef {
                comp: comp_id,
                layer: *layer,
            },
            path: path.clone(),
            prop: next,
        });
    }
    (!commands.is_empty()).then(|| Command::Batch {
        label: "cmd-move-keyframes".into(),
        commands,
    })
}

/// The selected keys after those `picked` in `orig` moved by `delta` frames: they stay
/// selected.
pub(super) fn follow_keys(
    comp: &Comp,
    keys: &BTreeSet<KeyRef>,
    orig: &[(Id, Vec<String>, Property)],
    picked: &BTreeSet<KeyRef>,
    delta: i64,
) -> BTreeSet<KeyRef> {
    let fr = comp.settings.frame_rate;
    let moved = |r: &KeyRef| {
        let l = comp.layers.get(&r.layer).filter(|_| picked.contains(r))?;
        let same = |(l, p, _): &&(Id, Vec<String>, Property)| *l == r.layer && *p == r.path;
        let (_, _, prop) = orig.iter().find(same)?;
        let of = |t| KeyRef {
            time: t,
            ..r.clone()
        };
        let from = origins(prop, |t| picked.contains(&of(t)));
        let from = from.get(prop.key_at(r.time)?).copied().flatten()?;
        Some(of(shift_key(l, from, delta, fr)))
    };
    keys.iter()
        .map(|r| moved(r).unwrap_or_else(|| r.clone()))
        .collect()
}

/// Move the selected keyframes by `delta` frames.
pub fn nudge_keys(comp_id: Id, comp: &Comp, st: &mut TimelineState, delta: i64) -> Option<Command> {
    let mut keys = st.keys.clone();
    keys.retain(|r| comp.layers.get(&r.layer).is_some_and(|l| !l.switches.lock));
    let orig = with_selected_keys(comp, &keys);
    let delta = within(comp, &orig, &keys, delta);
    if delta == 0 {
        return None;
    }
    let command = moved_keys(comp_id, comp, &orig, &keys, delta)?;
    st.keys = follow_keys(comp, &st.keys, &orig, &keys, delta);
    Some(command)
}

/// A layer's in, out and start times after `part` of its bar moved by `delta` frames.
/// At least one frame stays.
pub(super) fn retimed(
    fr: FrameRate,
    (in0, out0, start0): (Time, Time, Time),
    part: BarPart,
    delta: i64,
) -> (Time, Time, Time) {
    let one = fr.frame_to_time(1);
    let shift = |t: Time| {
        let on_frame = fr.time_to_frame(t);
        let rest = t.0 - fr.frame_to_time(on_frame).0;
        Time(fr.frame_to_time(on_frame + delta).0.saturating_add(rest))
    };
    match part {
        BarPart::Move => (shift(in0), shift(out0), shift(start0)),
        BarPart::In => (shift(in0).min(Time(out0.0 - one.0)), out0, start0),
        BarPart::Out => (in0, shift(out0).max(Time(in0.0 + one.0)), start0),
    }
}

/// Move or trim the selected layers to `frame`.
pub fn retime(
    comp_id: Id,
    comp: &Comp,
    st: &TimelineState,
    frame: i64,
    how: Retime,
) -> Option<Command> {
    let fr = comp.settings.frame_rate;
    let commands: Vec<Command> = st
        .selected
        .iter()
        .filter_map(|id| Some((*id, comp.layers.get(id)?)))
        .filter(|(_, l)| !l.switches.lock)
        .filter_map(|(id, l)| {
            let (first, end) = (fr.time_to_frame(l.in_point), fr.time_to_frame(l.out_point));
            let (part, delta) = match how {
                Retime::StartHere => (BarPart::Move, frame - first),
                Retime::EndHere => (BarPart::Move, frame + 1 - end),
                Retime::TrimStart => (BarPart::In, frame - first),
                Retime::TrimEnd => (BarPart::Out, frame + 1 - end),
            };
            let now = (l.in_point, l.out_point, l.start_time);
            let next = retimed(fr, now, part, delta);
            (next != now).then_some(Command::SetTiming {
                at: LayerRef {
                    comp: comp_id,
                    layer: id,
                },
                in_point: next.0,
                out_point: next.1,
                start_time: next.2,
                stretch: l.stretch,
            })
        })
        .collect();
    (!commands.is_empty()).then(|| Command::Batch {
        label: "cmd-layer-timing".into(),
        commands,
    })
}
