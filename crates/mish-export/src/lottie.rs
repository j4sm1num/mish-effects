// SPDX-License-Identifier: GPL-3.0-only
//! A composition as a Lottie animation: what the writer of the format cannot do by itself.

use mish_core::project::Footage;
use mish_core::{Id, ItemKind, LayerKind, LayerRef, Project};
use mish_interop::lottie::save::{Help, Saved, save};
use std::collections::BTreeSet;
use std::path::Path;

/// A larger picture does not belong inside of an animation.
const MAX_PICTURE: u64 = 64 << 20;

/// The composition, with its expressions worked out, its texts as outlines and its pictures
/// inside. None if there is no such composition. This reads files and can take a while.
pub fn lottie(project: &Project, comp: Id) -> Option<Saved> {
    project.comp(comp)?;
    let project = baked(project, comp);
    let picture = |f: &Footage| {
        let size = std::fs::metadata(&f.path).ok()?.len();
        let data = (size <= MAX_PICTURE).then(|| std::fs::read(&f.path));
        data?.ok()
    };
    let help = Help {
        drawn: &mish_render::vector::drawn,
        picture: &picture,
    };
    save(&project, comp, &help)
}

/// Write it to a file, which is there as a whole or not at all.
pub fn write_lottie(saved: &Saved, to: &Path) -> std::io::Result<()> {
    let mut beside = to.as_os_str().to_owned();
    beside.push(".part");
    let beside = Path::new(&beside);
    let done = std::fs::write(beside, &saved.json).and_then(|()| std::fs::rename(beside, to));
    if done.is_err() {
        let _ = std::fs::remove_file(beside);
    }
    done
}

/// The project with keyframes instead of the expressions of a composition and of those in it.
/// One that fails stays.
fn baked(project: &Project, comp: Id) -> Project {
    let mut all: Vec<(LayerRef, Vec<String>)> = Vec::new();
    let (mut known, mut todo) = (BTreeSet::from([comp]), vec![comp]);
    while let Some(id) = todo.pop() {
        let Some(c) = project.comp(id) else { continue };
        for (layer, l) in &c.layers {
            all.extend(mish_expr::with_expressions(project, id, *layer));
            if let LayerKind::Comp { item } = l.kind
                && matches!(
                    project.items.get(&item).map(|i| &i.kind),
                    Some(ItemKind::Comp(_))
                )
                && known.insert(item)
            {
                todo.push(item);
            }
        }
    }
    if all.is_empty() {
        return project.clone();
    }
    let bake = |some: &[_]| mish_expr::bake(project, mish_render::plan::host(), some);
    let commands = bake(&all).unwrap_or_else(|_| {
        // Only those that fail are left out.
        let each = all
            .iter()
            .filter_map(|one| bake(std::slice::from_ref(one)).ok());
        each.flatten().collect()
    });
    let mut out = project.clone();
    for c in commands {
        // What was made for this project fits into it.
        let _ = c.apply(&mut out);
    }
    out
}
