// SPDX-License-Identifier: GPL-3.0-only
//! Shared memory between the main process and the helper (ADR 001).
//!
//! One side creates a region and hands it over with a message (`wire`); the other side maps
//! it. On Windows it is found by its name. Access is strictly turn-based: a side touches the
//! region only between receiving a message and sending its answer, so the two processes never
//! access it at the same time. The control pipe's system calls order the memory accesses.
//!
//! Unix uses POSIX `shm_open`; the name goes as soon as the region is there, so nothing is
//! left behind after a crash. Windows uses a temporary file that the system keeps
//! in memory (`FILE_ATTRIBUTE_TEMPORARY`) and deletes when the last handle closes.

use memmap2::MmapMut;
use std::fs::File;
use std::io;
use std::sync::atomic::{AtomicU32, Ordering};

/// Largest region either side agrees to map.
pub const MAX_LEN: u64 = 4 << 30;

static COUNTER: AtomicU32 = AtomicU32::new(0);

#[derive(Debug)]
pub struct SharedMem {
    name: String,
    map: MmapMut,
    file: File,
}

impl SharedMem {
    /// A new zeroed region of `len` bytes with a fresh name.
    pub fn create(len: u64) -> io::Result<SharedMem> {
        check_len(len)?;
        let n = COUNTER.fetch_add(1, Ordering::Relaxed);
        let salt = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.subsec_nanos())
            .unwrap_or(0);
        let name = imp::name(std::process::id(), n, salt);
        let file = imp::create(&name)?;
        file.set_len(len)?;
        let map = map(&file, len)?;
        Ok(SharedMem { name, map, file })
    }

    /// Open a region another process created.
    #[cfg(windows)]
    pub fn open(name: &str, len: u64) -> io::Result<SharedMem> {
        check_len(len)?;
        imp::check_name(name)?;
        let mut mem = SharedMem::from_file(imp::open(name)?, len)?;
        mem.name = name.to_owned();
        Ok(mem)
    }

    /// A region that came as an open file.
    pub fn from_file(file: File, len: u64) -> io::Result<SharedMem> {
        check_len(len)?;
        if file.metadata()?.len() < len {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "shared memory is smaller than announced",
            ));
        }
        let map = map(&file, len)?;
        Ok(SharedMem {
            name: String::new(),
            map,
            file,
        })
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn file(&self) -> &File {
        &self.file
    }

    pub fn len(&self) -> u64 {
        self.map.len() as u64
    }

    pub fn is_empty(&self) -> bool {
        self.map.is_empty()
    }

    pub fn bytes(&self) -> &[u8] {
        &self.map
    }

    pub fn bytes_mut(&mut self) -> &mut [u8] {
        &mut self.map
    }
}

fn check_len(len: u64) -> io::Result<()> {
    if len == 0 || len > MAX_LEN || usize::try_from(len).is_err() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            format!("shared memory size {len} is out of range"),
        ));
    }
    Ok(())
}

#[allow(unsafe_code)]
fn map(file: &File, len: u64) -> io::Result<MmapMut> {
    let len = usize::try_from(len).map_err(|_| io::Error::other("too large"))?;
    // SAFETY: the file is a shared memory object (or a temporary file) used only by this
    // process and the helper. Access is turn-based through the control pipe (module docs),
    // so no slice handed out by `bytes`/`bytes_mut` is written by the other process while
    // it is alive. The length was checked against the object's size.
    unsafe { memmap2::MmapOptions::new().len(len).map_mut(file) }
}

#[cfg(unix)]
mod imp {
    use std::ffi::CString;
    use std::fs::File;
    use std::io;
    use std::os::fd::FromRawFd;

    pub fn name(pid: u32, n: u32, salt: u32) -> String {
        // macOS limits names to 31 bytes.
        format!("/mish-{pid}-{n}-{:06x}", salt & 0xFF_FFFF)
    }

