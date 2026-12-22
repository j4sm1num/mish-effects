// SPDX-License-Identifier: GPL-3.0-only
//! The source of the libraries in our packages. FFmpeg, x264 and x265 are under the GPL:
//! whoever gets an installer has to be able to get the source of everything that is linked
//! together there, in the same versions, and what it was built with.
//!
//! Packages are made with conda-forge's libraries, and each of those says where its source
//! is, what its checksum is, and how it was patched and built. `cargo xtask package` puts
//! that next to the installer; `cargo xtask sources` gets the source for all of them.

use super::conda::{Environment, Package};
use super::{Job, copy_tree, entries, make_dir, read, tool, write};
use crate::Result;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use yaml_rust2::{Yaml, YamlLoader};

/// Microsoft's runtime for programs built with its compiler. It has no source to give, and
/// the GPL does not ask for that of what comes with a compiler.
const OF_THE_SYSTEM: [&str; 4] = ["vc14_runtime", "vcomp14", "ucrt", "vs2015_runtime"];

/// Other places for an archive that its own no longer gives out, by its checksum. Which place
/// it is does not matter: the checksum says whether it is the same.
const ELSEWHERE: [(&str, &str); 2] = [
    // x265 3.5
    (
        "e70a3335cacacbba0b3a20ec6fecd6783932288ebc8163ad74bcc9606477cae8",
        "https://download.videolan.org/pub/videolan/x265/x265_3.5.tar.gz",
    ),
    (
        "e70a3335cacacbba0b3a20ec6fecd6783932288ebc8163ad74bcc9606477cae8",
        "https://deb.debian.org/debian/pool/main/x/x265/x265_3.5.orig.tar.gz",
    ),
];

/// Archives that were packed again since, so that nobody has the old one: the checksum in the
/// recipe, the release of the authors with the same files, and its checksum. Before one is
/// added here the files of both have to be compared.
const PACKED_AGAIN: [(&str, &str, &str); 1] = [
    // libdrm 2.4.134: GitLab makes its archives anew now and then.
    (
        "6b18e4834b0c061232cb5c11e98a6ecdc72ebc6bc282d124406b7a9d4e089ce2",
        "https://dri.freedesktop.org/libdrm/libdrm-2.4.134.tar.xz",
        "ac5e74d157830eb8bee44c6a6bf3ad49774ef0dd2a72bdad74a8f20308b52a95",
    ),
];

/// One archive: where it can be got, and its checksum.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Source {
    urls: Vec<String>,
    sha256: String,
}

/// The recipes of the libraries in a package as an archive next to it. None if they are not
/// conda-forge's: such a package is for trying, not for passing on.
pub(super) fn recipes(job: &Job, libs: &[PathBuf]) -> Result<Option<PathBuf>> {
    let Some(env) = libs
        .first()
        .map(|l| Environment::around(l))
        .transpose()?
        .flatten()
    else {
        println!("package: its libraries do not say where their source is: do not pass it on");
        return Ok(None);
    };
    let mut packages: BTreeMap<String, Package> = BTreeMap::new();
    for lib in libs {
        let own = env.owner(lib);
        let p = own.ok_or_else(|| format!("{} is of no package", lib.display()))?;
        if !OF_THE_SYSTEM.contains(&p.name.as_str()) {
            packages.insert(p.name.clone(), p.clone());
        }
    }
    let arch = std::env::consts::ARCH;
    let name = format!(
        "mish-effects-{}-{}-{arch}-library-recipes",
        job.version,
        std::env::consts::OS
    );
    let stage = job.out.join(&name);
    let mut list = Vec::new();
    for p in packages.values() {
        let from = p.dir.join("info/recipe");
        let sources = sources_of(&from).map_err(|e| format!("{} {}: {e}", p.name, p.version))?;
        let folder = format!("{}-{}-{}", p.name, p.version.replace('!', "_"), p.build);
        copy_tree(&from, &stage.join(&folder))?;
        let sources: Vec<Value> = sources
            .iter()
            .map(|s| json!({ "urls": s.urls, "sha256": s.sha256 }))
            .collect();
        list.push(json!({
            "name": p.name,
            "version": p.version,
            "build": p.build,
            "recipe": folder,
            "sources": sources,
        }));
    }
    let list = serde_json::to_string_pretty(&list).map_err(|e| e.to_string())?;
    write(&stage.join(LIST), &(list + "\n"))?;
    let file = job.out.join(name.clone() + ".tar.gz");
    tool("tar", &[&"-czf", &file, &"-C", &job.out, &name])?;
    println!("package: source of {} libraries is known", packages.len());
    Ok(Some(file))
}

