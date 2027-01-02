// SPDX-License-Identifier: GPL-3.0-only
//! Lighter copies of footage to work with (ADR 064). A copy has a frame for each frame of its
//! file, and colours coded the way the file codes them: whatever is set about the footage, its
//! rate, its fields, film in them, its colour space, means the same for both.
//!
//! It is a movie that is quick to decode at any frame. Pictures with light brighter than white
//! become pictures of the same kind, as a movie would cut that off. It has no sound: that is read
//! from the file itself.

use crate::part::Part;
use crate::report::{self, ExportError};
use mish_core::frames::{frame_number, sequence_frame_path};
use mish_core::project::{AlphaMode, FieldMode, Footage};
use mish_media::client::{Handle, MediaClient, MediaError, OpenOptions};
use mish_media::frame::{FrameDesc, to_rgba};
use mish_media::proto::{EncodeSettings, FieldOrder, VideoCodec, VideoEncode, VideoInfo};
use mish_media::source::rotate;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};

/// The folder that copies are put into.
pub const FOLDER: &str = "MISH Proxies";
/// A copy is as large as the screen it is looked at on: no side is longer.
const LONGEST: u32 = 1920;
/// So many frames of a movie in a row that cannot be read are not a flaw in it any more.
const MOST_LOST: u64 = 48;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Made {
    /// The movie, or the picture with the number that the path of the footage has.
    pub path: PathBuf,
    /// Frames that could not be read. A movie shows the one before in their place, pictures have
    /// a gap as the file has.
    pub lost: u64,
}

/// By how much a picture is made smaller: half, or as often as it takes to fit.
fn parts(width: u32, height: u32) -> u32 {
    let mut n = 2;
    while width.max(height).div_ceil(n) > LONGEST {
        n *= 2;
    }
    n
}

/// Encoders want even sides.
fn side(from: u32, n: u32) -> u32 {
    from.div_ceil(n).next_multiple_of(2).max(2)
}

/// For each of `to` places along a side, which of `from` samples it covers and how much of each.
fn cover(from: usize, to: usize) -> Vec<(usize, Vec<f32>)> {
    let step = from as f64 / to as f64;
    let one = |i: usize| {
        let (a, b) = (i as f64 * step, (i + 1) as f64 * step);
        let first = (a as usize).min(from - 1);
        let last = ((b - 1e-9) as usize).clamp(first, from - 1);
        let part = |s: usize| (b.min((s + 1) as f64) - a.max(s as f64)).max(0.0) / step;
        (first, (first..=last).map(|s| part(s) as f32).collect())
    };
    (0..to).map(one).collect()
}

/// A picture of `from` made into one of `to`, each pixel the mean of those it covers. With
/// `weigh` by how opaque they are, or the colour of clear pixels would show at edges. With
/// `fields` the lines of each field are made smaller by themselves.
fn smaller(px: &[f32], from: [usize; 2], to: [usize; 2], weigh: bool, fields: bool) -> Vec<f32> {
    let ([w, h], [tw, th]) = (from, to);
    let across = cover(w, tw);
    let fields = if fields && h > 1 { 2 } else { 1 };
    let down: Vec<_> = (0..fields)
        .map(|f| cover((h - f).div_ceil(fields), th / fields))
        .collect();
    let mut out = vec![0.0f32; tw * th * 4];
    let threads = std::thread::available_parallelism().map_or(1, |n| n.get().min(8));
    let rows = th.div_ceil(threads);
    let line = |y: usize, out: &mut [f32]| {
        let field = y % fields;
        let (first, parts) = &down[field][y / fields];
        for (i, part) in parts.iter().enumerate() {
            let at = ((first + i) * fields + field) * w * 4;
            let row = &px[at..at + w * 4];
            for (o, (first, parts)) in out.chunks_exact_mut(4).zip(&across) {
                for (p, k) in row[first * 4..].chunks_exact(4).zip(parts) {
                    let k = k * part;
                    let c = if weigh { k * p[3] } else { k };
                    o[0] += p[0] * c;
                    o[1] += p[1] * c;
                    o[2] += p[2] * c;
                    o[3] += p[3] * k;
                }
            }
        }
        if weigh {
            for o in out.chunks_exact_mut(4).filter(|o| o[3] > 0.0) {
                let a = o[3];
                o[..3].iter_mut().for_each(|c| *c /= a);
            }
        }
    };
    std::thread::scope(|s| {
        for (n, part) in out.chunks_mut(rows * tw * 4).enumerate() {
            let line = &line;
            s.spawn(move || {
                for (i, out) in part.chunks_exact_mut(tw * 4).enumerate() {
                    line(n * rows + i, out);
                }
            });
        }
    });
    out
}

