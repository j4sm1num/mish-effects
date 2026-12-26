// SPDX-License-Identifier: GPL-3.0-only
//! The properties of a layer the way the timeline, the graphs and the Properties panel
//! show them: in groups, each with its name. Masks and shapes stand in theirs with what
//! belongs to them below.

use super::*;
use crate::text_panel::looks;
use mish_anim::drawing::Item;
use mish_core::LayerKind;
use mish_core::drawing::{Mask, Shape};
use mish_core::layer::axis_tag;

/// The translation key of a property's name, and its path.
pub type Named = (&'static str, Vec<String>);

/// Properties that belong together; the name is a translation key.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub name: &'static str,
    pub lines: Vec<Line>,
}

/// A line of a group, `depth` steps further in than the group's own.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub depth: usize,
    pub what: What,
}

#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// The head of a mask or a shape; what is deeper after it is its own.
    Item(Item),
    Prop(Named),
}

impl Group {
    fn of(name: &'static str, props: Vec<Named>) -> Group {
        let line = |p| Line {
            depth: 0,
            what: What::Prop(p),
        };
        Group {
            name,
            lines: props.into_iter().map(line).collect(),
        }
    }

    /// The lines to show when only some masks and shapes are open.
    pub fn shown(&self, open: impl Fn(Item) -> bool) -> impl Iterator<Item = &Line> {
        // What is deeper than this belongs to something closed.
        let mut hidden: Option<usize> = None;
        self.lines.iter().filter(move |line| {
            if hidden.is_some_and(|d| line.depth <= d) {
                hidden = None;
            }
            let seen = hidden.is_none();
            if let What::Item(item) = &line.what
                && seen
                && !open(*item)
            {
                hidden = Some(line.depth);
            }
            seen
        })
    }

    /// The masks, the effects, and the shapes of a shape layer: there is something to add to them, so
    /// they have a row of their own even when it is all there is.
    pub fn is_list(&self) -> bool {
        is_list(self.name)
    }
}

pub(super) fn is_list(group: &str) -> bool {
    matches!(
        group,
        "prop-masks" | "prop-contents" | "prop-effects" | "prop-animators"
    )
}

/// The font, the alignment and what the stroke is like at its corners are chosen in the panels
/// and do not change over time.
const TEXT: [(&str, &str); 19] = [
    ("prop-source-text", props::SOURCE_TEXT),
    ("prop-font-size", props::FONT_SIZE),
    ("prop-fill", props::FILL_COLOR),
    ("prop-stroke-color", props::STROKE_COLOR),
    ("prop-stroke-width", props::STROKE_WIDTH),
    ("prop-leading", props::LEADING),
    ("prop-tracking", props::TRACKING),
    ("prop-baseline-shift", props::BASELINE_SHIFT),
    ("prop-char-width", props::CHAR_WIDTH),
    ("prop-char-height", props::CHAR_HEIGHT),
    ("prop-indent-left", props::INDENT_LEFT),
    ("prop-indent-right", props::INDENT_RIGHT),
    ("prop-indent-first", props::INDENT_FIRST),
    ("prop-space-before", props::SPACE_BEFORE),
    ("prop-space-after", props::SPACE_AFTER),
    ("prop-box-size", props::BOX_SIZE),
    ("prop-box-position", props::BOX_POSITION),
    ("prop-first-margin", props::FIRST_MARGIN),
    ("prop-last-margin", props::LAST_MARGIN),
];

