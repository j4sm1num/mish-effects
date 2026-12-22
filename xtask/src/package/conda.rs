// SPDX-License-Identifier: GPL-3.0-only
//! What a conda environment knows about its files: which package each came from, and that
//! package's licenses and recipe.

use super::{entries, read};
use crate::Result;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// A package of the environment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Package {
    pub name: String,
    pub version: String,
    pub build: String,
    /// Where it was unpacked: `info` there has its licenses and its recipe.
    pub dir: PathBuf,
    /// Licenses that it puts into the environment itself.
    pub licenses: Vec<PathBuf>,
}

pub struct Environment {
    root: PathBuf,
    packages: Vec<Package>,
    /// By the path in the environment, in small letters: Windows asks for them in any.
    files: HashMap<String, usize>,
}

impl Environment {
    /// The environment that a file is in, if it is in one.
    pub fn around(file: &Path) -> Result<Option<Environment>> {
        let root = file.ancestors().find(|d| d.join("conda-meta").is_dir());
        root.map(Environment::read).transpose()
    }

    fn read(root: &Path) -> Result<Environment> {
        let mut e = Environment {
            root: root.to_path_buf(),
            packages: Vec::new(),
            files: HashMap::new(),
        };
        for m in entries(&root.join("conda-meta"))? {
            if m.extension().is_some_and(|e| e == "json") {
                e.add(&read(&m)?)
                    .map_err(|x| format!("{}: {x}", m.display()))?;
            }
        }
        Ok(e)
    }

    fn add(&mut self, meta: &str) -> Result {
        let v: serde_json::Value = serde_json::from_str(meta).map_err(|e| e.to_string())?;
        let text = |v: &serde_json::Value| v.as_str().filter(|s| !s.is_empty()).map(str::to_owned);
        let dir = text(&v["link"]["source"]).or(text(&v["extracted_package_dir"]));
        let (Some(name), Some(version), Some(build), Some(dir)) = (
            text(&v["name"]),
            text(&v["version"]),
            text(&v["build"]),
            dir,
        ) else {
            return Err("no name, version, build or folder".into());
        };
        let mut licenses = Vec::new();
        for f in v["files"].as_array().into_iter().flatten() {
            if let Some(f) = f.as_str() {
                self.files.insert(f.to_lowercase(), self.packages.len());
                if f.contains("/licenses/") {
                    licenses.push(self.root.join(f));
                }
            }
        }
        self.packages.push(Package {
            name,
            version,
            build,
            dir: dir.into(),
            licenses,
        });
        Ok(())
    }

    /// The package a file of the environment came from.
    pub fn owner(&self, file: &Path) -> Option<&Package> {
        let inside = file.strip_prefix(&self.root).ok()?;
        let parts = inside.components().map(|c| c.as_os_str().to_string_lossy());
        let path = parts.collect::<Vec<_>>().join("/").to_lowercase();
        self.files.get(&path).map(|i| &self.packages[*i])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn files_know_their_package() {
        let mut e = Environment {
            root: "/env".into(),
            packages: Vec::new(),
            files: HashMap::new(),
        };
        let meta = r#"{"name":"x264","version":"1!164","build":"h1_2","files":["lib/libx264.165.dylib","share/licenses/x264/COPYING","Library/bin/X264.dll"],
            "link":{"source":"/pkgs/x264"},"extracted_package_dir":"/other"}"#;
        e.add(meta).expect("reads");
        let own = e.owner(Path::new("/env/lib/libx264.165.dylib"));
        assert_eq!(own.map(|p| p.name.as_str()), Some("x264"));
        assert_eq!(own.map(|p| p.dir.clone()), Some("/pkgs/x264".into()));
        let licenses = own.map(|p| p.licenses.clone());
        assert_eq!(
            licenses,
            Some(vec!["/env/share/licenses/x264/COPYING".into()])
        );
        assert!(e.owner(Path::new("/env/Library/bin/x264.dll")).is_some());
        assert!(e.owner(Path::new("/env/lib/liba.dylib")).is_none());
        assert!(e.owner(Path::new("/elsewhere/libx264.165.dylib")).is_none());
        assert!(e.add("{}").is_err());
    }
}
