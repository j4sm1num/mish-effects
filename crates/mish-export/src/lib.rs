// SPDX-License-Identifier: GPL-3.0-only
//! Writing a composition to files: movies through the media helper's encoders, PNG and
//! EXR sequences, moving pictures, WAV. Shared by the command line tool and the window's render queue.
#![forbid(unsafe_code)]

mod film;
mod flow;
mod layers;
mod lottie;
mod part;
pub mod proxy;
mod report;
mod run;
mod size;
mod work;

pub use lottie::{lottie, write_lottie};
use mish_core::layer::LayerKind;
use mish_core::{Comp, Id, Layer, Project};
use mish_media::proto::{AudioCodec, VideoCodec};
use mish_render::Engine;
pub use report::{Broken, ExportError, Report, Unfit, Unread, Warning, Wrote};
pub use run::{export_all, number_at};
pub use size::room_needed;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
pub use work::{forget, waits};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Movie(VideoCodec),
    Png8,
    Png16,
    Exr,
    /// With every layer of the composition beside the finished picture.
    ExrLayers,
    Wav,
}

/// Every format by its name on the command line.
pub const KINDS: [(&str, Kind); 24] = [
    ("h264", Kind::Movie(VideoCodec::H264)),
    ("hevc", Kind::Movie(VideoCodec::Hevc)),
    ("hevc10", Kind::Movie(VideoCodec::HevcTen)),
    ("av1", Kind::Movie(VideoCodec::Av1)),
    ("vp9", Kind::Movie(VideoCodec::Vp9)),
    ("prores422proxy", Kind::Movie(VideoCodec::ProResProxy)),
    ("prores422lt", Kind::Movie(VideoCodec::ProResLt)),
    ("prores422", Kind::Movie(VideoCodec::ProRes422)),
    ("prores422hq", Kind::Movie(VideoCodec::ProRes422Hq)),
    ("prores4444", Kind::Movie(VideoCodec::ProRes4444)),
    ("prores4444xq", Kind::Movie(VideoCodec::ProRes4444Xq)),
    ("dnxhrlb", Kind::Movie(VideoCodec::DnxhrLb)),
    ("dnxhrsq", Kind::Movie(VideoCodec::DnxhrSq)),
    ("dnxhrhq", Kind::Movie(VideoCodec::DnxhrHq)),
    ("dnxhrhqx", Kind::Movie(VideoCodec::DnxhrHqx)),
    ("dnxhr444", Kind::Movie(VideoCodec::Dnxhr444)),
    ("gif", Kind::Movie(VideoCodec::Gif)),
    ("apng", Kind::Movie(VideoCodec::Apng)),
    ("webp", Kind::Movie(VideoCodec::Webp)),
    ("png", Kind::Png8),
    ("png16", Kind::Png16),
    ("exr", Kind::Exr),
    ("exrlayers", Kind::ExrLayers),
    ("wav", Kind::Wav),
];

pub fn kind(name: &str) -> Option<Kind> {
    KINDS.iter().find(|(n, _)| *n == name).map(|(_, k)| *k)
}

/// Footage items used by `comp`, nested compositions included.
pub fn used_footage(project: &Project, comp: Id) -> Vec<Id> {
    let mut out = Vec::new();
    for c in used_comps(project, comp, |_| true) {
        for l in c.layers.values() {
            if let LayerKind::Footage { item } = l.kind
                && !out.contains(&item)
            {
                out.push(item);
            }
        }
    }
    out
}

/// `comp` and the compositions nested in it through layers that `through` accepts, each once.
pub fn used_comps(project: &Project, comp: Id, through: fn(&Layer) -> bool) -> Vec<&Comp> {
    let (mut seen, mut open) = (BTreeSet::new(), vec![comp]);
    let mut out = Vec::new();
    while let Some(id) = open.pop() {
        if let Some(c) = project.comp(id).filter(|_| seen.insert(id)) {
            open.extend(c.layers.values().filter_map(|l| match l.kind {
                LayerKind::Comp { item } if through(l) => Some(item),
                _ => None,
            }));
            out.push(c);
        }
    }
    out
}

/// A file that a render writes.
#[derive(Clone, Debug)]
pub struct Output {
    pub out: PathBuf,
    pub kind: Kind,
    /// As in [`Export`].
    pub audio: Option<Option<AudioCodec>>,
    pub transparent: Option<bool>,
}

/// What all the files of a render have in common.
#[derive(Clone, Copy, Debug)]
pub struct How {
    pub from: i64,
    pub to: i64,
    pub hardware: bool,
    pub allow_missing: bool,
}

/// What whoever hears about the progress of a render wants of it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Go {
    On,
    /// End it here. The beginning of a film is kept if no other file has its name.
    Stop,
    /// End it here, to go on another time.
    Leave,
}

