// SPDX-License-Identifier: GPL-3.0-only
//! Effects from the window: found, put on layers, dragged, changed, kept as presets.
//!
//! Needs a GPU, as the viewer does; without one it skips, unless MISH_REQUIRE_GPU=1.

use super::handle_tests::{BOX, Bench, COMP, OTHER, solid, the_box};
use super::viewer_tests::gpu;
use crate::actions::Action;
use crate::effects::browser::State;
use crate::i18n::{tr, trf};
use crate::panels::Panel;
use egui::{Key, Modifiers, Pos2, Vec2};
use egui_kittest::kittest::Queryable as _;
use mish_core::effect::Effect;
use mish_core::layer::Layer;
use mish_core::{Id, Value};
use mish_project::preset::Presets;

fn two() -> Vec<(Id, Layer)> {
    let other = solid("Other", [100, 100], [100.0, 100.0]);
    vec![(BOX, the_box()), (OTHER, other)]
}

impl Bench {
    fn effects(&self, layer: Id) -> Vec<Effect> {
        let s = self.h.state().session.as_ref().expect("open");
        let c = s.doc.project().comp(COMP).expect("there");
        c.layers[&layer].effects.iter().cloned().collect()
    }

    fn value(&self, layer: Id, effect: Id, name: &str) -> Value {
        let s = self.h.state().session.as_ref().expect("open");
        let l = &s.doc.project().comp(COMP).expect("there").layers[&layer];
        let p = l.props.get(&Effect::prop(effect, name)).expect("a value");
        p.value.clone()
    }

    fn keys(&mut self, m: Modifiers, key: Key) {
        self.h.key_press_modifiers(m, key);
        self.h.run_steps(3);
    }

    fn write(&mut self, text: &str) {
        self.h.event(egui::Event::Text(text.into()));
        self.h.run_steps(2);
    }

    /// The middle of the row in a list with this name.
    fn row(&self, role: egui::Role, name: &str) -> Pos2 {
        let all = self.h.query_all_by_role_and_label(role, name);
        let mut at = all.map(|n| n.rect().center());
        at.next().unwrap_or_else(|| panic!("no {name}"))
    }

    fn drop_effect(&mut self, to: Pos2) {
        // It may be below what the panel shows.
        let tint = self.h.get_by_role_and_label(egui::Role::ListItem, "Tint");
        tint.scroll_to_me();
        self.h.run_steps(20);
        let from = self.row(egui::Role::ListItem, "Tint");
        self.drag(from, to, Modifiers::NONE);
        self.h.run_steps(3);
    }
}

fn kinds(all: &[Effect]) -> Vec<&str> {
    all.iter().map(|e| e.kind.as_str()).collect()
}

#[test]
fn an_effect_is_found_and_applied_with_the_keyboard() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(two());
    b.select(&[BOX, OTHER]);
    b.keys(Modifiers::COMMAND | Modifiers::SHIFT, Key::F);
    b.write("tin");
    b.keys(Modifiers::NONE, Key::Enter);
    for layer in [BOX, OTHER] {
        assert_eq!(kinds(&b.effects(layer)), ["tint"]);
    }
    let ids = [BOX, OTHER].map(|l| b.effects(l)[0].id);
    assert_ne!(ids[0], ids[1]);
    // It is selected: the usual keys copy, switch the order and delete it.
    b.keys(Modifiers::COMMAND, Key::D);
    assert_eq!(b.effects(BOX).len(), 2);
    b.keys(Modifiers::ALT, Key::ArrowUp);
    assert_eq!(b.effects(BOX)[1].id, ids[0]);
    b.keys(Modifiers::NONE, Key::Delete);
    assert_eq!(b.effects(BOX).len(), 1);
    // One step each.
    for _ in 0..4 {
        b.keys(Modifiers::COMMAND, Key::Z);
    }
    assert!(b.effects(BOX).is_empty() && b.effects(OTHER).is_empty());
}

#[test]
fn the_layer_menu_has_all_effects() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(two());
    b.select(&[OTHER]);
    for name in ["Layer", "Effects", "Colour", "Tint"] {
        // Captions in the panels have the same names.
        let item = b.h.get_by_role_and_label(egui::Role::Button, name);
        let at = item.rect().center();
        b.click(at, Modifiers::NONE);
        b.h.run_steps(3);
    }
    assert_eq!(kinds(&b.effects(OTHER)), ["tint"]);
    assert!(b.effects(BOX).is_empty());
}

