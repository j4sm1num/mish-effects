// SPDX-License-Identifier: GPL-3.0-only
//! The helper that reads files is locked up before it reads the first one (ADR 020): on macOS and
//! Linux it does that itself, on Windows it is started so (`container`).
//!
//! From then on it has no network, writes nothing, starts no programs and opens no file of the
//! user: what it reads it was handed open (`wire`). A file that takes over a decoder has got a
//! process that can only answer requests. What drivers for decoding on the GPU need stays open.
//!
//! It works without a sandbox too where the system has none, and says so ([`Hold`]).

use serde::{Deserialize, Serialize};
use std::fmt;

/// `off` in this environment variable leaves the helper free, to find out whether the sandbox
/// is what keeps a driver from working.
pub const SWITCH: &str = "MISH_MEDIA_HELPER_SANDBOX";

/// What holds a helper.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hold {
    Full,
    /// Something is missing in this system.
    Partly(String),
    Free(String),
}

impl Default for Hold {
    fn default() -> Hold {
        Hold::Free("it does not say".into())
    }
}

impl fmt::Display for Hold {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Hold::Full => write!(f, "in a sandbox"),
            Hold::Partly(why) => write!(f, "in a sandbox with a gap ({why})"),
            Hold::Free(why) => write!(f, "without a sandbox ({why})"),
        }
    }
}

/// Lock up this process for good, or on Windows see that it is. On Linux only the threads started later are locked up with
/// the one that calls this, so it comes before all of them.
pub fn enter() -> Hold {
    if std::env::var_os(SWITCH).is_some_and(|v| v == "off") {
        return Hold::Free(format!("{SWITCH}=off"));
    }
    imp::enter()
}

/// If this Mac is a program on another one. Its video decoder hands the pictures around through
/// drivers of the host, and with the ones the sandbox leaves open other pictures came out.
#[cfg(target_os = "macos")]
pub fn is_virtual_mac() -> bool {
    let mut there: std::ffi::c_int = 0;
    let mut size = size_of_val(&there);
    // SAFETY: the name is NUL-terminated. `there` and `size` live through the call, `size` says
    // how much may be written to `there`, and nothing is to be set.
    #[allow(unsafe_code)]
    let done = unsafe {
        libc::sysctlbyname(
            c"kern.hv_vmm_present".as_ptr(),
            (&raw mut there).cast(),
            &raw mut size,
            std::ptr::null_mut(),
            0,
        )
    };
    done == 0 && there != 0
}

#[cfg(not(target_os = "macos"))]
pub fn is_virtual_mac() -> bool {
    false
}

#[cfg(target_os = "macos")]
mod imp {
    use super::Hold;
    use std::ffi::{CStr, CString, c_char, c_int, c_void};

    /// In the language of Seatbelt, the sandbox of macOS. The system decodes video in a process
    /// of its own; this one asks for it by name and gets the pictures in surfaces. A virtual Mac
    /// decodes through drivers of its host instead (AppleVideoToolboxParavirtualization and
    /// others). They stay closed, and the helper does without the graphics card there, see
    /// [`super::is_virtual_mac`].
    const PROFILE: &str = r#"(version 1)
(deny default)
(allow file-read* file-map-executable
    (subpath "/usr/lib")
    (subpath "/System/Library")
    (subpath "/System/Cryptexes")
    (subpath "/Library/Apple")
    (subpath "/private/var/db/dyld"))
(allow file-read* (literal "/dev/urandom"))
(allow sysctl-read
    (sysctl-name-prefix "hw.")
    (sysctl-name-prefix "machdep.cpu.")
    (sysctl-name-prefix "kern.os")
    (sysctl-name "kern.hv_vmm_present"))
(allow mach-lookup (global-name "com.apple.coremedia.videodecoder"))
(allow iokit-open (iokit-user-client-class "IOSurfaceRootUserClient"))
"#;

