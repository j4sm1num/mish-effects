// SPDX-License-Identifier: GPL-3.0-only
//! The macOS application and its disk image.
//!
//! The media helper links FFmpeg by absolute path or through an rpath into the machine it
//! was built on. All libraries it reaches outside the system go into `Frameworks`, and
//! every reference is turned to them; then everything is signed again, as changing a
//! binary voids its signature and Apple silicon refuses to run it without one.

use super::{Job, PROGRAMS, copy, licenses, make_dir, read, sources, tool, write};
use crate::Result;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const FRAMEWORKS: &str = "@executable_path/../Frameworks";

pub fn package(job: &Job) -> Result<Vec<PathBuf>> {
    let stage = job.out.join("dmg");
    let app = stage.join("MISH Effects.app");
    let contents = app.join("Contents");
    let (bin, frameworks) = (contents.join("MacOS"), contents.join("Frameworks"));
    make_dir(&frameworks)?;
    for p in PROGRAMS {
        copy(&job.built.join(p), &bin.join(p))?;
    }

    // Find what the programs reach, by the name they reach it by.
    let mut libs: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut open: Vec<PathBuf> = PROGRAMS.iter().map(|p| job.built.join(p)).collect();
    while let Some(file) = open.pop() {
        let info = Binary::read(&file)?;
        for dep in info.foreign() {
            let real = info
                .resolve(dep, &file)
                .ok_or_else(|| format!("{} needs {dep}, which is not found", file.display()))?;
            match libs.get(file_name(dep)) {
                Some(known) if *known == real => {}
                Some(known) => {
                    return Err(format!(
                        "two libraries called {}: {} and {}",
                        file_name(dep),
                        known.display(),
                        real.display()
                    ));
                }
                None => {
                    libs.insert(file_name(dep).to_owned(), real.clone());
                    open.push(real);
                }
            }
        }
    }
    let mut binaries: Vec<PathBuf> = Vec::new();
    for (name, real) in &libs {
        let to = frameworks.join(name);
        copy(real, &to)?;
        tool("chmod", &[&"u+w", &to])?;
        tool(
            "install_name_tool",
            &[&"-id", &format!("@rpath/{name}"), &to],
        )?;
        binaries.push(to);
    }
    binaries.extend(PROGRAMS.iter().map(|p| bin.join(p)));
    for b in &binaries {
        redirect(b, b.starts_with(&bin))?;
    }
    // The newest system any part asks for is the oldest one the whole runs on.
    let mut oldest = (11, 0);
    for b in &binaries {
        let info = Binary::read(b)?;
        info.check(b, &frameworks)?;
        oldest = oldest.max(info.macos);
    }

    let plist = read(&job.root.join("packaging/macos/Info.plist"))?
        .replace("@VERSION@", &job.version)
        .replace("@MACOS@", &format!("{}.{}", oldest.0, oldest.1));
    write(&contents.join("Info.plist"), &plist)?;
    let resources = contents.join("Resources");
    copy(
        &job.root.join("assets/brand/icon.icns"),
        &resources.join("icon.icns"),
    )?;
    let real: Vec<PathBuf> = libs.into_values().collect();
    licenses(job, &real, &resources.join("licenses"))?;

    // Without an identity the signature is the machine's own, which runs but is not known
    // to Gatekeeper.
    let identity = std::env::var("MISH_SIGN_IDENTITY").unwrap_or_else(|_| "-".into());
    for b in to_sign(&binaries, &app) {
        let mut args: Vec<&dyn AsRef<std::ffi::OsStr>> = vec![&"--force", &"--sign", &identity];
        if identity != "-" {
            args.extend([
                &"--timestamp" as &dyn AsRef<std::ffi::OsStr>,
                &"--options",
                &"runtime",
            ]);
        }
        args.push(&b);
        tool("codesign", &args)?;
    }
    tool("codesign", &[&"--verify", &"--deep", &"--strict", &app])?;

    // Dragging onto this link installs the application.
    tool(
        "ln",
        &[&"-s", &"/Applications", &stage.join("Applications")],
    )?;
    let arch = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        a => a,
    };
    let dmg = job
        .out
        .join(format!("MISH-Effects-{}-macos-{arch}.dmg", job.version));
    let dmg_args: [&dyn AsRef<std::ffi::OsStr>; 9] = [
        &"create",
        &"-volname",
        &"MISH Effects",
        &"-srcfolder",
        &stage,
        &"-format",
        &"UDZO",
        &"-ov",
        &dmg,
    ];
    tool("hdiutil", &dmg_args)?;
    println!(
        "package: {} libraries inside, runs on macOS {}.{} and later",
        real.len(),
        oldest.0,
        oldest.1
    );
    Ok([Some(dmg), sources::recipes(job, &real)?]
        .into_iter()
        .flatten()
        .collect())
}

