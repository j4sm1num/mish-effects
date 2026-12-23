// SPDX-License-Identifier: GPL-3.0-only
//! `cargo xtask bench`: time the ten scenes of `benches/scenes` with `mish-cli bench`, keep
//! the result of this machine in `benches/results` and write all of them to docs/BENCH.md.

use crate::{Result, cargo, step};
use serde_json::Value;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

const BEGIN: &str = "<!-- bench:begin -->";
const END: &str = "<!-- bench:end -->";
/// Slower than this is a slowdown.
const LIMIT: f64 = 1.10;
/// Milliseconds a time may differ by whatever its part: short times swing by themselves.
const NOISE: f64 = 0.5;
/// What is compared.
const TIMES: [&str; 3] = ["frame", "edit_top", "edit_bottom"];

pub fn run(root: &Path, args: &[String]) -> Result {
    let mut check = false;
    let mut software = false;
    for a in args {
        match a.as_str() {
            "--check" => check = true,
            "--software" => software = true,
            other => return Err(format!("bench: unknown argument {other}")),
        }
    }
    films(&root.join("benches/scenes/media"))?;
    let mut helper = cargo();
    helper.args(["build", "--release", "-p", "mish-media-helper"]);
    step("media helper", helper)?;

    let mut now = measure(root, software)?;
    let results = root.join("benches/results");
    let file = results.join(format!("{}.json", slug(&text(&now, "adapter"))));
    if check {
        let old = std::fs::read_to_string(&file)
            .map_err(|e| format!("{}: {e}: nothing to compare with", file.display()))?;
        let old: Value = serde_json::from_str(&old).map_err(|e| e.to_string())?;
        let mut slow = slower(&old, &now);
        if !slow.is_empty() {
            // Something else may have kept the machine busy.
            println!("slower, once more:\n  {}", slow.join("\n  "));
            best(&mut now, &measure(root, software)?);
            slow = slower(&old, &now);
        }
        if slow.is_empty() {
            println!("bench: no scene is more than 10 % slower");
            return Ok(());
        }
        return Err(format!("slower than before:\n  {}", slow.join("\n  ")));
    }
    now["date"] = today().into();
    now["cpu"] = cpu().into();
    now["system"] = system().into();
    std::fs::create_dir_all(&results).map_err(|e| e.to_string())?;
    let json = serde_json::to_string_pretty(&now).map_err(|e| e.to_string())?;
    std::fs::write(&file, json + "\n").map_err(|e| format!("{}: {e}", file.display()))?;
    write_page(root, &results)
}

/// The films in the scenes: a moving test picture with some noise, for the decoder to
/// have as much to do as with a real one.
fn films(dir: &Path) -> Result {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    for (name, size) in [
        ("film-1080p.mp4", "1920x1080"),
        ("film-4k.mp4", "3840x2160"),
    ] {
        let file = dir.join(name);
        if file.exists() {
            continue;
        }
        // Written aside, so that a stopped run leaves no half of a film behind.
        let part = dir.join(format!("part-{name}"));
        let mut c = Command::new("ffmpeg");
        c.args(["-y", "-v", "error", "-f", "lavfi", "-i"])
            .arg(format!("testsrc2=s={size}:r=30:d=4,noise=alls=8:allf=t"))
            .args(["-c:v", "libx264", "-preset", "medium", "-crf", "20"])
            .args(["-pix_fmt", "yuv420p", "-g", "60"])
            .arg(&part);
        step(name, c)?;
        std::fs::rename(&part, &file).map_err(|e| e.to_string())?;
    }
    Ok(())
}

fn measure(root: &Path, software: bool) -> Result<Value> {
    let out = root.join("out/bench.json");
    std::fs::create_dir_all(root.join("out")).map_err(|e| e.to_string())?;
    let mut c = cargo();
    c.args(["run", "--release", "-p", "mish-cli", "--", "bench"])
        .arg("--scenes")
        .arg(root.join("benches/scenes"))
        .arg("--out")
        .arg(&out);
    if software {
        c.arg("--software");
    }
    step("bench", c)?;
    let s = std::fs::read_to_string(&out).map_err(|e| e.to_string())?;
    serde_json::from_str(&s).map_err(|e| e.to_string())
}

