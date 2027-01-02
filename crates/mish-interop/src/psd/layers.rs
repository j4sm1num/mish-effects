// SPDX-License-Identifier: GPL-3.0-only
//! The layers of a PSD file as those of a composition.
//!
//! What the program draws just as the file does comes as what it is: a text, a shape of one
//! colour, a group. All else comes as the pixels that the file has of it. A layer is clipped to
//! the one below by lying with it in a composition of its own, over its pixels only.

use super::bytes::Bytes;
use super::color::Colors;
use super::file::{File, Joined, Outlines, PixelMask, Record, Section, Softness};
use super::pixels::{self, As, Plane};
use super::texts::{self, No, Words};
use super::values::{Val, versioned};
use crate::svg::{Drawn, Error, Kind, LeftOut, Names, Picture, Place, Sheet, What, clean};
use imbl::Vector;
use mish_core::drawing::{Mask, MaskMode};
use mish_core::layer::{BlendMode, MatteMode, TrackMatte, props};
use mish_core::property::path as prop_path;
use mish_core::value::{BezierPath, Value};
use mish_core::{Id, PropGroup, Property};
use mish_vector::kurbo::Rect;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The pixels of all layers together may be this many.
const MAX_PIXELS: usize = 1 << 31;
/// Groups in each other, deeper than any program makes them.
const MAX_DEPTH: usize = 20;

/// A layer, or a group with what is in it, the lowest first.
enum Node<'f, 'a> {
    One(&'f Record<'a>),
    Group(&'f Record<'a>, Vec<Node<'f, 'a>>),
}

impl<'f, 'a> Node<'f, 'a> {
    fn about(&self) -> &'f Record<'a> {
        match self {
            Node::One(r) | Node::Group(r, _) => r,
        }
    }
}

fn tree<'f, 'a>(records: &'f [Record<'a>]) -> Vec<Node<'f, 'a>> {
    let mut open: Vec<Vec<Node<'f, 'a>>> = vec![Vec::new()];
    for r in records {
        match r.section {
            Section::End => open.push(Vec::new()),
            Section::Group => {
                // One that never began holds nothing.
                let inside = match open.len() {
                    1 => Vec::new(),
                    _ => open.pop().unwrap_or_default(),
                };
                if let Some(to) = open.last_mut() {
                    to.push(Node::Group(r, inside));
                }
            }
            Section::None => {
                if let Some(to) = open.last_mut() {
                    to.push(Node::One(r));
                }
            }
        }
    }
    // One that never ends is not there.
    open.into_iter().flatten().collect()
}

/// Layers that change those below them.
const ADJUSTMENTS: [&[u8; 4]; 17] = [
    b"levl", b"curv", b"brit", b"blnc", b"hue ", b"hue2", b"selc", b"mixr", b"grdm", b"phfl",
    b"expA", b"vibA", b"blwh", b"clrL", b"nvrt", b"post", b"thrs",
];

fn adjusts(r: &Record<'_>) -> bool {
    ADJUSTMENTS.iter().any(|k| r.block(k).is_some())
}

/// Whether nothing in it is blended in a way that reaches through a group.
fn plain(nodes: &[Node<'_, '_>]) -> bool {
    nodes.iter().all(|n| {
        let r = n.about();
        let through = &r.blend == b"pass";
        let own = &r.blend == b"norm" || through;
        r.hidden
            || own
                && match n {
                    Node::One(r) => !adjusts(r),
                    Node::Group(_, inside) => !through || plain(inside),
                }
    })
}

