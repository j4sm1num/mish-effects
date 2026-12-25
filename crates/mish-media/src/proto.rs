// SPDX-License-Identifier: GPL-3.0-only
//! Messages between the main process and the media helper.
//!
//! Each message is a little-endian `u32` length followed by that many bytes of JSON. Pixels
//! and samples never travel here: they go through shared memory (ADR 001), and a message
//! only says where they are. Files go beside the message, opened (`wire`): the paths in it are
//! for finding out the format and for messages to the user.

use crate::frame::{ColorDesc, FrameDesc};
use crate::sandbox::Hold;
use serde::{Deserialize, Serialize};
use std::io::{self, Read, Write};

/// Bumped on any change that the other side does not understand; the client checks it in the
/// answer to `Hello`. That answer has to stay readable for all of them: what is added to it has
/// a default.
pub const PROTOCOL: u32 = 3;

/// Largest message either side reads. Frame times of a long variable-rate video fit.
pub const MAX_MESSAGE: usize = 32 << 20;

/// The argument of a helper that writes movies. It opens no file of anybody else and is in no
/// sandbox; one without the argument is and writes none.
pub const WRITES: &str = "--write";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum Request {
    Hello {
        protocol: u32,
    },
    /// Use this shared memory region for payloads from now on. Comes with the region.
    Attach {
        name: String,
        len: u64,
    },
    /// Open a movie, a still, an audio file, or an image sequence (`sequence` gives the
    /// first and last frame number; `path` names any frame of it). Comes with the file, for a
    /// sequence with its first frame.
    Open {
        path: String,
        sequence: Option<[u32; 2]>,
        /// Allow hardware decoding.
        hardware: bool,
    },
    Close {
        file: u32,
    },
    /// Decode frame `frame` (presentation order) into shared memory. For a sequence it comes
    /// with the file of that frame.
    Video {
        file: u32,
        frame: u64,
    },
    /// Decode `count` stereo samples at `rate` Hz starting at sample `start` (sample 0 is
    /// the file's time origin; negative and past-the-end samples are silence) as
    /// interleaved `f32` into shared memory.
    Audio {
        file: u32,
        start: i64,
        count: u32,
        rate: u32,
    },
    /// Start writing a movie. Only for a helper that was started with [`WRITES`].
    EncodeStart {
        path: String,
        settings: EncodeSettings,
    },
    /// The next video frame: RGBA, 16 bits per channel, straight alpha, in shared memory.
    EncodeVideo {
        id: u32,
        width: u32,
        height: u32,
    },
    /// The next `count` interleaved stereo `f32` samples, in shared memory.
    EncodeAudio {
        id: u32,
        count: u32,
    },
    EncodeFinish {
        id: u32,
    },
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "re", rename_all = "snake_case")]
pub enum Response {
    Hello {
        protocol: u32,
        pid: u32,
        /// FFmpeg library versions, for the About box and bug reports.
        ffmpeg: String,
        #[serde(default)]
        hold: Hold,
    },
    Done,
    Opened {
        file: u32,
        info: MediaInfo,
    },
    Frame {
        desc: FrameDesc,
    },
    Audio {
        count: u32,
    },
    /// The payload needs a bigger region; attach one of at least `len` bytes and retry.
    NeedSpace {
        len: u64,
    },
    EncodeStarted {
        id: u32,
        /// The encoders actually used, e.g. `h264_videotoolbox` or `libx264`.
        video: Option<String>,
        audio: Option<String>,
    },
    Error {
        kind: ErrorKind,
        message: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    /// The file does not exist or cannot be read.
    NotFound,
    /// Not a format the helper can read, or broken data.
    Unsupported,
    /// A frame or sample range outside the file.
    OutOfRange,
    /// The request itself is wrong (unknown handle, bad sizes).
    BadRequest,
    /// An encoder could not be opened or failed.
    Encode,
    Other,
}

/// What the helper learned about a file when opening it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct MediaInfo {
    /// Demuxer name, e.g. `mov,mp4,m4a,3gp,3g2,mj2`.
    pub container: String,
    /// Seconds from the time origin to the end of the longest stream.
    pub duration: f64,
    pub video: Option<VideoInfo>,
    pub audio: Option<AudioInfo>,
    /// What could not be used, for the user: a sound track that does not decode, tracks
    /// that are ignored.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VideoInfo {
    pub codec: String,
    /// Coded size, before rotation.
    pub width: u32,
    pub height: u32,
    /// Sample (pixel) aspect ratio; 1/1 when the file does not say.
    pub sample_aspect: [u32; 2],
    /// Number of frames; 1 for a still image.
    pub frames: u64,
    /// Nominal frame rate as a fraction. For variable rate video, the average.
    pub rate: [u32; 2],
    /// Frame start times in seconds from the origin, when the frame rate is variable.
    pub times: Option<Vec<f64>>,
    pub still: bool,
    /// Decoder output format before conversion, e.g. `yuv420p10le`.
    pub pix_fmt: String,
    pub bits: u8,
    pub alpha: bool,
    pub color: ColorDesc,
    pub field_order: FieldOrder,
    /// Clockwise rotation to display the picture upright: 0, 90, 180 or 270.
    pub rotation: u16,
    /// Hardware decoder in use (`videotoolbox`, `d3d11va`, `vaapi`, `cuda`), or `None`
    /// for software decoding.
    pub hardware: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldOrder {
    #[default]
    Progressive,
    TopFirst,
    BottomFirst,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioInfo {
    pub codec: String,
    pub sample_rate: u32,
    pub channels: u16,
    /// Seconds of audio after the origin.
    pub duration: f64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct EncodeSettings {
    pub video: Option<VideoEncode>,
    pub audio: Option<AudioEncode>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoCodec {
    H264,
    Hevc,
    ProRes422,
    ProRes422Hq,
    /// With alpha.
    ProRes4444,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct VideoEncode {
    pub codec: VideoCodec,
    pub width: u32,
    pub height: u32,
    pub rate: [u32; 2],
    /// Width and height of a pixel; players stretch the picture by it.
    pub pixel_aspect: [u32; 2],
    /// Target bit rate in bits per second for H.264/HEVC; `None` picks one from the size.
    pub bit_rate: Option<u64>,
    /// Try hardware encoders first.
    pub hardware: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AudioCodec {
    Aac,
    Pcm16,
    Pcm24,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AudioEncode {
    pub codec: AudioCodec,
    pub rate: u32,
}

pub fn write_msg<T: Serialize>(w: &mut impl Write, msg: &T) -> io::Result<()> {
    let body = serde_json::to_vec(msg).map_err(io::Error::other)?;
    if body.len() > MAX_MESSAGE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "message too large",
        ));
    }
    let len = u32::try_from(body.len()).map_err(io::Error::other)?;
    w.write_all(&len.to_le_bytes())?;
    w.write_all(&body)?;
    w.flush()
}

/// Reads one message. `Ok(None)` at a clean end of stream.
pub fn read_msg<T: for<'de> Deserialize<'de>>(r: &mut impl Read) -> io::Result<Option<T>> {
    let mut len = [0u8; 4];
    match r.read_exact(&mut len) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    let len = u32::from_le_bytes(len) as usize;
    if len > MAX_MESSAGE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "message too large",
        ));
    }
    let mut body = vec![0u8; len];
    r.read_exact(&mut body)?;
    serde_json::from_slice(&body)
        .map(Some)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_limits() {
        let mut buf = Vec::new();
        let req = Request::Video { file: 3, frame: 99 };
        write_msg(&mut buf, &req).unwrap();
        write_msg(&mut buf, &Request::Close { file: 3 }).unwrap();
        let mut r = &buf[..];
        assert_eq!(read_msg::<Request>(&mut r).unwrap(), Some(req));
        assert_eq!(
            read_msg::<Request>(&mut r).unwrap(),
            Some(Request::Close { file: 3 })
        );
        assert_eq!(read_msg::<Request>(&mut r).unwrap(), None);

        let mut huge = (MAX_MESSAGE as u32 + 1).to_le_bytes().to_vec();
        huge.extend_from_slice(b"{}");
        assert!(read_msg::<Request>(&mut &huge[..]).is_err());
        let mut junk = 5u32.to_le_bytes().to_vec();
        junk.extend_from_slice(b"nope!");
        assert!(read_msg::<Request>(&mut &junk[..]).is_err());
    }
}
