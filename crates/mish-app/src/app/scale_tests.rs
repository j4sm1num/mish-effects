// SPDX-License-Identifier: GPL-3.0-only
//! The window at every interface scale, and what it is written with.

use super::workspace_tests::Store;
use super::{Launch, MishApp};
use crate::actions::Action;
use crate::dialogs::Dialog;
use crate::i18n::Lang;
use crate::scale::ROOM;
use crate::session::Session;
use crate::settings::Settings;
use crate::settings_window::{Page, State};
use egui::accesskit::Role;
use egui::{Vec2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{self, Queryable};

type Window = Harness<'static, MishApp>;

fn opened(size: Vec2, lang: Lang, draw: bool) -> Window {
    let b = Harness::builder().with_size(size);
    let b = if draw { b.wgpu() } else { b };
    b.build_eframe(|cc| {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/layers.mish");
        let session = Session::open_saved(file.as_ref(), &Default::default());
        MishApp::new(
            cc,
            Launch {
                session: Some(session.expect("the example")),
                adapter: "test".into(),
                lang: Some(lang),
                ..Launch::default()
            },
        )
    })
}

/// A window keeps its size on the screen when the scale changes, as the system's windows do:
/// then it has room for fewer points.
fn steps(h: &mut Window, size: Vec2, n: usize) {
    for _ in 0..n {
        h.set_size(size / h.ctx.zoom_factor());
        h.run_steps(1);
    }
}

fn zoom(h: &Window) -> i64 {
    crate::scale::percent(h.ctx.zoom_factor())
}

#[test]
fn a_scale_is_drawn_as_far_as_there_is_room() {
    let size = vec2(1440.0, 900.0);
    let mut h = opened(size, Lang::En, false);
    for (chosen, drawn) in [(1.5, 150), (3.0, 180), (2.0, 180), (1.0, 100), (3.0, 180)] {
        h.state_mut().settings.scale = chosen;
        steps(&mut h, size, 4);
        assert_eq!(zoom(&h), drawn, "{chosen}");
        let points = h.ctx.content_rect().size();
        assert!(
            points.x >= ROOM.x - 1.0 && points.y >= ROOM.y - 1.0,
            "{points}"
        );
    }
    // The choice stays, and is drawn in full once the window is large enough.
    let large = vec2(3840.0, 2160.0);
    steps(&mut h, large, 4);
    assert_eq!(zoom(&h), 300);
    let small = vec2(800.0, 500.0);
    steps(&mut h, small, 4);
    assert_eq!(zoom(&h), 100);
    assert_eq!(h.state().settings.scale, 3.0);
    // It stays where it is while nothing changes.
    for _ in 0..20 {
        steps(&mut h, small, 1);
        assert_eq!(zoom(&h), 100);
    }
}

#[test]
fn the_slider_waits_until_it_is_let_go() {
    let size = vec2(1440.0, 900.0);
    let mut h = opened(size, Lang::En, false);
    h.state_mut().dialog = Dialog::Settings(State::at(Page::Size));
    steps(&mut h, size, 10);
    let slider = h
        .get_by_role_and_label(Role::Slider, "Interface scale")
        .rect();
    // The knob is at the left end.
    let from = slider.left_center() + vec2(6.0, 0.0);
    h.drag_at(from);
    steps(&mut h, size, 2);
    for x in [40.0, 120.0, 200.0] {
        h.hover_at(from + vec2(x, 0.0));
        steps(&mut h, size, 2);
        assert_eq!(zoom(&h), 100, "the window changes under the pointer");
        assert_eq!(h.state().settings.scale, 1.0);
    }
    h.drop_at(from + vec2(200.0, 0.0));
    steps(&mut h, size, 4);
    let chosen = h.state().settings.scale;
    assert!((1.4..=1.8).contains(&chosen), "{chosen}");
    assert_eq!(zoom(&h), crate::scale::percent(chosen));
    // Everything of the window is still on the screen.
    let close = h.get_by_role_and_label(Role::Button, "Close").rect();
    assert!(h.ctx.content_rect().contains_rect(close), "{close}");
    h.get_by_label("Restore the usual size and fonts")
        .scroll_to_me();
    steps(&mut h, size, 20);
    h.get_by_label("Restore the usual size and fonts").click();
    steps(&mut h, size, 4);
    assert_eq!(zoom(&h), 100);
}

#[test]
fn the_keys_change_the_scale_whatever_is_open() {
    let size = vec2(1440.0, 900.0);
    let mut h = opened(size, Lang::En, false);
    let press = |h: &mut Window, key| {
        let keys = egui::Modifiers::COMMAND | egui::Modifiers::SHIFT;
        h.key_press_modifiers(keys, key);
        steps(h, size, 4);
        zoom(h)
    };
    assert_eq!(press(&mut h, egui::Key::Equals), 110);
    h.state_mut().run(Action::Settings);
    assert_eq!(press(&mut h, egui::Key::Equals), 125);
    for want in [150, 175, 180, 180] {
        assert_eq!(press(&mut h, egui::Key::Equals), want);
    }
    let told = h.state().notice.clone().expect("why it stays");
    assert!(told.contains("180"), "{told}");
    assert_eq!(press(&mut h, egui::Key::Minus), 175);
    assert_eq!(press(&mut h, egui::Key::Num0), 100);
}

/// What the next start needs to open the window as large as it was.
#[test]
fn the_scale_that_is_drawn_is_kept_with_the_window() {
    let size = vec2(1440.0, 900.0);
    let mut h = opened(size, Lang::En, false);
    h.state_mut().settings.scale = 2.5;
    steps(&mut h, size, 4);
    let mut store = Store::default();
    eframe::App::save(h.state_mut(), &mut store);
    let s = Settings::load(&store);
    assert_eq!((s.scale, s.drawn_scale), (2.5, 1.8));
    let last = s.last_project.expect("the open project");
    assert!(last.ends_with("layers.mish"), "{last}");
}

/// The width of a text in the interface font.
fn wide(h: &Window) -> f32 {
    let font = egui::FontId::proportional(13.0);
    h.ctx.fonts_mut(|f| {
        f.layout_no_wrap("Wide text".into(), font, egui::Color32::WHITE)
            .size()
            .x
    })
}

#[test]
fn text_gets_larger_and_another_font() {
    let size = vec2(1440.0, 900.0);
    let mut h = opened(size, Lang::En, false);
    steps(&mut h, size, 3);
    let usual = wide(&h);
    h.state_mut().settings.letters.size = 1.3;
    steps(&mut h, size, 3);
    let ratio = wide(&h) / usual;
    assert!((1.25..1.35).contains(&ratio), "{ratio}");
    assert_eq!(zoom(&h), 100);
    h.state_mut().settings.letters.size = 1.0;
    // The one family besides the interface's own that is on every computer.
    h.state_mut().settings.letters.font = Some("IBM Plex Mono".into());
    steps(&mut h, size, 3);
    assert!((wide(&h) / usual - 1.0).abs() > 0.03, "the same letters");
    // A font that is not here changes nothing.
    h.state_mut().settings.letters.font = Some("No Such Font".into());
    steps(&mut h, size, 3);
    assert!((wide(&h) - usual).abs() < 0.01);
}

#[test]
fn a_font_for_the_interface_is_chosen_in_the_list() {
    let size = vec2(1440.0, 900.0);
    let mut h = opened(size, Lang::En, false);
    h.state_mut().dialog = Dialog::Settings(State::at(Page::Size));
    let begun = std::time::Instant::now();
    let label = "Interface font";
    loop {
        steps(&mut h, size, 5);
        let list = h.query_by_role_and_label(Role::ComboBox, label);
        if list.is_some_and(|l| !kittest::NodeT::accesskit_node(&l).is_disabled()) {
            break;
        }
        assert!(begun.elapsed().as_secs() < 60, "the fonts were not found");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    h.get_by_role_and_label(Role::ComboBox, label).click();
    steps(&mut h, size, 4);
    h.get_by_label("Find a font").type_text("plex mono");
    steps(&mut h, size, 6);
    // Written in its own letters.
    assert!(crate::specimens::count(&h.ctx)[0] > 0);
    h.get_by_role_and_label(Role::Button, "IBM Plex Mono")
        .click();
    steps(&mut h, size, 4);
    let now = &h.state().settings.letters;
    assert_eq!(now.font.as_deref(), Some("IBM Plex Mono"));
    assert_eq!(now.numbers, None);
}

#[test]
#[ignore = "writes pictures to look at, into the folder MISH_LOOK"]
fn pictures_of_the_window_at_every_scale() {
    let dir = std::path::PathBuf::from(std::env::var_os("MISH_LOOK").expect("a folder"));
    let size = vec2(1440.0, 900.0);
    let save = |h: &mut Window, name: &str| {
        let img = h.render().expect("a picture");
        img.save(dir.join(format!("{name}.png"))).expect("written");
    };
    for scale in [1.0, 1.5, 3.0] {
        let mut h = opened(size, Lang::Ru, true);
        h.state_mut().settings.scale = scale;
        steps(&mut h, size, 40);
        save(&mut h, &format!("window-{}", scale * 100.0));
        h.state_mut().dialog = Dialog::Settings(State::at(Page::Size));
        steps(&mut h, size, 40);
        save(&mut h, &format!("size-{}", scale * 100.0));
    }
    let mut h = opened(size, Lang::Ru, true);
    for page in Page::ALL {
        h.state_mut().dialog = Dialog::Settings(State::at(page));
        steps(&mut h, size, 30);
        save(&mut h, &format!("page-{page:?}"));
    }
    h.state_mut().dialog = Dialog::Settings(State::at(Page::Size));
    steps(&mut h, size, 5);
    std::thread::sleep(std::time::Duration::from_secs(3));
    steps(&mut h, size, 5);
    h.get_by_role_and_label(Role::ComboBox, "Шрифт интерфейса")
        .click();
    steps(&mut h, size, 60);
    save(&mut h, "fonts");
    h.state_mut().dialog = Dialog::None;
    h.state_mut().settings.letters.size = 1.3;
    steps(&mut h, size, 30);
    save(&mut h, "larger");
    h.state_mut().settings.letters.size = 1.0;
    h.state_mut().settings.letters.font = Some("Georgia".into());
    h.state_mut().settings.letters.numbers = Some("Menlo".into());
    steps(&mut h, size, 30);
    save(&mut h, "georgia");
}
