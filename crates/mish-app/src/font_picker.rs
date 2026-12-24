// SPDX-License-Identifier: GPL-3.0-only
//! Choosing a font: a list of all families with a search, and one of the family's styles.
//! The arrows go through the families while the list is open, and the text shows each one.

use crate::i18n::tr;
use egui::{ComboBox, Key, Modifiers, PopupCloseBehavior, ScrollArea, Ui};
use mish_core::history::Gesture;

const ROW: f32 = 22.0;
const LIST: f32 = 280.0;

/// The open list.
#[derive(Clone, Debug)]
struct Browse {
    search: String,
    /// The family was changed with the arrows after the search was.
    stepped: bool,
    /// Everything that is tried while the list is open is one step to undo.
    gesture: Gesture,
}

/// The family of the font `now`. The font that was chosen instead, in the same style if the
/// family has it.
pub fn family(ui: &mut Ui, salt: &str, now: &str, width: f32) -> Option<(String, Gesture)> {
    let (family, style) = mish_text::split(now);
    let key = ui.make_persistent_id((salt, "font-list"));
    let shown = ComboBox::from_id_salt((salt, "font"))
        .selected_text(family.as_str())
        .width(width)
        .truncate()
        .height(LIST + 60.0)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show_ui(ui, |ui| list(ui, key, &family, width));
    crate::focus::name(&shown.response, tr("prop-font"));
    let Some(chosen) = shown.inner else {
        ui.data_mut(|d| d.remove::<Browse>(key));
        return None;
    };
    let (chosen, gesture) = chosen?;
    let has = mish_text::styles(&chosen).contains(&style);
    let font = if has {
        mish_text::join(&chosen, &style)
    } else {
        chosen
    };
    Some((font, gesture))
}

fn list(ui: &mut Ui, key: egui::Id, now: &str, width: f32) -> Option<(String, Gesture)> {
    ui.set_width(width.max(220.0));
    let open: Option<Browse> = ui.data(|d| d.get_temp(key));
    let fresh = open.is_none();
    let mut b = open.unwrap_or_else(|| Browse {
        search: String::new(),
        stepped: false,
        gesture: Gesture::fresh(),
    });
    // Before the field, which would move its cursor with them.
    let (down, up, enter) = ui.input_mut(|i| {
        (
            i.consume_key(Modifiers::NONE, Key::ArrowDown),
            i.consume_key(Modifiers::NONE, Key::ArrowUp),
            i.key_pressed(Key::Enter),
        )
    });
    let field = ui.add(
        egui::TextEdit::singleline(&mut b.search)
            .hint_text(tr("font-search"))
            .desired_width(f32::INFINITY),
    );
    crate::focus::name(&field, tr("font-search"));
    // At first the list is only measured, and nothing in it can have the keyboard.
    let measured = ui.is_sizing_pass();
    if fresh && !measured {
        field.request_focus();
    }
    if field.changed() {
        b.stepped = false;
    }

    let search = b.search.trim().to_lowercase();
    let mut found: Vec<&String> = mish_text::families()
        .iter()
        .filter(|f| f.to_lowercase().contains(&search))
        .collect();
    // Those that begin with it come first.
    found.sort_by_key(|f| !f.to_lowercase().starts_with(&search));
    let at = found.iter().position(|f| *f == now);
    let mut chosen = None;
    if down != up && !found.is_empty() {
        let last = found.len() - 1;
        chosen = Some(match at {
            Some(i) if down => (i + 1).min(last),
            Some(i) => i.saturating_sub(1),
            None => 0,
        });
        b.stepped = true;
    }
    if enter {
        if !b.stepped && !search.is_empty() && !found.is_empty() {
            chosen = Some(0);
        }
        ui.close();
    }

    let mut area = ScrollArea::vertical()
        .max_height(LIST)
        .auto_shrink([false, true]);
    if let Some(i) = chosen.or(at.filter(|_| fresh)) {
        let step = ROW + ui.spacing().item_spacing.y;
        area = area.vertical_scroll_offset((i as f32 * step - LIST / 2.0).max(0.0));
    }
    if found.is_empty() {
        ui.weak(tr("project-nothing-found"));
    }
    area.show_rows(ui, ROW, found.len(), |ui, rows| {
        ui.spacing_mut().interact_size.y = ROW;
        ui.with_layout(egui::Layout::top_down_justified(egui::Align::Min), |ui| {
            for i in rows {
                let on = chosen.map_or(at == Some(i), |c| c == i);
                if ui.selectable_label(on, found[i].as_str()).clicked() {
                    chosen = Some(i);
                    ui.close();
                }
            }
        });
    });
    let out = chosen.map(|i| (found[i].clone(), b.gesture));
    if !measured {
        ui.data_mut(|d| d.insert_temp(key, b));
    }
    out
}

/// The style of the font `now`; there is nothing to choose if its family is not here.
pub fn style(ui: &mut Ui, salt: &str, now: &str, width: f32) -> Option<String> {
    let (family, style) = mish_text::split(now);
    let all = mish_text::styles(&family);
    let mut chosen = None;
    ui.add_enabled_ui(!all.is_empty(), |ui| {
        let shown = ComboBox::from_id_salt((salt, "font-style"))
            .selected_text(style.as_str())
            .width(width)
            .truncate()
            .show_ui(ui, |ui| {
                for s in &all {
                    if ui.selectable_label(*s == style, s.as_str()).clicked() {
                        chosen = Some(mish_text::join(&family, s));
                    }
                }
            });
        crate::focus::name(&shown.response, tr("prop-font-style"));
    });
    chosen
}
