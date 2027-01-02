// SPDX-License-Identifier: GPL-3.0-only
//! An SVG file as layers.
//!
//! The file is read by `usvg`: it resolves styles, units, `use` and the view box, and gives
//! every figure as a path with its paint. Here that tree becomes what a shape layer holds: a
//! group for a group, and for every figure a group with its paths, its stroke and its fill.
//! Text becomes text layers, and pictures inside the file become footage.
//!
//! A shape layer cannot cut a group of shapes by a path, and a group there is transparent part
//! by part, not as a whole. So what is clipped, what is transparent as a whole and what is
//! blended in another way gets a layer of its own, with the clip as its masks; the layers are
//! given in the order of the file. What needs several layers as one picture goes into a
//! composition of its own, a [`Sheet`]. A mask, and a clip with holes, is a layer that the one
//! it cuts has as its track matte. What has no counterpart at all is counted in
//! [`Drawing::left_out`].

mod cuts;
mod draft;
mod even;
mod figure;
mod filters;
mod graph;
mod group;
pub(crate) mod paint;
mod patterns;
mod saved;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_parts;
mod texts;

use crate::lottie::Film;
use draft::{Carry, Draft, Part, Reader};
use imbl::Vector;
use mish_core::drawing::{Mask, Shape, ShapeKind};
use mish_core::effect::Effect;
use mish_core::layer::{BlendMode, TrackMatte, props};
use mish_core::letters::Letters;
use mish_core::project::{Footage, MAX_COMP_SIDE};
use mish_core::property::path as prop_path;
use mish_core::value::Value;
use mish_core::{Command, CompSettings, Id, Layer, LayerKind, LayerRef, PropGroup, Property, Time};
use mish_vector::kurbo::Rect;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A file larger than this is not read.
pub const MAX_BYTES: usize = 64 << 20;
/// A drawing with more shapes than this, groups and paints counted, is not carried over: no
/// timeline could show them.
pub const MAX_SHAPES: usize = 100_000;
/// About as many layers as a drawing becomes at most: once half as many things have one of
/// their own, the next ones get none, and what lies between them makes the other half.
pub const MAX_LAYERS: usize = 256;
/// Elements nested deeper than this are a broken file.
const MAX_XML_DEPTH: u32 = 128;
/// Compositions inside that of the drawing: each is a picture of its own to be drawn.
const MAX_SHEETS: usize = 64;
/// How deep they lie in each other at most.
const MAX_SHEET_DEPTH: usize = 12;
/// A clip of more outlines than this is not made of masks.
const MAX_CLIP_OUTLINES: usize = 64;
/// How many points of clips, masks and patterns are gone through, and kept, in one drawing.
/// Every use of one counts again, so a small file can ask for any number of them.
const MAX_CLIP_POINTS: usize = 1_000_000;
/// More elements and texts than this are not read. usvg stops at a million elements, but only
/// once all of them are in memory.
const MAX_NODES: u32 = 2_000_000;

/// What an SVG file draws.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawing {
    /// Its width and height in pixels.
    pub size: [f64; 2],
    /// The topmost first, as a composition has them. Their places are those of the picture:
    /// shapes that are not moved lie right.
    pub layers: Vec<Drawn>,
    /// The compositions that its layers and those of other sheets show. One comes after those
    /// that are in it.
    pub sheets: Vec<Sheet>,
    /// The pictures inside the file. Somebody has to write them out and tell
    /// [`Drawing::commands`] what was found in them: nothing is written here.
    pub pictures: Vec<Picture>,
    /// What the file has and the layers do not, or not exactly.
    pub left_out: Vec<LeftOut>,
    /// The folder for the sheets and the pictures, if there are any.
    pub(crate) folder: Option<(Id, String)>,
    /// An animation: its compositions are made already, and there are no `layers`.
    pub(crate) film: Option<Film>,
    /// How many ids it takes in a project: one for its composition and one for each layer,
    /// shape, mask and effect, each sheet, each picture and their folder.
    pub ids: u64,
}

