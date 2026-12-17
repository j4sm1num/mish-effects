// SPDX-License-Identifier: GPL-3.0-only
//! Audio decoding with sample-exact positions.
//!
//! Native sample `k` sits at `origin + k / rate` seconds of the container clock, where
//! the origin is the first video frame (or 0 for audio-only files). Each decoded block is
//! placed by its timestamp, so encoder priming, edit lists and Opus pre-skip, which FFmpeg
//! reports in timestamps, never shift the sound. Blocks that follow each other are kept
//! contiguous, so timestamp rounding cannot open a gap. Conversion to the requested rate
//! is done by `mish_media::resample`, which is exact per sample.

use crate::video::{Fail, codec_name};
use ff::ffi;
use ff::format::context::Input;
use ffmpeg_next as ff;
use mish_media::proto::AudioInfo;
use mish_media::resample::Resampler;
use std::path::Path;

/// Decoding starts this long before the wanted sample after a seek, so codecs with
/// inter-frame state (MP3 bit reservoir, Opus) have settled.
const PREROLL: f64 = 0.25;
/// Continue decoding instead of seeking when the wanted sample is at most this far ahead.
const MAX_GAP: f64 = 2.0;

pub struct Track {
    input: Input,
    decoder: ff::decoder::Audio,
    stream: usize,
    tb: f64,
    rate: u32,
    origin: f64,
    /// Native sample just after the last decoded block, while decoding can continue.
    next: Option<i64>,
    /// Decoded stereo samples not used yet, starting at native sample `tail_start`.
    tail: Vec<f32>,
    tail_start: i64,
    eof: bool,
    resamplers: Vec<Resampler>,
    pub info: AudioInfo,
}

fn find_stream(input: &Input) -> Option<usize> {
    input
        .streams()
        .best(ff::media::Type::Audio)
        .map(|s| s.index())
}

impl Track {
    /// `None` when the file has no audio. `origin` is the video's first frame in seconds.
    pub fn open(path: &Path, origin: Option<f64>) -> Result<Option<Track>, Fail> {
        let mut input = ff::format::input(path).map_err(|e| Fail::new(e.to_string()))?;
        let Some(stream) = find_stream(&input) else {
            return Ok(None);
        };
        let st = input.stream(stream).ok_or_else(|| Fail::new("no stream"))?;
        let tb = f64::from(st.time_base());
        let st_dur = st.duration();
        let st_start = st.start_time();
        let codec = codec_name(st.parameters().id());
        let mut ctx = ff::codec::Context::from_parameters(st.parameters())?;
        // The decoder needs the packet time base to move timestamps past trimmed priming
        // samples (MP3 encoder delay, AAC priming).
        // SAFETY: plain field of an unopened context.
        #[allow(unsafe_code)]
        unsafe {
            (*ctx.as_mut_ptr()).pkt_timebase = st.time_base().into();
        }
        let decoder = ctx.decoder().audio()?;
        let rate = decoder.rate();
        if rate == 0 {
            return Err(Fail::new("audio stream without a sample rate"));
        }
        let mut decoder = decoder;
        // Audio-only files start where their first decoded sample is: MP3 encoder delay
        // and similar show up as a start time that the decoder already trims.
        let origin = match origin {
            Some(o) => o,
            None => first_pts(&mut input, &mut decoder, stream)?.map_or(0.0, |p| p as f64 * tb),
        };
        let end = if st_dur > 0 {
            (st_start.max(0) + st_dur) as f64 * tb
        } else {
            input.duration().max(0) as f64 / f64::from(ff::ffi::AV_TIME_BASE)
        };
        let info = AudioInfo {
            codec,
            sample_rate: rate,
            channels: decoder.channels(),
            duration: (end - origin).max(0.0),
        };
        // SAFETY: the context is valid and `stream` is in range; other streams are
        // skipped by the demuxer.
        #[allow(unsafe_code)]
        unsafe {
            let c = input.as_mut_ptr();
            for i in 0..(*c).nb_streams as usize {
                let s = *(*c).streams.add(i);
                if i != stream {
                    (*s).discard = ffi::AVDiscard::AVDISCARD_ALL;
                }
            }
        }
        Ok(Some(Track {
            input,
            decoder,
            stream,
            tb,
            rate,
            origin,
            next: None,
            tail: Vec::new(),
            tail_start: 0,
            eof: false,
            resamplers: Vec::new(),
            info,
        }))
    }