/// How fast a movie with frames at these times plays in a copy whose frames are all as long:
/// as most of its frames follow each other.
fn even_rate(times: &[f64], mean: [u32; 2]) -> [u32; 2] {
    let mut gaps: Vec<f64> = times.windows(2).map(|t| t[1] - t[0]).collect();
    gaps.retain(|g| *g > 1e-4);
    gaps.sort_by(f64::total_cmp);
    let Some(gap) = gaps.get(gaps.len() / 2) else {
        return mean;
    };
    let fps = (1.0 / gap).clamp(1.0, 240.0);
    let whole = fps.round();
    for [a, b] in [[whole, 1.0], [whole * 1000.0, 1001.0]] {
        if (fps - a / b).abs() < fps * 4e-4 {
            return [a as u32, b as u32];
        }
    }
    [(fps * 1000.0).round() as u32, 1000]
}

/// Which frame of the file each frame of the copy is, and how fast they play.
fn plan(v: &VideoInfo, f: &Footage) -> (Vec<u64>, [u32; 2]) {
    let same = || (0..v.frames).collect();
    let rate = match f.frame_rate {
        // Pictures have a rate only here. What the file says stays, or film would not be found.
        Some(r) if f.sequence.is_some() => [r.num(), r.den()],
        _ => v.rate,
    };
    match &v.times {
        // At a rate that was set frames go by their numbers, whatever their times are.
        Some(t) if f.frame_rate.is_none() && t.len() as u64 == v.frames && t.len() > 1 => {
            let rate = even_rate(t, v.rate);
            let fps = f64::from(rate[0]) / f64::from(rate[1]);
            let all = (mish_media::source::video_duration(v, f) * fps)
                .ceil()
                .max(1.0) as u64;
            let at = |i: u64| {
                let middle = (i as f64 + 0.5) / fps;
                t.partition_point(|t| *t <= middle).saturating_sub(1) as u64
            };
            ((0..all).map(at).collect(), rate)
        }
        _ => (same(), rate),
    }
}

/// Reads the frames of a file, made smaller and upright.
struct Reader {
    client: MediaClient,
    file: Handle,
    /// Before it is turned.
    size: [u32; 2],
    rotation: u16,
    weigh: bool,
    fields: bool,
    whole: Vec<f32>,
}

struct Picture {
    width: u32,
    height: u32,
    px: Vec<f32>,
}

impl Reader {
    fn read(&mut self, frame: u64) -> Result<Picture, ExportError> {
        let whole = &mut self.whole;
        let mut load = |desc: &FrameDesc, bytes: &[u8]| {
            whole.resize(desc.width as usize * desc.height as usize * 4, 0.0);
            to_rgba(desc, bytes, whole).map(|()| [desc.width as usize, desc.height as usize])
        };
        let size = self.client.video(self.file, frame, &mut load)?;
        let from = size.map_err(std::io::Error::other)?;
        let to = self.size.map(|s| s as usize);
        let px = smaller(&self.whole, from, to, self.weigh, self.fields);
        // NOTE: fields lie along the lines of the file. In one that is turned on its side and
        // has fields they are lost; no camera is known to write that.
        let (px, width, height) = match self.rotation {
            0 => (px, self.size[0], self.size[1]),
            turn => rotate(&px, self.size[0], self.size[1], turn),
        };
        Ok(Picture { width, height, px })
    }
}

