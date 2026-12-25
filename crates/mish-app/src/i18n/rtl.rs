// SPDX-License-Identifier: GPL-3.0-only
//! Text that is read from right to left, for an interface library that puts everything from
//! left to right. egui joins and orders the letters within a word of such a script by itself,
//! but it puts the words, the punctuation and the lines the way it does in English. So a text
//! is given to it with these already where they are seen.

use std::ops::Range;
use unicode_bidi::{BidiInfo, Level};

/// Lines longer than this are broken here, in characters, wherever the message goes: egui would
/// break off its beginning and put it last. For the room there is, see [`lines`].
pub const LINE: usize = 56;

/// Letters that are joined with their neighbours and stay as they are read.
fn is_joined(c: char) -> bool {
    matches!(u32::from(c),
        0x0590..=0x08FF | 0xFB1D..=0xFDFF | 0xFE70..=0xFEFE | 0x10D00..=0x10D3F)
}

pub fn has_any(text: &str) -> bool {
    text.chars().any(is_joined)
}

fn mirrored(c: char) -> char {
    match c {
        '(' => ')',
        ')' => '(',
        '[' => ']',
        ']' => '[',
        '{' => '}',
        '}' => '{',
        '<' => '>',
        '>' => '<',
        '«' => '»',
        '»' => '«',
        c => c,
    }
}

/// `part` of a paragraph, its parts from left to right as they are seen. The directions are
/// those in the whole paragraph: a sign between two Latin words stays with them, also when the
/// second one is in the next line.
fn turned(info: &BidiInfo<'_>, part: Range<usize>) -> String {
    let Some(paragraph) = info.paragraphs.first() else {
        return info.text[part].to_owned();
    };
    let (levels, runs) = info.visual_runs(paragraph, part.clone());
    let mut out = String::with_capacity(part.len());
    for run in runs {
        let text = &info.text[run.clone()];
        if levels[run.start].is_ltr() {
            out.push_str(text);
            continue;
        }
        // Words as they are, everything else sign by sign, from the last to the first.
        let mut parts: Vec<String> = Vec::new();
        let mut in_word = false;
        for c in text.chars() {
            match parts.last_mut() {
                Some(word) if in_word && is_joined(c) => word.push(c),
                _ => parts.push(mirrored(c).to_string()),
            }
            in_word = is_joined(c);
        }
        out.extend(parts.into_iter().rev());
    }
    out
}

fn info(line: &str) -> BidiInfo<'_> {
    BidiInfo::new(line, Some(Level::rtl()))
}

/// As much of `text` from its beginning as `fits`, on one line and with "…" where it breaks
/// off, which is at the left. All of it, if it fits.
pub fn cut(text: &str, fits: impl Fn(&str) -> bool) -> String {
    let text = &text.replace('\n', " ");
    let whole = turned(&info(text), 0..text.len());
    if fits(&whole) {
        return whole;
    }
    let ends: Vec<usize> = text.char_indices().map(|(at, _)| at).collect();
    let part = |n: usize| {
        let part = format!("{}…", text[..ends[n]].trim_end());
        turned(&info(&part), 0..part.len())
    };
    // The first number of letters that is too many; none at all always fits.
    let over = (1..ends.len()).collect::<Vec<_>>();
    let over = over.partition_point(|n| fits(&part(*n)));
    part(over)
}

