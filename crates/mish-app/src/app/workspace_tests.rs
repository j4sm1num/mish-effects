// SPDX-License-Identifier: GPL-3.0-only
//! Workspaces used through the Window menu, the keyboard and a restart.

use super::{Launch, MishApp};
use crate::i18n::Lang;
use crate::panels::Panel;
use crate::session::Session;
use crate::settings::Settings;
use crate::workspace::{Preset, Workspace};
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use std::collections::HashMap;

pub(super) fn window() -> Harness<'static, MishApp> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| {
            MishApp::new(
                cc,
                Launch {
                    session: Some(Session::untitled()),
                    adapter: "test".into(),
                    lang: Some(Lang::En),
                    ..Launch::default()
                },
            )
        });
    h.run_steps(3);
    h
}

fn now(h: &Harness<'_, MishApp>) -> Workspace {
    Workspace::of(&h.state().dock)
}

fn click(h: &mut Harness<'_, MishApp>, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(4);
}

/// Turn a panel on or off; its tab has the same name as its menu entry.
fn toggle(h: &mut Harness<'_, MishApp>, panel: &str) {
    click(h, "Window");
    h.get_by_role_and_label(Role::CheckBox, panel).click();
    h.run_steps(4);
}

#[derive(Default)]
struct Store(HashMap<String, String>);

impl eframe::Storage for Store {
    fn get_string(&self, key: &str) -> Option<String> {
        self.0.get(key).cloned()
    }
    fn set_string(&mut self, key: &str, value: String) {
        self.0.insert(key.to_owned(), value);
    }
    fn remove_string(&mut self, key: &str) {
        self.0.remove(key);
    }
    fn flush(&mut self) {}
}

#[test]
fn workspaces_open_from_the_menu_and_the_keyboard() {
    let mut h = window();
    assert_eq!(now(&h), Preset::Standard.workspace());
    click(&mut h, "Window");
    click(&mut h, "Workspace");
    click(&mut h, "Review");
    assert_eq!(now(&h), Preset::Review.workspace());
    for (key, preset) in [
        (Key::Num2, Preset::Animation),
        (Key::Num3, Preset::Text),
        (Key::Num1, Preset::Standard),
    ] {
        h.key_press_modifiers(Modifiers::COMMAND | Modifiers::ALT, key);
        h.run_steps(3);
        assert_eq!(now(&h), preset.workspace());
    }
}

#[test]
fn panels_are_hidden_and_shown_from_the_menu() {
    let mut h = window();
    toggle(&mut h, "Effect Controls");
    assert!(!now(&h).has(Panel::EffectControls));
    toggle(&mut h, "Effect Controls");
    assert!(now(&h).has(Panel::EffectControls));
    h.key_press_modifiers(Modifiers::COMMAND | Modifiers::ALT, Key::Num0);
    h.run_steps(3);
    assert_eq!(now(&h), Preset::Standard.workspace());
}

#[test]
fn a_saved_workspace_is_there_after_a_restart() {
    let mut h = window();
    h.state_mut().show_panel(Panel::Project, false);
    h.state_mut().run(crate::actions::Action::WorkspaceSave);
    h.run_steps(3);
    // The field has the focus: type and press Enter.
    h.event(Event::Text("Cutting".into()));
    h.run_steps(1);
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert!(!h.state().dialog.is_open());
    h.state_mut().show_panel(Panel::RenderQueue, false);
    let left = now(&h);

    let mut store = Store::default();
    eframe::App::save(h.state_mut(), &mut store);
    let s = Settings::load(&store).workspaces;
    assert_eq!(s.names().collect::<Vec<_>>(), ["Cutting"]);
    assert_eq!(s.open(), left, "as it was left");
    let mut saved = s.clone();
    let saved = saved.reset();
    assert!(!saved.has(Panel::Project) && saved.has(Panel::RenderQueue));
}

#[test]
fn a_window_without_docked_panels_still_draws() {
    let mut h = window();
    h.state_mut().dock = Workspace::default().to_dock();
    h.run_steps(3);
    toggle(&mut h, "Timeline");
    assert!(now(&h).has(Panel::Timeline));
}