    // The only way in for a program outside the App Store. Apple calls it deprecated since 10.8
    // and every browser uses it.
    #[allow(unsafe_code)]
    unsafe extern "C" {
        fn sandbox_init(profile: *const c_char, flags: u64, error: *mut *mut c_char) -> c_int;
        fn sandbox_free_error(error: *mut c_char);
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    #[allow(unsafe_code)]
    unsafe extern "C" {
        fn CFBundleGetMainBundle() -> *mut c_void;
    }

    pub fn enter() -> Hold {
        let Ok(profile) = CString::new(PROFILE) else {
            return Hold::Free("bad profile".into());
        };
        // NOTE: IOSurface asks for the folder of the program with the first picture from the
        // graphics card and does not survive that there is no answer. The system remembers it.
        // SAFETY: takes nothing, may be called at any time; what it returns is not ours to free
        // and is not used.
        #[allow(unsafe_code)]
        unsafe {
            CFBundleGetMainBundle();
        }
        let mut error: *mut c_char = std::ptr::null_mut();
        // SAFETY: `profile` is NUL-terminated and outlives the call. With no flags it is the
        // text of a profile. `error` receives a message or stays null.
        #[allow(unsafe_code)]
        let done = unsafe { sandbox_init(profile.as_ptr(), 0, &mut error) } == 0;
        if done {
            return Hold::Full;
        }
        if error.is_null() {
            return Hold::Free("the system refused".into());
        }
        // SAFETY: a message that is not null is NUL-terminated and is freed once, by the
        // function made for it, after it was copied.
        #[allow(unsafe_code)]
        let why = unsafe {
            let why = CStr::from_ptr(error).to_string_lossy().trim().to_owned();
            sandbox_free_error(error);
            why
        };
        // As happens inside another sandbox.
        Hold::Free(why)
    }
}

#[cfg(target_os = "linux")]
mod imp {
    use super::Hold;
    use landlock::{
        ABI, Access, AccessFs, CompatLevel, Compatible, Ruleset, RulesetAttr, RulesetCreatedAttr,
        RulesetError, RulesetStatus, path_beneath_rules,
    };
    use seccompiler::{
        BpfProgram, SeccompAction, SeccompCmpArgLen, SeccompCmpOp, SeccompCondition, SeccompFilter,
        SeccompRule, TargetArch, apply_filter,
    };
    use std::collections::BTreeMap;
    use std::path::PathBuf;

    /// Libraries, the drivers of the graphics card and what they ask about it. Not all of
    /// `/etc` and `/proc`: other programs keep things there that are nobody's business.
    const SYSTEM: &[&str] = &[
        "/usr",
        "/lib",
        "/lib64",
        "/nix/store",
        "/run/opengl-driver",
        "/opt/amdgpu",
        "/etc/ld.so.cache",
        "/etc/ld.so.conf",
        "/etc/ld.so.conf.d",
        "/etc/libva.conf",
        "/etc/drirc",
        "/etc/nvidia",
        "/sys/bus/pci",
        "/sys/class/drm",
        "/sys/dev/char",
        "/sys/devices",
        "/sys/module",
        "/proc/self",
        "/proc/cpuinfo",
        "/proc/devices",
        "/proc/driver/nvidia",
        "/proc/meminfo",
        "/proc/modules",
        "/proc/stat",
        "/proc/sys/vm",
        "/dev/random",
        "/dev/urandom",
    ];

    /// Devices are written to as well. Those of NVIDIA are found by their names.
    const DEVICES: &[&str] = &["/dev/dri", "/dev/null", "/dev/zero"];

