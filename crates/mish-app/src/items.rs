// SPDX-License-Identifier: GPL-3.0-only
//! Masks, shapes, effects and animators in lists and panels: their names and icons, what can be
//! chosen for them besides their properties, and new ones.

use crate::i18n::{tr, trf};
use crate::icons::Icon;
use crate::widgets;
use egui::Ui;
use mish_anim::drawing::{self, Item};
use mish_core::animator::{Animator, Join, RangeShape, SelectorKind, Unit};
use mish_core::drawing::{
    FillRule, LineCap, LineJoin, Mask, MaskMode, MergeMode, PaintKind, Shape, ShapeKind,
    StrokeWidth, find,
};
use mish_core::effect::Effect;
use mish_core::layer::props;
use mish_core::property::{PropGroup, PropNode};
use mish_core::value::{BezierPath, Value};
use mish_core::{Command, Id, Layer, LayerRef};
use std::collections::BTreeSet;

/// Something of a mask or a shape that does not change over time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Set {
    Mode(MaskMode),
    Inverted(bool),
    Locked(bool),
    /// The colour of a mask's outline.
    Label(u8),
    Visible(bool),
    Paint(PaintKind),
    Rule(FillRule),
    Cap(LineCap),
    Join(LineJoin),
    Star(bool),
    /// Paths are trimmed one after another.
    InARow(bool),
    /// New points are smooth.
    Smooth(bool),
    /// Copies lie above the one before them.
    Above(bool),
    Merge(MergeMode),
    Width(StrokeWidth),
    /// What turns as one.
    Around(Unit),
    /// What is selected as one.
    Per(Unit),
    /// How a selector goes together with those above it.
    Together(Join),
    Range(RangeShape),
    /// Ends in letters, words or lines, not in percent.
    Counted(bool),
    Shuffled(bool),
    /// Both directions wander alike.
    Alike(bool),
}

/// One of several: its name, what it is now and what it can be, by the keys of their names.
#[derive(Clone, Debug, PartialEq)]
pub struct Choice {
    pub name: &'static str,
    pub now: Set,
    pub options: Vec<(&'static str, Set)>,
}

impl Choice {
    pub fn text(&self) -> &'static str {
        let now = self.options.iter().find(|(_, s)| *s == self.now);
        now.map_or("", |(key, _)| tr(key))
    }
}

fn mode_key(m: MaskMode) -> &'static str {
    match m {
        MaskMode::None => "mask-none",
        MaskMode::Add => "mask-add",
        MaskMode::Subtract => "mask-subtract",
        MaskMode::Intersect => "mask-intersect",
        MaskMode::Lighten => "mask-lighten",
        MaskMode::Darken => "mask-darken",
        MaskMode::Difference => "mask-difference",
    }
}

fn paint(now: PaintKind) -> Choice {
    Choice {
        name: "shape-paint",
        now: Set::Paint(now),
        options: vec![
            ("shape-paint-color", Set::Paint(PaintKind::Color)),
            ("shape-paint-linear", Set::Paint(PaintKind::Linear)),
            ("shape-paint-radial", Set::Paint(PaintKind::Radial)),
        ],
    }
}

fn joins(now: LineJoin) -> Choice {
    Choice {
        name: "shape-join",
        now: Set::Join(now),
        options: vec![
            ("shape-join-miter", Set::Join(LineJoin::Miter)),
            ("shape-join-round", Set::Join(LineJoin::Round)),
            ("shape-join-bevel", Set::Join(LineJoin::Bevel)),
        ],
    }
}

fn units(name: &'static str, now: Unit, set: fn(Unit) -> Set) -> Choice {
    let all = [
        ("animator-letters", Unit::Letters),
        ("animator-letters-only", Unit::LettersWithoutSpaces),
        ("animator-words", Unit::Words),
        ("animator-lines", Unit::Lines),
    ];
    Choice {
        name,
        now: set(now),
        options: all.map(|(key, u)| (key, set(u))).into(),
    }
}