/// Several layers that are one picture.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub id: Id,
    pub name: String,
    pub size: [u32; 2],
    /// The topmost first.
    pub layers: Vec<Drawn>,
    /// How many sheets lie in each other here, this one counted.
    pub(crate) depth: usize,
}

/// A picture of pixels inside a file.
#[derive(Clone, Debug, PartialEq)]
pub struct Picture {
    pub id: Id,
    pub name: String,
    /// The ending of a file of its kind, "png".
    pub kind: &'static str,
    pub data: Arc<Vec<u8>>,
}

impl Drawing {
    /// What puts it into a project: a composition `comp` called `name` with its layers. It is
    /// as large as the drawing, white behind it as a browser shows it, and otherwise as `like`
    /// says. All of [`Drawing::ids`] have to be free from `comp` on. `pictures` is what became
    /// of [`Drawing::pictures`], in their order; the layers of one that is missing are empty.
    pub fn commands(
        &self,
        comp: Id,
        name: &str,
        parent: Option<Id>,
        like: &CompSettings,
        pictures: &[Option<Footage>],
    ) -> Vec<Command> {
        let side = |s: f64| (s.ceil() as u32).clamp(1, MAX_COMP_SIDE);
        let settings = |[width, height]: [u32; 2], background: [f64; 3]| CompSettings {
            width,
            height,
            pixel_aspect: [1, 1],
            background,
            ..like.clone()
        };
        let mut out = Vec::new();
        if self.film.is_none() {
            out.push(Command::AddComp {
                id: comp,
                name: clean(name),
                parent,
                settings: settings(self.size.map(side), [1.0; 3]),
            });
        }
        let mut inside = parent;
        if let Some((id, name)) = &self.folder {
            let id = after(comp, *id);
            out.push(Command::AddFolder {
                id,
                name: name.clone(),
                parent,
            });
            inside = Some(id);
        }
        let mut there = Vec::new();
        for (p, footage) in self.pictures.iter().zip(pictures) {
            let Some(footage) = footage else { continue };
            there.push(p.id);
            out.push(Command::AddFootage {
                id: after(comp, p.id),
                name: p.name.clone(),
                parent: inside,
                footage: footage.clone(),
            });
        }
        if let Some(film) = &self.film {
            let there: Vec<Id> = there.iter().map(|id| after(comp, *id)).collect();
            let blur = like.motion_blur;
            out.extend(film.commands(comp, name, [parent, inside], blur, &there));
            return out;
        }
        let add = |out: &mut Vec<Command>, to: Id, layers: &[Drawn]| {
            let mut mattes = Vec::new();
            for (index, l) in layers.iter().enumerate() {
                let mut layer = l.layer(Time::ZERO, like.duration, comp);
                if let Kind::Picture(id) = l.kind
                    && !there.contains(&id)
                {
                    layer.kind = LayerKind::Null;
                }
                let id = after(comp, l.id);
                // What cuts a layer may lie below it: then it is not there yet.
                let below =
                    |m: &TrackMatte| layers[index..].iter().any(|l| after(comp, l.id) == m.layer);
                if layer.track_matte.as_ref().is_some_and(below) {
                    mattes.push(Command::SetTrackMatte {
                        at: LayerRef {
                            comp: to,
                            layer: id,
                        },
                        matte: layer.track_matte.take(),
                    });
                }
                out.push(Command::AddLayer {
                    comp: to,
                    id,
                    index,
                    layer: Box::new(layer),
                });
            }
            out.append(&mut mattes);
        };
        for s in &self.sheets {
            let id = after(comp, s.id);
            out.push(Command::AddComp {
                id,
                name: s.name.clone(),
                parent: inside,
                settings: settings(s.size, [0.0; 3]),
            });
            add(&mut out, id, &s.layers);
        }
        add(&mut out, comp, &self.layers);
        out
    }
}

/// What a layer of a drawing shows.
#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Shapes,
    /// One colour all over its size.
    Solid {
        color: [f64; 3],
        size: [u32; 2],
    },
    Text {
        text: String,
        letters: Letters,
    },
    /// The [`Picture`] with this id.
    Picture(Id),
    /// The [`Sheet`] with this id.
    Sheet(Id),
    /// Nothing: it turns and stretches the layer that is tied to it, which by itself could
    /// not lean.
    Holder,
}

