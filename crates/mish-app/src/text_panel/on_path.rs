// SPDX-License-Identifier: GPL-3.0-only
//! A text that goes along a mask of its layer: which one, and how.

use super::{Texts, numbers};
use crate::i18n::tr;
use crate::timeline::Edit;
use crate::widgets::{self, Marks as _};
use egui::Ui;
use mish_anim::drawing;
use mish_core::command::{Command, LayerRef};
use mish_core::drawing::{Mask, MaskMode};
use mish_core::layer::{TextPath, props};
use mish_core::{Id, Layer};

/// The path that a text is on, if its layer still has it.
pub(super) fn path_of(l: &Layer) -> Option<TextPath> {
    l.text_path.filter(|p| drawing::mask(l, p.mask).is_some())
}

/// Put a text on a mask, or take it off its path. A mask that is a path for the letters does not
/// cut them as well; it does again when they leave it.
fn put(at: LayerRef, l: &Layer, mask: Option<Id>) -> Vec<Command> {
    let old = path_of(l);
    if old.map(|p| p.mask) == mask {
        return Vec::new();
    }
    let mode = |id: Id, from: MaskMode, to: MaskMode| {
        let m = drawing::mask(l, id).filter(|m| m.mode == from && !m.locked)?;
        let mask = Mask {
            mode: to,
            ..m.clone()
        };
        Some(Command::SetMask { at, mask })
    };
    let mut out = Vec::new();
    out.extend(old.and_then(|p| mode(p.mask, MaskMode::None, MaskMode::Add)));
    out.extend(mask.and_then(|id| mode(id, MaskMode::Add, MaskMode::None)));
    let path = mask.map(|mask| match old {
        // Another path, but the same way along it.
        Some(p) => TextPath { mask, ..p },
        None => TextPath::new(mask),
    });
    out.push(Command::SetTextPath { at, path });
    out
}

/// The choice of the path, and what there is to set for it. For the topmost of the texts, as
/// masks belong to one layer.
pub(super) fn show(ui: &mut Ui, salt: &str, texts: &Texts<'_>, edits: &mut Vec<Edit>) {
    let Some((id, l, _)) = texts.layers.first() else {
        return;
    };
    let one = Texts {
        comp_id: texts.comp_id,
        layers: vec![(*id, l, texts.layers[0].2)],
        encoded: texts.encoded,
        marked: None,
    };
    let now = path_of(l);
    let dim = widgets::palette(ui).text_dim;
    ui.add_space(4.0);
    widgets::label(ui, tr("text-path"), 11.0, dim);
    let shown = now.and_then(|p| drawing::mask(l, p.mask));
    let shown = shown.map_or(tr("text-path-none"), |m| m.name.as_str());
    let width = ui.available_width().min(220.0);
    let mut chosen = None;
    ui.add_enabled_ui(!l.masks.is_empty(), |ui| {
        let list = egui::ComboBox::from_id_salt((salt, "text-path", id))
            .selected_text(shown)
            .width(width)
            .truncate()
            .show_ui(ui, |ui| {
                let straight = ui.selectable_label(now.is_none(), tr("text-path-none"));
                if straight.clicked() {
                    chosen = Some(None);
                }
                for m in &l.masks {
                    let on = now.is_some_and(|p| p.mask == m.id);
                    if ui.selectable_label(on, m.name.as_str()).clicked() {
                        chosen = Some(Some(m.id));
                    }
                }
            });
        crate::focus::name(&list.response, tr("text-path"));
        list.response
            .on_disabled_hover_text(tr("text-path-no-mask"));
    });
    if let Some(mask) = chosen {
        one.change("cmd-text-path", None, edits, |at, l, _| put(at, l, mask));
    }
    let Some(now) = now else {
        return;
    };
    for (key, on, with) in [
        ("text-path-reversed", now.reversed, {
            TextPath {
                reversed: !now.reversed,
                ..now
            }
        }),
        ("text-path-upright", now.upright, {
            TextPath {
                upright: !now.upright,
                ..now
            }
        }),
        ("text-path-spread", now.spread, {
            TextPath {
                spread: !now.spread,
                ..now
            }
        }),
    ] {
        let mut on = on;
        if ui.check(&mut on, tr(key)).clicked() {
            one.change("cmd-text-path", None, edits, |at, _, _| {
                let path = Some(with);
                vec![Command::SetTextPath { at, path }]
            });
        }
    }
    let margins = [
        ("prop-first-margin", props::FIRST_MARGIN),
        ("prop-last-margin", props::LAST_MARGIN),
    ];
    numbers(ui, salt, &one, &margins, edits);
}
