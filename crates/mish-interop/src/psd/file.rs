// SPDX-License-Identifier: GPL-3.0-only
//! What a PSD or PSB file says, before it means anything here: its layers in the order of the
//! file, and where their channels are.

use super::bytes::Bytes;
use mish_core::value::BezierPath;

/// More layers than this are a broken file: no version of the format has room for them.
const MAX_RECORDS: usize = 8_000;
/// How many points vector masks may have, all together.
const MAX_POINTS: usize = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Mode {
    Bitmap,
    Gray,
    Indexed,
    Rgb,
    Cmyk,
    Multichannel,
    Duotone,
    Lab,
}

impl Mode {
    /// The channels of its colour.
    pub fn colors(self) -> usize {
        match self {
            Mode::Rgb | Mode::Lab => 3,
            Mode::Cmyk => 4,
            _ => 1,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Header {
    /// A large document, PSB.
    pub wide: bool,
    pub channels: usize,
    pub size: [usize; 2],
    /// Bits of a channel: 1, 8, 16 or 32.
    pub depth: usize,
    pub mode: Mode,
}

/// A rectangle of whole pixels: left, top, right, bottom.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Frame(pub [i32; 4]);

impl Frame {
    fn read(b: &mut Bytes<'_>) -> Option<Frame> {
        let [t, l, bottom, r] = [b.i32()?, b.i32()?, b.i32()?, b.i32()?];
        Some(Frame([l, t, r, bottom]))
    }

    /// Its sides; zeros if it is turned inside out.
    pub fn size(self) -> [usize; 2] {
        let [l, t, r, b] = self.0.map(i64::from);
        [r - l, b - t].map(|s| usize::try_from(s).unwrap_or(0))
    }

    pub fn is_empty(self) -> bool {
        self.size().contains(&0)
    }
}

/// The coded samples of one channel.
#[derive(Clone, Copy)]
pub(super) struct Channel<'a> {
    pub id: i16,
    pub data: &'a [u8],
}

/// A mask of pixels. What is outside of its frame is hidden or shown as `outside` says.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct PixelMask {
    pub frame: Frame,
    pub outside: u8,
    pub off: bool,
    pub inverted: bool,
    /// It was drawn from the vector mask.
    pub drawn: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Softness {
    /// From 0, where a mask hides nothing, to 1.
    pub density: f64,
    /// In pixels.
    pub feather: f64,
}

impl Default for Softness {
    fn default() -> Self {
        Softness {
            density: 1.0,
            feather: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Joined {
    /// A hole in the one before where they lie on each other.
    Same,
    Xor,
    Add,
    Subtract,
    Intersect,
}

/// The outlines of a vector mask, in the pixels of the document.
#[derive(Clone, Debug, Default)]
pub(super) struct Outlines {
    pub paths: Vec<(Joined, BezierPath)>,
    /// What is outside of all outlines is shown before they do anything.
    pub full: bool,
    pub inverted: bool,
    pub off: bool,
}

/// What a layer is to its group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Section {
    None,
    /// The group itself, which lies above what is in it.
    Group,
    /// The end of a group, below what is in it.
    End,
}

pub(super) struct Record<'a> {
    pub name: String,
    pub frame: Frame,
    pub channels: Vec<Channel<'a>>,
    pub blend: [u8; 4],
    /// From 0 to 1.
    pub opacity: f64,
    /// It is shown on the layer below only.
    pub clipped: bool,
    pub hidden: bool,
    pub mask: Option<PixelMask>,
    /// The mask somebody painted, where `mask` has the vector mask in it as well.
    pub painted: Option<PixelMask>,
    pub soft: Softness,
    pub vector_soft: Softness,
    pub outlines: Option<Outlines>,
    pub section: Section,
    /// It is blended by how bright it or what is below is.
    pub ranged: bool,
    /// The other blocks, by their keys.
    pub blocks: Vec<([u8; 4], &'a [u8])>,
}

impl<'a> Record<'a> {
    pub fn block(&self, key: &[u8; 4]) -> Option<&'a [u8]> {
        self.blocks.iter().find(|b| b.0 == *key).map(|b| b.1)
    }

    pub fn channel(&self, id: i16) -> Option<&'a [u8]> {
        self.channels.iter().find(|c| c.id == id).map(|c| c.data)
    }
}

pub(super) struct File<'a> {
    pub header: Header,
    /// The colours of an indexed file: all reds, all greens, all blues.
    pub palette: &'a [u8],
    pub profile: Option<&'a [u8]>,
    /// The whole picture is there. Without it a file has white in its place.
    pub whole: bool,
    /// The lowest first.
    pub records: Vec<Record<'a>>,
    /// The first channel after the colours says how opaque the whole picture is.
    pub open: bool,
    /// The whole picture, coded.
    pub merged: &'a [u8],
}

pub(super) enum Broken {
    Not,
    /// In this part.
    Ends(&'static str),
    Kind,
}

pub(super) fn read(data: &[u8]) -> Result<File<'_>, Broken> {
    let mut b = Bytes(data);
    if b.key() != Some(*b"8BPS") {
        return Err(Broken::Not);
    }
    let header = header(&mut b).ok_or(Broken::Ends("header"))??;
    let ends = |what| move || Broken::Ends(what);
    let n = b.u32().ok_or_else(ends("colours"))? as usize;
    let palette = b.take(n).ok_or_else(ends("colours"))?;
    let n = b.u32().ok_or_else(ends("resources"))? as usize;
    let resources = b.take(n).ok_or_else(ends("resources"))?;
    let n = b.len(header.wide).ok_or_else(ends("layers"))?;
    let layers = b.take(n).ok_or_else(ends("layers"))?;
    let (records, open) = match layers.is_empty() {
        true => (Vec::new(), false),
        false => sections(Bytes(layers), &header).ok_or(Broken::Ends("layers"))?,
    };
    Ok(File {
        header,
        palette,
        profile: resource(Bytes(resources), 1039),
        whole: resource(Bytes(resources), 1057).is_none_or(|r| r.get(4) != Some(&0)),
        records,
        open,
        merged: b.0,
    })
}

fn header(b: &mut Bytes<'_>) -> Option<Result<Header, Broken>> {
    let wide = match b.u16()? {
        1 => false,
        2 => true,
        _ => return Some(Err(Broken::Kind)),
    };
    b.take(6)?;
    let channels = usize::from(b.u16()?);
    let [h, w] = [b.u32()? as usize, b.u32()? as usize];
    let depth = usize::from(b.u16()?);
    let mode = match b.u16()? {
        0 => Mode::Bitmap,
        1 => Mode::Gray,
        2 => Mode::Indexed,
        3 => Mode::Rgb,
        4 => Mode::Cmyk,
        7 => Mode::Multichannel,
        8 => Mode::Duotone,
        9 => Mode::Lab,
        _ => return Some(Err(Broken::Kind)),
    };
    let fits = (1..=56).contains(&channels)
        && (depth == 1) == (mode == Mode::Bitmap)
        && matches!(depth, 1 | 8 | 16 | 32);
    Some(if fits {
        Ok(Header {
            wide,
            channels,
            size: [w, h],
            depth,
            mode,
        })
    } else {
        Err(Broken::Kind)
    })
}

/// One of the resources of the whole file.
fn resource(mut b: Bytes<'_>, wanted: u16) -> Option<&[u8]> {
    loop {
        b.key()?;
        let id = b.u16()?;
        let name = usize::from(b.u8()?);
        // The name with its length fills whole pairs.
        b.take(name + (name + 1) % 2)?;
        let n = b.u32()? as usize;
        let data = b.take(n)?;
        b.upto(n % 2);
        if id == wanted {
            return Some(data);
        }
    }
}

/// The layers, and whether the whole picture has a channel that says how opaque it is.
fn sections<'a>(mut b: Bytes<'a>, h: &Header) -> Option<(Vec<Record<'a>>, bool)> {
    let n = b.len(h.wide)?;
    let info = b.take(n)?;
    if !info.is_empty() {
        let (records, open) = records(Bytes(info), h)?;
        if !records.is_empty() {
            return Some((records, open));
        }
    }
    // Files with more than 8 bits have them in a block after the mask of the whole file.
    let Some(n) = b.u32() else {
        return Some((Vec::new(), false));
    };
    b.upto(n as usize);
    let all = blocks(b, h.wide);
    let deep = all
        .iter()
        .find(|(k, _)| matches!(k, b"Lr16" | b"Lr32" | b"Layr"));
    match deep {
        Some((_, data)) if !data.is_empty() => records(Bytes(data), h),
        _ => {
            let open = all
                .iter()
                .any(|(k, _)| matches!(k, b"Mt16" | b"Mt32" | b"Mtrn"));
            Some((Vec::new(), open))
        }
    }
}

