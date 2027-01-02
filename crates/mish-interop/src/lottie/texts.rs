// SPDX-License-Identifier: GPL-3.0-only
//! Text. A file has all about a text in one document, and another document for every time where
//! something about it changes; here each of its numbers is a property by itself.

use super::keys::Times;
use super::{Reader, is_on, list, number, text};
use crate::svg::What;
use mish_core::layer::{Layer, LayerKind, props};
use mish_core::property::path;
use mish_core::{Interp, Keyframe, Property, Time, Value};
use mish_text::{DEFAULT_FONT, Slant};
use serde_json::Value as Json;

/// A text longer than this is cut off there.
const MAX_LETTERS: usize = 100_000;

/// The name of a style as a weight and a slant.
fn style(name: &str) -> (f32, Slant) {
    let name = name.to_lowercase();
    let has = |w: &str| name.contains(w);
    let weight = match () {
        () if has("thin") || has("hairline") => 100.0,
        () if has("extralight") || has("ultralight") || has("extra light") => 200.0,
        () if has("light") => 300.0,
        () if has("medium") => 500.0,
        () if has("semibold") || has("demibold") || has("semi bold") => 600.0,
        () if has("extrabold") || has("ultrabold") || has("extra bold") => 800.0,
        () if has("black") || has("heavy") => 900.0,
        () if has("bold") => 700.0,
        () => 400.0,
    };
    let slant = match () {
        () if has("italic") => Slant::Italic,
        () if has("oblique") => Slant::Oblique,
        () => Slant::Upright,
    };
    (weight, slant)
}

/// The text of a document, with the ends of its lines as they are here.
fn said(doc: &Json) -> String {
    let text = text(doc, "t").replace("\r\n", "\n");
    let one = |c: char| match c {
        '\r' | '\u{3}' => Some('\n'),
        '\n' | '\t' => Some(c),
        c if c.is_control() => None,
        c => Some(c),
    };
    text.chars().filter_map(one).take(MAX_LETTERS).collect()
}

fn color(doc: &Json, name: &str) -> Option<Value> {
    super::keys::color(doc.get(name)?)
}

/// What a document says about one of the properties of a text.
fn value(doc: &Json, name: &str) -> Option<Value> {
    let n = |name: &str| number(doc, name);
    let two = |name: &str| super::keys::pair(doc.get(name)?);
    Some(match name {
        props::FONT_SIZE => Value::Scalar(n("s")?.clamp(0.0, 10_000.0)),
        // Without a colour it is not filled.
        props::FILL_COLOR => color(doc, "fc").unwrap_or(Value::Color([0.0; 4])),
        props::STROKE_COLOR => color(doc, "sc")?,
        props::STROKE_WIDTH => match doc.get("sc") {
            Some(_) => Value::Scalar(n("sw").unwrap_or(0.0)),
            None => Value::Scalar(0.0),
        },
        props::STROKE_ORDER => Value::Enum(u32::from(doc.get("of").is_none() || is_on(doc, "of"))),
        props::TRACKING => Value::Scalar(n("tr").unwrap_or(0.0)),
        props::LEADING => Value::Scalar(n("lh").unwrap_or(0.0).max(0.0)),
        props::BASELINE_SHIFT => Value::Scalar(n("ls").unwrap_or(0.0)),
        props::JUSTIFY => Value::Enum(match n("j").map(|j| j as i64) {
            Some(1 | 4) => 2,
            Some(2 | 5) => 1,
            _ => 0,
        }),
        props::LETTER_CASE => Value::Enum(match n("ca").map(|c| c as i64) {
            Some(1) => 2,
            Some(2) => 1,
            _ => 0,
        }),
        props::BOX_SIZE => two("sz").unwrap_or(Value::Vec2([0.0; 2])),
        props::BOX_POSITION => two("ps").unwrap_or(Value::Vec2([0.0; 2])),
        _ => return None,
    })
}

