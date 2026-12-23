// SPDX-License-Identifier: GPL-3.0-only
//! Compositions in compositions: moving layers into a composition of their own, and giving
//! layers another source.

use crate::arrange::{copy_layers, paste_layers};
use crate::parenting::set_parent;
use crate::time::{comp_time, layer_time, source_seconds};
use mish_core::layer::{Stretch, Switch, TrackMatte, props};
use mish_core::project::{CompSettings, ItemKind};
use mish_core::property::{Property, path};
use mish_core::{CmdError, Command, Comp, Id, Layer, LayerKind, LayerRef, Project, Time, Value};
use std::collections::BTreeSet;

/// What goes into the new composition.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Precompose {
    /// The layers with everything set on them. The new composition is as large and as long
    /// as the one they are from.
    Layers,
    /// Only the source of one layer; what is set on the layer stays on it. The new
    /// composition is as large and as long as the source.
    Source,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Precomposed {
    pub commands: Vec<Command>,
    pub comp: Id,
    /// The layer that shows the new composition.
    pub layer: Id,
}

/// Commands that were tried on a copy of the project, each building on those before.
struct Draft {
    p: Project,
    commands: Vec<Command>,
}

impl Draft {
    fn of(p: &Project) -> Draft {
        Draft {
            p: p.clone(),
            commands: Vec::new(),
        }
    }

    fn run(&mut self, commands: impl IntoIterator<Item = Command>) -> Result<(), CmdError> {
        for c in commands {
            c.apply(&mut self.p)?;
            self.commands.push(c);
        }
        Ok(())
    }

    fn comp(&self, id: Id) -> Result<&Comp, CmdError> {
        self.p.comp(id).ok_or(CmdError::NotComp(id))
    }
}

/// Whether the source of a layer can go into a composition without the layer.
pub fn has_source(p: &Project, l: &Layer) -> bool {
    frame_of(p, l).is_some()
}

/// How much wider a source is drawn in a composition than its own pixels say: they can be
/// of another shape. 1 for what has no pixels of its own.
pub fn stretch_in(p: &Project, l: &Layer, into: &CompSettings) -> f64 {
    let own = match &l.kind {
        LayerKind::Footage { item } => match p.items.get(item).map(|i| &i.kind) {
            Some(ItemKind::Footage(f)) => f.pixel_ratio(),
            _ => return 1.0,
        },
        LayerKind::Comp { item } => match p.comp(*item) {
            Some(c) => c.settings.pixel_ratio(),
            None => return 1.0,
        },
        _ => return 1.0,
    };
    own / into.pixel_ratio()
}

/// The frame of a layer's source.
struct Frame {
    size: [u32; 2],
    /// That of the composition it is in, if it has none of its own.
    pixel_aspect: Option<[u32; 2]>,
    /// None if it never changes.
    length: Option<Time>,
}

fn frame_of(p: &Project, l: &Layer) -> Option<Frame> {
    match &l.kind {
        LayerKind::Solid { width, height, .. } => Some(Frame {
            size: [*width, *height],
            pixel_aspect: None,
            length: None,
        }),
        LayerKind::Footage { item } => {
            let ItemKind::Footage(f) = &p.items.get(item)?.kind else {
                return None;
            };
            let m = f.meta.as_ref().filter(|m| m.has_video)?;
            Some(Frame {
                size: [m.width, m.height],
                pixel_aspect: Some(f.pixel_aspect),
                length: f.length(),
            })
        }
        LayerKind::Comp { item } => {
            let s = &p.comp(*item)?.settings;
            Some(Frame {
                size: [s.width, s.height],
                pixel_aspect: Some(s.pixel_aspect),
                length: Some(s.duration),
            })
        }
        _ => None,
    }
}