const LIST: &str = "sources.json";

/// The sources a recipe names. It is an error if it names none, or one without a checksum:
/// then nobody could tell whether it is the right one.
fn sources_of(recipe: &Path) -> Result<Vec<Source>> {
    // Written when the package was built, with everything filled in.
    for name in ["rendered_recipe.yaml", "meta.yaml"] {
        let file = recipe.join(name);
        if file.is_file() {
            return parse(&read(&file)?);
        }
    }
    Err("there is no recipe".into())
}

fn parse(text: &str) -> Result<Vec<Source>> {
    let all = YamlLoader::load_from_str(text).map_err(|e| e.to_string())?;
    let top = all.first().ok_or("an empty recipe")?;
    let recipe = &top["recipe"];
    // What was filled in last says it best; a recipe that makes several packages at once has
    // the source with what they share.
    let whole = [&top["finalized_sources"], &top["source"], &recipe["source"]];
    let shared = [&top["finalized_cache_sources"], &recipe["cache"]["source"]];
    let there = |s: &&&Yaml| !s.is_badvalue() && !s.is_null();
    let found = [whole.iter().find(there), shared.iter().find(there)];
    let mut out: Vec<Source> = Vec::new();
    for source in found.into_iter().flatten() {
        let one = std::slice::from_ref(*source);
        for s in source.as_vec().map_or(one, Vec::as_slice) {
            out.extend(archive(s)?.filter(|s| !out.contains(s)));
        }
    }
    if out.is_empty() {
        return Err("it names no source".into());
    }
    Ok(out)
}

/// One of the sources of a recipe. None for a file of the recipe itself, which is there.
fn archive(s: &Yaml) -> Result<Option<Source>> {
    let url = &s["url"];
    if url.is_badvalue() {
        return match s["path"].is_badvalue() {
            true => Err("a source that is no archive".into()),
            false => Ok(None),
        };
    }
    let text = |y: &Yaml| y.as_str().map(str::to_owned);
    let urls: Vec<String> = match url.as_vec() {
        Some(v) => v.iter().filter_map(text).collect(),
        None => text(url).into_iter().collect(),
    };
    let sha256 = s["sha256"].as_str().map(str::to_lowercase);
    let good = |s: &String| s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit());
    let sha256 = sha256.filter(good).ok_or("a source without a checksum")?;
    let safe = |u: &String| u.starts_with("https://") || u.starts_with("http://");
    if urls.is_empty() || !urls.iter().all(safe) {
        return Err(format!("a source that cannot be fetched: {urls:?}"));
    }
    Ok(Some(Source { urls, sha256 }))
}

/// The name an archive is kept under: what it is called where it is from, and enough of its
/// checksum to tell two apart.
fn kept_as(s: &Source) -> String {
    let last = s.urls[0].rsplit('/').next().unwrap_or_default();
    let last = last.split(['?', '#']).next().unwrap_or_default();
    let safe = |c: char| {
        if c.is_ascii_alphanumeric() || "._-+".contains(c) {
            c
        } else {
            '_'
        }
    };
    let name: String = last.chars().map(safe).collect();
    format!("{}-{name}", &s.sha256[..12])
}

