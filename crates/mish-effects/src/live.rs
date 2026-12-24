// SPDX-License-Identifier: GPL-3.0-only
//! Shaders that are changed while the program runs, for those who write them.

use crate::Description;
use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::{PoisonError, RwLock};

static CHANGED: RwLock<BTreeMap<&'static str, String>> = RwLock::new(BTreeMap::new());

/// The shader of an effect as it is now.
pub fn shader_text(d: &Description) -> Cow<'static, str> {
    let changed = CHANGED.read().unwrap_or_else(PoisonError::into_inner);
    match changed.get(d.id) {
        Some(text) => Cow::Owned(text.clone()),
        None => Cow::Borrowed(d.shader),
    }
}

/// Another shader for an effect from now on. It has to be a valid one.
pub fn replace_shader(d: &'static Description, text: String) {
    let mut changed = CHANGED.write().unwrap_or_else(PoisonError::into_inner);
    changed.insert(d.id, text);
}

/// Another number for another shader, in this and in later versions of the program: pictures
/// that were made with it are found by it.
pub fn shader_version(d: &Description) -> u64 {
    let changed = CHANGED.read().unwrap_or_else(PoisonError::into_inner);
    let text = changed.get(d.id).map_or(d.shader, String::as_str);
    let shared = crate::shader::SHARED.iter().flat_map(|s| s.bytes());
    shared
        .chain(text.bytes())
        .fold(0xcbf2_9ce4_8422_2325, |h, b| {
            (h ^ u64::from(b)).wrapping_mul(0x0100_0000_01b3)
        })
}