#[test]
fn an_effect_goes_where_it_is_dropped() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(two());
    b.show(Panel::Effects);
    // On the picture, though another layer is selected.
    b.select(&[BOX]);
    let at = b.screen(100.0, 100.0);
    b.drop_effect(at);
    assert_eq!(kinds(&b.effects(OTHER)), ["tint"]);
    assert!(b.effects(BOX).is_empty());
    assert_eq!(b.selected(), [OTHER]);
    // Beside the layers nothing happens.
    let nowhere = b.screen(600.0, 340.0);
    b.drop_effect(nowhere);
    assert_eq!((b.effects(OTHER).len(), b.effects(BOX).len()), (1, 0));
    // On a layer of the timeline.
    b.show(Panel::Effects);
    let row = b.row(egui::Role::Row, "Box");
    b.drop_effect(row);
    assert_eq!(b.effects(BOX).len(), 1);
    // Among the effects in their panel: above the first one.
    let first = b.effects(BOX)[0].id;
    let head = b.at("Show the properties of Tint");
    b.drop_effect(head - Vec2::new(0.0, 8.0));
    let now = b.effects(BOX);
    assert_eq!((now.len(), now[1].id), (2, first));
}

#[test]
fn effects_are_changed_in_their_panel() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(two());
    b.select(&[BOX]);
    let what = crate::effects::What::Effect("tint");
    b.h.state_mut().apply_effect(what, None);
    b.h.run_steps(3);
    let id = b.effects(BOX)[0].id;
    // The number, and back again.
    let field = b.h.get_by_role_and_label(egui::Role::Slider, "Amount");
    let field = field.rect().center();
    b.click(field, Modifiers::NONE);
    b.write("30");
    b.keys(Modifiers::NONE, Key::Enter);
    assert_eq!(b.value(BOX, id, "amount"), Value::Scalar(30.0));
    let reset = b.at("Reset: Tint");
    b.click(reset, Modifiers::NONE);
    assert_eq!(b.value(BOX, id, "amount"), Value::Scalar(100.0));
    // Off and on.
    for on in [false, true] {
        let eye = b.at("Effect is on: Tint");
        b.click(eye, Modifiers::NONE);
        assert_eq!(b.effects(BOX)[0].enabled, on);
    }
    // Closed, its parameters are gone.
    let chevron = b.at("Show the properties of Tint");
    b.click(chevron, Modifiers::NONE);
    assert!(b.h.query_by_label("Amount").is_none());
    b.click(chevron, Modifiers::NONE);
    // A second one is dragged above the first.
    b.h.state_mut().apply_effect(what, None);
    b.h.run_steps(3);
    let second = b.effects(BOX)[1].id;
    let mut heads: Vec<Pos2> =
        b.h.get_all_by_role_and_label(egui::Role::Row, "Tint")
            .map(|n| n.rect().center())
            .collect();
    heads.sort_by(|a, b| a.y.total_cmp(&b.y));
    b.drag(heads[1], heads[0] - Vec2::new(0.0, 8.0), Modifiers::NONE);
    b.h.run_steps(2);
    assert_eq!(b.effects(BOX)[0].id, second);
}

