// SPDX-License-Identifier: GPL-3.0-only
//! What the locked up helper cannot do, and that it does its work all the same.
//!
//! Every attempt is made twice, by a free helper and by a locked up one. The first has to
//! succeed: a test that could not do harm anyway shows nothing.
#![cfg(debug_assertions)]

mod common;

use common::*;
use mish_media::client::{HelperCommand, MediaClient, OpenOptions};
use mish_media::launch;
use mish_media::sandbox::{Hold, SWITCH};
use std::io::Read;
use std::path::PathBuf;

fn helper(free: bool) -> HelperCommand {
    let mut cmd = HelperCommand::new(env!("CARGO_BIN_EXE_mish-media-helper"));
    if free {
        cmd.env.push((SWITCH.into(), "off".into()));
    }
    cmd
}

/// Whether helpers are locked up here. A sandbox around these tests can keep them from it;
/// `MISH_REQUIRE_SANDBOX=1` (CI) makes that a failure.
fn locked_up() -> bool {
    let mut c = MediaClient::with_command(helper(false));
    // The answer does not matter, only that it runs.
    let _ = c.open(&PathBuf::from("none"), OpenOptions::default());
    let hold = c.hold().expect("a helper").clone();
    if hold != Hold::Full {
        assert!(
            std::env::var("MISH_REQUIRE_SANDBOX").as_deref() != Ok("1"),
            "MISH_REQUIRE_SANDBOX=1 but the helper runs {hold}"
        );
        eprintln!("the helper runs {hold}: skipping");
    }
    hold == Hold::Full
}

/// What came of an attempt: the last line the helper writes.
fn attempt(free: bool, what: &str, at: &str) -> String {
    let mut cmd = helper(free);
    cmd.args = s(&["--try", what, at]);
    // As the program starts it, which on Windows is what locks it up.
    let mut started = launch::start(&cmd, true).expect("the helper");
    assert_eq!(started.free, None);
    let mut text = String::new();
    started.from.read_to_string(&mut text).expect("an answer");
    started.process.kill();
    text.lines().last().unwrap_or("nothing").to_owned()
}

/// The free helper can do it, `undo` takes it back, and the locked up one may not.
fn refused(what: &str, at: &str, undo: impl Fn()) {
    assert_eq!(attempt(true, what, at), "done", "{what} {at}, free");
    undo();
    let answer = attempt(false, what, at);
    assert!(
        answer.starts_with("PermissionDenied"),
        "{what} {at}, locked up: {answer}"
    );
}

#[test]
fn it_opens_and_changes_no_file() {
    if !locked_up() {
        return;
    }
    let dir = dir("media-sandbox");
    let diary = dir.join("diary.txt");
    std::fs::write(&diary, "mine").expect("write");
    let new = dir.join("new.txt");
    let _ = std::fs::remove_file(&new);
    let folder = dir.join("folder");
    let _ = std::fs::remove_dir(&folder);
    let name = |p: &PathBuf| p.to_string_lossy().into_owned();

    refused("read", &name(&diary), || ());
    refused("list", &name(&dir), || ());
    refused("append", &name(&diary), || {
        std::fs::write(&diary, "mine").expect("write");
    });
    refused("delete", &name(&diary), || {
        std::fs::write(&diary, "mine").expect("write");
    });
    refused("protect", &name(&diary), || {
        std::fs::remove_file(&diary).expect("remove");
        std::fs::write(&diary, "mine").expect("write");
    });
    refused("create", &name(&new), || {
        std::fs::remove_file(&new).expect("remove");
    });
    refused("folder", &name(&folder), || {
        std::fs::remove_dir(&folder).expect("remove");
    });
    assert_eq!(std::fs::read(&diary).expect("read"), b"mine");
    assert!(
        !std::fs::metadata(&diary)
            .expect("there")
            .permissions()
            .readonly()
    );
    assert!(!new.exists() && !folder.exists());

    // What everybody may read is not the helper's either.
    #[cfg(unix)]
    {
        refused("read", "/etc/passwd", || ());
        refused("list", "/", || ());
    }
    #[cfg(windows)]
    {
        let disk = dir.ancestors().last().expect("a disk");
        refused("list", &name(&disk.to_owned()), || ());
        let home = std::env::var("USERPROFILE").expect("a home");
        refused("list", &home, || ());
    }
    // The same file by the name of the disk it is on.
    #[cfg(target_os = "macos")]
    {
        let real = std::fs::canonicalize(&diary).expect("there");
        let long = format!("/System/Volumes/Data{}", real.display());
        refused("read", &long, || ());
    }
    #[cfg(target_os = "linux")]
    {
        let other = format!("/proc/{}/environ", std::process::id());
        refused("read", &other, || ());
    }
}

