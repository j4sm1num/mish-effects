// SPDX-License-Identifier: GPL-3.0-only
//! How letters are written beyond their font and size: as capitals, above or below the line,
//! with the features of the font and along its axes.

/// Whether small letters are written as capitals.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Case {
    #[default]
    AsWritten,
    /// Small ones, from the font if it has them.
    Small,
    Capitals,
}

/// Whether letters stand on the line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Place {
    #[default]
    Line,
    Above,
    Below,
}

/// Small capitals that the font does not have are capitals of this size.
pub(crate) const SMALL: f64 = 0.7;
/// The size of letters above and below the line, and how far off it they are, in parts of the
/// size of the others.
pub(crate) const RAISED: f64 = 0.583;
pub(crate) const RISE: f64 = 0.333;

impl Case {
    /// By the number that projects have for it.
    pub fn from_index(i: u32) -> Case {
        match i {
            1 => Case::Small,
            2 => Case::Capitals,
            _ => Case::AsWritten,
        }
    }
}

impl Place {
    pub fn from_index(i: u32) -> Place {
        match i {
            1 => Place::Above,
            2 => Place::Below,
            _ => Place::Line,
        }
    }

    /// The size of the letters, and how far they are raised, in parts of the size asked for.
    pub(crate) fn measures(self) -> (f64, f64) {
        match self {
            Place::Line => (1.0, 0.0),
            Place::Above => (RAISED, RISE),
            Place::Below => (RAISED, -RISE),
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Look {
    pub case: Case,
    pub place: Place,
    /// Which features of the font are on or off, as [`switch`] writes them.
    pub features: String,
    /// Where on the axes of a variable font, by their tags. The others are where the style of
    /// the font has them.
    pub axes: Vec<([u8; 4], f64)>,
}

impl Look {
    /// What tells looks apart, for [`crate::Style::key`].
    pub(crate) fn key(&self, names: &mut String, numbers: &mut Vec<f64>) {
        let Look {
            case,
            place,
            features,
            axes,
        } = self;
        names.push('\u{1}');
        names.push_str(features);
        numbers.extend([f64::from(*case as u8), f64::from(*place as u8)]);
        numbers.push(axes.len() as f64);
        for (tag, at) in axes {
            numbers.extend([f64::from(u32::from_be_bytes(*tag)), *at]);
        }
    }
}

/// Features that fonts have on without being asked.
const ON: [&str; 4] = ["calt", "clig", "kern", "liga"];

/// The features in a text like "ss01 liga=0", each with its number: 0 is off. What is no
/// feature is left out.
pub fn read_features(text: &str) -> Vec<([u8; 4], u16)> {
    let mut out: Vec<([u8; 4], u16)> = Vec::new();
    for word in text.split_whitespace() {
        let (tag, value) = word.split_once('=').unwrap_or((word, "1"));
        let Ok(value) = value.parse() else { continue };
        let Ok(tag) = <[u8; 4]>::try_from(tag.as_bytes()) else {
            continue;
        };
        if !tag.iter().all(u8::is_ascii_alphanumeric) {
            continue;
        }
        match out.iter_mut().find(|(t, _)| *t == tag) {
            Some(known) => known.1 = value,
            None => out.push((tag, value)),
        }
    }
    out
}

/// If the feature is on in `features`, or without being asked.
pub fn is_on(features: &str, tag: &str) -> bool {
    let all = read_features(features);
    let asked = all.iter().find(|(t, _)| t == tag.as_bytes());
    asked.map_or(ON.contains(&tag), |(_, value)| *value != 0)
}

/// `features` with one of them on or off. Only what differs from the font as it is stays
/// written down, in the order of the tags.
pub fn switch(features: &str, tag: &str, on: bool) -> String {
    let mut all = read_features(features);
    all.retain(|(t, _)| t != tag.as_bytes());
    if let Ok(t) = <[u8; 4]>::try_from(tag.as_bytes())
        && on != ON.contains(&tag)
    {
        all.push((t, on.into()));
    }
    all.sort_unstable();
    let word = |(tag, value): &([u8; 4], u16)| {
        let tag = String::from_utf8_lossy(tag);
        match value {
            1 => tag.into_owned(),
            v => format!("{tag}={v}"),
        }
    };
    all.iter().map(word).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn features_are_read_and_written() {
        let read = read_features("ss01 liga=0 cv02=3 toolong x=1 bad=b ss01=0 a\u{e9}1");
        assert_eq!(read, [(*b"ss01", 0), (*b"liga", 0), (*b"cv02", 3)]);
        assert!(is_on("", "liga") && !is_on("liga=0", "liga"));
        assert!(!is_on("", "ss01") && is_on("cv01 ss01", "ss01"));
        let on = switch("", "zero", true);
        assert_eq!(on, "zero");
        let both = switch(&on, "liga", false);
        assert_eq!(both, "liga=0 zero");
        assert_eq!(switch(&both, "liga", true), "zero");
        assert_eq!(switch("cv02=3 zero", "zero", false), "cv02=3");
        assert_eq!(switch("", "liga", true), "", "as it is anyway");
    }
}