/// Move `layers` into a new composition called `name`, shown by one layer in their place.
/// The picture stays the same as far as a group can look like its parts: layers blend with
/// each other first and with the rest after that.
///
/// Parents and children that end up on different sides are parted; they stay where they are
/// at composition time `t`. A matte that stays behind is copied. Locked layers stay.
pub fn precompose(
    p: &Project,
    comp: Id,
    layers: &BTreeSet<Id>,
    name: &str,
    how: Precompose,
    t: Time,
) -> Result<Precomposed, CmdError> {
    let c = p.comp(comp).ok_or(CmdError::NotComp(comp))?;
    let free = |id: &&Id| c.layers.get(*id).is_some_and(|l| !l.switches.lock);
    let moved: BTreeSet<Id> = layers.iter().filter(free).copied().collect();
    let first = c.order.iter().find(|id| moved.contains(id)).copied();
    let first = first.ok_or_else(|| CmdError::Invalid("no layer to precompose".into()))?;
    match how {
        Precompose::Layers => move_layers(p, comp, c, &moved, first, name, t),
        Precompose::Source => move_source(p, comp, c, first, name),
    }
}

fn move_layers(
    p: &Project,
    comp: Id,
    c: &Comp,
    moved: &BTreeSet<Id>,
    first: Id,
    name: &str,
    t: Time,
) -> Result<Precomposed, CmdError> {
    let mut d = Draft::of(p);
    // Families that would be torn apart.
    let parted = |(id, l): &(&Id, &Layer)| {
        l.parent
            .is_some_and(|parent| moved.contains(&parent) != moved.contains(*id))
    };
    let parted: BTreeSet<Id> = c.layers.iter().filter(parted).map(|(id, _)| *id).collect();
    d.run(set_parent(comp, c, &parted, None, t))?;

    // Mattes that stay behind go along as copies, only to be mattes there. The copies are
    // made aside: nothing changes on the originals.
    let mut aside = Draft::of(&d.p);
    let mut wanted = moved.clone();
    let mut look = moved.clone();
    while let Some(id) = look.pop_first() {
        let matte = c.layers.get(&id).and_then(|l| l.track_matte);
        let Some(m) = matte.map(|m| m.layer).filter(|m| wanted.insert(*m)) else {
            continue;
        };
        look.insert(m);
        let at = LayerRef { comp, layer: m };
        let set = |switch, on| Command::SetSwitch { at, switch, on };
        aside.run([set(Switch::Lock, false), set(Switch::Visible, false)])?;
        let one = [m].into();
        let free = set_parent(comp, aside.comp(comp)?, &one, None, t);
        aside.run(free)?;
    }
    let clip = copy_layers(comp, aside.comp(comp)?, &wanted);

    let new = d.p.peek_id();
    d.run([Command::AddComp {
        id: new,
        name: name.to_owned(),
        parent: p.items.get(&comp).and_then(|i| i.parent),
        settings: c.settings.clone(),
    }])?;
    let (commands, inside) = paste_layers(&d.p, new, &clip, 0)?;
    d.run(commands)?;

    // One layer takes its place in every way: also as a matte and when it is hidden.
    let alone = (moved.len() == 1).then_some(&c.layers[&first]);
    let hidden = alone.is_some_and(|l| !l.switches.visible);
    if hidden {
        let place = clip_place(c, &wanted, first);
        d.run(
            place
                .and_then(|i| inside.get(i))
                .map(|id| Command::SetSwitch {
                    at: LayerRef {
                        comp: new,
                        layer: *id,
                    },
                    switch: Switch::Visible,
                    on: true,
                }),
        )?;
    }
    let mut shown = comp_layer(name, new, &c.settings, &c.settings);
    shown.switches.visible = !hidden;
    shown.switches.solo = moved.iter().any(|id| c.layers[id].switches.solo);
    shown.label = alone.map_or(0, |l| l.label);
    let layer = d.p.peek_id();
    let index = c.order.iter().take_while(|id| **id != first).count();
    d.run([Command::AddLayer {
        comp,
        id: layer,
        index,
        layer: Box::new(shown),
    }])?;
    if alone.is_some() {
        // A locked layer cannot be told; it loses its matte with the layer.
        let users = c.layers.iter().filter_map(|(id, l)| {
            let m = l.track_matte.filter(|m| m.layer == first)?;
            (!l.switches.lock).then_some(Command::SetTrackMatte {
                at: LayerRef { comp, layer: *id },
                matte: Some(TrackMatte { layer, ..m }),
            })
        });
        d.run(users.collect::<Vec<_>>())?;
    }
    d.run(moved.iter().map(|id| Command::RemoveLayer {
        at: LayerRef { comp, layer: *id },
    }))?;
    Ok(Precomposed {
        commands: d.commands,
        comp: new,
        layer,
    })
}

