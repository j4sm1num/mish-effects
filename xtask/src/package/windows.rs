// SPDX-License-Identifier: GPL-3.0-only
//! The Windows installer: the programs with FFmpeg's libraries next to them, put into one
//! file by Inno Setup (`packaging/windows/mish-effects.iss`).
//!
//! Windows looks for a program's libraries in the program's own folder first, so the
//! machine's own FFmpeg does not matter.

use super::{Job, PROGRAMS, copy, licenses, make_dir, sources, tool};
use crate::Result;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Libraries every Windows 10 has. Another one is an error: the program would install and
/// not start. `VCRUNTIME140.dll` is not here on purpose: a fresh Windows lacks it, so the
/// programs are built with the runtime inside.
const SYSTEM: &[&str] = &[
    "advapi32.dll",
    "avicap32.dll",
    "bcrypt.dll",
    "bcryptprimitives.dll",
    "cfgmgr32.dll",
    "combase.dll",
    "comctl32.dll",
    "comdlg32.dll",
    "crypt32.dll",
    "d2d1.dll",
    "d3d11.dll",
    "d3d12.dll",
    "dnsapi.dll",
    "dwmapi.dll",
    "dwrite.dll",
    "dxgi.dll",
    "gdi32.dll",
    "imm32.dll",
    "iphlpapi.dll",
    "kernel32.dll",
    "mf.dll",
    "mfplat.dll",
    "mfreadwrite.dll",
    "mmdevapi.dll",
    "msimg32.dll",
    "msvcrt.dll",
    "ncrypt.dll",
    "normaliz.dll",
    "ntdll.dll",
    "ole32.dll",
    "oleaut32.dll",
    "opengl32.dll",
    "powrprof.dll",
    "propsys.dll",
    "rpcrt4.dll",
    "secur32.dll",
    "setupapi.dll",
    "shell32.dll",
    "shlwapi.dll",
    "uiautomationcore.dll",
    "user32.dll",
    "userenv.dll",
    "usp10.dll",
    "uxtheme.dll",
    "version.dll",
    "winmm.dll",
    "ws2_32.dll",
];

pub fn package(job: &Job) -> Result<Vec<PathBuf>> {
    let from = std::env::var_os("FFMPEG_DIR")
        .map(|d| PathBuf::from(d).join("bin"))
        .ok_or("FFMPEG_DIR has to name the FFmpeg the media helper was built with")?;
    let stage = job.out.join("stage");
    make_dir(&stage)?;
    let mut open = Vec::new();
    for p in PROGRAMS {
        let file = format!("{p}.exe");
        copy(&job.built.join(&file), &stage.join(&file))?;
        open.push(stage.join(file));
    }
    let app = Image::read(&open[0])?;
    if !app.windowed {
        return Err("mish.exe would open a console window next to its own".into());
    }

    let mut libs: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut unknown: BTreeSet<String> = BTreeSet::new();
    while let Some(file) = open.pop() {
        for name in Image::read(&file)?.imports {
            let name = name.to_ascii_lowercase();
            if SYSTEM.contains(&name.as_str())
                || name.starts_with("api-ms-win-")
                || libs.contains_key(&name)
            {
                continue;
            }
            let theirs = from.join(&name);
            if theirs.is_file() {
                let to = stage.join(&name);
                copy(&theirs, &to)?;
                libs.insert(name, theirs);
                open.push(to);
            } else {
                unknown.insert(format!("{name} (for {})", file_name(&file)));
            }
        }
    }
    if !unknown.is_empty() {
        let list = unknown.into_iter().collect::<Vec<_>>().join(", ");
        return Err(format!("not a known part of Windows: {list}"));
    }
    if libs.is_empty() {
        return Err(format!("no FFmpeg libraries from {}", from.display()));
    }
    let count = libs.len();
    let real: Vec<PathBuf> = libs.into_values().collect();
    licenses(job, &real, &stage.join("licenses"))?;

    let name = format!(
        "MISH-Effects-{}-windows-{}-setup",
        job.version,
        std::env::consts::ARCH
    );
    let define = |k: &str, v: &str| format!("/D{k}={v}");
    let script = job.root.join("packaging/windows/mish-effects.iss");
    let path = |p: &Path| p.to_string_lossy().into_owned();
    tool(
        &compiler()?,
        &[
            &"/Qp",
            &define("Version", &job.version),
            &define("Stage", &path(&stage)),
            &define("Out", &path(&job.out)),
            &define("Name", &name),
            &define("Icon", &path(&job.root.join("assets/brand/icon.ico"))),
            &script,
        ],
    )?;
    println!("package: {count} libraries inside, runs on Windows 10 and later");
    let made = job.out.join(name + ".exe");
    Ok([Some(made), sources::recipes(job, &real)?]
        .into_iter()
        .flatten()
        .collect())
}

