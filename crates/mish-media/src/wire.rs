// SPDX-License-Identifier: GPL-3.0-only
//! The way to the helper: requests, and the open file that can go with one.
//!
//! The helper is confined (ADR 020) and cannot open anything by its name. The main process
//! opens what is to be read and hands it over with the request. On Unix the helper's standard
//! input is a socket for that, since a pipe carries bytes only. On Windows it is a pipe: the main
//! process may put an open file into another process, and the request says under which number.

use crate::proto::{Request, read_msg, write_msg};
use std::fs::File;
use std::io;
use std::process::{Child, Stdio};

pub use imp::{Receiver, Sender};

/// How long the helper may leave a request untaken.
#[cfg(unix)]
const PATIENCE: std::time::Duration = std::time::Duration::from_secs(30);

/// The helper's standard input, to be given to its command, and what [`Pending::sender`] makes
/// a sender of when it runs.
pub fn channel() -> io::Result<(Stdio, Pending)> {
    imp::channel()
}

/// The main process's end before the helper runs.
#[derive(Debug)]
pub struct Pending(#[cfg(unix)] Sender);

impl Pending {
    #[cfg_attr(unix, allow(unused_variables))]
    pub fn sender(self, child: &mut Child) -> io::Result<Sender> {
        #[cfg(unix)]
        return Ok(self.0);
        #[cfg(not(unix))]
        imp::sender(child)
    }
}

#[cfg(unix)]
mod imp {
    use super::*;
    use rustix::io::Errno;
    use rustix::net::{
        RecvAncillaryBuffer, RecvAncillaryMessage, RecvFlags, SendAncillaryBuffer,
        SendAncillaryMessage, SendFlags, recvmsg, sendmsg,
    };
    use std::io::{IoSlice, IoSliceMut, Read, Write};
    use std::mem::MaybeUninit;
    use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
    use std::os::unix::net::UnixStream;

    pub fn channel() -> io::Result<(Stdio, Pending)> {
        let (ours, theirs) = UnixStream::pair()?;
        // A helper that hangs stops taking requests, and a long one would wait for ever.
        ours.set_write_timeout(Some(PATIENCE))?;
        let theirs = Stdio::from(OwnedFd::from(theirs));
        Ok((theirs, Pending(Sender(ours))))
    }

    #[derive(Debug)]
    pub struct Sender(UnixStream);

    impl Sender {
        /// Send a request. The file arrives with it; it is the same open file, so neither side
        /// may rely on where the other left its position.
        pub fn send(&mut self, msg: &Request, file: Option<&File>) -> io::Result<()> {
            let mut bytes = Vec::new();
            write_msg(&mut bytes, msg)?;
            let file: Option<[BorrowedFd<'_>; 1]> = file.map(|f| [f.as_fd()]);
            let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
            let mut with = SendAncillaryBuffer::new(&mut space);
            if let Some(f) = &file
                && !with.push(SendAncillaryMessage::ScmRights(f))
            {
                return Err(io::Error::other("no space for the file of a request"));
            }
            // It goes with the first byte, however many of the others are taken.
            let sent = rustix::io::retry_on_intr(|| {
                let bytes = [IoSlice::new(&bytes)];
                sendmsg(&self.0, &bytes, &mut with, SendFlags::empty())
            })?;
            self.0.write_all(&bytes[sent..])
        }
    }

    #[cfg(test)]
    pub fn tests_only(ours: UnixStream, socket: UnixStream) -> (Sender, Receiver) {
        let socket = OwnedFd::from(socket);
        (Sender(ours), Receiver { socket, file: None })
    }

    /// The helper's end.
    #[derive(Debug)]
    pub struct Receiver {
        socket: OwnedFd,
        file: Option<File>,
    }

    impl Receiver {
        /// What the helper was started with.
        pub fn from_stdin() -> io::Result<Receiver> {
            let socket = io::stdin().as_fd().try_clone_to_owned()?;
            Ok(Receiver { socket, file: None })
        }

        /// The next request with its file. `Ok(None)` when the main process has gone.
        pub fn recv(&mut self) -> io::Result<Option<(Request, Option<File>)>> {
            self.file = None;
            let msg = read_msg::<Request>(self)?;
            Ok(msg.map(|m| (m, self.file.take())))
        }
    }

    impl Read for Receiver {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            let mut space = [MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(1))];
            let mut with = RecvAncillaryBuffer::new(&mut space);
            let got = rustix::io::retry_on_intr(|| {
                let mut buf = [IoSliceMut::new(buf)];
                recvmsg(&self.socket, &mut buf, &mut with, RecvFlags::empty())
            });
            // A program of an earlier version gives a pipe. It is told which one this is.
            if matches!(got, Err(Errno::NOTSOCK)) {
                return Ok(rustix::io::retry_on_intr(|| {
                    rustix::io::read(&self.socket, &mut *buf)
                })?);
            }
            let got = got?;
            for m in with.drain() {
                if let RecvAncillaryMessage::ScmRights(files) = m {
                    self.file = files.last().map(File::from);
                }
            }
            Ok(got.bytes)
        }
    }
}

