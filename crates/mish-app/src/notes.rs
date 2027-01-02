// SPDX-License-Identifier: GPL-3.0-only
//! What is new in a release, as its page tells it: the part of Markdown that such notes are written
//! in, and of several languages the one of the window.

use crate::i18n::Lang;
use crate::theme::MEDIUM;
use crate::widgets;
use egui::{FontFamily, FontId, RichText, Ui};

/// The pages that a link may lead to: the notes come from the net.
const OURS: &str = "https://github.com/SANYECHKA-DEVELOPMENT/";

#[derive(Clone, Debug, PartialEq, Eq)]
enum Piece {
    Plain(String),
    Strong(String),
    Code(String),
    /// Its text, and where it leads.
    Link(String, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Heading,
    Item,
    Text,
}

/// The part in this language: a heading that is the name of a language begins one, and what comes
/// before all of them is in English.
fn part(notes: &str, lang: Lang) -> Vec<&str> {
    let mut all: Vec<(Lang, Vec<&str>)> = vec![(Lang::En, Vec::new())];
    for line in notes.lines().map(str::trim) {
        let title = line.strip_prefix('#').map(|t| t.trim_matches(['#', ' ']));
        let named = title.and_then(|t| Lang::ALL.into_iter().find(|l| l.native_name() == t));
        match (named, all.last_mut()) {
            (Some(l), _) => all.push((l, Vec::new())),
            (None, Some(last)) => last.1.push(line),
            (None, None) => {}
        }
    }
    let own = all.iter().position(|(l, _)| *l == lang).unwrap_or(0);
    all.swap_remove(own).1
}

/// Lines that belong together as one, without the marks that say what they are.
fn blocks(lines: &[&str]) -> Vec<(Kind, String)> {
    let mut out: Vec<(Kind, String)> = Vec::new();
    let mut goes_on = false;
    for line in lines {
        let rule = line.len() > 2 && line.chars().all(|c| c == '-' || c == '*');
        if line.is_empty() || rule {
            goes_on = false;
            continue;
        }
        let item = line.strip_prefix("- ").or_else(|| line.strip_prefix("* "));
        if line.starts_with('#') {
            let text = line.trim_start_matches('#').trim();
            out.push((Kind::Heading, text.to_owned()));
            goes_on = false;
        } else if let Some(item) = item {
            out.push((Kind::Item, item.trim().to_owned()));
            goes_on = true;
        } else if let Some(row) = line.strip_prefix('|') {
            // A row of a table. Under its first one is a line without a word.
            let cells = row.split('|').map(str::trim).filter(|c| !c.is_empty());
            let cells: Vec<&str> = cells.collect();
            if cells
                .iter()
                .any(|c| c.contains(|l: char| l.is_alphanumeric()))
            {
                out.push((Kind::Item, cells.join(": ")));
            }
            goes_on = false;
        } else if let Some((_, last)) = out.last_mut().filter(|_| goes_on) {
            last.push(' ');
            last.push_str(line);
        } else {
            out.push((Kind::Text, (*line).to_owned()));
            goes_on = true;
        }
    }
    out
}

/// The text between two marks at the beginning of `text`, and what comes after them.
fn between<'a>(text: &'a str, open: &str, close: &str) -> Option<(&'a str, &'a str)> {
    let (own, rest) = text.strip_prefix(open)?.split_once(close)?;
    (!own.trim().is_empty()).then_some((own, rest))
}

/// What a line is made of. A mark that is never closed is a letter like any other.
fn pieces(mut text: &str) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut plain = String::new();
    while let Some(c) = text.chars().next() {
        let marked = if let Some((own, rest)) = between(text, "**", "**") {
            Some((Piece::Strong(own.replace('`', "")), rest))
        } else if let Some((own, rest)) = between(text, "`", "`") {
            Some((Piece::Code(own.to_owned()), rest))
        } else if let Some((name, rest)) = between(text, "[", "](") {
            let to = rest.split_once(')');
            to.map(|(to, rest)| (Piece::Link(name.replace('`', ""), to.to_owned()), rest))
        } else if text.starts_with("https://") {
            let end = text.find(char::is_whitespace).unwrap_or(text.len());
            let to = text[..end].trim_end_matches(['.', ',', ')', ';', ':']);
            Some((Piece::Link(to.to_owned(), to.to_owned()), &text[to.len()..]))
        } else {
            None
        };
        if let Some((piece, rest)) = marked {
            if !plain.is_empty() {
                out.push(Piece::Plain(std::mem::take(&mut plain)));
            }
            out.push(piece);
            text = rest;
        } else {
            plain.push(c);
            text = &text[c.len_utf8()..];
        }
    }
    if !plain.is_empty() {
        out.push(Piece::Plain(plain));
    }
    out
}