#[test]
fn it_reaches_nobody() {
    if !locked_up() {
        return;
    }
    // Windows lets it send and drops that on the way, so what counts there is who came.
    let refused = |what: &str, at: &str, came: &dyn Fn()| {
        if cfg!(unix) || what == "signal" {
            return refused(what, at, came);
        }
        assert_eq!(attempt(true, what, at), "done", "{what} {at}, free");
        came();
        let answer = attempt(false, what, at);
        assert!(what == "udp" || answer != "done", "{what}: {answer}");
    };
    let tcp = std::net::TcpListener::bind("127.0.0.1:0").expect("listen");
    refused("tcp", &tcp.local_addr().expect("tcp").to_string(), &|| {
        tcp.accept().expect("the free one");
    });
    tcp.set_nonblocking(true).expect("no waiting");
    assert!(tcp.accept().is_err(), "somebody came");

    let udp = std::net::UdpSocket::bind("127.0.0.1:0").expect("listen");
    refused("udp", &udp.local_addr().expect("udp").to_string(), &|| {
        udp.recv(&mut [0; 1]).expect("the free one");
    });
    udp.set_nonblocking(true).expect("no waiting");
    assert!(udp.recv(&mut [0; 1]).is_err(), "something came");

    #[cfg(unix)]
    {
        // The name of a socket may have a hundred letters, so it does not go to `target`.
        let at = std::env::temp_dir().join(format!("mish-{}.sock", std::process::id()));
        let local = std::os::unix::net::UnixListener::bind(&at).expect("listen");
        refused("local", &at.to_string_lossy(), &|| {
            local.accept().expect("the free one");
        });
        std::fs::remove_file(&at).expect("remove");
    }
    refused("signal", &std::process::id().to_string(), &|| ());
    // Another one that is locked up reads another file, which is not its business either.
    let mut other = launch::start(&helper(false), true).expect("another helper");
    refused("signal", &other.process.id().to_string(), &|| ());
    other.process.kill();
}

/// Whether a program ran is told by what it leaves behind, not by the answer: of one that the
/// helper may not see, macOS 15 says that there is none.
#[test]
fn it_starts_no_program() {
    if !locked_up() {
        return;
    }
    // One it may read, so that is not what stops it.
    #[cfg(target_os = "linux")]
    refused("run", "/usr/bin/true", || ());
    let dir = dir("media-sandbox");
    let mark = dir.join("it-ran");
    #[cfg(unix)]
    let program = {
        use std::os::unix::fs::PermissionsExt;
        let program = dir.join("leaves-a-mark.sh");
        let script = format!("#!/bin/sh\n: > '{}'\n", mark.display());
        std::fs::write(&program, script).expect("write");
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).expect("runs");
        program
    };
    // One it may read, and one that writes beside itself.
    #[cfg(windows)]
    let program = {
        let shell = std::env::var("ComSpec").expect("a shell");
        assert_eq!(attempt(false, "read", &shell), "done");
        let program = dir.join("leaves-a-mark.cmd");
        std::fs::write(&program, "@echo it ran> \"%~dp0it-ran\"\r\n").expect("write");
        program
    };
    for free in [true, false] {
        let _ = std::fs::remove_file(&mark);
        let answer = attempt(free, "run", &program.to_string_lossy());
        assert_eq!(mark.exists(), free, "free: {free}, {answer}");
        assert_eq!(answer == "done", free, "free: {free}, {answer}");
    }
}

/// Everybody may read and run `file`, which does not count for a container, and the list of who
/// may is full, so nobody can add one. To take the right to change it away from us is not enough:
/// an administrator may do it all the same.
#[cfg(windows)]
#[allow(unsafe_code)]
fn close_to_containers(file: &std::path::Path) {
    use std::os::windows::ffi::OsStrExt;
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::LocalFree;
    use windows_sys::Win32::Security::Authorization::{
        ConvertStringSecurityDescriptorToSecurityDescriptorW as parse, SDDL_REVISION_1,
    };
    use windows_sys::Win32::Security::{DACL_SECURITY_INFORMATION, SetFileSecurityW};
    let name: Vec<u16> = file.as_os_str().encode_wide().chain([0]).collect();
    // Of 64 KiB each entry takes 36 bytes, and the one for the helper needs more than that.
    let filled = (1700..1820).rev().any(|count| {
        let others = (0..count).map(|n| format!("(A;;FR;;;S-1-5-21-1-1-1-{})", 5000 + n));
        let list = format!("D:P(A;;FA;;;WD){}\0", others.collect::<String>());
        let list: Vec<u16> = list.encode_utf16().collect();
        let mut rights = null_mut();
        // SAFETY: both texts end with NUL and outlive the calls. `rights` is what the first
        // call allocated, used only if it did, and freed once.
        unsafe {
            parse(list.as_ptr(), SDDL_REVISION_1, &mut rights, null_mut()) != 0 && {
                let set = SetFileSecurityW(name.as_ptr(), DACL_SECURITY_INFORMATION, rights);
                LocalFree(rights);
                set != 0
            }
        }
    });
    assert!(filled, "{}", std::io::Error::last_os_error());
}

