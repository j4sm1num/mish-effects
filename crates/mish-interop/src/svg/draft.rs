// SPDX-License-Identifier: GPL-3.0-only
//! What the reader makes on its way: shapes that may still be joined, and things that need a
//! layer of their own, until they become the layers of a drawing.

use super::{
    Drawn, Kind, MAX_CLIP_POINTS, MAX_LAYERS, MAX_SHEET_DEPTH, MAX_SHEETS, Names, Picture, Sheet,
    What, clean, paint, texts,
};
use imbl::Vector;
use mish_core::drawing::{Mask, MaskMode, Shape, ShapeKind};
use mish_core::effect::Effect;
use mish_core::layer::{BlendMode, MatteMode, TrackMatte, props};
use mish_core::letters::Letters;
use mish_core::project::MAX_COMP_SIDE;
use mish_core::property::path as prop_path;
use mish_core::value::{BezierPath, Value};
use mish_core::{Id, PropGroup, Property};
use mish_vector::kurbo::{Affine, Rect, Vec2};
use std::collections::BTreeMap;

/// Shapes in the order of the file, the lowest first, with their properties.
#[derive(Clone, Default)]
pub(super) struct Run {
    pub shapes: Vec<Shape>,
    pub props: Vec<(Id, &'static str, Property)>,
    /// How many fills and strokes are among them.
    pub brushes: usize,
}

impl Run {
    pub fn append(&mut self, mut other: Run) {
        self.shapes.append(&mut other.shapes);
        self.props.append(&mut other.props);
        self.brushes += other.brushes;
    }
}

/// A text with its properties.
#[derive(Clone)]
pub(super) struct Words {
    pub text: String,
    pub letters: Letters,
    pub values: Vec<(&'static str, Value)>,
}

/// An effect with all of its parameters.
#[derive(Clone)]
pub(super) struct Made {
    pub kind: &'static str,
    pub values: Vec<(&'static str, Value)>,
}

#[derive(Clone)]
pub(super) enum Body {
    /// Their layer is not moved: the groups of the file are groups in it.
    Shapes(Run),
    Words(Box<Words>),
    /// By its place in [`Reader::pictures`].
    Picture(usize),
    /// By its place in [`Reader::sheets`].
    Sheet(usize),
}

/// What needs a layer of its own.
#[derive(Clone)]
pub(super) struct Draft {
    pub body: Body,
    /// From the layer to where the parts beside it are. Nothing for shapes.
    pub place: Affine,
    /// Each is the outlines of one clip, which clip together; the clips cut one another.
    pub clips: Vec<Vec<BezierPath>>,
    /// In the pixels of the layer. They come after the clips.
    pub effects: Vec<Made>,
    pub opacity: f64,
    pub matte: Option<Box<(Draft, MatteMode)>>,
    pub blend: BlendMode,
    /// It is known that it blends with more than it should.
    pub leaks: bool,
    pub name: String,
}

impl Draft {
    pub fn of(run: Run, name: &str) -> Draft {
        Draft::new(Body::Shapes(run), Affine::IDENTITY, name)
    }

    pub fn new(body: Body, place: Affine, name: &str) -> Draft {
        Draft {
            body,
            place,
            clips: Vec::new(),
            effects: Vec::new(),
            opacity: 1.0,
            matte: None,
            blend: BlendMode::Normal,
            leaks: false,
            name: name.to_owned(),
        }
    }

