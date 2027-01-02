// SPDX-License-Identifier: GPL-3.0-only
//! The title bar with the menus, the open file and its buttons.

use super::MishApp;
use crate::actions::{Action, Group};
use crate::i18n::{self, Lang, tr};
use crate::icons::Icon;
use crate::panels::Panel;
use crate::theme::{self, Theme};
use crate::widgets;
use crate::widgets::Marks as _;
use crate::workspace::{Preset, Workspace, Workspaces};
use egui::{CornerRadius, Vec2};

/// The room of the undo, redo and save buttons.
const BUTTONS: f32 = 3.0 * 28.0 + 2.0 * 2.0 + 8.0;

/// And of the one that looks for commands, with a gap before the others.
const SEARCH: f32 = 28.0 + 2.0 + 8.0;

/// And of the line before the name of the project.
const LINE: f32 = 12.0 + 1.0 + 12.0 + 2.0 * 4.0;

impl MishApp {
    /// The name of the open project, as much of it as there is room for, and a dot if it is
    /// not saved.
    fn open_file(&self, ui: &mut egui::Ui, p: &theme::Palette) {
        const DOT: f32 = 16.0;
        let Some(s) = &self.session else { return };
        ui.spacing_mut().item_spacing.x = 4.0;
        let dirty = s.is_dirty();
        let room = ui.available_width() - if dirty { DOT } else { 0.0 };
        // Less than a few letters says nothing.
        if room > LINE + 40.0 {
            ui.add_space(12.0);
            let (r, _) = ui.allocate_exact_size(Vec2::new(1.0, 16.0), egui::Sense::hover());
            ui.painter().rect_filled(r, CornerRadius::ZERO, p.line);
            ui.add_space(12.0);
            let name = egui::RichText::new(s.title()).color(p.text_dim);
            let r = ui.scope(|ui| {
                ui.set_max_width(ui.available_width() - if dirty { DOT } else { 0.0 });
                ui.add(egui::Label::new(name).truncate())
            });
            if let Some(path) = &s.path {
                r.inner.on_hover_text(path.display().to_string());
            }
        }
        if dirty {
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(12.0), egui::Sense::hover());
            ui.painter().circle_filled(r.center(), 3.0, p.accent);
            resp.on_hover_text(tr("tip-unsaved"));
        }
    }

    /// Menus, the open file and the undo, redo and save buttons. The program's sign and name are not
    /// here: the system has them in the title of the window, right above.
    pub(super) fn title_bar(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        let p = self.theme().palette();
        let mut clicked = None;
        let mut effect = None;
        let decor = self.theme().decor().filter(|_| self.settings.theme_look);
        if let Some(d) = &decor {
            let across = ctx.content_rect().x_range();
            let bar = egui::Rect::from_x_y_ranges(across, ui.max_rect().y_range());
            d.band(&ctx.layer_painter(ui.layer_id()), bar, &p);
        }
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            egui::MenuBar::new().ui(ui, |ui| {
                ui.menu_button(tr("menu-file"), |ui| {
                    widgets::menu_frame(ui, 240.0);
                    clicked = clicked.or(self.menu_item(ui, Action::NewProject));
                    clicked = clicked.or(self.menu_item(ui, Action::OpenProject));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::Save));
                    clicked = clicked.or(self.menu_item(ui, Action::SaveAs));
                    clicked = clicked.or(self.menu_item(ui, Action::Versions));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::NewFolder));
                    clicked = clicked.or(self.menu_item(ui, Action::Import));
                    clicked = clicked.or(self.menu_item(ui, Action::ImportFolder));
                    clicked = clicked.or(self.menu_item(ui, Action::Export));
                    clicked = clicked.or(self.menu_item(ui, Action::ExportLottie));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::FootageSettings));
                    clicked = clicked.or(self.menu_item(ui, Action::ReplaceFootage));
                    clicked = clicked.or(self.menu_item(ui, Action::MakeProxy));
                    clicked = clicked.or(self.menu_item(ui, Action::UseProxy));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::FindMissing));
                    clicked = clicked.or(self.menu_item(ui, Action::Collect));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::ProjectSettings));
                });
                ui.menu_button(tr("menu-edit"), |ui| {
                    widgets::menu_frame(ui, 240.0);
                    clicked = clicked.or(self.menu_item(ui, Action::Undo));
                    clicked = clicked.or(self.menu_item(ui, Action::Redo));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::Cut));
                    clicked = clicked.or(self.menu_item(ui, Action::Copy));
                    clicked = clicked.or(self.menu_item(ui, Action::Paste));
                    clicked = clicked.or(self.menu_item(ui, Action::Duplicate));
                    clicked = clicked.or(self.menu_item(ui, Action::Delete));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::SelectAll));
                    clicked = clicked.or(self.menu_item(ui, Action::Deselect));
                    ui.separator();
                    ui.menu_button(tr("menu-tools"), |ui| {
                        let tools = Action::ALL.iter();
                        for a in tools.filter(|a| a.group() == Group::Tools) {
                            clicked = clicked.or(self.menu_item(ui, *a));
                        }
                    });
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::Settings));
                });
                ui.menu_button(tr("menu-comp"), |ui| {
                    widgets::menu_frame(ui, 340.0);
                    clicked = clicked.or(self.menu_item(ui, Action::NewComp));
                    clicked = clicked.or(self.menu_item(ui, Action::CompSettings));
                    clicked = clicked.or(self.menu_item(ui, Action::CompMotionBlur));
                    for group in [
                        &[Action::Mark, Action::MarkComp][..],
                        &[Action::PrevMarker, Action::NextMarker],
                        &[
                            Action::WorkAreaStart,
                            Action::WorkAreaEnd,
                            Action::WorkAreaLayers,
                            Action::WorkAreaWhole,
                        ],
                    ] {
                        ui.separator();
                        for a in group {
                            clicked = clicked.or(self.menu_item(ui, *a));
                        }
                    }
                });
                ui.menu_button(tr("menu-layer"), |ui| {
                    widgets::menu_frame(ui, 360.0);
                    for (a, _) in Action::NEW_LAYERS {
                        clicked = clicked.or(self.menu_item(ui, a));
                    }
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::NewMask));
                    ui.menu_button(tr("prop-effects"), |ui| {
                        clicked = clicked.or(self.menu_item(ui, Action::FindEffect));
                        clicked = clicked.or(self.menu_item(ui, Action::SavePreset));
                        ui.separator();
                        ui.add_enabled_ui(self.can_have_effects(), |ui| {
                            effect = effect.or(crate::effects::menu(ui, |_| true));
                        });
                    });
                    clicked = clicked.or(self.menu_item(ui, Action::GroupShapes));
                    clicked = clicked.or(self.menu_item(ui, Action::UngroupShapes));
                    clicked = clicked.or(self.menu_item(ui, Action::ShapesToPaths));
                    clicked = clicked.or(self.menu_item(ui, Action::RoundPaths));
                    clicked = clicked.or(self.menu_item(ui, Action::TextToShapes));
                    clicked = clicked.or(self.menu_item(ui, Action::TextToMasks));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::RenameLayer));
                    ui.menu_button(tr("menu-switches"), |ui| {
                        for a in Action::ALL.iter().filter(|a| a.switch().is_some()) {
                            clicked = clicked.or(self.menu_item(ui, *a));
                        }
                    });
                    ui.menu_button(tr("menu-layer-time"), |ui| {
                        for a in [
                            Action::StretchLayer,
                            Action::ReverseLayer,
                            Action::TimeRemap,
                            Action::FreezeFrame,
                        ] {
                            clicked = clicked.or(self.menu_item(ui, a));
                        }
                    });
                    clicked = clicked.or(self.menu_item(ui, Action::SplitLayer));
                    clicked = clicked.or(self.menu_item(ui, Action::StartHere));
                    clicked = clicked.or(self.menu_item(ui, Action::EndHere));
                    clicked = clicked.or(self.menu_item(ui, Action::TrimStart));
                    clicked = clicked.or(self.menu_item(ui, Action::TrimEnd));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::Precompose));
                    clicked = clicked.or(self.menu_item(ui, Action::OpenLayer));
                    clicked = clicked.or(self.menu_item(ui, Action::ReplaceSource));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::LayerUp));
                    clicked = clicked.or(self.menu_item(ui, Action::LayerDown));
                    clicked = clicked.or(self.menu_item(ui, Action::LayerTop));
                    clicked = clicked.or(self.menu_item(ui, Action::LayerBottom));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::LayerAbove));
                    clicked = clicked.or(self.menu_item(ui, Action::LayerBelow));
                });
                ui.menu_button(tr("menu-anim"), |ui| {
                    widgets::menu_frame(ui, 300.0);
                    clicked = clicked.or(self.menu_item(ui, Action::KeyEase));
                    clicked = clicked.or(self.menu_item(ui, Action::KeyEaseIn));
                    clicked = clicked.or(self.menu_item(ui, Action::KeyEaseOut));
                    clicked = clicked.or(self.menu_item(ui, Action::KeyEaseStrong));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::KeyLinear));
                    clicked = clicked.or(self.menu_item(ui, Action::KeyAuto));
                    clicked = clicked.or(self.menu_item(ui, Action::KeyHold));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::KeyPathLinear));
                    clicked = clicked.or(self.menu_item(ui, Action::KeyPathAuto));
                    clicked = clicked.or(self.menu_item(ui, Action::KeyRoving));
                    clicked = clicked.or(self.menu_item(ui, Action::SeparatePosition));
                    clicked = clicked.or(self.menu_item(ui, Action::AutoOrient));
                    clicked = clicked.or(self.menu_item(ui, Action::BakeExpressions));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::PrevKey));
                    clicked = clicked.or(self.menu_item(ui, Action::NextKey));
                    clicked = clicked.or(self.menu_item(ui, Action::KeysEarlier));
                    clicked = clicked.or(self.menu_item(ui, Action::KeysLater));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::KeyHere));
                    ui.menu_button(tr("menu-select-keys"), |ui| {
                        widgets::menu_frame(ui, 260.0);
                        for a in crate::timeline::SELECT_KEYS {
                            clicked = clicked.or(self.menu_item(ui, a));
                        }
                    });
                    for a in crate::timeline::ASSIST_KEYS {
                        clicked = clicked.or(self.menu_item(ui, a));
                    }
                });
                ui.menu_button(tr("menu-view"), |ui| {
                    widgets::menu_frame(ui, 280.0);
                    clicked = clicked.or(self.menu_item(ui, Action::Palette));
                    clicked = clicked.or(self.menu_item(ui, Action::GraphEditor));
                    clicked = clicked.or(self.menu_item(ui, Action::HideShy));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::FullScreen));
                    ui.separator();
                    for a in crate::viewport::ZOOMS {
                        clicked = clicked.or(self.menu_item(ui, a));
                    }
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::Transparency));
                    clicked = clicked.or(self.menu_item(ui, Action::Grid));
                    clicked = clicked.or(self.menu_item(ui, Action::SafeZones));
                    clicked = clicked.or(self.menu_item(ui, Action::Rulers));
                    clicked = clicked.or(self.menu_item(ui, Action::Region));
                    clicked = clicked.or(self.menu_item(ui, Action::Snapshot));
                    clicked = clicked.or(self.menu_item(ui, Action::Compare));
                    ui.separator();
                    ui.menu_button(tr("settings-scale"), |ui| {
                        let most = self.most_scale;
                        let now = self.settings.scale.min(most);
                        for v in crate::scale::STEPS {
                            let text = format!("{} %", crate::scale::percent(v));
                            let on = (now - v).abs() < 0.005;
                            let there = v <= most + 0.005;
                            if ui.choice_if(there, on, text).clicked() {
                                self.settings.scale = v;
                                ui.close();
                            }
                        }
                        ui.separator();
                        for a in [Action::ScaleUp, Action::ScaleDown, Action::ScaleReset] {
                            clicked = clicked.or(self.menu_item(ui, a));
                        }
                        ui.separator();
                        if ui
                            .button(format!("{}…", tr("settings-page-size")))
                            .clicked()
                        {
                            let page = crate::settings_window::Page::Size;
                            let state = crate::settings_window::State::at(page);
                            self.dialog = crate::dialogs::Dialog::Settings(state);
                            ui.close();
                        }
                    });
                    ui.menu_button(tr("settings-theme"), |ui| {
                        let now = self.theme();
                        let mut list = |ui: &mut egui::Ui, themes: &[Theme]| {
                            for t in themes {
                                if ui.choice(now == *t, t.name()).clicked() {
                                    self.settings.theme = *t;
                                    ui.close();
                                }
                            }
                        };
                        list(ui, &Theme::OWN);
                        ui.separator();
                        list(ui, &Theme::KNOWN);
                        ui.separator();
                        let groups = Theme::groups();
                        let some = groups.iter().skip(1).filter(|g| !g.1.is_empty());
                        for (name, themes) in some {
                            ui.menu_button(tr(name), |ui| list(ui, themes));
                        }
                    });
                    ui.menu_button(tr("settings-language"), |ui| {
                        for l in Lang::offered().iter().copied() {
                            if ui.choice(i18n::lang() == l, l.native_name()).clicked() {
                                self.settings.language = Some(l);
                                ui.close();
                            }
                        }
                    });
                });
                ui.menu_button(tr("menu-window"), |ui| self.window_menu(ui));
                ui.menu_button(tr("menu-help"), |ui| {
                    clicked = clicked.or(self.menu_item(ui, Action::Shortcuts));
                    ui.separator();
                    clicked = clicked.or(self.menu_item(ui, Action::ClearCache));
                    clicked = clicked.or(self.menu_item(ui, Action::CheckUpdates));
                });
                // The bar itself is as wide as the window.
                let (row, menus) = (ui.max_rect(), ui.cursor().left());
                // Whoever does not know where a command is looks for it by its name. Where the
                // window is narrow the name of the project comes first.
                let left = row.right() - menus - BUTTONS;
                let search = self.session.is_some() && left >= SEARCH + LINE + 120.0;
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = 2.0;
                    if self.session.is_none() {
                        return;
                    }
                    for (a, icon) in [
                        (Action::Save, Icon::Save),
                        (Action::Redo, Icon::Redo),
                        (Action::Undo, Icon::Undo),
                    ] {
                        let enabled = self.enabled(a) && (a != Action::Save || self.is_dirty());
                        let tip = self.action_text(a);
                        let keys = self.keymap.first(a);
                        let r = widgets::icon_button_with(ui, icon, &tip, enabled, |ui| {
                            widgets::command_tip(ui, &tip, keys);
                        });
                        if r.clicked() {
                            clicked = Some(a);
                        }
                    }
                    if search {
                        ui.add_space(8.0);
                        let a = Action::Palette;
                        let (tip, keys) = (tr(a.label_key()), self.keymap.first(a));
                        let r = widgets::icon_button_with(ui, Icon::Search, tip, true, |ui| {
                            widgets::command_tip(ui, tip, keys);
                        });
                        if r.clicked() {
                            clicked = Some(a);
                        }
                    }
                });
                // In what is left between the menus and the buttons.
                let end = row.right() - if self.session.is_some() { BUTTONS } else { 0.0 };
                let end = end - if search { SEARCH } else { 0.0 };
                let room = egui::Rect::from_x_y_ranges(menus..=end.max(menus), row.y_range());
                let line = egui::Layout::left_to_right(egui::Align::Center);
                let mut rest = ui.new_child(egui::UiBuilder::new().max_rect(room).layout(line));
                self.open_file(&mut rest, &p);
                if let Some(d) = &decor {
                    // Off the name of the project and the buttons.
                    let left = rest.min_rect().right().max(room.left()) + 16.0;
                    let free = egui::Rect::from_x_y_ranges(
                        left..=(room.right() - 12.0).max(left),
                        room.y_range(),
                    );
                    d.figures(ui.painter(), free, &p);
                }
            });
        });
        if let Some(a) = clicked {
            self.run(a);
        }
        if let Some(n) = effect {
            self.apply_effect(crate::effects::What::Effect(n.of.id), None);
        }
    }

    /// Workspaces, and which panels are shown.
    pub(super) fn window_menu(&mut self, ui: &mut egui::Ui) {
        ui.menu_button(tr("menu-workspace"), |ui| {
            let current = self.settings.workspaces.current.clone();
            for p in Preset::ALL {
                if ui.choice(current == p.key(), tr(p.name_key())).clicked() {
                    self.open_workspace(p.key());
                    ui.close();
                }
            }
            let own: Vec<String> = self.settings.workspaces.names().map(Into::into).collect();
            if !own.is_empty() {
                ui.separator();
            }
            for name in &own {
                let key = Workspaces::own_key(name);
                if ui.choice(current == key, name).clicked() {
                    self.open_workspace(&key);
                    ui.close();
                }
            }
            ui.separator();
            for a in [Action::WorkspaceSave, Action::WorkspaceReset] {
                if self.menu_item(ui, a).is_some() {
                    self.run(a);
                }
            }
            if !own.is_empty() {
                ui.menu_button(tr("workspace-delete"), |ui| {
                    for name in &own {
                        if ui.button(name).clicked() {
                            if let Some(w) = self.settings.workspaces.delete(name) {
                                self.dock = w.to_dock();
                            }
                            ui.close();
                        }
                    }
                });
            }
        });
        for a in [Action::NextPanel, Action::PrevPanel] {
            if self.menu_item(ui, a).is_some() {
                self.run(a);
            }
        }
        ui.separator();
        let shown = Workspace::of(&self.dock);
        for p in Panel::ALL {
            let mut on = shown.has(p);
            if ui.check(&mut on, tr(p.title_key())).clicked() {
                self.show_panel(p, on);
                ui.close();
            }
        }
    }

    /// One menu entry for an action. Returns the action if it was clicked.
    pub(super) fn menu_item(&self, ui: &mut egui::Ui, a: Action) -> Option<Action> {
        let r = widgets::menu_item(
            ui,
            &self.action_text(a),
            self.keymap.first(a),
            self.enabled(a),
        );
        r.clicked().then(|| {
            ui.close();
            a
        })
    }

    pub(super) fn open_workspace(&mut self, key: &str) {
        let now = Workspace::of(&self.dock);
        self.dock = self.settings.workspaces.switch(key, now).to_dock();
    }

    /// Bring a panel to the front, or hide it.
    pub(super) fn show_panel(&mut self, p: Panel, on: bool) {
        let mut w = Workspace::of(&self.dock);
        if on {
            w.reveal(p);
        } else {
            w.hide(p);
        }
        self.dock = w.to_dock();
    }
}