    /// Calls that are refused whatever they ask for.
    const REFUSED: &[libc::c_long] = &[
        // The network and other processes that listen.
        libc::SYS_socket,
        libc::SYS_socketpair,
        libc::SYS_connect,
        libc::SYS_bind,
        libc::SYS_listen,
        libc::SYS_accept,
        libc::SYS_accept4,
        // Does all of this out of sight of a filter.
        libc::SYS_io_uring_setup,
        libc::SYS_io_uring_enter,
        libc::SYS_io_uring_register,
        // Other programs, to start and to meddle with.
        libc::SYS_execve,
        libc::SYS_execveat,
        libc::SYS_ptrace,
        libc::SYS_process_vm_readv,
        libc::SYS_process_vm_writev,
        libc::SYS_kill,
        libc::SYS_tkill,
        libc::SYS_rt_sigqueueinfo,
        libc::SYS_rt_tgsigqueueinfo,
        libc::SYS_pidfd_open,
        libc::SYS_pidfd_getfd,
        libc::SYS_pidfd_send_signal,
        libc::SYS_shmget,
        libc::SYS_shmat,
        libc::SYS_msgget,
        libc::SYS_semget,
        libc::SYS_mq_open,
        // Changes to files that Landlock does not look at, also to those handed over.
        libc::SYS_truncate,
        libc::SYS_fchmod,
        libc::SYS_fchmodat,
        libc::SYS_fchown,
        libc::SYS_fchownat,
        libc::SYS_utimensat,
        libc::SYS_setxattr,
        libc::SYS_lsetxattr,
        libc::SYS_fsetxattr,
        libc::SYS_removexattr,
        libc::SYS_lremovexattr,
        libc::SYS_fremovexattr,
        // Newer calls, which have the same number everywhere: fchmodat2, setxattrat,
        // removexattrat, open_tree_attr and file_setattr.
        452,
        463,
        466,
        467,
        469,
        // Parts of the kernel that a decoder has no use for and that had holes before.
        libc::SYS_bpf,
        libc::SYS_perf_event_open,
        libc::SYS_userfaultfd,
        libc::SYS_keyctl,
        libc::SYS_add_key,
        libc::SYS_request_key,
        libc::SYS_mount,
        libc::SYS_umount2,
        libc::SYS_mount_setattr,
        libc::SYS_move_mount,
        libc::SYS_open_tree,
        libc::SYS_fsopen,
        libc::SYS_fspick,
        libc::SYS_fsmount,
        libc::SYS_fsconfig,
        libc::SYS_pivot_root,
        libc::SYS_chroot,
        libc::SYS_unshare,
        libc::SYS_setns,
        libc::SYS_open_by_handle_at,
    ];

    /// The old forms of some of these.
    #[cfg(target_arch = "x86_64")]
    const REFUSED_X86: &[libc::c_long] = &[
        libc::SYS_chmod,
        libc::SYS_chown,
        libc::SYS_lchown,
        libc::SYS_utime,
        libc::SYS_utimes,
        libc::SYS_futimesat,
        // The numbers that programs with short pointers have for calls of their own: execve,
        // execveat, ptrace, process_vm_readv, process_vm_writev, rt_sigqueueinfo and
        // rt_tgsigqueueinfo. All others have their usual number there.
        520,
        545,
        521,
        539,
        540,
        524,
        536,
    ];
    #[cfg(not(target_arch = "x86_64"))]
    const REFUSED_X86: &[libc::c_long] = &[];

    /// The kernel of a PC takes each call a second time, with this bit, from programs with
    /// short pointers. Any program may use it.
    #[cfg(target_arch = "x86_64")]
    const TWICE: &[libc::c_long] = &[0, 0x4000_0000];
    #[cfg(not(target_arch = "x86_64"))]
    const TWICE: &[libc::c_long] = &[0];

    pub fn enter() -> Hold {
        // The first needs calls that the second refuses.
        match (close_files(), close_calls()) {
            (Ok(()), Ok(())) => Hold::Full,
            (Err(f), Ok(())) => Hold::Partly(format!("files can be read: {f}")),
            (Ok(()), Err(c)) => Hold::Partly(format!("the network is open: {c}")),
            (Err(f), Err(c)) => Hold::Free(format!("{f}; {c}")),
        }
    }

    fn close_files() -> Result<(), String> {
        let locked = lock_files().map_err(|e| e.to_string())?;
        match locked {
            RulesetStatus::NotEnforced => Err("the kernel has no Landlock".into()),
            // What the first version of it can do is asked for without fail; the kernel may lack
            // only what was added later.
            RulesetStatus::FullyEnforced | RulesetStatus::PartiallyEnforced => Ok(()),
        }
    }

