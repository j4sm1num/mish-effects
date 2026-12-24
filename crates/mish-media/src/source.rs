// SPDX-License-Identifier: GPL-3.0-only
//! Footage timing: which frame, field and audio sample play at a source time.
//!
//! Source time 0 is the file's first frame. The rules, applied in order:
//! 1. Looping: a footage item that plays `loops` times wraps source time into one pass.
//! 2. Frame rate: a conformed rate (Interpret Footage) numbers frames at that rate, so
//!    frame `n` plays at `n / rate`. Otherwise the file's own timing decides: an exact
//!    rate for constant-rate video, the recorded frame times for variable-rate video.
//! 3. Fields: separated fields play at twice the frame rate, each field as a picture.
//! 4. Times before the first frame show the first frame, times after the last show the
//!    last (Time Remap can reach both).
//!
//! Audio is not conformed: it keeps the file's own timing, as a conformed frame rate is
//! a statement about the pictures.

use crate::proto::{MediaInfo, VideoInfo};
use mish_core::Id;
use mish_core::layer::{Layer, LayerKind, props};
use mish_core::project::{AlphaMode, CompSettings, FieldMode, Footage, FootageMeta};
use mish_core::property::path;
use mish_core::time::{FLICKS_PER_SECOND, FrameRate, Time};
use mish_core::value::Value;
use std::path::Path;

/// Allowance for `f64` rounding of times that sit exactly on a frame boundary.
const EPS_FRAMES: f64 = 1e-9;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Field {
    Top,
    Bottom,
}

/// The picture to show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Pick {
    pub frame: u64,
    /// Which field of the frame, when fields are separated.
    pub field: Option<Field>,
}

fn rate_f64(r: [u32; 2]) -> f64 {
    if r[0] == 0 || r[1] == 0 {
        0.0
    } else {
        f64::from(r[0]) / f64::from(r[1])
    }
}

/// Seconds one pass of the pictures lasts under this interpretation.
pub fn video_duration(info: &VideoInfo, footage: &Footage) -> f64 {
    if let Some(r) = footage.frame_rate {
        return info.frames as f64 / r.as_f64();
    }
    let rate = rate_f64(info.rate);
    match (&info.times, rate > 0.0) {
        (Some(t), true) if !t.is_empty() => t[t.len() - 1] + 1.0 / rate,
        (_, true) => info.frames as f64 / rate,
        _ => 0.0,
    }
}

fn wrap(seconds: f64, pass: f64, loops: u32) -> f64 {
    if pass > 0.0 && seconds >= pass && seconds < pass * f64::from(loops.max(1)) {
        seconds.rem_euclid(pass)
    } else {
        seconds
    }
}

/// The frame (and field) of `info` that `footage` shows at `seconds` of source time.
pub fn pick(info: &VideoInfo, footage: &Footage, seconds: f64) -> Pick {
    let last = info.frames.saturating_sub(1);
    if info.still || info.frames <= 1 {
        return Pick {
            frame: 0,
            field: None,
        };
    }
    let s = wrap(seconds, video_duration(info, footage), footage.loops);
    let conform = footage.frame_rate.map(FrameRate::as_f64);
    let rate = conform.unwrap_or_else(|| rate_f64(info.rate));
    if footage.fields != FieldMode::Off && rate > 0.0 {
        let f = (s * 2.0 * rate + EPS_FRAMES).floor().max(0.0) as u64;
        let frame = (f / 2).min(last);
        let first = f.is_multiple_of(2);
        let top = first == (footage.fields == FieldMode::UpperFirst);
        return Pick {
            frame,
            field: Some(if top { Field::Top } else { Field::Bottom }),
        };
    }
    let frame = match (&info.times, conform) {
        (Some(times), None) if !times.is_empty() => {
            // The last frame that starts at or before `s`.
            let i = times.partition_point(|t| *t <= s + 1e-9);
            i.saturating_sub(1) as u64
        }
        _ if rate > 0.0 => (s * rate + EPS_FRAMES).floor().max(0.0) as u64,
        _ => 0,
    };
    Pick {
        frame: frame.min(last),
        field: None,
    }
}

