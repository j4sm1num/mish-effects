// SPDX-License-Identifier: GPL-3.0-only
//! Audio decoding with sample-exact positions.
//!
//! Native sample `k` sits at `origin + k / rate` seconds of the container clock, where
//! the origin is the first video frame (or 0 for audio-only files). Each decoded block is
//! placed by its timestamp, so encoder priming, edit lists and Opus pre-skip, which FFmpeg
//! reports in timestamps, never shift the sound. Blocks that follow each other are kept
//! contiguous, so timestamp rounding cannot open a gap. Conversion to the requested rate
//! is done by `mish_media::resample`, which is exact per sample.

use crate::source::Source;
use crate::video::{Fail, codec_name};
use ff::ffi;
use ff::format::context::Input;
use ffmpeg_next as ff;
use mish_media::proto::AudioInfo;
use mish_media::resample::Resampler;

/// Decoding starts this long before the wanted sample after a seek, so codecs with
/// inter-frame state (MP3 bit reservoir, Opus) have settled.
const PREROLL: f64 = 0.25;
/// Continue decoding instead of seeking when the wanted sample is at most this far ahead.
const MAX_GAP: f64 = 2.0;
/// Decoded audio kept behind the end of the last request, in seconds.
const HISTORY: f64 = 1.0;
/// Samples further from the origin than this do not exist, whatever a timestamp or a request
/// says: 186 years at 192 kHz. Sums of such places stay whole numbers.
const FAR: i64 = 1 << 50;

#[derive(Clone, Copy, Debug)]
struct Grid {
    first: i64,
    origin: i64,
    step: i64,
}

/// Decoded stereo samples that follow each other.
#[derive(Debug, Default)]
struct Heard {
    buf: Vec<f32>,
    /// The native sample `buf` starts with.
    start: i64,
    /// Between this one and `start` there is silence.
    silent_from: i64,
}

/// What is asked for: native samples from `start` on.
struct Wanted<'a> {
    out: &'a mut [f32],
    start: i64,
}

impl Heard {
    fn end(&self) -> i64 {
        self.start + (self.buf.len() / 2) as i64
    }

    /// Add a decoded block at native sample `pos`. A gap longer than `long` is not kept as
    /// samples, for a timestamp of a damaged file can be hours ahead; what was there before
    /// it goes to `wanted` and is forgotten.
    fn push(&mut self, block: &[f32], pos: i64, long: i64, wanted: &mut Wanted<'_>) {
        if self.buf.is_empty() {
            self.start = pos;
            self.silent_from = pos;
        }
        let end = self.end();
        if pos > end + long {
            place(&self.buf, self.start, wanted.out, wanted.start);
            self.buf.clear();
            self.start = pos;
            self.silent_from = end;
        } else if pos > end {
            // A real gap in the stream: silence.
            self.buf
                .resize(self.buf.len() + 2 * (pos - end) as usize, 0.0);
        } else if pos < end {
            // The block starts earlier than the last one ended: it replaces the overlap.
            let keep = (pos - self.start).max(0) as usize;
            self.buf.truncate(2 * keep);
            self.start = self.start.min(pos);
            self.silent_from = self.silent_from.min(pos);
        }
        self.buf.extend_from_slice(block);
    }

    /// Forget what is before native sample `from`.
    fn forget(&mut self, from: i64) {
        if from > self.start {
            let drop = ((from - self.start) as usize).min(self.buf.len() / 2);
            self.buf.drain(..2 * drop);
            self.start += drop as i64;
            self.silent_from = self.start;
        }
    }
}

pub struct Track {
    input: Input,
    decoder: ff::decoder::Audio,
    stream: usize,
    tb: f64,
    rate: u32,
    origin: f64,
    /// Native sample just after the last decoded block, while decoding can continue.
    next: Option<i64>,
    /// Decoded samples up to `next`. Keeps a short history behind the last request, so a
    /// resampler that reaches back a few samples does not cause a seek.
    heard: Heard,
    /// Two timestamps closer than this many samples cannot be told apart by the
    /// container (1 ms in Matroska is 48 samples at 48 kHz).
    stamp_slack: i64,
    /// Where blocks start when read from the beginning, for codecs with blocks of one
    /// size: the first block's position, then a grid from the end of the first block in
    /// steps of the block size. A block found after a seek snaps to it, so random access
    /// puts every sample where reading in order does, even when the container's
    /// timestamps are coarser than a sample.
    grid: Option<Grid>,
    /// The last block had another size than the grid's.
    odd_block: bool,
    eof: bool,
    /// Seeks so far, for tests.
    pub seeks: u64,
    resamplers: Vec<Resampler>,
    pub info: AudioInfo,
    /// Audio streams of the file besides the one played.
    pub other_tracks: usize,
}

