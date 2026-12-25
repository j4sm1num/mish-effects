// SPDX-License-Identifier: GPL-3.0-only
//! The helper under stress: killed mid-work, crashing on a file, hardware decoding.

mod common;

use common::*;
use mish_media::client::{HelperCommand, MediaClient, MediaError, OpenOptions};
use std::path::PathBuf;

fn clip(name: &str, args: &[&str]) -> PathBuf {
    let out = dir("media-robust").join(name);
    if !out.is_file() {
        let mut a = s(&["-f", "lavfi", "-i", "testsrc2=s=320x240:r=30:d=3"]);
        a.extend(s(args));
        a.push(out.to_string_lossy().into_owned());
        ffmpeg(&a);
    }
    out
}

#[test]
fn a_killed_helper_restarts_and_work_goes_on() {
    if !have_ffmpeg() {
        return;
    }
    let file = clip(
        "kill.mp4",
        &["-c:v", "libx264", "-pix_fmt", "yuv420p", "-g", "15"],
    );
    let mut c = client();
    let (h, info) = c.open(&file, OpenOptions::default()).expect("open");
    let frames = info.video.expect("video").frames;
    let first = c.video(h, 10, pack).expect("frame 10");
    // Restarts before the kills: a hardware decoder that takes the helper down (Linux
    // without a working VAAPI driver) costs two before software takes over.
    let base = c.restarts();
    let mut killed = 0;
    for round in 0..20u64 {
        let pid = c.pid().expect("running");
        c.kill_helper();
        killed += 1;
        // The next request finds the helper dead, starts a new one, reopens the file
        // and answers as if nothing happened.
        let n = (round * 7) % frames;
        let got = c.video(h, n, |d, _| d.index).expect("frame after kill");
        assert_eq!(got, n);
        assert_ne!(c.pid(), Some(pid), "a new helper process");
    }
    let again = c.video(h, 10, pack).expect("frame 10 again");
    assert_eq!(first, again, "same pixels after restarts");
    assert_eq!(c.restarts() - base, killed);
    println!("helper killed {killed} times, every request answered");
}

#[test]
fn a_file_that_crashes_the_helper_is_set_aside() {
    if !have_ffmpeg() || !cfg!(debug_assertions) {
        return;
    }
    // The debug helper aborts when it opens a path containing this marker, like a
    // decoder crashing on hostile data. Only that file gets an error.
    let good = clip("good.mp4", &["-c:v", "libx264", "-pix_fmt", "yuv420p"]);
    let poison = clip(
        "poison-crash.mp4",
        &["-c:v", "libx264", "-pix_fmt", "yuv420p"],
    );
    let mut cmd = HelperCommand::new(env!("CARGO_BIN_EXE_mish-media-helper"));
    cmd.env
        .push(("MISH_MEDIA_HELPER_CRASH_ON".into(), "poison-crash".into()));
    let mut c = MediaClient::with_command(cmd);
    let (g, _) = c.open(&good, OpenOptions::default()).expect("open good");
    let err = c.open(&poison, OpenOptions::default()).expect_err("poison");
    assert!(matches!(err, MediaError::Broken { .. }), "{err}");
    // The good file still decodes through a fresh helper.
    let n = c.video(g, 5, |d, _| d.index).expect("good file");
    assert_eq!(n, 5);
}

#[test]
fn hardware_decoding_matches_software() {
    if have_ffmpeg() {
        matches_software(client(), "hw");
    }
}

/// The second choice after D3D11VA or VAAPI, which hides it wherever that one works.
#[cfg(not(target_os = "macos"))]
#[test]
fn cuda_decoding_matches_software() {
    if !have_ffmpeg() {
        return;
    }
    let mut cmd = HelperCommand::new(env!("CARGO_BIN_EXE_mish-media-helper"));
    cmd.env
        .push(("MISH_MEDIA_HELPER_HW_ONLY".into(), "cuda".into()));
    matches_software(MediaClient::with_command(cmd), "cuda");
}