/// `cargo xtask sources <recipes>...`: get the source that the recipes of our packages name
/// into one archive, to be put next to the installers.
pub fn fetch(root: &Path, recipes: &[String]) -> Result {
    if recipes.is_empty() {
        return Err("name the -library-recipes.tar.gz of every installer".into());
    }
    let out = root.join("out/sources");
    let name = format!("mish-effects-{}-library-sources", env!("CARGO_PKG_VERSION"));
    let stage = out.join(&name);
    if stage.exists() {
        std::fs::remove_dir_all(&stage).map_err(|e| format!("{}: {e}", stage.display()))?;
    }
    let archives = stage.join("archives");
    make_dir(&archives)?;
    for r in recipes {
        tool("tar", &[&"-xzf", r, &"-C", &stage])?;
    }
    let mut all: BTreeMap<String, Source> = BTreeMap::new();
    let mut packages = 0;
    for folder in entries(&stage)? {
        let list = folder.join(LIST);
        if !list.is_file() {
            continue;
        }
        let v: Value = serde_json::from_str(&read(&list)?).map_err(|e| e.to_string())?;
        for p in v.as_array().into_iter().flatten() {
            packages += 1;
            for s in p["sources"].as_array().into_iter().flatten() {
                let urls = s["urls"].as_array().into_iter().flatten();
                let s = Source {
                    urls: urls.filter_map(|u| Some(u.as_str()?.to_owned())).collect(),
                    sha256: s["sha256"].as_str().unwrap_or_default().to_owned(),
                };
                if s.urls.is_empty() || s.sha256.len() != 64 {
                    return Err(format!("{}: a source is not complete", list.display()));
                }
                let again = PACKED_AGAIN.iter().find(|(old, _, _)| *old == s.sha256);
                let s = again.map_or(s, |(_, url, sha256)| Source {
                    urls: vec![(*url).to_owned()],
                    sha256: (*sha256).to_owned(),
                });
                all.insert(s.sha256.clone(), s);
            }
        }
    }
    println!("sources: {packages} libraries, {} archives", all.len());
    // What was fetched before is used again, if it is still what it should be.
    let kept = out.join("fetched");
    make_dir(&kept)?;
    let sources: Vec<&Source> = all.values().collect();
    let next = std::sync::atomic::AtomicUsize::new(0);
    let failed = std::sync::Mutex::new(Vec::new());
    std::thread::scope(|s| {
        for _ in 0..6 {
            s.spawn(|| {
                while let Some(one) =
                    sources.get(next.fetch_add(1, std::sync::atomic::Ordering::Relaxed))
                {
                    if let Err(e) = get(one, &kept)
                        && let Ok(mut f) = failed.lock()
                    {
                        f.push(e);
                    }
                }
            });
        }
    });
    let failed = failed.into_inner().unwrap_or_default();
    if !failed.is_empty() {
        return Err(format!(
            "not all could be fetched:\n  {}",
            failed.join("\n  ")
        ));
    }
    for s in &sources {
        let name = kept_as(s);
        super::copy(&kept.join(&name), &archives.join(&name))?;
    }
    let mut about = ABOUT.to_owned();
    for (old, _, new) in PACKED_AGAIN
        .iter()
        .filter(|(_, _, new)| all.contains_key(*new))
    {
        about += &format!(
            "\n{} was packed again by its authors, with the same files: here it is {}.\n",
            &old[..12],
            kept_as(&all[*new])
        );
    }
    write(&stage.join("README.txt"), &about)?;
    let file = out.join(name.clone() + ".tar");
    tool("tar", &[&"-cf", &file, &"-C", &out, &name])?;
    let size = std::fs::metadata(&file).map_or(0, |m| m.len());
    println!("sources: {} ({:.1} MB)", file.display(), size as f64 / 1e6);
    Ok(())
}

const ABOUT: &str = "\
The source of the libraries that come with MISH Effects

