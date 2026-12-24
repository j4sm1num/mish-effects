// SPDX-License-Identifier: GPL-3.0-only
//! Properties, keyframes and the property tree.
//!
//! This module holds data only. Evaluation (interpolation, roving, motion paths)
//! lives in `mish-anim`.

use crate::time::Time;
use crate::value::{Value, ValueKind};
use imbl::{OrdMap, Vector};
use serde::{Deserialize, Serialize};

/// Interpolation on one side of a keyframe.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Interp {
    Linear,
    Bezier,
    Hold,
}

/// Temporal ease on one side of a keyframe, for one dimension.
///
/// `speed` is in value units per second (for spatial properties: along the path).
/// `influence` is a fraction of the segment duration, 0.001..=1 (0.1 % to 100 %).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Ease {
    pub speed: f64,
    pub influence: f64,
}

impl Ease {
    pub const MIN_INFLUENCE: f64 = 0.001;
    /// The default influence of a new Bezier key (1/6 of the segment).
    pub const DEFAULT_INFLUENCE: f64 = 1.0 / 6.0;

    pub const fn new(speed: f64, influence: f64) -> Ease {
        Ease { speed, influence }
    }

    pub fn is_valid(&self) -> bool {
        self.speed.is_finite()
            && self.influence.is_finite()
            && (0.0..=1.0).contains(&self.influence)
    }

    /// Influence clamped to the usable range.
    pub fn clamped_influence(&self) -> f64 {
        self.influence.clamp(Ease::MIN_INFLUENCE, 1.0)
    }
}

impl Default for Ease {
    fn default() -> Ease {
        Ease {
            speed: 0.0,
            influence: Ease::DEFAULT_INFLUENCE,
        }
    }
}

/// A keyframe.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Keyframe {
    pub time: Time,
    pub value: Value,
    pub in_interp: Interp,
    pub out_interp: Interp,
    /// One entry per temporal dimension: 1 for scalar and spatial properties,
    /// the value's dimension count for other multi-dimensional properties.
    pub in_ease: Vec<Ease>,
    pub out_ease: Vec<Ease>,
    /// Temporal auto Bezier: speeds are derived from the neighbours.
    pub auto_bezier: bool,
    /// Temporal continuous Bezier: incoming and outgoing speeds are equal.
    pub continuous: bool,
    /// Roving: the time is derived so that speed is constant along the motion path.
    pub roving: bool,
    /// Spatial tangents, relative to the value (spatial properties only).
    pub spatial_in: [f64; 3],
    pub spatial_out: [f64; 3],
    /// Spatial auto Bezier: tangents are derived from the neighbours.
    pub spatial_auto: bool,
}

impl Keyframe {
    /// A linear keyframe with zero tangents.
    pub fn linear(time: Time, value: Value, temporal_dims: usize) -> Keyframe {
        Keyframe {
            time,
            value,
            in_interp: Interp::Linear,
            out_interp: Interp::Linear,
            in_ease: vec![Ease::default(); temporal_dims],
            out_ease: vec![Ease::default(); temporal_dims],
            auto_bezier: false,
            continuous: false,
            roving: false,
            spatial_in: [0.0; 3],
            spatial_out: [0.0; 3],
            spatial_auto: false,
        }
    }

    pub fn with_interp(mut self, interp: Interp) -> Keyframe {
        self.in_interp = interp;
        self.out_interp = interp;
        self
    }

    pub fn is_valid(&self, kind: ValueKind, spatial: bool) -> bool {
        let dims = temporal_dims(kind, spatial);
        self.value.kind() == kind
            && self.value.is_valid()
            && self.in_ease.len() == dims
            && self.out_ease.len() == dims
            && self
                .in_ease
                .iter()
                .chain(&self.out_ease)
                .all(Ease::is_valid)
            && self
                .spatial_in
                .iter()
                .chain(&self.spatial_out)
                .all(|v| v.is_finite())
    }
}

/// Number of independent temporal ease curves for a property.
pub fn temporal_dims(kind: ValueKind, spatial: bool) -> usize {
    if spatial { 1 } else { kind.dims().max(1) }
}

/// The longest text of an expression, in bytes.
pub const MAX_EXPRESSION: usize = 256 * 1024;

/// A script that gives the value of a property at every time. `mish-expr` runs it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Expression {
    pub text: String,
    /// Off: the text is kept, and the property has the value of its keys.
    pub enabled: bool,
}

impl Expression {
    pub fn new(text: impl Into<String>) -> Expression {
        Expression {
            text: text.into(),
            enabled: true,
        }
    }
}

/// An animatable property. Keys are sorted by time, at most one per time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Property {
    pub kind: ValueKind,
    /// Spatial properties (position, anchor point) move along a path with tangents.
    pub spatial: bool,
    /// The value when there are no keys.
    pub value: Value,
    pub keys: Vector<Keyframe>,
    // Added in schema 10.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expression: Option<Box<Expression>>,
}

impl Property {
    pub fn new(value: Value) -> Property {
        Property {
            kind: value.kind(),
            spatial: false,
            value,
            keys: Vector::new(),
            expression: None,
        }
    }

    pub fn spatial(value: Value) -> Property {
        Property {
            spatial: true,
            ..Property::new(value)
        }
    }