/// Compares frames of H.264, HEVC and 10-bit HEVC. `name` keeps the clips of tests that
/// run at the same time apart.
fn matches_software(mut c: MediaClient, name: &str) {
    let files = [
        clip(
            &format!("{name}_h264.mp4"),
            &[
                "-c:v", "libx264", "-pix_fmt", "yuv420p", "-g", "30", "-bf", "2",
            ],
        ),
        clip(
            &format!("{name}_hevc.mp4"),
            &[
                "-c:v",
                "libx265",
                "-pix_fmt",
                "yuv420p",
                "-x265-params",
                "log-level=error",
                "-tag:v",
                "hvc1",
            ],
        ),
        clip(
            &format!("{name}_hevc10.mp4"),
            &[
                "-c:v",
                "libx265",
                "-pix_fmt",
                "yuv420p10le",
                "-x265-params",
                "log-level=error",
                "-tag:v",
                "hvc1",
            ],
        ),
    ];
    for f in &files {
        let (hw, info) = c
            .open(
                f,
                OpenOptions {
                    sequence: None,
                    hardware: true,
                },
            )
            .expect("open hw");
        let (sw, _) = c
            .open(
                f,
                OpenOptions {
                    sequence: None,
                    hardware: false,
                },
            )
            .expect("open sw");
        let v = info.video.expect("video");
        let Some(dev) = v.hardware.clone() else {
            println!("{}: no hardware decoder here, software used", f.display());
            continue;
        };
        let mut worst = 0i64;
        let mut mean_worst = 0.0f64;
        for n in [0, 1, 17, 45, v.frames - 1, 30, 2] {
            let a = c
                .video(hw, n, |d, p| (d.pix_fmt.clone(), pack(d, p)))
                .expect("hw frame");
            // Software neighbours: a hardware path that hands out the wrong picture would
            // match one of them better than frame n.
            let mut best = (i64::MAX, 0.0f64, 0u64);
            let mut same = (0i64, 0.0f64);
            for m in n.saturating_sub(2)..=(n + 2).min(v.frames - 1) {
                let b = c
                    .video(sw, m, |d, p| (d.pix_fmt.clone(), pack(d, p)))
                    .expect("sw frame");
                assert_eq!(a.0, b.0, "same layout");
                assert_eq!(a.1.len(), b.1.len());
                let (max, mean) = diff(&a.1, &b.1, a.0.contains("10le"));
                if m == n {
                    same = (max, mean);
                }
                if mean < best.1 || best.0 == i64::MAX {
                    best = (max, mean, m);
                }
            }
            assert_eq!(
                best.2, n,
                "hardware frame {n} looks like software frame {}",
                best.2
            );
            worst = worst.max(same.0);
            mean_worst = mean_worst.max(same.1);
        }
        println!(
            "{}: {dev} vs software, largest sample difference {worst}, mean {mean_worst:.4}",
            f.display()
        );
        if worst != 0 {
            // Real Apple silicon is bit-exact (0 on an M5); the paravirtualized decoder of
            // CI virtual machines is not. The picture must still be the right one.
            println!("warning: {dev} here is not bit-exact with the software decoder");
        }
    }
}

/// Largest and mean absolute sample difference of two packed frames.
fn diff(a: &[u8], b: &[u8], wide: bool) -> (i64, f64) {
    let pairs: Vec<i64> = if wide {
        a.chunks_exact(2)
            .zip(b.chunks_exact(2))
            .map(|(x, y)| {
                (i64::from(u16::from_le_bytes([x[0], x[1]]))
                    - i64::from(u16::from_le_bytes([y[0], y[1]])))
                .abs()
            })
            .collect()
    } else {
        a.iter()
            .zip(b)
            .map(|(x, y)| (i64::from(*x) - i64::from(*y)).abs())
            .collect()
    };
    let max = pairs.iter().copied().max().unwrap_or(0);
    let mean = pairs.iter().sum::<i64>() as f64 / pairs.len().max(1) as f64;
    (max, mean)
}

