// SPDX-License-Identifier: GPL-3.0-only
//! A file to read: opened by the main process and handed over (ADR 020).
//!
//! FFmpeg gets the file itself and not its name. A movie or a playlist that names other files
//! or addresses opens none of them.

use crate::video::Fail;
use ff::format::context::{Input, StreamIo};
use ffmpeg_next as ff;
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// How much is read at a time, as FFmpeg does with files it opens.
const BUFFER: usize = 256 << 10;

/// Several decoders read one file, each from its own position.
#[derive(Clone, Debug)]
pub struct Source {
    path: PathBuf,
    file: Arc<File>,
}

impl Source {
    /// `path` tells the type of the file and names it in messages.
    pub fn new(path: &Path, file: Option<File>) -> Result<Source, Fail> {
        let Some(file) = file else {
            return Err(Fail {
                not_found: true,
                ..Fail::new(format!("{} not found", path.display()))
            });
        };
        Ok(Source {
            path: path.to_owned(),
            file: Arc::new(file),
        })
    }

    #[cfg(test)]
    pub fn at(path: &Path) -> Source {
        Source::new(path, File::open(path).ok()).expect("a file")
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Read it without FFmpeg, from its beginning.
    pub fn reader(&self) -> io::BufReader<impl Read + Seek + use<>> {
        let file = self.file.clone();
        io::BufReader::with_capacity(BUFFER, Cursor { file, at: 0 })
    }

    /// Open it from its beginning.
    pub fn input(&self) -> Result<Input, Fail> {
        #[cfg(test)]
        decodes::add();
        self.open(ff::Dictionary::new())
    }

    /// Open it from its beginning without a look into its pictures. FFmpeg decodes one of them
    /// to tell their size and format, and of a large still that takes as long as all the rest:
    /// what it says about them here is empty until a decoder has had them.
    pub fn undecoded(&self) -> Result<Input, Fail> {
        let mut options = ff::Dictionary::new();
        // No decoder has this name.
        options.set("codec_whitelist", "none");
        // It complains of every decoder it may not use.
        let level = ff::log::get_level();
        ff::log::set_level(ff::log::Level::Quiet);
        let input = self.open(options);
        if let Ok(level) = level {
            ff::log::set_level(level);
        }
        #[cfg(test)]
        if input.as_ref().is_ok_and(decodes::looked_into) {
            decodes::add();
        }
        input
    }

    fn open(&self, mut options: ff::Dictionary<'_>) -> Result<Input, Fail> {
        let cursor = Cursor {
            file: self.file.clone(),
            at: 0,
        };
        // No protocol has this name, so whatever the file points at stays closed.
        options.set("protocol_whitelist", "none");
        let name = self.path.to_string_lossy();
        StreamIo::from_read_seek_with_capacity(cursor, BUFFER)
            .and_then(|io| ff::format::input_from_stream(io, Some(&name), Some(options)))
            .map_err(|e| Fail::new(format!("{}: {e}", self.path.display())))
    }
}

/// The next packet of a file, into `pkt`.
///
/// NOTE: every packet is read with this. `av_read_frame` writes over the packet it is given, and
/// `Packet::read` of ffmpeg-next 9.1 does not let go of what was in it: the whole file stayed in
/// memory, a packet at a time.
pub fn next_packet(input: &mut Input, pkt: &mut ff::Packet) -> Result<(), ff::Error> {
    *pkt = ff::Packet::empty();
    pkt.read(input)
}

/// How often a picture was decoded on this thread, for tests: FFmpeg does it once in every
/// input it looks into, and we do it for every picture we take.
#[cfg(test)]
pub mod decodes {
    use super::Input;
    use std::cell::Cell;

    thread_local!(static COUNT: Cell<u32> = const { Cell::new(0) });

    pub fn add() {
        COUNT.set(COUNT.get() + 1);
    }

    /// Whether FFmpeg knows the format of a picture in it, which only a decoder tells.
    pub fn looked_into(input: &Input) -> bool {
        input.streams().any(|s| {
            // SAFETY: reading a plain field of a valid stream's parameters.
            #[allow(unsafe_code)]
            let format = unsafe { (*s.parameters().as_ptr()).format };
            format != -1
        })
    }

