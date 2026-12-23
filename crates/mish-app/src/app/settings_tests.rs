// SPDX-License-Identifier: GPL-3.0-only
//! Themes and languages chosen in the settings.

use super::workspace_tests::{Store, window};
use crate::i18n::Lang;
use crate::settings::Settings;
use crate::theme::Theme;
use egui::accesskit::Role;
use egui_kittest::kittest::Queryable;

#[test]
fn a_theme_is_chosen_in_the_settings_and_kept() {
    let mut h = window();
    h.state_mut().run(crate::actions::Action::Settings);
    h.run_steps(3);
    let swatch = |t: Theme| (Role::RadioButton, t.name());
    for t in Theme::all() {
        let (role, name) = swatch(t);
        h.get_by_role_and_label(role, name);
    }
    let (role, name) = swatch(Theme::Dracula);
    let button = h.get_by_role_and_label(role, name);
    button.scroll_to_me();
    h.run_steps(8);
    h.get_by_role_and_label(role, name).click();
    h.run_steps(3);
    assert_eq!(h.state().theme(), Theme::Dracula);
    let panel = h.ctx.global_style().visuals.panel_fill;
    assert_eq!(panel, Theme::Dracula.palette().panel);

    let mut store = Store::default();
    eframe::App::save(h.state_mut(), &mut store);
    assert_eq!(Settings::load(&store).theme, Theme::Dracula);
}

/// The other tests read the window in English, so nothing is chosen here.
#[test]
fn every_language_is_in_the_list_under_its_own_name() {
    let mut h = window();
    h.state_mut().run(crate::actions::Action::Settings);
    // The window grows until everything in it fits, and moves while it does.
    h.run_steps(40);
    h.get_by_role_and_label(Role::ComboBox, "Language").click();
    h.run_steps(4);
    for l in Lang::offered() {
        let there = h.query_all_by_label(l.native_name()).count();
        assert!(there > 0, "{l:?}");
    }
}
