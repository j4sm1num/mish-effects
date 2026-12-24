// SPDX-License-Identifier: GPL-3.0-only
//! Linux packages: a .deb, an .rpm and an archive of the same files.
//!
//! The programs and FFmpeg's libraries live in `/usr/lib/mish-effects`, away from the
//! system's own FFmpeg; `/usr/bin` has links. The menu entry, the icons and the type of
//! `.mish` files are where every desktop looks for them.

use super::{
    Job, PROGRAMS, copy, copy_tree, entries, files_below, licenses, make_dir, sources, tool, write,
};
use crate::Result;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const HOME: &str = "usr/lib/mish-effects";
const SUMMARY: &str = "Motion graphics and compositing";
const ABOUT: &str = "Animate, composite and render video: layers, keyframes with curves, \
text, blending modes, mattes and colour management on the GPU.";

/// System libraries the programs are linked with, and the Debian packages they are in.
const SYSTEM: [(&str, &str); 11] = [
    ("libc.so.6", "libc6"),
    ("libm.so.6", "libc6"),
    ("libdl.so.2", "libc6"),
    ("libpthread.so.0", "libc6"),
    ("librt.so.1", "libc6"),
    ("libmvec.so.1", "libc6"),
    ("libresolv.so.2", "libc6"),
    ("ld-linux-", "libc6"),
    ("libgcc_s.so.1", "libgcc-s1"),
    ("libstdc++.so.6", "libstdc++6"),
    // The new name first: where it exists, the old one is a virtual package that others
    // provide too.
    ("libasound.so.2", "libasound2t64 | libasound2"),
];

/// Libraries loaded while running, which no linker knows about: the graphics driver's
/// loader and the window system.
const LOADED: [(&str, &str); 9] = [
    ("libvulkan1", "libvulkan.so.1"),
    ("libwayland-client0", "libwayland-client.so.0"),
    ("libwayland-cursor0", "libwayland-cursor.so.0"),
    ("libx11-6", "libX11.so.6"),
    ("libx11-xcb1", "libX11-xcb.so.1"),
    ("libxcursor1", "libXcursor.so.1"),
    ("libxi6", "libXi.so.6"),
    ("libxkbcommon0", "libxkbcommon.so.0"),
    ("libxkbcommon-x11-0", "libxkbcommon-x11.so.0"),
];