/// Blocks by their keys, as many as are whole.
fn blocks(mut b: Bytes<'_>, wide: bool) -> Vec<([u8; 4], &[u8])> {
    let mut out = Vec::new();
    while !b.0.is_empty() {
        // Each fills two or four bytes, and not every program says so in the length.
        let skip = (0..4).find(|n| {
            let at = b.0.get(*n..).unwrap_or_default();
            at.starts_with(b"8BIM") || at.starts_with(b"8B64")
        });
        let Some(skip) = skip else { break };
        b.upto(skip + 4);
        let Some(key) = b.key() else { break };
        let long = wide
            && matches!(
                &key,
                b"LMsk"
                    | b"Lr16"
                    | b"Lr32"
                    | b"Layr"
                    | b"Mt16"
                    | b"Mt32"
                    | b"Mtrn"
                    | b"Alph"
                    | b"FMsk"
                    | b"lnk2"
                    | b"FEid"
                    | b"FXid"
                    | b"PxSD"
            );
        let Some(data) = b.len(long).and_then(|n| b.take(n)) else {
            break;
        };
        out.push((key, data));
    }
    out
}

fn records<'a>(mut b: Bytes<'a>, h: &Header) -> Option<(Vec<Record<'a>>, bool)> {
    let count = b.i16()?;
    let n = usize::from(count.unsigned_abs());
    if n > MAX_RECORDS {
        return None;
    }
    let mut all = Vec::with_capacity(n.min(b.0.len() / 34));
    let mut lengths = Vec::new();
    let mut points = MAX_POINTS;
    for _ in 0..n {
        let (r, l) = record(&mut b, h, &mut points)?;
        all.push(r);
        lengths.push(l);
    }
    for (r, l) in all.iter_mut().zip(lengths) {
        for (id, n) in l {
            // A file that was cut off still has the layers before.
            let data = b.upto(n);
            r.channels.push(Channel { id, data });
        }
    }
    Some((all, count < 0))
}