The installers have FFmpeg inside, with x264, x265 and the other libraries it uses, as
conda-forge builds them. `archives` has the source of each, as its authors published it.
There is a folder for each system: `sources.json` there says which library is from which
archive, by the beginning of its checksum, and every library has a folder with its recipe:
the patches, the scripts and the settings it was built with. To build one again, give its
recipe to rattler-build or conda-build (https://conda-forge.org).

The source of MISH Effects itself is at https://github.com/j4sm1num/mish-effects, under
the tag of the same version.
";

fn checksum(file: &Path) -> Result<String> {
    let text = if cfg!(target_os = "linux") {
        tool("sha256sum", &[&file])?
    } else {
        tool("shasum", &[&"-a", &"256", &file])?
    };
    let sum = text.trim_start_matches('\\').split_whitespace().next();
    Ok(sum.unwrap_or_default().to_owned())
}

/// Get one archive from the first place that has the right one.
fn get(s: &Source, into: &Path) -> Result {
    let file = into.join(kept_as(s));
    if file.is_file() && checksum(&file)? == s.sha256 {
        return Ok(());
    }
    let part = into.join(kept_as(s) + ".part");
    let mut why = Vec::new();
    let elsewhere = ELSEWHERE.iter().filter(|(sum, _)| *sum == s.sha256);
    let elsewhere: Vec<String> = elsewhere.map(|(_, url)| (*url).to_owned()).collect();
    for url in s.urls.iter().chain(&elsewhere) {
        let args: [&dyn AsRef<std::ffi::OsStr>; 11] = [
            &"-fsSL",
            &"--proto",
            &"=https,http",
            &"--retry",
            &"3",
            &"--connect-timeout",
            &"30",
            &"-o",
            &part,
            &"--",
            url,
        ];
        // An answer without anything in it leaves no file.
        let is = match tool("curl", &args) {
            Ok(_) if part.is_file() => checksum(&part),
            Ok(_) => Err("an empty answer".to_owned()),
            Err(e) => Err(e),
        };
        match is {
            Ok(is) if is == s.sha256 => {
                return std::fs::rename(&part, &file).map_err(|e| e.to_string());
            }
            Ok(is) => why.push(format!("{url}: has another checksum, {is}")),
            Err(e) => why.push(format!("{url}: {e}")),
        }
        // Or the next answer without anything would look like this one.
        let _ = std::fs::remove_file(&part);
    }
    Err(why.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;
    const SUM: &str = "a7a5c7219a9232e2017f7584922b50e96c1d6d7b55737184f94e394a229d13c7";

    #[test]
    fn recipes_of_both_kinds_name_their_sources() {
        let one = parse(&format!(
            "# made by a tool\npackage:\n  name: ffmpeg\nsource:\n  url: https://ffmpeg.org/releases/ffmpeg-9.1.tar.gz\n  sha256: {SUM}\n  patches:\n    - patches/1.patch\nbuild:\n  number: '1'\n"
        ));
        let one = one.expect("reads");
        assert_eq!(one.len(), 1);
        assert_eq!(kept_as(&one[0]), "a7a5c7219a92-ffmpeg-9.1.tar.gz");
        let mirrors = parse(&format!(
            "source:\n  - url:\n      - https://a.org/gcc.tar.gz\n      - https://b.org/gcc.tar.gz\n    sha256: {SUM}\n  - url: https://c.org/z.tar.gz\n    sha256: {SUM}\n    folder: z\n"
        ));
        let mirrors = mirrors.expect("reads");
        assert_eq!((mirrors.len(), mirrors[0].urls.len()), (2, 2));
        let new = parse(&format!(
            "recipe:\n  source:\n  - url: https://a.org/x.tar.gz\nfinalized_sources:\n- url: https://a.org/x.tar.gz?ref=1\n  sha256: {SUM}\n- path: version.sh\n"
        ));
        let new = new.expect("reads");
        assert_eq!(new.len(), 1, "a file of the recipe is with it");
        assert_eq!(kept_as(&new[0]), "a7a5c7219a92-x.tar.gz");
    }

    #[test]
    fn a_recipe_for_several_packages_has_the_source_with_what_they_share() {
        let one = format!("  - url: https://a.org/x.tar.gz\n      sha256: {SUM}\n");
        let r = parse(&format!(
            "recipe:\n  package:\n    name: x7\n  cache:\n    source:\n  {one}"
        ));
        assert_eq!(r.expect("reads").len(), 1);
    }

    #[test]
    fn a_source_nobody_could_check_is_refused() {
        for bad in [
            "package:\n  name: x\n".to_owned(),
            "source:\n  url: https://a.org/x.tar.gz\n".to_owned(),
            "source:\n  url: https://a.org/x.tar.gz\n  sha256: 12\n".to_owned(),
            format!("source:\n  url: file:///etc/passwd\n  sha256: {SUM}\n"),
            "source:\n  git_url: https://a.org/x.git\n".to_owned(),
            "source:\n  path: here\n".to_owned(),
            "source: [".to_owned(),
        ] {
            assert!(parse(&bad).is_err(), "{bad}");
        }
    }
}