fn text(v: &Value, key: &str) -> String {
    v[key].as_str().unwrap_or_default().to_owned()
}

fn scenes(v: &Value) -> BTreeMap<String, &Value> {
    let all = v["scenes"].as_array().into_iter().flatten();
    all.map(|s| (text(s, "name"), s)).collect()
}

fn median(scene: &Value, time: &str) -> Option<f64> {
    scene[time]["median"].as_f64()
}

/// What takes over 10 % longer than it did, one line each.
fn slower(old: &Value, now: &Value) -> Vec<String> {
    let old = scenes(old);
    let mut out = Vec::new();
    for (name, s) in scenes(now) {
        let Some(o) = old.get(&name) else { continue };
        for time in TIMES {
            if let (Some(a), Some(b)) = (median(o, time), median(s, time))
                && b > a * LIMIT
                && b > a + NOISE
            {
                out.push(format!("{name}, {time}: {a:.2} ms, now {b:.2} ms"));
            }
        }
    }
    out
}

/// Keep the better of two runs for each time.
fn best(a: &mut Value, b: &Value) {
    let b = scenes(b);
    for s in a["scenes"].as_array_mut().into_iter().flatten() {
        let Some(other) = b.get(&text(s, "name")) else {
            continue;
        };
        for time in TIMES {
            if let (Some(x), Some(y)) = (median(s, time), median(other, time))
                && y < x
            {
                s[time] = other[time].clone();
            }
        }
    }
}

fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.to_lowercase().chars() {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_owned()
}

fn page(all: &[Value]) -> String {
    let mut s = String::new();
    for v in all {
        s += &format!(
            "### {}\n\n{}, {}, драйвер {} ({}), release, {}. Команда: `cargo xtask bench`.\n\n",
            text(v, "adapter"),
            text(v, "cpu"),
            text(v, "system"),
            text(v, "driver"),
            text(v, "backend"),
            text(v, "date"),
        );
        s += "| Сцена | Размер | Слоёв | Новый кадр, мс: медиана / худший | Кадров в секунду | Правка верхнего слоя, мс | Правка нижнего слоя, мс | Самый долгий слой |\n|---|---|---|---|---|---|---|---|\n";
        for (name, c) in scenes(v) {
            let of = |time: &str, part: &str| c[time][part].as_f64().unwrap_or_default();
            let frame = of("frame", "median");
            s += &format!(
                "| {name} | {}×{} | {} | {:.1} / {:.1} | {:.0} | {:.1} | {:.1} | {}, {:.1} мс |\n",
                c["size"][0],
                c["size"][1],
                c["layers"],
                frame,
                of("frame", "worst"),
                1000.0 / frame.max(0.001),
                of("edit_top", "median"),
                of("edit_bottom", "median"),
                text(c, "slowest"),
                c["slowest_ms"].as_f64().unwrap_or_default(),
            );
        }
        s.push('\n');
    }
    s
}

fn write_page(root: &Path, results: &Path) -> Result {
    let dir = std::fs::read_dir(results).map_err(|e| e.to_string())?;
    let mut files: Vec<_> = dir.flatten().map(|f| f.path()).collect();
    files.retain(|f| f.extension().is_some_and(|e| e == "json"));
    files.sort();
    let mut all = Vec::new();
    for f in files {
        let s = std::fs::read_to_string(&f).map_err(|e| e.to_string())?;
        all.push(serde_json::from_str(&s).map_err(|e| format!("{}: {e}", f.display()))?);
    }
    let file = root.join("docs/BENCH.md");
    let old = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
    std::fs::write(&file, replaced(&old, &page(&all))?).map_err(|e| e.to_string())?;
    println!("bench: wrote {}", file.display());
    Ok(())
}

fn replaced(old: &str, new: &str) -> Result<String> {
    let parts = old
        .split_once(BEGIN)
        .and_then(|(a, rest)| Some((a, rest.split_once(END)?.1)));
    let (before, after) = parts.ok_or("docs/BENCH.md: no place for the scenes")?;
    Ok(format!("{before}{BEGIN}\n{}\n{END}{after}", new.trim_end()))
}

