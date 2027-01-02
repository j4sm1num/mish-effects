// SPDX-License-Identifier: GPL-3.0-only
//! The project, its folders, its footage and its compositions, without their layers.

use super::file;
use super::keys::{Clock, fraction, rate};
use super::layers::Here;
use super::{Item, Place, Reader, Source, What, clean};
use mish_core::frames::{frame_number, is_picture};
use mish_core::layer::Marker;
use mish_core::project::{
    AlphaMode, BitDepth, FieldMode, Footage, FootageMeta, Guide, MAX_COMP_SIDE, MotionBlur,
    ProjectSettings,
};
use mish_core::time::FLICKS_PER_SECOND;
use mish_core::{Command, CompSettings, FrameRate, Id, Project, Time};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// A file that the project shows, and where it is now.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wanted {
    pub path: PathBuf,
    /// The numbers of the first and the last picture of a sequence, whose first file this is.
    pub sequence: Option<[u32; 2]>,
    /// How fast a sequence plays.
    pub rate: FrameRate,
    /// Whether it is there.
    pub there: bool,
    pub proxy: Option<PathBuf>,
}

/// The parts of a path of any system, without what it begins with.
fn parts(path: &str) -> Vec<&str> {
    let all = path.split(['/', '\\']);
    all.filter(|p| !p.is_empty() && *p != "." && *p != ".." && !p.ends_with(':'))
        .collect()
}

/// Where a file of the project is now: where it was, or at the same place from the folder
/// `beside` as it had from that of the project, which was `folder`.
fn find(path: &str, folder: &str, beside: &Path) -> (PathBuf, bool) {
    let old = PathBuf::from(path);
    if old.is_absolute() && old.exists() {
        return (old, true);
    }
    let (all, from) = (parts(path), parts(folder));
    let within = !from.is_empty() && all.starts_with(&from);
    let moved = beside.join(
        all[if within { from.len() } else { 0 }..]
            .iter()
            .collect::<PathBuf>(),
    );
    let there = within && moved.exists();
    // A path of another system is no path here: its end helps to look for the file.
    match there || !old.is_absolute() {
        true => (moved, there),
        false => (old, false),
    }
}

/// The numbers of a sequence that begins with the file `path` and has as many pictures as fit in
/// the time it plays. The script does not say what is a sequence: it is a picture that moves.
fn sequence(f: &file::Footage, path: &Path) -> Option<[u32; 2]> {
    if f.is_still || !is_picture(path) {
        return None;
    }
    let first: u32 = frame_number(path)?.1.parse().ok()?;
    let count = (f.duration / f64::from(f.loops.max(1)) * f.frame_rate).round();
    let last = f64::from(first) + count.max(1.0) - 1.0;
    Some([first, last as u32])
}

impl Source {
    /// The files the project shows, in the order that [`Source::convert`] wants them in. `beside`
    /// is the folder that the file of the project is in now.
    pub fn wanted(&self, beside: &Path) -> Vec<Wanted> {
        let place = |p: &str| find(p, &self.head.folder, beside);
        let of = |f: &file::Footage| {
            let (path, there) = place(f.file.as_deref()?);
            Some(Wanted {
                sequence: sequence(f, &path),
                rate: rate(f.frame_rate),
                path,
                there,
                proxy: f.proxy.as_deref().map(|p| place(p).0),
            })
        };
        self.footage.iter().filter_map(of).collect()
    }
}

fn seconds(s: f64) -> Time {
    let most = Time::MAX.0 as f64;
    Time((s * FLICKS_PER_SECOND as f64).round().clamp(0.0, most) as i64)
}

/// What is known of a file that cannot be read.
fn told(f: &file::Footage, w: &Wanted) -> Footage {
    let own = rate(f.frame_rate);
    let once = f.duration / f64::from(f.loops.max(1));
    Footage {
        sequence: w.sequence,
        meta: Some(FootageMeta {
            width: f.width.min(MAX_COMP_SIDE),
            height: f.height.min(MAX_COMP_SIDE),
            frames: match f.is_still {
                true => 1,
                false => (once * own.as_f64()).round() as u64,
            },
            frame_rate: own,
            duration: seconds(once),
            has_video: f.has_video,
            has_audio: f.has_audio,
            still: f.is_still,
            sounds: Vec::new(),
            layers: Vec::new(),
        }),
        ..Footage::file(w.path.to_string_lossy())
    }
}

/// Which of the first five frames begins the cycle of film in video: W is a frame of one
/// picture, S one of two, and the cycle is WWSSW.
fn pulldown(name: &str) -> Option<u8> {
    Some(match name.get(..5)? {
        "WWSSW" => 0,
        "WWWSS" => 1,
        "SWWWS" => 2,
        "SSWWW" => 3,
        "WSSWW" => 4,
        _ => return None,
    })
}

/// The label of a layer or a marker. There are sixteen there and eight here.
pub fn label(there: u8) -> u8 {
    match there {
        0 => 0,
        n => (n - 1) % 8 + 1,
    }
}