fn blend(key: &[u8; 4]) -> BlendMode {
    match key {
        b"diss" => BlendMode::Dissolve,
        b"dark" => BlendMode::Darken,
        b"mul " => BlendMode::Multiply,
        b"idiv" => BlendMode::ColorBurn,
        b"lbrn" => BlendMode::LinearBurn,
        b"dkCl" => BlendMode::DarkerColor,
        b"lite" => BlendMode::Lighten,
        b"scrn" => BlendMode::Screen,
        b"div " => BlendMode::ColorDodge,
        b"lddg" => BlendMode::LinearDodge,
        b"lgCl" => BlendMode::LighterColor,
        b"over" => BlendMode::Overlay,
        b"sLit" => BlendMode::SoftLight,
        b"hLit" => BlendMode::HardLight,
        b"vLit" => BlendMode::VividLight,
        b"lLit" => BlendMode::LinearLight,
        b"pLit" => BlendMode::PinLight,
        b"hMix" => BlendMode::HardMix,
        b"diff" => BlendMode::Difference,
        b"smud" => BlendMode::Exclusion,
        b"fsub" => BlendMode::Subtract,
        b"fdiv" => BlendMode::Divide,
        b"hue " => BlendMode::Hue,
        b"sat " => BlendMode::Saturation,
        b"colr" => BlendMode::Color,
        b"lum " => BlendMode::Luminosity,
        _ => BlendMode::Normal,
    }
}

/// Modes where a fainter fill is not the same as a fainter layer.
fn filled_apart(b: BlendMode) -> bool {
    matches!(
        b,
        BlendMode::ColorBurn
            | BlendMode::LinearBurn
            | BlendMode::ColorDodge
            | BlendMode::LinearDodge
            | BlendMode::VividLight
            | BlendMode::LinearLight
            | BlendMode::HardMix
            | BlendMode::Difference
    )
}

pub(super) struct Reader<'f, 'a> {
    file: &'f File<'a>,
    colors: Colors<'a>,
    names: &'f Names<'f>,
    pub next: u64,
    pub sheets: Vec<Sheet>,
    pub pictures: Vec<Picture>,
    left_out: BTreeMap<What, (usize, String)>,
    pixels_left: usize,
}

impl<'f, 'a> Reader<'f, 'a> {
    pub fn new(file: &'f File<'a>, names: &'f Names<'f>) -> Reader<'f, 'a> {
        Reader {
            file,
            colors: Colors::of(file),
            names,
            next: 1,
            sheets: Vec::new(),
            pictures: Vec::new(),
            left_out: BTreeMap::new(),
            pixels_left: MAX_PIXELS,
        }
    }

    pub fn id(&mut self) -> Id {
        self.next += 1;
        Id(self.next - 1)
    }

    fn note(&mut self, what: What, at: &str) {
        let entry = self.left_out.entry(what).or_insert_with(|| (0, clean(at)));
        entry.0 += 1;
    }

    pub fn left_out(&mut self) -> Vec<LeftOut> {
        let all = std::mem::take(&mut self.left_out).into_iter();
        all.map(|(what, (times, at))| LeftOut { what, times, at })
            .collect()
    }

    fn canvas(&self) -> [u32; 2] {
        self.file.header.size.map(|s| s as u32)
    }

    /// All layers of the file, the topmost first.
    pub fn all(&mut self) -> Result<Vec<Drawn>, Error> {
        let records = &self.file.records;
        if records.len() > super::MAX_LAYERS {
            return Err(Error::TooManyLayers);
        }
        let nodes = tree(records);
        let (mut out, deepest) = self.list(&nodes, 0);
        // Where nothing lies under a layer, its blending has nothing to act on. A composition
        // has its background there, so one without it goes in between.
        if !plain(&nodes) && self.see_through() {
            let all = self.sheet("", out, deepest);
            out = vec![all];
        }
        if self.file.header.depth == 32 && out.len() > 1 {
            self.note(What::Light, "");
        }
        Ok(out)
    }

    /// Whether nothing lies under all layers somewhere.
    fn see_through(&self) -> bool {
        let head = &self.file.header;
        let colors = head.mode.colors();
        let open = self.file.open && head.channels > colors;
        // Without a whole picture it cannot be told, and it does no harm.
        open && (!self.file.whole
            || pixels::merged(self.file.merged, head, colors + 1)
                .is_none_or(|p| p[colors].iter().any(|a| *a < u16::MAX)))
    }