    /// Stereo samples at `rate` Hz from output sample `start` into `out`.
    pub fn read(&mut self, start: i64, rate: u32, out: &mut [f32]) -> Result<(), Fail> {
        if rate == self.rate {
            return self.read_native(start, out);
        }
        if !self
            .resamplers
            .iter()
            .any(|r| r.rates() == (self.rate, rate))
        {
            self.resamplers.push(Resampler::new(self.rate, rate));
        }
        let r = self
            .resamplers
            .iter()
            .find(|r| r.rates() == (self.rate, rate))
            .cloned()
            .ok_or_else(|| Fail::new("resampler"))?;
        let (a, b) = r.span(start, out.len() / 2);
        let mut native = vec![0.0f32; 2 * (b - a).max(0) as usize];
        self.read_native(a, &mut native)?;
        r.run(&native, a, out, start);
        Ok(())
    }

    fn seek(&mut self, sample: i64) {
        let secs = self.origin + sample as f64 / f64::from(self.rate) - PREROLL;
        let ts = (secs / self.tb).floor() as i64;
        // SAFETY: valid context and stream index.
        #[allow(unsafe_code)]
        let r = unsafe {
            ffi::avformat_seek_file(
                self.input.as_mut_ptr(),
                self.stream as i32,
                i64::MIN,
                ts,
                ts,
                0,
            )
        };
        if r < 0 {
            // Cannot seek: start from the beginning.
            // SAFETY: as above, seeking to the earliest position.
            #[allow(unsafe_code)]
            unsafe {
                ffi::avformat_seek_file(
                    self.input.as_mut_ptr(),
                    self.stream as i32,
                    i64::MIN,
                    i64::MIN,
                    i64::MIN,
                    ffi::AVSEEK_FLAG_BACKWARD,
                );
            }
        }
        self.decoder.flush();
        self.next = None;
        self.tail.clear();
        self.eof = false;
    }

    /// Native stereo samples `[start, start + out.len()/2)`; silence where the file has
    /// none.
    fn read_native(&mut self, start: i64, out: &mut [f32]) -> Result<(), Fail> {
        out.fill(0.0);
        let end = start + (out.len() / 2) as i64;
        let tail_end = self.tail_start + (self.tail.len() / 2) as i64;
        let rate = f64::from(self.rate);
        let can_continue = self.next.is_some()
            && start >= self.tail_start
            && start <= tail_end + (MAX_GAP * rate) as i64;
        if !can_continue && !(self.eof && start >= tail_end) {
            self.seek(start);
        }
        // What is already decoded.
        place(&self.tail, self.tail_start, out, start);
        let mut frame = ff::frame::Audio::empty();
        let mut pkt = ff::Packet::empty();
        let mut bad = 0;
        let mut last_end = tail_end;
        while self.next.is_none_or(|n| n < end) && !self.eof {
            match self.decoder.receive_frame(&mut frame) {
                Ok(()) => {
                    let n = frame.samples();
                    let stamp = frame
                        .timestamp()
                        .or(frame.pts())
                        .map(|p| ((p as f64 * self.tb - self.origin) * rate).round() as i64);
                    let pos = match (self.next, stamp) {
                        (Some(nx), Some(p)) if (p - nx).abs() <= 2 => nx,
                        (_, Some(p)) => p,
                        (Some(nx), None) => nx,
                        (None, None) => continue,
                    };
                    let block = stereo(&frame);
                    place(&block, pos, out, start);
                    self.next = Some(pos + n as i64);
                    last_end = pos + n as i64;
                    // Keep what reaches past the request for the next one.
                    if last_end > end {
                        let from = (end - pos).max(0) as usize;
                        self.tail = block[2 * from..].to_vec();
                        self.tail_start = pos + from as i64;
                    } else {
                        self.tail.clear();
                        self.tail_start = last_end;
                    }
                    continue;
                }
                Err(ff::Error::Eof) => {
                    self.eof = true;
                    break;
                }
                Err(_) => {}
            }
            match pkt.read(&mut self.input) {
                Ok(()) => {
                    if pkt.stream() == self.stream && self.decoder.send_packet(&pkt).is_err() {
                        bad += 1;
                    }
                }
                Err(ff::Error::Eof) => {
                    if self.decoder.send_eof().is_err() {
                        self.eof = true;
                    }
                }
                Err(_) => bad += 1,
            }
            if bad > 256 {
                return Err(Fail::new("too many broken audio packets"));
            }
        }
        if self.eof {
            self.tail_start = last_end.max(self.tail_start);
        }
        Ok(())
    }
}

