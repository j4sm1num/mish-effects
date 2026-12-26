// SPDX-License-Identifier: GPL-3.0-only
//! The words of expressions, for an editor: what there is to write, and what is what in a
//! text. The prelude has the same names; a test compares them.

use crate::rewrite::{Kind, scan};
use std::ops::Range;

/// What a composition has. One that ends with `(` is called.
pub const COMP: &[&str] = &[
    "layer(",
    "name",
    "width",
    "height",
    "duration",
    "frameDuration",
    "displayStartTime",
    "pixelAspect",
    "numLayers",
    "bgColor",
    "marker",
];

/// What a layer has.
pub const LAYER: &[&str] = &[
    "transform",
    "effect(",
    "mask(",
    "content(",
    "text",
    "audio",
    "timeRemap",
    "marker",
    "name",
    "index",
    "width",
    "height",
    "inPoint",
    "outPoint",
    "startTime",
    "parent",
    "hasParent",
    "source",
    "enabled",
    "active",
    "activeAtTime(",
    "hasVideo",
    "hasAudio",
    "threeD",
    "sourceRectAtTime(",
    "toComp(",
    "fromComp(",
    "toCompVec(",
    "fromCompVec(",
    "toWorld(",
    "fromWorld(",
    "toWorldVec(",
    "fromWorldVec(",
    "anchorPoint",
    "position",
    "scale",
    "rotation",
    "opacity",
];

/// What the transform of a layer has.
pub const TRANSFORM: &[&str] = &[
    "anchorPoint",
    "position",
    "xPosition",
    "yPosition",
    "zPosition",
    "scale",
    "rotation",
    "opacity",
    "orientation",
    "xRotation",
    "yRotation",
    "zRotation",
];

/// What a property has.
pub const PROPERTY: &[&str] = &[
    "value",
    "valueAtTime(",
    "velocity",
    "velocityAtTime(",
    "speed",
    "speedAtTime(",
    "wiggle(",
    "temporalWiggle(",
    "smooth(",
    "loopIn(",
    "loopOut(",
    "loopInDuration(",
    "loopOutDuration(",
    "key(",
    "nearestKey(",
    "numKeys",
    "name",
];

/// What the text of a layer has.
pub const TEXT: &[&str] = &[
    "sourceText",
    "fontSize",
    "fillColor",
    "tracking",
    "leading",
    "baselineShift",
    "characterWidth",
    "characterHeight",
    "indentLeft",
    "indentRight",
    "indentFirst",
    "spaceBefore",
    "spaceAfter",
    "boxSize",
    "boxPosition",
    "firstMargin",
    "lastMargin",
    "axis(",
];

pub const AUDIO: &[&str] = &["audioLevels"];
pub const MASK: &[&str] = &["maskPath", "maskFeather", "maskOpacity", "maskExpansion"];

/// What markers have.
pub const MARKERS: &[&str] = &["key(", "nearestKey(", "numKeys"];

/// Names that belong to nothing.
pub const GLOBAL: &[&str] = &[
    "time",
    "value",
    "thisComp",
    "thisLayer",
    "thisProperty",
    "comp(",
    "linear(",
    "ease(",
    "easeIn(",
    "easeOut(",
    "clamp(",
    "random(",
    "gaussRandom(",
    "seedRandom(",
    "noise(",
    "length(",
    "normalize(",
    "dot(",
    "cross(",
    "add(",
    "sub(",
    "mul(",
    "div(",
    "mod(",
    "lookAt(",
    "degreesToRadians(",
    "radiansToDegrees(",
    "rgbToHsl(",
    "hslToRgb(",
    "hexToRgb(",
    "posterizeTime(",
    "timeToFrames(",
    "framesToTime(",
    "timeToTimecode(",
    "timeToCurrentFormat(",
    "createPath(",
    "Math",
];

/// Everything that needs nothing in front: what belongs to the layer or the property of the
/// expression does not either.
pub fn plain() -> impl Iterator<Item = &'static str> {
    // Of two with one name the property's goes, except for its value.
    let own = PROPERTY.iter().filter(|w| !["name", "value"].contains(w));
    GLOBAL.iter().chain(own).chain(LAYER).copied()
}

const KEYWORDS: &[&str] = &[
    "async",
    "await",
    "break",
    "case",
    "catch",
    "class",
    "const",
    "continue",
    "default",
    "delete",
    "do",
    "else",
    "false",
    "finally",
    "for",
    "function",
    "if",
    "in",
    "instanceof",
    "let",
    "new",
    "null",
    "of",
    "return",
    "switch",
    "this",
    "throw",
    "true",
    "try",
    "typeof",
    "undefined",
    "var",
    "void",
    "while",
    "yield",
];

