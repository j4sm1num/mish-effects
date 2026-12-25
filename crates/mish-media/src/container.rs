// SPDX-License-Identifier: GPL-3.0-only
//! The sandbox of the helper on Windows: an AppContainer of its own, inside a job (ADR 020).
//!
//! A process cannot give up its own rights for good there, so the main process starts the helper
//! without them. In an AppContainer it opens only what names the container or all containers
//! among those who may, which nothing of the user does, and the network drops what it sends. The
//! job lets it start no program and ends it together with the main process.
//!
//! The helper and the libraries of FFmpeg have to be readable from inside. In `Program Files`
//! they are; elsewhere [`LIBRARIES`] is added to those who may read these files, and no others.
//! That is the one capability the helper has. The container itself is a new one every time, or
//! one helper could look into the memory of another.
#![allow(unsafe_code)]

use crate::client::HelperCommand;
use crate::launch::{self, Started};
use crate::wire;
use std::collections::BTreeMap;
use std::ffi::{OsStr, OsString, c_void};
use std::fs::OpenOptions;
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};
use windows_sys::Win32::Foundation::{
    GENERIC_EXECUTE, GENERIC_READ, HANDLE, HANDLE_FLAG_INHERIT, LocalFree, SetHandleInformation,
};
use windows_sys::Win32::Security::Authorization::{
    ConvertSidToStringSidW, ConvertStringSidToSidW, EXPLICIT_ACCESS_W, GRANT_ACCESS,
    GetNamedSecurityInfoW, NO_MULTIPLE_TRUSTEE, SE_FILE_OBJECT, SetEntriesInAclW,
    SetNamedSecurityInfoW, TRUSTEE_IS_SID, TRUSTEE_IS_UNKNOWN, TRUSTEE_W,
};
use windows_sys::Win32::Security::Isolation::DeriveAppContainerSidFromAppContainerName;
use windows_sys::Win32::Security::{
    ACL, DACL_SECURITY_INFORMATION, DuplicateTokenEx, EqualSid, FreeSid, GetTokenInformation,
    NO_INHERITANCE, PSECURITY_DESCRIPTOR, PSID, RevertToSelf, SECURITY_CAPABILITIES,
    SID_AND_ATTRIBUTES, SecurityImpersonation, TOKEN_ASSIGN_PRIMARY, TOKEN_DUPLICATE, TOKEN_GROUPS,
    TOKEN_IMPERSONATE, TOKEN_QUERY, TokenCapabilities, TokenImpersonation, TokenIsAppContainer,
};
use windows_sys::Win32::System::JobObjects::{
    CreateJobObjectW, JOB_OBJECT_LIMIT_ACTIVE_PROCESS, JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION,
    JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, JOB_OBJECT_UILIMIT_DESKTOP,
    JOB_OBJECT_UILIMIT_DISPLAYSETTINGS, JOB_OBJECT_UILIMIT_EXITWINDOWS,
    JOB_OBJECT_UILIMIT_GLOBALATOMS, JOB_OBJECT_UILIMIT_HANDLES, JOB_OBJECT_UILIMIT_READCLIPBOARD,
    JOB_OBJECT_UILIMIT_SYSTEMPARAMETERS, JOB_OBJECT_UILIMIT_WRITECLIPBOARD,
    JOBOBJECT_BASIC_UI_RESTRICTIONS, JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JOBOBJECTINFOCLASS,
    JobObjectBasicUIRestrictions, JobObjectExtendedLimitInformation, SetInformationJobObject,
};
use windows_sys::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows_sys::Win32::System::SystemServices::SE_GROUP_ENABLED;
use windows_sys::Win32::System::Threading::{
    CREATE_UNICODE_ENVIRONMENT, CreateProcessAsUserW, DETACHED_PROCESS,
    DeleteProcThreadAttributeList, EXTENDED_STARTUPINFO_PRESENT, GetCurrentProcess,
    InitializeProcThreadAttributeList, LPPROC_THREAD_ATTRIBUTE_LIST, OpenProcessToken,
    PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY, PROC_THREAD_ATTRIBUTE_HANDLE_LIST,
    PROC_THREAD_ATTRIBUTE_JOB_LIST, PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY, PROCESS_INFORMATION,
    STARTF_USESTDHANDLES, STARTUPINFOEXW, SetThreadToken, TerminateProcess,
    UpdateProcThreadAttribute, WaitForSingleObject,
};

