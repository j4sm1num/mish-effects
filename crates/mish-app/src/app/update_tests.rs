// SPDX-License-Identifier: GPL-3.0-only
//! The check for updates as the user meets it: the first-run question, the note in the
//! status bar, the window with the changes. The answers come from a server in the test.

use super::{Launch, MishApp};
use crate::dialogs::Dialog;
use crate::i18n::Lang;
use crate::session::Session;
use crate::updates::tests::server;
use crate::updates::{Mode, PAGE, State};
use egui::accesskit::Role;
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT, Queryable};
use std::time::{Duration, Instant};

const NEW: &str = r###"[{"tag_name":"v7.1.0","html_url":"https://github.com/j4sm1num/mish-effects/releases/tag/v7.1.0",
    "body":"## Timeline\r\n- Layers can be grouped\r\n- Long names of layers, compositions and footage are cut in the middle, so that their numbers at the end stay readable in narrow columns"},
    {"tag_name":"v7.0.0","body":"First public version."}]"###;

fn window(url: String) -> Harness<'static, MishApp> {
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| {
            let mut app = MishApp::new(
                cc,
                Launch {
                    session: Some(Session::untitled()),
                    adapter: "test".into(),
                    lang: Some(Lang::En),
                    ..Launch::default()
                },
            );
            app.updates.use_server(url);
            app
        });
    h.run_steps(3);
    h
}

fn click(h: &mut Harness<'_, MishApp>, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(4);
}

fn wait(h: &mut Harness<'_, MishApp>) {
    let start = Instant::now();
    while *h.state().updates.state() == State::Checking {
        assert!(start.elapsed() < Duration::from_secs(20), "no answer");
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
    }
    h.run_steps(3);
}

#[test]
fn the_first_run_asks_and_the_status_bar_tells() {
    let mut h = window(server("200 OK", NEW));
    h.state_mut().settings.welcomed = false;
    h.state_mut().settings.updates = None;
    h.state_mut().dialog = Dialog::Welcome;
    h.run_steps(3);
    // No answer is chosen beforehand, and nothing is asked over the network before it.
    let start = h.get_by_role_and_label(Role::Button, "Start");
    assert!(start.accesskit_node().is_disabled());
    click(&mut h, "Start");
    assert_eq!(h.state().dialog, Dialog::Welcome);
    assert_eq!(*h.state().updates.state(), State::Unknown);
    click(&mut h, "When the program starts");
    assert_eq!(*h.state().updates.state(), State::Unknown);
    click(&mut h, "Start");
    assert!(h.state().settings.answered());
    assert_eq!(h.state().settings.updates, Some(Mode::AtStart));
    wait(&mut h);
    // Work is not interrupted: a line in the status bar, the window on request.
    assert_eq!(h.state().dialog, Dialog::None);
    click(&mut h, "Version 7.1.0 is available");
    assert_eq!(h.state().dialog, Dialog::Update);
    h.get_by_label("Layers can be grouped");
    h.get_by_label("First public version.");
    h.get_by_label("Open download page").click();
    let mut opened = None;
    for _ in 0..4 {
        h.step();
        for c in &h.output().platform_output.commands {
            if let egui::OutputCommand::OpenUrl(u) = c {
                opened = Some(u.url.clone());
            }
        }
    }
    assert_eq!(opened, Some(format!("{PAGE}/tag/v7.1.0")));
    assert_eq!(h.state().dialog, Dialog::None);
}

#[test]
fn choosing_by_hand_asks_nothing() {
    let mut h = window(server("200 OK", NEW));
    h.state_mut().settings.updates = None;
    h.state_mut().dialog = Dialog::Welcome;
    h.run_steps(3);
    click(&mut h, "Only when I ask");
    click(&mut h, "Start");
    assert_eq!(h.state().dialog, Dialog::None);
    assert_eq!(*h.state().updates.state(), State::Unknown);
    // The settings have the same choice and a button for now.
    h.state_mut().dialog = Dialog::Settings(Default::default());
    h.run_steps(3);
    // The last of the settings: it may be below what fits into the window.
    h.get_by_label("Check now").scroll_to_me();
    h.run_steps(30);
    click(&mut h, "Check now");
    assert_eq!(h.state().dialog, Dialog::Update);
    wait(&mut h);
    h.get_by_label("Open download page");
}

#[test]
fn the_menu_says_when_nothing_is_new_and_when_it_failed() {
    let mut h = window(server("200 OK", "[]"));
    click(&mut h, "Help");
    click(&mut h, "Check for Updates…");
    wait(&mut h);
    h.get_by_label("You have the newest version");
    click(&mut h, "Close");
    // Asked too often; then the next try gets through.
    h.state_mut()
        .updates
        .use_server(server("429 Slow down", ""));
    h.state_mut().run(crate::actions::Action::CheckUpdates);
    wait(&mut h);
    h.get_by_label("GitHub asks to wait. Try again in an hour.");
    h.state_mut().updates.use_server(server("200 OK", NEW));
    click(&mut h, "Try again");
    wait(&mut h);
    h.get_by_label("Open download page");
}
