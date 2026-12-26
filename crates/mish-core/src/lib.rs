// SPDX-License-Identifier: GPL-3.0-only
//! Project model: compositions, layers, properties, time, commands, undo.
//!
//! No GPU and no I/O here. Every change to a project goes through a [`Command`];
//! [`Doc`] keeps the undo history.
#![forbid(unsafe_code)]

pub mod animator;
pub mod command;
pub mod drawing;
pub mod effect;
pub mod frames;
pub mod history;
pub mod layer;
pub mod letters;
pub mod project;
pub mod property;
#[cfg(any(test, feature = "testgen"))]
pub mod testgen;
pub mod time;
pub mod validate;
pub mod value;
pub mod vector;

pub use command::{CmdError, Command, LayerRef};
pub use history::{Doc, Event, Gesture};
pub use layer::{Layer, LayerKind};
pub use project::{Comp, CompSettings, Item, ItemKind, Project};
pub use property::{Ease, Expression, Interp, Keyframe, PropGroup, Property};
pub use time::{FrameRate, Time};
pub use value::{Value, ValueKind};

use serde::{Deserialize, Serialize};
use std::fmt;

/// Identifies an item or a layer. Unique within a project; 0 is never used.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize)]
#[serde(transparent)]
pub struct Id(pub u64);

/// Reads a number or a decimal string: JSON map keys are strings, and inside internally
/// tagged enums serde hands them over as strings even where a number is expected.
impl<'de> Deserialize<'de> for Id {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Id, D::Error> {
        struct V;
        impl serde::de::Visitor<'_> for V {
            type Value = Id;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an id (non-negative integer)")
            }
            fn visit_u64<E: serde::de::Error>(self, v: u64) -> Result<Id, E> {
                Ok(Id(v))
            }
            fn visit_i64<E: serde::de::Error>(self, v: i64) -> Result<Id, E> {
                u64::try_from(v)
                    .map(Id)
                    .map_err(|_| E::custom("negative id"))
            }
            fn visit_str<E: serde::de::Error>(self, v: &str) -> Result<Id, E> {
                // Canonical decimal only, so every id has exactly one spelling.
                match v.parse::<u64>() {
                    Ok(n) if n.to_string() == v => Ok(Id(n)),
                    _ => Err(E::custom(format!("invalid id {v:?}"))),
                }
            }
        }
        d.deserialize_any(V)
    }
}

impl fmt::Display for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{}", self.0)
    }
}