/// The capability to read the helper and its libraries. A number that Windows knows nothing of:
/// SHA-256 of `MISHEFFECTSMEDIALIBRARIES`, in the form it has for capabilities with a name.
const LIBRARIES: &str = "S-1-15-3-1024-267090707-3860504652-3183065425-4178249331-2869576939-3580247825-3690471450-1918459554";

/// How long a stopped helper may take to go, for one that hangs in a driver.
const GOING: u32 = 5_000;

/// No libraries that other programs put into every process, none from the network, and none
/// that a program with few rights could have written.
const MITIGATIONS: u64 = 1 << 32 | 1 << 52 | 1 << 56;
/// `PROCESS_CREATION_CHILD_PROCESS_RESTRICTED`
const NO_CHILDREN: u32 = 1;

/// A helper in its container.
#[derive(Debug)]
pub struct Process {
    handle: OwnedHandle,
    /// Closing it ends the helper, also when the main process crashes.
    _job: OwnedHandle,
    id: u32,
}

impl Process {
    pub fn id(&self) -> u32 {
        self.id
    }

    pub fn kill(&mut self) {
        // SAFETY: the handle is ours and open. A process that has ended already gives an error,
        // which is as good.
        unsafe {
            TerminateProcess(self.handle.as_raw_handle(), 1);
            WaitForSingleObject(self.handle.as_raw_handle(), GOING);
        }
    }
}

/// What the system says about a call that did not work.
fn wrong(what: &str) -> String {
    format!("{what}: {}", io::Error::last_os_error())
}

fn check(ok: i32, what: &str) -> Result<(), String> {
    if ok == 0 { Err(wrong(what)) } else { Ok(()) }
}

fn wide(text: impl AsRef<OsStr>) -> Vec<u16> {
    text.as_ref().encode_wide().chain([0]).collect()
}

/// A handle that a call has just given us.
fn own(handle: HANDLE, what: &str) -> Result<OwnedHandle, String> {
    if handle.is_null() {
        return Err(wrong(what));
    }
    // SAFETY: open, and nobody else has it.
    Ok(unsafe { OwnedHandle::from_raw_handle(handle) })
}

/// The number of a container or of a capability.
struct Sid(PSID);

impl Sid {
    /// Of a container that there has not been yet.
    fn fresh() -> Result<Sid, String> {
        static COUNTER: AtomicU32 = AtomicU32::new(0);
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = now.map_or(0, |d| d.as_nanos() as u64);
        let name = wide(format!("MISH.{}.{n}.{now}", std::process::id()));
        let mut sid = null_mut();
        // SAFETY: the name ends with NUL and outlives the call, `sid` receives the answer.
        let r = unsafe { DeriveAppContainerSidFromAppContainerName(name.as_ptr(), &mut sid) };
        if r < 0 || sid.is_null() {
            return Err(format!("no container ({r:#x})"));
        }
        // SAFETY: a valid number, which this frees after it was written down.
        let text = unsafe {
            let mut text = null_mut();
            let ok = ConvertSidToStringSidW(sid, &mut text);
            FreeSid(sid);
            check(ok, "a container")?;
            Local(text.cast())
        };
        Sid::of(text.0.cast())
    }

    /// Of the capability to read the libraries.
    fn libraries() -> Result<Sid, String> {
        Sid::of(wide(LIBRARIES).as_ptr())
    }

    /// The number that `text`, which ends with NUL, writes out.
    fn of(text: *const u16) -> Result<Sid, String> {
        let mut sid = null_mut();
        // SAFETY: both callers give a text that ends with NUL and outlives the call.
        let ok = unsafe { ConvertStringSidToSidW(text, &mut sid) };
        check(ok, "a number")?;
        Ok(Sid(sid))
    }
}