    /// The whole picture as one layer, for files that have no layers.
    pub fn whole(&mut self) -> Option<Drawn> {
        let head = &self.file.header;
        let colors = head.mode.colors();
        let open = self.file.open && head.channels > colors;
        let mut all = pixels::merged(self.file.merged, head, colors + usize::from(open))?;
        if open && let Some((alpha, rest)) = all.split_last_mut() {
            // Where it is not opaque it lies on white already.
            for p in rest {
                for (v, a) in p.iter_mut().zip(alpha.iter()) {
                    let (own, a) = (f64::from(*v), f64::from(*a));
                    let white = f64::from(u16::MAX);
                    if a > 0.0 {
                        *v = ((own - white + a) * white / a).round() as u16;
                    }
                }
            }
        }
        let rgb = self.colors.rgb(&all[..colors])?;
        let alpha = open.then(|| all[colors].as_slice());
        let data = pixels::png(&rgb, alpha, head.size, head.depth > 8)?;
        let name = self.names.layer.to_owned();
        let picture = self.picture(&name, data);
        if self.file.whole {
            // It has those fills in it.
            self.left_out.remove(&What::Unpainted);
        }
        Some(self.drawn(&name, Kind::Picture(picture)))
    }

    fn picture(&mut self, name: &str, data: Vec<u8>) -> Id {
        let id = self.id();
        self.pictures.push(Picture {
            id,
            name: clean(name),
            kind: "png",
            data: Arc::new(data),
        });
        id
    }

    fn drawn(&mut self, name: &str, kind: Kind) -> Drawn {
        let name = clean(name);
        Drawn {
            id: self.id(),
            name: match name.is_empty() {
                true => self.names.layer.to_owned(),
                false => name,
            },
            kind,
            place: Place::default(),
            holder: None,
            opacity: 1.0,
            blend: BlendMode::Normal,
            matte: None,
            seen: true,
            kept_in: false,
            open: false,
            shapes: Vector::new(),
            masks: Vector::new(),
            effects: Vector::new(),
            props: PropGroup::default(),
        }
    }

    /// Layers in one composition, the topmost first, and how deep the compositions in them lie.
    fn list(&mut self, nodes: &[Node<'f, 'a>], depth: usize) -> (Vec<Drawn>, usize) {
        let (mut out, mut deepest) = (Vec::new(), 0);
        let mut rest = nodes;
        while let [base, more @ ..] = rest {
            let n = more.iter().take_while(|n| n.about().clipped).count();
            let (clipped, next) = more.split_at(n);
            rest = next;
            let (layers, deep) = match clipped.is_empty() {
                true => self.one(base, depth, false),
                false => self.clipped(base, clipped, depth),
            };
            deepest = deepest.max(deep);
            out.extend(layers);
        }
        // So far the lowest is the first.
        out.reverse();
        (out, deepest)
    }

