// SPDX-License-Identifier: GPL-3.0-only
//! Video decoding: frame index, frame-accurate seeking, a small decoder pool and a frame
//! cache for stepping backwards.
//!
//! Frame `n` is the `n`-th picture in presentation order, as FFmpeg's `select=eq(n,N)`
//! counts it. Opening a movie scans its packets once to learn every presentation time and
//! keyframe, which makes frame numbers exact for variable frame rate video too.
//!
//! Seeking goes to the last keyframe at or before the wanted frame and decodes forward.
//! When the first picture after a seek is already past the target (open GOPs, B-frames
//! that the demuxer index does not describe), it seeks one keyframe further back.

use crate::canon::{self, Canonical};
use crate::hw;
use crate::source::Source;
use ff::ffi;
use ff::format::context::Input;
use ffmpeg_next as ff;
use mish_media::frame::ColorDesc;
use mish_media::proto::{FieldOrder, VideoInfo};
use std::collections::{HashMap, VecDeque};
use std::fs::File;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Decoders kept open per movie: two playheads can read without seeking each other away.
const POOL: usize = 2;
/// Decoded frames kept for all open movies together: one helper serves every file, so
/// the budget is the process's, not each movie's.
const CACHE_BYTES: usize = 1 << 30;
/// Decode forward instead of seeking when the target is at most this many frames ahead
/// and no keyframe lies in between.
const MAX_FORWARD: u64 = 600;
/// This close, decode forward over keyframes too. A seek empties the decoder, and a
/// hardware one takes longer to start again than to decode these: film that plays would
/// stop for a moment at every keyframe.
const NEAR: u64 = 8;

#[derive(Debug)]
pub struct Fail {
    pub not_found: bool,
    pub message: String,
}

impl Fail {
    pub fn new(message: impl Into<String>) -> Fail {
        Fail {
            not_found: false,
            message: message.into(),
        }
    }
}

impl From<ff::Error> for Fail {
    fn from(e: ff::Error) -> Fail {
        Fail::new(e.to_string())
    }
}

type Frame = Arc<Canonical>;

/// Least recently used frames of every movie, keyed by movie and frame number.
struct Cache {
    map: HashMap<(u32, u64), Frame>,
    order: VecDeque<(u32, u64)>,
    bytes: usize,
    budget: usize,
}

impl Cache {
    fn get(&mut self, key: (u32, u64)) -> Option<Frame> {
        let f = self.map.get(&key)?.clone();
        if let Some(i) = self.order.iter().position(|k| *k == key) {
            self.order.remove(i);
        }
        self.order.push_back(key);
        Some(f)
    }

    fn put(&mut self, key: (u32, u64), f: Frame) {
        if self.map.contains_key(&key) {
            return;
        }
        self.bytes += f.data.len();
        self.map.insert(key, f);
        self.order.push_back(key);
        while self.bytes > self.budget && self.order.len() > 1 {
            if let Some(old) = self.order.pop_front()
                && let Some(f) = self.map.remove(&old)
            {
                self.bytes -= f.data.len();
            }
        }
    }

    fn forget(&mut self, movie: u32) {
        self.order.retain(|k| k.0 != movie);
        let bytes = &mut self.bytes;
        self.map.retain(|k, f| {
            let keep = k.0 != movie;
            if !keep {
                *bytes -= f.data.len();
            }
            keep
        });
    }
}

fn cache() -> std::sync::MutexGuard<'static, Cache> {
    static CACHE: std::sync::OnceLock<std::sync::Mutex<Cache>> = std::sync::OnceLock::new();
    CACHE
        .get_or_init(|| {
            std::sync::Mutex::new(Cache {
                map: HashMap::new(),
                order: VecDeque::new(),
                bytes: 0,
                budget: CACHE_BYTES,
            })
        })
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

