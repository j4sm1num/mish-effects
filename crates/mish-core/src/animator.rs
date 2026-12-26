// SPDX-License-Identifier: GPL-3.0-only
//! Animators of a text: what they do to its letters, and which letters they do it to.
//!
//! An animator has values such as a position, a size or a colour, and selectors that say how
//! much of them each letter gets. A letter that is wholly selected has the value; one that is
//! not selected stays as the text has it. All that changes over time is a property,
//! `animators.<id>.<name>`, of the animator or of one of its selectors: they share their ids.

use crate::Id;
use crate::layer::props;
use crate::property::Property;
use crate::value::Value;
use serde::{Deserialize, Serialize};

/// A text with more animators than this is refused, and one with more selectors in one of them.
pub const MAX_ANIMATORS: usize = 64;
pub const MAX_SELECTORS: usize = 16;

/// What is selected as one.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Unit {
    #[default]
    Letters,
    /// Spaces are not counted, and get what the letter before them has.
    LettersWithoutSpaces,
    Words,
    Lines,
}

/// How a selector goes together with those above it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Join {
    #[default]
    Add,
    Subtract,
    Intersect,
    Min,
    Max,
    Difference,
}

/// How the selection goes from the start of a range to its end.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RangeShape {
    #[default]
    Square,
    RampUp,
    RampDown,
    Triangle,
    Round,
    Smooth,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SelectorKind {
    /// From one place of the text to another.
    Range {
        shape: RangeShape,
        /// Start, end and offset count letters, words or lines. Otherwise they are percent.
        counted: bool,
        /// In an order drawn by lot, which its seed decides.
        shuffled: bool,
    },
    /// A selection that wanders about by itself.
    Wiggle {
        /// Both directions of a position or a size wander alike.
        locked: bool,
    },
}

impl SelectorKind {
    pub const RANGE: SelectorKind = SelectorKind::Range {
        shape: RangeShape::Square,
        counted: false,
        shuffled: false,
    };
    pub const WIGGLE: SelectorKind = SelectorKind::Wiggle { locked: false };

    /// The properties such a selector can have, with the values that count if one is missing.
    pub fn defaults(&self) -> Vec<(&'static str, Property)> {
        let n = |v: f64| Property::new(Value::Scalar(v));
        match self {
            SelectorKind::Range { .. } => vec![
                (props::START, n(0.0)),
                (props::END, n(100.0)),
                (props::OFFSET, n(0.0)),
                (props::AMOUNT, n(100.0)),
                (props::SMOOTHNESS, n(100.0)),
                (props::EASE_HIGH, n(0.0)),
                (props::EASE_LOW, n(0.0)),
                (props::SEED, n(0.0)),
            ],
            SelectorKind::Wiggle { .. } => vec![
                (props::MAX_AMOUNT, n(100.0)),
                (props::MIN_AMOUNT, n(-100.0)),
                (props::WIGGLES, n(2.0)),
                (props::CORRELATION, n(50.0)),
                (props::TIME_PHASE, n(0.0)),
                (props::SPACE_PHASE, n(0.0)),
                (props::SEED, n(0.0)),
            ],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Selector {
    /// Unique among the animators of the layer and their selectors.
    pub id: Id,
    /// What the user called it. Empty: what it is, in the language of the program.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub enabled: bool,
    pub kind: SelectorKind,
    pub unit: Unit,
    pub join: Join,
}

impl Selector {
    pub fn new(id: Id, kind: SelectorKind) -> Selector {
        // The first range adds to nothing; what wanders does so within it.
        let join = match kind {
            SelectorKind::Range { .. } => Join::Add,
            SelectorKind::Wiggle { .. } => Join::Intersect,
        };
        Selector {
            id,
            name: String::new(),
            enabled: true,
            kind,
            unit: Unit::Letters,
            join,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Animator {
    /// Unique among the animators of the layer and their selectors.
    pub id: Id,
    /// What the user called it. Empty: a name in the language of the program.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub name: String,
    pub enabled: bool,
    /// What turns and grows as one, around the middle of its line.
    pub around: Unit,
    /// From the top; without any, all letters are selected.
    pub selectors: Vec<Selector>,
}

impl Animator {
    /// One that selects the whole text and does nothing to it yet.
    pub fn new(id: Id, range: Id) -> Animator {
        Animator {
            id,
            name: String::new(),
            enabled: true,
            around: Unit::Letters,
            selectors: vec![Selector::new(range, SelectorKind::RANGE)],
        }
    }

    /// The path of a property of the animator or selector `id` in its layer.
    pub fn prop(id: Id, name: &str) -> Vec<String> {
        let all = props::ANIMATORS.to_owned();
        vec![all, id.0.to_string(), name.to_owned()]
    }

    /// Its id and those of its selectors.
    pub fn ids(&self) -> impl Iterator<Item = Id> {
        std::iter::once(self.id).chain(self.selectors.iter().map(|s| s.id))
    }

    /// What an animator can do, each with the value that changes nothing. Those that it does
    /// not have do nothing.
    pub fn defaults() -> Vec<(&'static str, Property)> {
        let n = |v: f64| Property::new(Value::Scalar(v));
        let two = |v: f64| Property::new(Value::Vec2([v; 2]));
        let color = |c: [f64; 4]| Property::new(Value::Color(c));
        vec![
            (props::ANCHOR, two(0.0)),
            (props::POSITION, two(0.0)),
            (props::SCALE, two(100.0)),
            (props::ROTATION_Z, n(0.0)),
            (props::SKEW, n(0.0)),
            (props::SKEW_AXIS, n(0.0)),
            (props::OPACITY, n(100.0)),
            (props::FILL_COLOR, color([0.85, 0.32, 0.27, 1.0])),
            (props::STROKE_COLOR, color([0.85, 0.32, 0.27, 1.0])),
            (props::STROKE_WIDTH, n(0.0)),
            (props::TRACKING, n(0.0)),
        ]
    }
}