    /// A new region. Its name is gone when this returns.
    pub fn create(name: &str) -> io::Result<File> {
        let flags = libc::O_CREAT | libc::O_EXCL | libc::O_RDWR;
        let c = CString::new(name).map_err(|_| io::Error::other("NUL in name"))?;
        #[cfg(target_os = "macos")]
        // SAFETY: `c` is NUL-terminated and outlives the call; the mode is passed as the
        // promoted variadic argument macOS expects.
        #[allow(unsafe_code)]
        let fd = unsafe { libc::shm_open(c.as_ptr(), flags, 0o600 as libc::c_uint) };
        #[cfg(not(target_os = "macos"))]
        // SAFETY: `c` is NUL-terminated and outlives the call.
        #[allow(unsafe_code)]
        let fd = unsafe { libc::shm_open(c.as_ptr(), flags, 0o600) };
        if fd < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: `c` is NUL-terminated and outlives the call. The open region stays valid.
        #[allow(unsafe_code)]
        unsafe {
            libc::shm_unlink(c.as_ptr());
        }
        // SAFETY: `fd` was just returned by shm_open and is owned by nobody else.
        #[allow(unsafe_code)]
        Ok(unsafe { File::from_raw_fd(fd) })
    }
}

#[cfg(windows)]
mod imp {
    use std::fs::{File, OpenOptions};
    use std::io;
    use std::os::windows::fs::OpenOptionsExt;

    const FILE_ATTRIBUTE_TEMPORARY: u32 = 0x100;
    const FILE_FLAG_DELETE_ON_CLOSE: u32 = 0x0400_0000;

    pub fn name(pid: u32, n: u32, salt: u32) -> String {
        std::env::temp_dir()
            .join(format!("mish-shm-{pid}-{n}-{salt:08x}.bin"))
            .to_string_lossy()
            .into_owned()
    }

    pub fn check_name(name: &str) -> io::Result<()> {
        let p = std::path::Path::new(name);
        let ok = p.parent() == Some(std::env::temp_dir().as_path())
            && p.file_name()
                .and_then(|f| f.to_str())
                .is_some_and(|f| f.starts_with("mish-shm-") && f.ends_with(".bin"));
        if ok {
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "bad shared memory name",
            ))
        }
    }

    pub fn create(name: &str) -> io::Result<File> {
        OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .attributes(FILE_ATTRIBUTE_TEMPORARY)
            .custom_flags(FILE_FLAG_DELETE_ON_CLOSE)
            .open(name)
    }

    pub fn open(name: &str) -> io::Result<File> {
        OpenOptions::new().read(true).write(true).open(name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The region as the other process gets it.
    fn other_side(a: &SharedMem, len: u64) -> io::Result<SharedMem> {
        #[cfg(unix)]
        return SharedMem::from_file(a.file().try_clone()?, len);
        #[cfg(windows)]
        SharedMem::open(a.name(), len)
    }

    #[test]
    fn two_handles_see_the_same_bytes() {
        let mut a = SharedMem::create(1 << 20).unwrap();
        let mut b = other_side(&a, 1 << 20).unwrap();
        a.bytes_mut()[12345] = 77;
        assert_eq!(b.bytes()[12345], 77);
        b.bytes_mut()[0] = 9;
        assert_eq!(a.bytes()[0], 9);
    }

    #[cfg(windows)]
    #[test]
    fn rejects_foreign_names() {
        assert!(SharedMem::open("/etc/passwd", 16).is_err());
        assert!(SharedMem::open("C:\\Windows\\win.ini", 16).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn leaves_no_name_behind() {
        let a = SharedMem::create(4096).unwrap();
        let name = std::ffi::CString::new(a.name()).unwrap();
        // SAFETY: `name` is NUL-terminated and outlives the call, which finds nothing.
        #[allow(unsafe_code)]
        let gone = unsafe { libc::shm_unlink(name.as_ptr()) };
        assert_eq!(gone, -1);
        assert_eq!(io::Error::last_os_error().kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn rejects_wrong_sizes() {
        assert!(SharedMem::create(0).is_err());
        assert!(SharedMem::create(MAX_LEN + 1).is_err());
        let a = SharedMem::create(4096).unwrap();
        // Page rounding may make the object a little larger, never 1 MiB.
        assert!(other_side(&a, 1 << 20).is_err());
        assert!(other_side(&a, 0).is_err());
        assert!(other_side(&a, 4096).is_ok());
    }
}
