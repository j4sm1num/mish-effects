// SPDX-License-Identifier: GPL-3.0-only
//! Effects on a layer.
//!
//! A layer keeps the list of its effects; what can be animated is with its other properties,
//! `effects.<id>.<parameter>`, as for masks and shapes. The model does not know what an
//! effect does or which parameters it has: that is described in `mish-effects`. So a project
//! with an effect that this build lacks is read, kept and saved as it is.

use crate::Id;
use crate::layer::props;
use serde::{Deserialize, Serialize};

/// A layer with more effects than this is refused.
pub const MAX_EFFECTS: usize = 256;

/// The longest name of a kind of effect, in bytes.
pub const MAX_KIND: usize = 64;

/// The parameter of an effect that has this name is the path of a file, if it is a text. In a
/// project it is stored and collected like the paths of footage.
pub const FILE: &str = "file";

/// An effect of a layer. Its parameters are properties.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Effect {
    /// Unique among the effects of the layer.
    pub id: Id,
    /// Which effect it is: the name its description has. It never changes.
    pub kind: String,
    /// What the user called it. Empty: the name of the effect in the language of the program.
    pub name: String,
    pub enabled: bool,
}

impl Effect {
    pub fn new(id: Id, kind: impl Into<String>) -> Effect {
        Effect {
            id,
            kind: kind.into(),
            name: String::new(),
            enabled: true,
        }
    }

    /// The path of one of the parameters of effect `id` in its layer.
    pub fn prop(id: Id, name: &str) -> Vec<String> {
        vec![props::EFFECTS.to_owned(), id.0.to_string(), name.to_owned()]
    }
}

/// Names of effects and of their parameters: lower case letters, digits, `_`, and dots
/// between the parts.
pub fn is_kind(name: &str) -> bool {
    let part = |p: &str| {
        !p.is_empty()
            && p.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
    };
    name.len() <= MAX_KIND && name.split('.').all(part)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_are_plain_names() {
        for good in ["tint", "gaussian_blur", "org.example.glow2"] {
            assert!(is_kind(good), "{good}");
        }
        let long = "x".repeat(MAX_KIND + 1);
        for bad in ["", ".", "a..b", "Tint", "a b", "a/b", "тон", &long] {
            assert!(!is_kind(bad), "{bad}");
        }
    }
}