/// The audio sample at `rate` Hz that plays at `seconds` of source time. Not clamped:
/// samples outside the file are silence.
pub fn audio_sample(info: &MediaInfo, footage: &Footage, seconds: f64, rate: u32) -> i64 {
    let pass = info.audio.as_ref().map_or(0.0, |a| a.duration);
    let pass = info.video.as_ref().filter(|v| !v.still).map_or(pass, |v| {
        video_duration(
            v,
            &Footage {
                frame_rate: None,
                ..footage.clone()
            },
        )
    });
    let s = wrap(seconds, pass, footage.loops);
    (s * f64::from(rate)).floor() as i64
}

pub use mish_core::frames::{frame_number, sequence_frame_path};

/// The numbers of the sequence that is opened for footage; none for one file. A movie can
/// be the proxy of a sequence.
pub fn opened_sequence(f: &Footage) -> Option<[u32; 2]> {
    let proxy = f.proxy.as_ref().filter(|_| f.use_proxy);
    let one = proxy.is_some_and(|p| !mish_core::frames::is_picture(Path::new(p)));
    f.sequence.filter(|_| !one)
}

/// The footage item for a file just opened: its interpretation from what the file says.
/// `managed` is true in a colour-managed project, where the file's colour tags are used.
pub fn footage_for(
    file: &str,
    sequence: Option<[u32; 2]>,
    info: &MediaInfo,
    managed: bool,
) -> Footage {
    let mut footage = Footage::file(file);
    footage.sequence = sequence;
    footage.meta = Some(meta(info));
    if let Some(v) = &info.video {
        footage.pixel_aspect = pixel_aspect(v);
        if managed {
            footage.color_space = suggest_color_space(v)
                .or(Some(usual_color_space(file)))
                .map(str::to_owned);
        }
        if v.alpha {
            footage.alpha = AlphaMode::Straight;
        }
    }
    footage
}

/// A layer showing footage `item` in a composition: centred, as long as the footage
/// (or the composition, for stills and longer footage), with sound if it has any.
pub fn footage_layer(name: &str, item: Id, f: &Footage, comp: &CompSettings) -> Layer {
    let len = f.length().map_or(comp.duration, |l| l.min(comp.duration));
    let m = f.meta.as_ref();
    let (w, h) = m.map_or((0, 0), |m| (m.width, m.height));
    // In pixels of the composition, which can be of another shape.
    let wide = f64::from(w) * f.pixel_ratio() / comp.pixel_ratio();
    let mut layer = Layer::new(name, LayerKind::Footage { item }, Time::ZERO, len);
    let t = |n: &str| path(&[props::TRANSFORM, n]);
    if let Some(p) = layer.props.get_mut(&t(props::ANCHOR)) {
        p.value = Value::Vec3([wide / 2.0, f64::from(h) / 2.0, 0.0]);
    }
    if let Some(p) = layer.props.get_mut(&t(props::POSITION)) {
        p.value = Value::Vec3([
            f64::from(comp.width) / 2.0,
            f64::from(comp.height) / 2.0,
            0.0,
        ]);
    }
    if m.is_some_and(|m| m.has_audio) {
        layer = layer.with_audio();
    }
    layer
}

/// What to record in the project about a file just imported.
pub fn meta(info: &MediaInfo) -> FootageMeta {
    let v = info.video.as_ref();
    let rate = v
        .and_then(|v| FrameRate::new(v.rate[0], v.rate[1]).ok())
        .unwrap_or(FrameRate::FPS_30);
    let (w, h) = v.map_or((0, 0), |v| {
        if v.rotation % 180 == 90 {
            (v.height, v.width)
        } else {
            (v.width, v.height)
        }
    });
    let secs = if v.is_some_and(|v| v.still) {
        0.0
    } else {
        info.duration.max(0.0)
    };
    FootageMeta {
        width: w,
        height: h,
        frames: v.map_or(0, |v| v.frames),
        frame_rate: rate,
        duration: Time((secs * FLICKS_PER_SECOND as f64).round() as i64),
        has_video: v.is_some(),
        has_audio: info.audio.is_some(),
        still: v.is_some_and(|v| v.still),
    }
}