    /// The count since it was last asked for.
    pub fn take() -> u32 {
        COUNT.replace(0)
    }
}

/// A position of its own in a shared file, which has only one.
struct Cursor {
    file: Arc<File>,
    at: u64,
}

impl Read for Cursor {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        #[cfg(unix)]
        let n = std::os::unix::fs::FileExt::read_at(&*self.file, buf, self.at)?;
        #[cfg(windows)]
        let n = std::os::windows::fs::FileExt::seek_read(&*self.file, buf, self.at)?;
        self.at += n as u64;
        Ok(n)
    }
}

impl Seek for Cursor {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let at = match to {
            SeekFrom::Start(n) => Some(n),
            SeekFrom::Current(d) => self.at.checked_add_signed(d),
            SeekFrom::End(d) => self.file.metadata()?.len().checked_add_signed(d),
        };
        self.at = at.ok_or(io::ErrorKind::InvalidInput)?;
        Ok(self.at)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(name: &str, bytes: &[u8]) -> PathBuf {
        let path = std::env::current_exe().unwrap().with_file_name(name);
        std::fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn two_readers_do_not_move_each_other() {
        let source = Source::at(&file("source-two.bin", b"0123456789"));
        let cursor = || Cursor {
            file: source.file.clone(),
            at: 0,
        };
        let (mut a, mut b) = (cursor(), cursor());
        let mut four = [0; 4];
        a.read_exact(&mut four).unwrap();
        assert_eq!(&four, b"0123");
        assert_eq!(b.seek(SeekFrom::End(-4)).unwrap(), 6);
        b.read_exact(&mut four).unwrap();
        assert_eq!(&four, b"6789");
        assert_eq!(b.read(&mut four).unwrap(), 0);
        a.read_exact(&mut four).unwrap();
        assert_eq!(&four, b"4567");
        assert!(a.seek(SeekFrom::Current(-9)).is_err());
        assert_eq!(a.stream_position().unwrap(), 8);
    }

    /// A second of silence.
    fn silence(name: &str) -> PathBuf {
        let mut wav = b"RIFF\x24\x3e\0\0WAVEfmt \x10\0\0\0\x01\0\x01\0".to_vec();
        wav.extend(8000u32.to_le_bytes());
        wav.extend(16000u32.to_le_bytes());
        wav.extend(b"\x02\0\x10\0data\0\x3e\0\0");
        wav.resize(44 + 16_000, 0);
        file(name, &wav)
    }

    #[test]
    fn a_packet_is_let_go_when_the_next_is_read() {
        use ff::ffi;
        use ff::packet::Ref;
        ff::init().unwrap();
        let mut input = Source::at(&silence("source-packets.wav")).input().unwrap();
        let mut pkt = ff::Packet::empty();
        let mut read = 0;
        while next_packet(&mut input, &mut pkt).is_ok() {
            read += 1;
            // SAFETY: a packet just read has its data in a buffer; the test holds on to it, asks
            // how many others do, and lets go of it once.
            #[allow(unsafe_code)]
            unsafe {
                let mut held = ffi::av_buffer_ref((*pkt.as_ptr()).buf);
                assert!(!held.is_null());
                let before = ffi::av_buffer_get_ref_count(held);
                let _ = next_packet(&mut input, &mut pkt);
                assert_eq!(ffi::av_buffer_get_ref_count(held), before - 1);
                ffi::av_buffer_unref(&mut held);
            }
        }
        assert!(read > 1, "{read} packets");
    }

    /// A list of files is a file FFmpeg reads. What it lists is not ours to open.
    #[test]
    fn what_a_file_points_at_stays_closed() {
        ff::init().unwrap();
        let sound = silence("source-sound.wav");
        assert!(Source::at(&sound).input().is_ok());
        let list = format!("ffconcat version 1.0\nfile {}\n", "source-sound.wav");
        let list = file("source-list.ffconcat", list.as_bytes());
        // By its name it opens, and the sound with it.
        assert!(ff::format::input(&list).is_ok());
        assert!(Source::at(&list).input().is_err());
    }
}
