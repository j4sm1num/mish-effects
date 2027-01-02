// SPDX-License-Identifier: GPL-3.0-only
//! Writing movies.
//!
//! Frames arrive as 16-bit RGBA with straight alpha in BT.709 / sRGB encoding and are
//! converted to the encoder's Y'CbCr format with the BT.709 matrix, limited range, as
//! delivery formats expect; the stream is tagged accordingly. Formats of pictures (GIF, APNG,
//! WebP) keep red, green and blue as they are.
//! H.264, HEVC and AV1 try the system's hardware encoders first (ADR 009). Which encoders there
//! are is in `formats` (ADR 056).

pub mod formats;
mod join;
mod palette;
mod surface;

use crate::scale::{Scaler, threads};
use crate::video::Fail;
use ff::ffi;
use ff::format::Pixel;
use ffmpeg_next as ff;
use mish_media::planar::Planar;
use mish_media::proto::{AudioCodec, AudioEncode, EncodeSettings, VideoCodec, VideoEncode};
use palette::Palette;
use std::path::Path;
use surface::Surface;

/// From the pictures that arrive to those of the encoder.
enum Made {
    Scaled(Scaler),
    /// 8 bits, rounded; blue before red or after it.
    Eight {
        blue_first: bool,
    },
    Indexed(Box<Palette>),
}

/// Moments of a GIF are hundredths of a second, and browsers show a picture that lasts one of
/// them for ten.
const GIF_SHORTEST: i64 = 2;

struct VEnc {
    enc: ff::codec::encoder::video::Encoder,
    stream: usize,
    tb: ff::Rational,
    made: Made,
    src: ff::frame::Video,
    dst: ff::frame::Video,
    surface: Option<Surface>,
    /// Frames so far, and how long one lasts for the encoder.
    count: i64,
    lasts: f64,
    /// When the last one that was written began.
    last: Option<i64>,
    width: u32,
    height: u32,
    /// The picture at which it fails, see [`failing_card`].
    #[cfg(debug_assertions)]
    fails_at: Option<i64>,
}

/// The encoder is to blame.
fn broke(e: impl Into<Fail>) -> Fail {
    Fail {
        encoder: true,
        ..e.into()
    }
}

impl VEnc {
    /// An encoder may keep a reference to the last frame instead of copying it (Intel QSV does
    /// for some sizes) and read it later: give it a buffer of its own.
    fn own_buffer(&mut self) -> Result<(), Fail> {
        // SAFETY: `dst` is a valid frame with allocated buffers.
        #[allow(unsafe_code)]
        let r = unsafe { ffi::av_frame_make_writable(self.dst.as_mut_ptr()) };
        if r < 0 {
            return Err(Fail::new("could not get a writable frame for the encoder"));
        }
        Ok(())
    }

    /// When the next frame begins, or nothing if the one before would be too short.
    fn moment(&mut self) -> Option<i64> {
        let at = (self.count as f64 * self.lasts).round() as i64;
        self.count += 1;
        let short = matches!(self.made, Made::Indexed(_))
            && self.last.is_some_and(|last| at - last < GIF_SHORTEST);
        if short {
            return None;
        }
        self.last = Some(at);
        Some(at)
    }

    fn send(&mut self, at: i64, out: &mut ff::format::context::Output) -> Result<(), Fail> {
        #[cfg(debug_assertions)]
        if self.fails_at == Some(self.count) {
            return Err(broke(Fail::new("the encoder failed (test hook)")));
        }
        self.dst.set_pts(Some(at));
        match &self.surface {
            Some(s) => {
                let there = s.upload(&self.dst).map_err(broke)?;
                self.enc.send_frame(&there).map_err(broke)?;
            }
            None => self.enc.send_frame(&self.dst).map_err(broke)?,
        }
        drain_video(out, self)
    }
}

