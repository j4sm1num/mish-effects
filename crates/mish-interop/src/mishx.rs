// SPDX-License-Identifier: GPL-3.0-only
//! Projects of After Effects.
//!
//! [`SCRIPT`] runs there and writes the project to a `.mishx` file: everything the scripting
//! interface tells, under the names it has there. [`read`] reads that file, and
//! [`Source::convert`] makes of it what a project here is made of, with a [`Report`] of what did
//! not come over.
//!
//! The report cannot forget anything: who makes use of a property takes it out of the list it is
//! in, and what is left there in the end and was changed by somebody is told. Keyframes are
//! compared with values that After Effects has worked out itself (ADR 066).

mod file;
mod items;
mod kept;
mod keys;
mod layers;
mod path;
mod report;
#[cfg(test)]
mod tests;

pub use items::Wanted;
pub use report::{Counts, Note, Place, Report, What};

use file::Line;
use mish_core::project::Footage;
use mish_core::{Command, Id, Project};
use serde::Deserialize;

/// The script that writes such files.
pub const SCRIPT: &str = include_str!("mishx/mish-export.jsx");
pub const SCRIPT_NAME: &str = "mish-export.jsx";

/// The ending of such files.
pub const KIND: &str = "mishx";

/// The newest form of these files that is read. It goes up when the script writes anything more
/// or anything else.
const FORMAT: u32 = 1;

/// A file larger than this is not read, nor one with more layers.
pub const MAX_BYTES: usize = 256 << 20;
pub const MAX_LAYERS: usize = 100_000;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the file is larger than {} MB", MAX_BYTES >> 20)]
    TooLarge,
    #[error("more than {MAX_LAYERS} layers")]
    TooManyLayers,
    #[error("not a project written by {SCRIPT_NAME}")]
    NotOne,
    #[error("written by a newer {SCRIPT_NAME} (form {0}, this build reads up to {FORMAT})")]
    Newer(u32),
    #[error("the file ends before the project does: write it again")]
    Cut,
    #[error("line {line}: {why}")]
    Damaged { line: usize, why: String },
}

/// A project as the file has it.
#[derive(Debug)]
pub struct Source {
    head: file::Head,
    folders: Vec<file::Folder>,
    footage: Vec<file::Footage>,
    /// Each with its layers, the topmost first.
    comps: Vec<(file::Comp, Vec<file::Layer>)>,
    failed: Vec<file::Failed>,
}

/// A project as it is here.
#[derive(Debug)]
pub struct Moved {
    /// What puts it into the project it was made for.
    pub commands: Vec<Command>,
    pub report: Report,
}

/// Whether a file is such a project, by its name.
pub fn is_project(file: &std::path::Path) -> bool {
    let kind = file.extension().and_then(|x| x.to_str());
    kind.is_some_and(|k| k.eq_ignore_ascii_case(KIND))
}

pub fn read(data: &[u8]) -> Result<Source, Error> {
    if data.len() > MAX_BYTES {
        return Err(Error::TooLarge);
    }
    let lines = data.split(|b| *b == b'\n').enumerate();
    let mut lines = lines.filter(|(_, l)| !l.trim_ascii().is_empty());
    let (_, first) = lines.next().ok_or(Error::NotOne)?;
    let head = head(first)?;
    let mut source = Source {
        head,
        folders: Vec::new(),
        footage: Vec::new(),
        comps: Vec::new(),
        failed: Vec::new(),
    };
    let (mut things, mut layers) = (0, 0);
    while let Some((n, line)) = lines.next() {
        let damaged = |why: String| Error::Damaged { line: n + 1, why };
        things += 1;
        match serde_json::from_slice(line).map_err(|e| damaged(e.to_string()))? {
            Line::Mishx(_) => return Err(damaged("a second project".to_owned())),
            Line::Folder(f) => source.folders.push(f),
            Line::Footage(f) => source.footage.push(*f),
            Line::Comp(c) => source.comps.push((*c, Vec::new())),
            Line::Layer(l) => {
                layers += 1;
                if layers > MAX_LAYERS {
                    return Err(Error::TooManyLayers);
                }
                let own = source.comps.last_mut().filter(|(c, _)| c.id == l.comp);
                let Some((_, all)) = own else {
                    return Err(damaged("a layer without its composition".to_owned()));
                };
                all.push(*l);
            }
            Line::Failed(f) => source.failed.push(f),
            Line::End(end) => {
                let whole = Some(things - 1) == end.items.checked_add(end.layers);
                return match whole && lines.next().is_none() {
                    true => Ok(source),
                    false => Err(damaged("the file has other things than it says".to_owned())),
                };
            }
        }
    }
    Err(Error::Cut)
}

