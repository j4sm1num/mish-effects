// SPDX-License-Identifier: GPL-3.0-only
//! Rectangles, ellipses, polygons and stars as paths whose vertices can be moved.

use mish_anim::drawing::{Added, Item, tops};
use mish_anim::{comp_time, layer_time};
use mish_core::drawing::{Shape, ShapeKind, find};
use mish_core::layer::props;
use mish_core::project::CompSettings;
use mish_core::property::Keyframe;
use mish_core::value::Value;
use mish_core::{Command, Layer, LayerRef, Time};
use mish_render::vector::shape_path;
use std::collections::BTreeSet;

/// The figures among these shapes and in the groups that are.
fn figures<'a>(l: &'a Layer, items: &BTreeSet<Item>) -> Vec<&'a Shape> {
    let tops = tops(l, items).into_iter();
    let shapes = tops.filter_map(|i| match i {
        Item::Shape(id) => find(&l.shapes, id),
        Item::Mask(_) | Item::Effect(_) | Item::Animator(_) => None,
    });
    let all = shapes.flat_map(Shape::walk);
    all.filter(|s| s.kind.is_path() && s.kind != ShapeKind::Path)
        .collect()
}

pub fn can(l: &Layer, items: &BTreeSet<Item>) -> bool {
    !figures(l, items).is_empty()
}

/// Commands that make paths of them. The picture stays the same in every frame: where the
/// numbers of a figure change, its path gets a keyframe.
pub fn to_paths(at: LayerRef, l: &Layer, items: &BTreeSet<Item>, comp: &CompSettings) -> Added {
    let mut commands = Vec::new();
    for s in figures(l, items) {
        let path = Shape::prop(s.id, props::PATH);
        let keys = keys(l, s, comp);
        // As it is at the start, for one that never changes.
        let Some(value) = shape_path(l, s.id, keys.first().map_or(Time::ZERO, |k| k.time)) else {
            continue;
        };
        commands.push(Command::SetShape {
            at,
            shape: Shape {
                kind: ShapeKind::Path,
                ..s.clone()
            },
        });
        commands.push(Command::SetValue {
            at,
            path: path.clone(),
            value: Value::Path(value),
        });
        commands.extend(keys.into_iter().map(|key| Command::SetKey {
            at,
            path: path.clone(),
            key,
        }));
    }
    (commands, items.iter().copied().collect())
}

/// The path of a figure at each of its own keyframes and in every frame between the first
/// and the last of them, without those that change nothing.
fn keys(l: &Layer, s: &Shape, comp: &CompSettings) -> Vec<Keyframe> {
    let names = s.kind.defaults();
    let own = names.iter();
    let own = own.filter_map(|(name, _)| l.props.get(&Shape::prop(s.id, name)));
    let mut times: BTreeSet<Time> = own.flat_map(|p| p.keys.iter().map(|k| k.time)).collect();
    let (Some(first), Some(last)) = (times.first().copied(), times.last().copied()) else {
        return Vec::new();
    };
    let rate = comp.frame_rate;
    let ends = [first, last].map(|t| rate.time_to_frame(comp_time(l, t)));
    // A layer that runs backwards has its last keyframe first.
    let frames = ends[0].min(ends[1]).max(0)..=ends[0].max(ends[1]).min(comp.duration_frames());
    let seen = frames.map(|f| layer_time(l, rate.frame_to_time(f)));
    times.extend(seen.filter(|t| *t > first && *t < last));
    let mut keys: Vec<Keyframe> = Vec::new();
    for t in times {
        let Some(path) = shape_path(l, s.id, t) else {
            continue;
        };
        let key = Keyframe::linear(t, Value::Path(path), 1);
        // In the middle of three that are the same.
        if let [.., a, b] = &keys[..]
            && a.value == b.value
            && b.value == key.value
        {
            keys.pop();
        }
        keys.push(key);
    }
    keys
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::property::PropNode;
    use mish_core::{Id, LayerKind};

    const AT: LayerRef = LayerRef {
        comp: Id(1),
        layer: Id(2),
    };

    fn star(turning: bool) -> Layer {
        let mut l = Layer::new("l", LayerKind::Shape, Time::ZERO, Time(i64::MAX / 4));
        let kind = ShapeKind::Polygon { star: true };
        let mut own = kind.props();
        if turning {
            let p = own.get_mut(&[props::ROTATION_Z.to_owned()]).expect("angle");
            for (s, v) in [(0, 0.0), (1, 90.0)] {
                let t = Time(s * mish_core::time::FLICKS_PER_SECOND);
                p.set_key(Keyframe::linear(t, Value::Scalar(v), 1));
            }
        }
        l.shapes.push_back(Shape::new(Id(5), "Star", kind));
        let mut all = mish_core::property::PropGroup::default();
        all.0.insert("5".into(), PropNode::Group(own));
        l.props.0.insert(props::SHAPES.into(), PropNode::Group(all));
        l
    }

    fn count(l: &Layer, frames: i64) -> (usize, usize) {
        let comp = CompSettings {
            duration: mish_core::FrameRate::FPS_30.frame_to_time(frames),
            ..crate::dialogs::default_comp()
        };
        let items = [Item::Shape(Id(5))].into();
        let (all, chosen) = to_paths(AT, l, &items, &comp);
        assert_eq!(chosen, [Item::Shape(Id(5))]);
        let keys = all.iter().filter(|c| matches!(c, Command::SetKey { .. }));
        (all.len(), keys.count())
    }

    #[test]
    fn a_figure_that_changes_gets_a_keyframe_in_every_frame() {
        assert_eq!(count(&star(false), 300), (2, 0));
        let (all, keys) = count(&star(true), 300);
        assert!((30..=61).contains(&keys), "{keys}");
        assert_eq!(all, keys + 2);
        assert!(!can(&star(true), &[Item::Shape(Id(9))].into()));
    }
}
