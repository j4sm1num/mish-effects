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
}

impl BezierPath {
    pub fn is_well_formed(&self) -> bool {
        self.in_tangents.len() == self.vertices.len()
            && self.out_tangents.len() == self.vertices.len()
            && self
                .vertices
                .iter()
                .chain(&self.in_tangents)
                .chain(&self.out_tangents)
                .flatten()
                .all(|v| v.is_finite())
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
            Value::Text(_) => ValueKind::Text,
            Value::Enum(_) => ValueKind::Enum,
            Value::Layer(_) => ValueKind::Layer,
        }
    }

    /// Finite numbers and well-formed paths. JSON cannot store NaN, and NaN poisons rendering.
    pub fn is_valid(&self) -> bool {
        match self {
            Value::Path(p) => p.is_well_formed(),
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