#[test]
fn a_hardware_crash_falls_back_to_software() {
    if !have_ffmpeg() || !cfg!(debug_assertions) {
        return;
    }
    let file = clip("hwcrash.mp4", &["-c:v", "libx264", "-pix_fmt", "yuv420p"]);
    let mut cmd = HelperCommand::new(env!("CARGO_BIN_EXE_mish-media-helper"));
    cmd.env
        .push(("MISH_MEDIA_HELPER_CRASH_ON_HARDWARE".into(), "1".into()));
    let mut c = MediaClient::with_command(cmd);
    let (h, info) = c
        .open(&file, OpenOptions::default())
        .expect("opens in software");
    assert!(c.hardware_off());
    assert!(info.video.expect("video").hardware.is_none());
    assert_eq!(c.video(h, 3, |d, _| d.index).expect("frame"), 3);
    // Later files skip hardware without another crash.
    let before = c.restarts();
    let (_, _) = c.open(&file, OpenOptions::default()).expect("second open");
    assert_eq!(c.restarts(), before);
}

#[test]
fn a_slow_file_times_out_without_blame() {
    if !have_ffmpeg() || !cfg!(debug_assertions) {
        return;
    }
    let slow = clip("slow-disk.mp4", &["-c:v", "libx264", "-pix_fmt", "yuv420p"]);
    let fine = clip("fine.mp4", &["-c:v", "libx264", "-pix_fmt", "yuv420p"]);
    let mut cmd = HelperCommand::new(env!("CARGO_BIN_EXE_mish-media-helper"));
    cmd.env
        .push(("MISH_MEDIA_HELPER_HANG_ON".into(), "slow-disk".into()));
    let mut c = MediaClient::with_command(cmd);
    let usual = c.timeouts.open;
    let short = std::time::Duration::from_secs(1);
    c.timeouts.open = short;
    let started = std::time::Instant::now();
    let e = c
        .open(&slow, OpenOptions::default())
        .expect_err("times out");
    assert!(
        matches!(e, mish_media::client::MediaError::TimedOut { .. }),
        "{e}"
    );
    // One wait, no retries: doing it again would take as long again.
    assert!(started.elapsed() < std::time::Duration::from_secs(10));
    assert!(!c.hardware_off(), "a timeout is not a hardware crash");
    // Other files still open, and the slow one is tried again, not set aside as broken.
    // With the usual limit: a busy machine may need more than a second for a good file.
    c.timeouts.open = usual;
    c.open(&fine, OpenOptions::default())
        .expect("other files open");
    c.timeouts.open = short;
    let e = c
        .open(&slow, OpenOptions::default())
        .expect_err("still slow");
    assert!(matches!(e, mish_media::client::MediaError::TimedOut { .. }));
}

#[test]
fn a_hardware_failure_mid_file_goes_on_in_software() {
    if !have_ffmpeg() || !cfg!(debug_assertions) {
        return;
    }
    let file = clip(
        "hwmid.mp4",
        &["-c:v", "libx264", "-pix_fmt", "yuv420p", "-g", "15"],
    );
    let mut cmd = HelperCommand::new(env!("CARGO_BIN_EXE_mish-media-helper"));
    cmd.env
        .push(("MISH_MEDIA_HELPER_HW_FAIL_FROM".into(), "40".into()));
    let mut hw = MediaClient::with_command(cmd);
    let (h, _) = hw
        .open(
            &file,
            OpenOptions {
                hardware: true,
                ..OpenOptions::default()
            },
        )
        .expect("open");
    let mut sw = client();
    let (s, _) = sw
        .open(
            &file,
            OpenOptions {
                hardware: false,
                ..OpenOptions::default()
            },
        )
        .expect("open");
    for n in [10u64, 39, 40, 41, 70, 5] {
        let a = hw
            .video(h, n, |_, p| p.to_vec())
            .expect("frame after the failure");
        let b = sw.video(s, n, |_, p| p.to_vec()).expect("software frame");
        assert_eq!(a.len(), b.len(), "frame {n}");
        // Before the failure the pictures may come from a hardware decoder, which is
        // close to software but not always bit-exact; after it they are software's own.
        if n >= 40 {
            assert_eq!(a, b, "frame {n} after the hardware decoder failed");
        }
    }
    // Where asking for hardware decoding already crashes the helper at open (FFmpeg
    // builds that abort without libva), the client turns hardware off before any frame
    // and the mid-file path cannot be reached: say so instead of passing quietly.
    if hw.hardware_off() {
        println!("hardware decoding is off on this machine: the mid-file failure was not reached");
    } else {
        assert_eq!(hw.restarts(), 0, "no crash, no restart");
    }
}

