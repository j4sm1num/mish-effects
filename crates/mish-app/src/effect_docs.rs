// SPDX-License-Identifier: GPL-3.0-only
//! The names of effects in the languages, and docs/EFFECTS.md, against their descriptions.

use crate::i18n::{Lang, tr_in};
use mish_effects::{ALL, Description, Param, ParamKind, Unit};
use std::fmt::Write;

/// The keys of an effect's messages.
fn keys(d: &Description) -> Vec<String> {
    let mut out = vec![
        format!("effects-category-{}", d.category.name()),
        format!("effect-{}", d.id),
    ];
    for p in d.params {
        let own = format!("effect-{}-{}", d.id, p.id);
        if let ParamKind::Menu { items, .. } = p.kind {
            out.extend(items.iter().map(|i| format!("{own}-{i}")));
        }
        out.push(own);
    }
    out
}

fn values(d: &Description, p: &Param) -> [String; 2] {
    let color = |c: [f64; 4]| format!("{}, {}, {}, alpha {}", c[0], c[1], c[2], c[3]);
    match p.kind {
        ParamKind::Number {
            default,
            range: [a, b],
            unit,
            ..
        } => {
            let unit = match unit {
                Unit::None => "",
                Unit::Percent => " %",
                Unit::Degrees => "°",
                Unit::Pixels => " px",
            };
            [format!("{a} to {b}{unit}"), format!("{default}{unit}")]
        }
        ParamKind::Angle { default } => ["any angle".into(), format!("{default}°")],
        ParamKind::Point { default: [x, y] } => [
            "a point".into(),
            format!("{} %, {} % of the layer", x * 100.0, y * 100.0),
        ],
        ParamKind::Curve => ["a curve from 0 to 1".into(), "a straight line".into()],
        ParamKind::File => ["a file".into(), "none".into()],
        ParamKind::Names { default } => {
            ["names, one in a line".into(), default.replace('\n', ", ")]
        }
        ParamKind::Choice { default, .. } => {
            ["one of the names, from 1".into(), (default + 1).to_string()]
        }
        ParamKind::Layer => ["a layer of the composition".into(), "none".into()],
        ParamKind::Color { default } => ["a colour".into(), color(default)],
        ParamKind::Switch { default } => {
            ["on, off".into(), if default { "on" } else { "off" }.into()]
        }
        ParamKind::Menu { default, items } => {
            let name = |i: &str| tr_in(Lang::En, &format!("effect-{}-{}-{i}", d.id, p.id));
            let all: Vec<_> = items.iter().map(|i| name(i)).collect();
            [all.join(", "), all[default as usize].to_string()]
        }
    }
}

fn page() -> String {
    let mut out = String::from("\n");
    let mut category = None;
    for d in ALL {
        if category.replace(d.category) != Some(d.category) {
            let key = format!("effects-category-{}", d.category.name());
            let _ = writeln!(out, "\n## {}", tr_in(Lang::En, &key));
        }
        let name = |lang| tr_in(lang, &format!("effect-{}", d.id));
        let _ = writeln!(
            out,
            "\n### {} ({})\n\nIn projects: `{}`.\n",
            name(Lang::En),
            name(Lang::Ru),
            d.id
        );
        if !d.params.is_empty() {
            out.push_str("| Parameter | In projects | Values | Default |\n|---|---|---|---|\n");
        }
        for p in d.params {
            let name = tr_in(Lang::En, &format!("effect-{}-{}", d.id, p.id));
            let [values, default] = values(d, p);
            let _ = writeln!(out, "| {name} | `{}` | {values} | {default} |", p.id);
        }
    }
    out.push('\n');
    out
}

#[test]
fn every_effect_has_its_names() {
    for lang in [Lang::En, Lang::Ru] {
        for key in ALL.iter().flat_map(|d| keys(d)) {
            assert_ne!(tr_in(lang, &key), key, "{lang:?}");
        }
    }
}

#[test]
fn the_effect_document_is_current() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/EFFECTS.md");
    let doc = std::fs::read_to_string(&path).expect("EFFECTS.md");
    let (start, end) = ("<!-- effects:begin -->", "<!-- effects:end -->");
    let (Some(a), Some(b)) = (doc.find(start), doc.find(end)) else {
        panic!("{} needs the {start} and {end} markers", path.display());
    };
    let wanted = page();
    if doc[a + start.len()..b] != wanted {
        assert!(
            std::env::var_os("MISH_UPDATE_DOCS").is_some(),
            "docs/EFFECTS.md is out of date: run with MISH_UPDATE_DOCS=1"
        );
        let new = format!("{}{start}{wanted}{}", &doc[..a], &doc[b..]);
        std::fs::write(&path, new).expect("write EFFECTS.md");
    }
}