    fn lock_files() -> Result<RulesetStatus, RulesetError> {
        let read = AccessFs::ReadFile | AccessFs::ReadDir;
        let drivers = std::env::var_os("LIBVA_DRIVERS_PATH").unwrap_or_default();
        let drivers = std::env::split_paths(&drivers).filter(|p| p.is_absolute());
        let nvidia = std::fs::read_dir("/dev").into_iter().flatten().flatten();
        let nvidia = nvidia
            .filter(|e| e.file_name().to_string_lossy().starts_with("nvidia"))
            .map(|e| e.path());
        let devices = DEVICES.iter().map(PathBuf::from).chain(nvidia);
        let status = Ruleset::default()
            .set_compatibility(CompatLevel::HardRequirement)
            .handle_access(AccessFs::from_all(ABI::V1))?
            .set_compatibility(CompatLevel::BestEffort)
            .handle_access(AccessFs::from_all(ABI::V3))?
            .create()?
            .add_rules(path_beneath_rules(SYSTEM, read))?
            .add_rules(path_beneath_rules(drivers, read))?
            .add_rules(path_beneath_rules(devices, read | AccessFs::WriteFile))?
            .restrict_self()?;
        Ok(status.ruleset)
    }

    type Rules = BTreeMap<i64, Vec<SeccompRule>>;

    fn close_calls() -> Result<(), String> {
        let arch = TargetArch::try_from(std::env::consts::ARCH).map_err(|e| e.to_string())?;
        let install = |rules: Rules, error: libc::c_int| -> Result<(), String> {
            let refuse = SeccompAction::Errno(error as u32);
            let filter = SeccompFilter::new(rules, SeccompAction::Allow, refuse, arch);
            let program: BpfProgram = filter
                .and_then(TryInto::try_into)
                .map_err(|e| e.to_string())?;
            apply_filter(&program).map_err(|e| e.to_string())
        };
        let rules = refused().map_err(|e| e.to_string())?;
        // Its flags are out of a filter's reach. Threads are started with `clone` on a kernel
        // that does not know it, so that is what the kernel says.
        let clone3 = TWICE.iter().map(|x| (libc::SYS_clone3 | x, Vec::new()));
        install(clone3.collect(), libc::ENOSYS)?;
        install(rules, libc::EPERM)
    }

    /// The calls that are refused: always, or with some arguments.
    fn refused() -> Result<Rules, seccompiler::BackendError> {
        let when = |argument: u8, op: SeccompCmpOp, value: u64| {
            let dword = SeccompCmpArgLen::Dword;
            SeccompRule::new(vec![SeccompCondition::new(argument, dword, op, value)?])
        };
        // Letters typed into the terminal that the program was started from.
        let typing = [0x5412u64, 0x541c]
            .iter()
            .map(|request| when(1, SeccompCmpOp::Eq, *request))
            .collect::<Result<Vec<_>, _>>()?;
        // Namespaces of its own, in which a process may do things only root does.
        let spaces = [
            libc::CLONE_NEWNS,
            libc::CLONE_NEWCGROUP,
            libc::CLONE_NEWUTS,
            libc::CLONE_NEWIPC,
            libc::CLONE_NEWUSER,
            libc::CLONE_NEWPID,
            libc::CLONE_NEWNET,
        ]
        .iter()
        .map(|flag| {
            let flag = u64::from(*flag as u32);
            when(0, SeccompCmpOp::MaskedEq(flag), flag)
        })
        .collect::<Result<Vec<_>, _>>()?;
        // It may end itself, which is how a crash is reported, and nobody else.
        let others = vec![when(0, SeccompCmpOp::Ne, u64::from(std::process::id()))?];
        let some = [
            (libc::SYS_ioctl, typing.clone()),
            // The same for short pointers.
            #[cfg(target_arch = "x86_64")]
            (514, typing),
            (libc::SYS_clone, spaces),
            (libc::SYS_tgkill, others),
        ];
        let always = REFUSED.iter().chain(REFUSED_X86);
        let mut rules = Rules::new();
        for x in TWICE {
            rules.extend(always.clone().map(|call| (call | x, Vec::new())));
            rules.extend(some.iter().map(|(call, r)| (call | x, r.clone())));
        }
        Ok(rules)
    }
}

#[cfg(windows)]
mod imp {
    use super::Hold;

