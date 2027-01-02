// SPDX-License-Identifier: GPL-3.0-only
//! A film is written in pieces, each by an encoder of its own, and they are joined without being
//! encoded again. One that was cut off goes on with the piece it had come to, and is the same file
//! in the end: every render is made like that.
//!
//! When frames take long, those of the piece that is not finished are kept as the encoder took
//! them, so that none of them is drawn twice.

use crate::ExportError;
use crate::flow::{Pixels, Step};
use crate::part::Part;
use crate::work::{Encoded, Work};
use mish_media::client::{Encoder, MediaClient, MediaError};
use mish_media::planar::Planar;
use mish_media::proto::{AudioEncode, EncodeSettings, ErrorKind, VideoEncode};
use std::collections::BTreeSet;
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

/// How many times an encoder begins with a whole picture in one piece. It does so every two
/// seconds, and where a piece ends it has to: so a seam costs nothing.
const PICTURES: f64 = 4.0;
/// Frames that take longer than this are kept until their piece is finished.
const LONG: Duration = Duration::from_millis(250);
/// They take so much of the disk at most.
const MOST: u64 = 4 << 30;

/// How a picture that waits is laid out, as the end of its name.
const PLANES: &str = "planes";
const WHOLE: &str = "rgba";

#[derive(Debug)]
pub struct Film {
    /// Dropped before the folder: its helper holds a file there.
    client: MediaClient,
    /// Of the piece that is being written.
    enc: Option<Encoder>,
    work: Work,
    video: VideoEncode,
    encoded: Encoded,
    ext: String,
    from: i64,
    to: i64,
    /// Frames in a piece.
    len: i64,
    /// The next frame for the encoder.
    at: i64,
    /// Frames after it that were drawn before and wait on the disk.
    waiting: BTreeSet<i64>,
    /// How much of the disk those of this piece take.
    taken: u64,
    heard: Option<Instant>,
}

/// Frames in a piece of a film of so many a second.
fn length([num, den]: [u32; 2]) -> i64 {
    let fps = f64::from(num) / f64::from(den.max(1));
    ((fps * 2.0).round().max(1.0) * PICTURES) as i64
}

impl Film {
    /// Goes on with what is in `work`, if this encoder can. Frames `[from, to)`.
    pub fn open(
        out: &Path,
        mut work: Work,
        video: VideoEncode,
        [from, to]: [i64; 2],
    ) -> Result<Film, ExportError> {
        let ext = out.extension().unwrap_or_default();
        let ext = ext.to_string_lossy().to_ascii_lowercase();
        // Their frames lean on the ones before in ways of their own, and they are short.
        let len = if video.codec.is_picture() {
            (to - from).max(1)
        } else {
            length(video.rate)
        };
        let mut client = MediaClient::for_writing()?;
        loop {
            let ready = (0..).take_while(|n| work.file(*n, &ext).is_file()).count() as i64;
            let at = (from + ready * len).min(to);
            let mut film = Film {
                client,
                enc: None,
                video: video.clone(),
                encoded: Encoded {
                    by: String::new(),
                    takes: None,
                },
                ext: ext.clone(),
                from,
                to,
                len,
                at,
                waiting: BTreeSet::new(),
                taken: 0,
                heard: None,
                work,
            };
            if at == to
                && let Some(e) = film.work.encoded()
            {
                film.encoded = e.clone();
                return Ok(film);
            }
            let now = film.begin().map_err(|e| film.blamed(e))?;
            if film.work.encoded().is_some_and(|e| *e != now) {
                // It was another one: a driver is new, or the graphics card is.
                let Film {
                    client: mut c,
                    enc,
                    work: mut w,
                    ..
                } = film;
                if let Some(e) = enc {
                    let _ = c.encode_finish(e);
                }
                w.clear()?;
                (client, work) = (c, w);
                continue;
            }
            // No need to ask the graphics card again at every piece.
            film.video.hardware &= !now.by.starts_with("lib");
            film.work.set_encoded(now.clone())?;
            film.encoded = now;
            let end = (at + film.len).min(to);
            film.waiting = (at..end).filter(|f| film.waits(*f).is_some()).collect();
            return Ok(film);
        }
    }

    /// The frames that have to be drawn: from the first on, without those.
    pub fn wanted(&self) -> (i64, BTreeSet<i64>) {
        (self.at, self.waiting.clone())
    }

    /// How the encoder takes pictures, if it says so.
    pub fn takes(&self) -> Option<Planar> {
        self.encoded.takes
    }

