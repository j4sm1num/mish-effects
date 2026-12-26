// SPDX-License-Identifier: GPL-3.0-only
//! Keyframes, interpolation, motion paths and property evaluation.
//!
//! Reads the model from `mish-core`; never changes it except by building commands
//! (see [`ops`]).
#![forbid(unsafe_code)]

pub mod arrange;
pub mod curve;
pub mod drawing;
pub mod eval;
pub mod nesting;
pub mod ops;
pub mod parenting;
pub mod spatial;
pub mod text;
pub mod time;
pub mod transform;

pub use eval::{key_times, scalar_at, segment_sides, speed_at, value_at, vec3_at};
pub use time::{comp_time, layer_time, source_seconds};
pub use transform::{Mat4, Transform, transform_at, world_matrix};