/// Timestamp of the first decoded block, then rewinds to the start.
fn first_pts(
    input: &mut Input,
    decoder: &mut ff::decoder::Audio,
    stream: usize,
) -> Result<Option<i64>, Fail> {
    let mut frame = ff::frame::Audio::empty();
    let mut pkt = ff::Packet::empty();
    let mut found = None;
    for _ in 0..10_000 {
        if decoder.receive_frame(&mut frame).is_ok() {
            found = frame.timestamp().or(frame.pts());
            break;
        }
        match pkt.read(input) {
            Ok(()) if pkt.stream() == stream => {
                let _ = decoder.send_packet(&pkt);
            }
            Ok(()) => {}
            Err(_) => {
                let _ = decoder.send_eof();
                if decoder.receive_frame(&mut frame).is_ok() {
                    found = frame.timestamp().or(frame.pts());
                }
                break;
            }
        }
    }
    // SAFETY: valid context; seek back to the earliest position.
    #[allow(unsafe_code)]
    unsafe {
        ffi::avformat_seek_file(
            input.as_mut_ptr(),
            stream as i32,
            i64::MIN,
            i64::MIN,
            i64::MIN,
            ffi::AVSEEK_FLAG_BACKWARD,
        );
    }
    decoder.flush();
    Ok(found)
}

/// Copies the overlap of a block at `pos` into `out`, which starts at `start`.
fn place(block: &[f32], pos: i64, out: &mut [f32], start: i64) {
    let n = (block.len() / 2) as i64;
    let m = (out.len() / 2) as i64;
    let a = pos.max(start);
    let b = (pos + n).min(start + m);
    if a >= b {
        return;
    }
    let src = &block[2 * (a - pos) as usize..2 * (b - pos) as usize];
    out[2 * (a - start) as usize..2 * (b - start) as usize].copy_from_slice(src);
}

/// One sample of channel `c` at index `i` as f32.
fn sample(frame: &ff::frame::Audio, c: usize, i: usize) -> f32 {
    use ff::format::Sample as S;
    use ff::format::sample::Type;
    let ch = usize::from(frame.channels());
    let fmt = frame.format();
    let (plane, idx) = match fmt {
        S::U8(Type::Planar)
        | S::I16(Type::Planar)
        | S::I32(Type::Planar)
        | S::I64(Type::Planar)
        | S::F32(Type::Planar)
        | S::F64(Type::Planar) => (c, i),
        _ => (0, i * ch + c),
    };
    let d = frame.data(plane);
    let get = |w: usize| d.get(idx * w..idx * w + w);
    let v = match fmt {
        S::U8(_) => get(1).map(|b| (f32::from(b[0]) - 128.0) / 128.0),
        S::I16(_) => get(2).map(|b| f32::from(i16::from_ne_bytes([b[0], b[1]])) / 32768.0),
        S::I32(_) => {
            get(4).map(|b| i32::from_ne_bytes([b[0], b[1], b[2], b[3]]) as f32 / 2_147_483_648.0)
        }
        S::I64(_) => get(8).map(|b| {
            let mut a = [0u8; 8];
            a.copy_from_slice(b);
            (i64::from_ne_bytes(a) as f64 / 9_223_372_036_854_775_808.0) as f32
        }),
        S::F32(_) => get(4).map(|b| f32::from_ne_bytes([b[0], b[1], b[2], b[3]])),
        S::F64(_) => get(8).map(|b| {
            let mut a = [0u8; 8];
            a.copy_from_slice(b);
            f64::from_ne_bytes(a) as f32
        }),
        _ => None,
    };
    v.unwrap_or(0.0)
}

/// Interleaved stereo from any channel count. Three or more channels follow FFmpeg's
/// order (L, R, C, LFE, then surround pairs); the centre and surrounds fold in at -3 dB
/// and LFE is dropped.
fn stereo(frame: &ff::frame::Audio) -> Vec<f32> {
    let n = frame.samples();
    let ch = usize::from(frame.channels());
    let mut out = vec![0.0f32; 2 * n];
    const K: f32 = std::f32::consts::FRAC_1_SQRT_2;
    for i in 0..n {
        let (l, r) = match ch {
            0 => (0.0, 0.0),
            1 => {
                let v = sample(frame, 0, i);
                (v, v)
            }
            2 => (sample(frame, 0, i), sample(frame, 1, i)),
            3 | 4 => {
                let c: f32 = (2..ch).map(|c| sample(frame, c, i)).sum::<f32>() * K;
                (sample(frame, 0, i) + c, sample(frame, 1, i) + c)
            }
            _ => {
                let c = sample(frame, 2, i) * K;
                let mut l = sample(frame, 0, i) + c;
                let mut r = sample(frame, 1, i) + c;
                for pair in (4..ch).step_by(2) {
                    l += sample(frame, pair, i) * K;
                    if pair + 1 < ch {
                        r += sample(frame, pair + 1, i) * K;
                    }
                }
                (l, r)
            }
        };
        out[2 * i] = l;
        out[2 * i + 1] = r;
    }
    out
}