/// The first line. That of a newer form may have names that are not known here.
fn head(line: &[u8]) -> Result<file::Head, Error> {
    #[derive(Deserialize)]
    struct Form {
        format: u32,
    }
    #[derive(Deserialize)]
    struct First {
        mishx: Form,
    }
    let first: First = serde_json::from_slice(line).map_err(|_| Error::NotOne)?;
    if first.mishx.format > FORMAT {
        return Err(Error::Newer(first.mishx.format));
    }
    match serde_json::from_slice(line) {
        Ok(Line::Mishx(head)) => Ok(head),
        Ok(_) => Err(Error::NotOne),
        Err(e) => Err(Error::Damaged {
            line: 1,
            why: e.to_string(),
        }),
    }
}

impl Source {
    /// The name of the project it was.
    pub fn name(&self) -> &str {
        &self.head.name
    }

    /// Makes commands that put the project into `project`, in the folder `into` if there is one.
    /// `files` is what [`Source::wanted`] gave, each with what was found in the file, if it could
    /// be read. Settings of the whole project come along if `project` is empty.
    pub fn convert(
        &self,
        project: &Project,
        into: Option<Id>,
        files: &[(Wanted, Option<Footage>)],
    ) -> Moved {
        let mut r = Reader::new(project);
        r.settings(&self.head, project);
        for f in &self.failed {
            r.book.note(What::Unread, &f.why, Place::of(&f.at));
        }
        r.folders(&self.folders, &self.footage, &self.comps, into);
        r.footage(&self.footage, files, into);
        r.comps(&self.comps, into);
        Moved {
            commands: r.commands,
            report: r.book.done(),
        }
    }
}

/// What a source item of a layer became.
#[derive(Clone, Copy, Debug)]
enum Item<'a> {
    Footage(Id, &'a file::Footage),
    /// A colour and a size belong to the layer here.
    Solid(&'a file::Footage),
    Comp(Id),
}

/// The project while it is made.
#[derive(Debug)]
struct Reader<'a> {
    /// The next id that is free.
    next: u64,
    commands: Vec<Command>,
    book: report::Book,
    /// By their numbers in the file.
    folders: std::collections::HashMap<i64, Id>,
    items: std::collections::HashMap<i64, Item<'a>>,
}

impl Reader<'_> {
    fn new(project: &Project) -> Self {
        Reader {
            next: project.peek_id().0,
            commands: Vec::new(),
            book: report::Book::default(),
            folders: Default::default(),
            items: Default::default(),
        }
    }

    fn id(&mut self) -> Id {
        let id = Id(self.next);
        self.next += 1;
        id
    }
}

/// A name as a project can have it.
fn clean(name: &str) -> String {
    let mut out: String = name.chars().filter(|c| !c.is_control()).collect();
    out.truncate(out.floor_char_boundary(mish_core::validate::MAX_NAME));
    out
}

/// The nodes that nobody has made use of yet.
type Left<'a> = Vec<&'a file::Node>;

/// What is in a group. A property has nothing in it.
fn inside(node: &file::Node) -> Left<'_> {
    node.of.iter().flatten().collect()
}

/// Takes the one with this name out of what is left.
fn take<'a>(left: &mut Left<'a>, id: &str) -> Option<&'a file::Node> {
    let i = left.iter().position(|n| n.id == id)?;
    Some(left.remove(i))
}
