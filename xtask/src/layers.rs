// SPDX-License-Identifier: GPL-3.0-only
//! Dependency layer check (docs/ARCHITECTURE.md): dependencies only point down.
//! `core` knows nothing about the GPU, `render` knows nothing about the UI.

use crate::Result;
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use std::process::Command;

/// For each internal crate, the internal crates it may depend on (directly or not).
const ALLOWED: &[(&str, &[&str])] = &[
    ("mish-core", &[]),
    ("mish-anim", &["mish-core"]),
    ("mish-color", &["mish-core"]),
    ("mish-vector", &["mish-core"]),
    ("mish-gpu", &[]),
    ("mish-expr", &["mish-core", "mish-anim"]),
    ("mish-project", &["mish-core", "mish-anim"]),
    ("mish-text", &["mish-core", "mish-vector"]),
    ("mish-media", &["mish-core"]),
    // The helper process: the only place FFmpeg is linked.
    ("mish-media-helper", &["mish-core", "mish-media"]),
    (
        "mish-audio",
        &["mish-core", "mish-anim", "mish-expr", "mish-media"],
    ),
    ("mish-effects", &["mish-core", "mish-gpu", "mish-color"]),
    ("mish-scene3d", &["mish-core", "mish-gpu"]),
    ("mish-track", &["mish-core", "mish-gpu"]),
    ("mish-plugin", &["mish-core", "mish-gpu"]),
    (
        "mish-interop",
        &[
            "mish-core",
            "mish-anim",
            "mish-project",
            "mish-vector",
            "mish-text",
        ],
    ),
    (
        "mish-render",
        &[
            "mish-core",
            "mish-anim",
            "mish-expr",
            "mish-project",
            "mish-color",
            "mish-gpu",
            "mish-vector",
            "mish-text",
            "mish-effects",
            "mish-scene3d",
            "mish-media",
            "mish-plugin",
        ],
    ),
    // Writing compositions to files: the CLI's export and the window's render queue.
    (
        "mish-export",
        &[
            "mish-core",
            "mish-anim",
            "mish-expr",
            "mish-color",
            "mish-gpu",
            "mish-vector",
            "mish-text",
            "mish-effects",
            "mish-render",
            "mish-media",
            "mish-audio",
            "mish-interop",
        ],
    ),
    (
        "mish-cli",
        &[
            "mish-export",
            "mish-core",
            "mish-anim",
            "mish-expr",
            "mish-project",
            "mish-color",
            "mish-gpu",
            "mish-render",
            "mish-vector",
            "mish-text",
            "mish-effects",
            "mish-scene3d",
            "mish-media",
            "mish-audio",
            "mish-track",
            "mish-plugin",
            "mish-interop",
        ],
    ),
    // What Finder asks the program to open: a few calls of the system, nothing of ours.
    ("mish-finder", &[]),
    // The app may use everything except the CLI.
    ("mish-app", &["*", "!mish-cli"]),
];

/// External crates that mark a layer: UI toolkits and the GPU API.
const UI_CRATES: &[&str] = &["egui", "eframe", "egui_dock", "winit"];
const GPU_CRATES: &[&str] = &["wgpu", "wgpu-core", "wgpu-hal"];
/// FFmpeg runs in the helper process only, never in the main process (ADR 009).
const FFMPEG_CRATES: &[&str] = &["ffmpeg-next", "ffmpeg-sys-next"];
const FFMPEG_HOST: &str = "mish-media-helper";
/// Crates that must stay free of the GPU API.
const NO_GPU: &[&str] = &[
    "mish-core",
    "mish-anim",
    "mish-expr",
    "mish-project",
    "mish-color",
    "mish-vector",
    "mish-media",
    "mish-media-helper",
    "mish-audio",
];