/// The date in UTC, as `23.12.2026`.
fn today() -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    let days = now.map_or(0, |d| d.as_secs() / 86_400);
    let (d, m, y) = date(days as i64);
    format!("{d:02}.{m:02}.{y}")
}

/// Day, month and year of a number of days since 1970.
fn date(days: i64) -> (i64, i64, i64) {
    // Years that begin in March have the odd day at their end.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + i64::from(m <= 2);
    (doy - (153 * mp + 2) / 5 + 1, m, y)
}

/// What a program prints, or nothing.
fn said(program: &str, args: &[&str]) -> String {
    let o = Command::new(program).args(args).output();
    o.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
        .unwrap_or_default()
}

fn cpu() -> String {
    let name = if cfg!(windows) {
        let key = r"HKLM\HARDWARE\DESCRIPTION\System\CentralProcessor\0";
        let s = said("reg", &["query", key, "/v", "ProcessorNameString"]);
        s.split("REG_SZ")
            .nth(1)
            .unwrap_or_default()
            .trim()
            .to_owned()
    } else if cfg!(target_os = "macos") {
        said("sysctl", &["-n", "machdep.cpu.brand_string"])
    } else {
        let s = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
        let line = s.lines().find(|l| l.starts_with("model name"));
        line.and_then(|l| l.split_once(": "))
            .map(|(_, n)| n.to_owned())
            .unwrap_or_default()
    };
    if name.is_empty() {
        std::env::consts::ARCH.to_owned()
    } else {
        name
    }
}

fn system() -> String {
    if cfg!(windows) {
        // `Microsoft Windows [Version 10.0.26300.1]`, without words in the system's language.
        let s = said("cmd", &["/c", "ver"]);
        let v = s.rsplit(' ').next().unwrap_or_default();
        format!("Windows {}", v.trim_end_matches(']'))
    } else if cfg!(target_os = "macos") {
        format!("macOS {}", said("sw_vers", &["-productVersion"]))
    } else {
        said("uname", &["-sr"])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn report(frame: f64, edit: f64) -> Value {
        json!({ "adapter": "A", "scenes": [{
            "name": "one", "size": [1920, 1080], "layers": 3, "slowest": "Film", "slowest_ms": 2.0,
            "frame": { "median": frame, "worst": frame * 2.0 },
            "edit_top": { "median": edit, "worst": edit },
            "edit_bottom": { "median": edit, "worst": edit },
        }] })
    }

    #[test]
    fn only_a_real_slowdown_counts() {
        let old = report(20.0, 1.0);
        assert!(slower(&old, &report(21.9, 1.4)).is_empty());
        assert_eq!(slower(&old, &report(22.5, 1.0)).len(), 1);
        assert_eq!(slower(&old, &report(20.0, 1.6)).len(), 2);
        // A scene that was not there before has nothing to be slower than.
        assert!(slower(&json!({}), &old).is_empty());
        let mut twice = report(30.0, 1.0);
        best(&mut twice, &report(20.5, 3.0));
        assert!(slower(&old, &twice).is_empty());
    }

    #[test]
    fn the_page_is_replaced_between_its_marks() {
        let new = page(&[report(20.0, 1.0)]);
        assert!(
            new.contains("| one | 1920×1080 | 3 | 20.0 / 40.0 | 50 |"),
            "{new}"
        );
        let old = format!("a\n{BEGIN}\nold\n{END}\nb");
        let once = replaced(&old, &new).expect("marks");
        assert!(once.starts_with("a\n") && once.ends_with("\nb") && !once.contains("old"));
        assert_eq!(replaced(&once, &new).expect("marks"), once);
        assert!(replaced("no marks", &new).is_err());
    }

    #[test]
    fn names_and_dates() {
        assert_eq!(slug("NVIDIA GeForce RTX 4080"), "nvidia-geforce-rtx-4080");
        assert_eq!(
            slug("llvmpipe (LLVM 20.1, 256 bits)"),
            "llvmpipe-llvm-20-1-256-bits"
        );
        assert_eq!(date(0), (1, 1, 1970));
        assert_eq!(date(11_016), (29, 2, 2000));
        assert_eq!(date(20_810), (23, 12, 2026));
    }
}
