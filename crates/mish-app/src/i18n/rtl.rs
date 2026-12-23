// SPDX-License-Identifier: GPL-3.0-only
//! Text that is read from right to left, for an interface library that puts everything from
//! left to right. egui joins and orders the letters within a word of such a script by itself,
//! but it puts the words, the punctuation and the lines the way it does in English. So a text
//! is given to it with these already where they are seen.

use unicode_bidi::{BidiInfo, Level};

/// Lines longer than this are broken here, in characters: where egui would break them is no
/// longer known once the words are turned around.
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

/// Break a line between words so that no part is longer than `most` characters.
fn broken(line: &str, most: usize) -> Vec<String> {
    let mut parts = vec![String::new()];
    let mut long = 0;
    for word in line.split_inclusive(' ') {
        let n = word.chars().count();
        if long > 0 && long + word.trim_end().chars().count() > most {
            parts.push(String::new());
            long = 0;
        }
        if let Some(part) = parts.last_mut() {
            part.push_str(word);
        }
        long += n;
    }
    parts
}

/// One line, its parts from left to right as they are seen.
fn turned(line: &str) -> String {
    let info = BidiInfo::new(line, Some(Level::rtl()));
    let Some(paragraph) = info.paragraphs.first() else {
        return line.to_owned();
    };
    let (levels, runs) = info.visual_runs(paragraph, paragraph.range.clone());
    let mut out = String::with_capacity(line.len());
    for run in runs {
        let text = &line[run.clone()];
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

/// A text as egui has to be given it. One without such letters stays what it is.
pub fn visual(text: &str, most: usize) -> String {
    if !has_any(text) {
        return text.to_owned();
    }
    let lines = text.split('\n').flat_map(|l| broken(l, most));
    let lines: Vec<String> = lines.map(|l| turned(l.trim_end())).collect();
    lines.join("\n")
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
    }
}