    /// Whether the next thing that is done to it can be done by its own layer. A layer is
    /// clipped first, then come its effects, its opacity with its matte, and its blending.
    fn takes(&self, step: Step) -> bool {
        self.blend == BlendMode::Normal
            && match step {
                Step::Clip => self.effects.is_empty(),
                Step::Filter => {
                    self.opacity == 1.0
                        && self.matte.is_none()
                        && self.effects.is_empty()
                        && matches!(self.body, Body::Shapes(_) | Body::Sheet(_))
                }
                Step::Matte => self.matte.is_none(),
                Step::Opacity | Step::Blend => true,
            }
    }
}

/// What is done to a group as a whole, in this order.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Step {
    Filter,
    Clip,
    Matte,
    Opacity,
    Blend,
}

pub(super) enum Part {
    Run(Run),
    Own(Box<Draft>),
}

/// What groups that were not kept as groups leave to the figures in them.
#[derive(Clone, Copy)]
pub(super) struct Carry {
    pub by: Affine,
    pub opacity: f64,
    /// From the group that was kept last to the picture.
    pub place: Affine,
}

impl Default for Carry {
    fn default() -> Self {
        Carry {
            by: Affine::IDENTITY,
            opacity: 1.0,
            place: Affine::IDENTITY,
        }
    }
}

pub(super) struct Reader<'a> {
    pub names: &'a Names<'a>,
    pub fonts: &'a texts::Fonts,
    pub next: u64,
    /// Shapes made so far, of every kind.
    pub shapes: usize,
    /// How many more things may get a layer of their own.
    pub own_left: usize,
    /// How many more points of clips may be gone through.
    clip_points: usize,
    /// What is seen of the picture, or of the sheet that is being made.
    pub canvas: Rect,
    pub left_out: BTreeMap<What, (usize, String)>,
    /// Figures without a name so far.
    pub unnamed: usize,
    pub sheets: Vec<Sheet>,
    pub pictures: Vec<Picture>,
}

impl<'a> Reader<'a> {
    pub fn new(names: &'a Names<'a>, canvas: Rect, fonts: &'a texts::Fonts) -> Reader<'a> {
        Reader {
            names,
            fonts,
            next: 1,
            shapes: 0,
            own_left: MAX_LAYERS / 2,
            clip_points: MAX_CLIP_POINTS,
            canvas,
            left_out: BTreeMap::new(),
            unnamed: 0,
            sheets: Vec::new(),
            pictures: Vec::new(),
        }
    }

    pub fn id(&mut self) -> Id {
        self.next += 1;
        Id(self.next - 1)
    }

    pub fn note(&mut self, what: What, at: &str) {
        let entry = self.left_out.entry(what).or_insert_with(|| (0, clean(at)));
        entry.0 += 1;
    }

    /// Whether `points` more points of clips may be gone through.
    pub fn spend(&mut self, points: usize) -> bool {
        let left = self.clip_points.checked_sub(points);
        self.clip_points = left.unwrap_or(0);
        left.is_some()
    }

    /// A shape of `kind` with `values` in place of those a new one has.
    pub fn shape(
        &mut self,
        run: &mut Run,
        name: &str,
        kind: ShapeKind,
        values: &[(&'static str, Value)],
    ) -> Shape {
        let id = self.id();
        self.shapes += 1;
        for (n, mut p) in kind.defaults() {
            if let Some((_, v)) = values.iter().find(|(k, _)| *k == n) {
                p.value = v.clone();
            }
            run.props.push((id, n, p));
        }
        Shape::new(id, clean(name), kind)
    }

    /// A group around `inside`, which is in the order of the file.
    pub fn wrap(&mut self, run: &mut Run, name: &str, by: Affine, opacity: f64) {
        let mut inside = std::mem::take(&mut run.shapes);
        // A shape layer has the topmost first.
        inside.reverse();
        let kind = ShapeKind::Group {
            items: inside.into_iter().collect(),
        };
        let mut values = paint::placed(by);
        values.push((props::OPACITY, Value::Scalar(opacity * 100.0)));
        let group = self.shape(run, name, kind, &values);
        run.shapes.push(group);
    }

    /// Put a draft into a group called `name` that is at `by` and this opaque.
    pub fn moved(&mut self, draft: &mut Draft, name: &str, by: Affine, opacity: f64) {
        match &mut draft.body {
            Body::Shapes(run) if draft.effects.is_empty() => self.wrap(run, name, by, opacity),
            Body::Shapes(run) => {
                self.wrap(run, name, by, 1.0);
                draft.opacity *= opacity;
            }
            _ => {
                draft.place = by * draft.place;
                draft.opacity *= opacity;
            }
        }
        for path in draft.clips.iter_mut().flatten() {
            *path = paint::moved(path, by);
        }
        if let Some(matte) = &mut draft.matte {
            self.moved(&mut matte.0, name, by, 1.0);
        }
    }

    /// Every part as one with a layer of its own.
    pub fn own<'p>(&mut self, parts: &'p mut [Part], name: &str) -> Vec<&'p mut Draft> {
        let mut out = Vec::with_capacity(parts.len());
        for part in parts {
            if let Part::Run(run) = part {
                self.own_left = self.own_left.saturating_sub(1);
                *part = Part::Own(Box::new(Draft::of(std::mem::take(run), name)));
            }
            if let Part::Own(draft) = part {
                if draft.name.is_empty() {
                    draft.name = name.to_owned();
                }
                out.push(&mut **draft);
            }
        }
        out
    }

    fn depth(&self, d: &Draft) -> usize {
        let own = match &d.body {
            Body::Sheet(i) => self.sheets[*i].depth,
            _ => 0,
        };
        let matte = d.matte.as_ref().map_or(0, |m| self.depth(&m.0));
        own.max(matte)
    }

    /// Whether `parts` can become one sheet.
    pub fn room(&self, parts: &[Part]) -> bool {
        let depth = |p: &Part| match p {
            Part::Run(_) => 0,
            Part::Own(d) => self.depth(d),
        };
        self.own_left > 0
            && self.sheets.len() < MAX_SHEETS
            && parts.iter().map(depth).max().unwrap_or(0) < MAX_SHEET_DEPTH
    }

    /// `parts` as one picture. `to` leads from where they are to the pixels of the sheet, and
    /// `frame` is what of them it shows.
    pub fn nest(&mut self, parts: Vec<Part>, to: Affine, frame: Rect, name: &str) -> Draft {
        let most = f64::from(MAX_COMP_SIDE);
        // Whole pixels, but not one more for the noise of a calculation.
        let (x, y) = ((frame.x0 + 1e-6).floor(), (frame.y0 + 1e-6).floor());
        let side = |from: f64, to: f64| ((to - 1e-6).ceil() - from).clamp(1.0, most);
        let size = [side(x, frame.x1), side(y, frame.y1)];
        let several = parts.len() > 1;
        let (mut layers, mut depth) = (Vec::new(), 0);
        for (i, part) in parts.into_iter().enumerate() {
            let mut draft = match part {
                Part::Run(run) => Draft::of(run, ""),
                Part::Own(draft) => *draft,
            };
            if to != Affine::IDENTITY {
                self.moved(&mut draft, self.names.group, to, 1.0);
            }
            depth = depth.max(self.depth(&draft));
            let number = several.then_some(i + 1);
            self.drawn(draft, number, Vec2::new(x, y), &mut layers);
        }
        layers.reverse();
        self.own_left = self.own_left.saturating_sub(1);
        let id = self.id();
        let title = if name.is_empty() {
            format!("{} {}", self.names.group, self.sheets.len() + 1)
        } else {
            name.to_owned()
        };
        self.sheets.push(Sheet {
            id,
            name: clean(&title),
            size: size.map(|s| s as u32),
            layers,
            depth: depth + 1,
        });
        let place = to.inverse() * Affine::translate((x, y));
        Draft::new(Body::Sheet(self.sheets.len() - 1), place, name)
    }

    /// `parts` as one layer that takes `step`: the one they are, or a sheet of them. `place`
    /// leads from where they are to the picture. None if there is no room for one more.
    pub fn one<'p>(
        &mut self,
        parts: &'p mut Vec<Part>,
        step: Step,
        place: Affine,
        name: &str,
    ) -> Option<&'p mut Draft> {
        let fits = parts.len() == 1 && self.own_left > 0 && self.own(parts, name)[0].takes(step);
        if !fits {
            if !self.room(parts) {
                return None;
            }
            let all = std::mem::take(parts);
            let sheet = self.nest(all, place, self.canvas, name);
            parts.push(Part::Own(Box::new(sheet)));
        }
        match parts.first_mut() {
            Some(Part::Own(draft)) => Some(draft),
            _ => None,
        }
    }

