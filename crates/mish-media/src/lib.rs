// SPDX-License-Identifier: GPL-3.0-only
//! Client and helper process for media decoding and encoding.
//!
//! See docs/ARCHITECTURE.md. Nothing in this crate is user-facing yet; features land in the
//! phase that owns them and are tracked in docs/PARITY.md.
// Unsafe is permitted here (docs/ARCHITECTURE.md) but every block needs a `// SAFETY:` comment and a test.
#![deny(unsafe_code)]
