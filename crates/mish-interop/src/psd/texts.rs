// SPDX-License-Identifier: GPL-3.0-only
//! Text of a PSD file as text layers, where they set it as the file does.

use super::bytes::Bytes;
use super::color::Colors;
use super::values::{Val, engine, versioned};
use crate::svg::{Place, paint};
use mish_core::layer::props;
use mish_core::letters::{Letters, Own};
use mish_core::value::Value;
use mish_text::{Case, Justify, Look, Part, Style};
use mish_vector::kurbo::{Affine, Rect};
use std::ops::Range;

/// A text longer than this is a picture: nobody would edit it on a layer.
const MAX_LETTERS: usize = 100_000;

pub(super) struct Words {
    pub text: String,
    pub letters: Letters,
    pub values: Vec<(&'static str, Value)>,
    pub place: Place,
}

/// Why a text is not one here.
pub(super) enum No {
    /// This font is not here.
    Font(String),
    Other,
}

/// What a run of letters has.
struct Run {
    range: Range<usize>,
    own: Own,
    leading: f64,
}

/// The text of a block, if it lies where the file has drawn it: inside of `drawn`.
pub(super) fn read(block: &[u8], drawn: Rect, colors: &Colors<'_>) -> Result<Words, No> {
    let mut b = Bytes(block);
    let head = (|| {
        b.u16()?;
        let mut m = [0.0; 6];
        for v in &mut m {
            *v = b.f64().filter(|v| v.is_finite())?;
        }
        b.u16()?;
        let text = versioned(&mut b)?;
        b.u16()?;
        Some((Affine::new(m), text, versioned(&mut b)))
    })();
    let (by, about, warp) = head.ok_or(No::Other)?;
    let bent = warp
        .as_ref()
        .and_then(|w| w.word(&["warpStyle"]))
        .is_some_and(|w| w != "warpNone");
    let level = about.word(&["Ornt"]).is_none_or(|o| o == "Hrzn");
    if bent || !level {
        return Err(No::Other);
    }
    let Some(Val::Raw(notes)) = about.at(&["EngineData"]) else {
        return Err(No::Other);
    };
    let notes = engine(notes).ok_or(No::Other)?;
    let (place, outer) = paint::laid(by);
    if outer.is_some() {
        return Err(No::Other);
    }
    let mut w = words(&notes, colors)?;
    w.0.place = place;
    let (words, style) = w;
    let ours = mish_text::bounds(&words.text, &style).ok_or(No::Other)?;
    let ours = by.transform_rect_bbox(Rect::new(ours[0], ours[1], ours[2], ours[3]));
    // The file has whole pixels, and its own way to make edges soft.
    let scale = by.determinant().abs().sqrt();
    let near = 2.0 + 0.06 * style.size * scale;
    let off = [
        ours.x0 - drawn.x0,
        ours.y0 - drawn.y0,
        ours.x1 - drawn.x1,
        ours.y1 - drawn.y1,
    ];
    if off.iter().any(|d| d.abs() > near) {
        return Err(No::Other);
    }
    Ok(words)
}

pub(super) fn words(notes: &Val, colors: &Colors<'_>) -> Result<(Words, Style), No> {
    let engine = notes.at(&["EngineDict"]).ok_or(No::Other)?;
    let about = notes
        .at(&["ResourceDict"])
        .or_else(|| notes.at(&["DocumentResources"]))
        .ok_or(No::Other)?;
    let raw = engine.word(&["Editor", "Text"]).ok_or(No::Other)?;
    if raw.len() > MAX_LETTERS {
        return Err(No::Other);
    }
    // Every paragraph ends with a mark, the last one too. Here marks are between them.
    let shown = raw.strip_suffix('\r').unwrap_or(raw);
    let text = shown.replace(['\r', '\u{3}'], "\n");
    if text.trim().is_empty() {
        return Err(No::Other);
    }
    let one = |which: &str| {
        let at = about
            .num(&[&format!("TheNormal{which}Sheet")])
            .unwrap_or(0.0);
        (format!("{which}SheetSet"), format!("{at}"))
    };
    let (set, at) = one("Style");
    let base = about.at(&[&set, &at, "StyleSheetData"]);
    let (set, at) = one("Paragraph");
    let base_line = about.at(&[&set, &at, "Properties"]);

    // Lines: the same for all paragraphs, as a text layer has them.
    let mut lines: Option<(u32, [f64; 5], f64)> = None;
    let paragraphs = engine.list(&["ParagraphRun", "RunArray"]);
    let empty = Val::Other;
    for p in paragraphs {
        let own = p.at(&["ParagraphSheet", "Properties"]).unwrap_or(&empty);
        let n = |k: &str| {
            let base = || base_line.and_then(|b| b.num(&[k]));
            own.num(&[k]).or_else(base).unwrap_or(0.0)
        };
        let justify = match n("Justification") as i64 {
            0 => Justify::Left,
            1 => Justify::Right,
            2 => Justify::Center,
            3 => Justify::LastLeft,
            4 => Justify::LastRight,
            5 => Justify::LastCenter,
            6 => Justify::All,
            _ => return Err(No::Other),
        };
        let around = [
            n("StartIndent"),
            n("EndIndent"),
            n("FirstLineIndent"),
            n("SpaceBefore"),
            n("SpaceAfter"),
        ];
        let auto = match n("AutoLeading") {
            0.0 => 1.2,
            v => v,
        };
        let this = (justify.index(), around, auto);
        if lines.is_some_and(|l| l != this) {
            return Err(No::Other);
        }
        lines = Some(this);
    }
    let (justify, around, auto) = lines.unwrap_or((0, [0.0; 5], 1.2));

    let fonts = about.list(&["FontSet"]);
    let lengths = engine.list(&["StyleRun", "RunLengthArray"]);
    let sheets = engine.list(&["StyleRun", "RunArray"]);
    let mut runs: Vec<Run> = Vec::new();
    let mut from = 0;
    for (sheet, long) in sheets.iter().zip(lengths) {
        let Val::Num(long) = long else {
            return Err(No::Other);
        };
        // Lengths count units of 16 bits.
        let (mut units, mut to) = (*long as usize, from);
        for c in text[from..].chars() {
            if units < c.len_utf16() {
                break;
            }
            units -= c.len_utf16();
            to += c.len_utf8();
        }
        if to == from {
            continue;
        }
        let own = sheet
            .at(&["StyleSheet", "StyleSheetData"])
            .unwrap_or(&empty);
        let (own, leading) = letters(own, base, fonts, auto, colors)?;
        runs.push(Run {
            range: from..to,
            own,
            leading,
        });
        from = to;
    }
    let first = runs.first().ok_or(No::Other)?;
    if from < text.len() || runs.iter().any(|r| r.leading != first.leading) {
        return Err(No::Other);
    }

    let mut more = Letters::default();
    for r in &runs {
        for (name, v) in &r.own {
            if first.own.get(name) != Some(v) {
                more.set(r.range.clone(), name, Some(v));
            }
        }
    }
    let mut values = vec![(props::JUSTIFY, Value::Enum(justify))];
    let names = [
        props::INDENT_LEFT,
        props::INDENT_RIGHT,
        props::INDENT_FIRST,
        props::SPACE_BEFORE,
        props::SPACE_AFTER,
    ];
    let scalars = names.into_iter().zip(around);
    let scalars = scalars.chain([(props::LEADING, first.leading)]);
    values.extend(
        scalars
            .filter(|(_, v)| *v != 0.0)
            .map(|(k, v)| (k, Value::Scalar(v))),
    );
    for name in NAMES {
        if let Some(v) = first.own.get(name) {
            values.push((name, v.clone()));
        }
    }
    let shape = ["Rendered", "Shapes", "Children", "0", "Cookie", "Photoshop"];
    let shape = engine.at(&shape);
    let side = |i: &str| shape.and_then(|s| s.num(&["BoxBounds", i]));
    let boxed = shape.and_then(|s| s.num(&["ShapeType"])) == Some(1.0);
    let frame = match (boxed, side("0"), side("1"), side("2"), side("3")) {
        (false, ..) => None,
        (true, Some(l), Some(t), Some(r), Some(b)) if r > l && b > t => Some([l, t, r - l, b - t]),
        _ => return Err(No::Other),
    };
    if let Some([x, y, w, h]) = frame {
        values.push((props::BOX_POSITION, Value::Vec2([x, y])));
        values.push((props::BOX_SIZE, Value::Vec2([w, h])));
    }
    let style = style(&runs, justify, around, frame);
    let words = Words {
        text,
        letters: more,
        values,
        place: Place::default(),
    };
    Ok((words, style))
}

const NAMES: [&str; 8] = [
    props::FONT,
    props::FONT_SIZE,
    props::FILL_COLOR,
    props::TRACKING,
    props::BASELINE_SHIFT,
    props::CHAR_WIDTH,
    props::CHAR_HEIGHT,
    props::LETTER_CASE,
];

/// What letters with these notes have, and the distance of their lines, 0 for the usual one.
fn letters(
    own: &Val,
    base: Option<&Val>,
    fonts: &[Val],
    auto: f64,
    colors: &Colors<'_>,
) -> Result<(Own, f64), No> {
    let at = |k: &str| own.at(&[k]).or_else(|| base.and_then(|b| b.at(&[k])));
    let n = |k: &str, none: f64| at(k).and_then(|v| v.num(&[])).unwrap_or(none);
    let on = |k: &str, none: bool| at(k).and_then(|v| v.flag(&[])).unwrap_or(none);
    // Strokes of letters, lines under them and made-up styles look otherwise here.
    let odd = [
        "FauxBold",
        "FauxItalic",
        "Underline",
        "Strikethrough",
        "StrokeFlag",
    ];
    if odd.iter().any(|k| on(k, false)) || !on("FillFlag", true) || n("FontBaseline", 0.0) != 0.0 {
        return Err(No::Other);
    }
    let font = fonts
        .get(n("Font", 0.0) as usize)
        .and_then(|f| f.word(&["Name"]))
        .ok_or(No::Other)?;
    let name = mish_text::by_postscript(font).ok_or_else(|| No::Font(font.to_owned()))?;
    let size = n("FontSize", 12.0);
    if !(0.1..=10_000.0).contains(&size) {
        return Err(No::Other);
    }
    let parts: Vec<f64> = match at("FillColor") {
        Some(c) if c.num(&["Type"]) == Some(1.0) => c
            .list(&["Values"])
            .iter()
            .filter_map(|v| v.num(&[]))
            .collect(),
        None => vec![1.0, 0.0, 0.0, 0.0],
        _ => return Err(No::Other),
    };
    let [alpha, r, g, b] = parts[..] else {
        return Err(No::Other);
    };
    let [r, g, b] = colors.screen([r, g, b]);
    let mut out = Own::new();
    let mut set = |k: &str, v: Value| {
        out.insert(k.to_owned(), v);
    };
    set(props::FONT, Value::Text(name));
    set(props::FONT_SIZE, Value::Scalar(size));
    set(
        props::FILL_COLOR,
        Value::Color([r, g, b, alpha.clamp(0.0, 1.0)]),
    );
    set(props::TRACKING, Value::Scalar(n("Tracking", 0.0)));
    for (k, v, none) in [
        (props::BASELINE_SHIFT, n("BaselineShift", 0.0), 0.0),
        (props::CHAR_WIDTH, n("HorizontalScale", 1.0) * 100.0, 100.0),
        (props::CHAR_HEIGHT, n("VerticalScale", 1.0) * 100.0, 100.0),
    ] {
        if v != none {
            set(k, Value::Scalar(v));
        }
    }
    match n("FontCaps", 0.0) as i64 {
        0 => {}
        1 => set(props::LETTER_CASE, Value::Enum(1)),
        2 => set(props::LETTER_CASE, Value::Enum(2)),
        _ => return Err(No::Other),
    }
    let leading = match on("AutoLeading", true) {
        true if auto == 1.2 => 0.0,
        true => size * auto,
        false => n("Leading", 0.0),
    };
    Ok((out, leading))
}

/// How the program will set it.
fn style(runs: &[Run], justify: u32, around: [f64; 5], frame: Option<[f64; 4]>) -> Style {
    let part = |r: &Run| {
        let n = |k: &str, none: f64| match r.own.get(k) {
            Some(Value::Scalar(v)) => *v,
            _ => none,
        };
        Part {
            text: r.range.clone(),
            font: match r.own.get(props::FONT) {
                Some(Value::Text(f)) => f.clone(),
                _ => String::new(),
            },
            size: n(props::FONT_SIZE, 0.0),
            tracking: n(props::TRACKING, 0.0),
            baseline_shift: n(props::BASELINE_SHIFT, 0.0),
            stretch: [props::CHAR_WIDTH, props::CHAR_HEIGHT].map(|k| n(k, 100.0) / 100.0),
            look: Look {
                case: match r.own.get(props::LETTER_CASE) {
                    Some(Value::Enum(i)) => Case::from_index(*i),
                    _ => Case::default(),
                },
                ..Look::default()
            },
        }
    };
    let first = part(&runs[0]);
    Style {
        font: first.font,
        size: first.size,
        tracking: first.tracking,
        justify: Justify::from_index(justify),
        leading: runs[0].leading,
        baseline_shift: first.baseline_shift,
        stretch: first.stretch,
        look: first.look,
        indent: [around[0], around[1], around[2]],
        space: [around[3], around[4]],
        frame,
        vertical: false,
        parts: runs[1..].iter().map(part).collect(),
    }
}