pub fn package(job: &Job) -> Result<Vec<PathBuf>> {
    let stage = job.out.join("stage");
    let home = stage.join(HOME);
    make_dir(&stage.join("usr/bin"))?;
    for p in PROGRAMS {
        copy(&job.built.join(p), &home.join(p))?;
        if p != "mish-media-helper" {
            let link = stage.join("usr/bin").join(p);
            tool("ln", &[&"-s", &format!("../lib/mish-effects/{p}"), &link])?;
        }
    }

    // The libraries of the FFmpeg it was built with, by the names they are asked for.
    let from = std::env::var_os("FFMPEG_DIR")
        .map(|d| PathBuf::from(d).join("lib"))
        .ok_or("FFMPEG_DIR has to name the FFmpeg the media helper was built with")?;
    let mut libs: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut system: BTreeSet<String> = BTreeSet::new();
    // Only the media helper uses them: what the other programs need is the system's, even if
    // the same is there, like the compiler's runtime.
    let helper = home.join("mish-media-helper");
    for p in PROGRAMS
        .iter()
        .map(|p| home.join(p))
        .filter(|p| *p != helper)
    {
        system.extend(needed(&tool("readelf", &[&"-d", &p])?));
    }
    let mut open = vec![helper.clone()];
    while let Some(file) = open.pop() {
        for name in needed(&tool("readelf", &[&"-d", &file])?) {
            let theirs = from.join(&name);
            if !theirs.exists() {
                system.insert(name);
                continue;
            }
            let to = home.join("lib").join(&name);
            if libs.insert(name, theirs.clone()).is_none() {
                copy(&theirs, &to)?;
                open.push(to);
            }
        }
    }
    if libs.is_empty() {
        return Err(format!("no FFmpeg libraries from {}", from.display()));
    }
    // They find each other in their own folder, whatever the system has.
    tool(
        "patchelf",
        &[&"--force-rpath", &"--set-rpath", &"$ORIGIN/lib", &helper],
    )?;
    for name in libs.keys() {
        let lib = home.join("lib").join(name);
        tool(
            "patchelf",
            &[&"--force-rpath", &"--set-rpath", &"$ORIGIN", &lib],
        )?;
    }

    let mut binaries: Vec<PathBuf> = PROGRAMS.iter().map(|p| home.join(p)).collect();
    binaries.extend(libs.keys().map(|n| home.join("lib").join(n)));
    let mut glibc = (0, 0);
    for b in &binaries {
        glibc = glibc.max(newest_glibc(&tool("readelf", &[&"-V", b])?));
    }

    let files = job.root.join("packaging/linux");
    let share = stage.join("usr/share");
    copy(
        &files.join("mish-effects.desktop"),
        &share.join("applications/mish-effects.desktop"),
    )?;
    copy(
        &files.join("mish-effects.xml"),
        &share.join("mime/packages/mish-effects.xml"),
    )?;
    copy_tree(
        &job.root.join("assets/brand/linux/hicolor"),
        &share.join("icons/hicolor"),
    )?;
    let real: Vec<PathBuf> = libs.into_values().collect();
    let doc = share.join("doc/mish-effects");
    licenses(job, &real, &doc.join("licenses"))?;
    write(
        &doc.join("copyright"),
        "MISH Effects, https://github.com/j4sm1num/mish-effects\n\
         License: GPL-3.0-only, see licenses/LICENSE.txt.\n\
         The licenses of the libraries that come with it are in the same folder.\n",
    )?;
    // Files are as readable as the system expects, whoever built the package.
    tool("chmod", &[&"-R", &"u=rwX,go=rX", &stage])?;

    let arch = std::env::consts::ARCH;
    let base = format!("mish-effects-{}-linux-{arch}", job.version);
    let mut made = vec![
        deb(job, &stage, &base, &depends(&system, glibc)?)?,
        rpm(job, &stage, &base, &rpm_requires(&system, glibc))?,
        archive(job, &stage, &base)?,
    ];
    made.extend(sources::recipes(job, &real)?);
    println!(
        "package: {} libraries inside, runs with glibc {}.{} and later",
        real.len(),
        glibc.0,
        glibc.1
    );
    Ok(made)
}

/// The libraries a binary is linked with (`readelf -d`).
fn needed(text: &str) -> Vec<String> {
    text.lines()
        .filter(|l| l.contains("(NEEDED)"))
        .filter_map(|l| Some(l.split_once('[')?.1.split_once(']')?.0.to_owned()))
        .collect()
}

/// The newest glibc a binary asks for (`readelf -V`): the system has to have that one.
fn newest_glibc(text: &str) -> (u32, u32) {
    text.split("GLIBC_")
        .skip(1)
        .filter_map(|t| {
            let end = t
                .find(|c: char| !c.is_ascii_digit() && c != '.')
                .unwrap_or(t.len());
            let mut n = t[..end].split('.').map(str::parse);
            Some((n.next()?.ok()?, n.next()?.ok()?))
        })
        .max()
        .unwrap_or((0, 0))
}

/// The Debian packages needed. An unknown library is an error: the package would install
/// and not start.
fn depends(system: &BTreeSet<String>, glibc: (u32, u32)) -> Result<Vec<String>> {
    let mut out = vec![format!("libc6 (>= {}.{})", glibc.0, glibc.1)];
    for name in system {
        let (_, package) = SYSTEM
            .iter()
            .find(|(n, _)| name == n || n.ends_with('-') && name.starts_with(n))
            .ok_or_else(|| format!("no package known for {name}"))?;
        if *package != "libc6" && !out.iter().any(|p| p == package) {
            out.push((*package).to_owned());
        }
    }
    out.extend(LOADED.iter().map(|(p, _)| (*p).to_owned()));
    Ok(out)
}