/// Makes a copy of `f` in `dir`, which is there. `progress` hears of the frames that are done and
/// of all, and says whether to go on. Nothing is left of a copy that was not finished.
pub fn make(
    f: &Footage,
    dir: &Path,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> Result<Made, ExportError> {
    let mut client = MediaClient::new()?;
    let opts = OpenOptions {
        sequence: f.sequence,
        hardware: true,
    };
    let (file, info) = client.open_layer(Path::new(&f.path), opts, f.layer.as_deref())?;
    let none = || std::io::Error::other(format!("{} has no moving pictures", f.path));
    let v = info.video.filter(|v| !v.still || v.frames > 1);
    let v = v.ok_or_else(none)?;
    let n = parts(v.width, v.height);
    let woven = matches!(
        v.field_order,
        FieldOrder::TopFirst | FieldOrder::BottomFirst
    );
    let fields = woven || f.fields != FieldMode::Off;
    let mut size = [side(v.width, n), side(v.height, n)];
    if fields {
        // Each field has as many lines as the other, and an even number for its colours.
        size[1] = size[1].next_multiple_of(4);
    }
    let mut reader = Reader {
        client,
        file,
        size,
        rotation: v.rotation,
        weigh: v.alpha && f.alpha == AlphaMode::Straight,
        fields,
        whole: Vec::new(),
    };
    match f.sequence {
        Some(range) if v.bits == 32 => pictures(&mut reader, f, range, dir, progress),
        _ => movie(reader, &v, f, dir, progress),
    }
}

/// `name`, or with a number after it if something has that name.
fn free(dir: &Path, stem: &str, end: &str) -> PathBuf {
    let plain = dir.join(format!("{stem}{end}"));
    let others = (2..).map(|n| dir.join(format!("{stem} {n}{end}")));
    std::iter::once(plain)
        .chain(others)
        .find(|p| !p.exists())
        .unwrap_or_default()
}

fn stem(f: &Footage) -> String {
    let stem = Path::new(&f.path).file_stem().unwrap_or_default();
    stem.to_string_lossy().into_owned()
}

fn movie(
    mut reader: Reader,
    v: &VideoInfo,
    f: &Footage,
    dir: &Path,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> Result<Made, ExportError> {
    let (frames, rate) = plan(v, f);
    let all = frames.len() as u64;
    let [w, h] = match v.rotation % 180 {
        90 => [reader.size[1], reader.size[0]],
        _ => reader.size,
    };
    let video = VideoEncode {
        codec: if v.alpha {
            VideoCodec::ProRes4444
        } else {
            VideoCodec::ProResProxy
        },
        width: w,
        height: h,
        rate,
        pixel_aspect: f.pixel_aspect,
        bit_rate: None,
        hardware: false,
    };
    let out = free(dir, &stem(f), ".mov");
    let part = Part::new(&out);
    // Dropped before the part, which is removed then: its helper holds the file.
    let mut writer = MediaClient::for_writing()?;
    let settings = EncodeSettings {
        video: Some(video),
        audio: None,
    };
    let enc = writer.encode_start(part.path(), settings)?;
    // While one frame is encoded the next is read.
    let (tx, rx) = mpsc::sync_channel::<Option<Picture>>(2);
    let sequence = f.sequence.is_some();
    let read = move || -> Result<u64, ExportError> {
        let (mut lost, mut row, mut last) = (0, 0, None);
        for frame in frames {
            // A film of uneven frames shows some of them for longer.
            let next = if last == Some(frame) {
                None
            } else {
                match reader.read(frame) {
                    Ok(p) => {
                        (row, last) = (0, Some(frame));
                        Some(p)
                    }
                    Err(e) => {
                        (lost, row) = (lost + 1, row + 1);
                        if !sequence && row >= MOST_LOST || lost == all {
                            return Err(e);
                        }
                        None
                    }
                }
            };
            if tx.send(next).is_err() {
                break;
            }
        }
        Ok(lost)
    };
    let write = |rx: Receiver<Option<Picture>>| -> Result<u64, ExportError> {
        let mut now = vec![0u8; w as usize * h as usize * 8];
        let mut done = 0;
        if !progress(0, all) {
            return Err(ExportError::Stopped);
        }
        for p in rx {
            if let Some(p) = p {
                for (to, v) in now.chunks_exact_mut(2).zip(&p.px) {
                    let v = (v.clamp(0.0, 1.0) * 65535.0).round() as u16;
                    to.copy_from_slice(&v.to_le_bytes());
                }
            }
            writer.encode_video_with(&enc, w, h, |to| {
                to.copy_from_slice(&now);
                Ok::<_, MediaError>(())
            })?;
            done += 1;
            if !progress(done, all) {
                return Err(ExportError::Stopped);
            }
        }
        if done == all {
            writer.encode_finish(enc)?;
        }
        Ok(done)
    };
    let (read, written) = std::thread::scope(|s| {
        let reading = s.spawn(read);
        let written = write(rx);
        (reading.join(), written)
    });
    drop(writer);
    written?;
    let lost = read.map_err(|_| std::io::Error::other("the reading thread ended"))??;
    part.finish()?;
    Ok(Made { path: out, lost })
}

/// A folder that is written and goes away if it does not get its name.
struct Unfinished(PathBuf);

impl Drop for Unfinished {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn pictures(
    reader: &mut Reader,
    f: &Footage,
    [from, to]: [u32; 2],
    dir: &Path,
    progress: &mut dyn FnMut(u64, u64) -> bool,
) -> Result<Made, ExportError> {
    let first = Path::new(&f.path);
    let none = || std::io::Error::other(format!("{} has no number", f.path));
    let (before, ..) = frame_number(first).ok_or_else(none)?;
    let before = Path::new(&before).file_name().unwrap_or_default();
    let before = before.to_string_lossy();
    let name = before.trim_end_matches(['_', '.', '-', ' ']);
    let folder = free(dir, if name.is_empty() { "pictures" } else { name }, "");
    let half = folder.with_file_name(format!(
        "{}.part-{}",
        folder.file_name().unwrap_or_default().to_string_lossy(),
        std::process::id()
    ));
    std::fs::create_dir_all(&half)?;
    let half = Unfinished(half);
    let all = u64::from(to.saturating_sub(from)) + 1;
    let mut lost = 0;
    if !progress(0, all) {
        return Err(ExportError::Stopped);
    }
    for n in from..=to {
        let path = sequence_frame_path(first, n).ok_or_else(none)?;
        let name = path.file_name().unwrap_or_default().to_owned();
        match reader.read(u64::from(n - from)) {
            Ok(p) => {
                let to = half.0.join(&name).with_extension("exr");
                let size = || std::io::Error::other("size of a picture");
                image::ImageBuffer::<image::Rgba<f32>, _>::from_raw(p.width, p.height, p.px)
                    .ok_or_else(size)?
                    .save(&to)
                    .map_err(|e| report::picture(to.clone(), e))?;
            }
            Err(e) => {
                lost += 1;
                if lost == all {
                    return Err(e);
                }
            }
        }
        if !progress(u64::from(n - from) + 1, all) {
            return Err(ExportError::Stopped);
        }
    }
    std::fs::rename(&half.0, &folder)?;
    let name = first.file_name().unwrap_or_default();
    let path = folder.join(name).with_extension("exr");
    Ok(Made { path, lost })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_copy_fits_the_screen_and_is_half_at_most() {
        assert_eq!(parts(1280, 720), 2);
        assert_eq!(parts(3840, 2160), 2);
        assert_eq!(parts(4096, 2160), 4);
        assert_eq!(parts(2160, 3840), 2);
        assert_eq!(parts(8192, 4320), 8);
        assert_eq!([side(1279, 2), side(2, 2), side(1, 8)], [640, 2, 2]);
    }

    #[test]
    fn a_pixel_is_the_mean_of_what_it_covers() {
        // Three columns into two: one and a half each.
        let px: Vec<f32> = [0.0, 0.6, 0.9]
            .into_iter()
            .flat_map(|v| [v, v, v, 1.0])
            .collect();
        let out = smaller(&px, [3, 1], [2, 1], false, false);
        assert!((out[0] - 0.2).abs() < 1e-5, "{out:?}");
        assert!((out[4] - 0.8).abs() < 1e-5, "{out:?}");
        assert!((out[3] - 1.0).abs() < 1e-5);
    }

    #[test]
    fn clear_pixels_do_not_colour_an_edge() {
        let px = [1.0, 0.5, 0.0, 1.0, 0.0, 0.0, 1.0, 0.0];
        let out = smaller(&px, [2, 1], [1, 1], true, false);
        assert_eq!(out, [1.0, 0.5, 0.0, 0.5]);
    }

    #[test]
    fn fields_stay_apart() {
        let px: Vec<f32> = (0..16)
            .flat_map(|y| [if y % 2 == 0 { 1.0 } else { 0.0 }; 4])
            .collect();
        let out = smaller(&px, [1, 16], [1, 8], false, true);
        for (y, p) in out.chunks_exact(4).enumerate() {
            assert!((p[0] - (1 - y % 2) as f32).abs() < 1e-5, "{y}: {p:?}");
        }
        let mixed = smaller(&px, [1, 16], [1, 8], false, false);
        assert!(mixed.iter().all(|v| (v - 0.5).abs() < 1e-5));
    }

    #[test]
    fn uneven_frames_get_the_rate_most_of_them_have() {
        let mut t = vec![0.0];
        for i in 1..50 {
            let gap = if i % 10 == 0 { 0.2 } else { 1001.0 / 30_000.0 };
            t.push(t[i - 1] + gap);
        }
        assert_eq!(even_rate(&t, [9, 1]), [30_000, 1001]);
        assert_eq!(even_rate(&[0.0], [9, 1]), [9, 1]);
        assert_eq!(even_rate(&[0.0, 0.08, 0.16], [9, 1]), [12_500, 1000]);
    }
}