/// The number of a layer among the copied ones, which are in stacking order.
fn clip_place(c: &Comp, wanted: &BTreeSet<Id>, id: Id) -> Option<usize> {
    let mut copied = c.order.iter().filter(|x| wanted.contains(x));
    copied.position(|x| *x == id)
}

fn move_source(
    p: &Project,
    comp: Id,
    c: &Comp,
    layer: Id,
    name: &str,
) -> Result<Precomposed, CmdError> {
    let l = &c.layers[&layer];
    let at = LayerRef { comp, layer };
    let source = frame_of(p, l)
        .ok_or_else(|| CmdError::Invalid("the layer has no source to precompose".into()))?;
    let mut d = Draft::of(p);
    let size = source.size;
    let duration = match source.length {
        // Whole frames, all of the source.
        Some(t) => {
            let fr = c.settings.frame_rate;
            let whole = fr.frame_to_time(fr.time_to_frame(t));
            let frames = fr.time_to_frame(t) + i64::from(whole < t);
            fr.frame_to_time(frames.max(1))
        }
        // What stands still has no beginning and no end, but a composition does.
        None => {
            if l.in_point < l.start_time && l.stretch == Stretch::NORMAL {
                d.run(start_at_in_point(l, at))?;
            }
            let l = &d.comp(comp)?.layers[&layer];
            let last = source_seconds(l, l.in_point).max(source_seconds(l, l.out_point));
            let last = Time((last * mish_core::time::FLICKS_PER_SECOND as f64).ceil() as i64);
            c.settings.duration.max(last)
        }
    };
    let settings = CompSettings {
        width: size[0],
        height: size[1],
        pixel_aspect: source.pixel_aspect.unwrap_or(c.settings.pixel_aspect),
        duration,
        ..c.settings.clone()
    };
    let item = l.kind.source_item().and_then(|id| p.items.get(&id));
    let inside = item.map_or(l.name.as_str(), |i| i.name.as_str());
    let mut inner = Layer::new(inside, l.kind.clone(), Time::ZERO, duration);
    let frame = size.map(f64::from);
    centre(&mut inner, frame, frame);
    if l.props.0.contains_key(props::AUDIO) {
        inner = inner.with_audio();
    }
    let new = d.p.peek_id();
    d.run([
        Command::AddComp {
            id: new,
            name: name.to_owned(),
            parent: p.items.get(&comp).and_then(|i| i.parent),
            settings,
        },
        Command::AddLayer {
            comp: new,
            id: Id(new.0 + 1),
            index: 0,
            layer: Box::new(inner),
        },
        Command::SetLayerKind {
            at,
            kind: LayerKind::Comp { item: new },
        },
    ])?;
    Ok(Precomposed {
        commands: d.commands,
        comp: new,
        layer,
    })
}

/// Let the source of a layer start at its in point, with keyframes and markers staying
/// where they are.
fn start_at_in_point(l: &Layer, at: LayerRef) -> Vec<Command> {
    let mut next = l.clone();
    next.start_time = l.in_point;
    let to = |tau: Time| layer_time(&next, comp_time(l, tau));
    let mut out = vec![Command::SetTiming {
        at,
        in_point: l.in_point,
        out_point: l.out_point,
        start_time: next.start_time,
        stretch: l.stretch,
    }];
    for (path, prop) in l.props.walk() {
        if prop.is_animated() {
            let mut prop = prop.clone();
            prop.keys.iter_mut().for_each(|k| k.time = to(k.time));
            out.push(Command::SetProperty { at, path, prop });
        }
    }
    if !l.markers.is_empty() {
        let mut markers: Vec<_> = l.markers.iter().cloned().collect();
        markers.iter_mut().for_each(|m| m.time = to(m.time));
        out.push(Command::SetLayerMarkers { at, markers });
    }
    out
}