/// What can be chosen for an animator or a selector.
fn animator_choices(l: &Layer, id: Id) -> Vec<Choice> {
    if let Some(a) = drawing::animator(l, id) {
        return vec![units("animator-around", a.around, Set::Around)];
    }
    let Some((_, s)) = drawing::selector(l, id) else {
        return Vec::new();
    };
    let two = |name, now, options: [(&'static str, Set); 2]| Choice {
        name,
        now,
        options: options.into(),
    };
    let mut out = Vec::new();
    if let SelectorKind::Range { shape, .. } = s.kind {
        let all = [
            ("animator-square", RangeShape::Square),
            ("animator-ramp-up", RangeShape::RampUp),
            ("animator-ramp-down", RangeShape::RampDown),
            ("animator-triangle", RangeShape::Triangle),
            ("animator-round", RangeShape::Round),
            ("animator-smooth", RangeShape::Smooth),
        ];
        out.push(Choice {
            name: "animator-shape",
            now: Set::Range(shape),
            options: all.map(|(key, v)| (key, Set::Range(v))).into(),
        });
    }
    out.push(units("animator-per", s.unit, Set::Per));
    let all = [
        ("mask-add", Join::Add),
        ("mask-subtract", Join::Subtract),
        ("mask-intersect", Join::Intersect),
        ("animator-min", Join::Min),
        ("animator-max", Join::Max),
        ("mask-difference", Join::Difference),
    ];
    out.push(Choice {
        name: "animator-together",
        now: Set::Together(s.join),
        options: all.map(|(key, v)| (key, Set::Together(v))).into(),
    });
    match s.kind {
        SelectorKind::Range {
            counted, shuffled, ..
        } => {
            let percent = [
                ("animator-percent", Set::Counted(false)),
                ("animator-counted", Set::Counted(true)),
            ];
            out.push(two("animator-ends", Set::Counted(counted), percent));
            let order = [
                ("animator-in-order", Set::Shuffled(false)),
                ("animator-by-lot", Set::Shuffled(true)),
            ];
            out.push(two("animator-order", Set::Shuffled(shuffled), order));
        }
        SelectorKind::Wiggle { locked } => {
            let ways = [
                ("animator-apart", Set::Alike(false)),
                ("animator-alike", Set::Alike(true)),
            ];
            out.push(two("animator-directions", Set::Alike(locked), ways));
        }
    }
    out
}

/// Change what `id` is in an animator: the animator itself or a selector. False if it has no
/// such thing.
fn animator_with(a: &mut Animator, id: Id, set: Set) -> bool {
    if a.id == id {
        match set {
            Set::Visible(v) => a.enabled = v,
            Set::Around(v) => a.around = v,
            _ => return false,
        }
        return true;
    }
    let Some(s) = a.selectors.iter_mut().find(|s| s.id == id) else {
        return false;
    };
    match (set, &mut s.kind) {
        (Set::Visible(v), _) => s.enabled = v,
        (Set::Per(v), _) => s.unit = v,
        (Set::Together(v), _) => s.join = v,
        (Set::Range(v), SelectorKind::Range { shape, .. }) => *shape = v,
        (Set::Counted(v), SelectorKind::Range { counted, .. }) => *counted = v,
        (Set::Shuffled(v), SelectorKind::Range { shuffled, .. }) => *shuffled = v,
        (Set::Alike(v), SelectorKind::Wiggle { locked }) => *locked = v,
        _ => return false,
    }
    true
}

/// What can be chosen for a mask or a shape. The first one is the one that matters most.
pub fn choices(l: &Layer, item: Item) -> Vec<Choice> {
    let id = match item {
        Item::Mask(id) => {
            let mode = |m: &Mask| Choice {
                name: "mask-mode",
                now: Set::Mode(m.mode),
                options: MaskMode::ALL
                    .iter()
                    .map(|m| (mode_key(*m), Set::Mode(*m)))
                    .collect(),
            };
            return drawing::mask(l, id).map(mode).into_iter().collect();
        }
        Item::Shape(id) => id,
        Item::Effect(_) => return Vec::new(),
        Item::Animator(id) => return animator_choices(l, id),
    };
    match find(&l.shapes, id).map(|s| &s.kind) {
        Some(ShapeKind::Polygon { star }) => vec![Choice {
            name: "shape-corners",
            now: Set::Star(*star),
            options: vec![
                ("shape-polygon", Set::Star(false)),
                ("shape-star", Set::Star(true)),
            ],
        }],
        Some(ShapeKind::Fill { paint: p, rule }) => vec![
            paint(*p),
            Choice {
                name: "shape-rule",
                now: Set::Rule(*rule),
                options: vec![
                    ("shape-rule-non-zero", Set::Rule(FillRule::NonZero)),
                    ("shape-rule-even-odd", Set::Rule(FillRule::EvenOdd)),
                ],
            },
        ],
        Some(ShapeKind::Stroke {
            paint: p,
            cap,
            join,
            width,
        }) => vec![
            paint(*p),
            Choice {
                name: "shape-cap",
                now: Set::Cap(*cap),
                options: vec![
                    ("shape-cap-butt", Set::Cap(LineCap::Butt)),
                    ("shape-cap-round", Set::Cap(LineCap::Round)),
                    ("shape-cap-square", Set::Cap(LineCap::Square)),
                ],
            },
            joins(*join),
            Choice {
                name: "shape-width",
                now: Set::Width(*width),
                options: vec![
                    ("shape-width-even", Set::Width(StrokeWidth::Even)),
                    ("shape-width-taper", Set::Width(StrokeWidth::Taper)),
                    ("shape-width-wave", Set::Width(StrokeWidth::Wave)),
                    ("shape-width-both", Set::Width(StrokeWidth::TaperAndWave)),
                ],
            },
        ],
        Some(ShapeKind::Offset { join }) => vec![joins(*join)],
        Some(ShapeKind::Trim { in_a_row }) => vec![Choice {
            name: "shape-trim-order",
            now: Set::InARow(*in_a_row),
            options: vec![
                ("shape-trim-each", Set::InARow(false)),
                ("shape-trim-row", Set::InARow(true)),
            ],
        }],
        Some(ShapeKind::ZigZag { smooth } | ShapeKind::WigglePath { smooth }) => vec![Choice {
            name: "shape-new-points",
            now: Set::Smooth(*smooth),
            options: vec![
                ("shape-new-corner", Set::Smooth(false)),
                ("shape-new-smooth", Set::Smooth(true)),
            ],
        }],
        Some(ShapeKind::Repeat { above }) => vec![Choice {
            name: "shape-copies",
            now: Set::Above(*above),
            options: vec![
                ("shape-copies-below", Set::Above(false)),
                ("shape-copies-above", Set::Above(true)),
            ],
        }],
        Some(ShapeKind::Merge { mode }) => vec![Choice {
            name: "shape-merge-mode",
            now: Set::Merge(*mode),
            options: vec![
                ("shape-merge-add", Set::Merge(MergeMode::Add)),
                ("shape-merge-subtract", Set::Merge(MergeMode::Subtract)),
                ("shape-merge-intersect", Set::Merge(MergeMode::Intersect)),
                ("shape-merge-exclude", Set::Merge(MergeMode::Exclude)),
                ("shape-merge-merge", Set::Merge(MergeMode::Merge)),
            ],
        }],
        _ => Vec::new(),
    }
}

/// A shape's kind with something else chosen. None if it has no such thing.
fn kind_with(kind: &ShapeKind, set: Set) -> Option<ShapeKind> {
    let mut kind = kind.clone();
    match (&mut kind, set) {
        (ShapeKind::Polygon { star }, Set::Star(v)) => *star = v,
        (ShapeKind::Fill { paint, .. } | ShapeKind::Stroke { paint, .. }, Set::Paint(v)) => {
            *paint = v;
        }
        (ShapeKind::Fill { rule, .. }, Set::Rule(v)) => *rule = v,
        (ShapeKind::Stroke { cap, .. }, Set::Cap(v)) => *cap = v,
        (ShapeKind::Stroke { join, .. } | ShapeKind::Offset { join }, Set::Join(v)) => *join = v,
        (ShapeKind::Stroke { width, .. }, Set::Width(v)) => *width = v,
        (ShapeKind::Trim { in_a_row }, Set::InARow(v)) => *in_a_row = v,
        (ShapeKind::ZigZag { smooth } | ShapeKind::WigglePath { smooth }, Set::Smooth(v)) => {
            *smooth = v;
        }
        (ShapeKind::Repeat { above }, Set::Above(v)) => *above = v,
        (ShapeKind::Merge { mode }, Set::Merge(v)) => *mode = v,
        _ => return None,
    }
    Some(kind)
}

/// The command for one of them, if it has such a thing and it is different.
fn set_one(at: LayerRef, l: &Layer, item: Item, set: Set) -> Option<Command> {
    match item {
        Item::Mask(id) => {
            let old = drawing::mask(l, id)?;
            // A locked one can only be unlocked.
            if old.locked && !matches!(set, Set::Locked(_)) {
                return None;
            }
            let mut mask = old.clone();
            match set {
                Set::Mode(v) => mask.mode = v,
                Set::Inverted(v) => mask.inverted = v,
                Set::Locked(v) => mask.locked = v,
                Set::Label(v) => mask.label = v,
                _ => return None,
            }
            (mask != *old).then_some(Command::SetMask { at, mask })
        }
        Item::Shape(id) => {
            let old = find(&l.shapes, id)?;
            let mut shape = old.clone();
            match set {
                Set::Visible(v) => shape.visible = v,
                _ => shape.kind = kind_with(&old.kind, set)?,
            }
            (shape != *old).then_some(Command::SetShape { at, shape })
        }
        Item::Effect(id) => {
            let old = drawing::effect(l, id)?;
            let Set::Visible(enabled) = set else {
                return None;
            };
            let effect = Effect {
                enabled,
                ..old.clone()
            };
            (effect != *old).then_some(Command::SetEffect { at, effect })
        }
        // These are changed together, see `set`.
        Item::Animator(_) => None,
    }
}

/// Set the same thing for all of `items` that have it, as one step to undo.
pub fn set(at: LayerRef, l: &Layer, items: &BTreeSet<Item>, set: Set) -> Option<Command> {
    let mut commands: Vec<Command> = items
        .iter()
        .filter_map(|i| set_one(at, l, *i, set))
        .collect();
    // An animator is changed as a whole, with all of its selectors that are among them.
    for old in &l.animators {
        let mut new = old.clone();
        for id in old.ids().filter(|id| items.contains(&Item::Animator(*id))) {
            animator_with(&mut new, id, set);
        }
        if new != *old {
            commands.push(drawing::changed(at, new));
        }
    }
    let label = match commands.first()? {
        Command::SetAnimator { .. } => "cmd-animator",
        Command::SetMask { .. } => "cmd-mask",
        Command::SetEffect { .. } => "cmd-effect",
        _ => "cmd-shape",
    };
    Some(Command::Batch {
        label: label.into(),
        commands,
    })
}

/// What an item is called in lists.
pub fn name(l: &Layer, item: Item) -> Option<&str> {
    match item {
        Item::Effect(id) => drawing::effect(l, id).map(crate::effects::name),
        Item::Animator(id) => crate::animators::name(l, id),
        _ => drawing::name(l, item),
    }
}

/// Whether a shape is seen or an effect is on. A mask always does something.
pub fn is_on(l: &Layer, item: Item) -> bool {
    match item {
        Item::Mask(_) => true,
        Item::Shape(id) => find(&l.shapes, id).is_some_and(|s| s.visible),
        Item::Effect(id) => drawing::effect(l, id).is_some_and(|e| e.enabled),
        Item::Animator(id) => match drawing::selector(l, id) {
            Some((_, s)) => s.enabled,
            None => drawing::animator(l, id).is_some_and(|a| a.enabled),
        },
    }
}

/// What the switch for that is called.
pub fn on_key(item: Item) -> &'static str {
    match item {
        Item::Effect(_) => "effects-on",
        Item::Animator(_) => "animator-on",
        _ => "shape-visible",
    }
}