#[cfg(windows)]
mod imp {
    use super::*;
    use serde::{Deserialize, Serialize};
    use std::io::{Stdin, Write};
    use std::os::windows::io::{AsHandle, AsRawHandle, BorrowedHandle, FromRawHandle, OwnedHandle};
    use std::ptr::null_mut;
    use windows_sys::Win32::Foundation::{DuplicateHandle, GENERIC_READ, GENERIC_WRITE};
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    pub fn channel() -> io::Result<(Stdio, Pending)> {
        Ok((Stdio::piped(), Pending()))
    }

    pub fn sender(child: &mut Child) -> io::Result<Sender> {
        let pipe = child.stdin.take();
        let pipe = pipe.ok_or_else(|| io::Error::other("no pipe"))?;
        Sender::new(pipe.into(), child)
    }

    /// A request and the number that its file has in the helper.
    #[derive(Serialize)]
    struct Outgoing<'a> {
        #[serde(flatten)]
        request: &'a Request,
        #[serde(skip_serializing_if = "Option::is_none")]
        handle: Option<u64>,
    }

    #[derive(Deserialize)]
    struct Incoming {
        #[serde(flatten)]
        request: Request,
        #[serde(default)]
        handle: Option<u64>,
    }

    #[derive(Debug)]
    pub struct Sender {
        pipe: File,
        helper: OwnedHandle,
    }

    impl Sender {
        /// `pipe` is what the process `helper` reads from.
        pub fn new(pipe: OwnedHandle, helper: &impl AsHandle) -> io::Result<Sender> {
            Ok(Sender {
                pipe: pipe.into(),
                helper: helper.as_handle().try_clone_to_owned()?,
            })
        }

        /// Send a request. The file arrives with it; it is the same open file, so neither side
        /// may rely on where the other left its position.
        pub fn send(&mut self, msg: &Request, file: Option<&File>) -> io::Result<()> {
            // Pictures are written to shared memory. Whatever else there is, is read.
            let writes = matches!(msg, Request::Attach { .. });
            let handle = file.map(|f| self.put(f.as_handle(), writes)).transpose()?;
            let mut bytes = Vec::new();
            let request = msg;
            write_msg(&mut bytes, &Outgoing { request, handle })?;
            self.pipe.write_all(&bytes)
        }

        /// Open the file in the helper too. If the request does not reach it any more, the
        /// helper is ended, and that closes it.
        #[allow(unsafe_code)]
        fn put(&self, file: BorrowedHandle<'_>, writes: bool) -> io::Result<u64> {
            let rights = GENERIC_READ | if writes { GENERIC_WRITE } else { 0 };
            let mut there = null_mut();
            // SAFETY: both processes and the file are open, and `there` receives a number that
            // means something only in the helper.
            let ok = unsafe {
                DuplicateHandle(
                    GetCurrentProcess(),
                    file.as_raw_handle(),
                    self.helper.as_raw_handle(),
                    &mut there,
                    rights,
                    0,
                    0,
                )
            };
            if ok == 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(there as usize as u64)
        }
    }

    #[cfg(test)]
    pub fn tests_only(from: io::PipeReader) -> Receiver<io::PipeReader> {
        Receiver(from)
    }

    /// The helper's end.
    #[derive(Debug)]
    pub struct Receiver<R = Stdin>(R);

    impl Receiver {
        /// What the helper was started with.
        pub fn from_stdin() -> io::Result<Receiver> {
            Ok(Receiver(io::stdin()))
        }
    }

    impl<R: io::Read> Receiver<R> {
        /// The next request with its file. `Ok(None)` when the main process has gone.
        pub fn recv(&mut self) -> io::Result<Option<(Request, Option<File>)>> {
            let msg = read_msg::<Incoming>(&mut self.0)?;
            Ok(msg.map(|m| (m.request, m.handle.and_then(take))))
        }
    }

    /// The file that the main process has put here.
    #[allow(unsafe_code)]
    fn take(handle: u64) -> Option<File> {
        let handle = usize::try_from(handle).ok().filter(|h| *h != 0)?;
        // SAFETY: the main process, which is the only one to write to this pipe, opened it here
        // for this request and forgot it. Nobody else in this process knows of it.
        Some(File::from(unsafe {
            OwnedHandle::from_raw_handle(handle as *mut _)
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Seek, SeekFrom, Write};

    /// Both ends in this process.
    #[cfg(windows)]
    fn pair() -> (imp::Sender, imp::Receiver<io::PipeReader>) {
        use std::os::windows::io::{AsRawHandle, BorrowedHandle};
        let (from, to) = io::pipe().expect("a pipe");
        // SAFETY: always this process, and never closed. The sender makes a copy of it.
        #[allow(unsafe_code)]
        let me = unsafe {
            let me = windows_sys::Win32::System::Threading::GetCurrentProcess();
            BorrowedHandle::borrow_raw(me)
        };
        assert!(!me.as_raw_handle().is_null());
        let to = imp::Sender::new(to.into(), &me).expect("a sender");
        (to, imp::tests_only(from))
    }

    #[cfg(unix)]
    fn pair() -> (imp::Sender, imp::Receiver) {
        use std::os::unix::net::UnixStream;
        let (a, b) = UnixStream::pair().expect("sockets");
        imp::tests_only(a, b)
    }

    #[test]
    fn a_file_arrives_with_its_request() {
        let (mut to, mut from) = pair();
        let path = std::env::temp_dir().join(format!("mish-wire-{}", std::process::id()));
        let mut file = File::options()
            .read(true)
            .write(true)
            .create(true)
            .truncate(true)
            .open(&path)
            .unwrap();
        file.write_all(b"what is in it").unwrap();
        std::fs::remove_file(&path).unwrap();
        let open = Request::Open {
            path: "/not/there".into(),
            sequence: None,
            hardware: false,
        };
        to.send(&Request::Close { file: 1 }, None).unwrap();
        to.send(&open, Some(&file)).unwrap();
        to.send(&Request::Close { file: 2 }, None).unwrap();

        let (msg, none) = from.recv().unwrap().unwrap();
        assert!(msg == Request::Close { file: 1 } && none.is_none());
        let (msg, got) = from.recv().unwrap().unwrap();
        assert_eq!(msg, open);
        let mut got = got.unwrap();
        let mut text = String::new();
        got.seek(SeekFrom::Start(0)).unwrap();
        got.read_to_string(&mut text).unwrap();
        assert_eq!(text, "what is in it");
        // It does not stay for the next one.
        let (msg, none) = from.recv().unwrap().unwrap();
        assert!(msg == Request::Close { file: 2 } && none.is_none());
        drop(to);
        assert!(from.recv().unwrap().is_none());
    }

    #[test]
    fn a_long_request_arrives_whole() {
        let (mut to, mut from) = pair();
        let long = Request::Open {
            path: "x".repeat(3 << 20),
            sequence: Some([1, 2]),
            hardware: true,
        };
        let sent = long.clone();
        let file = File::open(std::env::current_exe().unwrap()).unwrap();
        let writer = std::thread::spawn(move || to.send(&sent, Some(&file)).map(|()| to));
        let (msg, got) = from.recv().unwrap().unwrap();
        assert!(msg == long && got.is_some());
        writer.join().unwrap().unwrap();
    }
}