/// The colour space of the built-in ACES studio configs that matches a file's colour
/// tags, when the tags say enough (H.273 code points). For untagged files see
/// [`usual_color_space`].
pub fn suggest_color_space(v: &VideoInfo) -> Option<&'static str> {
    const BT709: u8 = 1;
    const BT2020: u8 = 9;
    const P3_D65: u8 = 12;
    let c = v.color;
    Some(match (c.primaries, c.transfer) {
        (BT2020, 16) => "Rec.2100-PQ - Display",
        (BT2020, 18) => "Rec.2100-HLG - Display",
        (BT709, 13) => "sRGB Encoded Rec.709 (sRGB)",
        (P3_D65, 13) => "sRGB Encoded P3-D65",
        (BT709, 8) => "Linear Rec.709 (sRGB)",
        (BT2020, 8) => "Linear Rec.2020",
        (P3_D65, 8) => "Linear P3-D65",
        // BT.709, BT.601 and BT.2020 SDR transfer: video meant for a BT.1886 display.
        (BT709 | 5 | 6 | 2, 1 | 6 | 14 | 15) if c.primaries == BT709 => {
            "Rec.1886 Rec.709 - Display"
        }
        _ => return None,
    })
}

/// The colour space files of this kind have when they do not say: linear light in EXR and
/// HDR pictures, sRGB in others, and video meant for a BT.1886 display.
pub fn usual_color_space(file: &str) -> &'static str {
    let path = Path::new(file);
    let ext = path.extension().unwrap_or_default();
    if ["exr", "hdr"].iter().any(|e| ext.eq_ignore_ascii_case(e)) {
        "Linear Rec.709 (sRGB)"
    } else if mish_core::frames::is_picture(path) {
        "sRGB Encoded Rec.709 (sRGB)"
    } else {
        "Rec.1886 Rec.709 - Display"
    }
}

/// Pixel aspect ratio of a file in lowest terms; 1/1 when unknown.
pub fn pixel_aspect(info: &VideoInfo) -> [u32; 2] {
    let [a, b] = info.sample_aspect;
    if a == 0 || b == 0 {
        return [1, 1];
    }
    let g = gcd(a, b);
    [a / g, b / g]
}

fn gcd(a: u32, b: u32) -> u32 {
    if b == 0 { a } else { gcd(b, a % b) }
}

/// Keeps one field of an RGBA picture and fills the other field's lines by
/// interpolating between their neighbours.
pub fn separate_field(rgba: &mut [f32], width: u32, height: u32, field: Field) {
    let w4 = width as usize * 4;
    let h = height as usize;
    if h < 2 || rgba.len() != w4 * h {
        return;
    }
    let keep = match field {
        Field::Top => 0,
        Field::Bottom => 1,
    };
    for y in (0..h).filter(|y| y % 2 != keep) {
        let above = y.checked_sub(1);
        let below = (y + 1 < h).then_some(y + 1);
        match (above, below) {
            (Some(a), Some(b)) => {
                for i in 0..w4 {
                    rgba[y * w4 + i] = 0.5 * (rgba[a * w4 + i] + rgba[b * w4 + i]);
                }
            }
            (Some(n), None) | (None, Some(n)) => {
                rgba.copy_within(n * w4..(n + 1) * w4, y * w4);
            }
            (None, None) => {}
        }
    }
}