/// Shows the notes of a release.
pub fn show(ui: &mut Ui, notes: &str, lang: Lang) {
    let p = widgets::palette(ui);
    let medium = |size: f32| FontId::new(size, FontFamily::Name(MEDIUM.into()));
    let line = |ui: &mut Ui, text: &str| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing.x = 0.0;
            for piece in pieces(text) {
                let plain = |t: String| RichText::new(t).color(p.text);
                match piece {
                    Piece::Plain(t) => ui.label(plain(t)),
                    Piece::Strong(t) => ui.label(plain(t).font(medium(13.0))),
                    Piece::Code(t) => ui.label(plain(t).monospace().size(12.0)),
                    Piece::Link(t, to) if to.starts_with(OURS) => ui.hyperlink_to(t, to),
                    Piece::Link(t, _) => ui.label(plain(t)),
                };
            }
        });
    };
    for (i, (kind, text)) in blocks(&part(notes, lang)).into_iter().enumerate() {
        match kind {
            Kind::Heading => {
                if i > 0 {
                    ui.add_space(6.0);
                }
                let text = text.replace("**", "").replace('`', "");
                ui.label(RichText::new(text).color(p.text).font(medium(14.0)));
            }
            Kind::Item => {
                ui.horizontal_top(|ui| {
                    ui.label(RichText::new("•").color(p.text_faint));
                    ui.vertical(|ui| line(ui, &text));
                });
            }
            Kind::Text => line(ui, &text),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable as _;

    const NOTES: &str = "The **third** release.\nIt goes on here.\n\n## What is *new*\n\n\
        - **SVG files** as shapes, see `examples/shades.mish`\n  and more.\n- Two * three ** four\n\
        \n| System | File |\n|---|---|\n| Linux | `.deb` |\n\n---\n\n\
        More: [the list](https://github.com/SANYECHKA-DEVELOPMENT/mish-effects/releases), \
        or https://example.com/page.\n\n## Русский\n\nТретий **выпуск**.\n";

    #[test]
    fn notes_are_taken_apart() {
        let all = blocks(&part(NOTES, Lang::En));
        let kinds: Vec<Kind> = all.iter().map(|b| b.0).collect();
        use Kind::{Heading, Item, Text};
        assert_eq!(kinds, [Text, Heading, Item, Item, Item, Item, Text]);
        assert_eq!(all[0].1, "The **third** release. It goes on here.");
        assert_eq!(all[5].1, "Linux: `.deb`");
        let strong = |t: &str| Piece::Strong(t.into());
        let plain = |t: &str| Piece::Plain(t.into());
        assert_eq!(
            pieces(&all[2].1),
            [
                strong("SVG files"),
                plain(" as shapes, see "),
                Piece::Code("examples/shades.mish".into()),
                plain(" and more."),
            ]
        );
        // Stars that mark nothing stay.
        assert_eq!(pieces(&all[3].1), [plain("Two * three ** four")]);
        let list = "https://github.com/SANYECHKA-DEVELOPMENT/mish-effects/releases";
        let page = "https://example.com/page";
        assert_eq!(
            pieces(&all[6].1),
            [
                plain("More: "),
                Piece::Link("the list".into(), list.into()),
                plain(", or "),
                Piece::Link(page.into(), page.into()),
                plain("."),
            ]
        );
    }

    #[test]
    fn everybody_reads_their_own_language() {
        assert_eq!(part(NOTES, Lang::Ru), ["", "Третий **выпуск**."]);
        // One that the notes do not have gets the English part, without the others.
        assert_eq!(part(NOTES, Lang::De), part(NOTES, Lang::En));
        assert!(!part(NOTES, Lang::De).iter().any(|l| l.contains("Третий")));
    }

    #[test]
    fn nothing_that_is_typed_stops_the_program() {
        for text in [
            "**", "`", "[](", "[a](", "**``**", "- ", "|", "||", "#", "ё**ж`", "https://",
        ] {
            for (_, t) in blocks(&part(text, Lang::En)) {
                pieces(&t);
            }
        }
    }

    #[test]
    fn no_mark_of_markdown_is_seen() {
        let mut h = Harness::builder()
            .with_size(egui::vec2(520.0, 700.0))
            .build_ui(|ui| {
                crate::theme::install_fonts(ui.ctx(), Lang::En, &Default::default(), None);
                // They are there from the next pass on.
                if ui.ctx().cumulative_pass_nr() > 1 {
                    show(ui, NOTES, Lang::En);
                }
            });
        h.run_steps(3);
        for text in ["third", "SVG files", "examples/shades.mish", "the list"] {
            assert_eq!(h.query_all_by_label(text).count(), 1, "{text}");
        }
        let marks = h.query_all_by_label_contains("`").count();
        assert_eq!(marks + h.query_all_by_label_contains("**t").count(), 0);
        assert_eq!(h.query_all_by_label_contains("Третий").count(), 0);
    }

    /// 0.2.0 and 0.2.1 show the notes of the next release as they are, but for headings and lists.
    #[test]
    fn older_versions_can_show_the_notes_of_this_one() {
        let notes = include_str!("../../../packaging/release-notes.md");
        for (n, line) in notes.lines().enumerate() {
            let marked = ["**", "`", "](", "|"]
                .into_iter()
                .find(|m| line.contains(m));
            assert_eq!(marked, None, "line {}: {line}", n + 1);
        }
        assert!(part(notes, Lang::Ru) != part(notes, Lang::En));
    }
}