    /// A layer and those that are seen only on it, the lowest first.
    fn clipped(
        &mut self,
        base: &Node<'f, 'a>,
        over: &[Node<'f, 'a>],
        depth: usize,
    ) -> (Vec<Drawn>, usize) {
        let r = base.about();
        let (mut layers, mut deepest) = self.one(base, depth + 1, true);
        // What is clipped to an empty layer is not seen, and what is clipped to one that
        // changes colours is seen where that is: everywhere.
        let gone = layers.is_empty();
        if gone && adjusts(r) {
            self.note(What::Clip, &r.name);
        }
        let alone = gone || r.block(b"clbl").is_some_and(|b| b.first() == Some(&0));
        // Its own pixels may not count, only its mask.
        let shapeless = r.block(b"tsly").is_some_and(|b| b.first() == Some(&0));
        let cut = match (shapeless, layers.first()) {
            (false, Some(l)) => Some(TrackMatte {
                layer: l.id,
                mode: MatteMode::Alpha,
            }),
            (true, Some(l)) => l.matte,
            (_, None) => None,
        };
        let bottom = layers.len();
        // One with its own blending takes them along: all together is one layer then.
        let (mut whole, mut mode, mut seen) = (1.0, BlendMode::Normal, true);
        if alone
            && !gone
            && layers
                .first()
                .is_some_and(|l| l.opacity < 1.0 || l.blend != BlendMode::Normal)
        {
            self.note(What::Clip, &r.name);
        }
        if !alone && let Some(l) = layers.first_mut() {
            whole = std::mem::replace(&mut l.opacity, 1.0);
            mode = std::mem::take(&mut l.blend);
            seen = std::mem::replace(&mut l.seen, true);
        }
        for n in over {
            let (mut more, deep) = self.one(n, depth + 1, false);
            deepest = deepest.max(deep);
            if let Some(l) = more.first_mut() {
                if gone {
                    l.seen &= adjusts(r);
                } else if alone {
                    match (l.matte, cut) {
                        (_, None) => {}
                        (None, cut) => l.matte = cut,
                        // It has a mask already.
                        _ => self.note(What::Clip, &n.about().name),
                    }
                } else {
                    l.kept_in = true;
                    if l.open {
                        l.open = false;
                        self.note(What::Through, &n.about().name);
                    }
                }
            }
            layers.extend(more);
        }
        if alone || layers.len() == bottom {
            if let Some(l) = layers.first_mut().filter(|_| !alone) {
                (l.opacity, l.blend, l.seen) = (whole, mode, seen);
            }
            return (layers, deepest);
        }
        layers.reverse();
        let mut l = self.sheet(&r.name, layers, deepest);
        (l.opacity, l.blend, l.seen) = (whole, mode, seen);
        (vec![l], deepest + 1)
    }

    /// A composition of its own, as large as the picture, and the layer that shows it.
    fn sheet(&mut self, name: &str, layers: Vec<Drawn>, deepest: usize) -> Drawn {
        let id = self.id();
        let title = match clean(name) {
            n if n.is_empty() => format!("{} {}", self.names.group, self.sheets.len() + 1),
            n => n,
        };
        self.sheets.push(Sheet {
            id,
            name: title.clone(),
            size: self.canvas(),
            layers,
            depth: deepest + 1,
        });
        self.drawn(&title, Kind::Sheet(id))
    }

    /// One layer or group: what shows it, and after it what it is cut with. Nothing if there is
    /// nothing to show.
    fn one(&mut self, node: &Node<'f, 'a>, depth: usize, by_itself: bool) -> (Vec<Drawn>, usize) {
        let r = node.about();
        let (mut l, deep, masked) = match node {
            Node::One(_) => match self.leaf(r) {
                Some((l, masked)) => (l, 0, masked),
                None => return (Vec::new(), 0),
            },
            Node::Group(_, inside) => {
                if depth >= MAX_DEPTH {
                    self.note(What::Clip, &r.name);
                    return (Vec::new(), 0);
                }
                let (layers, deep) = self.list(inside, depth + 1);
                let mut l = self.sheet(&r.name, layers, deep);
                let cut = r.mask.is_some_and(|m| !m.off) || r.outlines.is_some();
                if &r.blend == b"pass" && !plain(inside) {
                    l.open = !cut && !by_itself;
                    if !l.open {
                        self.note(What::Through, &r.name);
                    }
                }
                (l, deep + 1, false)
            }
        };
        let fill = match r.block(b"iOpa") {
            Some([v, ..]) => f64::from(*v) / 255.0,
            _ => 1.0,
        };
        l.opacity = r.opacity * fill;
        l.blend = blend(&r.blend);
        l.seen = !r.hidden;
        if fill < 1.0 && filled_apart(l.blend) {
            self.note(What::Inside, &r.name);
        }
        if l.open && l.opacity < 1.0 {
            self.note(What::GroupOpacity, &r.name);
        }
        if r.ranged {
            self.note(What::Range, &r.name);
        }
        if styled(r) {
            // TODO(#90): keep the values once there are layer styles to hold them.
            self.note(What::Style, &r.name);
        }
        if r.block(b"knko")
            .is_some_and(|b| b.first().is_some_and(|v| *v != 0))
        {
            self.note(What::Knockout, &r.name);
        }
        let mut out = vec![l];
        self.cut(r, &mut out, masked);
        (out, deep)
    }