/// Where a layer is: around its corner, or the start of its text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub position: [f64; 2],
    /// In percent.
    pub scale: [f64; 2],
    pub rotation: f64,
}

impl Default for Place {
    fn default() -> Self {
        Place {
            position: [0.0; 2],
            scale: [100.0; 2],
            rotation: 0.0,
        }
    }
}

/// One layer of a drawing.
#[derive(Clone, Debug, PartialEq)]
pub struct Drawn {
    /// This and the ids of its shapes and masks count from that of the composition.
    pub id: Id,
    pub name: String,
    pub kind: Kind,
    pub place: Place,
    /// The [`Kind::Holder`] it is tied to.
    pub holder: Option<Id>,
    /// From 0 to 1.
    pub opacity: f64,
    pub blend: BlendMode,
    pub matte: Option<TrackMatte>,
    /// False for a layer that is only there to cut another one.
    pub seen: bool,
    /// It is drawn only where there is something under it.
    pub kept_in: bool,
    /// Of a sheet: its layers are blended with what is under it, as if it were not there.
    pub open: bool,
    pub shapes: Vector<Shape>,
    pub masks: Vector<Mask>,
    pub effects: Vector<Effect>,
    /// `shapes.<id>.<name>`, `masks.<id>.<name>`, `effects.<id>.<name>` and `text.<name>`.
    pub props: PropGroup,
}

impl Drawn {
    /// The layer it is in the composition `comp`, shown from `in_point` to `out_point`.
    pub fn layer(&self, in_point: Time, out_point: Time, comp: Id) -> Layer {
        let kind = match &self.kind {
            Kind::Shapes => LayerKind::Shape,
            Kind::Solid {
                color: [r, g, b],
                size: [width, height],
            } => LayerKind::Solid {
                color: [*r, *g, *b, 1.0],
                width: *width,
                height: *height,
            },
            Kind::Text { text, letters } => LayerKind::Text {
                text: text.clone(),
                letters: letters.clone(),
            },
            Kind::Picture(id) => LayerKind::Footage {
                item: after(comp, *id),
            },
            Kind::Sheet(id) => LayerKind::Comp {
                item: after(comp, *id),
            },
            Kind::Holder => LayerKind::Null,
        };
        let mut l = Layer::new(self.name.clone(), kind, in_point, out_point);
        l.blend_mode = self.blend;
        l.parent = self.holder.map(|id| after(comp, id));
        l.track_matte = self.matte.map(|m| TrackMatte {
            layer: after(comp, m.layer),
            ..m
        });
        l.switches.visible = self.seen;
        l.switches.collapse = self.open;
        l.preserve_transparency = self.kept_in;
        l.shapes = self.shapes.iter().map(|s| numbered(s, comp)).collect();
        l.masks = self.masks.clone();
        for m in &mut l.masks {
            m.id = after(comp, m.id);
        }
        l.effects = self.effects.clone();
        for e in &mut l.effects {
            e.id = after(comp, e.id);
        }
        for (mut path, p) in self.props.walk() {
            // `shapes.<id>.<name>`.
            if let Some(id) = path.get_mut(1)
                && let Ok(own) = id.parse()
            {
                *id = after(comp, Id(own)).0.to_string();
            }
            l.props.insert(&path, p.clone());
        }
        let mut set = |name: &str, value: Value| {
            let at = prop_path(&[props::TRANSFORM, name]);
            let p = match value {
                Value::Vec3(_) if name == props::POSITION => Property::spatial(value),
                _ => Property::new(value),
            };
            l.props.insert(&at, p);
        };
        set(props::OPACITY, Value::Scalar(self.opacity * 100.0));
        let Place {
            position: [x, y],
            scale: [w, h],
            rotation,
        } = self.place;
        set(props::POSITION, Value::Vec3([x, y, 0.0]));
        set(props::SCALE, Value::Vec3([w, h, 100.0]));
        set(props::ROTATION_Z, Value::Scalar(rotation));
        l
    }
}

