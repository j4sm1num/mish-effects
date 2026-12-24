// SPDX-License-Identifier: GPL-3.0-only
//! Media paths in project files.
//!
//! In memory media paths are absolute. In the file, a path under the same root as the
//! project is stored relative to the project's folder with `/` separators, so a project
//! folder can be moved or shared as a whole. Other paths are stored as they are.

use mish_core::effect::{Effect, FILE};
use mish_core::project::ItemKind;
use mish_core::{Project, Value};
use std::path::{Component, Path, PathBuf};

/// Apply `f` to every path of a file in the project: footage, proxies, and what effects use.
pub fn map_media(p: &Project, f: impl Fn(&str) -> String) -> Project {
    let mut out = p.clone();
    map_effects(&mut out, &f);
    let ids: Vec<_> = p
        .items
        .iter()
        .filter(|(_, i)| matches!(i.kind, ItemKind::Footage(_)))
        .map(|(id, _)| *id)
        .collect();
    for id in ids {
        if let Some(item) = out.items.get_mut(&id)
            && let ItemKind::Footage(fo) = &mut item.kind
        {
            fo.path = f(&fo.path);
            if let Some(proxy) = &mut fo.proxy {
                *proxy = f(proxy);
            }
        }
    }
    out
}

/// Apply `f` to the paths of the files that effects use.
pub fn map_effects(p: &mut Project, f: impl Fn(&str) -> String) {
    let with_effects = |i: &mish_core::Item| match &i.kind {
        ItemKind::Comp(c) => c.layers.values().any(|l| !l.effects.is_empty()),
        _ => false,
    };
    let comps = p.items.iter().filter(|(_, i)| with_effects(i));
    let ids: Vec<_> = comps.map(|(id, _)| *id).collect();
    let new = |v: &mut Value| {
        if let Value::Text(path) = v
            && !path.is_empty()
        {
            *path = f(path);
        }
    };
    for id in ids {
        let Some(ItemKind::Comp(c)) = p.items.get_mut(&id).map(|i| &mut i.kind) else {
            continue;
        };
        let layers = c.layers.iter().filter(|(_, l)| !l.effects.is_empty());
        let layers: Vec<_> = layers.map(|(id, _)| *id).collect();
        for l in layers {
            let Some(l) = c.layers.get_mut(&l) else {
                continue;
            };
            let own: Vec<_> = l.effects.iter().map(|e| Effect::prop(e.id, FILE)).collect();
            for path in own {
                if let Some(prop) = l.props.get_mut(&path) {
                    new(&mut prop.value);
                    prop.keys.iter_mut().for_each(|k| new(&mut k.value));
                }
            }
        }
    }
}

/// Remove `.` and resolve `..` without touching the file system.
pub fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push("..");
                }
            }
            other => out.push(other.as_os_str()),
        }
    }
    out
}

/// True if the stored string names an absolute or root-relative path on any platform.
fn has_root(s: &str) -> bool {
    let b = s.as_bytes();
    s.starts_with('/')
        || s.starts_with('\\')
        || (b.len() >= 2 && b[0].is_ascii_alphabetic() && b[1] == b':')
}

/// Path as written to the file.
pub fn to_stored(path: &str, base_dir: &Path) -> String {
    let p = Path::new(path);
    if !p.is_absolute() || !base_dir.is_absolute() {
        return path.to_owned();
    }
    let p = normalize(p);
    let base = normalize(base_dir);
    let pc: Vec<Component<'_>> = p.components().collect();
    let bc: Vec<Component<'_>> = base.components().collect();
    // Different roots (another drive) cannot be relative.
    if pc.first() != bc.first() {
        return path.to_owned();
    }
    let common = pc.iter().zip(&bc).take_while(|(a, b)| a == b).count();
    let mut parts: Vec<String> = vec!["..".to_owned(); bc.len() - common];
    parts.extend(
        pc[common..]
            .iter()
            .map(|c| c.as_os_str().to_string_lossy().into_owned()),
    );
    parts.join("/")
}

/// Path as used in memory.
pub fn from_stored(stored: &str, base_dir: &Path) -> String {
    if has_root(stored) || stored.is_empty() {
        return stored.to_owned();
    }
    let mut p = base_dir.to_path_buf();
    for part in stored.split('/') {
        p.push(part);
    }
    normalize(&p).to_string_lossy().into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(unix)]
    #[test]
    fn relative_round_trip() {
        let base = Path::new("/projects/show");
        for (abs, stored) in [
            ("/projects/show/media/a.mov", "media/a.mov"),
            ("/projects/other/b.png", "../other/b.png"),
            ("/c.exr", "../../c.exr"),
        ] {
            assert_eq!(to_stored(abs, base), stored);
            assert_eq!(from_stored(stored, base), abs);
        }
    }

    #[test]
    fn rooted_paths_stay() {
        assert_eq!(
            from_stored("C:\\media\\a.mov", Path::new("x")),
            "C:\\media\\a.mov"
        );
        assert_eq!(from_stored("/media/a.mov", Path::new("x")), "/media/a.mov");
    }
}