fn next_movie_id() -> u32 {
    static NEXT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

/// Presentation times (stream time base) and keyframes of a stream.
struct Index {
    pts: Vec<i64>,
    keys: Vec<i64>,
}

impl Index {
    fn frame_of(&self, ts: i64) -> Option<u64> {
        self.pts.binary_search(&ts).ok().map(|i| i as u64)
    }

    /// A keyframe in `(after, upto]`.
    fn key_between(&self, after: i64, upto: i64) -> bool {
        let i = self.keys.partition_point(|k| *k <= after);
        self.keys.get(i).is_some_and(|k| *k <= upto)
    }
}

struct Dec {
    input: Input,
    decoder: ff::decoder::Video,
    hw: Option<&'static str>,
    /// Timestamp of the last picture this decoder produced, if its state is usable.
    last: Option<i64>,
    used: u64,
    eof_sent: bool,
    scaler: Option<(ff::format::Pixel, u32, u32, ff::software::scaling::Context)>,
}

fn find_stream(input: &Input) -> Option<usize> {
    input
        .streams()
        .filter(|s| {
            s.parameters().medium() == ff::media::Type::Video
                && !s
                    .disposition()
                    .contains(ff::format::stream::Disposition::ATTACHED_PIC)
        })
        .max_by_key(|s| {
            // SAFETY: reading the dimensions of a valid stream's parameters.
            #[allow(unsafe_code)]
            let p = unsafe { &*s.parameters().as_ptr() };
            i64::from(p.width) * i64::from(p.height)
        })
        .map(|s| s.index())
}

/// Make the demuxer skip every stream but `keep`.
fn discard_others(input: &mut Input, keep: usize) {
    // SAFETY: the context is valid; `nb_streams` bounds the array, and `discard` is a
    // plain field the demuxer reads.
    #[allow(unsafe_code)]
    unsafe {
        let c = input.as_mut_ptr();
        for i in 0..(*c).nb_streams as usize {
            let s = *(*c).streams.add(i);
            (*s).discard = if i == keep {
                ffi::AVDiscard::AVDISCARD_DEFAULT
            } else {
                ffi::AVDiscard::AVDISCARD_ALL
            };
        }
    }
}

fn packet_discarded(p: &ff::Packet) -> bool {
    use ff::packet::Ref;
    // SAFETY: reading the flags of a valid packet.
    #[allow(unsafe_code)]
    unsafe {
        (*p.as_ptr()).flags & ffi::AV_PKT_FLAG_DISCARD != 0
    }
}

fn new_decoder(
    input: &Input,
    stream: usize,
    hardware: bool,
) -> Result<(ff::decoder::Video, Option<&'static str>), Fail> {
    let st = input
        .stream(stream)
        .ok_or_else(|| Fail::new("stream vanished"))?;
    let mut ctx = ff::codec::Context::from_parameters(st.parameters())?;
    // Frame threading with an automatic thread count (count 0).
    ctx.set_threading(ff::threading::Config::kind(ff::threading::Type::Frame));
    let hw = if hardware { hw::attach(&mut ctx) } else { None };
    // SAFETY: setting the packet time base on an unopened context.
    #[allow(unsafe_code)]
    unsafe {
        (*ctx.as_mut_ptr()).pkt_timebase = st.time_base().into();
    }
    let dec = ctx.decoder().video()?;
    Ok((dec, hw.map(|(n, _)| n)))
}

fn rotation_of(input: &Input, stream: usize) -> u16 {
    let Some(st) = input.stream(stream) else {
        return 0;
    };
    for sd in st.side_data() {
        if sd.kind() == ff::codec::packet::side_data::Type::DisplayMatrix && sd.data().len() >= 36 {
            let m: Vec<i32> = sd
                .data()
                .chunks_exact(4)
                .take(9)
                .map(|b| i32::from_ne_bytes([b[0], b[1], b[2], b[3]]))
                .collect();
            // SAFETY: `m` holds the nine values of a display matrix.
            #[allow(unsafe_code)]
            let ccw = unsafe { ffi::av_display_rotation_get(m.as_ptr()) };
            if ccw.is_finite() {
                let cw = (-ccw.round() as i64).rem_euclid(360);
                return (((cw + 45) / 90 * 90) % 360) as u16;
            }
        }
    }
    0
}

fn reduce(n: i64, d: i64) -> [u32; 2] {
    fn gcd(a: i64, b: i64) -> i64 {
        if b == 0 { a.abs() } else { gcd(b, a % b) }
    }
    let g = gcd(n, d).max(1);
    let (n, d) = (n / g, d / g);
    if n <= 0 || d <= 0 || n > u32::MAX as i64 || d > u32::MAX as i64 {
        [0, 0]
    } else {
        [n as u32, d as u32]
    }
}

/// The closest fraction to `x` with a denominator up to `max_den` (continued fractions).
fn approx_fraction(x: f64, max_den: u64) -> [u32; 2] {
    if !x.is_finite() || x <= 0.0 {
        return [0, 0];
    }
    let (mut h0, mut h1, mut k0, mut k1) = (0u64, 1u64, 1u64, 0u64);
    let mut v = x;
    for _ in 0..64 {
        let a = v.floor();
        if a > u32::MAX as f64 {
            break;
        }
        let a = a as u64;
        let (h2, k2) = (a * h1 + h0, a * k1 + k0);
        if k2 > max_den || h2 > u64::from(u32::MAX) {
            break;
        }
        (h0, h1, k0, k1) = (h1, h2, k1, k2);
        let frac = v - a as f64;
        if frac < 1e-12 {
            break;
        }
        v = 1.0 / frac;
    }
    if k1 == 0 {
        [0, 0]
    } else {
        [h1 as u32, k1 as u32]
    }
}

/// Nominal rate and variable-rate times from sorted presentation times.
///
/// The container's own rate is used when it agrees with the measured one as closely as
/// the timestamps can tell (a tick at either end of the span); otherwise the measured
/// average rate is used, so constant-rate frames placed at `n / rate` never drift from
/// their timestamps (and from the sound).
fn timing(pts: &[i64], tb: ff::Rational, guess: ff::Rational) -> ([u32; 2], Option<Vec<f64>>) {
    let tbf = f64::from(tb);
    let guess_rate = (guess.numerator() > 0 && guess.denominator() > 0)
        .then(|| reduce(i64::from(guess.numerator()), i64::from(guess.denominator())))
        .filter(|g| g[0] > 0);
    if pts.len() < 2 {
        return (guess_rate.unwrap_or([30, 1]), None);
    }
    let span = (pts[pts.len() - 1] - pts[0]) as f64;
    let steps = (pts.len() - 1) as f64;
    let avg = span / steps;
    let constant = pts
        .windows(2)
        .all(|w| ((w[1] - w[0]) as f64 - avg).abs() <= 1.0f64.max(avg * 0.005));
    let measured = 1.0 / (avg * tbf);
    let slack = 2.0 / span.max(1.0) + 1e-9;
    let rate = match guess_rate {
        Some(g) if (f64::from(g[0]) / f64::from(g[1]) / measured - 1.0).abs() <= slack => g,
        _ => {
            // The exact average: (frames - 1) steps over the span.
            let exact = reduce(
                (pts.len() as i64 - 1) * i64::from(tb.denominator()),
                pts[pts.len() - 1].wrapping_sub(pts[0]) * i64::from(tb.numerator()),
            );
            if exact[0] > 0 {
                exact
            } else {
                approx_fraction(measured, 1_000_000)
            }
        }
    };
    let rate = if rate[0] == 0 { [30, 1] } else { rate };
    // "29.97" written as 2997/100, "23.976" as 23976/1000: rounded ways of writing the NTSC
    // rates n x 1000/1001, one part in a million away. Taken as written, frame n of a
    // 29.97 composition lands a hair before frame n of the footage and shows frame n - 1.
    const NTSC: [u32; 6] = [24_000, 30_000, 48_000, 60_000, 120_000, 240_000];
    let r = f64::from(rate[0]) / f64::from(rate[1]);
    let rate = NTSC
        .iter()
        .map(|n| [*n, 1001])
        .find(|c| (f64::from(c[0]) / 1001.0 / r - 1.0).abs() <= 2e-6)
        .unwrap_or(rate);
    if constant {
        (rate, None)
    } else {
        let t0 = pts[0];
        (
            rate,
            Some(pts.iter().map(|p| (p - t0) as f64 * tbf).collect()),
        )
    }
}

pub struct Movie {
    /// Key of this movie's frames in the shared cache.
    id: u32,
    source: Source,
    stream: usize,
    hardware: bool,
    index: Index,
    decs: Vec<Dec>,
    clock: u64,
    last_request: Option<u64>,
    /// A picture really came from the hardware decoder.
    hw_used: bool,
    pub info: VideoInfo,
    /// Presentation time of frame 0 in seconds of the container clock.
    pub origin: f64,
}

impl Movie {
    /// `None` when the file has no video stream.
    pub fn open(source: &Source, hardware: bool) -> Result<Option<Movie>, Fail> {
        let mut input = source.input()?;
        let Some(stream) = find_stream(&input) else {
            return Ok(None);
        };
        let st = input.stream(stream).ok_or_else(|| Fail::new("no stream"))?;
        let tb = st.time_base();
        let guess = st.avg_frame_rate();
        let rguess = st.rate();
        let codec = st.parameters().id();
        // SAFETY: reading plain fields of valid codec parameters.
        #[allow(unsafe_code)]
        let (width, height, sar, field_order) = unsafe {
            let p = &*st.parameters().as_ptr();
            (p.width, p.height, p.sample_aspect_ratio, p.field_order)
        };
        let rotation = rotation_of(&input, stream);
        discard_others(&mut input, stream);
        let container = input.format().name().to_owned();
        let (mut pts, mut keys) = match index_from_demuxer(&mut input, stream, codec) {
            Some(ix) => ix,
            None => scan_packets(&mut input, stream)?,
        };
        if pts.is_empty() {
            return Err(Fail::new("the video stream has no pictures"));
        }
        // Phones put a second, smaller picture behind the photo. The file is the first.
        let picture = container.ends_with("_pipe") || container == "image2";
        if picture {
            pts.truncate(1);
            keys.retain(|k| *k <= pts[0]);
        }
        let guess = if guess.numerator() > 0 { guess } else { rguess };
        let info = VideoInfo {
            codec: codec_name(codec),
            width: width.max(0) as u32,
            height: height.max(0) as u32,
            sample_aspect: if sar.num > 0 && sar.den > 0 {
                [sar.num as u32, sar.den as u32]
            } else {
                [1, 1]
            },
            frames: 0,
            rate: [0, 0],
            times: None,
            still: false,
            pix_fmt: String::new(),
            bits: 8,
            alpha: false,
            color: ColorDesc::default(),
            field_order: match field_order {
                ffi::AVFieldOrder::AV_FIELD_PROGRESSIVE => FieldOrder::Progressive,
                ffi::AVFieldOrder::AV_FIELD_TT | ffi::AVFieldOrder::AV_FIELD_TB => {
                    FieldOrder::TopFirst
                }
                ffi::AVFieldOrder::AV_FIELD_BB | ffi::AVFieldOrder::AV_FIELD_BT => {
                    FieldOrder::BottomFirst
                }
                _ => FieldOrder::Unknown,
            },
            rotation,
            hardware: None,
        };
        let first_pts = pts[0];
        let mut m = Movie {
            id: next_movie_id(),
            source: source.clone(),
            stream,
            hardware,
            index: Index {
                pts: std::mem::take(&mut pts),
                keys: std::mem::take(&mut keys),
            },
            decs: Vec::new(),
            clock: 0,
            last_request: None,
            hw_used: false,
            info,
            origin: 0.0,
        };
        // Pictures before the first one the decoder can produce do not exist for anyone:
        // a recording cut in the middle of a group of pictures, or leading pictures of an
        // open-GOP keyframe that the decoder drops. Frame 0 is the first real picture.
        let first = m.first_decodable()?;
        if first > first_pts {
            m.index.pts.retain(|p| *p >= first);
            m.index.keys.retain(|k| *k >= first);
            if m.index.pts.first() != Some(&first) {
                m.index.pts.insert(0, first);
            }
        }
        let (rate, times) = timing(&m.index.pts, tb, guess);
        let still = m.index.pts.len() == 1 && (picture || container == "gif");
        m.origin = m.index.pts[0] as f64 * f64::from(tb);
        m.info.frames = m.index.pts.len() as u64;
        m.info.rate = if still { [0, 0] } else { rate };
        m.info.times = if still { None } else { times };
        m.info.still = still;
        // Decode the first picture: proves the file decodes and tells its real format.
        let first = m.frame(0)?;
        m.info.pix_fmt = first.desc.pix_fmt.clone();
        m.info.bits = first.desc.bits;
        m.info.alpha = first.desc.alpha;
        m.info.color = first.desc.color;
        // Report the device only when it decoded: FFmpeg falls back to software by
        // itself when the device cannot start.
        m.info.hardware = if m.hw_used && m.hardware {
            m.decs.first().and_then(|d| d.hw).map(str::to_owned)
        } else {
            None
        };
        Ok(Some(m))
    }

    // TODO(TopNots): opening a still decodes it six times: every input that is opened looks
    // into its streams, here it is decoded for its time, then for its format, and its sound is
    // looked for. 20 000 × 10 000 pixels of PNG take 10 s instead of 3.
    /// Timestamp of the first picture decoding from the start produces. Falls back to
    /// software decoding if the hardware decoder produces nothing.
    fn first_decodable(&mut self) -> Result<i64, Fail> {
        for _ in 0..2 {
            let mut d = self.new_dec()?;
            d.used = self.clock;
            self.decs.push(d);
            let di = self.decs.len() - 1;
            let mut pic = ff::frame::Video::empty();
            let mut found = None;
            while self.next_picture(di, &mut pic).unwrap_or(false) {
                if let Some(ts) = pic.timestamp().or(pic.pts()) {
                    found = Some(ts);
                    break;
                }
            }
            // The decoder's position is past the first picture now: start over later.
            self.decs.clear();
            match found {
                Some(ts) => return Ok(ts),
                None if self.hardware => self.hardware = false,
                None => break,
            }
        }
        Err(Fail::new(format!(
            "no picture of {} can be decoded",
            self.source.path().display()
        )))
    }

    fn new_dec(&mut self) -> Result<Dec, Fail> {
        let mut input = self.source.input()?;
        discard_others(&mut input, self.stream);
        let (decoder, hw) = new_decoder(&input, self.stream, self.hardware)?;
        Ok(Dec {
            input,
            decoder,
            hw,
            last: None,
            used: 0,
            eof_sent: false,
            scaler: None,
        })
    }

    pub fn frame(&mut self, n: u64) -> Result<Frame, Fail> {
        if n >= self.index.pts.len() as u64 {
            return Err(Fail::new(format!(
                "frame {n} is past the last frame {}",
                self.index.pts.len() - 1
            )));
        }
        match self.frame_once(n) {
            // A hardware decoder can fail at any frame (surface pool, download, driver):
            // this movie goes on in software.
            Err(e) if self.hardware => {
                eprintln!(
                    "media helper: hardware decoding of {} failed ({}), using software",
                    self.source.path().display(),
                    e.message
                );
                self.hardware = false;
                self.decs.clear();
                self.frame_once(n).map_err(|_| e)
            }
            r => r,
        }
    }

    fn frame_once(&mut self, n: u64) -> Result<Frame, Fail> {
        #[cfg(debug_assertions)]
        if self.hardware
            && let Some(from) = std::env::var("MISH_MEDIA_HELPER_HW_FAIL_FROM")
                .ok()
                .and_then(|v| v.parse::<u64>().ok())
            && n >= from
        {
            // Test hook: a hardware decoder that stops working in the middle of a file.
            return Err(Fail::new("hardware decoder failed (test hook)"));
        }
        let backward = self.last_request.is_some_and(|r| n < r);
        self.last_request = Some(n);
        if let Some(f) = cache().get((self.id, n)) {
            return Ok(f);
        }
        let target = self.index.pts[n as usize];
        self.clock += 1;
        // A decoder that reaches the target by decoding forward, without a keyframe in
        // between or from close by, saves a seek.
        let reach = self.decs.iter().position(|d| {
            d.last.is_some_and(|l| {
                let far = if self.index.key_between(l, target) {
                    NEAR
                } else {
                    MAX_FORWARD
                };
                l < target && self.index.frame_of(l).is_some_and(|i| n - i <= far)
            })
        });
        let (di, seek) = match reach {
            Some(i) => (i, false),
            None if self.decs.len() < POOL => {
                let d = self.new_dec()?;
                self.decs.push(d);
                (self.decs.len() - 1, true)
            }
            None => {
                let i = (0..self.decs.len())
                    .min_by_key(|i| self.decs[*i].used)
                    .unwrap_or(0);
                (i, true)
            }
        };
        self.decs[di].used = self.clock;
        let f = if seek {
            self.seek_decode(di, n, target, backward)?
        } else {
            match self.decode_to(di, target, false)? {
                Step::Found(f) => f,
                Step::Overshot | Step::Ended => self.seek_decode(di, n, target, backward)?,
            }
        };
        cache().put((self.id, n), f.clone());
        Ok(f)
    }

    fn seek_decode(&mut self, di: usize, n: u64, target: i64, keep: bool) -> Result<Frame, Fail> {
        let k = self.index.keys.partition_point(|k| *k <= target);
        // The last keyframes at or before the target, then the start of the file.
        let mut tries: Vec<Option<i64>> = (0..k)
            .rev()
            .take(5)
            .map(|i| Some(self.index.keys[i]))
            .collect();
        tries.push(None);
        for ts in tries {
            let ok = match ts {
                Some(ts) => {
                    let d = &mut self.decs[di];
                    // SAFETY: valid context and stream index; seeks to the last position
                    // at or before `ts`, in the stream's own time base.
                    #[allow(unsafe_code)]
                    let r = unsafe {
                        ffi::avformat_seek_file(
                            d.input.as_mut_ptr(),
                            self.stream as i32,
                            i64::MIN,
                            ts,
                            ts,
                            0,
                        )
                    };
                    r >= 0
                }
                None => false,
            };
            if ok {
                let d = &mut self.decs[di];
                d.decoder.flush();
                d.eof_sent = false;
            } else {
                // No seek, or the demuxer cannot seek: read again from the start.
                self.decs[di] = self.new_dec()?;
                self.decs[di].used = self.clock;
            }
            self.decs[di].last = None;
            match self.decode_to(di, target, keep)? {
                Step::Found(f) => return Ok(f),
                Step::Overshot => {}
                Step::Ended if ts.is_none() => break,
                Step::Ended => {}
            }
        }
        Err(Fail::new(format!(
            "frame {n} could not be decoded from {}",
            self.source.path().display()
        )))
    }

    /// The next decoded picture of decoder `di`; `false` at the end of the stream.
    fn next_picture(&mut self, di: usize, out: &mut ff::frame::Video) -> Result<bool, Fail> {
        let stream = self.stream;
        let d = &mut self.decs[di];
        let mut pkt = ff::Packet::empty();
        let mut bad = 0u32;
        loop {
            match d.decoder.receive_frame(out) {
                Ok(()) => return Ok(true),
                Err(ff::Error::Eof) => return Ok(false),
                Err(_) if d.eof_sent => {
                    bad += 1;
                    if bad > 64 {
                        return Ok(false);
                    }
                    continue;
                }
                // EAGAIN (needs input) or a broken picture: feed more.
                Err(_) => {}
            }
            match pkt.read(&mut d.input) {
                Ok(()) => {
                    if pkt.stream() == stream && d.decoder.send_packet(&pkt).is_err() {
                        bad += 1;
                    }
                }
                Err(ff::Error::Eof) => {
                    let _ = d.decoder.send_eof();
                    d.eof_sent = true;
                }
                Err(_) => bad += 1,
            }
            if bad > 256 {
                return Err(Fail::new("too many broken packets"));
            }
        }
    }

    /// Decodes forward until the picture shown at `target`.
    fn decode_to(&mut self, di: usize, target: i64, keep: bool) -> Result<Step, Fail> {
        let mut cur = ff::frame::Video::empty();
        let mut prev: Option<ff::frame::Video> = None;
        loop {
            if !self.next_picture(di, &mut cur)? {
                self.decs[di].last = None;
                return Ok(match prev {
                    Some(p) => Step::Found(self.finish(di, &p)?),
                    None => Step::Ended,
                });
            }
            let Some(ts) = cur.timestamp().or(cur.pts()) else {
                continue;
            };
            self.decs[di].last = Some(ts);
            if ts == target {
                return Ok(Step::Found(self.finish(di, &cur)?));
            }
            if ts > target {
                // The previous picture covers the target, unless this is the first
                // picture after a seek.
                let Some(p) = prev else {
                    return Ok(Step::Overshot);
                };
                if let Some(i) = self.index.frame_of(ts) {
                    let c = self.finish(di, &cur)?;
                    cache().put((self.id, i), c);
                }
                return Ok(Step::Found(self.finish(di, &p)?));
            }
            if keep && let Some(i) = self.index.frame_of(ts) {
                let c = self.finish(di, &cur)?;
                cache().put((self.id, i), c);
            }
            prev = Some(std::mem::replace(&mut cur, ff::frame::Video::empty()));
        }
    }

    /// Downloads (hardware) and canonicalizes a decoded picture.
    fn finish(&mut self, di: usize, f: &ff::frame::Video) -> Result<Frame, Fail> {
        let on_device = hw::is_hw_frame(f);
        self.hw_used |= on_device;
        let d = &mut self.decs[di];
        let sw;
        let src = if on_device {
            sw = hw::download(f).map_err(Fail::new)?;
            &sw
        } else {
            f
        };
        let mut c = canon::canonicalize(src, &mut d.scaler).map_err(Fail::new)?;
        let ts = f.timestamp().or(f.pts()).unwrap_or(0);
        let tb = f64::from(
            d.input
                .stream(self.stream)
                .map_or(ff::Rational(1, 1), |s| s.time_base()),
        );
        c.desc.index = self.index.frame_of(ts).unwrap_or(0);
        c.desc.time = (ts - self.index.pts[0]) as f64 * tb;
        Ok(Arc::new(c))
    }
}

impl Drop for Movie {
    fn drop(&mut self) {
        cache().forget(self.id);
    }
}

impl Drop for Sequence {
    fn drop(&mut self) {
        cache().forget(self.id);
    }
}

/// Every presentation time and keyframe, from reading every packet once.
fn scan_packets(input: &mut Input, stream: usize) -> Result<(Vec<i64>, Vec<i64>), Fail> {
    let mut pts = Vec::new();
    let mut keys = Vec::new();
    let mut pkt = ff::Packet::empty();
    loop {
        match pkt.read(input) {
            Ok(()) => {}
            Err(ff::Error::Eof) => break,
            Err(e) => return Err(Fail::new(format!("reading packets: {e}"))),
        }
        if pkt.stream() != stream || packet_discarded(&pkt) {
            continue;
        }
        let Some(ts) = pkt.pts().or(pkt.dts()) else {
            continue;
        };
        pts.push(ts);
        if pkt.is_key() {
            keys.push(ts);
        }
    }
    pts.sort_unstable();
    pts.dedup();
    keys.sort_unstable();
    keys.dedup();
    Ok((pts, keys))
}

/// Presentation times from the container's own index, without reading the pictures.
///
/// Only for QuickTime and MP4 files whose codec has no reordering (ProRes, DNxHR, MJPEG,
/// PNG and other intra-only codecs): their index lists every picture with its time, and
/// these are the files that run to hundreds of gigabytes, where reading every packet
/// would take minutes. The first packets are read to confirm the index agrees with them;
/// any doubt falls back to reading every packet.
fn index_from_demuxer(
    input: &mut Input,
    stream: usize,
    codec: ff::codec::Id,
) -> Option<(Vec<i64>, Vec<i64>)> {
    if !input.format().name().contains("mov") {
        return None;
    }
    // SAFETY: the descriptor table is static; a null result is handled.
    #[allow(unsafe_code)]
    let intra = unsafe {
        let d = ffi::avcodec_descriptor_get(codec.into());
        !d.is_null() && (*d).props & ffi::AV_CODEC_PROP_INTRA_ONLY != 0
    };
    if !intra {
        return None;
    }
    let mut pts = Vec::new();
    // SAFETY: the stream index is valid; entries are read within the reported count.
    #[allow(unsafe_code)]
    unsafe {
        let c = input.as_mut_ptr();
        let st = *(*c).streams.add(stream);
        let n = ffi::avformat_index_get_entries_count(st);
        for i in 0..n {
            let e = ffi::avformat_index_get_entry(st, i);
            if e.is_null() {
                return None;
            }
            if (*e).flags() as i32 & ffi::AVINDEX_DISCARD_FRAME != 0 {
                continue;
            }
            pts.push((*e).timestamp);
        }
    }
    if pts.len() < 2 {
        return None;
    }
    pts.sort_unstable();
    pts.dedup();
    // The first packets must sit where the index says.
    let mut pkt = ff::Packet::empty();
    let mut seen = Vec::new();
    while seen.len() < 16.min(pts.len()) {
        match pkt.read(input) {
            Ok(()) if pkt.stream() == stream && !packet_discarded(&pkt) => {
                seen.push(pkt.pts().or(pkt.dts())?);
            }
            Ok(()) => {}
            Err(_) => break,
        }
    }
    // SAFETY: valid context; back to the start for whoever reads next.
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
    seen.sort_unstable();
    if seen.is_empty() || seen[..] != pts[..seen.len()] {
        return None;
    }
    let keys = pts.clone();
    Some((pts, keys))
}

enum Step {
    Found(Frame),
    /// The first picture after a seek was already past the target.
    Overshot,
    Ended,
}

pub fn codec_name(id: ff::codec::Id) -> String {
    // SAFETY: avcodec_get_name returns a static string for any id.
    #[allow(unsafe_code)]
    unsafe {
        let p = ffi::avcodec_get_name(id.into());
        if p.is_null() {
            return String::new();
        }
        std::ffi::CStr::from_ptr(p).to_string_lossy().into_owned()
    }
}

/// Decodes the single picture of an image file.
pub fn decode_image(source: &Source) -> Result<Frame, Fail> {
    let mut input = source.input()?;
    let stream = find_stream(&input).ok_or_else(|| Fail::new("no picture in file"))?;
    let (mut dec, _) = new_decoder(&input, stream, false)?;
    let mut pkt = ff::Packet::empty();
    let mut frame = ff::frame::Video::empty();
    let mut scaler = None;
    let mut sent_eof = false;
    loop {
        match dec.receive_frame(&mut frame) {
            Ok(()) => {
                let c = canon::canonicalize(&frame, &mut scaler).map_err(Fail::new)?;
                return Ok(Arc::new(c));
            }
            Err(ff::Error::Eof) => return Err(Fail::new("image did not decode")),
            Err(_) if sent_eof => return Err(Fail::new("image did not decode")),
            Err(_) => {}
        }
        match pkt.read(&mut input) {
            Ok(()) if pkt.stream() == stream => {
                let _ = dec.send_packet(&pkt);
            }
            Ok(()) => {}
            Err(_) => {
                let _ = dec.send_eof();
                sent_eof = true;
            }
        }
    }
}

/// An image sequence: one file per frame, handed over with the request for it.
pub struct Sequence {
    first_path: PathBuf,
    first: u32,
    id: u32,
    pub info: VideoInfo,
}

impl Sequence {
    pub fn open(path: &Path, range: [u32; 2], file: Option<File>) -> Result<Sequence, Fail> {
        let [a, b] = range;
        if a > b {
            return Err(Fail::new("sequence range is reversed"));
        }
        let p0 = mish_media::source::sequence_frame_path(path, a)
            .ok_or_else(|| Fail::new("sequence file names have no frame number"))?;
        let f0 = decode_image(&Source::new(&p0, file)?)?;
        let mut info = still_info(&f0, "image");
        info.still = false;
        info.frames = u64::from(b - a) + 1;
        info.rate = [30, 1];
        let id = next_movie_id();
        cache().put((id, 0), f0);
        Ok(Sequence {
            first_path: path.to_owned(),
            first: a,
            id,
            info,
        })
    }

    pub fn frame(&mut self, n: u64, file: Option<File>) -> Result<Frame, Fail> {
        if n >= self.info.frames {
            return Err(Fail::new(format!("frame {n} is past the sequence end")));
        }
        if let Some(f) = cache().get((self.id, n)) {
            return Ok(f);
        }
        let num = self.first + n as u32;
        let p = mish_media::source::sequence_frame_path(&self.first_path, num)
            .ok_or_else(|| Fail::new("bad sequence path"))?;
        let mut f = decode_image(&Source::new(&p, file)?)?;
        if let Some(c) = Arc::get_mut(&mut f) {
            c.desc.index = n;
        }
        cache().put((self.id, n), f.clone());
        Ok(f)
    }
}

pub fn still_info(f: &Canonical, codec: &str) -> VideoInfo {
    VideoInfo {
        codec: codec.to_owned(),
        width: f.desc.width,
        height: f.desc.height,
        sample_aspect: [1, 1],
        frames: 1,
        rate: [0, 0],
        times: None,
        still: true,
        pix_fmt: f.desc.pix_fmt.clone(),
        bits: f.desc.bits,
        alpha: f.desc.alpha,
        color: f.desc.color,
        field_order: FieldOrder::Progressive,
        rotation: 0,
        hardware: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rates_from_timestamps() {
        // 29.97 in a millisecond time base: steps of 33 and 34.
        let pts: Vec<i64> = (0..300)
            .map(|i| (f64::from(i) * 1001.0 / 30.0).round() as i64)
            .collect();
        let (rate, times) = timing(&pts, ff::Rational(1, 1000), ff::Rational(30000, 1001));
        assert_eq!(rate, [30000, 1001]);
        assert!(times.is_none());
        // Exact 25 fps in 1/12800.
        let pts: Vec<i64> = (0..10).map(|i| i * 512).collect();
        assert_eq!(
            timing(&pts, ff::Rational(1, 12800), ff::Rational(0, 1)).0,
            [25, 1]
        );
        // Variable: gaps.
        let pts = [0, 512, 1024, 2048, 2560];
        let (_, times) = timing(&pts, ff::Rational(1, 12800), ff::Rational(25, 1));
        assert_eq!(times.unwrap()[3], 0.16);
    }

    /// Film that plays is read by one decoder from end to end, keyframes or not, and shows
    /// what a decoder that seeks for every frame shows.
    #[test]
    fn playing_over_keyframes_does_not_seek() {
        let clip = std::env::current_exe()
            .unwrap()
            .with_file_name("keyframes.mp4");
        let made = std::process::Command::new("ffmpeg")
            .args(["-y", "-v", "error", "-f", "lavfi", "-i"])
            .arg("testsrc2=s=160x120:r=25:d=2")
            .args(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-g", "10"])
            .arg(&clip)
            .status();
        if !made.is_ok_and(|s| s.success()) {
            assert!(
                std::env::var("MISH_REQUIRE_FFMPEG").as_deref() != Ok("1"),
                "ffmpeg is missing"
            );
            return;
        }
        let clip = Source::at(&clip);
        let open = || Movie::open(&clip, false).unwrap().expect("a movie");
        let (mut plays, mut jumps) = (open(), open());
        assert!(plays.index.keys.len() >= 5, "{:?}", plays.index.keys);
        let played: Vec<Frame> = (0..50).map(|n| plays.frame(n).unwrap()).collect();
        assert_eq!(plays.decs.len(), 1, "a second decoder was started");
        for n in (0..50).rev() {
            let f = jumps.frame(n).unwrap();
            assert_eq!(f.desc.index, n);
            assert!(f.data == played[n as usize].data, "frame {n}");
        }
        // Skipping frames, as a viewer that is late does, is still playing.
        let mut skips = open();
        for n in (0..50).step_by(NEAR as usize) {
            assert!(skips.frame(n).unwrap().data == played[n as usize].data);
        }
        assert_eq!(skips.decs.len(), 1, "a second decoder was started");
    }

    fn rate(r: [u32; 2]) -> f64 {
        f64::from(r[0]) / f64::from(r[1])
    }

    /// Frames at `fps`, stamped in `tb_den` ticks per second, rounded like a muxer does.
    fn stamps(fps: f64, tb_den: i64, frames: usize) -> Vec<i64> {
        (0..frames)
            .map(|i| (i as f64 / fps * tb_den as f64).round() as i64)
            .collect()
    }

    #[test]
    fn the_container_rate_is_used_only_when_the_stamps_agree() {
        let ntsc = ff::Rational(60_000, 1001);
        // Exact 59.94 in a 1/60000 time base: the container's rate.
        let pts: Vec<i64> = (0..36_000).map(|i| i * 1001).collect();
        assert_eq!(
            timing(&pts, ff::Rational(1, 60_000), ntsc).0,
            [60_000, 1001]
        );
        // Really 59.97 while the container says 59.94: ten minutes of frames would drift
        // 0.3 s from their timestamps. The measured rate wins.
        let pts = stamps(59.97, 90_000, 36_000);
        let (r, times) = timing(&pts, ff::Rational(1, 90_000), ntsc);
        assert!(times.is_none());
        assert!((rate(r) - 59.97).abs() < 1e-4, "{r:?}");
        let last = (pts.len() - 1) as f64;
        let drift = last / rate(r) - pts[pts.len() - 1] as f64 / 90_000.0;
        assert!(drift.abs() < 1.0 / 90_000.0, "drift {drift} s");
    }

    /// "29.97" written as 2997/100 (as `ffmpeg -r 29.97` does) is the NTSC rate
    /// 30000/1001: the two differ by one part in a million, which no file's timestamps
    /// can show over minutes. Taking it as written put frame 12 of a 29.97 composition
    /// on frame 11 of the footage.
    #[test]
    fn rates_written_rounded_are_the_ntsc_rate() {
        let pts: Vec<i64> = (0..90).map(|i| i * 400).collect();
        let (r, times) = timing(&pts, ff::Rational(1, 11_988), ff::Rational(2997, 100));
        assert!(times.is_none());
        assert_eq!(r, [30_000, 1001]);
        let pts: Vec<i64> = (0..36_000).map(|i| i * 100).collect();
        let (r, _) = timing(&pts, ff::Rational(1, 2997), ff::Rational(2997, 100));
        assert_eq!(r, [30_000, 1001]);
        // 23.976 and 59.94 likewise.
        let pts: Vec<i64> = (0..240).map(|i| i * 1000).collect();
        let (r, _) = timing(&pts, ff::Rational(1, 23_976), ff::Rational(23_976, 1000));
        assert_eq!(r, [24_000, 1001]);
        // A real 29.97 next to 30 is not snapped to anything.
        let pts: Vec<i64> = (0..300).map(|i| i * 3000).collect();
        let (r, _) = timing(&pts, ff::Rational(1, 90_000), ff::Rational(30, 1));
        assert_eq!(r, [30, 1]);
    }

    #[test]
    fn millisecond_stamps_give_the_true_rate() {
        // 29.97 fps in Matroska: steps of 33 and 34 ms. Rounding the mean step made this
        // 30.30 fps.
        let pts = stamps(30_000.0 / 1001.0, 1000, 18_000);
        let (r, times) = timing(&pts, ff::Rational(1, 1000), ff::Rational(0, 1));
        assert!(times.is_none());
        assert!((rate(r) - 29.97).abs() < 1e-3, "{r:?} = {}", rate(r));
        // With the container's 30000/1001 the stamps agree to the millisecond.
        let (r, _) = timing(&pts, ff::Rational(1, 1000), ff::Rational(30_000, 1001));
        assert_eq!(r, [30_000, 1001]);
    }

    #[test]
    fn fractions_are_found() {
        assert_eq!(
            approx_fraction(30_000.0 / 1001.0, 1_000_000),
            [30_000, 1001]
        );
        assert_eq!(approx_fraction(25.0, 1_000_000), [25, 1]);
        assert_eq!(approx_fraction(f64::NAN, 10), [0, 0]);
    }
}
