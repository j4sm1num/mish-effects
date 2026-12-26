// SPDX-License-Identifier: GPL-3.0-only
//! What the model can do has to be possible in the window. Every command of the model is
//! made somewhere in the interface, every switch has a control, and what is still missing
//! is on a list here that cannot grow old: something that is reached has to leave it.

use crate::actions::Action;
use mish_core::layer::Switch;
use std::path::Path;

/// Commands without a control yet, and what they wait for.
const WAITING: [(&str, &str); 4] = [
    ("AddAnimator", "the panel for animators of a text"),
    ("RemoveAnimator", "the same"),
    ("MoveAnimator", "the same"),
    ("SetAnimator", "the same"),
];

/// Commands that `mish-anim` makes, and the function the interface calls for them.
const MADE_BY: [(&str, &str); 9] = [
    ("MoveLayer", "reorder_layers("),
    ("SetParent", "set_parent_drawn("),
    ("SetPositionSeparated", "separate_dimensions("),
    ("RemoveMask", "drawing::remove("),
    ("RemoveShape", "drawing::remove("),
    ("RemoveEffect", "drawing::remove("),
    ("MoveMask", "drawing::move_masks("),
    ("MoveEffect", "drawing::move_effects("),
    ("MoveShape", "drawing::move_into("),
];

/// The interface's own code, without tests.
fn interface() -> String {
    fn walk(dir: &Path, out: &mut String) {
        for e in std::fs::read_dir(dir).expect("read src").flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            let test = name.ends_with("tests.rs") || name == "perf.rs" || name == "scenario.rs";
            if p.is_dir() {
                walk(&p, out);
            } else if name.ends_with(".rs") && !test {
                let text = std::fs::read_to_string(&p).expect("read");
                let code = text.split("\n#[cfg(test)]\nmod tests {").next();
                out.push_str(code.unwrap_or_default());
            }
        }
    }
    let mut out = String::new();
    walk(&Path::new(env!("CARGO_MANIFEST_DIR")).join("src"), &mut out);
    out
}

/// The names of the model's commands, from its source.
fn commands() -> Vec<String> {
    let source = include_str!("../../../mish-core/src/command.rs");
    let (_, body) = source.split_once("pub enum Command {").expect("the enum");
    let (body, _) = body.split_once("\n}").expect("its end");
    body.lines()
        .filter_map(|l| l.strip_prefix("    "))
        .filter(|l| l.starts_with(|c: char| c.is_ascii_uppercase()))
        .map(|l| l.trim_end_matches([' ', '{', ',']).to_owned())
        .collect()
}

#[test]
fn every_command_of_the_model_is_reached_from_the_window() {
    let code = interface();
    let all = commands();
    assert!(all.len() >= 34, "{all:?}");
    for name in &all {
        // A name that begins another one is not that one.
        let own = format!("Command::{name}");
        let direct = code
            .match_indices(&own)
            .any(|(i, m)| !code[i + m.len()..].starts_with(|c: char| c.is_alphanumeric()));
        let made = MADE_BY.iter().find(|(n, _)| n == name);
        let reached = direct || made.is_some_and(|(_, f)| code.contains(f));
        match WAITING.iter().find(|(n, _)| n == name) {
            Some((_, what)) => assert!(
                !reached,
                "{name} is in the window now ({what}): take it off the list"
            ),
            None => assert!(reached, "nothing in the window makes {name}"),
        }
    }
    for (name, _) in WAITING.iter().chain(&MADE_BY) {
        assert!(all.iter().any(|n| n == name), "there is no {name}");
    }
}

#[test]
fn every_switch_has_a_key_and_a_control() {
    let has = |s: Switch| Action::ALL.iter().any(|a| a.switch() == Some(s));
    for s in [
        Switch::Visible,
        Switch::Audio,
        Switch::Solo,
        Switch::Shy,
        Switch::Lock,
        Switch::Adjustment,
        Switch::Collapse,
        Switch::MotionBlur,
        Switch::Guide,
    ] {
        assert!(has(s), "{s:?}");
    }
    // Layers have no depth yet, so its switch would do nothing.
    assert!(!has(Switch::ThreeD));
}

/// egui's own have no outline here, and an empty one cannot be seen.
#[test]
fn check_marks_and_choices_have_an_outline() {
    let code = interface();
    let bare = [
        ".checkbox(",
        ".radio(",
        ".radio_value(",
        "Checkbox::new(",
        "RadioButton::new(",
    ];
    let own = include_str!("../widgets.rs");
    for call in bare {
        let there = code.matches(call).count();
        assert_eq!(
            there,
            own.matches(call).count(),
            "{call} outside of widgets.rs"
        );
    }
}