pub fn icon(l: &Layer, item: Item) -> Icon {
    match item {
        Item::Mask(_) => Icon::Mask,
        Item::Effect(_) => Icon::Effect,
        Item::Animator(id) => crate::animators::icon(l, id),
        Item::Shape(id) => find(&l.shapes, id).map_or(Icon::Shape, |s| kind_icon(&s.kind)),
    }
}

fn kind_icon(kind: &ShapeKind) -> Icon {
    match kind {
        ShapeKind::Group { .. } => Icon::Group,
        ShapeKind::Rectangle => Icon::Rectangle,
        ShapeKind::Ellipse => Icon::Ellipse,
        ShapeKind::Polygon { star: false } => Icon::Polygon,
        ShapeKind::Polygon { star: true } => Icon::Star,
        ShapeKind::Path => Icon::Path,
        ShapeKind::Fill { .. } => Icon::Fill,
        ShapeKind::Stroke { .. } => Icon::Stroke,
        ShapeKind::Trim { .. } => Icon::OpTrim,
        ShapeKind::RoundCorners => Icon::OpRound,
        ShapeKind::Offset { .. } => Icon::OpOffset,
        ShapeKind::ZigZag { .. } => Icon::OpZigZag,
        ShapeKind::Pucker => Icon::OpPucker,
        ShapeKind::Twist => Icon::OpTwist,
        ShapeKind::WigglePath { .. } => Icon::OpWiggle,
        ShapeKind::Merge { .. } => Icon::OpMerge,
        ShapeKind::Repeat { .. } => Icon::OpRepeat,
        ShapeKind::WiggleTransform => Icon::OpShake,
    }
}