/// An id of a drawing in a project where its composition is `comp`.
pub(crate) fn after(comp: Id, own: Id) -> Id {
    Id(comp.0.saturating_add(own.0))
}

/// A shape and all in it with the ids they have there.
pub(crate) fn numbered(s: &Shape, comp: Id) -> Shape {
    let mut s = s.clone();
    s.id = after(comp, s.id);
    if let ShapeKind::Group { items } = &mut s.kind {
        *items = items.iter().map(|s| numbered(s, comp)).collect();
    }
    s
}

/// Something a file has that did not come over, or not exactly.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum What {
    /// A text that no text layer can set as the file does: it became outlines.
    Text,
    /// A text in a font that is not here: it became outlines of another font.
    Font,
    /// A picture that the file only points to, or one of a kind that is not read.
    Picture,
    /// A fill or a line painted with a pattern is left out.
    Pattern,
    /// A mask of brightness or transparency: what it hides is drawn whole.
    Mask,
    /// A filter that is not one of blurs, shadows and colours: drawn without it.
    Filter,
    /// Colours that the file mixes as light are mixed as they are on the screen.
    Light,
    /// A group that is transparent as a whole became several layers, which are transparent
    /// each for itself.
    GroupOpacity,
    /// A group blended as a whole became several layers, which are blended each for itself.
    GroupBlend,
    /// Something blended with its group only is blended with what is under the group, too.
    Isolation,
    /// A radial gradient whose middle is not where its colours begin: they begin in the middle.
    FocalPoint,
    /// A gradient that repeats or turns back goes on in its last colour.
    Spread,
    /// A radial gradient that is not round, on a line: it is round there.
    StretchedLine,
    /// Dashes of very many lengths: the first dash and gap are repeated.
    Dashes,
    /// A clip that could not be kept: what it cuts is drawn whole.
    Clip,
    /// Pages after the first.
    Pages,
    /// A gradient over a mesh or by a formula: it became a picture.
    Shading,
    /// Things in a group that cut out what is under them there are laid over it.
    Knockout,
    /// A layer that changes the colours of those below it is left out.
    Adjustment,
    /// Shadows, lines and the like that a layer has are left out.
    Style,
    /// A layer that is seen only where it, or what is below it, is bright or dark enough is
    /// seen everywhere.
    Range,
    /// A group that is no picture of its own, but has a mask, is blended by itself.
    Through,
    /// A layer with another opacity for its colours only, in a mode where that is not the same.
    Inside,
    /// A text that no text layer can set as the file does: it became a picture.
    Lettering,
    /// A text in a font that is not here: it became a picture.
    Typeface,
    /// A shape or a fill that is more than one colour: it became a picture.
    Painted,
    /// A fill of more than one colour that the file has no pixels of is left out.
    Unpainted,
    /// Something of a kind that is not read, such as a camera or a sound, is left out.
    Unknown,
    /// A value that a script works out keeps its keyframes only.
    Expression,
    /// Letters that move by themselves, or a text along a path, came over as a plain text.
    Animator,
    /// A layer that is turned in space lies flat.
    Depth,
    /// A layer that leans stands upright.
    Skew,
    /// A fill or a line with a blending mode of its own is laid over the others.
    PaintBlend,
    /// A font is not here: the text is set in another one.
    OtherFont,
}

/// How often something was left out, and where first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LeftOut {
    pub what: What,
    pub times: usize,
    /// The name of the first thing it was found at; empty if that has none.
    pub at: String,
}

/// Names for what has none in the file.
#[derive(Clone, Copy, Debug)]
pub struct Names<'a> {
    pub layer: &'a str,
    pub group: &'a str,
    pub shape: &'a str,
    pub path: &'a str,
    pub fill: &'a str,
    pub stroke: &'a str,
    pub clip: &'a str,
    pub text: &'a str,
    pub picture: &'a str,
    pub mask: &'a str,
    pub pattern: &'a str,
    pub shadow: &'a str,
    /// The folder for what the composition of the drawing is made of, after its name.
    pub parts: &'a str,
}