/// Put the middle of something `size` large on the middle of a frame `into` large.
fn centre(l: &mut Layer, size: [f64; 2], into: [f64; 2]) {
    let middle = |s: [f64; 2]| Value::Vec3([s[0] / 2.0, s[1] / 2.0, 0.0]);
    for (name, v) in [
        (props::ANCHOR, middle(size)),
        (props::POSITION, middle(into)),
    ] {
        if let Some(p) = l.props.get_mut(&path(&[props::TRANSFORM, name])) {
            p.value = v;
        }
    }
}

/// A layer that shows composition `item`, in the middle of one with the settings `into`.
pub fn comp_layer(name: &str, item: Id, settings: &CompSettings, into: &CompSettings) -> Layer {
    let long = settings.duration.min(into.duration);
    let mut l = Layer::new(name, LayerKind::Comp { item }, Time::ZERO, long).with_audio();
    // Its pixels can be of another shape than those it is shown in.
    let wide = f64::from(settings.width) * settings.pixel_ratio() / into.pixel_ratio();
    centre(
        &mut l,
        [wide, f64::from(settings.height)],
        [into.width, into.height].map(f64::from),
    );
    l
}

/// Whether a layer of `comp` can show `item`: it is footage, or a composition that does not
/// have `comp` in it.
pub fn can_show(p: &Project, comp: Id, item: Id) -> bool {
    match p.items.get(&item).map(|i| &i.kind) {
        Some(ItemKind::Footage(_)) => true,
        Some(ItemKind::Comp(_)) => item != comp && !p.comp_reaches(item, comp),
        _ => false,
    }
}

/// Whether the source of a layer can be another item.
pub fn is_replaceable(l: &Layer) -> bool {
    matches!(
        l.kind,
        LayerKind::Solid { .. } | LayerKind::Footage { .. } | LayerKind::Comp { .. }
    )
}

/// Let the layers show `item` instead of what they show. Everything set on them stays; a
/// layer that has the name of its old source gets that of the new one.
pub fn replace_source(p: &Project, comp: Id, layers: &BTreeSet<Id>, item: Id) -> Vec<Command> {
    let (Some(c), Some(new)) = (p.comp(comp), p.items.get(&item)) else {
        return Vec::new();
    };
    if !can_show(p, comp, item) {
        return Vec::new();
    }
    let (kind, sound) = match &new.kind {
        ItemKind::Comp(_) => (LayerKind::Comp { item }, true),
        ItemKind::Footage(f) => (
            LayerKind::Footage { item },
            f.meta.as_ref().is_some_and(|m| m.has_audio),
        ),
        ItemKind::Folder => return Vec::new(),
    };
    let mut out = Vec::new();
    for id in layers {
        let l = c.layers.get(id).filter(|l| !l.switches.lock);
        let Some(l) = l.filter(|l| is_replaceable(l) && l.kind != kind) else {
            continue;
        };
        let at = LayerRef { comp, layer: *id };
        out.push(Command::SetLayerKind {
            at,
            kind: kind.clone(),
        });
        let old = l.kind.source_item().and_then(|id| p.items.get(&id));
        if old.is_some_and(|o| o.name == l.name) && new.name != l.name {
            let name = new.name.clone();
            out.push(Command::RenameLayer { at, name });
        }
        if sound && !l.props.0.contains_key(props::AUDIO) {
            out.push(Command::InsertProperty {
                at,
                path: path(&[props::AUDIO, props::AUDIO_LEVELS]),
                prop: Property::new(Value::Vec2([0.0, 0.0])),
            });
        }
    }
    out
}