fn kind_name(kind: &ShapeKind) -> &'static str {
    match kind {
        ShapeKind::Group { .. } => "shape-group",
        ShapeKind::Rectangle => "shape-rectangle",
        ShapeKind::Ellipse => "shape-ellipse",
        ShapeKind::Polygon { star: false } => "shape-polygon",
        ShapeKind::Polygon { star: true } => "shape-star",
        ShapeKind::Path => "shape-path",
        ShapeKind::Fill { .. } => "shape-fill",
        ShapeKind::Stroke { .. } => "shape-stroke",
        ShapeKind::Trim { .. } => "shape-trim",
        ShapeKind::RoundCorners => "shape-round-corners",
        ShapeKind::Offset { .. } => "shape-offset",
        ShapeKind::ZigZag { .. } => "shape-zig-zag",
        ShapeKind::Pucker => "shape-pucker",
        ShapeKind::Twist => "shape-twist",
        ShapeKind::WigglePath { .. } => "shape-wiggle-path",
        ShapeKind::Merge { .. } => "shape-merge",
        ShapeKind::Repeat { .. } => "shape-repeat",
        ShapeKind::WiggleTransform => "shape-wiggle-transform",
    }
}

/// How new shapes are painted.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub fill: bool,
    pub fill_color: [f64; 4],
    pub stroke: bool,
    pub stroke_color: [f64; 4],
    pub width: f64,
}