#[test]
fn presets_are_saved_applied_and_deleted() {
    let Some(_turn) = gpu() else {
        return;
    };
    let dir = std::env::temp_dir().join(format!("mish-app-presets-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut b = Bench::new(two());
    b.h.state_mut().browser = State::new(Some(Presets::new(dir.clone())));
    b.select(&[BOX]);
    assert!(!b.h.state().enabled(Action::SavePreset));
    let what = crate::effects::What::Effect("tint");
    b.h.state_mut().apply_effect(what, None);
    b.h.run_steps(2);
    let id = b.effects(BOX)[0].id;
    // An amount that begins to change at the current time.
    b.go_to(20);
    let watch = b.at("Animate Amount");
    b.click(watch, Modifiers::NONE);
    assert!(b.h.state().enabled(Action::SavePreset));
    b.h.state_mut().run(Action::SavePreset);
    b.h.run_steps(3);
    let field = b.at("Name");
    b.click(field, Modifiers::NONE);
    b.keys(Modifiers::COMMAND, Key::A);
    b.write("Night");
    b.keys(Modifiers::NONE, Key::Enter);
    assert!(!b.h.state().dialog.is_open());
    assert_eq!(b.h.state().browser.presets.len(), 1);

    // On another layer, at another time.
    b.go_to(30);
    b.select(&[OTHER]);
    b.show(Panel::Effects);
    b.h.get_by_role_and_label(egui::Role::ListItem, "Night")
        .focus();
    b.h.run_steps(2);
    b.keys(Modifiers::NONE, Key::Enter);
    assert_eq!(kinds(&b.effects(OTHER)), ["tint"]);
    let new = b.effects(OTHER)[0].id;
    let time = |b: &Bench, layer: Id, id: Id| {
        let s = b.h.state().session.as_ref().expect("open");
        let c = s.doc.project().comp(COMP).expect("there");
        let p = c.layers[&layer].props.get(&Effect::prop(id, "amount"));
        c.settings
            .frame_rate
            .time_to_frame(p.expect("there").keys[0].time)
    };
    assert_eq!((time(&b, BOX, id), time(&b, OTHER, new)), (20, 30));

    b.h.state_mut().delete_preset(0);
    b.h.run_steps(2);
    assert!(b.h.state().browser.presets.is_empty());
    assert!(
        b.h.query_by_role_and_label(egui::Role::ListItem, "Night")
            .is_none()
    );
    std::fs::remove_dir_all(&dir).expect("clean up");
}

/// A table is chosen in the panel, and a file that is none is marked.
#[test]
fn a_table_is_chosen_in_the_panel() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(two());
    b.select(&[BOX]);
    b.keys(Modifiers::COMMAND | Modifiers::SHIFT, Key::F);
    b.write("lut");
    b.keys(Modifiers::NONE, Key::Enter);
    let id = b.effects(BOX)[0].id;
    let none = format!("File: {}", tr("table-choose"));
    let looks = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples");
    let (good, bad) = (looks.join("luts/dusk.cube"), looks.join("effects.mish"));
    let choose = |b: &mut Bench, label: &str, path: &std::path::Path| {
        crate::files::CHOSEN.set(Some(path.to_owned()));
        let at = b.h.get_by_label(label).rect().center();
        b.click(at, Modifiers::NONE);
        b.h.run_steps(3);
        assert_eq!(
            b.value(BOX, id, "file"),
            Value::Text(path.to_string_lossy().into_owned())
        );
    };
    choose(&mut b, &none, &good);
    choose(&mut b, "File: dusk.cube", &bad);
    // It is read in the background.
    let said = trf("table-unreadable", &[("file", "effects.mish".into())]);
    let said = format!("File: {said}");
    for _ in 0..200 {
        if b.h.query_by_label(&said).is_some() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
        b.h.run_steps(1);
    }
    panic!("nothing is said about it");
}

/// A curve is bent in the window under its button, in one step that is undone.
#[test]
fn a_curve_is_bent_in_the_panel() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(two());
    b.select(&[BOX]);
    b.keys(Modifiers::COMMAND | Modifiers::SHIFT, Key::F);
    b.write("curv");
    b.keys(Modifiers::NONE, Key::Enter);
    let id = b.effects(BOX)[0].id;
    let before = b.value(BOX, id, "red");
    // Captions have the same name.
    let at = b.row(egui::Role::Button, tr("effect-curves-red"));
    b.click(at, Modifiers::NONE);
    b.h.run_steps(3);
    let graph = b.row(egui::Role::Button, tr("curve-add"));
    b.click(graph + Vec2::new(-40.0, -50.0), Modifiers::NONE);
    b.h.run_steps(3);
    let Value::Path(now) = b.value(BOX, id, "red") else {
        panic!("not a curve");
    };
    assert_eq!(now.vertices.len(), 3);
    b.keys(Modifiers::NONE, Key::Escape);
    b.keys(Modifiers::COMMAND, Key::Z);
    assert_eq!(b.value(BOX, id, "red"), before);
}
