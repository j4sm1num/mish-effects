// SPDX-License-Identifier: GPL-3.0-only
//! Choosing a font: a list of all families with a search, each written in its own letters, and
//! one of the family's styles. The arrows go through the families while the list is open, and
//! the text shows each one.

use crate::i18n::{tr, trf};
use crate::{specimens, widgets};
use egui::{
    Align2, ComboBox, CornerRadius, FontId, Key, Modifiers, PopupCloseBehavior, Response, Role,
    ScrollArea, Sense, Ui, WidgetInfo, vec2,
};
use mish_core::history::Gesture;

const ROW: f32 = 28.0;
const LIST: f32 = 320.0;

/// The open list.
#[derive(Clone, Debug)]
struct Browse {
    search: String,
    /// The family was changed with the arrows after the search was.
    stepped: bool,
    /// Everything that is tried while the list is open is one step to undo.
    gesture: Gesture,
}

/// What all of these have; None if they differ.
fn shared<T: PartialEq>(all: impl IntoIterator<Item = T>) -> Option<T> {
    let mut all = all.into_iter();
    let first = all.next()?;
    all.all(|other| other == first).then_some(first)
}

/// The family of the fonts `now`, the first of which counts if there is more than one. The
/// font that was chosen instead, in the same style if the family has it.
pub fn family(ui: &mut Ui, salt: &str, now: &[String], width: f32) -> Option<(String, Gesture)> {
    let (_, style) = mish_text::split(now.first()?);
    let family = shared(now.iter().map(|f| mish_text::split(f).0));
    let key = ui.make_persistent_id((salt, "font-list"));
    let shown = ComboBox::from_id_salt((salt, "font"))
        .selected_text(family.as_deref().unwrap_or(tr("values-mixed")))
        .width(width)
        .truncate()
        .height(LIST + 60.0)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show_ui(ui, |ui| {
            let family = family.as_deref().unwrap_or_default();
            list(ui, key, family, width, mish_text::families())
        });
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

/// A family for the interface out of `all`, or None for the program's own, which is `own`.
/// Gives what was chosen instead of `now`.
pub fn interface(
    ui: &mut Ui,
    label: &str,
    now: Option<&str>,
    own: &str,
    all: &[String],
    width: f32,
) -> Option<Option<String>> {
    let key = ui.make_persistent_id((label, "font-list"));
    let standard = trf("settings-font-own", &[("name", own.into())]);
    let mut chosen = None;
    let shown = ComboBox::from_id_salt((label, "font"))
        .selected_text(now.unwrap_or(&standard))
        .width(width)
        .truncate()
        .height(LIST + 90.0)
        .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
        .show_ui(ui, |ui| {
            ui.set_width(width.max(220.0));
            if ui.selectable_label(now.is_none(), &standard).clicked() {
                chosen = Some(None);
                ui.close();
            }
            let other = list(ui, key, now.unwrap_or_default(), width, all);
            if let Some((name, _)) = other {
                chosen = Some(Some(name));
            }
        });
    crate::focus::name(&shown.response, label);
    if shown.inner.is_none() {
        ui.data_mut(|d| d.remove::<Browse>(key));
    }
    chosen
}

/// A family in the list, in its own letters if it has them for its name.
fn row(ui: &mut Ui, name: &str, on: bool) -> Response {
    let p = widgets::palette(ui);
    let (rect, r) = ui.allocate_exact_size(vec2(ui.available_width(), ROW), Sense::click());
    r.widget_info(|| WidgetInfo::selected(Role::Button, ui.is_enabled(), on, name));
    if ui.is_rect_visible(rect) {
        let fill = if on {
            Some(p.selected)
        } else {
            r.hovered().then_some(p.hover)
        };
        if let Some(fill) = fill {
            ui.painter().rect_filled(rect, CornerRadius::same(4), fill);
        }
        let inner = rect.shrink2(vec2(8.0, 1.0));
        if !specimens::write(ui, inner, name, p.text) {
            ui.painter().with_clip_rect(inner).text(
                inner.left_center(),
                Align2::LEFT_CENTER,
                name,
                FontId::proportional(13.0),
                p.text_dim,
            );
        }
    }
    // What it is called, for letters that are hard to read.
    r.on_hover_text(name)
}

fn list(
    ui: &mut Ui,
    key: egui::Id,
    now: &str,
    width: f32,
    all: &[String],
) -> Option<(String, Gesture)> {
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
    let mut found: Vec<&String> = all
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
        for i in rows {
            let on = chosen.map_or(at == Some(i), |c| c == i);
            if row(ui, found[i], on).clicked() {
                chosen = Some(i);
                ui.close();
            }
        }
    });
    let out = chosen.map(|i| (found[i].clone(), b.gesture));
    if !measured {
        ui.data_mut(|d| d.insert_temp(key, b));
    }
    out
}

/// The style of the fonts `now`, and the one that was chosen instead: one that each of their
/// families has. There is nothing to choose if none of these is here.
pub fn style(ui: &mut Ui, salt: &str, now: &[String], width: f32) -> Option<String> {
    let style = shared(now.iter().map(|f| mish_text::split(f).1));
    let all = now
        .iter()
        .map(|f| mish_text::styles(&mish_text::split(f).0));
    let all = all
        .filter(|own| !own.is_empty())
        .reduce(|a, b| a.into_iter().filter(|s| b.contains(s)).collect())
        .unwrap_or_default();
    let mut chosen = None;
    ui.add_enabled_ui(!all.is_empty(), |ui| {
        let shown = ComboBox::from_id_salt((salt, "font-style"))
            .selected_text(style.as_deref().unwrap_or(tr("values-mixed")))
            .width(width)
            .truncate()
            .show_ui(ui, |ui| {
                for s in &all {
                    let on = style.as_ref() == Some(s);
                    if ui.selectable_label(on, s.as_str()).clicked() {
                        chosen = Some(s.clone());
                    }
                }
            });
        crate::focus::name(&shown.response, tr("prop-font-style"));
    });
    chosen
}
