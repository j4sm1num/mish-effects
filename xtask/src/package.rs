// SPDX-License-Identifier: GPL-3.0-only
//! `cargo xtask package`: installers for the system it runs on, in `out/package`
//! (docs/PACKAGING.md). macOS gets an application in a disk image, Linux a .deb, an .rpm
//! and an archive, Windows an installer. FFmpeg's libraries go in, so nothing else has to be installed.

mod linux;
mod macos;
mod windows;

use crate::{Result, cargo, step};
use std::path::{Path, PathBuf};
use std::process::Command;

/// The programs that go into a package: the application, the command line tool, and the
/// media helper, which both look for next to themselves.
const PROGRAMS: [&str; 3] = ["mish", "mish-cli", "mish-media-helper"];

pub fn run(root: &Path) -> Result {
    let mut build = cargo();
    build.args(["build", "--release", "--locked"]);
    for p in ["mish-app", "mish-cli", "mish-media-helper"] {
        build.args(["-p", p]);
    }
    if cfg!(windows) {
        // A fresh Windows has no Visual C++ runtime: it goes into the programs.
        let mut flags = std::env::var("RUSTFLAGS").unwrap_or_default();
        flags.push_str(" -C target-feature=+crt-static");
        build.env("RUSTFLAGS", flags.trim_start());
    }
    step("build", build)?;
    let out = root.join("out/package");
    if out.exists() {
        std::fs::remove_dir_all(&out).map_err(|e| format!("{}: {e}", out.display()))?;
    }
    make_dir(&out)?;
    let job = Job {
        root: root.to_path_buf(),
        built: root.join("target/release"),
        out,
        version: env!("CARGO_PKG_VERSION").to_owned(),
    };
    let made = match std::env::consts::OS {
        "macos" => macos::package(&job)?,
        "linux" => linux::package(&job)?,
        "windows" => windows::package(&job)?,
        other => return Err(format!("no installer for {other} yet")),
    };
    println!();
    for f in made {
        let size = std::fs::metadata(&f).map_or(0, |m| m.len());
        println!("package: {} ({:.1} MB)", f.display(), size as f64 / 1e6);
    }
    Ok(())
}

struct Job {
    root: PathBuf,
    /// Where cargo put the programs.
    built: PathBuf,
    out: PathBuf,
    version: String,
}

fn make_dir(p: &Path) -> Result {
    std::fs::create_dir_all(p).map_err(|e| format!("{}: {e}", p.display()))
}

fn copy(from: &Path, to: &Path) -> Result {
    if let Some(d) = to.parent() {
        make_dir(d)?;
    }
    std::fs::copy(from, to)
        .map(|_| ())
        .map_err(|e| format!("{} to {}: {e}", from.display(), to.display()))
}

fn copy_tree(from: &Path, to: &Path) -> Result {
    make_dir(to)?;
    for e in entries(from)? {
        let target = to.join(e.file_name().unwrap_or_default());
        if e.is_dir() {
            copy_tree(&e, &target)?;
        } else if e.file_name().is_some_and(|n| n != ".DS_Store") {
            copy(&e, &target)?;
        }
    }
    Ok(())
}

/// What is in a folder, by name.
fn entries(dir: &Path) -> Result<Vec<PathBuf>> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .map_err(|e| format!("{}: {e}", dir.display()))?
        .filter_map(|e| Some(e.ok()?.path()))
        .collect();
    v.sort();
    Ok(v)
}

fn read(p: &Path) -> Result<String> {
    std::fs::read_to_string(p).map_err(|e| format!("{}: {e}", p.display()))
}

fn write(p: &Path, text: &str) -> Result {
    if let Some(d) = p.parent() {
        make_dir(d)?;
    }
    std::fs::write(p, text).map_err(|e| format!("{}: {e}", p.display()))
}

/// Run a tool and give what it printed; its errors if it failed.
fn tool(name: &str, args: &[&dyn AsRef<std::ffi::OsStr>]) -> Result<String> {
    let mut c = Command::new(name);
    c.args(args.iter().map(|a| a.as_ref()));
    // Messages are read by code, so they have to be in one language.
    c.env("LC_ALL", "C");
    let o = c
        .output()
        .map_err(|e| format!("{name}: cannot start: {e}"))?;
    if o.status.success() {
        return Ok(String::from_utf8_lossy(&o.stdout).into_owned());
    }
    Err(format!(
        "{name} failed ({}): {}",
        o.status,
        String::from_utf8_lossy(&o.stderr).trim()
    ))
}

/// Our license, and those of the libraries in the package, into `dir`. Every library has
/// to have one: they may only be passed on with it.
fn licenses(job: &Job, libs: &[PathBuf], dir: &Path) -> Result {
    copy(&job.root.join("LICENSE"), &dir.join("LICENSE.txt"))?;
    copy(
        &job.root.join("THIRD_PARTY.md"),
        &dir.join("THIRD_PARTY.md"),
    )?;
    copy(
        &job.root.join("assets/fonts/OFL.txt"),
        &dir.join("IBM-Plex-OFL.txt"),
    )?;
    for lib in libs {
        let found = license_files(lib)?;
        if found.is_empty() {
            return Err(format!("no license found for {}", lib.display()));
        }
        let name = lib.file_name().unwrap_or_default().to_string_lossy();
        let name = name.split('.').next().unwrap_or(&name).to_owned();
        for f in found {
            let file = f.file_name().unwrap_or_default().to_owned();
            copy(&f, &dir.join(&name).join(file))?;
        }
    }
    Ok(())
}

fn is_license(p: &Path) -> bool {
    let n = p
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_uppercase();
    p.is_file()
        && ["LICENSE", "LICENCE", "COPYING"]
            .iter()
            .any(|k| n.starts_with(k))
}

/// The license files of the package a library came from: next to its `lib` folder
/// (Homebrew, the Linux and Windows builds of FFmpeg), or in conda's package.
fn license_files(lib: &Path) -> Result<Vec<PathBuf>> {
    let Some(home) = lib.parent().and_then(Path::parent) else {
        return Ok(Vec::new());
    };
    let meta = home.join("conda-meta");
    if !meta.is_dir() {
        return Ok(entries(home)?
            .into_iter()
            .filter(|p| is_license(p))
            .collect());
    }
    let name = format!(
        "lib/{}",
        lib.file_name().unwrap_or_default().to_string_lossy()
    );
    for m in entries(&meta)? {
        if m.extension().is_none_or(|e| e != "json") {
            continue;
        }
        let v: serde_json::Value =
            serde_json::from_str(&read(&m)?).map_err(|e| format!("{}: {e}", m.display()))?;
        let has = v["files"]
            .as_array()
            .is_some_and(|f| f.iter().any(|f| *f == name));
        let source = v["link"]["source"]
            .as_str()
            .filter(|s| !s.is_empty())
            .or(v["extracted_package_dir"].as_str());
        if let (true, Some(dir)) = (has, source) {
            let mut found = Vec::new();
            files_below(&Path::new(dir).join("info/licenses"), &mut found)?;
            return Ok(found);
        }
    }
    Ok(Vec::new())
}

fn files_below(dir: &Path, out: &mut Vec<PathBuf>) -> Result {
    if !dir.is_dir() {
        return Ok(());
    }
    for e in entries(dir)? {
        if e.is_dir() {
            files_below(&e, out)?;
        } else {
            out.push(e);
        }
    }
    Ok(())
}