impl Default for Style {
    fn default() -> Style {
        Style {
            fill: true,
            fill_color: [0.85, 0.32, 0.27, 1.0],
            stroke: false,
            stroke_color: [0.95, 0.95, 0.93, 1.0],
            width: 6.0,
        }
    }
}

pub const FILL: ShapeKind = ShapeKind::Fill {
    paint: PaintKind::Color,
    rule: FillRule::NonZero,
};

pub const STROKE: ShapeKind = ShapeKind::Stroke {
    paint: PaintKind::Color,
    cap: LineCap::Butt,
    join: LineJoin::Miter,
    width: StrokeWidth::Even,
};

/// Makes shapes and masks with ids and names that are free in their layer.
pub struct Maker {
    next: u64,
    names: BTreeSet<String>,
    pub style: Style,
}

/// A shape with the properties of all in it, as [`Command::AddShape`] takes them.
pub type Made = (Shape, PropGroup);

impl Maker {
    /// `next` is the first free id of the project.
    pub fn new(next: Id, l: Option<&Layer>, style: Style) -> Maker {
        let mut names = BTreeSet::new();
        if let Some(l) = l {
            names.extend(l.masks.iter().map(|m| m.name.clone()));
            let shapes = l.shapes.iter().flat_map(Shape::walk);
            names.extend(shapes.map(|s| s.name.clone()));
        }
        Maker {
            next: next.0,
            names,
            style,
        }
    }

    pub fn id(&mut self) -> Id {
        self.next += 1;
        Id(self.next - 1)
    }

    pub fn name(&mut self, key: &str) -> String {
        let numbered = |n: i64| {
            let args = [("name", tr(key).into()), ("n", n.into())];
            trf("shape-numbered", &args)
        };
        let free = (1i64..).map(numbered).find(|n| !self.names.contains(n));
        let name = free.unwrap_or_default();
        self.names.insert(name.clone());
        name
    }