const NAMES: [&str; 12] = [
    props::FONT_SIZE,
    props::FILL_COLOR,
    props::STROKE_COLOR,
    props::STROKE_WIDTH,
    props::STROKE_ORDER,
    props::TRACKING,
    props::LEADING,
    props::BASELINE_SHIFT,
    props::JUSTIFY,
    props::LETTER_CASE,
    props::BOX_SIZE,
    props::BOX_POSITION,
];

/// A property that has each value from its time on.
fn steps(all: Vec<(Time, Value)>) -> Option<Property> {
    let first = all.first()?.1.clone();
    let mut p = Property::new(first);
    if all.iter().any(|(_, v)| *v != p.value) {
        for (t, v) in all {
            let dims = p.temporal_dims();
            p.set_key(Keyframe::linear(t, v, dims).with_interp(Interp::Hold));
        }
    }
    Some(p)
}

impl<'a> Reader<'a> {
    /// Put the text `t` on the layer.
    pub fn words(&mut self, own: &mut Layer, t: &'a Json, times: &Times) {
        let follows = t.get("p").and_then(|p| p.get("m")).is_some();
        if !list(t, "a").is_empty() || follows {
            self.note(What::Animator, &own.name);
        }
        let Some(node) = t.get("d").map(|d| self.slot(d)) else {
            return;
        };
        if node.get("x").is_some_and(Json::is_string) {
            self.note(What::Expression, &own.name);
        }
        let mut docs: Vec<(Time, &Json)> = match node.get("k") {
            Some(Json::Array(all)) => all
                .iter()
                .filter_map(|k| Some((times.at(number(k, "t").unwrap_or(0.0)), k.get("s")?)))
                .collect(),
            Some(one) => vec![(Time::ZERO, one)],
            None => return,
        };
        docs.sort_by_key(|d| d.0);
        let Some((_, first)) = docs.first().copied() else {
            return;
        };
        let size = number(first, "s").unwrap_or(96.0).clamp(0.0, 10_000.0);
        let words = said(first);
        let blank = Layer::text("", &words, DEFAULT_FONT, size, Time::ZERO, Time::ZERO);
        for (at, p) in blank.props.walk() {
            if at[0] == props::TEXT {
                own.props.insert(&at, p.clone());
            }
        }
        if let LayerKind::Text { text, .. } = &mut own.kind {
            *text = words;
        }
        let mut put = |name: &str, p: Option<Property>| {
            if let Some(p) = p {
                own.props.insert(&path(&[props::TEXT, name]), p);
            }
        };
        for name in NAMES {
            let all = docs.iter().filter_map(|(t, d)| Some((*t, value(d, name)?)));
            put(name, steps(all.collect()));
        }
        let fonts = docs
            .iter()
            .map(|(t, d)| (*t, Value::Text(self.font(d, &times.layer.name))));
        let fonts = fonts.collect();
        put(props::FONT, steps(fonts));
        let texts: Vec<_> = docs
            .iter()
            .map(|(t, d)| (*t, Value::Text(said(d))))
            .collect();
        put(
            props::SOURCE_TEXT,
            steps(texts).filter(Property::is_animated),
        );
    }

    /// The font of a document, or that of the program.
    fn font(&mut self, doc: &Json, at: &str) -> String {
        let name = text(doc, "f");
        let asked = self.fonts.get(name).copied();
        let family = asked.map_or(name, |f| text(f, "fFamily"));
        let (weight, slant) = style(asked.map_or("", |f| text(f, "fStyle")));
        if let Some(own) = mish_text::by_postscript(name) {
            return own;
        }
        if let Some(m) = mish_text::matching(family, weight, 100.0, slant) {
            if !m.exact {
                self.note(What::OtherFont, at);
            }
            return m.name;
        }
        self.note(What::OtherFont, at);
        mish_text::matching(DEFAULT_FONT, weight, 100.0, slant)
            .map_or_else(|| DEFAULT_FONT.to_owned(), |m| m.name)
    }
}