impl Drop for Sid {
    fn drop(&mut self) {
        drop(Local(self.0));
    }
}

/// Memory that the system allocated.
struct Local(*mut c_void);

impl Drop for Local {
    fn drop(&mut self) {
        // SAFETY: null or allocated by the call that filled it, and freed once.
        unsafe {
            LocalFree(self.0);
        }
    }
}

/// The rights of this process inside the container, where hardly any are left.
///
/// The usual way to start a process in a container wants it installed first, in the registry
/// and in a folder of the user. With a token made for it nothing is left behind.
fn token(libraries: &Sid) -> Result<OwnedHandle, String> {
    type Create =
        unsafe extern "system" fn(HANDLE, *const SECURITY_CAPABILITIES, *mut HANDLE) -> i32;
    // Looked up when it is needed: a system without it runs the program all the same.
    // SAFETY: the names end with NUL. This library is in every process and stays.
    let create = unsafe {
        let library = GetModuleHandleW(wide("kernelbase.dll").as_ptr());
        GetProcAddress(library, c"CreateAppContainerToken".as_ptr().cast())
    };
    let create = create.ok_or("this Windows has no containers")?;
    // SAFETY: this is how `securityappcontainer.h` of Windows declares the function.
    let create =
        unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, Create>(create) };
    let rights = TOKEN_DUPLICATE | TOKEN_ASSIGN_PRIMARY | TOKEN_QUERY;
    let mut mine = null_mut();
    // SAFETY: the handle of the own process is always valid, `mine` receives the answer.
    let ok = unsafe { OpenProcessToken(GetCurrentProcess(), rights, &mut mine) };
    check(ok, "own rights")?;
    let mine = own(mine, "own rights")?;
    let container = Sid::fresh()?;
    let mut libraries = SID_AND_ATTRIBUTES {
        Sid: libraries.0,
        Attributes: SE_GROUP_ENABLED as u32,
    };
    let least = SECURITY_CAPABILITIES {
        AppContainerSid: container.0,
        Capabilities: &mut libraries,
        CapabilityCount: 1,
        Reserved: 0,
    };
    let mut token = null_mut();
    // SAFETY: the token is open, `least` and what it points at live through the call.
    let ok = unsafe { create(mine.as_raw_handle(), &least, &mut token) };
    check(ok, "rights of a container")?;
    own(token, "rights of a container")
}

/// Which of `files` cannot be loaded with the rights of `token`.
fn closed<'a>(token: &OwnedHandle, files: &'a [PathBuf]) -> Result<Vec<&'a PathBuf>, String> {
    let mut lesser = null_mut();
    // SAFETY: the token is open, no attributes are given, `lesser` receives the answer.
    let ok = unsafe {
        DuplicateTokenEx(
            token.as_raw_handle(),
            TOKEN_IMPERSONATE | TOKEN_QUERY,
            null(),
            SecurityImpersonation,
            TokenImpersonation,
            &mut lesser,
        )
    };
    check(ok, "rights to try")?;
    let lesser = own(lesser, "rights to try")?;
    let try_them = || {
        // SAFETY: the token is open. This is a thread for nothing but this, and it takes the
        // rights off again.
        let ok = unsafe { SetThreadToken(null(), lesser.as_raw_handle()) };
        check(ok, "rights to try")?;
        let mut how = OpenOptions::new();
        how.access_mode(GENERIC_READ | GENERIC_EXECUTE);
        let closed = files.iter().filter(|f| how.open(f).is_err()).collect();
        // SAFETY: takes nothing. If it fails the thread ends with the lesser rights.
        unsafe { RevertToSelf() };
        Ok(closed)
    };
    std::thread::scope(|s| s.spawn(try_them).join())
        .unwrap_or_else(|_| Err("rights to try: the thread is gone".into()))
}

