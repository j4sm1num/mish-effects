// SPDX-License-Identifier: GPL-3.0-only
//! Writing movies.
//!
//! Frames arrive as 16-bit RGBA with straight alpha in BT.709 / sRGB encoding and are
//! converted to the encoder's Y'CbCr format with the BT.709 matrix, limited range for
//! H.264 and HEVC, as delivery formats expect; the stream is tagged accordingly.
//! H.264 and HEVC try the system's hardware encoders first and fall back to x264 / x265
//! (ADR 009). ProRes uses FFmpeg's `prores_ks`; 4444 keeps alpha.

use crate::video::Fail;
use ff::ffi;
use ff::format::Pixel;
use ff::software::scaling;
use ffmpeg_next as ff;
use mish_media::proto::{AudioCodec, AudioEncode, EncodeSettings, VideoCodec, VideoEncode};
use std::path::Path;

struct VEnc {
    enc: ff::codec::encoder::video::Encoder,
    stream: usize,
    tb: ff::Rational,
    scaler: scaling::Context,
    src: ff::frame::Video,
    dst: ff::frame::Video,
    next_pts: i64,
    width: u32,
    height: u32,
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
    audio: Option<AEnc>,
    pub video_name: Option<String>,
    pub audio_name: Option<String>,
}

fn candidates(codec: VideoCodec, hardware: bool) -> Vec<(&'static str, Pixel)> {
    let yuv = Pixel::YUV420P;
    let nv12 = Pixel::NV12;
    let mut v: Vec<(&'static str, Pixel)> = Vec::new();
    match codec {
        VideoCodec::H264 => {
            if hardware {
                #[cfg(target_os = "macos")]
                v.push(("h264_videotoolbox", yuv));
                #[cfg(target_os = "windows")]
                v.extend([
                    ("h264_nvenc", yuv),
                    ("h264_qsv", nv12),
                    ("h264_amf", yuv),
                    ("h264_mf", nv12),
                ]);
                #[cfg(target_os = "linux")]
                v.push(("h264_nvenc", yuv));
            }
            v.extend([("libx264", yuv), ("libopenh264", yuv)]);
        }
        VideoCodec::Hevc => {
            if hardware {
                #[cfg(target_os = "macos")]
                v.push(("hevc_videotoolbox", yuv));
                #[cfg(target_os = "windows")]
                v.extend([
                    ("hevc_nvenc", yuv),
                    ("hevc_qsv", nv12),
                    ("hevc_amf", yuv),
                    ("hevc_mf", nv12),
                ]);
                #[cfg(target_os = "linux")]
                v.push(("hevc_nvenc", yuv));
            }
            v.push(("libx265", yuv));
        }
        VideoCodec::ProRes422 | VideoCodec::ProRes422Hq => {
            v.push(("prores_ks", Pixel::YUV422P10LE));
        }
        VideoCodec::ProRes4444 => v.push(("prores_ks", Pixel::YUVA444P10LE)),
    }
    let _ = nv12;
    v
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
        let prores = s.video.as_ref().is_some_and(|v| {
            matches!(
                v.codec,
                VideoCodec::ProRes422 | VideoCodec::ProRes422Hq | VideoCodec::ProRes4444
            )
        });
        if prores && ext != "mov" {
            return Err(Fail::new("ProRes is written to .mov files"));
        }
        if ext == "mp4" && s.audio.as_ref().is_some_and(|a| a.codec != AudioCodec::Aac) {
            return Err(Fail::new(
                "PCM audio is written to .mov files; use AAC in .mp4",
            ));
        }
        let mut out =
            ff::format::output(path).map_err(|e| Fail::new(format!("{}: {e}", path.display())))?;
        let global = out
            .format()
            .flags()
            .contains(ff::format::Flags::GLOBAL_HEADER);
        let video = match &s.video {
            Some(v) => Some(open_video(&mut out, v, global)?),
            None => None,
        };
        let audio = match &s.audio {
            Some(a) => Some(open_audio(&mut out, a, global)?),
            None => None,
        };
        let opts = if ext == "mp4" || ext == "mov" || ext == "m4v" {
            dict(&[("movflags", "+faststart")])
        } else {
            ff::Dictionary::new()
        };
        out.write_header_with(opts)?;
        let (video, video_name) = match video {
            Some((mut v, name)) => {
                v.tb = out.stream(v.stream).map_or(v.tb, |st| st.time_base());
                (Some(v), Some(name))
            }
            None => (None, None),
        };
        let (audio, audio_name) = match audio {
            Some((mut a, name)) => {
                a.tb = out.stream(a.stream).map_or(a.tb, |st| st.time_base());
                (Some(a), Some(name))
            }
            None => (None, None),
        };
        Ok(Movie {
            out,
            video,
            audio,
            video_name,
            audio_name,
        })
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
        let stride = v.src.stride(0);
        let data = v.src.data_mut(0);
        for y in 0..height as usize {
            data[y * stride..y * stride + row].copy_from_slice(&rgba[y * row..(y + 1) * row]);
        }
        // An encoder may keep a reference to the last frame instead of copying it (Intel
        // QSV does for some sizes) and read it later: give it a buffer of its own.
        // SAFETY: `dst` is a valid frame with allocated buffers.
        #[allow(unsafe_code)]
        let r = unsafe { ffi::av_frame_make_writable(v.dst.as_mut_ptr()) };
        if r < 0 {
            return Err(Fail::new("could not get a writable frame for the encoder"));
        }
        v.scaler.run(&v.src, &mut v.dst)?;
        v.dst.set_pts(Some(v.next_pts));
        v.next_pts += 1;
        v.enc.send_frame(&v.dst)?;
        drain_video(&mut self.out, v)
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
            v.enc.send_eof()?;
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

fn set_raw_color(enc: &mut ff::codec::encoder::video::Video, full_range: bool) {
    // SAFETY: setting plain fields of an encoder context that is not open yet.
    #[allow(unsafe_code)]
    unsafe {
        let c = enc.as_mut_ptr();
        (*c).color_primaries = ffi::AVColorPrimaries::AVCOL_PRI_BT709;
        (*c).color_trc = ffi::AVColorTransferCharacteristic::AVCOL_TRC_BT709;
        (*c).colorspace = ffi::AVColorSpace::AVCOL_SPC_BT709;
        (*c).color_range = if full_range {
            ffi::AVColorRange::AVCOL_RANGE_JPEG
        } else {
            ffi::AVColorRange::AVCOL_RANGE_MPEG
        };
    }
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
    let tb = rate.invert();
    let [w, h] = s.pixel_aspect.map(|v| i32::try_from(v).unwrap_or(0));
    if w == 0 || h == 0 {
        return Err(Fail::new("pixel aspect out of range"));
    }
    let pixel = ff::Rational(w, h).reduce();
    let pixels = u64::from(s.width) * u64::from(s.height);
    let fps = f64::from(num) / f64::from(den);
    let mut errors = Vec::new();
    for (name, pix) in candidates(s.codec, s.hardware) {
        let Some(codec) = ff::encoder::find_by_name(name) else {
            continue;
        };
        let ctx = ff::codec::Context::new_with_codec(codec);
        let Ok(mut enc) = ctx.encoder().video() else {
            continue;
        };
        enc.set_width(s.width);
        enc.set_height(s.height);
        enc.set_format(pix);
        enc.set_time_base(tb);
        enc.set_frame_rate(Some(rate));
        enc.set_aspect_ratio(pixel);
        let mut opts = Vec::new();
        match s.codec {
            VideoCodec::H264 | VideoCodec::Hevc => {
                let bpp = if s.codec == VideoCodec::H264 {
                    0.12
                } else {
                    0.08
                };
                let br = s.bit_rate.unwrap_or((pixels as f64 * fps * bpp) as u64);
                enc.set_bit_rate(br as usize);
                enc.set_max_b_frames(2);
                enc.set_gop((fps * 2.0).round().max(1.0) as u32);
                set_raw_color(&mut enc, false);
                if name == "libx264" {
                    opts.push(("preset", "medium"));
                }
                if name == "libx265" {
                    opts.push(("preset", "medium"));
                    opts.push(("x265-params", "log-level=error"));
                }
            }
            VideoCodec::ProRes422 => {
                opts.push(("profile", "standard"));
                opts.push(("vendor", "apl0"));
                set_raw_color(&mut enc, false);
            }
            VideoCodec::ProRes422Hq => {
                opts.push(("profile", "hq"));
                opts.push(("vendor", "apl0"));
                set_raw_color(&mut enc, false);
            }
            VideoCodec::ProRes4444 => {
                opts.push(("profile", "4444"));
                opts.push(("alpha_bits", "16"));
                opts.push(("vendor", "apl0"));
                set_raw_color(&mut enc, false);
            }
        }
        if global {
            enc.set_flags(ff::codec::Flags::GLOBAL_HEADER);
        }
        if s.codec == VideoCodec::Hevc {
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
        if s.codec == VideoCodec::Hevc {
            // SAFETY: plain field of the stream's parameters before the header is written.
            #[allow(unsafe_code)]
            unsafe {
                (*(*st.as_mut_ptr()).codecpar).codec_tag = u32::from_le_bytes(*b"hvc1");
            }
        }
        let flags =
            scaling::Flags::BICUBIC | scaling::Flags::ACCURATE_RND | scaling::Flags::FULL_CHR_H_INP;
        let mut scaler = scaling::Context::get(
            Pixel::RGBA64LE,
            s.width,
            s.height,
            pix,
            s.width,
            s.height,
            flags,
        )?;
        // SAFETY: the scaler is initialised; coefficient tables are static.
        #[allow(unsafe_code)]
        unsafe {
            let t = ffi::sws_getCoefficients(ffi::SWS_CS_ITU709);
            ffi::sws_setColorspaceDetails(scaler.as_mut_ptr(), t, 1, t, 0, 0, 1 << 16, 1 << 16);
        }
        let mut dst = ff::frame::Video::new(pix, s.width, s.height);
        dst.set_color_space(ff::color::Space::BT709);
        dst.set_color_range(ff::color::Range::MPEG);
        dst.set_color_primaries(ff::color::Primaries::BT709);
        dst.set_color_transfer_characteristic(ff::color::TransferCharacteristic::BT709);
        return Ok((
            VEnc {
                enc: opened,
                stream,
                tb,
                scaler,
                src: ff::frame::Video::new(Pixel::RGBA64LE, s.width, s.height),
                dst,
                next_pts: 0,
                width: s.width,
                height: s.height,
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
                    pkt.set_duration(1);
                }
                pkt.rescale_ts(v.enc.time_base(), v.tb);
                pkt.write_interleaved(out)?;
            }
            Err(ff::Error::Eof) => return Ok(()),
            Err(ff::Error::Other { errno }) if errno == ff::util::error::EAGAIN => return Ok(()),
            Err(e) => return Err(e.into()),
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
            if a.bits == 16 {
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