    /// What a layer shows, and whether its vector mask is in it already.
    fn leaf(&mut self, r: &'f Record<'a>) -> Option<(Drawn, bool)> {
        if adjusts(r) {
            self.note(What::Adjustment, &r.name);
            return None;
        }
        let stroke = r.block(b"vstk").and_then(|b| versioned(&mut Bytes(b)));
        let on = |k: &str| stroke.as_ref().and_then(|s| s.flag(&[k]));
        let fills = r.block(b"SoCo").map(Bytes).or_else(|| {
            let mut b = Bytes(r.block(b"vscg")?);
            (&b.key()? == b"SoCo").then_some(b)
        });
        let color = fills
            .and_then(|mut b| versioned(&mut b))
            .and_then(|d| self.colors.described(d.at(&["Clr"])?));
        let flat = on("strokeEnabled") != Some(true) && on("fillEnabled") != Some(false);
        let simple = r.frame.is_empty() || !r.outlines.as_ref().is_some_and(tangled);
        if let (Some(color), true) = (color, flat && simple) {
            let size = self.canvas();
            return Some((self.drawn(&r.name, Kind::Solid { color, size }), false));
        }
        let [left, top, right, bottom] = r.frame.0.map(f64::from);
        if let Some(block) = r.block(b"TySh") {
            let words = texts::read(block, Rect::new(left, top, right, bottom), &self.colors);
            match words {
                Ok(w) if r.outlines.is_none() => return Some((self.written(&r.name, w), false)),
                Err(No::Font(name)) => self.note(What::Typeface, &name),
                _ => self.note(What::Lettering, &r.name),
            }
        }
        let painted = [b"GdFl", b"PtFl", b"vscg", b"SoCo"]
            .into_iter()
            .any(|k| r.block(k).is_some());
        if r.frame.is_empty() {
            if painted && !r.hidden {
                self.note(What::Unpainted, &r.name);
            }
            return None;
        }
        if painted {
            self.note(What::Painted, &r.name);
        }
        let Some(data) = self.pixels(r) else {
            self.note(What::Picture, &r.name);
            return None;
        };
        let picture = self.picture(&r.name, data);
        let mut l = self.drawn(&r.name, Kind::Picture(picture));
        l.place.position = [left, top];
        Some((l, painted))
    }

    fn written(&mut self, name: &str, w: Words) -> Drawn {
        let kind = Kind::Text {
            text: w.text,
            letters: w.letters,
        };
        let mut l = self.drawn(name, kind);
        l.place = w.place;
        for (name, v) in w.values {
            l.props
                .insert(&prop_path(&[props::TEXT, name]), Property::new(v));
        }
        l
    }

    /// The pixels of a layer as a PNG file.
    fn pixels(&mut self, r: &Record<'a>) -> Option<Vec<u8>> {
        let head = &self.file.header;
        let size = r.frame.size();
        self.spend(size)?;
        let colors = 0..head.mode.colors() as i16;
        let colors = colors.map(|c| pixels::channel(r.channel(c)?, size, head, As::Color));
        let rgb = self.colors.rgb(&colors.collect::<Option<Vec<Plane>>>()?)?;
        let alpha = match r.channel(-1) {
            Some(data) => Some(pixels::channel(data, size, head, As::Is)?),
            None => None,
        };
        pixels::png(&rgb, alpha.as_deref(), size, head.depth > 8)
    }

    fn spend(&mut self, [w, h]: [usize; 2]) -> Option<()> {
        self.pixels_left = self.pixels_left.checked_sub(w.checked_mul(h)?)?;
        Some(())
    }