pub fn check(root: &Path) -> Result {
    let out = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()))
        .current_dir(root)
        .args(["metadata", "--format-version", "1", "--locked"])
        .output()
        .map_err(|e| format!("cargo metadata: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    let meta: Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
    let violations = violations(&meta)?;
    if violations.is_empty() {
        println!("layers: ok ({} internal crates checked)", ALLOWED.len());
        Ok(())
    } else {
        for v in &violations {
            eprintln!("layers: {v}");
        }
        Err(format!("{} layer violation(s)", violations.len()))
    }
}

fn violations(meta: &Value) -> Result<Vec<String>> {
    // id -> name, and id -> normal (non-dev) dependency ids.
    let mut name_of = HashMap::new();
    for p in meta["packages"].as_array().ok_or("no packages")? {
        if let (Some(id), Some(name)) = (p["id"].as_str(), p["name"].as_str()) {
            name_of.insert(id.to_owned(), name.to_owned());
        }
    }
    let mut deps: HashMap<String, Vec<String>> = HashMap::new();
    for node in meta["resolve"]["nodes"]
        .as_array()
        .ok_or("no resolve graph")?
    {
        let id = node["id"].as_str().unwrap_or_default().to_owned();
        let list = node["deps"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|d| {
                d["dep_kinds"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .any(|k| k["kind"].is_null() || k["kind"] == "build")
            })
            .filter_map(|d| d["pkg"].as_str().map(str::to_owned))
            .collect();
        deps.insert(id, list);
    }
    let allowed: BTreeMap<&str, &[&str]> = ALLOWED.iter().copied().collect();
    let mut out = Vec::new();

    for (id, name) in &name_of {
        if !name.starts_with("mish-") {
            continue;
        }
        let Some(rules) = allowed.get(name.as_str()) else {
            out.push(format!(
                "{name} has no entry in xtask/src/layers.rs ALLOWED; add one"
            ));
            continue;
        };
        for dep in transitive(id, &deps).iter().filter_map(|d| name_of.get(d)) {
            if dep.starts_with("mish-") && !permits(rules, dep) {
                out.push(format!("{name} depends on {dep}, which is not below it"));
            }
            if name != "mish-app" && UI_CRATES.contains(&dep.as_str()) {
                out.push(format!(
                    "{name} depends on UI crate {dep}; only mish-app may"
                ));
            }
            if name != FFMPEG_HOST && FFMPEG_CRATES.contains(&dep.as_str()) {
                out.push(format!(
                    "{name} depends on {dep}; FFmpeg belongs to {FFMPEG_HOST} only"
                ));
            }
            if NO_GPU.contains(&name.as_str()) && GPU_CRATES.contains(&dep.as_str()) {
                out.push(format!("{name} depends on {dep}; it must stay GPU-free"));
            }
        }
    }
    out.sort();
    out.dedup();
    Ok(out)
}

fn permits(rules: &[&str], dep: &str) -> bool {
    if rules.contains(&format!("!{dep}").as_str()) {
        return false;
    }
    rules.contains(&"*") || rules.contains(&dep)
}

fn transitive(start: &str, deps: &HashMap<String, Vec<String>>) -> BTreeSet<String> {
    let mut seen = BTreeSet::new();
    let mut stack: Vec<&str> = deps
        .get(start)
        .into_iter()
        .flatten()
        .map(String::as_str)
        .collect();
    while let Some(d) = stack.pop() {
        if seen.insert(d.to_owned()) {
            stack.extend(deps.get(d).into_iter().flatten().map(String::as_str));
        }
    }
    seen
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn meta(edges: &[(&str, &str)]) -> Value {
        let mut names: BTreeSet<&str> = BTreeSet::new();
        for (a, b) in edges {
            names.insert(a);
            names.insert(b);
        }
        let packages: Vec<Value> = names.iter().map(|n| json!({"id": n, "name": n})).collect();
        let nodes: Vec<Value> = names
            .iter()
            .map(|n| {
                let d: Vec<Value> = edges
                    .iter()
                    .filter(|(a, _)| a == n)
                    .map(|(_, b)| json!({"pkg": b, "dep_kinds": [{"kind": null}]}))
                    .collect();
                json!({"id": n, "deps": d})
            })
            .collect();
        json!({"packages": packages, "resolve": {"nodes": nodes}})
    }

    #[test]
    fn upward_dependency_is_caught() {
        let v = violations(&meta(&[("mish-core", "mish-render")])).unwrap();
        assert!(
            v.iter()
                .any(|s| s.contains("mish-core depends on mish-render")),
            "{v:?}"
        );
    }

    #[test]
    fn transitive_gpu_in_core_is_caught() {
        let v = violations(&meta(&[("mish-core", "some-lib"), ("some-lib", "wgpu")])).unwrap();
        assert!(
            v.iter().any(|s| s.contains("mish-core depends on wgpu")),
            "{v:?}"
        );
    }

    #[test]
    fn ui_outside_app_is_caught() {
        let v = violations(&meta(&[("mish-render", "egui")])).unwrap();
        assert!(v.iter().any(|s| s.contains("UI crate egui")), "{v:?}");
    }

    #[test]
    fn allowed_edges_pass() {
        let v = violations(&meta(&[
            ("mish-render", "mish-gpu"),
            ("mish-gpu", "wgpu"),
            ("mish-app", "egui"),
        ]))
        .unwrap();
        assert!(v.is_empty(), "{v:?}");
    }

    #[test]
    fn ffmpeg_stays_in_the_helper() {
        let v = violations(&meta(&[
            ("mish-render", "mish-media"),
            ("mish-media", "ffmpeg-next"),
        ]))
        .unwrap();
        assert!(v.iter().any(|s| s.contains("FFmpeg belongs")), "{v:?}");
        let ok = violations(&meta(&[("mish-media-helper", "ffmpeg-next")])).unwrap();
        assert!(ok.is_empty(), "{ok:?}");
    }

    #[test]
    fn app_may_not_use_cli() {
        let v = violations(&meta(&[("mish-app", "mish-cli")])).unwrap();
        assert!(!v.is_empty());
    }
}
