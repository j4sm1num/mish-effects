// SPDX-License-Identifier: GPL-3.0-only
//! What became of a project: how much came over, and where something did not or only nearly.

use mish_core::Id;
use std::collections::BTreeMap;

/// Something a project has there and not here, or not exactly. In the order they are told.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum What {
    // Not here.
    /// It could not be read. The detail says why.
    Unread,
    /// Footage whose file is not where it was.
    Missing,
    /// A file of a kind that is not read.
    Kind,
    /// Footage that is only a name and a size.
    Placeholder,
    /// A layer that shows something which could not be read, or nothing that is known.
    Source,
    /// An empty layer is in the place of a text, of shapes or of a model.
    Text,
    Shapes,
    Model,
    /// An empty layer is in its place, which keeps its values.
    Camera,
    Light,
    /// An effect or a style of a layer that is not here. The layer keeps its values. The
    /// detail is its name.
    Effect,
    Style,
    /// A value that After Effects does not tell to scripts.
    Secret,
    /// An expression. It is kept, and off.
    Expression,
    /// A layer that is not flat on the picture is drawn as if it were.
    Depth,
    /// Something else that somebody has changed there. The detail is its name.
    Property,
    Comment,
    /// A chapter, a link or a cue point of a marker.
    Link,
    /// A mask that blurs in another way than its layer when it moves.
    MaskBlur,
    /// A layer that is drawn as a draft or as lines.
    Quality,
    /// Footage whose transparency is turned round.
    Inverted,
    /// A composition that another picture stands in for.
    Proxy,
    /// A composition that keeps its frame rate inside another one.
    OwnRate,

    // Nearly.
    /// Between its keyframes it goes another way.
    Motion,
    /// The edge of a mask that is soft by places along its path.
    Feather,
    /// The edge of a mask that fades evenly fades smoothly here.
    Fading,
    /// A random pattern is another one.
    Dissolve,
    /// Footage that is mixed with another colour than black.
    Backing,
    /// Footage whose pixels are not as wide as those of its composition: it may lie beside its
    /// place.
    Pixels,
    /// The project has a colour profile as its working space. The detail is its name.
    Profile,
    /// This project mixes colours in another way, or has another depth.
    Settings,
}

impl What {
    /// It came over, but not exactly.
    pub fn nearly(self) -> bool {
        self >= What::Motion
    }
}

/// Where something is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// The composition, if there is one, and the layer in it.
    pub comp: Option<Id>,
    pub layer: Option<Id>,
    /// Their names, and that of the property.
    pub name: String,
}

impl Place {
    pub(super) fn of(name: &str) -> Place {
        Place {
            comp: None,
            layer: None,
            name: name.to_owned(),
        }
    }

    /// Something in it.
    pub(super) fn at(&self, name: &str) -> Place {
        Place {
            name: format!("{} / {name}", self.name),
            ..self.clone()
        }
    }
}

/// One thing that is told, and everywhere it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Note {
    pub what: What,
    /// What exactly, if there are several kinds of it; else empty.
    pub detail: String,
    pub at: Vec<Place>,
}

/// How much came over.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub folders: usize,
    pub footage: usize,
    pub comps: usize,
    pub layers: usize,
    pub masks: usize,
    pub keys: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    pub counts: Counts,
    pub notes: Vec<Note>,
}

/// The report while it is written.
#[derive(Debug, Default)]
pub(super) struct Book {
    pub counts: Counts,
    notes: BTreeMap<(What, String), Vec<Place>>,
}

impl Book {
    pub fn note(&mut self, what: What, detail: &str, at: Place) {
        let key = (what, detail.to_owned());
        self.notes.entry(key).or_default().push(at);
    }

    pub fn done(self) -> Report {
        let notes = self.notes.into_iter();
        Report {
            counts: self.counts,
            notes: notes
                .map(|((what, detail), at)| Note { what, detail, at })
                .collect(),
        }
    }
}
