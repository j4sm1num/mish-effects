// SPDX-License-Identifier: GPL-3.0-only
//! Media for the main process: the client of the media helper process.
//!
//! Untrusted files are decoded by `mish-media-helper`, a separate process that links
//! FFmpeg (docs/ARCHITECTURE.md). This crate holds everything the main process needs to
//! use it: the message protocol, shared memory for pixels and samples, the client that
//! restarts a crashed helper, frame conversion to RGBA, and the footage timing rules that
//! turn a source time into a frame number or a sample position.
// Unsafe is permitted here (docs/ARCHITECTURE.md) but every block needs a `// SAFETY:`
// comment and a test. Only `shm`, `sandbox`, `container` and `wire` use it.
#![deny(unsafe_code)]

pub mod client;
#[cfg(windows)]
mod container;
pub mod frame;
pub mod launch;
pub mod proto;
pub mod resample;
pub mod sandbox;
pub mod sequences;
pub mod shm;
pub mod source;
pub mod wire;

pub use client::{Handle, HelperCommand, MediaClient, MediaError, OpenOptions};
pub use frame::{FrameDesc, to_rgba};
pub use proto::{AudioInfo, MediaInfo, VideoInfo};
