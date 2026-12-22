// SPDX-License-Identifier: GPL-3.0-only
//! The properties of a layer the way the timeline, the graphs and the Properties panel
//! show them: in groups, each with its name.

use super::*;

/// The translation key of a property's name, and its path.
pub type Named = (&'static str, Vec<String>);

/// Properties that belong together; the name is a translation key.
#[derive(Clone, Debug, PartialEq)]
pub struct Group {
    pub name: &'static str,
    pub props: Vec<Named>,
}

/// The font and the alignment are chosen in the panels and do not change over time.
const TEXT: [(&str, &str); 12] = [
    ("prop-font-size", props::FONT_SIZE),
    ("prop-fill", props::FILL_COLOR),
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
];

/// The groups of a layer that has them, in the order they are shown.
pub fn groups(l: &Layer) -> Vec<Group> {
    let there = |group: &str, names: &[(&'static str, &str)]| -> Vec<Named> {
        let named = names.iter().map(|(key, n)| (*key, path(&[group, n])));
        named.filter(|(_, p)| l.props.get(p).is_some()).collect()
    };
    let remap = path(&[props::TIME_REMAP]);
    let remap = l.props.get(&remap).map(|_| ("prop-time-remap", remap));
    [
        ("prop-time-remap", remap.into_iter().collect()),
        ("prop-text", there(props::TEXT, &TEXT)),
        ("prop-transform", transform_props(l)),
        (
            "prop-audio",
            there(props::AUDIO, &[("prop-audio-levels", props::AUDIO_LEVELS)]),
        ),
    ]
    .into_iter()
    .filter(|(_, props)| !props.is_empty())
    .map(|(name, props)| Group { name, props })
    .collect()
}

/// All properties of a layer, group after group. [`RowKind::Prop`] counts them.
pub fn all_props(l: &Layer) -> Vec<Named> {
    groups(l).into_iter().flat_map(|g| g.props).collect()
}

/// The rows of an expanded layer: groups of several properties have a row of their own if
/// there is more than one group, and can be closed.
pub(super) fn group_rows(l: &Layer, closed: impl Fn(&'static str) -> bool) -> Vec<RowKind> {
    let all = groups(l);
    let heads = all.len() > 1;
    let (mut out, mut n) = (Vec::new(), 0);
    for g in &all {
        let head = heads && g.props.len() > 1;
        if head {
            out.push(RowKind::Group(g.name));
        }
        if !(head && closed(g.name)) {
            out.extend((n..n + g.props.len()).map(RowKind::Prop));
        }
        n += g.props.len();
        if g.name == "prop-audio" && matches!(l.kind, mish_core::LayerKind::Footage { .. }) {
            out.extend([RowKind::Wave(0), RowKind::Wave(1)]);
        }
    }
    out
}

/// The translation key of a property's name, from its path.
pub(super) fn key_name(p: &[String]) -> &'static str {
    let [.., last] = p else {
        return "prop-transform";
    };
    let text = TEXT.iter().find(|(_, n)| n == last);
    if let Some((key, _)) = text {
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
    use mish_core::LayerKind;

    #[test]
    fn groups_have_heads_only_when_there_are_several() {
        let open = |_: &str| false;
        let null = Layer::new("n", LayerKind::Null, Time::ZERO, Time(1));
        assert!(
            group_rows(&null, open)
                .iter()
                .all(|r| matches!(r, RowKind::Prop(_)))
        );
        let text = Layer::text("t", "t", "f", 20.0, Time::ZERO, Time(1)).with_audio();
        let rows = group_rows(&text, open);
        assert_eq!(rows[0], RowKind::Group("prop-text"));
        let n = all_props(&text).len();
        assert_eq!(rows.len(), n + 2, "two heads; one property needs none");
        assert_eq!(rows.last(), Some(&RowKind::Prop(n - 1)));
        // A closed group keeps the numbers of the others.
        let rows = group_rows(&text, |g| g == "prop-text");
        assert_eq!(rows[1], RowKind::Group("prop-transform"));
        let props = all_props(&text);
        let RowKind::Prop(i) = rows[2] else {
            panic!("a property");
        };
        assert_eq!(props[i].0, "prop-anchor");
        for (key, p) in &props {
            assert_eq!(key_name(p), *key);
        }
    }
}
