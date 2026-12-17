// SPDX-License-Identifier: GPL-3.0-only
//! Kill a process in the middle of saving, many times: the project must always load,
//! as one of the versions that were saved.
//!
//! The test starts this same test binary as a child that saves two projects in turn,
//! as fast as it can, and kills it after a random delay.

use mish_core::Project;
use mish_core::testgen::{Rng, command};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const ENV_FILE: &str = "MISH_KILL_TEST_FILE";
const KILLS: usize = 200;

fn big_project(seed: u64) -> Project {
    let mut rng = Rng::new(seed);
    let mut p = Project::new();
    for _ in 0..3000 {
        let _ = command(&p, &mut rng).apply(&mut p);
    }
    p
}

/// The child: write A and B in turn until killed. Does nothing in a normal test run.
/// It writes the already encoded bytes with the same atomic write `save` uses, so almost
/// all of its time is spent writing, which is where a kill could do harm.
#[test]
fn child_saves_forever() {
    let Some(file) = std::env::var_os(ENV_FILE) else {
        return;
    };
    let file = PathBuf::from(file);
    let read = |name: &str| std::fs::read(file.with_file_name(name)).expect("source project");
    let (a, b) = (read("a.src.mish"), read("b.src.mish"));
    loop {
        for bytes in [&a, &b] {
            if mish_project::write_atomic(&file, bytes).is_err() {
                std::process::exit(3);
            }
        }
    }
}

fn wait_for_first_save(file: &Path, before: &std::time::SystemTime) {
    for _ in 0..2000 {
        if std::fs::metadata(file)
            .and_then(|m| m.modified())
            .is_ok_and(|m| m > *before)
        {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn killed_during_save_never_loses_the_project() {
    let dir = std::env::temp_dir().join(format!("mish-kill-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let file = dir.join("k.mish");
    let (a, b) = (big_project(1), big_project(2));
    mish_project::save(&a, &dir.join("a.src.mish")).expect("save a");
    mish_project::save(&b, &dir.join("b.src.mish")).expect("save b");
    let size = mish_project::save(&a, &file).expect("first save").len();
    let exe = std::env::current_exe().expect("test binary");
    let mut rng = Rng::new(42);
    let mut torn_temp = 0;
    for i in 0..KILLS {
        let before = std::time::SystemTime::now();
        let mut child = Command::new(&exe)
            .args([
                "--exact",
                "child_saves_forever",
                "--nocapture",
                "--test-threads=1",
            ])
            .env(ENV_FILE, &file)
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("spawn child");
        // Let it reach the save loop, then kill it at a random point.
        wait_for_first_save(&file, &before);
        std::thread::sleep(Duration::from_micros(rng.below(20_000) as u64));
        child.kill().expect("kill");
        child.wait().expect("wait");
        if mish_project::temp_path(&file).exists() {
            torn_temp += 1;
        }
        let loaded =
            mish_project::load(&file).unwrap_or_else(|e| panic!("kill {i}: project lost: {e}"));
        assert!(
            loaded == a || loaded == b,
            "kill {i}: project is neither saved version"
        );
    }
    eprintln!(
        "{KILLS} kills, project ~{} KB, {torn_temp} left a half-written temp file",
        size / 1024
    );
    let _ = std::fs::remove_dir_all(dir);
}
