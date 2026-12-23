// SPDX-License-Identifier: GPL-3.0-only
//! A file being written: it has a name of its own beside the final one until it is whole,
//! so a render that fails leaves the file that was there alone.

use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct Part {
    path: PathBuf,
    out: PathBuf,
    /// Remove the file when this is dropped.
    remove: bool,
}

impl Part {
    /// The final name is `out`; the extension stays, writers go by it.
    pub fn new(out: &Path) -> Part {
        let text = |s: Option<&std::ffi::OsStr>| s.map(|s| s.to_string_lossy().into_owned());
        let mut name = format!(
            "{}.part-{}",
            text(out.file_stem()).unwrap_or_default(),
            std::process::id()
        );
        if let Some(ext) = text(out.extension()) {
            name = format!("{name}.{ext}");
        }
        Part {
            path: out.with_file_name(name),
            out: out.to_path_buf(),
            remove: true,
        }
    }

    /// Where to write.
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The file is whole: give it its name, in place of a file that has it. If that cannot
    /// be done (another program holds it), the new file stays where it is.
    pub fn finish(mut self) -> Result<(), String> {
        self.remove = false;
        std::fs::rename(&self.path, &self.out).map_err(|e| {
            format!(
                "{}: {e}; what was rendered is in {}",
                self.out.display(),
                self.path.display()
            )
        })
    }

    /// The file can be played but is shorter than asked for: keep it, unless there is
    /// another one with its name.
    pub fn finish_short(self) -> Result<(), String> {
        if self.out.exists() {
            return Ok(());
        }
        self.finish()
    }
}

impl Drop for Part {
    fn drop(&mut self) {
        if self.remove {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_is_replaced_only_by_a_whole_one() {
        let dir = std::env::temp_dir().join(format!("mish-part-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        let out = dir.join("film.one.mp4");
        let read = || std::fs::read_to_string(&out).ok();
        let begin = |text: &str| {
            let p = Part::new(&out);
            assert_eq!(p.path().extension(), out.extension());
            std::fs::write(p.path(), text).expect("write");
            p
        };
        begin("short").finish_short().expect("no file there");
        assert_eq!(read().as_deref(), Some("short"));
        begin("whole").finish().expect("replaced");
        assert_eq!(read().as_deref(), Some("whole"));
        begin("short").finish_short().expect("left alone");
        drop(begin("broken"));
        assert_eq!(read().as_deref(), Some("whole"));
        let names = std::fs::read_dir(&dir).expect("dir").count();
        assert_eq!(names, 1, "nothing is left beside it");
        std::fs::remove_dir_all(&dir).expect("clean");
    }

    #[test]
    fn a_render_that_cannot_take_its_name_is_kept() {
        let dir = std::env::temp_dir().join(format!("mish-held-{}", std::process::id()));
        // A folder has the name.
        let out = dir.join("film.mp4");
        std::fs::create_dir_all(out.join("inside")).expect("dir");
        let p = Part::new(&out);
        let path = p.path().to_path_buf();
        std::fs::write(&path, "whole").expect("write");
        let e = p.finish().expect_err("the name is taken");
        assert!(e.contains(&*path.to_string_lossy()), "{e}");
        assert!(path.is_file());
        std::fs::remove_dir_all(&dir).expect("clean");
    }
}