type Lengths = Vec<(i16, usize)>;

fn record<'a>(b: &mut Bytes<'a>, h: &Header, points: &mut usize) -> Option<(Record<'a>, Lengths)> {
    let frame = Frame::read(b)?;
    let n = b.u16()?;
    let lengths = (0..n).map(|_| Some((b.i16()?, b.len(h.wide)?)));
    let lengths = lengths.collect::<Option<Lengths>>()?;
    b.key()?;
    let mut blend = b.key()?;
    let opacity = f64::from(b.u8()?) / 255.0;
    let clipped = b.u8()? != 0;
    let hidden = b.u8()? & 2 != 0;
    b.u8()?;
    let n = b.u32()? as usize;
    let mut more = Bytes(b.take(n)?);
    let n = more.u32()? as usize;
    let masks = masks(Bytes(more.take(n)?));
    let n = more.u32()? as usize;
    let ranges = more.take(n)?;
    let whole = |r: &[u8]| r[..2] == [0, 0] && r[2..] == [255, 255];
    let ranged = !ranges.chunks_exact(4).all(whole);
    let n = usize::from(more.u8()?);
    let plain = more.take(n)?;
    // With its length it fills whole fours.
    more.upto((4 - (n + 1) % 4) % 4);
    let blocks = blocks(more, h.wide);
    let block = |key: &[u8; 4]| blocks.iter().find(|b| b.0 == *key).map(|b| Bytes(b.1));
    let name = block(b"luni")
        .and_then(|mut b| b.unicode())
        .unwrap_or_else(|| String::from_utf8_lossy(plain).into_owned());
    let mut section = Section::None;
    if let Some(mut b) = block(b"lsct").or_else(|| block(b"lsdk")) {
        section = match b.u32()? {
            1 | 2 => Section::Group,
            3 => Section::End,
            _ => Section::None,
        };
        if section == Section::Group
            && b.key().is_some()
            && let Some(own) = b.key()
        {
            blend = own;
        }
    }
    let outlines = block(b"vmsk")
        .or_else(|| block(b"vsms"))
        .and_then(|b| outlines(b, h, points));
    Some((
        Record {
            name,
            frame,
            channels: Vec::new(),
            blend,
            opacity,
            clipped,
            hidden,
            mask: masks.0,
            painted: masks.1,
            soft: masks.2,
            vector_soft: masks.3,
            outlines,
            section,
            ranged,
            blocks,
        },
        lengths,
    ))
}