    pub fn by(&self) -> &str {
        &self.encoded.by
    }

    fn piece(&self) -> i64 {
        (self.at - self.from) / self.len
    }

    fn begin(&mut self) -> Result<Encoded, ExportError> {
        let path = self.work.half(self.piece(), &self.ext);
        let settings = EncodeSettings {
            video: Some(self.video.clone()),
            audio: None,
        };
        let enc = self.client.encode_start(&path, settings)?;
        let now = Encoded {
            by: enc.video.clone().unwrap_or_default(),
            takes: enc.takes,
        };
        self.enc = Some(enc);
        Ok(now)
    }

    fn bytes(&self, kind: &str) -> u64 {
        let (w, h) = (self.video.width, self.video.height);
        match self.encoded.takes {
            Some(p) if kind == PLANES => p.len(w, h) as u64,
            _ => u64::from(w) * u64::from(h) * 8,
        }
    }

    /// A frame that waits for its piece, if all of it is there.
    fn waits(&self, frame: i64) -> Option<(PathBuf, bool)> {
        [PLANES, WHOLE].into_iter().find_map(|kind| {
            let path = self.work.file(frame - self.from, kind);
            let len = std::fs::metadata(&path).ok()?.len();
            let planes = kind == PLANES;
            let fits = !planes || self.encoded.takes.is_some();
            (fits && len == self.bytes(kind)).then_some((path, planes))
        })
    }

    /// Encodes what comes, in order, and gives the film back when no more does. If the encoder of
    /// the graphics card breaks down, that is [`ExportError::Card`].
    pub fn write(mut self, steps: Receiver<Step>) -> Result<Film, ExportError> {
        match self.take(steps) {
            Ok(()) => Ok(self),
            Err(e) => Err(self.blamed(e)),
        }
    }

    fn take(&mut self, steps: Receiver<Step>) -> Result<(), ExportError> {
        for s in steps {
            self.catch_up()?;
            self.add(s)?;
        }
        self.catch_up()
    }

    /// Tells a driver from a full disk and from all else that another encoder would not help with.
    fn blamed(&self, e: ExportError) -> ExportError {
        match e {
            ExportError::Media(e) if self.video.hardware && e.may_be_a_driver() => {
                ExportError::Card(e)
            }
            e => e,
        }
    }

    /// Encodes the frames that wait, as far as there are any.
    fn catch_up(&mut self) -> Result<(), ExportError> {
        while self.waiting.contains(&self.at) {
            let Some((path, planes)) = self.waits(self.at) else {
                // Somebody took it away after it was counted.
                return Err(std::io::Error::from(std::io::ErrorKind::NotFound).into());
            };
            let bytes = std::fs::read(path)?;
            let (w, h) = (self.video.width, self.video.height);
            let enc = self.enc.as_ref().ok_or(ExportError::Stopped)?;
            let fill = |to: &mut [u8]| {
                to.copy_from_slice(&bytes);
                Ok::<_, ExportError>(())
            };
            if planes {
                self.client.encode_planes(enc, w, h, fill)?;
            } else {
                self.client.encode_video_with(enc, w, h, fill)?;
            }
            self.next()?;
        }
        Ok(())
    }

    fn add(&mut self, s: Step) -> Result<(), ExportError> {
        let now = Instant::now();
        // How long the first one took nobody knows.
        let long = self.heard.is_none_or(|at| now - at > LONG);
        self.heard = Some(now);
        if self.enc.is_none() {
            let now = self.begin()?;
            if now != self.encoded {
                return Err(ExportError::Card(MediaError::Helper {
                    kind: ErrorKind::Encoder,
                    message: format!("{} gave way to {}", self.encoded.by, now.by),
                }));
            }
        }
        let enc = self.enc.as_ref().ok_or(ExportError::Stopped)?;
        let (w, h) = (s.width, s.height);
        let kind = match s.pixels {
            Pixels::Planes(_) => PLANES,
            _ => WHOLE,
        };
        let n = self.at - self.from;
        let bytes = self.bytes(kind);
        // The last of a piece needs not wait.
        let more = self.at + 1 < self.to && (n + 1) % self.len != 0;
        let keep = long && more && self.taken + bytes <= MOST;
        let (half, file) = (self.work.half(n, kind), self.work.file(n, kind));
        let mut kept = false;
        let mut keep = |px: &[u8]| {
            // Only time is lost without it.
            kept = keep
                && std::fs::write(&half, px)
                    .and_then(|()| std::fs::rename(&half, &file))
                    .is_ok();
            if keep && !kept {
                let _ = std::fs::remove_file(&half);
            }
        };
        match s.pixels {
            Pixels::Leaving(l) => self.client.encode_video_with(enc, w, h, |to| {
                l.finish(to)?;
                keep(to);
                Ok::<_, ExportError>(())
            })?,
            Pixels::Planes(l) => self.client.encode_planes(enc, w, h, |to| {
                l.finish(to)?;
                keep(to);
                Ok::<_, ExportError>(())
            })?,
            Pixels::Here(px) => self.client.encode_video_with(enc, w, h, |to| {
                for (d, s) in to.chunks_exact_mut(2).zip(&px) {
                    d.copy_from_slice(&s.to_le_bytes());
                }
                keep(to);
                Ok::<_, ExportError>(())
            })?,
        }
        if kept {
            self.taken += bytes;
        }
        self.next()
    }