/// The audio stream to play: FFmpeg's pick if this build can decode it, else the first
/// one it can. Also the number of audio streams in the file.
fn find_stream(input: &Input) -> (Option<usize>, usize) {
    let decodable =
        |s: &ff::format::stream::Stream<'_>| ff::decoder::find(s.parameters().id()).is_some();
    let audio: Vec<_> = input
        .streams()
        .filter(|s| s.parameters().medium() == ff::media::Type::Audio)
        .collect();
    let best = input
        .streams()
        .best(ff::media::Type::Audio)
        .filter(|s| decodable(s))
        .map(|s| s.index());
    let pick = best.or_else(|| audio.iter().find(|s| decodable(s)).map(|s| s.index()));
    (
        pick.or_else(|| audio.first().map(|s| s.index())),
        audio.len(),
    )
}

impl Track {
    /// `None` when the file has no audio. `origin` is the video's first frame in seconds.
    pub fn open(source: &Source, origin: Option<f64>) -> Result<Option<Track>, Fail> {
        let mut input = source.input()?;
        let (Some(stream), tracks) = find_stream(&input) else {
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
        let blocks = first_blocks(&mut input, &mut decoder, stream);
        let origin = match origin {
            Some(o) => o,
            None => blocks
                .first()
                .and_then(|b| b.0)
                .map_or(0.0, |p| p as f64 * tb),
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
        // One timestamp tick in samples, rounded up, plus the rounding of the stamp itself.
        let stamp_slack = ((tb * f64::from(rate)).ceil() as i64 + 1).max(2);
        let grid = grid_of(&blocks, tb, origin, rate, stamp_slack);
        Ok(Some(Track {
            input,
            decoder,
            stream,
            tb,
            rate,
            origin,
            next: None,
            heard: Heard::default(),
            stamp_slack,
            grid,
            odd_block: false,
            eof: false,
            seeks: 0,
            resamplers: Vec::new(),
            info,
            other_tracks: tracks.saturating_sub(1),
        }))
    }

    /// Stereo samples at `rate` Hz from output sample `start` into `out`.
    pub fn read(&mut self, start: i64, rate: u32, out: &mut [f32]) -> Result<(), Fail> {
        // In samples of either rate.
        if !(-FAR / 1024..FAR / 1024).contains(&start) {
            out.fill(0.0);
            return Ok(());
        }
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
        self.heard.buf.clear();
        self.eof = false;
        self.odd_block = false;
        self.seeks += 1;
    }

    /// The position a block of `n` samples stamped at sample `p` has when read in order:
    /// its start on the grid, or else its end (after a seek to the start some decoders
    /// return the first block untrimmed, longer than when the file was opened).
    fn snap(&self, p: i64, n: i64) -> i64 {
        let Some(g) = self.grid else {
            return p;
        };
        let slack = self.stamp_slack;
        let on_grid = |x: i64| {
            if (x - g.first).abs() <= slack {
                return Some(g.first);
            }
            let k = ((x - g.origin) as f64 / g.step as f64).round() as i64;
            let q = g.origin + k * g.step;
            (k >= 0 && (q - x).abs() <= slack).then_some(q)
        };
        match (on_grid(p), on_grid(p + n)) {
            (Some(q), _) => q,
            (None, Some(e)) => e - n,
            (None, None) => p,
        }
    }

    /// Native stereo samples `[start, start + out.len()/2)`; silence where the file has
    /// none.
    fn read_native(&mut self, start: i64, out: &mut [f32]) -> Result<(), Fail> {
        out.fill(0.0);
        let end = start + (out.len() / 2) as i64;
        let rate = f64::from(self.rate);
        let long = (MAX_GAP * rate) as i64;
        let can_continue = self.next.is_some()
            && start >= self.heard.silent_from
            && start <= self.heard.end() + long;
        if !can_continue && !(self.eof && start >= self.heard.silent_from) {
            self.seek(start);
        }
        let mut frame = ff::frame::Audio::empty();
        let mut pkt = ff::Packet::empty();
        let mut bad = 0;
        while self.next.is_none_or(|n| n < end) && !self.eof {
            match self.decoder.receive_frame(&mut frame) {
                Ok(()) => {
                    let n = frame.samples() as i64;
                    let stamp = frame
                        .timestamp()
                        .or(frame.pts())
                        .map(|p| ((p as f64 * self.tb - self.origin) * rate).round() as i64)
                        .map(|p| p.clamp(-FAR, FAR));
                    // Blocks that follow each other stay contiguous: a timestamp within the
                    // container's resolution of where the last block ended is that place.
                    // Only a larger jump (a real gap or overlap) moves the block.
                    let pos = match (self.next, stamp) {
                        (Some(nx), Some(p)) if (p - nx).abs() <= self.stamp_slack => nx,
                        (_, Some(p)) => self.snap(p, n),
                        (Some(nx), None) => nx,
                        (None, None) => continue,
                    };
                    // A block of another size than the grid's followed by more blocks:
                    // the codec varies its block size (Vorbis does), so the grid says
                    // nothing. The last block of a file may be short.
                    if let Some(g) = self.grid {
                        if self.odd_block && self.next.is_some() {
                            self.grid = None;
                        }
                        self.odd_block = pos > g.first && n != g.step;
                    }
                    let block = stereo(&frame);
                    self.heard
                        .push(&block, pos, long, &mut Wanted { out, start });
                    self.next = Some(pos + n);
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
        place(&self.heard.buf, self.heard.start, out, start);
        // Forget what lies more than the history behind this request.
        self.heard.forget(end - (HISTORY * rate) as i64);
        Ok(())
    }
}

/// Timestamps and sizes of the first few decoded blocks, then rewinds to the start.
fn first_blocks(
    input: &mut Input,
    decoder: &mut ff::decoder::Audio,
    stream: usize,
) -> Vec<(Option<i64>, i64)> {
    const BLOCKS: usize = 12;
    let mut frame = ff::frame::Audio::empty();
    let mut pkt = ff::Packet::empty();
    let mut out = Vec::new();
    let mut ended = false;
    for _ in 0..20_000 {
        if out.len() >= BLOCKS {
            break;
        }
        if decoder.receive_frame(&mut frame).is_ok() {
            out.push((frame.timestamp().or(frame.pts()), frame.samples() as i64));
            continue;
        }
        if ended {
            break;
        }
        match pkt.read(input) {
            Ok(()) if pkt.stream() == stream => {
                let _ = decoder.send_packet(&pkt);
            }
            Ok(()) => {}
            Err(_) => {
                let _ = decoder.send_eof();
                ended = true;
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
    out
}

/// The block grid, when the blocks after the first have one size and follow each other.
fn grid_of(
    blocks: &[(Option<i64>, i64)],
    tb: f64,
    origin: f64,
    rate: u32,
    slack: i64,
) -> Option<Grid> {
    let at = |p: i64| ((p as f64 * tb - origin) * f64::from(rate)).round() as i64;
    let first = at(blocks.first()?.0?);
    let n0 = blocks.first()?.1;
    // The last block of a short file may be shorter: leave it out.
    let rest = &blocks[1..blocks.len().saturating_sub(1).max(1)];
    let step = rest.first()?.1;
    if step <= 0 || rest.len() < 2 || rest.iter().any(|b| b.1 != step) {
        return None;
    }
    let origin = first + n0;
    for (i, b) in rest.iter().enumerate() {
        let expected = origin + i as i64 * step;
        if (at(b.0?) - expected).abs() > slack {
            return None;
        }
    }
    Some(Grid {
        first,
        origin,
        step,
    })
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

/// Left and right gains of each channel of a block. With a known layout every channel
/// goes by its position: front left and right as they are, the centre and the other
/// left or right channels (sides, backs, wides, heights) at -3 dB to their side, centre
/// channels to both, LFE dropped. Without a layout the count decides, in FFmpeg's
/// default order.
fn gains(frame: &ff::frame::Audio) -> Vec<(f32, f32)> {
    use ffi::AVChannel::*;
    const K: f32 = std::f32::consts::FRAC_1_SQRT_2;
    let ch = usize::from(frame.channels());
    match ch {
        0 => return Vec::new(),
        1 => return vec![(1.0, 1.0)],
        _ => {}
    }
    // SAFETY: the frame is valid; its layout is read, not changed.
    #[allow(unsafe_code)]
    let layout = unsafe { &(*frame.as_ptr()).ch_layout };
    let known = layout.order != ffi::AVChannelOrder::AV_CHANNEL_ORDER_UNSPEC
        && layout.nb_channels as usize == ch;
    if !known {
        return (0..ch)
            .map(|c| match (ch, c) {
                (2, 0) => (1.0, 0.0),
                (2, 1) => (0.0, 1.0),
                (3 | 4, 0) => (1.0, 0.0),
                (3 | 4, 1) => (0.0, 1.0),
                (3 | 4, _) => (K, K),
                (_, 0) => (1.0, 0.0),
                (_, 1) => (0.0, 1.0),
                (_, 2) => (K, K),
                (_, 3) => (0.0, 0.0),
                (_, c) if c % 2 == 0 => (K, 0.0),
                _ => (0.0, K),
            })
            .collect();
    }
    (0..ch)
        .map(|i| {
            // SAFETY: `i` is below the layout's channel count.
            #[allow(unsafe_code)]
            let c = unsafe { ffi::av_channel_layout_channel_from_index(layout, i as u32) };
            match c {
                AV_CHAN_FRONT_LEFT | AV_CHAN_STEREO_LEFT => (1.0, 0.0),
                AV_CHAN_FRONT_RIGHT | AV_CHAN_STEREO_RIGHT => (0.0, 1.0),
                AV_CHAN_LOW_FREQUENCY | AV_CHAN_LOW_FREQUENCY_2 => (0.0, 0.0),
                AV_CHAN_FRONT_LEFT_OF_CENTER
                | AV_CHAN_BACK_LEFT
                | AV_CHAN_SIDE_LEFT
                | AV_CHAN_TOP_FRONT_LEFT
                | AV_CHAN_TOP_BACK_LEFT
                | AV_CHAN_WIDE_LEFT
                | AV_CHAN_SURROUND_DIRECT_LEFT
                | AV_CHAN_TOP_SIDE_LEFT
                | AV_CHAN_BOTTOM_FRONT_LEFT => (K, 0.0),
                AV_CHAN_FRONT_RIGHT_OF_CENTER
                | AV_CHAN_BACK_RIGHT
                | AV_CHAN_SIDE_RIGHT
                | AV_CHAN_TOP_FRONT_RIGHT
                | AV_CHAN_TOP_BACK_RIGHT
                | AV_CHAN_WIDE_RIGHT
                | AV_CHAN_SURROUND_DIRECT_RIGHT
                | AV_CHAN_TOP_SIDE_RIGHT
                | AV_CHAN_BOTTOM_FRONT_RIGHT => (0.0, K),
                _ => (K, K),
            }
        })
        .collect()
}

/// Interleaved stereo from any channel layout (see [`gains`]).
fn stereo(frame: &ff::frame::Audio) -> Vec<f32> {
    let n = frame.samples();
    let g = gains(frame);
    let mut out = vec![0.0f32; 2 * n];
    for i in 0..n {
        let (mut l, mut r) = (0.0, 0.0);
        for (c, (gl, gr)) in g.iter().enumerate() {
            if *gl == 0.0 && *gr == 0.0 {
                continue;
            }
            let v = sample(frame, c, i);
            l += v * gl;
            r += v * gr;
        }
        out[2 * i] = l;
        out[2 * i + 1] = r;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Blocks with gaps and overlaps, read as they come: the same whether a gap is kept as
    /// samples or not.
    #[test]
    fn long_gaps_sound_like_short_ones() {
        let block = |n: usize, v: f32| vec![v; 2 * n];
        let blocks = [
            (block(10, 1.0), 0),
            (block(10, 2.0), 10),
            (block(10, 3.0), 95),
            (block(10, 4.0), 100),
            (block(4, 5.0), 300),
        ];
        let read = |long: i64, at: i64, n: usize| {
            let mut out = vec![0.0; 2 * n];
            let mut heard = Heard::default();
            for (b, pos) in &blocks {
                let mut wanted = Wanted {
                    out: &mut out,
                    start: at,
                };
                heard.push(b, *pos, long, &mut wanted);
            }
            place(&heard.buf, heard.start, &mut out, at);
            (out, heard)
        };
        for at in [0, 5, 15, 40, 98, 290] {
            for n in [1, 20, 120, 400] {
                assert_eq!(read(20, at, n).0, read(i64::MAX / 2, at, n).0, "{at} {n}");
            }
        }
        let (_, heard) = read(20, 0, 1);
        assert_eq!((heard.start, heard.silent_from), (300, 110));
        assert_eq!(heard.buf.len(), 8);
    }

    /// Reading a 44.1 kHz file at 48 kHz in playback-sized pieces decodes it once: the
    /// resampler reaches a few samples back before each piece, which the history covers.
    #[test]
    fn resampled_reading_does_not_seek() {
        let ok = std::process::Command::new("ffmpeg")
            .arg("-version")
            .output()
            .is_ok_and(|o| o.status.success());
        if !ok {
            assert!(
                std::env::var("MISH_REQUIRE_FFMPEG").as_deref() != Ok("1"),
                "MISH_REQUIRE_FFMPEG=1 but ffmpeg is not on PATH"
            );
            return;
        }
        let dir = std::env::temp_dir().join("mish-media-unit");
        std::fs::create_dir_all(&dir).expect("dir");
        let f = dir.join("tone44k.m4a");
        if !f.is_file() {
            let o = std::process::Command::new("ffmpeg")
                .args(["-y", "-v", "error", "-f", "lavfi", "-i"])
                .arg("sine=f=440:r=44100:d=4")
                .args(["-c:a", "aac"])
                .arg(&f)
                .output()
                .expect("ffmpeg");
            assert!(o.status.success());
        }
        ff::init().expect("ffmpeg init");
        let mut t = Track::open(&Source::at(&f), None)
            .expect("open")
            .expect("audio");
        let mut out = vec![0.0f32; 2 * 1024];
        for i in 0..150 {
            t.read(i * 1024, 48_000, &mut out).expect("read");
        }
        assert_eq!(t.seeks, 1, "seeks while reading in order");
    }

    /// A block with a layout and one sample per channel equal to the channel number + 1.
    fn block(layout: &str) -> ff::frame::Audio {
        let c = std::ffi::CString::new(layout).expect("name");
        // SAFETY: a zeroed layout is the documented empty state; `from_string` fills it.
        #[allow(unsafe_code)]
        let mut l: ffi::AVChannelLayout = unsafe { std::mem::zeroed() };
        // SAFETY: `l` is a valid empty layout and `c` a NUL-terminated name.
        #[allow(unsafe_code)]
        let r = unsafe { ffi::av_channel_layout_from_string(&mut l, c.as_ptr()) };
        assert_eq!(r, 0, "{layout}");
        let ch = l.nb_channels as usize;
        let mut f = ff::frame::Audio::empty();
        // SAFETY: the frame is fresh; fields are set before its buffer is allocated.
        #[allow(unsafe_code)]
        unsafe {
            let p = f.as_mut_ptr();
            (*p).format = ffi::AVSampleFormat::AV_SAMPLE_FMT_FLTP as i32;
            (*p).nb_samples = 1;
            ffi::av_channel_layout_copy(&mut (*p).ch_layout, &l);
            assert_eq!(ffi::av_frame_get_buffer(p, 0), 0);
            for c in 0..ch {
                let plane = *(*p).extended_data.add(c) as *mut f32;
                *plane = (c + 1) as f32;
            }
            ffi::av_channel_layout_uninit(&mut l);
        }
        f
    }

    #[test]
    fn surround_folds_by_position() {
        const K: f32 = std::f32::consts::FRAC_1_SQRT_2;
        // 5.0 is FL FR FC BL BR: the backs go to their own side.
        let s = stereo(&block("5.0"));
        assert!((s[0] - (1.0 + 3.0 * K + 4.0 * K)).abs() < 1e-5, "{s:?}");
        assert!((s[1] - (2.0 + 3.0 * K + 5.0 * K)).abs() < 1e-5, "{s:?}");
        // 5.1 is FL FR FC LFE BL BR (or sides): LFE is dropped.
        let s = stereo(&block("5.1"));
        assert!((s[0] - (1.0 + 3.0 * K + 5.0 * K)).abs() < 1e-5, "{s:?}");
        assert!((s[1] - (2.0 + 3.0 * K + 6.0 * K)).abs() < 1e-5, "{s:?}");
        // 6.1 is FL FR FC LFE BC SL SR: the back centre goes to both sides.
        let s = stereo(&block("6.1"));
        assert!(
            (s[0] - (1.0 + 3.0 * K + 5.0 * K + 6.0 * K)).abs() < 1e-5,
            "{s:?}"
        );
        assert!(
            (s[1] - (2.0 + 3.0 * K + 5.0 * K + 7.0 * K)).abs() < 1e-5,
            "{s:?}"
        );
        let s = stereo(&block("mono"));
        assert_eq!(s, vec![1.0, 1.0]);
        let s = stereo(&block("stereo"));
        assert_eq!(s, vec![1.0, 2.0]);
    }
}
