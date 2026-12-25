// SPDX-License-Identifier: GPL-3.0-only
//! The way to the helper: requests, and the open file that can go with one.
//!
//! The helper is confined (ADR 020) and cannot open anything by its name. The main process
//! opens what is to be read and hands it over with the request. On Unix the helper's standard
//! input is a socket for that, since a pipe carries bytes only.
// TODO(TopNots): on Windows it is a pipe still, and the helper opens files by their names.
// Handles can be put into it with `DuplicateHandle` once it runs with a restricted token.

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

#[cfg(not(unix))]
mod imp {
    use super::*;
    use std::io::{BufReader, BufWriter, Stdin};
    use std::process::ChildStdin;

    pub fn channel() -> io::Result<(Stdio, Pending)> {
        Ok((Stdio::piped(), Pending()))
    }

    pub fn sender(child: &mut Child) -> io::Result<Sender> {
        let pipe = child.stdin.take();
        pipe.map(|p| Sender(BufWriter::new(p)))
            .ok_or_else(|| io::Error::other("no pipe"))
    }

    #[derive(Debug)]
    pub struct Sender(BufWriter<ChildStdin>);

    impl Sender {
        /// Send a request. The file stays here: the helper opens it by its name.
        pub fn send(&mut self, msg: &Request, _file: Option<&File>) -> io::Result<()> {
            write_msg(&mut self.0, msg)
        }
    }

    #[derive(Debug)]
    pub struct Receiver(BufReader<Stdin>);

    impl Receiver {
        pub fn from_stdin() -> io::Result<Receiver> {
            Ok(Receiver(BufReader::new(io::stdin())))
        }

        pub fn recv(&mut self) -> io::Result<Option<(Request, Option<File>)>> {
            Ok(read_msg::<Request>(&mut self.0)?.map(|m| (m, None)))
        }
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::io::{Read, Seek, SeekFrom, Write};
    use std::os::unix::net::UnixStream;

    fn pair() -> (imp::Sender, imp::Receiver) {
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