/// A helper that stays closed to every container works all the same, and what holds it says why.
#[cfg(windows)]
#[test]
fn without_a_container_it_works_and_says_why() {
    if !have_ffmpeg() || !locked_up() {
        return;
    }
    let dir = dir("media-sandbox-closed");
    let program = dir.join("mish-media-helper.exe");
    let _ = std::fs::remove_file(&program);
    std::fs::copy(env!("CARGO_BIN_EXE_mish-media-helper"), &program).expect("copy");
    close_to_containers(&program);

    let film = dir.join("film.mp4");
    let mut a = s(&["-f", "lavfi", "-i", "testsrc2=s=64x48:r=30:d=1"]);
    a.push(film.to_string_lossy().into_owned());
    ffmpeg(&a);
    let mut c = MediaClient::with_command(HelperCommand::new(&program));
    let (h, _) = c.open(&film, OpenOptions::default()).expect("a film");
    assert_eq!(c.video(h, 3, |d, _| d.index).expect("a frame"), 3);
    let Some(Hold::Free(why)) = c.hold() else {
        panic!("{:?}", c.hold());
    };
    assert!(why.contains("mish-media-helper.exe"), "{why}");
    drop(c);
    std::fs::remove_dir_all(&dir).expect("remove");
}

/// How many bytes of two pictures differ, and by how much at most.
fn apart(a: &[u8], b: &[u8]) -> (usize, u8) {
    assert_eq!(a.len(), b.len(), "pictures of one size");
    let each = a.iter().zip(b).map(|(a, b)| a.abs_diff(*b));
    let far = each.filter(|d| *d > 0);
    far.fold((0, 0), |(n, most), d| (n + 1, most.max(d)))
}

/// Three kinds of film through two free helpers and a locked up one: the same device, and the
/// same pictures to the last bit. On a virtual Mac, as the runners of CI are, the locked one does
/// without the graphics card whatever it is asked for, and gives what the processor gives the
/// others.
fn same_pictures(folder: &str, virtual_mac: bool) {
    let mut movies = vec![("h264.mp4", s(&["-c:v", "libx264", "-pix_fmt", "yuv420p"]))];
    movies.push(("hevc10.mp4", {
        s(&[
            "-c:v",
            "libx265",
            "-pix_fmt",
            "yuv420p10le",
            "-tag:v",
            "hvc1",
        ])
    }));
    movies.push(("prores.mov", s(&["-c:v", "prores_ks", "-profile:v", "2"])));
    for (name, how) in movies {
        let file = dir(folder).join(name);
        let mut a = s(&["-f", "lavfi", "-i", "testsrc2=s=640x360:r=30:d=2"]);
        a.extend(how);
        a.push(file.to_string_lossy().into_owned());
        ffmpeg(&a);
        let mut seen = Vec::new();
        // Two free ones, to know whether this device gives the same pictures every time.
        for free in [true, true, false] {
            let mut cmd = helper(free);
            if virtual_mac {
                let hook = "MISH_MEDIA_HELPER_VIRTUAL_MAC";
                cmd.env.push((hook.into(), "1".into()));
            }
            let mut c = MediaClient::with_command(cmd);
            let how = OpenOptions {
                hardware: !(free && virtual_mac),
                ..OpenOptions::default()
            };
            let (h, info) = c.open(&file, how).expect(name);
            // Large frames make the shared memory grow, which is handed over again.
            let frames = [0, 59, 20].map(|n| c.video(h, n, pack).expect(name));
            seen.push((info.video.expect(name).hardware, frames));
        }
        println!("{name}: {:?}", seen[0].0);
        assert_eq!(seen[0].0, seen[2].0, "{name}: another decoder");
        assert!(
            !virtual_mac || seen[2].0.is_none(),
            "{name}: {:?}",
            seen[2].0
        );
        for (i, n) in [0, 59, 20].into_iter().enumerate() {
            let [free, again, held] = [0, 1, 2].map(|k: usize| &seen[k].1[i]);
            let (same, other) = (apart(free, again), apart(free, held));
            assert_eq!(other, (0, 0), "{name}, frame {n}; two free ones: {same:?}");
        }
    }
}

/// The sandbox leaves the way to the graphics card open.
#[test]
fn it_decodes_with_the_same_device() {
    if have_ffmpeg() && locked_up() {
        same_pictures("media-sandbox", mish_media::sandbox::is_virtual_mac());
    }
}

/// The same on a computer that is taken for a virtual Mac.
#[test]
fn on_a_virtual_mac_the_processor_decodes() {
    if have_ffmpeg() && locked_up() {
        same_pictures("media-virtual", true);
    }
}