/// Add the capability to those who may read `file`.
fn open_to(libraries: &Sid, file: &Path) -> Result<(), String> {
    let name = wide(file);
    let failed = |code: u32| {
        let e = io::Error::from_raw_os_error(code as i32);
        format!("{} cannot be opened to a container: {e}", file.display())
    };
    let (mut old, mut all): (*mut ACL, PSECURITY_DESCRIPTOR) = (null_mut(), null_mut());
    // SAFETY: the name ends with NUL. `old` points into `all`, which is freed at the end.
    let code = unsafe {
        GetNamedSecurityInfoW(
            name.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            &mut old,
            null_mut(),
            &mut all,
        )
    };
    let _all = Local(all);
    if code != 0 {
        return Err(failed(code));
    }
    let entry = EXPLICIT_ACCESS_W {
        grfAccessPermissions: GENERIC_READ | GENERIC_EXECUTE,
        grfAccessMode: GRANT_ACCESS,
        grfInheritance: NO_INHERITANCE,
        Trustee: TRUSTEE_W {
            pMultipleTrustee: null_mut(),
            MultipleTrusteeOperation: NO_MULTIPLE_TRUSTEE,
            TrusteeForm: TRUSTEE_IS_SID,
            TrusteeType: TRUSTEE_IS_UNKNOWN,
            // For this form it is the number and not a name.
            ptstrName: libraries.0.cast(),
        },
    };
    let mut new: *mut ACL = null_mut();
    // SAFETY: one entry, as said; it, the number in it and the old list outlive the call.
    let code = unsafe { SetEntriesInAclW(1, &entry, old, &mut new) };
    let _new = Local(new.cast());
    if code != 0 {
        return Err(failed(code));
    }
    // SAFETY: the name ends with NUL, the new list lives through the call, and only the list of
    // who may do what is changed.
    let code = unsafe {
        SetNamedSecurityInfoW(
            name.as_ptr(),
            SE_FILE_OBJECT,
            DACL_SECURITY_INFORMATION,
            null_mut(),
            null_mut(),
            new,
            null(),
        )
    };
    if code == 0 { Ok(()) } else { Err(failed(code)) }
}

/// The folder in which `program` finds FFmpeg, looked for as the system does, and its libraries.
fn libraries(program: &Path, path: &OsStr) -> Option<(PathBuf, Vec<PathBuf>)> {
    let beside = program.parent().map(Path::to_owned);
    let all = beside
        .clone()
        .into_iter()
        .chain(std::env::split_paths(path));
    for dir in all.filter(|d| d.is_absolute()) {
        let files = std::fs::read_dir(&dir).into_iter().flatten().flatten();
        let mut found = Vec::new();
        let mut here = false;
        for file in files {
            let name = file.file_name().to_string_lossy().to_lowercase();
            if !name.ends_with(".dll") {
                continue;
            }
            here |= name.starts_with("avcodec");
            // Beside the helper are only libraries for it. Elsewhere the others are not ours.
            let ours = ["av", "sw", "postproc"].iter().any(|n| name.starts_with(n));
            if ours || beside.as_ref() == Some(&dir) {
                found.push(file.path());
            }
        }
        if here {
            return Some((dir, found));
        }
    }
    None
}

/// The variables for the helper, as Windows wants them: sorted, each with NUL at its end, and
/// one more. Names differ by more than large and small letters.
fn environment(cmd: &HelperCommand, path: &OsStr) -> Vec<u16> {
    let given = cmd.env.iter().map(|(k, v)| (k.into(), v.into()));
    let path = (OsString::from("PATH"), path.to_owned());
    let mut all: BTreeMap<OsString, (OsString, OsString)> = BTreeMap::new();
    for (k, v) in std::env::vars_os().chain(given).chain([path]) {
        all.insert(k.to_ascii_uppercase(), (k, v));
    }
    let mut block = Vec::new();
    for (k, v) in all.values() {
        block.extend(k.encode_wide());
        block.push(u16::from(b'='));
        block.extend(wide(v));
    }
    block.push(0);
    block
}

/// The line that a program takes apart into its arguments again.
fn command_line(program: &Path, args: &[String]) -> Vec<u16> {
    let mut line = OsString::from("\"");
    line.push(program);
    line.push("\"");
    for arg in args {
        line.push(" \"");
        let mut slashes = 0;
        for c in arg.chars() {
            // Backslashes count only before a quote, and there they are doubled.
            if c == '"' {
                line.push("\\".repeat(slashes + 1));
            }
            slashes = if c == '\\' { slashes + 1 } else { 0 };
            line.push(c.to_string());
        }
        line.push("\\".repeat(slashes));
        line.push("\"");
    }
    wide(line)
}