    /// The text of its expression, if it is switched on and not blank.
    pub fn live_expression(&self) -> Option<&str> {
        let e = self.expression.as_ref().filter(|e| e.enabled)?;
        (!e.text.trim().is_empty()).then_some(e.text.as_str())
    }

    pub fn is_animated(&self) -> bool {
        !self.keys.is_empty()
    }

    pub fn temporal_dims(&self) -> usize {
        temporal_dims(self.kind, self.spatial)
    }

    /// Index of the key exactly at `time`.
    pub fn key_at(&self, time: Time) -> Option<usize> {
        self.keys.binary_search_by(|k| k.time.cmp(&time)).ok()
    }

    /// Insert a key, replacing one at the same time.
    pub fn set_key(&mut self, key: Keyframe) {
        match self.keys.binary_search_by(|k| k.time.cmp(&key.time)) {
            Ok(i) => {
                self.keys.set(i, key);
            }
            Err(i) => self.keys.insert(i, key),
        }
    }

    pub fn remove_key(&mut self, time: Time) -> Option<Keyframe> {
        self.key_at(time).map(|i| self.keys.remove(i))
    }
}

/// Properties deeper in groups than this are refused: a project file with them could not be
/// read again, and a journal could ask for more than the stack holds.
pub const MAX_PROP_DEPTH: usize = 16;

/// A node of the property tree.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PropNode {
    Group(PropGroup),
    Prop(Property),
}

/// A named group of properties, ordered by name for a stable file format.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct PropGroup(pub OrdMap<String, PropNode>);

impl PropGroup {
    pub fn get(&self, path: &[String]) -> Option<&Property> {
        let (first, rest) = path.split_first()?;
        match (self.0.get(first)?, rest.is_empty()) {
            (PropNode::Prop(p), true) => Some(p),
            (PropNode::Group(g), false) => g.get(rest),
            _ => None,
        }
    }

    pub fn get_mut(&mut self, path: &[String]) -> Option<&mut Property> {
        let (first, rest) = path.split_first()?;
        match (self.0.get_mut(first)?, rest.is_empty()) {
            (PropNode::Prop(p), true) => Some(p),
            (PropNode::Group(g), false) => g.get_mut(rest),
            _ => None,
        }
    }

    /// Insert a property, creating groups on the way. Replaces an existing node.
    pub fn insert(&mut self, path: &[String], prop: Property) {
        let Some((first, rest)) = path.split_first() else {
            return;
        };
        if rest.is_empty() {
            self.0.insert(first.clone(), PropNode::Prop(prop));
            return;
        }
        let node = self
            .0
            .entry(first.clone())
            .or_insert_with(|| PropNode::Group(PropGroup::default()));
        if let PropNode::Prop(_) = node {
            *node = PropNode::Group(PropGroup::default());
        }
        if let PropNode::Group(g) = node {
            g.insert(rest, prop);
        }
    }

    pub fn remove(&mut self, path: &[String]) -> Option<PropNode> {
        let (first, rest) = path.split_first()?;
        if rest.is_empty() {
            return self.0.remove(first);
        }
        match self.0.get_mut(first)? {
            PropNode::Group(g) => g.remove(rest),
            PropNode::Prop(_) => None,
        }
    }

    /// How many names the longest path has, one to an empty group included.
    pub fn depth(&self) -> usize {
        let below = |node: &PropNode| match node {
            PropNode::Prop(_) => 1,
            PropNode::Group(g) => 1 + g.depth(),
        };
        self.0.values().map(below).max().unwrap_or(0)
    }

    /// All properties with their paths, depth first in name order.
    pub fn walk(&self) -> Vec<(Vec<String>, &Property)> {
        let mut out = Vec::new();
        self.walk_into(&mut Vec::new(), &mut out);
        out
    }

    fn walk_into<'a>(
        &'a self,
        prefix: &mut Vec<String>,
        out: &mut Vec<(Vec<String>, &'a Property)>,
    ) {
        for (name, node) in &self.0 {
            prefix.push(name.clone());
            match node {
                PropNode::Prop(p) => out.push((prefix.clone(), p)),
                PropNode::Group(g) => g.walk_into(prefix, out),
            }
            prefix.pop();
        }
    }
}

/// Build a property path from string slices.
pub fn path(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|s| (*s).to_owned()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_stay_sorted_and_unique() {
        let mut p = Property::new(Value::Scalar(0.0));
        for t in [30, 10, 20, 10] {
            p.set_key(Keyframe::linear(Time(t), Value::Scalar(t as f64), 1));
        }
        let times: Vec<i64> = p.keys.iter().map(|k| k.time.0).collect();
        assert_eq!(times, [10, 20, 30]);
        assert!(p.remove_key(Time(20)).is_some());
        assert!(p.remove_key(Time(20)).is_none());
    }

    #[test]
    fn tree_paths() {
        let mut g = PropGroup::default();
        g.insert(
            &path(&["transform", "opacity"]),
            Property::new(Value::Scalar(100.0)),
        );
        g.insert(
            &path(&["transform", "position"]),
            Property::spatial(Value::Vec3([0.0; 3])),
        );
        assert!(g.get(&path(&["transform", "opacity"])).is_some());
        assert!(
            g.get(&path(&["transform"])).is_none(),
            "a group is not a property"
        );
        assert_eq!(g.walk().len(), 2);
        assert!(g.remove(&path(&["transform", "opacity"])).is_some());
        assert_eq!(g.walk().len(), 1);
    }
}