impl<'a> Reader<'a> {
    pub fn settings(&mut self, head: &file::Head, project: &Project) {
        let own = ProjectSettings {
            bit_depth: match head.bits_per_channel {
                16 => BitDepth::Sixteen,
                32 => BitDepth::ThirtyTwo,
                _ => BitDepth::Eight,
            },
            working_space: None,
            linear_blending: head.linear_blending,
        };
        let at = Place::of(&head.name);
        if !matches!(head.working_space.as_str(), "" | "None") {
            self.book
                .note(What::Profile, &head.working_space, at.clone());
        }
        let now = &project.settings;
        if project.items.is_empty() {
            self.commands
                .push(Command::SetProjectSettings { settings: own });
        } else if own.bit_depth != now.bit_depth || own.linear_blending != now.linear_blending {
            self.book.note(What::Settings, "", at);
        }
    }

    fn comment(&mut self, comment: &str, at: Place) {
        if !comment.is_empty() {
            self.book.note(What::Comment, "", at);
        }
    }

    /// Folders with nothing but solids in them stay away, as the solids do.
    pub fn folders(
        &mut self,
        all: &[file::Folder],
        footage: &[file::Footage],
        comps: &[(file::Comp, Vec<file::Layer>)],
        into: Option<Id>,
    ) {
        let (solids, files): (Vec<_>, Vec<_>) = footage.iter().partition(|f| f.color.is_some());
        let kept = files.iter().map(|f| f.parent);
        let kept = kept.chain(comps.iter().map(|(c, _)| c.parent));
        let kept: BTreeSet<_> = kept.chain(all.iter().map(|f| f.parent)).collect();
        let solids: BTreeSet<_> = solids.iter().map(|f| f.parent).collect();
        for f in all {
            self.comment(&f.comment, Place::of(&f.name));
            let own = Some(f.id);
            if solids.contains(&own) && !kept.contains(&own) {
                continue;
            }
            let id = self.id();
            self.folders.insert(f.id, id);
            self.book.counts.folders += 1;
            self.commands.push(Command::AddFolder {
                id,
                name: clean(&f.name),
                parent: into,
            });
        }
        // The one it is in may come after it.
        for f in all {
            let to = f.parent.and_then(|p| self.folders.get(&p));
            if let (Some(id), Some(parent)) = (self.folders.get(&f.id), to) {
                self.commands.push(Command::MoveItem {
                    id: *id,
                    parent: Some(*parent),
                });
            }
        }
    }

    fn folder(&self, parent: Option<i64>, into: Option<Id>) -> Option<Id> {
        let own = parent.and_then(|p| self.folders.get(&p));
        own.copied().or(into)
    }

    pub fn footage(
        &mut self,
        all: &'a [file::Footage],
        files: &[(Wanted, Option<Footage>)],
        into: Option<Id>,
    ) {
        let mut files = files.iter();
        for f in all {
            let at = Place::of(&f.name);
            self.comment(&f.comment, at.clone());
            if f.color.is_some() {
                self.items.insert(f.id, Item::Solid(f));
                continue;
            }
            let file = f.file.as_ref().and_then(|_| files.next());
            let Some((wanted, found)) = file else {
                self.book.note(What::Placeholder, "", at);
                continue;
            };
            if found.is_none() {
                let what = match wanted.there {
                    true => What::Kind,
                    false => What::Missing,
                };
                self.book.note(what, "", at.clone());
            }
            let mut own = found.clone().unwrap_or_else(|| told(f, wanted));
            self.interpret(&mut own, f, wanted, &at);
            let id = self.id();
            self.items.insert(f.id, Item::Footage(id, f));
            self.book.counts.footage += 1;
            self.commands.push(Command::AddFootage {
                id,
                name: clean(&f.name),
                parent: self.folder(f.parent, into),
                footage: own,
            });
        }
    }

    /// How the file was to be understood there.
    fn interpret(&mut self, own: &mut Footage, f: &file::Footage, w: &Wanted, at: &Place) {
        if f.has_alpha {
            own.alpha = match f.alpha_mode.as_str() {
                "IGNORE" => AlphaMode::Ignore,
                "PREMULTIPLIED" => AlphaMode::Premultiplied,
                _ => AlphaMode::Straight,
            };
            if f.invert_alpha && own.alpha != AlphaMode::Ignore {
                self.book.note(What::Inverted, "", at.clone());
            }
            if own.alpha == AlphaMode::Premultiplied && f.premul_color != [0.0; 3] {
                self.book.note(What::Backing, "", at.clone());
            }
        }
        if f.pixel_aspect > 0.0 {
            own.pixel_aspect = fraction(f.pixel_aspect);
        }
        if f.conform_frame_rate > 0.0 {
            own.frame_rate = Some(rate(f.conform_frame_rate));
        }
        own.loops = f.loops.max(1);
        own.fields = match f.fields.as_str() {
            "UPPER_FIELD_FIRST" => FieldMode::UpperFirst,
            "LOWER_FIELD_FIRST" => FieldMode::LowerFirst,
            _ => FieldMode::Off,
        };
        own.pulldown = pulldown(&f.pulldown).filter(|_| own.fields != FieldMode::Off);
        own.proxy = w.proxy.as_ref().map(|p| p.to_string_lossy().into_owned());
        own.use_proxy = f.use_proxy && own.proxy.is_some();
    }

