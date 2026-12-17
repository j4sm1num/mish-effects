// SPDX-License-Identifier: GPL-3.0-only
//! Project model: compositions, layers, properties, time, commands, undo.
//!
//! This crate has no GPU and no I/O (docs/ARCHITECTURE.md). Phase 0 holds only the time
//! representation, because it is expensive to change later (docs/ARCHITECTURE.md).
#![forbid(unsafe_code)]

pub mod time;

pub use time::{FrameRate, Time};