fn deb(job: &Job, stage: &Path, base: &str, depends: &[String]) -> Result<PathBuf> {
    let root = job.out.join("deb");
    tool("cp", &[&"-a", &stage, &root])?;
    let mut all = Vec::new();
    files_below(&root.join("usr"), &mut all)?;
    let size: u64 = all
        .iter()
        .filter_map(|f| std::fs::symlink_metadata(f).ok())
        .map(|m| m.len())
        .sum();
    let arch = tool("dpkg", &[&"--print-architecture"])?;
    write(
        &root.join("DEBIAN/control"),
        &format!(
            "Package: mish-effects\n\
             Version: {}\n\
             Architecture: {}\n\
             Section: video\n\
             Priority: optional\n\
             Installed-Size: {}\n\
             Depends: {}\n\
             Recommends: mesa-vulkan-drivers, xdg-desktop-portal, libfontconfig1\n\
             Homepage: https://github.com/j4sm1num/mish-effects\n\
             Maintainer: j4sm1num <199264889+j4sm1num@users.noreply.github.com>\n\
             Description: {SUMMARY}\n {ABOUT}\n",
            job.version,
            arch.trim(),
            size.div_ceil(1024),
            depends.join(", ")
        ),
    )?;
    let out = job.out.join(format!("{base}.deb"));
    tool(
        "dpkg-deb",
        &[&"--root-owner-group", &"--build", &root, &out],
    )?;
    Ok(out)
}

/// What the system has to have, by library, as package names differ between systems: what
/// the programs and the libraries inside are linked with and is not inside, and what is
/// loaded while running.
fn rpm_requires(system: &BTreeSet<String>, glibc: (u32, u32)) -> Vec<String> {
    let linked = system.iter().filter(|n| !n.starts_with("ld-linux"));
    let loaded = LOADED.iter().map(|(_, lib)| *lib);
    let all: BTreeSet<&str> = linked.map(String::as_str).chain(loaded).collect();
    let mut out = vec![format!("libc.so.6(GLIBC_{}.{})(64bit)", glibc.0, glibc.1)];
    out.extend(all.into_iter().map(|lib| format!("{lib}()(64bit)")));
    out
}

fn rpm(job: &Job, stage: &Path, base: &str, requires: &[String]) -> Result<PathBuf> {
    let top = job.out.join("rpm");
    let arch = std::env::consts::ARCH;
    let requires: String = requires
        .iter()
        .map(|r| format!("Requires: {r}\n"))
        .collect();
    let spec = format!(
        "Name: mish-effects\n\
         Version: {version}\n\
         Release: 1\n\
         Summary: {SUMMARY}\n\
         License: GPL-3.0-only\n\
         URL: https://github.com/j4sm1num/mish-effects\n\
         {requires}\
         Recommends: mesa-vulkan-drivers\n\
         Recommends: xdg-desktop-portal\n\
         Recommends: fontconfig\n\
         # The libraries inside are for this program only, and are not looked for outside.\n\
         %global __provides_exclude_from ^/{HOME}/lib/.*$\n\
         # What they need is said above: rpm would look for those inside in the system.\n\
         %global __requires_exclude_from ^/{HOME}/(lib/.*|mish-media-helper)$\n\
         %global debug_package %{{nil}}\n\
         %global __os_install_post %{{nil}}\n\
         %description\n{ABOUT}\n\
         %install\ncp -a \"{stage}/.\" \"%{{buildroot}}/\"\n\
         %files\n\
         /{HOME}\n\
         /usr/bin/mish\n\
         /usr/bin/mish-cli\n\
         /usr/share/applications/mish-effects.desktop\n\
         /usr/share/mime/packages/mish-effects.xml\n\
         /usr/share/icons/hicolor/*/apps/mish-effects*\n\
         /usr/share/doc/mish-effects\n",
        version = job.version,
        stage = stage.display(),
    );
    let file = top.join("mish-effects.spec");
    write(&file, &spec)?;
    let define = format!("_topdir {}", top.display());
    tool("rpmbuild", &[&"-bb", &"--define", &define, &file])?;
    let made = entries(&top.join("RPMS").join(arch))?
        .into_iter()
        .next()
        .ok_or("rpmbuild made nothing")?;
    let out = job.out.join(format!("{base}.rpm"));
    copy(&made, &out)?;
    Ok(out)
}