type Masks = (Option<PixelMask>, Option<PixelMask>, Softness, Softness);

fn masks(mut b: Bytes<'_>) -> Masks {
    let n = b.0.len();
    let mut out = Masks::default();
    let mut soft = false;
    let first = (|| {
        let frame = Frame::read(&mut b)?;
        let outside = b.u8()?;
        let flags = b.u8()?;
        soft = flags & 16 != 0;
        Some(mask(frame, outside, flags))
    })();
    out.0 = first;
    if n >= 36 {
        out.1 = (|| {
            let flags = b.u8()?;
            let outside = b.u8()?;
            Some(mask(Frame::read(&mut b)?, outside, flags))
        })();
    }
    if soft {
        let has = b.u8().unwrap_or(0);
        for (bit, s) in [(1, &mut out.2), (4, &mut out.3)] {
            if has & bit != 0
                && let Some(d) = b.u8()
            {
                s.density = f64::from(d) / 255.0;
            }
            if has & (bit << 1) != 0
                && let Some(f) = b.f64()
                && f.is_finite()
            {
                s.feather = f.clamp(0.0, 1000.0);
            }
        }
    }
    out
}

fn mask(frame: Frame, outside: u8, flags: u8) -> PixelMask {
    PixelMask {
        frame,
        outside,
        off: flags & 2 != 0,
        inverted: flags & 4 != 0,
        drawn: flags & 8 != 0,
    }
}

fn outlines(mut b: Bytes<'_>, h: &Header, points: &mut usize) -> Option<Outlines> {
    b.u32()?;
    let flags = b.u32()?;
    let mut out = Outlines {
        inverted: flags & 1 != 0,
        off: flags & 4 != 0,
        ..Outlines::default()
    };
    let [w, h] = h.size.map(|s| s as f64);
    while let Some(raw) = b.take(26) {
        let mut r = Bytes(raw);
        match r.u16()? {
            0 | 3 => {
                r.u16()?;
                let how = match r.i16()? {
                    0 => Joined::Xor,
                    1 => Joined::Add,
                    2 => Joined::Subtract,
                    3 => Joined::Intersect,
                    _ => Joined::Same,
                };
                let path = BezierPath {
                    closed: true,
                    ..BezierPath::default()
                };
                out.paths.push((how, path));
            }
            1 | 2 | 4 | 5 => {
                let mut at = || {
                    // Numbers of 32 bits, 24 of them after the point.
                    let part = |v: i32| f64::from(v) / f64::from(1 << 24);
                    let y = part(r.i32()?) * h;
                    Some([part(r.i32()?) * w, y])
                };
                let (before, here, after) = (at()?, at()?, at()?);
                let (_, path) = out.paths.last_mut()?;
                *points = points.checked_sub(1)?;
                let from = |p: [f64; 2]| [p[0] - here[0], p[1] - here[1]];
                path.vertices.push(here);
                path.in_tangents.push(from(before));
                path.out_tangents.push(from(after));
            }
            8 => out.full = r.u16()? != 0,
            _ => {}
        }
    }
    out.paths.retain(|(_, p)| p.vertices.len() > 1);
    Some(out)
}
