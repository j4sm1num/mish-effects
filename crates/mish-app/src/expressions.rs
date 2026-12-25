// SPDX-License-Identifier: GPL-3.0-only
//! Expressions in the window: the button of a property that opens its expression and is
//! dragged to another property to link the two, the value an expression gives in the place of
//! the one it had, the panel where they are written, and what is wrong with them.
//!
//! The window never waits for an expression: a thread of its own works out what is shown
//! ([`watch`]). Rows of properties are drawn in several panels; what they all need for that is
//! kept with the interface for the time of a frame, see [`begin`].

pub mod editor;
pub mod row;
mod watch;
pub mod whip;

use mish_core::project::Comp;
use mish_core::{Id, LayerRef, Project, Time};
use std::sync::Arc;

pub use editor::Editor;
pub use watch::{Draft, Seen, Shown, Watch};

/// A property of a layer.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Place {
    pub at: LayerRef,
    pub path: Vec<String>,
}

impl Place {
    pub fn new(at: LayerRef, path: &[String]) -> Place {
        let path = path.to_vec();
        Place { at, path }
    }

    /// The property, if it is there.
    pub fn of<'a>(&self, p: &'a Project) -> Option<&'a mish_core::Property> {
        let l = p.comp(self.at.comp)?.layers.get(&self.at.layer)?;
        l.props.get(&self.path)
    }

    /// The names of its layer, of its effect, mask or shape, and its own.
    pub fn title(&self, p: &Project) -> Option<String> {
        let l = p.comp(self.at.comp)?.layers.get(&self.at.layer)?;
        let own = crate::timeline::all_props(l);
        let (key, _) = own.into_iter().find(|(_, path)| *path == self.path)?;
        let item = mish_anim::drawing::Item::of(&self.path);
        let item = item.and_then(|i| crate::items::name(l, i));
        let mut out = l.name.clone();
        for part in item.into_iter().chain([crate::i18n::tr(key)]) {
            out.push_str(" › ");
            out.push_str(part);
        }
        Some(out)
    }
}

/// What the rows of properties know during a frame.
#[derive(Clone)]
struct Now {
    project: Project,
    seen: Option<Arc<Seen>>,
    /// The property in the editor.
    open: Option<Place>,
}

fn now(ctx: &egui::Context) -> Option<Arc<Now>> {
    ctx.data(|d| d.get_temp(egui::Id::unique("expressions-now")))
}

/// A composition as it is drawn: with what its expressions give now in their place. `None` if
/// it has none, or as long as nothing is known of them; then it is drawn as it is written.
///
/// Whatever stands over the picture goes by this one, what is changed by the other.
pub fn drawn(ctx: &egui::Context, id: Id, comp: &Comp) -> Option<Comp> {
    /// The layers of the last frame, which mostly are still good.
    #[derive(Clone)]
    struct Last {
        seen: Arc<Seen>,
        from: Comp,
        drawn: Comp,
    }
    let seen = now(ctx)?.seen.clone().filter(|s| s.comp == id)?;
    let slot = egui::Id::unique("expressions-drawn");
    let last = ctx.data(|d| d.get_temp::<Last>(slot));
    let same = |l: &Last| Arc::ptr_eq(&l.seen, &seen) && l.from.layers.ptr_eq(&comp.layers);
    if let Some(last) = last.filter(same) {
        // Their order and all the rest are as they are now.
        return Some(Comp {
            layers: last.drawn.layers,
            ..comp.clone()
        });
    }
    let drawn = seen.drawn(comp);
    let last = Last {
        seen,
        from: comp.clone(),
        drawn: drawn.clone(),
    };
    ctx.data_mut(|d| d.insert_temp(slot, last));
    Some(drawn)
}

/// An expression that is to be opened, asked for by a row.
#[derive(Clone)]
struct Open(Place);

/// Ask for the editor with this property.
pub fn open(ctx: &egui::Context, place: Place) {
    ctx.data_mut(|d| d.insert_temp(egui::Id::unique("expressions-open"), Open(place)));
}

/// What was asked for since the last time.
pub fn opened(ctx: &egui::Context) -> Option<Place> {
    let id = egui::Id::unique("expressions-open");
    ctx.data_mut(|d| {
        let open = d.get_temp::<Open>(id);
        d.remove::<Open>(id);
        open.map(|o| o.0)
    })
}

/// The part of the window's state that is about expressions.
pub struct Expressions {
    pub watch: Watch,
    pub editor: Editor,
    project: u64,
}

impl Expressions {
    pub fn new(ctx: egui::Context) -> Expressions {
        Expressions {
            watch: Watch::new(ctx),
            editor: Editor::default(),
            project: 0,
        }
    }

    /// Another project is open: what was written belongs to the last one.
    pub fn of_project(&mut self, project: u64) {
        if std::mem::replace(&mut self.project, project) != project {
            self.editor = Editor::default();
        }
    }

    /// Before the panels are drawn: asks for the values at this time, and lets the rows see
    /// those that have come.
    pub fn begin(
        &mut self,
        ctx: &egui::Context,
        open: Option<(&Project, Id, Time)>,
        playing: bool,
    ) {
        self.watch.poll();
        let id = egui::Id::unique("expressions-now");
        let Some((project, comp, t)) = open else {
            ctx.data_mut(|d| d.remove::<Arc<Now>>(id));
            return;
        };
        let draft = self.editor.draft(project);
        self.watch.want(project, comp, t, draft, playing);
        let now = Now {
            project: project.clone(),
            seen: self.watch.seen(comp),
            open: self.editor.place().cloned(),
        };
        ctx.data_mut(|d| d.insert_temp(id, Arc::new(now)));
    }
}