/// For other systems: the same tree, to unpack anywhere and start from `usr/bin/mish`.
fn archive(job: &Job, stage: &Path, base: &str) -> Result<PathBuf> {
    let out = job.out.join(format!("{base}.tar.gz"));
    // S: not in the targets of links, which start with a dot too.
    let name = format!("s,^\\.,{base},S");
    let args: [&dyn AsRef<std::ffi::OsStr>; 9] = [
        &"--owner=0",
        &"--group=0",
        &"--transform",
        &name,
        &"-czf",
        &out,
        &"-C",
        &stage,
        &".",
    ];
    tool("tar", &args)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_rpm_asks_for_what_is_not_inside() {
        let system = ["libc.so.6", "libasound.so.2", "ld-linux-x86-64.so.2"];
        let r = rpm_requires(&system.map(str::to_owned).into(), (2, 35));
        assert_eq!(r[0], "libc.so.6(GLIBC_2.35)(64bit)");
        for lib in ["libasound.so.2", "libvulkan.so.1", "libc.so.6"] {
            assert!(r.contains(&format!("{lib}()(64bit)")), "{lib}: {r:?}");
        }
        assert!(!r.iter().any(|r| r.contains("ld-linux")));
    }

    #[test]
    fn linked_libraries_are_read() {
        let text = " 0x0000000000000001 (NEEDED)   Shared library: [libavcodec.so.63]\n \
                    0x000000000000001d (RUNPATH)  Library runpath: [/x/lib]\n \
                    0x0000000000000001 (NEEDED)   Shared library: [libc.so.6]\n";
        assert_eq!(needed(text), ["libavcodec.so.63", "libc.so.6"]);
    }

    #[test]
    fn versions_are_compared_as_numbers() {
        let text = "Name: GLIBC_2.9  Flags: none\nName: GLIBC_2.34 \nName: GLIBC_2.2.5\n\
                    Name: GLIBC_PRIVATE\nName: GLIBCXX_3.4.30\n";
        assert_eq!(newest_glibc(text), (2, 34));
    }

    /// What FFmpeg 9.1 for Linux is linked with, as the builds used for packages are.
    #[test]
    fn everything_ffmpeg_asks_for_is_known() {
        let asked = [
            "ld-linux-x86-64.so.2",
            "libc.so.6",
            "libdl.so.2",
            "libgcc_s.so.1",
            "libm.so.6",
            "libmvec.so.1",
            "libpthread.so.0",
            "libresolv.so.2",
            "librt.so.1",
        ];
        let d = depends(&asked.map(str::to_owned).into(), (2, 28)).expect("known");
        assert_eq!(d[..2], ["libc6 (>= 2.28)", "libgcc-s1"]);
        assert_eq!(d.len(), 2 + LOADED.len());
    }

    #[test]
    fn unknown_libraries_stop_the_package() {
        let set = |v: &[&str]| v.iter().map(|s| (*s).to_owned()).collect();
        let d = depends(
            &set(&["libc.so.6", "libasound.so.2", "ld-linux-x86-64.so.2"]),
            (2, 35),
        )
        .expect("known");
        assert_eq!(d[0], "libc6 (>= 2.35)");
        assert_eq!(d[1], "libasound2t64 | libasound2");
        assert!(d.contains(&"libvulkan1".to_owned()));
        assert!(depends(&set(&["libmystery.so.1"]), (2, 35)).is_err());
    }
}
