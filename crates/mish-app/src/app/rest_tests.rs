// SPDX-License-Identifier: GPL-3.0-only
//! A window that nobody touches draws nothing.

use super::viewer_tests::{gpu, wait};
use super::{Launch, MishApp};
use crate::dialogs::Dialog;
use crate::i18n::Lang;
use crate::session::Session;
use crate::settings_window::{Page, State};
use egui::{ViewportCommand, vec2};
use egui_kittest::Harness;
use std::time::Duration;

type Window = Harness<'static, MishApp>;

fn opened(file: Option<&str>, draw: bool) -> Window {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/");
    let session = file.map(|f| {
        // A copy: what a test changes would go into a journal next to the example.
        let name = format!("{f}.mish");
        let path = std::path::PathBuf::from(format!("{dir}{name}"));
        Session::copy(&path, &path, name, None).expect("the example")
    });
    let b = Harness::builder()
        .with_size(vec2(1440.0, 900.0))
        .with_max_steps(20);
    let b = if draw { b.wgpu() } else { b };
    b.build_eframe(|cc| {
        let launch = Launch {
            session,
            adapter: "test".into(),
            lang: Some(Lang::En),
            ..Launch::default()
        };
        MishApp::new(cc, launch)
    })
}

/// The frames the window still asks for by itself. Without an end it is a hundred and more.
fn settle(h: &mut Window, what: &str) {
    if let Err(e) = h.try_run() {
        panic!("{what}: {e}");
    }
}

#[test]
fn a_window_that_is_left_alone_comes_to_rest() {
    for file in [None, Some("effects"), Some("text"), Some("shapes")] {
        let mut h = opened(file, false);
        settle(&mut h, file.unwrap_or("no project"));
    }
    let mut h = opened(Some("effects"), false);
    for dialog in [
        Dialog::Settings(State::at(Page::Look)),
        Dialog::Shortcuts(Default::default()),
        Dialog::Palette(Default::default()),
    ] {
        let name = format!("{dialog:?}");
        h.state_mut().dialog = dialog;
        settle(&mut h, &name);
    }
}

/// With the composition drawn, and the frames kept.
#[test]
fn it_rests_once_the_composition_is_drawn() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut h = opened(Some("effects"), true);
    let limit = Duration::from_secs(20);
    let done = |a: &MishApp| {
        let v = a.viewer.as_ref().expect("a viewer");
        v.shown().is_some() && !v.working()
    };
    assert!(wait(&mut h, limit, done), "drawn");
    // What was drawn is still on its way to memory.
    for _ in 0..40 {
        std::thread::sleep(Duration::from_millis(10));
        h.step();
    }
    settle(&mut h, "effects");
}

fn titles(h: &Window) -> Vec<String> {
    let all = h.output().viewport_output.values();
    let title = |c: &ViewportCommand| match c {
        ViewportCommand::Title(t) => Some(t.clone()),
        _ => None,
    };
    all.flat_map(|v| v.commands.iter().filter_map(title))
        .collect()
}

#[test]
fn the_title_is_sent_when_it_changes() {
    let mut h = opened(Some("effects"), false);
    h.run_steps(3);
    assert_eq!(titles(&h), [""; 0], "it was sent with the first frame");
    let s = h.state_mut().session.as_mut().expect("open");
    let comp = s.doc.project().comps().next().expect("a composition").0;
    let name = "Another name".into();
    s.apply_in(mish_core::Command::RenameItem { id: comp, name }, None);
    h.step();
    let now = titles(&h);
    assert!(
        now.len() == 1 && now[0].starts_with("effects.mish •"),
        "{now:?}"
    );
    h.step();
    assert_eq!(titles(&h), [""; 0]);
}