fn file_name(p: &Path) -> String {
    p.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// Inno Setup's compiler: `MISH_ISCC`, or where its own installer puts it.
fn compiler() -> Result<String> {
    if let Ok(p) = std::env::var("MISH_ISCC") {
        return Ok(p);
    }
    ["LOCALAPPDATA", "ProgramFiles(x86)", "ProgramFiles"]
        .iter()
        .filter_map(|v| std::env::var_os(v).map(PathBuf::from))
        .flat_map(|d| [d.join("Programs/Inno Setup 6"), d.join("Inno Setup 6")])
        .map(|d| d.join("ISCC.exe"))
        .find(|p| p.is_file())
        .map(|p| p.to_string_lossy().into_owned())
        .ok_or_else(|| {
            "Inno Setup 6 is needed: https://jrsoftware.org/isinfo.php, or its ISCC.exe in MISH_ISCC"
                .to_owned()
        })
}

/// What the header of a 64-bit program or library says.
#[derive(Debug, PartialEq)]
struct Image {
    /// Libraries loaded with it, and those loaded at the first call.
    imports: Vec<String>,
    /// Without a console of its own.
    windowed: bool,
}

impl Image {
    fn read(p: &Path) -> Result<Image> {
        let bytes = std::fs::read(p).map_err(|e| format!("{}: {e}", p.display()))?;
        Image::parse(&bytes).ok_or_else(|| format!("{}: not a 64-bit program", p.display()))
    }

    /// The PE format: <https://learn.microsoft.com/windows/win32/debug/pe-format>.
    fn parse(b: &[u8]) -> Option<Image> {
        let u16_at = |at: usize| Some(u16::from_le_bytes(b.get(at..at + 2)?.try_into().ok()?));
        let u32_at = |at: usize| {
            let v = u32::from_le_bytes(b.get(at..at + 4)?.try_into().ok()?);
            usize::try_from(v).ok()
        };
        let pe = u32_at(0x3c)?;
        if b.get(pe..pe + 4)? != b"PE\0\0" {
            return None;
        }
        let sections = usize::from(u16_at(pe + 6)?);
        let optional = pe + 24;
        if u16_at(optional)? != 0x20b {
            return None;
        }
        let table = optional + usize::from(u16_at(pe + 20)?);
        // Where an address of the loaded image is in the file.
        let place = |rva: usize| {
            (0..sections).find_map(|i| {
                let s = table + i * 40;
                let (start, size, raw) = (u32_at(s + 12)?, u32_at(s + 16)?, u32_at(s + 20)?);
                (start..start + size)
                    .contains(&rva)
                    .then(|| rva - start + raw)
            })
        };
        let text = |rva: usize| {
            let from = place(rva)?;
            let len = b.get(from..)?.iter().position(|c| *c == 0)?;
            String::from_utf8(b[from..from + len].to_vec()).ok()
        };
        let mut imports = Vec::new();
        // Data directory 1: imports, 20 bytes each with the name at 12. Directory 13: the
        // delayed ones, 32 bytes with the name at 4.
        for (directory, size, name) in [(1, 20, 12), (13, 32, 4)] {
            if directory >= u32_at(optional + 108)? {
                continue;
            }
            let rva = u32_at(optional + 112 + directory * 8)?;
            if rva == 0 {
                continue;
            }
            let mut at = place(rva)?;
            loop {
                let n = u32_at(at + name)?;
                if n == 0 {
                    break;
                }
                imports.push(text(n)?);
                at += size;
            }
        }
        Some(Image {
            imports,
            windowed: u16_at(optional + 68)? == 2,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn a_program_tells_what_it_needs() {
        let me = std::env::current_exe().expect("a path");
        let image = Image::read(&me).expect("a program");
        assert!(!image.windowed, "tests print");
        let has = |n: &str| image.imports.iter().any(|i| i.eq_ignore_ascii_case(n));
        assert!(has("kernel32.dll"), "{:?}", image.imports);
    }

    #[test]
    fn something_else_is_not_a_program() {
        assert_eq!(Image::parse(b""), None);
        assert_eq!(Image::parse(&[0; 256]), None);
        let mut short = vec![0; 0x40];
        short[..2].copy_from_slice(b"MZ");
        short[0x3c] = 0x40;
        short.extend(b"PE\0\0\x64\x86\x01\0");
        assert_eq!(Image::parse(&short), None, "cut short");
    }
}