/// The properties of masks and shapes.
const DRAWN: [(&str, &str); 53] = [
    ("prop-path", props::PATH),
    ("prop-feather", props::FEATHER),
    ("prop-expansion", props::EXPANSION),
    ("prop-size", props::SIZE),
    ("prop-roundness", props::ROUNDNESS),
    ("prop-points", props::POINTS),
    ("prop-outer-radius", props::OUTER_RADIUS),
    ("prop-inner-radius", props::INNER_RADIUS),
    ("prop-outer-roundness", props::OUTER_ROUNDNESS),
    ("prop-inner-roundness", props::INNER_ROUNDNESS),
    ("prop-skew", props::SKEW),
    ("prop-skew-axis", props::SKEW_AXIS),
    ("prop-color", props::COLOR),
    ("prop-gradient", props::GRADIENT),
    ("prop-gradient-start", props::START),
    ("prop-gradient-end", props::END),
    ("prop-stroke-width", props::STROKE_WIDTH),
    ("prop-miter-limit", props::MITER_LIMIT),
    ("prop-dash", props::DASH),
    ("prop-gap", props::GAP),
    ("prop-dash-offset", props::DASH_OFFSET),
    ("prop-taper-start", props::TAPER_START),
    ("prop-taper-start-width", props::TAPER_START_WIDTH),
    ("prop-taper-start-ease", props::TAPER_START_EASE),
    ("prop-taper-end", props::TAPER_END),
    ("prop-taper-end-width", props::TAPER_END_WIDTH),
    ("prop-taper-end-ease", props::TAPER_END_EASE),
    ("prop-wave-amount", props::WAVE_AMOUNT),
    ("prop-wave-length", props::WAVE_LENGTH),
    ("prop-wave-phase", props::WAVE_PHASE),
    ("prop-trim-start", props::TRIM_START),
    ("prop-trim-end", props::TRIM_END),
    ("prop-trim-offset", props::TRIM_OFFSET),
    ("prop-copies", props::COPIES),
    ("prop-copy-offset", props::COPY_OFFSET),
    ("prop-start-opacity", props::START_OPACITY),
    ("prop-end-opacity", props::END_OPACITY),
    ("prop-radius", props::RADIUS),
    ("prop-amount", props::AMOUNT),
    ("prop-wave-size", props::WAVE_SIZE),
    ("prop-ridges", props::RIDGES),
    ("prop-detail", props::DETAIL),
    ("prop-pucker", props::PUCKER),
    ("prop-angle", props::ANGLE),
    ("prop-center", props::CENTER),
    ("prop-wiggles", props::WIGGLES),
    ("prop-correlation", props::CORRELATION),
    ("prop-time-phase", props::TIME_PHASE),
    ("prop-space-phase", props::SPACE_PHASE),
    ("prop-seed", props::SEED),
    ("prop-position", props::POSITION),
    ("prop-rotation", props::ROTATION_Z),
    ("prop-opacity", props::OPACITY),
];

/// The groups of a layer that has them, in the order they are shown.
pub fn groups(l: &Layer) -> Vec<Group> {
    let there = |group: &str, names: &[(&'static str, &str)]| -> Vec<Named> {
        let named = names.iter().map(|(key, n)| (*key, path(&[group, n])));
        named.filter(|(_, p)| l.props.get(p).is_some()).collect()
    };
    let remap = path(&[props::TIME_REMAP]);
    let remap = l.props.get(&remap).map(|_| ("prop-time-remap", remap));
    let mut masks = Vec::new();
    for m in &l.masks {
        let names = Mask::defaults();
        item_lines(
            l,
            Item::Mask(m.id),
            0,
            names.iter().map(|p| p.0),
            &mut masks,
        );
    }
    let mut contents = Vec::new();
    for s in &l.shapes {
        shape_lines(l, s, 0, &mut contents);
    }
    let mut effects = Vec::new();
    for e in &l.effects {
        let known = crate::effects::find(&e.kind);
        let names = known.iter().flat_map(|n| &n.params).map(|p| p.param.id);
        item_lines(l, Item::Effect(e.id), 0, names, &mut effects);
    }
    let mut text = there(props::TEXT, &TEXT);
    // Axes come before the rest, as they are about the font.
    let font = looks::font_of(l);
    let axes = looks::axes_of(l).into_iter().filter_map(|n| {
        let key = looks::axis_key(font, axis_tag(n)?);
        Some((key, path(&[props::TEXT, n])))
    });
    let axes: Vec<Named> = axes.collect();
    let first = text.len().min(1);
    text.splice(first..first, axes);
    let mut animators = Vec::new();
    for a in &l.animators {
        for (depth, id) in a.ids().enumerate() {
            let names = crate::animators::names(l, id).into_iter();
            item_lines(l, Item::Animator(id), depth.min(1), names, &mut animators);
        }
    }
    let levels = [("prop-audio-levels", props::AUDIO_LEVELS)];
    let all = [
        Group::of("prop-time-remap", remap.into_iter().collect()),
        Group {
            name: "prop-masks",
            lines: masks,
        },
        Group {
            name: "prop-contents",
            lines: contents,
        },
        Group::of("prop-text", text),
        Group {
            name: "prop-animators",
            lines: animators,
        },
        Group {
            name: "prop-effects",
            lines: effects,
        },
        Group::of("prop-transform", transform_props(l)),
        Group::of("prop-audio", there(props::AUDIO, &levels)),
    ];
    // There is something to add to these, so they are there from the start.
    let empty = match l.kind {
        LayerKind::Shape => "prop-contents",
        LayerKind::Text { .. } => "prop-animators",
        _ => "",
    };
    all.into_iter()
        .filter(|g| !g.lines.is_empty() || g.name == empty)
        .collect()
}

/// The head of a mask or a shape and its properties below.
fn item_lines<'a>(
    l: &Layer,
    item: Item,
    depth: usize,
    names: impl Iterator<Item = &'a str>,
    out: &mut Vec<Line>,
) {
    out.push(Line {
        depth,
        what: What::Item(item),
    });
    let own = names.map(|n| item.prop(n));
    let there = own.filter(|p| l.props.get(p).is_some());
    out.extend(there.map(|p| Line {
        depth: depth + 1,
        what: What::Prop((key_name(l, &p), p)),
    }));
}