/// A job that lets its only process start no other, and that ends with us.
fn job() -> Result<OwnedHandle, String> {
    // SAFETY: neither attributes nor a name are given.
    let job = own(unsafe { CreateJobObjectW(null(), null()) }, "a job")?;
    fn set<T>(job: &OwnedHandle, class: JOBOBJECTINFOCLASS, value: &T) -> Result<(), String> {
        let (at, size) = ((&raw const *value).cast(), size_of::<T>() as u32);
        // SAFETY: the job is open, and `value` is of the type that belongs to `class`: see
        // the two calls below.
        let ok = unsafe { SetInformationJobObject(job.as_raw_handle(), class, at, size) };
        check(ok, "a job")
    }
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    limits.BasicLimitInformation.ActiveProcessLimit = 1;
    limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_ACTIVE_PROCESS
        | JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE
        | JOB_OBJECT_LIMIT_DIE_ON_UNHANDLED_EXCEPTION;
    set(&job, JobObjectExtendedLimitInformation, &limits)?;
    // The windows, the clipboard and the settings of the user.
    let screen = JOBOBJECT_BASIC_UI_RESTRICTIONS {
        UIRestrictionsClass: JOB_OBJECT_UILIMIT_DESKTOP
            | JOB_OBJECT_UILIMIT_DISPLAYSETTINGS
            | JOB_OBJECT_UILIMIT_EXITWINDOWS
            | JOB_OBJECT_UILIMIT_GLOBALATOMS
            | JOB_OBJECT_UILIMIT_HANDLES
            | JOB_OBJECT_UILIMIT_READCLIPBOARD
            | JOB_OBJECT_UILIMIT_SYSTEMPARAMETERS
            | JOB_OBJECT_UILIMIT_WRITECLIPBOARD,
    };
    set(&job, JobObjectBasicUIRestrictions, &screen)?;
    Ok(job)
}

/// What a process is started with beyond the usual. It keeps the values: the system wants them
/// to stay where they are until the process runs.
struct Attributes<'a> {
    list: Vec<u64>,
    _values: std::marker::PhantomData<&'a ()>,
}

impl<'a> Attributes<'a> {
    fn new(count: u32) -> Result<Attributes<'a>, String> {
        let mut size = 0;
        // SAFETY: without a list it only tells the size.
        unsafe { InitializeProcThreadAttributeList(null_mut(), count, 0, &mut size) };
        let mut list = vec![0u64; size.div_ceil(8)];
        // SAFETY: the list has the size that was asked for and is aligned for pointers.
        let ok = unsafe {
            InitializeProcThreadAttributeList(list.as_mut_ptr().cast(), count, 0, &mut size)
        };
        check(ok, "attributes")?;
        let _values = std::marker::PhantomData;
        Ok(Attributes { list, _values })
    }

    fn at(&mut self) -> LPPROC_THREAD_ATTRIBUTE_LIST {
        self.list.as_mut_ptr().cast()
    }

    fn set<T>(&mut self, what: u32, value: &'a [T]) -> Result<(), String> {
        let (at, size) = (value.as_ptr().cast(), size_of_val(value));
        // SAFETY: the list was initialised, and `value` outlives it. Nothing is asked back.
        let ok = unsafe {
            UpdateProcThreadAttribute(self.at(), 0, what as usize, at, size, null_mut(), null())
        };
        check(ok, "attributes")
    }
}

impl Drop for Attributes<'_> {
    fn drop(&mut self) {
        // SAFETY: only a list that was initialised gets here, and once.
        unsafe { DeleteProcThreadAttributeList(self.at()) };
    }
}