    /// A frame is encoded.
    fn next(&mut self) -> Result<(), ExportError> {
        self.at += 1;
        if self.at == self.to || (self.at - self.from) % self.len == 0 {
            self.end_piece()?;
        }
        Ok(())
    }

    fn end_piece(&mut self) -> Result<(), ExportError> {
        let Some(enc) = self.enc.take() else {
            return Ok(());
        };
        self.client.encode_finish(enc)?;
        let last = self.at - self.from - 1;
        let n = last / self.len;
        let half = self.work.half(n, &self.ext);
        // A name must not get to the disk before what it names.
        File::options().write(true).open(&half)?.sync_all()?;
        std::fs::rename(half, self.work.file(n, &self.ext))?;
        for f in n * self.len..=last {
            for kind in [PLANES, WHOLE] {
                let _ = std::fs::remove_file(self.work.file(f, kind));
            }
        }
        self.taken = 0;
        Ok(())
    }

    /// Make the film of what there is and give it its name. `sound` mixes that of the frames
    /// `[a, b)`; `go` is asked now and then whether to go on, and says no to leave it for later.
    /// Gives the frames and who encoded the sound.
    pub fn finish(
        mut self,
        out: &Path,
        audio: Option<AudioEncode>,
        sound: &dyn Fn(i64, i64) -> Vec<f32>,
        go: &mut dyn FnMut() -> bool,
    ) -> Result<(i64, Option<String>), ExportError> {
        self.end_piece()?;
        let frames = self.at - self.from;
        let short = self.at < self.to;
        let pieces: Vec<PathBuf> = (0..(frames + self.len - 1) / self.len)
            .map(|n| self.work.file(n, &self.ext))
            .collect();
        let Some(first) = pieces.first() else {
            return Err(ExportError::Stopped);
        };
        let (part, by) = if pieces.len() == 1 && audio.is_none() {
            (Part::at(first.clone(), out), None)
        } else {
            let part = Part::at(self.work.whole(&self.ext), out);
            let size = |p: &PathBuf| std::fs::metadata(p).map_or(0, |m| m.len());
            let all: u64 = pieces.iter().map(size).sum();
            // With no room for both the pieces go as they are added. What is cut off then has to
            // begin anew.
            let room = mish_media::disk::room(self.work.dir());
            let tight = room.is_some_and(|r| r < all + all / 20);
            let rate = self.video.rate;
            let sounds = audio.is_some();
            let enc = self.client.join_start(part.path(), first, rate, audio)?;
            let by = enc.audio.clone();
            for (n, p) in pieces.iter().enumerate() {
                if !go() {
                    return Err(ExportError::Stopped);
                }
                let a = self.from + n as i64 * self.len;
                if sounds {
                    let b = (a + self.len).min(self.at);
                    self.client.encode_audio(&enc, &sound(a, b))?;
                }
                self.client.join_piece(&enc, p)?;
                if tight {
                    std::fs::remove_file(p)?;
                }
            }
            self.client.encode_finish(enc)?;
            (part, by)
        };
        if short {
            part.finish_short()?;
        } else {
            part.finish()?;
        }
        self.remove();
        Ok((frames, by))
    }

    /// Nothing of it is needed any more.
    pub fn remove(self) {
        let Film { client, work, .. } = self;
        drop(client);
        work.remove();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_piece_ends_where_the_encoder_begins_anew() {
        assert_eq!(length([25, 1]), 200);
        assert_eq!(length([30_000, 1001]), 240);
        assert_eq!(length([1, 10]), 4);
    }
}