struct AEnc {
    enc: ff::codec::encoder::audio::Encoder,
    stream: usize,
    tb: ff::Rational,
    planar: bool,
    bits: u8,
    frame_size: usize,
    /// Interleaved stereo waiting for a full encoder frame.
    fifo: Vec<f32>,
    next_pts: i64,
    rate: u32,
}

pub struct Movie {
    out: ff::format::context::Output,
    video: Option<VEnc>,
    /// Pictures that are encoded already, in place of an encoder.
    joined: Option<join::Joined>,
    audio: Option<AEnc>,
    pub video_name: Option<String>,
    pub audio_name: Option<String>,
}

fn dict(pairs: &[(&str, &str)]) -> ff::Dictionary<'static> {
    let mut d = ff::Dictionary::new();
    for (k, v) in pairs {
        d.set(k, v);
    }
    d
}

impl Movie {
    pub fn start(path: &Path, s: &EncodeSettings) -> Result<Movie, Fail> {
        if s.video.is_none() && s.audio.is_none() {
            return Err(Fail::new("nothing to write"));
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if let Some(v) = &s.video {
            let files = v.codec.files();
            if !files.is_empty() && !files.contains(&ext.as_str()) {
                let files = files.join(", .");
                return Err(Fail::new(format!(
                    "this format is written to .{files} files"
                )));
            }
            if v.codec.is_picture() && s.audio.is_some() {
                return Err(Fail::new("pictures that move have no sound"));
            }
        }
        if let Some(a) = &s.audio {
            fits_audio(a, &ext)?;
        }
        let mut out =
            ff::format::output(path).map_err(|e| Fail::new(format!("{}: {e}", path.display())))?;
        let global = out
            .format()
            .flags()
            .contains(ff::format::Flags::GLOBAL_HEADER);
        let video = match &s.video {
            Some(v) => Some(open_any(&mut out, v, global)?),
            None => None,
        };
        let audio = match &s.audio {
            Some(a) => Some(open_audio(&mut out, a, global)?),
            None => None,
        };
        // The last picture of an APNG would last no time.
        let one = s.video.as_ref().map_or([1, 1], |v| v.rate);
        let one = format!("{}/{}", one[1], one[0]);
        let opts = match ext.as_str() {
            "mp4" | "mov" | "m4v" => dict(&[("movflags", "+faststart")]),
            // For ever.
            "gif" | "webp" => dict(&[("loop", "0")]),
            "apng" => dict(&[("plays", "0"), ("final_delay", &one)]),
            _ => ff::Dictionary::new(),
        };
        out.write_header_with(opts)?;
        let (video, video_name) = match video {
            Some((mut v, name)) => {
                v.tb = out.stream(v.stream).map_or(v.tb, |st| st.time_base());
                (Some(v), Some(name))
            }
            None => (None, None),
        };
        let (audio, audio_name) = placed(audio, &out);
        Ok(Movie {
            out,
            video,
            joined: None,
            audio,
            video_name,
            audio_name,
        })
    }

    /// How the encoder takes its pictures, if whoever sends them can make them so.
    pub fn takes(&self) -> Option<Planar> {
        match self.video.as_ref()?.dst.format() {
            Pixel::YUV420P => Some(Planar::Yuv420),
            Pixel::NV12 => Some(Planar::Nv12),
            Pixel::YUVA420P => Some(Planar::Yuva420),
            Pixel::YUV420P10LE => Some(Planar::Yuv420Ten),
            Pixel::P010LE => Some(Planar::P010),
            Pixel::YUV422P => Some(Planar::Yuv422),
            Pixel::YUV444P10LE => Some(Planar::Yuv444Ten),
            Pixel::YUV422P10LE => Some(Planar::Yuv422Ten),
            Pixel::YUVA444P10LE => Some(Planar::Yuva444Ten),
            _ => None,
        }
    }

    pub fn is_of(&self, width: u32, height: u32) -> bool {
        let video = self.video.as_ref();
        video.is_some_and(|v| (v.width, v.height) == (width, height))
    }

    /// One frame as [`Movie::takes`] says.
    pub fn planes(&mut self, bytes: &[u8]) -> Result<(), Fail> {
        let takes = self.takes();
        let (Some(v), Some(takes)) = (self.video.as_mut(), takes) else {
            return Err(Fail::new("this movie takes no such pictures"));
        };
        if bytes.len() < takes.len(v.width, v.height) {
            return Err(Fail::new("frame data is short"));
        }
        let Some(at) = v.moment() else { return Ok(()) };
        v.own_buffer()?;
        for (i, p) in takes.planes(v.width, v.height).into_iter().enumerate() {
            let stride = v.dst.stride(i);
            let to = v.dst.data_mut(i).chunks_mut(stride);
            for (to, from) in to.zip(bytes[p.at..].chunks(p.stride)).take(p.rows) {
                to[..p.row].copy_from_slice(&from[..p.row]);
            }
        }
        v.send(at, &mut self.out)
    }

    /// One frame of 16-bit RGBA (little-endian), straight alpha.
    pub fn video(&mut self, width: u32, height: u32, rgba: &[u8]) -> Result<(), Fail> {
        let v = self
            .video
            .as_mut()
            .ok_or_else(|| Fail::new("this movie has no video"))?;
        if width != v.width || height != v.height {
            return Err(Fail::new("frame size differs from the movie"));
        }
        let row = width as usize * 8;
        if rgba.len() < row * height as usize {
            return Err(Fail::new("frame data is short"));
        }
        let Some(at) = v.moment() else { return Ok(()) };
        v.own_buffer()?;
        match &mut v.made {
            Made::Scaled(scaler) => {
                let stride = v.src.stride(0);
                let data = v.src.data_mut(0);
                for y in 0..height as usize {
                    data[y * stride..y * stride + row]
                        .copy_from_slice(&rgba[y * row..(y + 1) * row]);
                }
                scaler.run(&v.src, &mut v.dst)?;
            }
            Made::Eight { blue_first } => {
                let order = if *blue_first {
                    [2, 1, 0, 3]
                } else {
                    [0, 1, 2, 3]
                };
                let stride = v.dst.stride(0);
                let rows = v.dst.data_mut(0).chunks_mut(stride);
                for (to, from) in rows.zip(rgba.chunks_exact(row)) {
                    for (to, p) in to.chunks_exact_mut(4).zip(from.chunks_exact(8)) {
                        for (to, k) in to.iter_mut().zip(order) {
                            let v = u32::from(u16::from_le_bytes([p[2 * k], p[2 * k + 1]]));
                            *to = ((v + 128) / 257) as u8;
                        }
                    }
                }
            }
            Made::Indexed(palette) => {
                let rgba = &rgba[..row * height as usize];
                palette.fit(rgba);
                let stride = v.dst.stride(0);
                palette.apply(rgba, width as usize, v.dst.data_mut(0), stride);
                set_palette(&mut v.dst, &palette.words())?;
            }
        }
        v.send(at, &mut self.out)
    }

    /// Interleaved stereo samples.
    pub fn audio(&mut self, samples: &[f32]) -> Result<(), Fail> {
        let a = self
            .audio
            .as_mut()
            .ok_or_else(|| Fail::new("this movie has no audio"))?;
        a.fifo.extend_from_slice(samples);
        while a.fifo.len() >= 2 * a.frame_size {
            let block: Vec<f32> = a.fifo.drain(..2 * a.frame_size).collect();
            send_audio(&mut self.out, a, &block)?;
        }
        Ok(())
    }

    pub fn finish(mut self) -> Result<(), Fail> {
        if let Some(v) = self.video.as_mut() {
            v.enc.send_eof().map_err(broke)?;
            drain_video(&mut self.out, v)?;
        }
        if let Some(a) = self.audio.as_mut() {
            if !a.fifo.is_empty() {
                let block = std::mem::take(&mut a.fifo);
                send_audio(&mut self.out, a, &block)?;
            }
            a.enc.send_eof()?;
            drain_audio(&mut self.out, a)?;
        }
        self.out.write_trailer()?;
        Ok(())
    }
}

fn fits_audio(a: &AudioEncode, ext: &str) -> Result<(), Fail> {
    if ext == "mp4" && a.codec != AudioCodec::Aac {
        return Err(Fail::new(
            "PCM audio is written to .mov files; use AAC in .mp4",
        ));
    }
    if (ext == "webm") != (a.codec == AudioCodec::Opus) {
        return Err(Fail::new("audio of .webm files is Opus, and of no others"));
    }
    Ok(())
}

/// The sound of a file whose header is written: that may have changed how it counts time.
fn placed(
    audio: Option<(AEnc, String)>,
    out: &ff::format::context::Output,
) -> (Option<AEnc>, Option<String>) {
    match audio {
        Some((mut a, name)) => {
            a.tb = out.stream(a.stream).map_or(a.tb, |st| st.time_base());
            (Some(a), Some(name))
        }
        None => (None, None),
    }
}

/// The colours of a picture of indexes.
fn set_palette(to: &mut ff::frame::Video, words: &[u32; 256]) -> Result<(), Fail> {
    // SAFETY: reading fields of a valid frame.
    #[allow(unsafe_code)]
    let (at, pal8) = unsafe { ((*to.as_ptr()).data[1], to.format() == Pixel::PAL8) };
    if at.is_null() || !pal8 {
        return Err(Fail::new("the picture has no palette"));
    }
    // SAFETY: the second plane of a frame of this format is a palette of 256 words of four bytes,
    // and the frame is writable: its owner made it so.
    #[allow(unsafe_code)]
    unsafe {
        std::ptr::copy_nonoverlapping(words.as_ptr().cast::<u8>(), at, 4 * words.len());
    }
    Ok(())
}

/// What a picture says of its colours: limited range BT.709, or sRGB.
fn set_raw_color(enc: &mut ff::codec::encoder::video::Video, rgb: bool) {
    // SAFETY: setting plain fields of an encoder context that is not open yet.
    #[allow(unsafe_code)]
    unsafe {
        let c = enc.as_mut_ptr();
        (*c).color_primaries = ffi::AVColorPrimaries::AVCOL_PRI_BT709;
        (*c).color_trc = if rgb {
            ffi::AVColorTransferCharacteristic::AVCOL_TRC_IEC61966_2_1
        } else {
            ffi::AVColorTransferCharacteristic::AVCOL_TRC_BT709
        };
        (*c).colorspace = if rgb {
            ffi::AVColorSpace::AVCOL_SPC_RGB
        } else {
            ffi::AVColorSpace::AVCOL_SPC_BT709
        };
        (*c).color_range = if rgb {
            ffi::AVColorRange::AVCOL_RANGE_JPEG
        } else {
            ffi::AVColorRange::AVCOL_RANGE_MPEG
        };
    }
}

/// Test hook: a graphics card whose encoder breaks down. It is that of the processor by another
/// name, so that all computers have it. `MISH_MEDIA_HELPER_FAILING_CARD` names a file, and each
/// movie takes the first line of it: the picture at which the encoder fails, counted from 1, or
/// `closed` if it does not even open. With any other line, or none, it does what it should.
#[cfg(debug_assertions)]
fn failing_card(s: &VideoEncode) -> Option<String> {
    let list = std::env::var_os("MISH_MEDIA_HELPER_FAILING_CARD").filter(|_| s.hardware)?;
    let all = std::fs::read_to_string(&list).unwrap_or_default();
    let (line, rest) = all.split_once('\n').unwrap_or((&all, ""));
    let _ = std::fs::write(&list, rest);
    Some(line.to_owned())
}

/// The first encoder that opens, and its name.
fn open_any(
    out: &mut ff::format::context::Output,
    s: &VideoEncode,
    global: bool,
) -> Result<(VEnc, String), Fail> {
    #[cfg(debug_assertions)]
    if let Some(line) = failing_card(s) {
        let by_hand = VideoEncode {
            hardware: false,
            ..s.clone()
        };
        let (mut v, name) = open_video(out, &by_hand, global)?;
        if line == "closed" {
            return Ok((v, name));
        }
        v.fails_at = line.parse().ok();
        return Ok((v, "failing_card".to_owned()));
    }
    open_video(out, s, global)
}

fn open_video(
    out: &mut ff::format::context::Output,
    s: &VideoEncode,
    global: bool,
) -> Result<(VEnc, String), Fail> {
    if s.width == 0 || s.height == 0 || s.width > 16_384 || s.height > 16_384 {
        return Err(Fail::new("frame size out of range"));
    }
    let [num, den] = s.rate;
    if num == 0 || den == 0 {
        return Err(Fail::new("frame rate is zero"));
    }
    let rate = ff::Rational(num as i32, den as i32);
    let gif = s.codec == VideoCodec::Gif;
    let (tb, lasts) = if gif {
        let hundredths = 100.0 * f64::from(den) / f64::from(num);
        (ff::Rational(1, 100), hundredths)
    } else {
        (rate.invert(), 1.0)
    };
    let [w, h] = s.pixel_aspect.map(|v| i32::try_from(v).unwrap_or(0));
    if w == 0 || h == 0 {
        return Err(Fail::new("pixel aspect out of range"));
    }
    let pixel = ff::Rational(w, h).reduce();
    let pixels = u64::from(s.width) * u64::from(s.height);
    let fps = f64::from(num) / f64::from(den);
    let mut errors = Vec::new();
    for choice in formats::choices(s.codec, s.hardware) {
        let (name, pix) = (choice.name, choice.pixel);
        let Some(codec) = ff::encoder::find_by_name(name) else {
            continue;
        };
        let ctx = ff::codec::Context::new_with_codec(codec);
        let Ok(mut enc) = ctx.encoder().video() else {
            continue;
        };
        enc.set_width(s.width);
        enc.set_height(s.height);
        enc.set_format(choice.card.map_or(pix, |(_, held)| held));
        enc.set_time_base(tb);
        enc.set_frame_rate(Some(rate));
        enc.set_aspect_ratio(pixel);
        let opts = formats::options(s.codec, name);
        if let Some(bits) = formats::bits(s.codec) {
            let br = s.bit_rate.unwrap_or((pixels as f64 * fps * bits) as u64);
            enc.set_bit_rate(br as usize);
            enc.set_gop((fps * 2.0).round().max(1.0) as u32);
            if matches!(
                s.codec,
                VideoCodec::H264 | VideoCodec::Hevc | VideoCodec::HevcTen
            ) {
                // Some drivers fail at frames that refer to later ones, and not before the first.
                enc.set_max_b_frames(if choice.card.is_some() { 0 } else { 2 });
            }
        }
        let rgb = s.codec.is_picture();
        set_raw_color(&mut enc, rgb);
        if formats::apart(name) {
            // They work alone unless they are told otherwise, and ProRes takes 100 ms for a frame
            // of HD.
            enc.set_threading(ff::threading::Config {
                kind: ff::threading::Type::Frame,
                count: threads(),
            });
        }
        if name == "libvpx-vp9" {
            enc.set_threading(ff::threading::Config::count(threads()));
        }
        let size = [s.width, s.height];
        let surface = match choice.card {
            Some((device, held)) => match Surface::attach(&mut enc, device, held, pix, size) {
                Ok(s) => Some(s),
                Err(e) => {
                    errors.push(format!("{name}: {}", e.message));
                    continue;
                }
            },
            None => None,
        };
        if global {
            enc.set_flags(ff::codec::Flags::GLOBAL_HEADER);
        }
        let hevc = matches!(s.codec, VideoCodec::Hevc | VideoCodec::HevcTen);
        if hevc {
            // `hvc1` so Apple players accept the file.
            // SAFETY: plain field of an unopened context.
            #[allow(unsafe_code)]
            unsafe {
                (*enc.as_mut_ptr()).codec_tag = u32::from_le_bytes(*b"hvc1");
            }
        }
        let opened = match enc.open_as_with(codec, dict(&opts)) {
            Ok(e) => e,
            Err(e) => {
                errors.push(format!("{name}: {e}"));
                continue;
            }
        };
        let mut st = out.add_stream(codec)?;
        st.set_parameters(&opened);
        st.set_time_base(tb);
        let stream = st.index();
        if hevc {
            // SAFETY: plain field of the stream's parameters before the header is written.
            #[allow(unsafe_code)]
            unsafe {
                (*(*st.as_mut_ptr()).codecpar).codec_tag = u32::from_le_bytes(*b"hvc1");
            }
        }
        let made = match pix {
            Pixel::PAL8 => Made::Indexed(Box::default()),
            Pixel::RGBA => Made::Eight { blue_first: false },
            Pixel::BGRA => Made::Eight { blue_first: true },
            _ => Made::Scaled(Scaler::new(Pixel::RGBA64LE, pix, size)?),
        };
        let mut dst = ff::frame::Video::new(pix, s.width, s.height);
        dst.set_color_primaries(ff::color::Primaries::BT709);
        if rgb {
            dst.set_color_space(ff::color::Space::RGB);
            dst.set_color_range(ff::color::Range::JPEG);
            dst.set_color_transfer_characteristic(ff::color::TransferCharacteristic::IEC61966_2_1);
        } else {
            dst.set_color_space(ff::color::Space::BT709);
            dst.set_color_range(ff::color::Range::MPEG);
            dst.set_color_transfer_characteristic(ff::color::TransferCharacteristic::BT709);
        }
        return Ok((
            VEnc {
                enc: opened,
                stream,
                tb,
                made,
                src: ff::frame::Video::new(Pixel::RGBA64LE, s.width, s.height),
                dst,
                surface,
                count: 0,
                lasts,
                last: None,
                width: s.width,
                height: s.height,
                #[cfg(debug_assertions)]
                fails_at: None,
            },
            name.to_owned(),
        ));
    }
    Err(Fail::new(if errors.is_empty() {
        "no encoder for this codec in this FFmpeg build".to_owned()
    } else {
        errors.join("; ")
    }))
}

fn open_audio(
    out: &mut ff::format::context::Output,
    s: &AudioEncode,
    global: bool,
) -> Result<(AEnc, String), Fail> {
    if !(8_000..=192_000).contains(&s.rate) {
        return Err(Fail::new("audio sample rate out of range"));
    }
    let (name, fmt, bits) = match s.codec {
        AudioCodec::Aac => (
            "aac",
            ff::format::Sample::F32(ff::format::sample::Type::Planar),
            32,
        ),
        AudioCodec::Opus => (
            "libopus",
            ff::format::Sample::F32(ff::format::sample::Type::Packed),
            32,
        ),
        AudioCodec::Pcm16 => (
            "pcm_s16le",
            ff::format::Sample::I16(ff::format::sample::Type::Packed),
            16,
        ),
        AudioCodec::Pcm24 => (
            "pcm_s24le",
            ff::format::Sample::I32(ff::format::sample::Type::Packed),
            24,
        ),
    };
    let codec =
        ff::encoder::find_by_name(name).ok_or_else(|| Fail::new(format!("no {name} encoder")))?;
    let ctx = ff::codec::Context::new_with_codec(codec);
    let mut enc = ctx.encoder().audio()?;
    let tb = ff::Rational(1, s.rate as i32);
    enc.set_rate(s.rate as i32);
    enc.set_channel_layout(ff::ChannelLayout::STEREO);
    enc.set_format(fmt);
    enc.set_time_base(tb);
    if s.codec == AudioCodec::Aac {
        enc.set_bit_rate(256_000);
    }
    if s.codec == AudioCodec::Opus {
        enc.set_bit_rate(192_000);
    }
    if global {
        enc.set_flags(ff::codec::Flags::GLOBAL_HEADER);
    }
    // SAFETY: plain field of an unopened context.
    #[allow(unsafe_code)]
    unsafe {
        if bits == 24 {
            (*enc.as_mut_ptr()).bits_per_raw_sample = 24;
        }
    }
    let opened = enc.open_as(codec)?;
    let frame_size = match opened.frame_size() {
        0 => 1024,
        n => n as usize,
    };
    let mut st = out.add_stream(codec)?;
    st.set_parameters(&opened);
    st.set_time_base(tb);
    let stream = st.index();
    Ok((
        AEnc {
            enc: opened,
            stream,
            tb,
            planar: fmt.is_planar(),
            bits,
            frame_size,
            fifo: Vec::new(),
            next_pts: 0,
            rate: s.rate,
        },
        name.to_owned(),
    ))
}

fn drain_video(out: &mut ff::format::context::Output, v: &mut VEnc) -> Result<(), Fail> {
    let mut pkt = ff::Packet::empty();
    loop {
        match v.enc.receive_packet(&mut pkt) {
            Ok(()) => {
                pkt.set_stream(v.stream);
                // Every picture lasts one frame (the encoder's time base). Encoders that
                // leave the duration out make the muxer cut the last frame from the
                // movie's length: 30 frames written, 29 played.
                if pkt.duration() <= 0 {
                    pkt.set_duration(v.lasts.round().max(1.0) as i64);
                }
                pkt.rescale_ts(v.enc.time_base(), v.tb);
                pkt.write_interleaved(out)?;
            }
            Err(ff::Error::Eof) => return Ok(()),
            Err(ff::Error::Other { errno }) if errno == ff::util::error::EAGAIN => return Ok(()),
            Err(e) => return Err(broke(e)),
        }
    }
}

fn send_audio(
    out: &mut ff::format::context::Output,
    a: &mut AEnc,
    block: &[f32],
) -> Result<(), Fail> {
    let n = block.len() / 2;
    let mut frame = ff::frame::Audio::new(a.enc.format(), n, ff::ChannelLayout::STEREO);
    frame.set_rate(a.rate);
    if a.planar {
        for c in 0..2 {
            let d = frame.data_mut(c);
            for i in 0..n {
                d[4 * i..4 * i + 4].copy_from_slice(&block[2 * i + c].to_ne_bytes());
            }
        }
    } else {
        let d = frame.data_mut(0);
        for (i, s) in block.iter().enumerate() {
            let v = s.clamp(-1.0, 1.0);
            if a.bits == 32 {
                d[4 * i..4 * i + 4].copy_from_slice(&s.to_ne_bytes());
            } else if a.bits == 16 {
                let x = (v * 32767.0).round() as i16;
                d[2 * i..2 * i + 2].copy_from_slice(&x.to_ne_bytes());
            } else {
                // 24-bit samples in 32-bit containers, top-aligned.
                let x = ((v * 8_388_607.0).round() as i32) << 8;
                d[4 * i..4 * i + 4].copy_from_slice(&x.to_ne_bytes());
            }
        }
    }
    frame.set_pts(Some(a.next_pts));
    a.next_pts += n as i64;
    a.enc.send_frame(&frame)?;
    drain_audio(out, a)
}

fn drain_audio(out: &mut ff::format::context::Output, a: &mut AEnc) -> Result<(), Fail> {
    let mut pkt = ff::Packet::empty();
    loop {
        match a.enc.receive_packet(&mut pkt) {
            Ok(()) => {
                pkt.set_stream(a.stream);
                pkt.rescale_ts(a.enc.time_base(), a.tb);
                pkt.write_interleaved(out)?;
            }
            Err(ff::Error::Eof) => return Ok(()),
            Err(ff::Error::Other { errno }) if errno == ff::util::error::EAGAIN => return Ok(()),
            Err(e) => return Err(e.into()),
        }
    }
}