impl Default for Names<'_> {
    fn default() -> Self {
        Names {
            layer: "Shapes",
            group: "Group",
            shape: "Shape",
            path: "Path",
            fill: "Fill",
            stroke: "Stroke",
            clip: "Clip",
            text: "Text",
            picture: "Picture",
            mask: "Mask",
            pattern: "Pattern",
            shadow: "Shadow",
            parts: "parts",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Error {
    #[error("the file is larger than {} MB", .0 >> 20)]
    TooLarge(usize),
    #[error("a packed SVG is not read: unpack it first")]
    Packed,
    #[error("not an SVG file: {0}")]
    NotSvg(String),
    #[error("the picture has no size")]
    NoSize,
    #[error("the picture is larger than {MAX_COMP_SIDE} pixels on a side")]
    TooWide,
    #[error("more than {MAX_SHAPES} shapes")]
    TooManyShapes,
    #[error("more than {} layers", crate::psd::MAX_LAYERS)]
    TooManyLayers,
    #[error("not a Lottie animation, or a broken one: {0}")]
    NotLottie(String),
    #[error("not a PSD file, or a broken one: {0}")]
    NotPsd(String),
    #[error("nothing in it can be drawn")]
    Empty,
    #[error("not a PDF file, or a broken one: {0}")]
    NotPdf(String),
    #[error("the file opens with a password only")]
    Locked,
    #[error("the file has no PDF inside: save it again with one")]
    PostScript,
    #[error("reading the page takes too long")]
    TooLong,
}

/// Read an SVG file.
pub fn read(data: &[u8], names: &Names<'_>) -> Result<Drawing, Error> {
    read_with(data, names, &[])
}

/// Read a drawing that names the PNG files in `given` as `mish:0`, `mish:1` and so on.
pub(crate) fn read_with(
    data: &[u8],
    names: &Names<'_>,
    given: &[Arc<Vec<u8>>],
) -> Result<Drawing, Error> {
    if data.len() > MAX_BYTES {
        return Err(Error::TooLarge(MAX_BYTES));
    }
    // usvg would unpack it without a limit to what comes out.
    if data.starts_with(&[0x1f, 0x8b]) {
        return Err(Error::Packed);
    }
    let options = usvg::Options {
        max_depth: MAX_XML_DEPTH,
        ..usvg::Options::default()
    };
    // Only pictures inside the file are taken. One it points to is not opened: a file from
    // somebody else must not make the program open others.
    let pictures = AtomicUsize::new(0);
    let inside = usvg::ImageHrefResolver::default_data_resolver();
    let fonts = texts::Fonts::default();
    let resolvers = usvg::Resolvers {
        image_href: usvg::ImageHrefResolver {
            resolve_data: Box::new(|kind, data, options, resolvers| {
                // usvg would unpack it without a limit to what comes out.
                let packed = data.starts_with(&[0x1f, 0x8b]);
                let found = (!packed).then(|| inside(kind, data, options, resolvers));
                let found = found.flatten().filter(|found| match found {
                    usvg::ImageKind::SVG(_) => true,
                    usvg::ImageKind::JPEG(d)
                    | usvg::ImageKind::PNG(d)
                    | usvg::ImageKind::GIF(d)
                    | usvg::ImageKind::WEBP(d) => imagesize::blob_size(d).is_ok(),
                });
                if found.is_none() {
                    pictures.fetch_add(1, Ordering::Relaxed);
                }
                found
            }),
            resolve_string: Box::new(|href, _, _| {
                let n = href.strip_prefix("mish:").and_then(|n| n.parse().ok());
                let own = n.and_then(|n: usize| given.get(n)).cloned();
                if own.is_none() {
                    pictures.fetch_add(1, Ordering::Relaxed);
                }
                own.map(usvg::ImageKind::PNG)
            }),
        },
        font: &fonts,
    };
    let doc = parse(data)?;
    let tree = usvg::Tree::from_xmltree(&doc, &options, &resolvers).map_err(|e| match e {
        usvg::Error::InvalidSize => Error::NoSize,
        e => Error::NotSvg(e.to_string()),
    })?;
    drop(doc);
    let size = [
        paint::wide(tree.size().width()),
        paint::wide(tree.size().height()),
    ];
    if !(size[0] > 0.0 && size[1] > 0.0) {
        return Err(Error::NoSize);
    }
    if size.iter().any(|s| *s > f64::from(MAX_COMP_SIDE)) {
        return Err(Error::TooWide);
    }
    let canvas = Rect::new(0.0, 0.0, size[0], size[1]);
    let mut r = Reader::new(names, canvas, &fonts);
    for _ in 0..pictures.load(Ordering::Relaxed) {
        r.note(What::Picture, "");
    }
    let mut parts = r.group(tree.root(), Carry::default(), 0, "");
    // The picture is by itself: nothing in it blends with the page it is on.
    r.isolate(&mut parts, None);
    if r.shapes > MAX_SHAPES {
        return Err(Error::TooManyShapes);
    }
    if parts.is_empty() {
        return Err(Error::Empty);
    }
    let several = parts.len() > 1;
    let mut layers = Vec::with_capacity(parts.len());
    for (i, part) in parts.into_iter().enumerate() {
        let draft = match part {
            Part::Run(run) => Draft::of(run, ""),
            Part::Own(draft) => *draft,
        };
        r.drawn(
            draft,
            several.then_some(i + 1),
            Default::default(),
            &mut layers,
        );
    }
    // The last of the file is the topmost.
    layers.reverse();
    let sheets = r.sheets.iter().flat_map(|s| &s.layers);
    let all = layers.iter().chain(sheets).flat_map(|l| l.props.walk());
    if all.into_iter().any(|(_, p)| !p.value.is_valid()) {
        return Err(Error::NotSvg("a number in it is too large".to_owned()));
    }
    let folder = (!r.sheets.is_empty() || !r.pictures.is_empty()).then(|| {
        let name = format!("{} – {}", names.layer, names.parts);
        (r.id(), clean(&name))
    });
    let left_out = r.left_out.into_iter();
    let left_out = left_out.map(|(what, (times, at))| LeftOut { what, times, at });
    Ok(Drawing {
        size,
        layers,
        sheets: r.sheets,
        pictures: r.pictures,
        left_out: left_out.collect(),
        folder,
        film: None,
        ids: r.next,
    })
}

/// The file as XML, with limits to what a small one can grow to.
fn parse(data: &[u8]) -> Result<usvg::roxmltree::Document<'_>, Error> {
    let text = std::str::from_utf8(data).map_err(|e| Error::NotSvg(e.to_string()))?;
    // Illustrator names its namespaces by entities, so they have to be read. Each is put in
    // wherever it is named, and one made of others would grow with every step.
    let mut longest = 0;
    for entity in text.split("<!ENTITY").skip(1) {
        let odd = || Error::NotSvg("an entity in it is not a plain text".to_owned());
        let quote = entity.find(['"', '\'']).ok_or_else(odd)?;
        let (mark, value) = entity[quote..].split_at(1);
        let value = &value[..value.find(mark).ok_or_else(odd)?];
        if value.contains('&') {
            return Err(odd());
        }
        longest = longest.max(value.len());
    }
    let uses = text.bytes().filter(|b| *b == b'&').count();
    if longest.saturating_mul(uses) > MAX_BYTES {
        return Err(Error::TooLarge(MAX_BYTES));
    }
    let options = usvg::roxmltree::ParsingOptions {
        allow_dtd: true,
        nodes_limit: MAX_NODES,
        ..usvg::roxmltree::ParsingOptions::default()
    };
    usvg::roxmltree::Document::parse_with_options(text, options)
        .map_err(|e| Error::NotSvg(e.to_string()))
}

/// A name the project takes: without what cannot be shown, and not endless.
pub(crate) fn clean(name: &str) -> String {
    let kept = name.chars().filter(|c| !c.is_control());
    kept.take(200).collect::<String>().trim().to_owned()
}
