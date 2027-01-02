// SPDX-License-Identifier: GPL-3.0-only
//! Starts a helper. On macOS and Linux it locks itself up; on Windows only the one who starts a
//! process can, so there it is born in a container (`container`, ADR 020).

use crate::client::HelperCommand;
use crate::wire;
use std::io::{self, Read};
#[cfg(windows)]
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// How long a process that is stopped may take to go. It takes a moment, but for one that waits
/// for a driver: that one may never go, and nobody is to wait for it.
const GOING: Duration = Duration::from_secs(5);

/// Where distributions keep the drivers for video decoding on the GPU.
#[cfg(target_os = "linux")]
const VA_DRIVERS: &str = "/usr/lib/x86_64-linux-gnu/dri:/usr/lib/aarch64-linux-gnu/dri:\
/usr/lib64/dri:/usr/lib64/dri-nonfree:/usr/lib/dri:/usr/lib/dri-freeworld";

/// A process of ours, however it was started.
#[derive(Debug)]
pub enum Process {
    Plain(Child),
    #[cfg(windows)]
    Contained(crate::container::Process),
}

impl Process {
    pub fn id(&self) -> u32 {
        match self {
            Process::Plain(c) => c.id(),
            #[cfg(windows)]
            Process::Contained(c) => c.id(),
        }
    }

    /// Stop it the hard way, and wait until it is gone, if it goes at all.
    pub fn kill(&mut self) {
        match self {
            Process::Plain(c) => {
                let _ = c.kill();
                let start = Instant::now();
                while matches!(c.try_wait(), Ok(None)) && start.elapsed() < GOING {
                    std::thread::sleep(Duration::from_millis(1));
                }
            }
            #[cfg(windows)]
            Process::Contained(c) => c.kill(),
        }
    }
}

/// A helper that runs, and both ways to it.
pub struct Started {
    pub process: Process,
    pub to: wire::Sender,
    pub from: Box<dyn Read + Send>,
    /// Why it was to be in a container and is not.
    pub free: Option<String>,
}

impl std::fmt::Debug for Started {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Started")
            .field("process", &self.process)
            .field("free", &self.free)
            .finish_non_exhaustive()
    }
}

/// `path` with the `bin` of the FFmpeg in `dir` after all else: a build of one's own has no
/// libraries beside the helper, and Windows looks for them in `PATH`.
#[cfg(windows)]
fn with_ffmpeg(path: &std::ffi::OsStr, dir: &Path) -> Option<std::ffi::OsString> {
    let all = std::env::split_paths(path).chain([dir.join("bin")]);
    std::env::join_paths(all).ok()
}

/// The `PATH` for a helper.
#[cfg(windows)]
fn search_path(cmd: &HelperCommand) -> std::ffi::OsString {
    let own = cmd.env.iter().find(|(k, _)| k == "PATH");
    let path = own.map(|(_, v)| v.into()).or(std::env::var_os("PATH"));
    let path = path.unwrap_or_default();
    let dir = std::env::var_os("FFMPEG_DIR");
    let longer = dir.and_then(|dir| with_ffmpeg(&path, Path::new(&dir)));
    longer.unwrap_or(path)
}

/// Start a helper: one that reads in a container, where the system has it and `contained` asks
/// for it. If that does not work it runs without, and [`Started::free`] says why.
pub fn start(cmd: &HelperCommand, contained: bool) -> io::Result<Started> {
    #[cfg(not(windows))]
    let _ = contained;
    #[cfg(windows)]
    {
        use std::sync::{Mutex, PoisonError};
        // A process inherits every handle that may be inherited at that moment. With the pipe of
        // another helper in it, nobody would notice the end of that one.
        static ONE_AT_A_TIME: Mutex<()> = Mutex::new(());
        let _turn = ONE_AT_A_TIME.lock().unwrap_or_else(PoisonError::into_inner);
        let reads = !cmd.args.iter().any(|a| a == crate::proto::WRITES);
        if !contained || !reads || is_switched_off(cmd) {
            return plain(cmd);
        }
        match crate::container::start(cmd, &search_path(cmd)) {
            Ok(started) => Ok(started),
            Err(why) => Ok(Started {
                free: Some(why),
                ..plain(cmd)?
            }),
        }
    }
    #[cfg(not(windows))]
    plain(cmd)
}

#[cfg(windows)]
fn is_switched_off(cmd: &HelperCommand) -> bool {
    use crate::sandbox::SWITCH;
    let own = cmd.env.iter().find(|(k, _)| k == SWITCH);
    let value = own.map(|(_, v)| v.into()).or(std::env::var_os(SWITCH));
    value.is_some_and(|v| v == "off")
}

fn plain(cmd: &HelperCommand) -> io::Result<Started> {
    let (stdin, pending) = wire::channel()?;
    let mut command = Command::new(&cmd.program);
    command
        .args(&cmd.args)
        .envs(cmd.env.iter().map(|(k, v)| (k, v)))
        .stdin(stdin)
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW: the application has no console, so the helper would open one.
        command.creation_flags(0x0800_0000);
        command.env("PATH", search_path(cmd));
    }
    // The packages have a libva of their own, which looks for the graphics drivers where
    // it was built. They are the system's.
    #[cfg(target_os = "linux")]
    if std::env::var_os("LIBVA_DRIVERS_PATH").is_none() {
        command.env("LIBVA_DRIVERS_PATH", VA_DRIVERS);
    }
    let mut child = command.spawn()?;
    // It holds the helper's end, which must close when the helper is gone.
    drop(command);
    let (Ok(to), Some(from)) = (pending.sender(&mut child), child.stdout.take()) else {
        let _ = child.kill();
        return Err(io::Error::other("no pipes"));
    };
    Ok(Started {
        process: Process::Plain(child),
        to,
        from: Box::new(from),
        free: None,
    })
}