#[derive(Clone, Debug)]
pub struct Export {
    pub kind: Kind,
    pub from: i64,
    pub to: i64,
    pub hardware: bool,
    /// For movies: `None` decides from the composition.
    pub audio: Option<Option<AudioCodec>>,
    /// Leave the background of the composition out, if the format says how opaque a pixel is.
    /// `None` decides from the format.
    pub transparent: Option<bool>,
    /// Render even when some footage cannot be read: those layers come out empty.
    pub allow_missing: bool,
}

impl Kind {
    /// What stands in the way of writing `c` like this. Known before anything is rendered.
    pub fn unfit(self, c: &Comp) -> Option<Unfit> {
        let (w, h) = (c.settings.width, c.settings.height);
        let Kind::Movie(codec) = self else {
            return None;
        };
        match codec {
            // Their colour has half the resolution of the picture.
            VideoCodec::H264 | VideoCodec::Hevc | VideoCodec::HevcTen | VideoCodec::Av1 => {
                (w % 2 == 1 || h % 2 == 1).then_some(Unfit::OddSides(w, h))
            }
            VideoCodec::DnxhrLb
            | VideoCodec::DnxhrSq
            | VideoCodec::DnxhrHq
            | VideoCodec::DnxhrHqx
            | VideoCodec::Dnxhr444 => {
                let [least_w, least_h] = DNXHR_LEAST;
                (w < least_w || h < least_h).then_some(Unfit::TooSmall(least_w, least_h))
            }
            VideoCodec::Webp => (w.max(h) > WEBP_MOST).then_some(Unfit::TooLarge(WEBP_MOST)),
            _ => None,
        }
    }

    /// Whether the format says how opaque a pixel is.
    pub fn alpha(self) -> bool {
        match self {
            Kind::Movie(c) => c.alpha(),
            Kind::Wav => false,
            Kind::Png8 | Kind::Png16 | Kind::Exr | Kind::ExrLayers => true,
        }
    }

    /// Whether the background is left out if nothing else was asked for: of films that are
    /// chosen for their alpha.
    pub fn usually_transparent(self) -> bool {
        matches!(self, Kind::Movie(c) if c.alpha() && !c.is_picture())
    }

    /// Whether every frame is a file of its own, with its number in the name.
    pub fn is_sequence(self) -> bool {
        matches!(self, Kind::Png8 | Kind::Png16 | Kind::Exr | Kind::ExrLayers)
    }

    /// The sound of a movie in such a file, if nothing else was asked for.
    pub fn usual_audio(self, extension: &str) -> Option<AudioCodec> {
        match (self, extension) {
            (Kind::Movie(c), _) if c.is_picture() => None,
            (Kind::Movie(_), "mov") => Some(AudioCodec::Pcm24),
            (Kind::Movie(_), "webm") => Some(AudioCodec::Opus),
            (Kind::Movie(_), _) => Some(AudioCodec::Aac),
            _ => None,
        }
    }
}

/// The smallest picture that DNxHR is defined for.
const DNXHR_LEAST: [u32; 2] = [256, 120];
/// The largest side of a WebP.
const WEBP_MOST: u32 = 16_383;

/// Render and write `comp` of `project` as `x` says: [`export_all`] to one file, with a
/// `progress` that says no to stop.
pub fn export(
    engine: &mut Engine,
    project: &Project,
    comp: Id,
    out: &Path,
    x: &Export,
    progress: &mut dyn FnMut(i64, i64) -> bool,
) -> Result<Report, ExportError> {
    let file = Output {
        out: out.to_path_buf(),
        kind: x.kind,
        audio: x.audio,
        transparent: x.transparent,
    };
    let how = How {
        from: x.from,
        to: x.to,
        hardware: x.hardware,
        allow_missing: x.allow_missing,
    };
    let mut go = |done, all| {
        if progress(done, all) {
            Go::On
        } else {
            Go::Stop
        }
    };
    let all = export_all(engine, project, comp, &[file], &how, &mut go)?;
    all.into_iter().next().ok_or(ExportError::NoComp)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn kinds_by_name() {
        assert_eq!(kind("h264"), Some(Kind::Movie(VideoCodec::H264)));
        assert_eq!(kind("png16"), Some(Kind::Png16));
        assert_eq!(kind("gif"), Some(Kind::Movie(VideoCodec::Gif)));
        assert_eq!(kind("avi"), None);
        // Each has a name, and one.
        for c in VideoCodec::ALL {
            let named = KINDS.iter().filter(|(_, k)| *k == Kind::Movie(c));
            assert_eq!(named.count(), 1, "{c:?}");
        }
    }
}