    /// Put the masks of a layer, the first of `out`, to it. `done` says that the vector mask is
    /// in its pixels.
    fn cut(&mut self, r: &Record<'a>, out: &mut Vec<Drawn>, done: bool) {
        let outlines = r.outlines.as_ref().filter(|o| {
            let whole = o.paths.is_empty() && (o.full || o.inverted);
            !o.off && !done && !whole
        });
        // What the file drew from the outlines has what masks here cannot say.
        let Softness { density, feather } = r.vector_soft;
        let odd = outlines.is_some_and(|o| {
            tangled(o) || feather > 0.0 || density < 1.0 && (o.paths.len() != 1 || o.inverted)
        });
        let drawn = r.mask.filter(|m| m.drawn && odd);
        if let Some(o) = outlines.filter(|_| drawn.is_none()) {
            self.outlined(o, density, &mut out[0]);
        }
        if odd && (drawn.is_none() || r.painted.is_some() && r.vector_soft != Softness::default()) {
            self.note(What::Mask, &r.name);
        }
        let painted = match (drawn, r.painted, r.mask) {
            // Here both are in one.
            (Some(m), ..) => Some((m, -2, r.vector_soft)),
            (None, Some(m), _) => Some((m, -3, r.soft)),
            (None, None, Some(m)) if !m.drawn => Some((m, -2, r.soft)),
            _ => None,
        };
        let Some((m, channel, soft)) = painted.filter(|(m, ..)| !m.off) else {
            return;
        };
        // One that shows everything, as a new fill layer has it.
        let shows = m.frame.is_empty() && (m.outside > 127) != m.inverted;
        if shows {
            return;
        }
        let Some((data, [x, y], full)) = self.mask(r, m, channel, soft) else {
            self.note(What::Mask, &r.name);
            return;
        };
        let name = format!("{} – {}", out[0].name, self.names.mask);
        let picture = self.picture(&name, data);
        let mut matte = self.drawn(&name, Kind::Picture(picture));
        matte.place.position = [x, y];
        matte.seen = false;
        out[0].matte = Some(TrackMatte {
            layer: matte.id,
            mode: match full {
                true => MatteMode::AlphaInverted,
                false => MatteMode::Alpha,
            },
        });
        out.push(matte);
    }

    /// A mask as a white picture that is as opaque as what the mask shows, or hides if all
    /// around it is shown, with the place of its corner.
    fn mask(
        &mut self,
        r: &Record<'a>,
        m: PixelMask,
        channel: i16,
        soft: Softness,
    ) -> Option<(Vec<u8>, [f64; 2], bool)> {
        let head = &self.file.header;
        let full = u32::from(u16::MAX);
        // How much a value of the file shows.
        let shown = |v: u16| {
            let v = if m.inverted { u16::MAX - v } else { v };
            let hidden = f64::from(u16::MAX - v) * soft.density;
            u16::MAX - hidden.round() as u16
        };
        let outside = shown(u16::from(m.outside) * 257);
        let around = u32::from(outside) * 2 > full;
        let [w, h] = m.frame.size();
        let [mut x0, mut y0, mut x1, mut y1] = m.frame.0.map(i64::from);
        if w == 0 || h == 0 {
            (x0, y0, x1, y1) = (0, 0, 1, 1);
        }
        let far = (soft.feather * 3.0).ceil() as i64;
        (x0, y0, x1, y1) = (x0 - far, y0 - far, x1 + far, y1 + far);
        if outside != 0 && outside != u16::MAX {
            // Nothing is hidden or shown whole: the picture has to say it everywhere.
            let [cw, ch] = head.size.map(|s| s as i64);
            (x0, y0, x1, y1) = (x0.min(0), y0.min(0), x1.max(cw), y1.max(ch));
        }
        let size = [
            usize::try_from(x1 - x0).ok()?,
            usize::try_from(y1 - y0).ok()?,
        ];
        if size[0].checked_mul(size[1])? > pixels::MAX_PIXELS {
            return None;
        }
        self.spend(size)?;
        let mut all: Plane = vec![outside; size[0] * size[1]];
        if w > 0 && h > 0 {
            let own = pixels::channel(r.channel(channel)?, [w, h], head, As::Is)?;
            let [dx, dy] = [i64::from(m.frame.0[0]) - x0, i64::from(m.frame.0[1]) - y0];
            for (y, row) in own.chunks_exact(w).enumerate() {
                let at = (y + dy as usize) * size[0] + dx as usize;
                for (to, v) in all[at..at + w].iter_mut().zip(row) {
                    *to = shown(*v);
                }
            }
        }
        pixels::soften(&mut all, size, soft.feather);
        if around {
            all.iter_mut().for_each(|v| *v = u16::MAX - *v);
        }
        let white = vec![u16::MAX; all.len() * 3];
        let data = pixels::png(&white, Some(&all), size, head.depth > 8)?;
        Some((data, [x0 as f64, y0 as f64], around))
    }