    /// A mask for the end of the layer's list.
    pub fn mask(&mut self, at: LayerRef, l: &Layer, path: BezierPath) -> (Command, Item) {
        let mut mask = Mask::new(self.id(), self.name("mask-name"));
        // Each in another colour.
        mask.label = (l.masks.len() % 8) as u8 + 1;
        let item = Item::Mask(mask.id);
        let index = l.masks.len();
        let props = Mask::props(path);
        let add = Command::AddMask {
            at,
            index,
            mask,
            props,
        };
        (add, item)
    }

    /// One shape, with these values instead of the usual ones.
    pub fn shape(&mut self, kind: ShapeKind, values: &[(&str, Value)]) -> Made {
        let shape = Shape::new(self.id(), self.name(kind_name(&kind)), kind);
        let mut own = shape.kind.props();
        for (name, v) in values {
            if let Some(p) = own.get_mut(&[(*name).to_owned()]) {
                p.value = v.clone();
            }
        }
        let mut all = PropGroup::default();
        all.0.insert(shape.id.0.to_string(), PropNode::Group(own));
        (shape, all)
    }

    /// A shape that makes a path in a group of its own with the paint of the style. The
    /// group is named after the shape.
    pub fn figure(&mut self, kind: ShapeKind, values: &[(&str, Value)]) -> Made {
        let (mut group, mut all) = self.shape(
            ShapeKind::Group {
                items: Default::default(),
            },
            &[],
        );
        self.names.remove(&group.name);
        group.name = self.name(kind_name(&kind));
        let style = self.style;
        let mut parts = vec![self.shape(kind, values)];
        parts[0].0.name = tr("shape-path").to_owned();
        if style.stroke {
            let color = Value::Color(style.stroke_color);
            let width = Value::Scalar(style.width);
            let values = [(props::COLOR, color), (props::STROKE_WIDTH, width)];
            parts.push(self.shape(STROKE, &values));
        }
        if style.fill {
            let color = Value::Color(style.fill_color);
            parts.push(self.shape(FILL, &[(props::COLOR, color)]));
        }
        // Without paint there would be nothing to see.
        if parts.len() == 1 {
            parts.push(self.shape(FILL, &[(props::OPACITY, Value::Scalar(0.0))]));
        }
        let mut items = Vec::new();
        for (s, own) in parts {
            items.push(s);
            all.0.extend(own.0);
        }
        group.kind = ShapeKind::Group {
            items: items.into_iter().collect(),
        };
        (group, all)
    }
}

/// The path in a figure made by [`Maker::figure`].
pub fn path_of(figure: &Shape) -> Option<Id> {
    let mut all = figure.walk().into_iter();
    all.find(|s| s.kind.is_path()).map(|s| s.id)
}

/// Where a new shape goes, given the one it is asked for at: into a group, or beside any
/// other shape. Paint goes above other paint, operations below all that they are to change,
/// everything else on top.
fn place_for(l: &Layer, near: Option<Id>, kind: &ShapeKind) -> (Option<Id>, usize) {
    let is_group = |id: &Id| find(&l.shapes, *id).is_some_and(|s| s.items().is_some());
    let parent = match near {
        Some(id) if is_group(&id) => Some(id),
        Some(id) => drawing::parents(l, id).last().copied(),
        None => None,
    };
    let list = match parent {
        Some(p) => find(&l.shapes, p).and_then(Shape::items),
        None => Some(&l.shapes),
    };
    if kind.is_operation() {
        return (parent, list.map_or(0, |list| list.len()));
    }
    let paints = |k: &ShapeKind| matches!(k, ShapeKind::Fill { .. } | ShapeKind::Stroke { .. });
    let list = list.filter(|_| paints(kind));
    let above = list.map(|list| {
        let first = list.iter().position(|s| paints(&s.kind));
        first.unwrap_or(list.len())
    });
    (parent, above.unwrap_or(0))
}

/// Add a shape near another one, or a whole figure to the layer's own list.
pub fn add_shape(
    next: Id,
    at: LayerRef,
    l: &Layer,
    near: Option<Id>,
    kind: ShapeKind,
    style: Style,
) -> (Command, Item) {
    let (parent, index) = place_for(l, near, &kind);
    let mut maker = Maker::new(next, Some(l), style);
    let (shape, props) = if parent.is_none() && kind.is_path() {
        maker.figure(kind, &[])
    } else {
        let paint = match kind {
            ShapeKind::Fill { .. } => vec![(props::COLOR, Value::Color(style.fill_color))],
            ShapeKind::Stroke { .. } => vec![
                (props::COLOR, Value::Color(style.stroke_color)),
                (props::STROKE_WIDTH, Value::Scalar(style.width)),
            ],
            _ => Vec::new(),
        };
        maker.shape(kind, &paint)
    };
    let item = Item::Shape(shape.id);
    let add = Command::AddShape {
        at,
        parent,
        index,
        shape,
        props,
    };
    (add, item)
}

