// SPDX-License-Identifier: GPL-3.0-only
//! User settings: language, theme, scale, fonts, shortcut changes and the rest.
//!
//! Kept by eframe in the system's settings folder (`mish-effects`), as JSON under one key.
//! Unknown or broken values fall back to defaults field by field, so a settings file from a
//! newer or older version never stops the program from starting.

use crate::cache_settings::Limits;
use crate::i18n::Lang;
use crate::theme::Theme;
use crate::updates;
use crate::workspace::Workspaces;
use mish_core::Time;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Storage key of the settings JSON.
pub const KEY: &str = "settings";
/// Storage key of the theme before settings existed (phase 3 builds).
const OLD_THEME_KEY: &str = "theme";

pub const SCALE_MIN: f32 = 1.0;
pub const SCALE_MAX: f32 = 3.0;

/// The size of most of the text of the interface, in points.
pub const TEXT_POINTS: f32 = 13.0;
/// How large it can be beside everything else, as a part of that: from 10 to 17 points. More
/// does not fit the rows: then the scale is what to change.
pub const TEXT_MIN: f32 = 10.0 / TEXT_POINTS;
pub const TEXT_MAX: f32 = 17.0 / TEXT_POINTS;

/// Minutes between earlier versions of a project that can be chosen; 0 keeps only those
/// that were saved.
pub const VERSION_MINUTES: [u32; 5] = [0, 1, 5, 15, 30];

/// What playback runs over.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PlayRange {
    #[default]
    WorkArea,
    Whole,
    /// From the current time to the end of the work area, or of the composition when the
    /// work area ended before.
    FromHere,
}

impl PlayRange {
    pub const ALL: [PlayRange; 3] = [PlayRange::WorkArea, PlayRange::Whole, PlayRange::FromHere];

    pub fn name_key(self) -> &'static str {
        match self {
            PlayRange::WorkArea => "preview-range-work-area",
            PlayRange::Whole => "preview-range-whole",
            PlayRange::FromHere => "preview-range-from-here",
        }
    }

    /// The times to play, for a composition of `duration` with this work area and `now`.
    pub fn of(self, work: [Time; 2], duration: Time, now: Time) -> [Time; 2] {
        match self {
            PlayRange::WorkArea => work,
            PlayRange::Whole => [Time::ZERO, duration],
            PlayRange::FromHere => [now, if now < work[1] { work[1] } else { duration }],
        }
    }
}

/// How compositions play and are drawn in the viewer: the Preview panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Preview {
    pub range: PlayRange,
    pub repeat: bool,
    pub sound: bool,
    /// Render at 1/n of the size; 0 follows the zoom.
    pub downsample: u32,
    /// Coarser while something is dragged, if frames take long.
    pub adaptive: bool,
    /// Render frames ahead while nothing is done.
    pub ahead: bool,
}

impl Preview {
    pub const RESOLUTIONS: [u32; 5] = [0, 1, 2, 4, 8];
}

impl Default for Preview {
    fn default() -> Preview {
        Preview {
            range: PlayRange::WorkArea,
            repeat: true,
            sound: true,
            downsample: 0,
            adaptive: true,
            ahead: true,
        }
    }
}

/// What the timeline shows of each layer.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Columns {
    /// Shy, collapse, motion blur, adjustment and guide.
    pub switches: bool,
    /// Blending mode, matte and parent.
    pub modes: bool,
    /// The time each layer takes to draw.
    pub times: bool,
    /// Width of the names, in points.
    pub names: f32,
}

impl Columns {
    fn checked(mut self) -> Columns {
        if !(40.0..=2000.0).contains(&self.names) {
            self.names = Columns::default().names;
        }
        self
    }
}

impl Default for Columns {
    fn default() -> Columns {
        Columns {
            switches: true,
            modes: false,
            times: false,
            names: 164.0,
        }
    }
}

/// What the interface is written with.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Letters {
    /// A font family of this computer; `None` is the program's own.
    pub font: Option<String>,
    /// The same for numbers and timecode.
    pub numbers: Option<String>,
    /// [`TEXT_MIN`] to [`TEXT_MAX`].
    pub size: f32,
}