    /// A vector mask as the masks of a layer.
    /// A `density` below one lets what is outside be seen a little.
    fn outlined(&mut self, o: &Outlines, density: f64, l: &mut Drawn) {
        let [x, y] = l.place.position;
        let mut add = |this: &mut Self, mode: MaskMode, mut path: BezierPath| {
            for v in &mut path.vertices {
                *v = [v[0] - x, v[1] - y];
            }
            let id = this.id();
            let name = format!("{} {}", this.names.mask, l.masks.len() + 1);
            let mut m = Mask::new(id, name);
            m.mode = mode;
            for (path, p) in Mask::props(path).walk() {
                let name = path.last().map_or("", String::as_str);
                l.props.insert(&Mask::prop(id, name), p.clone());
            }
            if density < 1.0 {
                // What is outside is taken away, but not all of it.
                m.inverted = mode != MaskMode::Subtract;
                m.mode = MaskMode::Subtract;
                let part = Property::new(Value::Scalar(density * 100.0));
                l.props.insert(&Mask::prop(id, props::OPACITY), part);
            }
            l.masks.push_back(m);
        };
        let [w, h] = self.canvas().map(f64::from);
        let all = || BezierPath {
            vertices: vec![[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]],
            in_tangents: vec![[0.0; 2]; 4],
            out_tangents: vec![[0.0; 2]; 4],
            closed: true,
            ..BezierPath::default()
        };
        if o.paths.is_empty() {
            // Nothing is shown.
            add(self, MaskMode::Subtract, all());
            return;
        }
        for (i, (how, path)) in o.paths.iter().enumerate() {
            let first = i == 0;
            let mode = match how {
                Joined::Subtract => MaskMode::Subtract,
                // The first one of these begins with nothing, or with everything.
                Joined::Xor | Joined::Same if first && o.full => MaskMode::Subtract,
                Joined::Add | Joined::Xor | Joined::Same | Joined::Intersect if first => {
                    MaskMode::Add
                }
                Joined::Add => MaskMode::Add,
                Joined::Xor | Joined::Same => MaskMode::Difference,
                Joined::Intersect => MaskMode::Intersect,
            };
            add(self, mode, path.clone());
        }
        if o.inverted {
            add(self, MaskMode::Difference, all());
        }
    }
}

/// Whether outlines are joined in a way that masks, each of them one path, cannot be: paths that
/// make one figure, where that figure is then joined to others.
fn tangled(o: &Outlines) -> bool {
    let mut figure = (0, Joined::Add);
    o.paths.iter().enumerate().any(|(i, (how, _))| {
        if *how != Joined::Same {
            figure = (i, *how);
            return false;
        }
        figure.0 > 0 && figure.1 != Joined::Xor
    })
}

/// Whether a layer has styles that are on.
fn styled(r: &Record<'_>) -> bool {
    let block = [b"lmfx", b"lfxs", b"lfx2"]
        .into_iter()
        .find_map(|k| r.block(k));
    let Some(block) = block else { return false };
    let mut b = Bytes(block);
    b.u32();
    let Some(Val::Map(all)) = versioned(&mut b) else {
        return true;
    };
    if all.get("masterFXSwitch") == Some(&Val::Bool(false)) {
        return false;
    }
    let on = |v: &Val| v.flag(&["enab"]) == Some(true);
    all.values().any(|v| match v {
        Val::List(l) => l.iter().any(on),
        v => on(v),
    })
}