/// What a part of an expression is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Look {
    Keyword,
    /// A name the program gives.
    Known,
    Number,
    Text,
    Comment,
    Plain,
}

/// The parts of a text one after the other, all of it. One that is not finished is a guess.
#[must_use]
pub fn looks(src: &str) -> Vec<(Range<usize>, Look)> {
    let mut out: Vec<(Range<usize>, Look)> = Vec::new();
    let mut put = |r: Range<usize>, look: Look| {
        if r.is_empty() {
            return;
        }
        match out.last_mut() {
            Some((last, l)) if *l == look => last.end = r.end,
            _ => out.push((r, look)),
        }
    };
    let blank = |s: &str| s.trim().is_empty();
    let line_end = |from: usize| src[from..].find('\n').map_or(src.len(), |n| from + n);
    let mut at = 0;
    let mut member = false;
    while at < src.len() {
        let Some(t) = scan(src, at) else {
            // Something has no end: a text goes to the end of its line, a comment on.
            let start = src[at..].find(|c: char| !c.is_whitespace());
            let start = start.map_or(src.len(), |n| at + n);
            put(at..start, Look::Plain);
            let rest = &src[start..];
            let (end, look) = match rest.chars().next() {
                None => break,
                Some('"' | '\'') => (line_end(start), Look::Text),
                Some('/') if rest.starts_with("/*") => (src.len(), Look::Comment),
                Some('/') if rest.starts_with("//") => (line_end(start), Look::Comment),
                Some(c) => (start + c.len_utf8(), Look::Plain),
            };
            put(start..end, look);
            at = end;
            continue;
        };
        let between = &src[at..t.start];
        let look = if blank(between) {
            Look::Plain
        } else {
            Look::Comment
        };
        put(at..t.start, look);
        let word = &src[t.start..t.end];
        let mut end = t.end;
        let look = match t.kind {
            Kind::End => break,
            Kind::Number => Look::Number,
            Kind::Text => Look::Text,
            Kind::Template => {
                let close = src[end..].find('`').map(|n| end + n + 1);
                end = close.unwrap_or(src.len());
                Look::Text
            }
            Kind::Name if member => Look::Plain,
            Kind::Name if KEYWORDS.contains(&word) => Look::Keyword,
            Kind::Name if plain().any(|w| w.trim_end_matches('(') == word) => Look::Known,
            _ => Look::Plain,
        };
        member = matches!(word, "." | "?.") && t.kind == Kind::Sign;
        put(t.start..end, look);
        at = end;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn told(src: &str) -> Vec<(&str, Look)> {
        let all = looks(src).into_iter();
        all.map(|(r, l)| (src[r].trim(), l))
            .filter(|(s, _)| !s.is_empty())
            .collect()
    }

    #[test]
    fn parts_are_told_apart() {
        use Look::*;
        let src = "// why\nconst a = wiggle(2, 30.5); a.time + \"wiggle\"";
        let wanted = [
            ("// why", Comment),
            ("const", Keyword),
            ("a =", Plain),
            ("wiggle", Known),
            ("(", Plain),
            ("2", Number),
            (",", Plain),
            ("30.5", Number),
            ("); a.time +", Plain),
            ("\"wiggle\"", Text),
        ];
        assert_eq!(told(src), wanted);
        assert_eq!(told("`a ${time}` + 1")[0], ("`a ${time}`", Text));
    }

    #[test]
    fn what_has_no_end_is_a_guess() {
        use Look::*;
        assert_eq!(
            told("effect(\"Sli\ntime"),
            [
                ("effect", Known),
                ("(", Plain),
                ("\"Sli", Text),
                ("time", Known)
            ]
        );
        assert_eq!(told("1 /* and").last(), Some(&("/* and", Comment)));
        // Whatever is typed, all of it is there.
        for src in [
            "",
            " ",
            "'",
            "`",
            "/*",
            "\\",
            "#",
            "я + \u{1F600}'",
            "a\r\n//",
            "\"\\",
        ] {
            let all = looks(src);
            let whole: String = all.iter().map(|(r, _)| &src[r.clone()]).collect();
            assert!(src.starts_with(&whole), "{src:?}: {whole:?}");
            assert!(
                src[whole.len()..].trim().is_empty() || src.contains("//"),
                "{src:?}"
            );
        }
    }
}