impl Default for Letters {
    fn default() -> Letters {
        Letters {
            font: None,
            numbers: None,
            size: 1.0,
        }
    }
}

impl Letters {
    fn checked(mut self) -> Letters {
        self.size = if self.size.is_finite() {
            self.size.clamp(TEXT_MIN, TEXT_MAX)
        } else {
            1.0
        };
        self
    }
}

/// What the image lies on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Surround {
    /// A grey as light as the theme.
    #[default]
    Theme,
    Black,
    /// The grey that is half as light as white to the eye.
    Grey,
    White,
}

impl Surround {
    pub const ALL: [Surround; 4] = [
        Surround::Theme,
        Surround::Black,
        Surround::Grey,
        Surround::White,
    ];

    pub fn name_key(self) -> &'static str {
        match self {
            Surround::Theme => "settings-surround-theme",
            Surround::Black => "settings-surround-black",
            Surround::Grey => "settings-surround-grey",
            Surround::White => "settings-surround-white",
        }
    }
}

/// How soon a control under the pointer says what it is for.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Tips {
    AtOnce,
    #[default]
    Soon,
    Late,
}

impl Tips {
    pub const ALL: [Tips; 3] = [Tips::AtOnce, Tips::Soon, Tips::Late];

    pub fn name_key(self) -> &'static str {
        match self {
            Tips::AtOnce => "settings-tips-at-once",
            Tips::Soon => "settings-tips-soon",
            Tips::Late => "settings-tips-late",
        }
    }

    pub fn seconds(self) -> f32 {
        match self {
            Tips::AtOnce => 0.0,
            Tips::Soon => 0.5,
            Tips::Late => 1.5,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// `None` follows the system language.
    pub language: Option<Lang>,
    pub theme: Theme,
    /// Interface scale on top of the screen's own, 1.0 to 3.0.
    pub scale: f32,
    /// The scale the window was closed with: less than `scale` if it had no room for it.
    pub drawn_scale: f32,
    pub letters: Letters,
    /// Windows and menus fade in, lists glide.
    pub motion: bool,
    /// Scroll bars are there without the pointer over them.
    pub scroll_bars: bool,
    pub tips: Tips,
    pub surround: Surround,
    /// Start with the project that was open last.
    pub reopen: bool,
    pub last_project: Option<String>,
    /// Shortcuts that differ from the MISH scheme: action id to chords.
    pub shortcuts: BTreeMap<String, Vec<String>>,
    /// How the panels are laid out.
    pub workspaces: Workspaces,
    /// The first-run questions were answered.
    pub welcomed: bool,
    pub preview: Preview,
    pub columns: Columns,
    /// When to look for updates; `None` until the user has said.
    pub updates: Option<updates::Mode>,
    /// Keep a version of a changed project this often; one of [`VERSION_MINUTES`].
    pub version_minutes: u32,
    /// How much finished frames may take.
    pub cache: Limits,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            language: None,
            theme: Theme::Graphite,
            scale: 1.0,
            drawn_scale: 1.0,
            letters: Letters::default(),
            motion: true,
            scroll_bars: false,
            tips: Tips::default(),
            surround: Surround::default(),
            reopen: false,
            last_project: None,
            shortcuts: BTreeMap::new(),
            workspaces: Workspaces::default(),
            welcomed: false,
            preview: Preview::default(),
            columns: Columns::default(),
            updates: None,
            version_minutes: 5,
            cache: Limits::default(),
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
        s.drawn_scale = field("drawn_scale")
            .and_then(|v| v.as_f64())
            .map_or(s.scale, |v| (v as f32).clamp(SCALE_MIN, SCALE_MAX));
        if let Some(l) = field("letters").and_then(|v| serde_json::from_value::<Letters>(v).ok()) {
            s.letters = l.checked();
        }
        for (name, on) in [
            ("motion", &mut s.motion),
            ("scroll_bars", &mut s.scroll_bars),
            ("reopen", &mut s.reopen),
        ] {
            if let Some(v) = field(name).and_then(|v| v.as_bool()) {
                *on = v;
            }
        }
        if let Some(v) = field("tips").and_then(|v| serde_json::from_value(v).ok()) {
            s.tips = v;
        }
        if let Some(v) = field("surround").and_then(|v| serde_json::from_value(v).ok()) {
            s.surround = v;
        }
        if let Some(v) = field("last_project") {
            s.last_project = serde_json::from_value(v).unwrap_or(None);
        }
        if let Some(c) = field("columns").and_then(|v| serde_json::from_value::<Columns>(v).ok()) {
            s.columns = c.checked();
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
        if let Some(v) = field("preview").and_then(|v| serde_json::from_value(v).ok()) {
            s.preview = v;
            if !Preview::RESOLUTIONS.contains(&s.preview.downsample) {
                s.preview.downsample = 0;
            }
        }
        if let Some(v) = field("updates") {
            s.updates = serde_json::from_value(v).unwrap_or(None);
        }
        let minutes = field("version_minutes").and_then(|v| v.as_u64());
        if let Some(m) = VERSION_MINUTES
            .iter()
            .find(|m| Some(u64::from(**m)) == minutes)
        {
            s.version_minutes = *m;
        }
        if let Some(l) = field("cache").and_then(|v| serde_json::from_value::<Limits>(v).ok()) {
            s.cache = l.checked();
        }
        s
    }

    /// Every first-run question has an answer, also those that came with a newer version.
    pub fn answered(&self) -> bool {
        self.welcomed && self.updates.is_some()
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
            drawn_scale: 1.25,
            letters: Letters {
                font: Some("Georgia".into()),
                numbers: Some("Menlo".into()),
                size: 1.1,
            },
            motion: false,
            scroll_bars: true,
            tips: Tips::Late,
            surround: Surround::Grey,
            reopen: true,
            last_project: Some("/films/a.mish".into()),
            columns: Columns {
                switches: false,
                modes: true,
                times: true,
                names: 220.0,
            },
            ..Settings::default()
        };
        s.shortcuts
            .insert("app.palette".into(), vec!["Primary+P".into()]);
        s.welcomed = true;
        assert!(!s.answered(), "nobody chose how to look for updates");
        s.version_minutes = 0;
        s.cache.disk = 0;
        s.updates = Some(updates::Mode::AtStart);
        assert!(s.answered());
        let json = serde_json::to_string(&s).expect("json");
        assert_eq!(Settings::from_json(&json), s);
    }

    #[test]
    fn broken_fields_fall_back_one_by_one() {
        let s = Settings::from_json(
            r#"{"language":"klingon","theme":"black","scale":9,"shortcuts":5,"welcomed":true,"updates":"hourly","version_minutes":7,"cache":{"video":3,"memory":4096}}"#,
        );
        assert_eq!(s.language, None);
        assert_eq!(s.theme, Theme::Black);
        assert_eq!(s.scale, SCALE_MAX);
        assert!(s.shortcuts.is_empty());
        assert!(s.welcomed);
        assert_eq!(s.updates, None);
        assert_eq!(s.version_minutes, 5);
        let cache = Limits {
            memory: 4096,
            ..Limits::default()
        };
        assert_eq!(s.cache, cache);
        let s = Settings::from_json(
            r#"{"scale":2,"letters":{"font":"Georgia","size":7},"tips":"never","surround":"grey","motion":3,"last_project":[],"columns":{"names":-5,"modes":true}}"#,
        );
        assert_eq!((s.scale, s.drawn_scale), (2.0, 2.0));
        assert_eq!(s.letters.font.as_deref(), Some("Georgia"));
        assert_eq!(s.letters.size, TEXT_MAX);
        assert_eq!((s.tips, s.surround), (Tips::Soon, Surround::Grey));
        assert!(s.motion && s.last_project.is_none());
        assert_eq!((s.columns.names, s.columns.modes), (164.0, true));
        assert_eq!(Settings::from_json("not json"), Settings::default());
        assert_eq!(Settings::from_json("[]"), Settings::default());
    }
}