/// A copy of a handle that the helper inherits.
fn for_helper(handle: impl AsRawHandle) -> Result<OwnedHandle, String> {
    let handle = handle.as_raw_handle();
    // SAFETY: it stays open while it is copied: the caller has it, or it is an output of this
    // process.
    let handle = unsafe { std::os::windows::io::BorrowedHandle::borrow_raw(handle) };
    let copy = handle.try_clone_to_owned().map_err(|e| e.to_string())?;
    let flag = HANDLE_FLAG_INHERIT;
    // SAFETY: the copy is ours and open.
    let ok = unsafe { SetHandleInformation(copy.as_raw_handle(), flag, flag) };
    check(ok, "handing over a pipe")?;
    Ok(copy)
}

/// Start a helper that reads, with `path` to look for its libraries in. An error says why there
/// is no container; then nothing runs.
pub fn start(cmd: &HelperCommand, path: &OsStr) -> Result<Started, String> {
    let key = Sid::libraries()?;
    let token = token(&key)?;
    // The rights of a file are looked up by the whole name of it.
    let program = std::path::absolute(&cmd.program).map_err(|e| e.to_string())?;
    let mut path = path.to_owned();
    let mut files = vec![program.clone()];
    if let Some((dir, libraries)) = libraries(&program, &path) {
        files.extend(libraries);
        // First, so that it does not stumble over folders that are closed to it.
        let all = [dir].into_iter().chain(std::env::split_paths(&path));
        path = std::env::join_paths(all).unwrap_or(path);
    }
    for file in closed(&token, &files)? {
        open_to(&key, file)?;
    }
    if let Some(file) = closed(&token, &files)?.first() {
        return Err(format!("{} stays closed to a container", file.display()));
    }

    let pipe = || io::pipe().map_err(|e| e.to_string());
    let ((input, to), (from, output)) = (pipe()?, pipe()?);
    let (input, output) = (for_helper(input)?, for_helper(output)?);
    // A program with a window has none.
    let messages = for_helper(io::stderr()).ok();
    let of = |h: &OwnedHandle| h.as_raw_handle();
    let mut inherited = vec![of(&input), of(&output)];
    inherited.extend(messages.as_ref().map(of));

    let job = job()?;
    let jobs = [job.as_raw_handle()];
    let mut attributes = Attributes::new(4)?;
    attributes.set(PROC_THREAD_ATTRIBUTE_JOB_LIST, &jobs)?;
    attributes.set(PROC_THREAD_ATTRIBUTE_HANDLE_LIST, &inherited)?;
    attributes.set(PROC_THREAD_ATTRIBUTE_CHILD_PROCESS_POLICY, &[NO_CHILDREN])?;
    attributes.set(PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY, &[MITIGATIONS])?;

    let mut how = STARTUPINFOEXW::default();
    how.StartupInfo.cb = size_of::<STARTUPINFOEXW>() as u32;
    how.StartupInfo.dwFlags = STARTF_USESTDHANDLES;
    how.StartupInfo.hStdInput = of(&input);
    how.StartupInfo.hStdOutput = of(&output);
    how.StartupInfo.hStdError = messages.as_ref().map_or(null_mut(), of);
    how.lpAttributeList = attributes.at();
    let environment = environment(cmd, &path);
    let mut line = command_line(&program, &cmd.args);
    let mut made = PROCESS_INFORMATION::default();
    // NOTE: it gets no console, not even a hidden one. Windows starts a program for that, and
    // the job lets there be only one.
    let flags = EXTENDED_STARTUPINFO_PRESENT | CREATE_UNICODE_ENVIRONMENT | DETACHED_PROCESS;
    // SAFETY: the texts end with NUL, the variables with two, and the line may be written to.
    // `how` is of the long form, as the flags and its size say. All of it, the attributes and
    // the handles outlive the call. Only the handles in the list are inherited.
    let ok = unsafe {
        CreateProcessAsUserW(
            token.as_raw_handle(),
            wide(&program).as_ptr(),
            line.as_mut_ptr(),
            null(),
            null(),
            1,
            flags,
            environment.as_ptr().cast(),
            null(),
            &how.StartupInfo,
            &mut made,
        )
    };
    check(ok, "the helper does not start in a container")?;
    drop(own(made.hThread, "its thread")?);
    let process = Process {
        handle: own(made.hProcess, "the helper")?,
        _job: job,
        id: made.dwProcessId,
    };
    let to = wire::Sender::new(to.into(), &process.handle).map_err(|e| e.to_string())?;
    Ok(Started {
        process: launch::Process::Contained(process),
        to,
        from: Box::new(from),
        free: None,
    })
}