/// What can be added to a shape layer. Paths are drawn with the pen.
pub fn add_menu(ui: &mut Ui) -> Option<ShapeKind> {
    let mut chosen = None;
    widgets::menu_frame(ui, 220.0);
    let figures = [
        ShapeKind::Rectangle,
        ShapeKind::Ellipse,
        ShapeKind::Polygon { star: false },
        ShapeKind::Polygon { star: true },
    ];
    let group = ShapeKind::Group {
        items: Default::default(),
    };
    let operations = ShapeKind::operations();
    let lists = [&figures[..], &[FILL, STROKE], &[group], &operations];
    for (n, list) in lists.iter().enumerate() {
        if n > 0 {
            ui.separator();
        }
        for kind in *list {
            if widgets::menu_item(ui, tr(kind_name(kind)), None, true).clicked() {
                chosen = Some(kind.clone());
                ui.close();
            }
        }
    }
    chosen
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use mish_core::{Doc, LayerKind, Time};

    /// A project with a text alone in a composition, and where it is.
    pub fn text_doc(text: &str) -> (Doc, LayerRef) {
        use mish_core::{FrameRate, Project, project};
        let mut doc = Doc::new(Project::new());
        let settings = project::CompSettings {
            width: 1920,
            height: 1080,
            pixel_aspect: [1, 1],
            frame_rate: FrameRate::FPS_25,
            duration: Time::from_seconds(60),
            start_time: Time::ZERO,
            background: [0.0; 3],
            motion_blur: project::MotionBlur::default(),
        };
        let end = Time::from_seconds(60);
        let l = Layer::text("t", text, mish_text::DEFAULT_FONT, 100.0, Time::ZERO, end);
        for c in [
            Command::AddComp {
                id: AT.comp,
                name: "C".into(),
                parent: None,
                settings,
            },
            Command::AddLayer {
                comp: AT.comp,
                id: AT.layer,
                index: 0,
                layer: Box::new(l),
            },
        ] {
            doc.apply(c).expect("setup");
        }
        (doc, AT)
    }

    const AT: LayerRef = LayerRef {
        comp: Id(1),
        layer: Id(2),
    };

    fn layer(kind: LayerKind) -> Layer {
        Layer::new("l", kind, Time::ZERO, Time(1000))
    }

    /// The layer with the shape of an `AddShape` in its own list.
    fn with(l: &Layer, add: &Command) -> Layer {
        let Command::AddShape {
            parent: None,
            index,
            shape,
            ..
        } = add
        else {
            panic!("{add:?}");
        };
        let mut l = l.clone();
        l.shapes.insert(*index, shape.clone());
        l
    }

    #[test]
    fn figures_come_in_groups_with_their_paint() {
        let l = layer(LayerKind::Shape);
        let style = Style {
            stroke: true,
            ..Style::default()
        };
        let (add, item) = add_shape(Id(10), AT, &l, None, ShapeKind::Ellipse, style);
        let Command::AddShape { shape, props, .. } = &add else {
            panic!("{add:?}");
        };
        let kinds: Vec<Icon> = shape.walk().iter().map(|s| kind_icon(&s.kind)).collect();
        let wanted = [Icon::Group, Icon::Ellipse, Icon::Stroke, Icon::Fill];
        assert_eq!(kinds, wanted);
        assert_eq!((item, path_of(shape)), (Item::Shape(Id(10)), Some(Id(11))));
        assert_eq!(props.0.len(), 4, "properties for each");
        assert_eq!(shape.name, "Ellipse 1");
        // A second one is named on; a fill for the group goes above its other paint.
        let l = with(&l, &add);
        let (add, _) = add_shape(Id(20), AT, &l, None, ShapeKind::Ellipse, style);
        let Command::AddShape { shape, .. } = add else {
            panic!("not a shape");
        };
        assert_eq!(shape.name, "Ellipse 2");
        for (near, place) in [(10, (Some(Id(10)), 1)), (13, (Some(Id(10)), 1))] {
            assert_eq!(place_for(&l, Some(Id(near)), &FILL), place);
        }
        let star = ShapeKind::Polygon { star: true };
        assert_eq!(place_for(&l, Some(Id(12)), &star), (Some(Id(10)), 0));
        assert_eq!(place_for(&l, None, &STROKE), (None, 1), "under the paths");
    }

    #[test]
    fn choices_change_what_they_name() {
        let mut l = layer(LayerKind::Null);
        for id in [5, 6, 7] {
            l.masks.push_back(Mask::new(Id(id), "m"));
        }
        l.masks[2].locked = true;
        let all: BTreeSet<Item> = [5, 6, 7].map(|i| Item::Mask(Id(i))).into();
        let mode = &choices(&l, Item::Mask(Id(5)))[0];
        assert_eq!(
            (mode.options.len(), mode.now),
            (7, Set::Mode(MaskMode::Add))
        );
        let count = |s: Set| match set(AT, &l, &all, s) {
            Some(Command::Batch { commands, .. }) => commands.len(),
            _ => 0,
        };
        assert_eq!(count(Set::Mode(MaskMode::Subtract)), 2, "one is locked");
        assert_eq!(count(Set::Mode(MaskMode::Add)), 0, "nothing new");
        assert_eq!(count(Set::Locked(false)), 1);
        assert_eq!(count(Set::Visible(false)), 0, "not for masks");

        let mut l = layer(LayerKind::Shape);
        for (id, kind) in [(1, FILL), (2, STROKE), (3, ShapeKind::Ellipse)] {
            l.shapes.push_back(Shape::new(Id(id), "s", kind));
        }
        let mut counts = vec![(1, 2), (2, 4), (3, 0)];
        // Trim, repeat, merge, offset, round, zig zag, pucker, twist, and the two that wiggle.
        let chosen = [1, 1, 1, 1, 0, 1, 0, 0, 1, 0];
        for (i, (kind, n)) in ShapeKind::operations().into_iter().zip(chosen).enumerate() {
            let id = 10 + i as u64;
            l.shapes.push_back(Shape::new(Id(id), "s", kind));
            counts.push((id, n));
        }
        for (id, n) in counts {
            for c in choices(&l, Item::Shape(Id(id))) {
                assert_ne!(c.text(), "");
                for (_, s) in c.options.iter().filter(|(_, s)| *s != c.now) {
                    let one = [Item::Shape(Id(id))].into();
                    assert!(set(AT, &l, &one, *s).is_some(), "{s:?}");
                }
            }
            assert_eq!(choices(&l, Item::Shape(Id(id))).len(), n);
        }
    }

    /// Two selectors of one animator are set together, each to what it can be.
    #[test]
    fn choices_of_animators_change_what_they_name() {
        let mut l = Layer::text("t", "abc", "f", 20.0, Time::ZERO, Time(9));
        let mut a = Animator::new(Id(10), Id(11));
        let wiggle = mish_core::animator::Selector::new(Id(12), SelectorKind::WIGGLE);
        a.selectors.push(wiggle);
        l.animators.push_back(a);
        let item = |i: u64| Item::Animator(Id(i));
        for (id, n) in [(10, 1), (11, 5), (12, 3)] {
            let all = choices(&l, item(id));
            assert_eq!(all.len(), n);
            for c in all {
                assert_ne!(c.text(), "", "{id}: {}", c.name);
                assert_ne!(tr(c.name), c.name);
                for (key, s) in c.options.iter().filter(|(_, s)| *s != c.now) {
                    assert_ne!(tr(key), *key);
                    assert!(set(AT, &l, &[item(id)].into(), *s).is_some(), "{s:?}");
                }
            }
        }
        let both = [item(11), item(12)].into();
        let Some(Command::Batch { commands, .. }) = set(AT, &l, &both, Set::Per(Unit::Words))
        else {
            panic!("a change");
        };
        let [Command::SetAnimator { animator, .. }] = &commands[..] else {
            panic!("one for both: {commands:?}");
        };
        assert!(animator.selectors.iter().all(|s| s.unit == Unit::Words));
        assert!(set(AT, &l, &both, Set::Around(Unit::Words)).is_none());
    }
}
