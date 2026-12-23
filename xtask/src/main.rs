// SPDX-License-Identifier: GPL-3.0-only
//! `cargo xtask <task>`: repository automation. Run `cargo xtask help`.
#![forbid(unsafe_code)]

mod bench;
mod icons;
mod layers;
mod package;
mod parity;

use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::time::Instant;

const HELP: &str = "\
cargo xtask <task>

  ci        fmt check, clippy -D warnings, tests, cargo deny, dependency layers
  layers    check that crate dependencies only point down (docs/ARCHITECTURE.md)
  icons     render assets/brand/*.svg into PNG 16..1024, .ico and .icns
  parity    count docs/PARITY.md statuses and update its summary block
  fidelity  render tools/ae-reference/scenes.json in MISH and compare with After Effects
            renders: cargo xtask fidelity [<folder with EXR renders>] (docs/FIDELITY.md)
  bench     time the scenes of benches/scenes and write docs/BENCH.md; with --check, compare
            with what was written for this machine and fail if it is 10 % slower
  package   installers for this system in out/package (docs/PACKAGING.md)
  sources   the source of the libraries in installers, for a release:
            cargo xtask sources <...-library-recipes.tar.gz>... (docs/PACKAGING.md)
  help      this text";

pub type Result<T = ()> = std::result::Result<T, String>;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let task = args.first().map(String::as_str).unwrap_or("help");
    let res = match task {
        "ci" => ci(),
        "layers" => layers::check(&root()),
        "icons" => icons::generate(&root()),
        "parity" => parity::run(&root()),
        "package" => package::run(&root()),
        "sources" => package::sources::fetch(&root(), &args[1..]),
        "fidelity" => fidelity(&args[1..]),
        "bench" => bench::run(&root(), &args[1..]),
        "help" | "-h" | "--help" => {
            println!("{HELP}");
            Ok(())
        }
        other => Err(format!("unknown task {other:?}\n\n{HELP}")),
    };
    match res {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("xtask: {e}");
            ExitCode::FAILURE
        }
    }
}

/// Workspace root (the parent of this crate).
pub fn root() -> PathBuf {
    let here = Path::new(env!("CARGO_MANIFEST_DIR"));
    here.parent().unwrap_or(here).to_path_buf()
}

fn cargo() -> Command {
    let mut c = Command::new(std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into()));
    c.current_dir(root());
    c
}

fn has_subcommand(name: &str) -> bool {
    cargo()
        .args([name, "--version"])
        .output()
        .is_ok_and(|o| o.status.success())
}

fn step(name: &str, mut cmd: Command) -> Result {
    println!("\n=== {name} ===");
    let t = Instant::now();
    let status = cmd
        .status()
        .map_err(|e| format!("{name}: cannot start: {e}"))?;
    println!(
        "--- {name}: {} in {:.1}s",
        if status.success() { "ok" } else { "FAILED" },
        t.elapsed().as_secs_f64()
    );
    if status.success() {
        Ok(())
    } else {
        Err(format!("step `{name}` failed ({status})"))
    }
}

/// Fidelity report: builds the CLI in release mode and runs its `fidelity` command.
fn fidelity(args: &[String]) -> Result {
    let root = root();
    let renders = args
        .first()
        .map(PathBuf::from)
        .unwrap_or_else(|| root.join("tools/ae-reference/renders"));
    let mut cmd = cargo();
    cmd.args([
        "run",
        "--release",
        "-p",
        "mish-cli",
        "--",
        "fidelity",
        "--scenes",
    ])
    .arg(root.join("tools/ae-reference/scenes.json"))
    .arg("--out")
    .arg(root.join("out/fidelity"));
    if renders.is_dir() {
        cmd.arg("--renders").arg(&renders);
    }
    step("fidelity", cmd)
}

fn ci() -> Result {
    let t = Instant::now();
    let mut fmt = cargo();
    fmt.args(["fmt", "--all", "--check"]);
    step("fmt", fmt)?;

    let mut clippy = cargo();
    clippy.args([
        "clippy",
        "--workspace",
        "--all-targets",
        "--locked",
        "--",
        "-D",
        "warnings",
    ]);
    step("clippy", clippy)?;

    let mut test = cargo();
    if has_subcommand("nextest") {
        test.args([
            "nextest",
            "run",
            "--workspace",
            "--locked",
            "--no-tests=warn",
            // Report every failing test, not only the first: CI runs are long.
            "--no-fail-fast",
        ]);
    } else {
        test.args(["test", "--workspace", "--locked", "--no-fail-fast"]);
    }
    step("test", test)?;

    if has_subcommand("deny") {
        let mut deny = cargo();
        deny.args(["deny", "--locked", "check"]);
        step("deny", deny)?;
    } else if std::env::var_os("CI").is_some() {
        return Err("cargo-deny is not installed; CI must run it".into());
    } else {
        println!("\n=== deny === skipped: cargo-deny not installed (CI always runs it)");
    }

    println!("\n=== layers ===");
    layers::check(&root())?;
    println!("\nxtask ci: all green in {:.1}s", t.elapsed().as_secs_f64());
    Ok(())
}