    pub fn comps(&mut self, all: &'a [(file::Comp, Vec<file::Layer>)], into: Option<Id>) {
        // All of them before any layer, which may show one that comes later.
        let mut made = Vec::with_capacity(all.len());
        for (c, _) in all {
            let at = Place::of(&c.name);
            let Some(clock) = Clock::new(c.frame_duration) else {
                self.book.note(What::Unread, "", at);
                made.push(None);
                continue;
            };
            let id = self.id();
            self.items.insert(c.id, Item::Comp(id));
            self.book.counts.comps += 1;
            let settings = settings(c, &clock);
            let place = Place {
                comp: Some(id),
                ..at
            };
            self.comment(&c.comment, place.clone());
            if c.use_proxy {
                self.book.note(What::Proxy, "", place.clone());
            }
            if c.preserve_nested_frame_rate {
                self.book.note(What::OwnRate, "", place.clone());
            }
            self.commands.push(Command::AddComp {
                id,
                name: clean(&c.name),
                parent: self.folder(c.parent, into),
                settings: settings.clone(),
            });
            made.push(Some((id, clock, place, settings.duration)));
        }
        for ((c, layers), made) in all.iter().zip(made) {
            let Some((id, clock, place, duration)) = made else {
                continue;
            };
            let here = Here::new(id, place, clock, c, layers, || self.id());
            self.layers(&here, layers);
            let start = clock.time(c.work_area_start).clamp(Time::ZERO, duration);
            let end = Time(start.0 + clock.time(c.work_area_duration).0.max(0)).min(duration);
            if start < end {
                self.commands.push(Command::SetWorkArea {
                    comp: id,
                    range: [start, end],
                });
            }
            let markers = self.markers(c.marker.as_ref(), &here.place, |t| clock.time(t), 1.0);
            if !markers.is_empty() {
                let comp = id;
                self.commands
                    .push(Command::SetCompMarkers { comp, markers });
            }
            let guides: Vec<Guide> = c.guides.iter().map(|g| guide(g, c)).collect();
            if !guides.is_empty() {
                self.commands.push(Command::SetGuides { comp: id, guides });
            }
        }
    }

    /// Markers, whose times `time` gives. A second there is `stretch` of them where they go.
    pub fn markers(
        &mut self,
        node: Option<&file::Node>,
        at: &Place,
        time: impl Fn(f64) -> Time,
        stretch: f64,
    ) -> Vec<Marker> {
        #[derive(Default, serde::Deserialize)]
        #[serde(rename_all = "camelCase", deny_unknown_fields, default)]
        struct Said {
            comment: String,
            duration: f64,
            label: u8,
            chapter: String,
            url: String,
            cue_point_name: String,
        }
        let mut out = Vec::new();
        for k in node.iter().flat_map(|n| &n.keys) {
            let Ok(m) = <Said as serde::Deserialize>::deserialize(&k.value) else {
                self.book.note(What::Unread, "", at.clone());
                continue;
            };
            if [&m.chapter, &m.url, &m.cue_point_name]
                .iter()
                .any(|s| !s.is_empty())
            {
                self.book.note(What::Link, "", at.clone());
            }
            let mut comment = m.comment.replace('\0', "");
            comment.truncate(comment.floor_char_boundary(64 * 1024));
            out.push(Marker {
                time: time(k.time),
                duration: seconds(m.duration / stretch.abs()),
                comment,
                label: label(m.label),
            });
        }
        out.sort_by_key(|m| m.time);
        out
    }
}

fn settings(c: &file::Comp, clock: &Clock) -> CompSettings {
    let side = |s: u32| s.clamp(1, MAX_COMP_SIDE);
    let usual = MotionBlur::default();
    let within = |v: f64, [a, b]: [f64; 2], or: f64| if v.is_finite() { v.clamp(a, b) } else { or };
    CompSettings {
        width: side(c.width),
        height: side(c.height),
        pixel_aspect: match c.pixel_aspect > 0.0 {
            true => fraction(c.pixel_aspect),
            false => [1, 1],
        },
        frame_rate: clock.rate,
        duration: clock.time(c.duration).max(clock.rate.frame_to_time(1)),
        start_time: clock.time(c.display_start_time),
        background: c.bg_color,
        motion_blur: MotionBlur {
            enabled: c.motion_blur,
            shutter_angle: within(c.shutter_angle, [0.0, 720.0], usual.shutter_angle),
            shutter_phase: within(c.shutter_phase, [-360.0, 360.0], usual.shutter_phase),
            samples: c.motion_blur_samples_per_frame.clamp(2, 64),
        },
    }
}

fn guide(g: &file::Guide, c: &file::Comp) -> Guide {
    let side = f64::from(if g.vertical { c.width } else { c.height });
    let at = match g.percent {
        true => g.position / 100.0 * side,
        false => g.position,
    };
    Guide {
        vertical: g.vertical,
        position: if g.from_end { side - at } else { at },
    }
}