/// Whether this process is in a container that may do nothing beyond the least.
pub fn is_inside() -> bool {
    let mut token = null_mut();
    // SAFETY: the handle of the own process is always valid, `token` receives the answer.
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return false;
    }
    let Ok(token) = own(token, "own rights") else {
        return false;
    };
    let mut size = 0;
    let mut contained = 0u32;
    // SAFETY: the token is open, and the answer is a number of four bytes, as the size says.
    let ok = unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenIsAppContainer,
            (&raw mut contained).cast(),
            4,
            &mut size,
        )
    };
    if ok == 0 || contained == 0 {
        return false;
    }
    // Room for a list with a few of them, which is more than there should be.
    let mut can = [0u64; 32];
    // SAFETY: as above, with the size of `can`, which is aligned for the list.
    let ok = unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenCapabilities,
            can.as_mut_ptr().cast(),
            size_of_val(&can) as u32,
            &mut size,
        )
    };
    let Ok(libraries) = Sid::libraries() else {
        return false;
    };
    // SAFETY: the call filled in a list, whose first entry is there if the count says so. Its
    // number is in `can` too, and both numbers are valid.
    ok != 0
        && unsafe {
            let can = &*can.as_ptr().cast::<TOKEN_GROUPS>();
            can.GroupCount == 1 && EqualSid(can.Groups[0].Sid, libraries.0) != 0
        }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::windows::ffi::OsStringExt;

    fn text(wide: &[u16]) -> String {
        OsString::from_wide(wide).to_string_lossy().into_owned()
    }

    #[test]
    fn arguments_come_apart_as_they_were() {
        let args = ["--try", "a b", r"C:\dir\", r#"say "hi""#, r#"\""#, ""];
        let args: Vec<String> = args.map(str::to_owned).to_vec();
        let line = command_line(Path::new(r"C:\a b\x.exe"), &args);
        let expected = r#""C:\a b\x.exe" "--try" "a b" "C:\dir\\" "say \"hi\"" "\\\"" """#;
        assert_eq!(text(&line), format!("{expected}\0"));
    }

    #[test]
    fn a_variable_is_there_once() {
        let mut cmd = HelperCommand::new("x");
        cmd.env = vec![
            ("path".into(), "no".into()),
            ("Mish_Test".into(), "1".into()),
        ];
        cmd.env.push(("MISH_TEST".into(), "2".into()));
        let block = text(&environment(&cmd, OsStr::new("C:\\yes")));
        assert!(block.ends_with("\0\0"));
        let named = |name: &str| {
            let all = block.split('\0').filter_map(|v| v.split_once('='));
            let own = all.filter(|(k, _)| k.eq_ignore_ascii_case(name));
            own.map(|(_, v)| v.to_owned()).collect::<Vec<_>>()
        };
        assert_eq!(named("path"), ["C:\\yes"]);
        assert_eq!(named("mish_test"), ["2"]);
    }

    /// Only the file itself, and only for reading.
    #[test]
    fn one_file_is_opened_to_the_container() {
        let dir = std::env::temp_dir().join(format!("mish-container-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let files = ["a.dll", "b.dll"].map(|n| dir.join(n));
        for f in &files {
            std::fs::write(f, "x").unwrap();
        }
        let sid = Sid::libraries().unwrap();
        let token = token(&sid).unwrap();
        assert_eq!(closed(&token, &files).unwrap().len(), 2);
        open_to(&sid, &files[0]).unwrap();
        assert_eq!(closed(&token, &files).unwrap(), [&files[1]]);
        // Those who could read and write it before still can.
        std::fs::write(&files[0], "y").unwrap();
        assert!(open_to(&sid, &dir.join("missing.dll")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
        assert!(!is_inside());
    }
}