    pub fn enter() -> Hold {
        if crate::container::is_inside() {
            Hold::Full
        } else {
            Hold::Free("it was started without a container".into())
        }
    }
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
mod imp {
    pub fn enter() -> super::Hold {
        super::Hold::Free("there is none for this system yet".into())
    }
}

/// What code that took over a decoder would do next, for tests: `what` names it, `at` is a path
/// or an address. An error is what the system answered.
#[cfg(debug_assertions)]
pub fn attempt(what: &str, at: &str) -> std::io::Result<()> {
    use std::fs::{self, File, OpenOptions};
    use std::io::{Error, Read, Write};
    match what {
        "read" => File::open(at)?.read(&mut [0; 1]).map(drop),
        "list" => fs::read_dir(at)?.next().transpose().map(drop),
        "create" => File::create_new(at).map(drop),
        "append" => OpenOptions::new().append(true).open(at)?.write_all(b"!"),
        "delete" => fs::remove_file(at),
        "folder" => fs::create_dir(at),
        "protect" => {
            let mut rights = fs::metadata(at)?.permissions();
            rights.set_readonly(true);
            fs::set_permissions(at, rights)
        }
        "run" => std::process::Command::new(at).status().map(drop),
        // Windows drops what is sent and says nothing, which would take long.
        "tcp" => {
            let to = at.parse().map_err(Error::other)?;
            let patience = std::time::Duration::from_secs(5);
            std::net::TcpStream::connect_timeout(&to, patience).map(drop)
        }
        "udp" => {
            let from = std::net::UdpSocket::bind("127.0.0.1:0")?;
            from.send_to(b"!", at).map(drop)
        }
        #[cfg(unix)]
        "local" => std::os::unix::net::UnixStream::connect(at).map(drop),
        #[cfg(unix)]
        "signal" => {
            let pid = at.parse().ok().and_then(rustix::process::Pid::from_raw);
            let pid = pid.ok_or_else(|| Error::other("no process"))?;
            Ok(rustix::process::test_kill_process(pid)?)
        }
        // Another process of the user, to look into and to end.
        #[cfg(windows)]
        "signal" => {
            use std::os::windows::io::{FromRawHandle, OwnedHandle};
            use windows_sys::Win32::System::Threading as system;
            let pid = at.parse().map_err(Error::other)?;
            let rights = system::PROCESS_VM_READ | system::PROCESS_TERMINATE;
            // SAFETY: takes numbers only. What it returns is open and ours, or null.
            #[allow(unsafe_code)]
            unsafe {
                let handle = system::OpenProcess(rights, 0, pid);
                if handle.is_null() {
                    return Err(Error::last_os_error());
                }
                drop(OwnedHandle::from_raw_handle(handle));
            }
            Ok(())
        }
        _ => Err(Error::other(format!("nobody knows how to {what}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[cfg(target_os = "macos")]
    fn a_virtual_mac_is_known() {
        let ask = ["-n", "kern.hv_vmm_present"];
        let out = std::process::Command::new("/usr/sbin/sysctl")
            .args(ask)
            .output();
        let said = out.expect("the system answers").stdout;
        assert_eq!(is_virtual_mac(), said.starts_with(b"1"), "{said:?}");
    }

    #[test]
    fn it_says_what_holds_the_helper() {
        assert_eq!(Hold::Full.to_string(), "in a sandbox");
        let old = Hold::Partly("files can be read: old kernel".into());
        assert!(old.to_string().contains("old kernel"));
        let text = serde_json::to_string(&old).expect("text");
        let back: Hold = serde_json::from_str(&text).expect("the same");
        assert_eq!(back, old);
    }
}
