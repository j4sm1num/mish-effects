// SPDX-License-Identifier: GPL-3.0-only
//! User settings: language, theme, interface scale and shortcut changes.
//!
//! Kept by eframe in the system's settings folder (`mish-effects`), as JSON under one key.
//! Unknown or broken values fall back to defaults field by field, so a settings file from a
//! newer or older version never stops the program from starting.

use crate::i18n::Lang;
use crate::theme::Theme;
use crate::workspace::Workspaces;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Storage key of the settings JSON.
const KEY: &str = "settings";
/// Storage key of the theme before settings existed (phase 3 builds).
const OLD_THEME_KEY: &str = "theme";

pub const SCALE_MIN: f32 = 1.0;
pub const SCALE_MAX: f32 = 3.0;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `None` follows the system language.
    pub language: Option<Lang>,
    pub theme: Theme,
    /// Interface scale on top of the screen's own, 1.0 to 3.0.
    pub scale: f32,
    /// Shortcuts that differ from the MISH scheme: action id to chords.
    pub shortcuts: BTreeMap<String, Vec<String>>,
    /// How the panels are laid out.
    pub workspaces: Workspaces,
    /// The first-run questions were answered.
    pub welcomed: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            language: None,
            theme: Theme::Graphite,
            scale: 1.0,
            shortcuts: BTreeMap::new(),
            workspaces: Workspaces::default(),
            welcomed: false,
        }
    }
}

impl Settings {
    pub fn load(storage: &dyn eframe::Storage) -> Settings {
        let mut s = match storage.get_string(KEY) {
            Some(json) => Settings::from_json(&json),
            None => {
                let mut s = Settings::default();
                if let Some(t) = storage
                    .get_string(OLD_THEME_KEY)
                    .and_then(|k| Theme::from_key(&k))
                {
                    s.theme = t;
                }
                s
            }
        };
        s.scale = s.scale.clamp(SCALE_MIN, SCALE_MAX);
        s
    }

    pub fn store(&self, storage: &mut dyn eframe::Storage) {
        if let Ok(json) = serde_json::to_string(self) {
            storage.set_string(KEY, json);
        }
    }

    /// Read settings, keeping every field that parses and defaulting the rest.
    pub fn from_json(json: &str) -> Settings {
        let Ok(serde_json::Value::Object(map)) = serde_json::from_str::<serde_json::Value>(json)
        else {
            return Settings::default();
        };
        let mut s = Settings::default();
        let field = |name: &str| map.get(name).cloned();
        if let Some(v) = field("language") {
            s.language = serde_json::from_value(v).unwrap_or(None);
        }
        if let Some(t) = field("theme").and_then(|v| serde_json::from_value(v).ok()) {
            s.theme = t;
        }
        if let Some(v) = field("scale").and_then(|v| v.as_f64()) {
            s.scale = (v as f32).clamp(SCALE_MIN, SCALE_MAX);
        }
        if let Some(v) = field("shortcuts").and_then(|v| serde_json::from_value(v).ok()) {
            s.shortcuts = v;
        }
        if let Some(v) = field("workspaces").and_then(|v| serde_json::from_value(v).ok()) {
            s.workspaces = v;
        }
        if let Some(v) = field("welcomed").and_then(|v| v.as_bool()) {
            s.welcomed = v;
        }
        s
    }

    /// The language to show: the chosen one, or the system's.
    pub fn effective_language(&self) -> Lang {
        self.language.unwrap_or_else(Lang::system)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let mut s = Settings {
            language: Some(Lang::Ru),
            theme: Theme::Black,
            scale: 1.5,
            ..Settings::default()
        };
        s.shortcuts
            .insert("app.palette".into(), vec!["Primary+P".into()]);
        s.welcomed = true;
        let json = serde_json::to_string(&s).expect("json");
        assert_eq!(Settings::from_json(&json), s);
    }

    #[test]
    fn broken_fields_fall_back_one_by_one() {
        let s = Settings::from_json(
            r#"{"language":"klingon","theme":"black","scale":9,"shortcuts":5,"welcomed":true}"#,
        );
        assert_eq!(s.language, None);
        assert_eq!(s.theme, Theme::Black);
        assert_eq!(s.scale, SCALE_MAX);
        assert!(s.shortcuts.is_empty());
        assert!(s.welcomed);
        assert_eq!(Settings::from_json("not json"), Settings::default());
        assert_eq!(Settings::from_json("[]"), Settings::default());
    }
}