/// A text as egui has to be given it, broken between words into lines that `fits` finds short
/// enough, from the first to the last. If there are more than `most`, the last one ends with
/// "…". A word that does not fit has a line of its own.
pub fn lines(text: &str, most: usize, fits: impl Fn(&str) -> bool) -> String {
    let mut out: Vec<String> = Vec::new();
    let mut paragraphs = text.split('\n').peekable();
    while let Some(line) = paragraphs.next() {
        let info = info(line);
        let mut from = 0;
        loop {
            let rest = &line[from..];
            let mut to = from;
            for word in rest.split_inclusive(' ') {
                let end = to + word.len();
                let part = from..from + line[from..end].trim_end().len();
                if to > from && !fits(&turned(&info, part)) {
                    break;
                }
                to = end;
            }
            let more = to < line.len() || paragraphs.peek().is_some();
            if out.len() + 1 >= most && more {
                // What is left of this paragraph, or the sign that there is another.
                let rest = if to < line.len() {
                    cut(rest, &fits)
                } else {
                    let rest = format!("{}…", rest.trim_end());
                    cut(&rest, &fits)
                };
                out.push(rest);
                return out.join("\n");
            }
            let end = from + line[from..to].trim_end().len();
            out.push(turned(&info, from..end));
            from = to;
            if from >= line.len() {
                break;
            }
        }
    }
    out.join("\n")
}

/// The same with no more than `most` characters in a line, for a room that is not known. One
/// without such letters stays what it is.
pub fn visual(text: &str, most: usize) -> String {
    if !has_any(text) {
        return text.to_owned();
    }
    lines(text, usize::MAX, |l| l.chars().count() <= most)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str) -> String {
        visual(text, usize::MAX)
    }

    #[test]
    fn words_go_from_right_to_left_and_keep_their_letters() {
        assert_eq!(line("ملف جديد"), "جديد ملف");
        assert_eq!(line("Save the project"), "Save the project");
        // What is written from left to right keeps its order inside.
        assert_eq!(line("فتح MISH Effects الآن"), "الآن MISH Effects فتح");
        assert_eq!(line("الإطار 125"), "125 الإطار");
    }

    #[test]
    fn signs_are_on_the_side_where_the_text_goes_on() {
        assert_eq!(line("جارٍ الحفظ…"), "…الحفظ جارٍ");
        assert_eq!(line("مشروع (نسخة)"), "(نسخة) مشروع");
        assert_eq!(line("تم: ملف"), "ملف :تم");
    }

    #[test]
    fn long_texts_begin_in_the_first_line() {
        let text = "واحد اثنان ثلاثة أربعة خمسة ستة";
        let shown = visual(text, 14);
        let lines: Vec<&str> = shown.lines().collect();
        assert_eq!(lines[0], "اثنان واحد");
        assert_eq!(lines[1], "أربعة ثلاثة");
        assert_eq!(lines.len(), 3);
        // A word longer than a line stays whole.
        assert_eq!(visual("كلمة", 2), "كلمة");
        // Paragraphs are apart, also with nothing in one.
        assert_eq!(visual("واحد\n\nاثنان ثلاثة", 6), "واحد\n\nاثنان\nثلاثة");
    }

    #[test]
    fn signs_stay_with_their_words_where_a_line_ends() {
        // "Line 2, column 17: ReferenceError: lost is not defined".
        let text = "السطر 2، العمود 17: ReferenceError: lost is not defined";
        let shown = visual(text, 20);
        let lines: Vec<&str> = shown.lines().collect();
        let wanted = [
            line("السطر 2، العمود 17:"),
            // The colon is behind it, as in the middle of a line.
            "ReferenceError: lost".into(),
            "is not defined".into(),
        ];
        assert_eq!(lines, wanted);
    }

    #[test]
    fn what_has_no_line_left_ends_with_dots() {
        let text = "واحد اثنان ثلاثة أربعة خمسة ستة";
        let short = |most: usize| lines(text, most, |l| l.chars().count() <= 14);
        assert_eq!(short(3), visual(text, 14));
        let two = format!("{}\n{}", line("واحد اثنان"), line("ثلاثة أربعة خ…"));
        assert_eq!(short(2), two);
        assert_eq!(short(1), line("واحد اثنان ثل…"));
        // There is another paragraph.
        let all = |_: &str| true;
        assert_eq!(lines("واحد\nاثنان", 1, all), line("واحد…"));
    }
}