/// As in a window started from the desktop: FFmpeg is not in `PATH`, only named by
/// `FFMPEG_DIR`.
#[cfg(windows)]
#[test]
fn the_libraries_are_found_through_ffmpeg_dir() {
    if !have_ffmpeg() || std::env::var_os("FFMPEG_DIR").is_none() {
        return;
    }
    let file = clip("dir.mp4", &["-c:v", "libx264", "-pix_fmt", "yuv420p"]);
    let mut cmd = HelperCommand::new(env!("CARGO_BIN_EXE_mish-media-helper"));
    cmd.env
        .push(("PATH".into(), "C:\\Windows\\System32".into()));
    let mut c = MediaClient::with_command(cmd);
    c.open(&file, OpenOptions::default()).expect("open");
}

/// A window that was built before the helper: it hears from the helper which version that is.
#[test]
fn a_helper_of_another_version_says_so() {
    use mish_media::proto::{PROTOCOL, Request, Response, read_msg, write_msg};
    use std::process::{Command, Stdio};
    let mut child = Command::new(env!("CARGO_BIN_EXE_mish-media-helper"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("helper");
    let mut to = child.stdin.take().expect("a pipe");
    let mut from = child.stdout.take().expect("a pipe");
    write_msg(&mut to, &Request::Hello { protocol: 1 }).expect("sent");
    let answer: Response = read_msg(&mut from).expect("read").expect("an answer");
    assert!(
        matches!(answer, Response::Hello { protocol, .. } if protocol == PROTOCOL),
        "{answer:?}"
    );
    drop(to);
    assert!(child.wait().expect("ends").success());
}

/// The other way round: the helper is the old one. No file is set aside for that.
#[cfg(unix)]
#[test]
fn a_helper_of_an_earlier_version_is_not_blamed_on_the_file() {
    use std::os::unix::fs::PermissionsExt;
    // What the first one said, with its length before it.
    let hello = r#"{"re":"hello","protocol":1,"pid":7,"ffmpeg":"libavformat 61"}"#;
    let script = format!(
        "#!/bin/sh\nprintf '\\{:03o}\\000\\000\\000%s' '{hello}'\ncat >/dev/null\n",
        hello.len()
    );
    let old = dir("media-robust").join("old-helper.sh");
    std::fs::write(&old, script).expect("script");
    std::fs::set_permissions(&old, std::fs::Permissions::from_mode(0o755)).expect("runs");
    let mut c = MediaClient::with_command(HelperCommand::new(old));
    for _ in 0..3 {
        let e = c.open(&PathBuf::from("a.mp4"), OpenOptions::default());
        let e = e.expect_err("too old");
        assert!(matches!(e, MediaError::OtherVersion { helper: 1 }), "{e}");
        assert!(e.to_string().contains("both together"), "{e}");
    }
    assert_eq!(c.restarts(), 0);
}

/// A helper that ends at once is not the fault of the file, which is not set aside.
#[test]
fn a_helper_that_cannot_run_is_not_blamed_on_the_file() {
    let mut cmd = HelperCommand::new(std::env::current_exe().expect("this test"));
    cmd.args = vec!["--list".into()];
    let mut c = MediaClient::with_command(cmd);
    for _ in 0..3 {
        let e = c.open(&PathBuf::from("a.mp4"), OpenOptions::default());
        let e = e.expect_err("no helper");
        assert!(matches!(e, MediaError::NoStart(_)), "{e}");
    }
}