/// What to sign, in order: inside out, as a signature covers what it contains. Signing the
/// main program signs the application around it, so it goes last, as the application: before
/// that the programs next to it have to be signed. (Apple silicon hides a wrong order, as
/// its linker signs everything it makes.)
fn to_sign(binaries: &[PathBuf], app: &Path) -> Vec<PathBuf> {
    let main = app.join("Contents/MacOS").join(PROGRAMS[0]);
    let inside = binaries.iter().filter(|b| **b != main).cloned();
    inside.chain([app.to_path_buf()]).collect()
}

fn file_name(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// Turn every reference of a binary to the libraries in the package.
fn redirect(file: &Path, program: bool) -> Result {
    let info = Binary::read(file)?;
    let mut args: Vec<String> = Vec::new();
    for dep in info.foreign() {
        let to = format!("@rpath/{}", file_name(dep));
        if dep != to {
            args.extend(["-change".into(), dep.to_owned(), to]);
        }
    }
    // Folders of the machine it was built on: useless elsewhere, and a way in for others.
    for r in &info.rpaths {
        args.extend(["-delete_rpath".into(), r.clone()]);
    }
    if program {
        args.extend(["-add_rpath".into(), FRAMEWORKS.into()]);
    }
    if args.is_empty() {
        return Ok(());
    }
    let mut all: Vec<&dyn AsRef<std::ffi::OsStr>> = Vec::new();
    for a in &args {
        all.push(a);
    }
    all.push(&file);
    tool("install_name_tool", &all).map(|_| ())
}

/// What `otool` says about a binary.
#[derive(Debug, Default, PartialEq)]
struct Binary {
    id: Option<String>,
    deps: Vec<String>,
    rpaths: Vec<String>,
    /// The oldest macOS it runs on.
    macos: (u32, u32),
}

impl Binary {
    fn read(file: &Path) -> Result<Binary> {
        Ok(Binary::parse(&tool("otool", &[&"-l", &file])?))
    }

    /// From the load commands (`otool -l`).
    fn parse(text: &str) -> Binary {
        let mut b = Binary::default();
        let mut cmd = "";
        for line in text.lines() {
            let mut words = line.split_whitespace();
            let (key, value) = (words.next().unwrap_or(""), words.next().unwrap_or(""));
            // Paths may have spaces: everything up to "(offset".
            let path = || {
                let l = line.trim_start();
                let l = l.split_once(' ').map_or("", |(_, r)| r);
                l.rsplit_once(" (offset").map_or(l, |(p, _)| p).to_owned()
            };
            match (key, cmd) {
                ("cmd", _) => cmd = value,
                ("name", "LC_ID_DYLIB") => b.id = Some(path()),
                ("name", c) if c.starts_with("LC_") && c.contains("_DYLIB") => {
                    b.deps.push(path());
                }
                ("path", "LC_RPATH") => b.rpaths.push(path()),
                ("minos", "LC_BUILD_VERSION") | ("version", "LC_VERSION_MIN_MACOSX") => {
                    let mut n = value.split('.').map(|n| n.parse().unwrap_or(0));
                    b.macos = (n.next().unwrap_or(0), n.next().unwrap_or(0));
                }
                _ => {}
            }
        }
        b
    }

    /// Libraries that are not part of the system.
    fn foreign(&self) -> impl Iterator<Item = &str> {
        self.deps
            .iter()
            .map(String::as_str)
            .filter(|d| !d.starts_with("/usr/lib/") && !d.starts_with("/System/"))
    }

    /// The file behind a reference from `file`.
    fn resolve(&self, dep: &str, file: &Path) -> Option<PathBuf> {
        let here = file.canonicalize().ok()?.parent()?.to_path_buf();
        let place = |p: &str| -> PathBuf {
            for own in ["@loader_path", "@executable_path"] {
                if let Some(rest) = p.strip_prefix(own) {
                    return here.join(rest.trim_start_matches('/'));
                }
            }
            PathBuf::from(p)
        };
        let candidates: Vec<PathBuf> = match dep.strip_prefix("@rpath/") {
            // A library's rpaths can be those of the program that loads it; the ones it
            // came with are in its own folder.
            Some(name) => self
                .rpaths
                .iter()
                .map(|r| place(r).join(name))
                .chain([here.join(name)])
                .collect(),
            None => vec![place(dep)],
        };
        candidates.iter().find_map(|c| c.canonicalize().ok())
    }

    /// Nothing may point out of the package any more.
    fn check(&self, file: &Path, frameworks: &Path) -> Result {
        for d in self.foreign() {
            let inside = d
                .strip_prefix("@rpath/")
                .is_some_and(|n| frameworks.join(n).is_file());
            if !inside {
                return Err(format!("{} still needs {d}", file.display()));
            }
        }
        match self.rpaths.iter().find(|r| *r != FRAMEWORKS) {
            Some(r) => Err(format!("{} still looks in {r}", file.display())),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_commands_are_read() {
        let b = Binary::parse(
            "lib.dylib:\n\
             Load command 3\n          cmd LC_ID_DYLIB\n      cmdsize 56\n         name /opt/x/lib/libx.1.dylib (offset 24)\n\
             Load command 9\n      cmd LC_BUILD_VERSION\n  cmdsize 32\n platform 1\n    minos 12.3\n      sdk 15.0\n\
             Load command 11\n          cmd LC_LOAD_DYLIB\n      cmdsize 56\n         name /opt/My Libs/liby.2.dylib (offset 24)\n   time stamp 2\n      current version 1.0.0\n\
             Load command 12\n          cmd LC_LOAD_WEAK_DYLIB\n      cmdsize 56\n         name @rpath/libz.dylib (offset 24)\n\
             Load command 13\n          cmd LC_LOAD_DYLIB\n      cmdsize 56\n         name /usr/lib/libSystem.B.dylib (offset 24)\n\
             Load command 14\n          cmd LC_RPATH\n      cmdsize 40\n         path @loader_path/ (offset 12)\n",
        );
        assert_eq!(b.id.as_deref(), Some("/opt/x/lib/libx.1.dylib"));
        assert_eq!(
            b.foreign().collect::<Vec<_>>(),
            ["/opt/My Libs/liby.2.dylib", "@rpath/libz.dylib"]
        );
        assert_eq!(b.rpaths, ["@loader_path/"]);
        assert_eq!(b.macos, (12, 3));
    }

    #[test]
    fn the_application_is_signed_after_the_programs_in_it() {
        let app = Path::new("/x/MISH Effects.app");
        let bin = |n: &str| app.join("Contents/MacOS").join(n);
        let lib = app.join("Contents/Frameworks/liba.dylib");
        let all = [vec![lib.clone()], PROGRAMS.map(bin).to_vec()].concat();
        let order = to_sign(&all, app);
        let rest = PROGRAMS[1..].iter().map(|p| bin(p));
        let want: Vec<PathBuf> = [lib].into_iter().chain(rest).chain([app.into()]).collect();
        assert_eq!(order, want);
    }

    #[test]
    fn references_out_of_the_package_are_refused() {
        let b = |deps: &[&str], rpaths: &[&str]| Binary {
            deps: deps.iter().map(|s| (*s).to_owned()).collect(),
            rpaths: rpaths.iter().map(|s| (*s).to_owned()).collect(),
            ..Binary::default()
        };
        let (f, none) = (Path::new("mish"), Path::new("/nowhere"));
        assert!(
            b(&["/usr/lib/libc++.1.dylib"], &[FRAMEWORKS])
                .check(f, none)
                .is_ok()
        );
        assert!(
            b(&["/opt/homebrew/lib/liba.dylib"], &[])
                .check(f, none)
                .is_err()
        );
        assert!(b(&["@rpath/liba.dylib"], &[]).check(f, none).is_err());
        assert!(b(&[], &["/opt/homebrew/lib"]).check(f, none).is_err());
    }
}