/// A shape, those in it, and then its own properties: those of a group are its transform.
fn shape_lines(l: &Layer, s: &Shape, depth: usize, out: &mut Vec<Line>) {
    let names = s.kind.defaults();
    let head = out.len();
    item_lines(l, Item::Shape(s.id), depth, names.iter().map(|p| p.0), out);
    let own = out.split_off(head + 1);
    for inner in s.items().into_iter().flatten() {
        shape_lines(l, inner, depth + 1, out);
    }
    out.extend(own);
}

/// All properties of a layer, group after group. [`RowKind::Prop`] counts them.
pub fn all_props(l: &Layer) -> Vec<Named> {
    let lines = groups(l).into_iter().flat_map(|g| g.lines);
    lines
        .filter_map(|l| match l.what {
            What::Prop(p) => Some(p),
            What::Item(_) => None,
        })
        .collect()
}

/// The rows of an expanded layer with how far in they stand: groups of several properties
/// have a row of their own if there is more than one group, and can be closed. Masks and
/// shapes are closed until they are opened.
pub(super) fn group_rows(
    l: &Layer,
    closed: impl Fn(&'static str) -> bool,
    open: impl Fn(Item) -> bool,
) -> Vec<(usize, RowKind)> {
    let all = groups(l);
    let several = all.len() > 1;
    let inset = usize::from(several);
    let (mut out, mut n) = (Vec::new(), 0);
    for g in &all {
        let head = several && (g.is_list() || g.lines.len() > 1);
        if head {
            out.push((0, RowKind::Group(g.name)));
        }
        let whole = head && closed(g.name);
        let mut shown = g.shown(&open).filter(|_| !whole).peekable();
        for line in &g.lines {
            let seen = shown.next_if(|s| std::ptr::eq(*s, line)).is_some();
            let row = match &line.what {
                What::Item(item) => RowKind::Item(*item),
                What::Prop(_) => {
                    n += 1;
                    RowKind::Prop(n - 1)
                }
            };
            if seen {
                out.push((inset + line.depth, row));
            }
        }
        if g.name == "prop-audio" && matches!(l.kind, LayerKind::Footage { .. }) {
            out.extend([0, 1].map(|channel| (inset, RowKind::Wave(channel))));
        }
    }
    out
}

/// The rows of a layer in a search: properties and items that `hit`, with the masks and
/// shapes they are in.
pub(super) fn found_rows(l: &Layer, mut hit: impl FnMut(&str) -> bool) -> Vec<(usize, RowKind)> {
    let all = groups(l);
    let inset = usize::from(all.len() > 1);
    let (mut out, mut n) = (Vec::new(), 0);
    // The heads above the line, and whether they are in the list already.
    let mut above: Vec<(usize, Item, bool)> = Vec::new();
    for line in all.iter().flat_map(|g| &g.lines) {
        above.retain(|(d, _, _)| *d < line.depth);
        let found = match &line.what {
            What::Item(item) => {
                let found = crate::items::name(l, *item).is_some_and(&mut hit);
                above.push((line.depth, *item, false));
                found.then_some(None)
            }
            What::Prop((key, _)) => {
                n += 1;
                hit(tr(key)).then_some(Some(RowKind::Prop(n - 1)))
            }
        };
        let Some(row) = found else { continue };
        for (d, item, there) in &mut above {
            if !std::mem::replace(there, true) {
                out.push((inset + *d, RowKind::Item(*item)));
            }
        }
        out.extend(row.map(|r| (inset + line.depth, r)));
    }
    out
}

/// The translation key of a property's name, from its path in the layer.
pub(super) fn key_name(l: &Layer, p: &[String]) -> &'static str {
    let [.., last] = p else {
        return "prop-transform";
    };
    if let Some(Item::Effect(id)) = Item::of(p) {
        let effect = mish_anim::drawing::effect(l, id);
        let known = effect.and_then(|e| crate::effects::find(&e.kind));
        let param = known.and_then(|n| n.params.iter().find(|p| p.param.id == last));
        return param.map_or("prop-effects", |p| p.key);
    }
    if let Some(Item::Animator(id)) = Item::of(p) {
        return crate::animators::prop_key(l, id, last);
    }
    if let Some(tag) = axis_tag(last) {
        return looks::axis_key(looks::font_of(l), tag);
    }
    let is = |(_, n): &&(&'static str, &str)| n == last;
    let own = Item::of(p).and_then(|_| DRAWN.iter().find(is));
    if let Some((key, _)) = own.or_else(|| TEXT.iter().find(is)) {
        return key;
    }
    match last.as_str() {
        props::ANCHOR => "prop-anchor",
        props::POSITION => "prop-position",
        props::POSITION_X => "prop-position-x",
        props::POSITION_Y => "prop-position-y",
        props::POSITION_Z => "prop-position-z",
        props::SCALE => "prop-scale",
        props::ROTATION_Z => "prop-rotation",
        props::OPACITY => "prop-opacity",
        props::TIME_REMAP => "prop-time-remap",
        props::AUDIO_LEVELS => "prop-audio-levels",
        _ => "prop-transform",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::items::{Maker, Style};
    use mish_core::Id;
    use mish_core::drawing::ShapeKind;

    fn kinds(rows: Vec<(usize, RowKind)>) -> Vec<RowKind> {
        rows.into_iter().map(|(_, r)| r).collect()
    }

    #[test]
    fn groups_have_heads_only_when_there_are_several() {
        let open = |_: &str| false;
        let shut = |_: Item| false;
        let null = Layer::new("n", LayerKind::Null, Time::ZERO, Time(1));
        assert!(
            group_rows(&null, open, shut)
                .iter()
                .all(|r| matches!(r, (0, RowKind::Prop(_))))
        );
        let text = Layer::text("t", "t", "f", 20.0, Time::ZERO, Time(1)).with_audio();
        let rows = kinds(group_rows(&text, open, shut));
        assert_eq!(rows[0], RowKind::Group("prop-text"));
        let n = all_props(&text).len();
        // The text, the animators there can be, and the transform.
        assert_eq!(rows.len(), n + 3, "three heads; one property needs none");
        assert!(rows.contains(&RowKind::Group("prop-animators")));
        assert_eq!(rows.last(), Some(&RowKind::Prop(n - 1)));
        // A closed group keeps the numbers of the others.
        let rows = kinds(group_rows(&text, |g| g == "prop-text", shut));
        assert_eq!(rows[1], RowKind::Group("prop-animators"));
        assert_eq!(rows[2], RowKind::Group("prop-transform"));
        let props = all_props(&text);
        let RowKind::Prop(i) = rows[3] else {
            panic!("a property");
        };
        assert_eq!(props[i].0, "prop-anchor");
        for (key, p) in &props {
            assert_eq!(key_name(&text, p), *key);
        }
    }

    /// A shape layer with a figure (10: a path 11, a fill 12) and a mask 20.
    fn drawn() -> Layer {
        let mut l = Layer::new("s", LayerKind::Shape, Time::ZERO, Time(1));
        let mut maker = Maker::new(Id(10), None, Style::default());
        let (figure, own) = maker.figure(ShapeKind::Rectangle, &[]);
        l.shapes.push_back(figure);
        for (p, prop) in own.walk() {
            let path = [&[props::SHAPES.to_owned()], &p[..]].concat();
            l.props.insert(&path, prop.clone());
        }
        l.masks.push_back(Mask::new(Id(20), "Mask"));
        for (n, prop) in Mask::defaults() {
            l.props.insert(&Mask::prop(Id(20), n), prop);
        }
        l
    }

    #[test]
    fn masks_and_shapes_open_one_by_one() {
        let l = drawn();
        let [mask, group, path, fill] = [
            Item::Mask(Id(20)),
            Item::Shape(Id(10)),
            Item::Shape(Id(11)),
            Item::Shape(Id(12)),
        ];
        let rows = |open: &[Item]| group_rows(&l, |_| false, |i| open.contains(&i));
        let heads = |rows: &[(usize, RowKind)]| -> Vec<(usize, Item)> {
            let items = rows.iter().filter_map(|(d, r)| match r {
                RowKind::Item(i) => Some((*d, *i)),
                _ => None,
            });
            items.collect()
        };
        let closed = rows(&[]);
        assert_eq!(closed[0], (0, RowKind::Group("prop-masks")));
        assert_eq!(heads(&closed), [(1, mask), (1, group)]);
        assert_eq!(closed.len(), 2 + 2 + 1 + 5, "and the transform");
        // What is open inside of something closed waits there.
        assert_eq!(rows(&[path]), closed);
        let open = rows(&[mask, group, fill]);
        assert_eq!(heads(&open), [(1, mask), (1, group), (2, path), (2, fill)]);
        assert_eq!(open.len(), closed.len() + 4 + 2 + 2 + 7);
        // Numbers of properties are those of `all_props`, whatever is closed.
        let props = all_props(&l);
        for (depth, r) in open.iter().chain(&closed) {
            if let RowKind::Prop(i) = r {
                let own = Item::of(&props[*i].1);
                let wanted = match own {
                    Some(i) if i == fill => 3,
                    Some(_) => 2,
                    None => 1,
                };
                assert_eq!(*depth, wanted, "{:?}", props[*i]);
            }
        }
        let last = |r: &[(usize, RowKind)]| r.last().cloned();
        assert_eq!(last(&open), last(&closed));
        for (key, p) in &props {
            assert_ne!((*key, p[0] == props::TRANSFORM), ("prop-transform", false));
        }
    }

    #[test]
    fn effects_stand_between_masks_and_the_transform() {
        use mish_core::effect::Effect;
        let mut l = drawn();
        // One of another program version has a name and no parameters here.
        for (id, kind) in [(30, "tint"), (31, "org.example.glow")] {
            l.effects.push_back(Effect::new(Id(id), kind));
            let p = mish_core::property::Property::new(mish_core::Value::Scalar(1.0));
            l.props.insert(&Effect::prop(Id(id), "amount"), p);
        }
        let all = groups(&l);
        let names: Vec<_> = all.iter().map(|g| g.name).collect();
        let wanted = [
            "prop-masks",
            "prop-contents",
            "prop-effects",
            "prop-transform",
        ];
        assert_eq!(names, wanted);
        let own = |id: u64| {
            let of = |p: &&Named| Item::of(&p.1) == Some(Item::Effect(Id(id)));
            all_props(&l)
                .iter()
                .filter(of)
                .map(|p| p.0)
                .collect::<Vec<_>>()
        };
        assert_eq!(own(30), ["effect-tint-amount"]);
        assert!(own(31).is_empty());
        let unknown = Effect::prop(Id(31), "amount");
        assert_eq!(key_name(&l, &unknown), "prop-effects");
        // They are found by the name of their kind.
        let rows = kinds(found_rows(&l, |name| name == tr("effect-tint")));
        assert_eq!(rows, [RowKind::Item(Item::Effect(Id(30)))]);
    }

    #[test]
    fn a_search_shows_what_things_are_in() {
        let l = drawn();
        let rows = kinds(found_rows(&l, |name| name == tr("prop-size")));
        let RowKind::Prop(size) = rows[2] else {
            panic!("{rows:?}");
        };
        assert_eq!(all_props(&l)[size].0, "prop-size");
        let around = [Id(10), Id(11)].map(|i| RowKind::Item(Item::Shape(i)));
        assert_eq!(rows[..2], around);
        let rows = kinds(found_rows(&l, |name| name == "Mask"));
        assert_eq!(rows, [RowKind::Item(Item::Mask(Id(20)))]);
        assert!(found_rows(&l, |_| false).is_empty());
    }

    #[test]
    fn an_empty_shape_layer_has_a_place_for_shapes() {
        let l = Layer::new("s", LayerKind::Shape, Time::ZERO, Time(1));
        let rows = kinds(group_rows(&l, |_| false, |_| false));
        assert_eq!(rows[0], RowKind::Group("prop-contents"));
        assert_eq!(rows.len(), 1 + 1 + 5);
    }
}