    /// Adds the layers of a draft, the lowest first. `corner` is that of their composition.
    pub fn drawn(
        &mut self,
        draft: Draft,
        number: Option<usize>,
        corner: Vec2,
        out: &mut Vec<Drawn>,
    ) {
        let id = self.id();
        let name = match (draft.name.is_empty(), number) {
            (false, _) => clean(&draft.name),
            (true, Some(n)) => format!("{} {n}", clean(self.names.layer)),
            (true, None) => clean(self.names.layer),
        };
        let mut above = Vec::new();
        let matte = draft.matte.map(|matte| {
            let (mut cut, mode) = *matte;
            if cut.name.is_empty() || cut.name == draft.name {
                cut.name = format!("{name} – {}", self.names.mask);
            }
            self.own_left = self.own_left.saturating_sub(1);
            self.drawn(cut, None, corner, &mut above);
            above[0].seen = false;
            TrackMatte {
                layer: above[0].id,
                mode,
            }
        });
        let mut props = PropGroup::default();
        let mut shapes = Vector::new();
        // From the layer to the space the clips are in.
        let at = draft.place;
        let kind = match draft.body {
            Body::Shapes(run) => {
                for (shape, name, p) in run.props {
                    props.insert(&Shape::prop(shape, name), p);
                }
                shapes = run.shapes.into_iter().rev().collect();
                Kind::Shapes
            }
            Body::Words(words) => {
                for (name, v) in words.values {
                    props.insert(&prop_path(&[props::TEXT, name]), Property::new(v));
                }
                Kind::Text {
                    text: words.text,
                    letters: words.letters,
                }
            }
            Body::Picture(i) => Kind::Picture(self.pictures[i].id),
            Body::Sheet(i) => Kind::Sheet(self.sheets[i].id),
        };
        let (place, outer) = paint::laid(Affine::translate(-corner) * at);
        let holder = outer.map(|place| {
            let id = self.id();
            above.push(Drawn {
                id,
                name: name.clone(),
                kind: Kind::Holder,
                place,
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
            });
            id
        });
        let mut masks = Vector::new();
        // Masks join one after another: several outlines can be added together only before
        // anything is cut from them. So the one clip that may have several comes first.
        let mut clips = draft.clips;
        clips.sort_by_key(|set| std::cmp::Reverse(set.len()));
        let back = (at != Affine::IDENTITY).then(|| at.inverse());
        for (i, set) in clips.into_iter().enumerate() {
            for path in set {
                let path = back.map_or_else(|| path.clone(), |by| paint::moved(&path, by));
                let mask = self.id();
                let n = masks.len() + 1;
                let mut m = Mask::new(mask, format!("{} {n}", self.names.clip));
                if i > 0 {
                    m.mode = MaskMode::Intersect;
                }
                for (path, p) in Mask::props(path).walk() {
                    let name = path.last().map_or("", String::as_str);
                    props.insert(&Mask::prop(mask, name), p.clone());
                }
                masks.push_back(m);
            }
        }
        let mut effects = Vector::new();
        for made in draft.effects {
            let id = self.id();
            for (name, v) in made.values {
                let p = match (name, &v) {
                    ("center", _) => Property::spatial(v),
                    _ => Property::new(v),
                };
                props.insert(&Effect::prop(id, name), p);
            }
            effects.push_back(Effect::new(id, made.kind));
        }
        out.push(Drawn {
            id,
            name,
            kind,
            place,
            holder,
            opacity: draft.opacity.clamp(0.0, 1.0),
            blend: draft.blend,
            matte,
            seen: true,
            kept_in: false,
            open: false,
            shapes,
            masks,
            effects,
            props,
        });
        out.append(&mut above);
    }

    /// Whether `draft` may be cut by one more clip of these outlines with masks alone.
    pub fn masks_say(draft: &Draft, sets: &[Vec<BezierPath>]) -> bool {
        let all = draft.clips.iter().chain(sets);
        draft.effects.is_empty() && all.filter(|s| s.len() > 1).count() <= 1
    }
}