/// Turns an RGBA picture by a multiple of 90° clockwise. Returns the new size.
pub fn rotate(rgba: &[f32], width: u32, height: u32, degrees: u16) -> (Vec<f32>, u32, u32) {
    let (w, h) = (width as usize, height as usize);
    // What the file says may be more than one turn.
    let degrees = degrees % 360;
    let (nw, nh) = if degrees % 180 == 90 { (h, w) } else { (w, h) };
    let mut out = vec![0.0; rgba.len()];
    for y in 0..h {
        for x in 0..w {
            let (nx, ny) = match degrees {
                90 => (h - 1 - y, x),
                180 => (w - 1 - x, h - 1 - y),
                270 => (y, w - 1 - x),
                _ => (x, y),
            };
            let s = (y * w + x) * 4;
            let d = (ny * nw + nx) * 4;
            out[d..d + 4].copy_from_slice(&rgba[s..s + 4]);
        }
    }
    (out, nw as u32, nh as u32)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frame::ColorDesc;
    use crate::proto::FieldOrder;

    fn video(frames: u64, rate: [u32; 2], times: Option<Vec<f64>>) -> VideoInfo {
        VideoInfo {
            codec: "h264".into(),
            width: 64,
            height: 48,
            sample_aspect: [1, 1],
            frames,
            rate,
            times,
            still: false,
            pix_fmt: "yuv420p".into(),
            bits: 8,
            alpha: false,
            color: ColorDesc::default(),
            field_order: FieldOrder::Progressive,
            rotation: 0,
            hardware: None,
        }
    }

    #[test]
    fn a_layer_is_centred_whatever_the_shape_of_its_pixels() {
        let mut f = Footage::file("dv.mov");
        f.pixel_aspect = [16, 11];
        f.meta = Some(meta(&MediaInfo {
            video: Some(video(25, [25, 1], None)),
            ..Default::default()
        }));
        let mut comp = CompSettings {
            width: 100,
            height: 100,
            pixel_aspect: [1, 1],
            frame_rate: FrameRate::FPS_25,
            duration: Time(FLICKS_PER_SECOND),
            start_time: Time::ZERO,
            background: [0.0; 3],
            motion_blur: Default::default(),
        };
        let anchor = |c: &CompSettings| {
            let l = footage_layer("l", Id(1), &f, c);
            let p = l.props.get(&path(&[props::TRANSFORM, props::ANCHOR]));
            p.expect("an anchor").value.components()[0]
        };
        assert!((anchor(&comp) - 32.0 * 16.0 / 11.0).abs() < 1e-9);
        comp.pixel_aspect = [16, 11];
        assert!((anchor(&comp) - 32.0).abs() < 1e-9);
    }

    #[test]
    fn files_that_do_not_say_get_the_usual_colour_space() {
        let v = VideoInfo {
            color: ColorDesc::default(),
            ..video(1, [0, 0], None)
        };
        let info = MediaInfo {
            video: Some(v),
            ..Default::default()
        };
        let space = |file: &str, managed| footage_for(file, None, &info, managed).color_space;
        assert_eq!(space("a.PNG", false), None);
        let of = |file: &str| space(file, true).expect("a space");
        assert_eq!(of("a.PNG"), "sRGB Encoded Rec.709 (sRGB)");
        assert_eq!(of("a.Exr"), "Linear Rec.709 (sRGB)");
        assert_eq!(of("a.mov"), "Rec.1886 Rec.709 - Display");
    }

    fn at(v: &VideoInfo, f: &Footage, s: f64) -> u64 {
        pick(v, f, s).frame
    }

    #[test]
    fn ntsc_frames_land_exactly() {
        let v = video(1_000_000, [30000, 1001], None);
        let f = Footage::file("a.mov");
        let r = FrameRate::FPS_29_97;
        for n in [0, 1, 2, 1000, 17_982, 999_999] {
            let t = r.frame_to_time(n).as_seconds_f64();
            assert_eq!(at(&v, &f, t), n as u64, "frame {n}");
            let before = r.frame_to_time(n).flicks() - 1;
            if n > 0 {
                assert_eq!(at(&v, &f, Time(before).as_seconds_f64()), n as u64 - 1);
            }
        }
    }

    #[test]
    fn variable_rate_uses_recorded_times() {
        let v = video(4, [30, 1], Some(vec![0.0, 0.05, 0.06, 0.2]));
        let f = Footage::file("phone.mov");
        assert_eq!(at(&v, &f, 0.0), 0);
        assert_eq!(at(&v, &f, 0.0499), 0);
        assert_eq!(at(&v, &f, 0.05), 1);
        assert_eq!(at(&v, &f, 0.1), 2);
        assert_eq!(at(&v, &f, 5.0), 3);
        assert_eq!(at(&v, &f, -1.0), 0);
        // Conforming ignores the recorded times.
        let c = Footage {
            frame_rate: Some(FrameRate::FPS_25),
            ..f
        };
        assert_eq!(at(&v, &c, 0.08), 2);
    }

    #[test]
    fn loops_wrap_then_hold() {
        let v = video(10, [10, 1], None);
        let f = Footage {
            loops: 3,
            ..Footage::file("a.mov")
        };
        assert_eq!(at(&v, &f, 0.95), 9);
        assert_eq!(at(&v, &f, 1.0), 0);
        assert_eq!(at(&v, &f, 2.35), 3);
        assert_eq!(at(&v, &f, 3.5), 9);
    }

    #[test]
    fn fields_play_at_double_rate() {
        let v = video(10, [25, 1], None);
        let upper = Footage {
            fields: FieldMode::UpperFirst,
            ..Footage::file("i.mov")
        };
        let p = |s| pick(&v, &upper, s);
        assert_eq!(p(0.0).field, Some(Field::Top));
        assert_eq!(p(0.02).field, Some(Field::Bottom));
        assert_eq!(p(0.02).frame, 0);
        assert_eq!(p(0.04).frame, 1);
        let lower = Footage {
            fields: FieldMode::LowerFirst,
            ..upper
        };
        assert_eq!(pick(&v, &lower, 0.0).field, Some(Field::Bottom));
    }

    #[test]
    fn colour_tags_pick_a_space() {
        let mut v = video(1, [25, 1], None);
        assert_eq!(suggest_color_space(&v), None);
        v.color.primaries = 1;
        v.color.transfer = 1;
        assert_eq!(suggest_color_space(&v), Some("Rec.1886 Rec.709 - Display"));
        v.color.primaries = 9;
        v.color.transfer = 18;
        assert_eq!(suggest_color_space(&v), Some("Rec.2100-HLG - Display"));
    }

    #[test]
    fn a_movie_can_stand_in_for_a_sequence() {
        let mut f = Footage::file("s_01.exr");
        f.sequence = Some([1, 9]);
        f.proxy = Some("small.mov".into());
        assert_eq!(opened_sequence(&f), Some([1, 9]), "not used");
        f.use_proxy = true;
        assert_eq!(opened_sequence(&f), None);
        f.proxy = Some("small_01.jpg".into());
        assert_eq!(opened_sequence(&f), Some([1, 9]));
    }

    #[test]
    fn sequence_names_keep_padding() {
        let p = Path::new("/shots/a1/plate_0007.exr");
        assert_eq!(
            sequence_frame_path(p, 12).unwrap(),
            Path::new("/shots/a1/plate_0012.exr")
        );
        assert_eq!(
            sequence_frame_path(Path::new("f9.png"), 10).unwrap(),
            Path::new("f10.png")
        );
        assert!(sequence_frame_path(Path::new("still.png"), 1).is_none());
        // Letters of more than one byte before the number.
        assert_eq!(
            sequence_frame_path(Path::new("/кадры/кадр0001.png"), 12).unwrap(),
            Path::new("/кадры/кадр0012.png")
        );
        assert_eq!(
            sequence_frame_path(Path::new("場面_07.exr"), 8).unwrap(),
            Path::new("場面_08.exr")
        );
    }

    #[test]
    fn field_lines_are_interpolated() {
        let mut px: Vec<f32> = (0..4).flat_map(|y| [y as f32; 4]).collect();
        separate_field(&mut px, 1, 4, Field::Top);
        assert_eq!(
            px.chunks(4).map(|p| p[0]).collect::<Vec<_>>(),
            [0.0, 1.0, 2.0, 2.0]
        );
    }

    #[test]
    fn rotation_moves_corners() {
        // 2 × 1: red then green.
        let px = [1.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 1.0];
        let (r, w, h) = rotate(&px, 2, 1, 90);
        assert_eq!((w, h), (1, 2));
        assert_eq!(&r[..4], &px[..4]);
        let (r, _, _) = rotate(&px, 2, 1, 180);
        assert_eq!(&r[..4], &px[4..]);
        // More than a turn, from a damaged file, of a picture that is taller than wide.
        assert_eq!(rotate(&px, 1, 2, 450), rotate(&px, 1, 2, 90));
    }
}
