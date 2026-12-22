// SPDX-License-Identifier: GPL-3.0-only
//! Property values.

use crate::Id;
use serde::{Deserialize, Serialize};

/// A Bezier path (masks, shapes, path properties). Tangents are relative to their vertex.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct BezierPath {
    pub vertices: Vec<[f64; 2]>,
    pub in_tangents: Vec<[f64; 2]>,
    pub out_tangents: Vec<[f64; 2]>,
    pub closed: bool,
    /// How far the edge of a mask is soft at each vertex, outwards, or inwards if it is
    /// negative; in between it goes over smoothly. Empty if it is hard all around.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub feather: Vec<f64>,
}

impl BezierPath {
    pub fn is_well_formed(&self) -> bool {
        self.in_tangents.len() == self.vertices.len()
            && self.out_tangents.len() == self.vertices.len()
            && (self.feather.is_empty() || self.feather.len() == self.vertices.len())
            && self.feather.iter().all(|v| v.is_finite())
            && self
                .vertices
                .iter()
                .chain(&self.in_tangents)
                .chain(&self.out_tangents)
                .flatten()
                .all(|v| v.is_finite())
    }

    /// How far the edge is soft at vertex `i`.
    pub fn feather_at(&self, i: usize) -> f64 {
        self.feather.get(i).copied().unwrap_or(0.0)
    }

    /// Say how far it is soft at vertex `i`.
    pub fn set_feather(&mut self, i: usize, to: f64) {
        self.feather.resize(self.vertices.len(), 0.0);
        if let Some(v) = self.feather.get_mut(i) {
            *v = to;
        }
        if self.feather.iter().all(|v| *v == 0.0) {
            self.feather.clear();
        }
    }

    /// Between vertices `i` and `j`, at `t` of the way.
    pub fn feather_between(&self, i: usize, j: usize, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        let (a, b) = (self.feather_at(i), self.feather_at(j));
        a + (b - a) * t * t * (3.0 - 2.0 * t)
    }
}

/// A colour at a place of a gradient, 0 at its start and 1 at its end. Colours are like those
/// of [`Value::Color`].
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct GradientStop {
    pub at: f64,
    pub color: [f64; 4],
}

/// Colours along a line, by their places. Before the first and after the last one their
/// colours go on.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Gradient {
    pub stops: Vec<GradientStop>,
}

impl Gradient {
    pub fn is_well_formed(&self) -> bool {
        let finite = |s: &GradientStop| s.at.is_finite() && s.color.iter().all(|c| c.is_finite());
        !self.stops.is_empty()
            && self.stops.iter().all(finite)
            && self.stops.windows(2).all(|w| w[0].at <= w[1].at)
    }

    /// The colour at place `at`.
    pub fn color_at(&self, at: f64) -> [f64; 4] {
        // The last one of several stops at the same place counts from there on.
        let next = self.stops.partition_point(|s| s.at <= at);
        let before = next.checked_sub(1).and_then(|i| self.stops.get(i));
        match (before, self.stops.get(next)) {
            (Some(a), Some(b)) => {
                let f = (at - a.at) / (b.at - a.at);
                [0, 1, 2, 3].map(|i| a.color[i] + (b.color[i] - a.color[i]) * f)
            }
            (Some(s), None) | (None, Some(s)) => s.color,
            (None, None) => [0.0; 4],
        }
    }
}

/// The value of a property.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", content = "v", rename_all = "snake_case")]
pub enum Value {
    Scalar(f64),
    Vec2([f64; 2]),
    Vec3([f64; 3]),
    /// Non-linear RGBA, 0..1 (values outside are allowed for 32-bit work).
    Color([f64; 4]),
    Path(BezierPath),
    Gradient(Gradient),
    Text(String),
    /// Index into a fixed menu (blend mode, light type...).
    Enum(u32),
    /// A layer in the same composition, or none.
    Layer(Option<Id>),
}

/// The kind of a value, fixed for each property.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueKind {
    Scalar,
    Vec2,
    Vec3,
    Color,
    Path,
    Gradient,
    Text,
    Enum,
    Layer,
}

impl ValueKind {
    /// Number of numeric components, or 0 for kinds that do not interpolate numerically.
    pub fn dims(self) -> usize {
        match self {
            ValueKind::Scalar => 1,
            ValueKind::Vec2 => 2,
            ValueKind::Vec3 => 3,
            ValueKind::Color => 4,
            _ => 0,
        }
    }
}

impl Value {
    pub fn kind(&self) -> ValueKind {
        match self {
            Value::Scalar(_) => ValueKind::Scalar,
            Value::Vec2(_) => ValueKind::Vec2,
            Value::Vec3(_) => ValueKind::Vec3,
            Value::Color(_) => ValueKind::Color,
            Value::Path(_) => ValueKind::Path,
            Value::Gradient(_) => ValueKind::Gradient,
            Value::Text(_) => ValueKind::Text,
            Value::Enum(_) => ValueKind::Enum,
            Value::Layer(_) => ValueKind::Layer,
        }
    }

    /// Finite numbers and well-formed paths. JSON cannot store NaN, and NaN poisons rendering.
    pub fn is_valid(&self) -> bool {
        match self {
            Value::Path(p) => p.is_well_formed(),
            Value::Gradient(g) => g.is_well_formed(),
            _ => self.components().iter().all(|c| c.is_finite()),
        }
    }

    /// Numeric components (empty for non-numeric kinds).
    pub fn components(&self) -> Vec<f64> {
        match self {
            Value::Scalar(v) => vec![*v],
            Value::Vec2(v) => v.to_vec(),
            Value::Vec3(v) => v.to_vec(),
            Value::Color(v) => v.to_vec(),
            _ => Vec::new(),
        }
    }

    /// Build a numeric value of `kind` from components; missing components are 0.
    pub fn from_components(kind: ValueKind, c: &[f64]) -> Option<Value> {
        let g = |i: usize| c.get(i).copied().unwrap_or(0.0);
        Some(match kind {
            ValueKind::Scalar => Value::Scalar(g(0)),
            ValueKind::Vec2 => Value::Vec2([g(0), g(1)]),
            ValueKind::Vec3 => Value::Vec3([g(0), g(1), g(2)]),
            ValueKind::Color => Value::Color([g(0), g(1), g(2), g(3)]),
            _ => return None,
        })
    }
}
