// SPDX-License-Identifier: GPL-3.0-only
//! Safety of work as the user meets it: a project never saved is offered at the next start,
//! a project open in another window opens as a copy, earlier versions come back, and the
//! window waits for a save.

use super::{Launch, MishApp};
use crate::actions::Action;
use crate::dialogs::{After, Dialog};
use crate::i18n::Lang;
use crate::session::{Access, Session};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use mish_core::Command;
use mish_project::store::Store;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

type Window = Harness<'static, MishApp>;

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("mish-safety-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("folder");
    d
}

fn access(dir: &Path) -> Access {
    Access {
        store: Some(Store::new(dir.join("data"))),
        held: None,
    }
}

fn window(dir: &Path, session: Option<Session>, in_use: Option<PathBuf>) -> Window {
    let store = access(dir).store;
    let mut h = Harness::builder()
        .with_size(egui::vec2(1440.0, 900.0))
        .build_eframe(|cc| {
            MishApp::new(
                cc,
                Launch {
                    session,
                    store,
                    in_use,
                    adapter: "test".into(),
                    lang: Some(Lang::En),
                    ..Launch::default()
                },
            )
        });
    // No first-run questions: other tests have those.
    if h.state().dialog == Dialog::Welcome {
        h.state_mut().dialog = Dialog::None;
    }
    wait(&mut h, |a| !a.jobs.busy());
    h
}

fn wait(h: &mut Window, done: impl Fn(&MishApp) -> bool) {
    let start = Instant::now();
    h.run_steps(2);
    while !done(h.state()) {
        assert!(start.elapsed() < Duration::from_secs(20), "takes too long");
        std::thread::sleep(Duration::from_millis(5));
        h.run_steps(1);
    }
    h.run_steps(3);
}

fn click(h: &mut Window, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(4);
}

fn add(s: &mut Session, name: &str) {
    let id = s.doc.project().peek_id();
    let cmd = Command::AddComp {
        id,
        name: name.into(),
        parent: None,
        settings: crate::dialogs::default_comp(),
    };
    s.apply_in(cmd, None);
    s.flush_journal();
}

fn comps(h: &Window) -> Vec<String> {
    let s = h.state().session.as_ref().expect("session");
    let items = &s.doc.project().items;
    items.values().map(|i| i.name.clone()).collect()
}

#[test]
fn a_project_never_saved_is_offered_at_the_next_start() {
    let dir = scratch("offer");
    for names in [&["Titles", "Intro"][..], &["Sketch"]] {
        let mut s = Session::untitled_in(access(&dir).store);
        names.iter().for_each(|n| add(&mut s, n));
    }
    let mut h = window(&dir, None, None);
    assert!(matches!(h.state().dialog, Dialog::Versions(_)));
    h.get_by_label("Projects That Were Never Saved");
    // Another window that starts meanwhile does not offer them again.
    let other = window(&dir, None, None);
    assert_eq!(other.state().dialog, Dialog::None);
    drop(other);
    // Deleting asks once more; the newest is on top.
    h.get_by_label("Sketch");
    h.get_all_by_label("Delete").next().expect("button").click();
    h.run_steps(4);
    assert_eq!(h.state().left_behind.len(), 2);
    click(&mut h, "Delete for good?");
    assert_eq!(h.state().left_behind.len(), 1);
    assert!(h.query_by_label("Sketch").is_none());
    h.get_by_label("Titles, Intro");
    // Later: it is in the File menu, and there at the next start.
    click(&mut h, "Later");
    assert_eq!(h.state().dialog, Dialog::None);
    assert!(h.state().enabled(Action::Versions));
    drop(h);
    let mut h = window(&dir, None, None);
    click(&mut h, "Open");
    assert_eq!(comps(&h), ["Titles", "Intro"]);
    assert!(h.state().is_dirty() && h.state().active_comp.is_some());
    assert_eq!(h.state().dialog, Dialog::None);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn a_project_open_in_another_window_opens_as_a_copy() {
    let dir = scratch("in-use");
    let file = dir.join("film.mish");
    let mut s = Session::untitled_in(access(&dir).store);
    add(&mut s, "Main");
    assert!(s.save_as_now(&file));
    let first = window(&dir, Some(s), None);
    // By a double click in the file manager, and from the window.
    let mut h = window(&dir, None, Some(file.clone()));
    h.get_by_label("film.mish is open in another window");
    click(&mut h, "Cancel");
    assert!(comps(&h).is_empty());
    h.state_mut().leave(After::Open(file.clone()));
    wait(&mut h, |a| !a.jobs.busy());
    assert_eq!(h.state().dialog, Dialog::InUse(file.clone()));
    click(&mut h, "Open a Copy");
    wait(&mut h, |a| !a.jobs.busy());
    assert_eq!(comps(&h), ["Main"]);
    let s = h.state().session.as_ref().expect("session");
    assert_eq!((s.path.clone(), s.title()), (None, "film (copy)".into()));
    drop(first);
    // The first window is closed: the project opens as itself.
    h.state_mut().leave(After::Open(file.clone()));
    wait(&mut h, |a| !a.jobs.busy());
    let s = h.state().session.as_ref().expect("session");
    assert_eq!(s.path.as_deref(), Some(&*file));
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn an_earlier_version_comes_back_as_a_copy() {
    let dir = scratch("earlier");
    let file = dir.join("film.mish");
    let mut s = Session::untitled_in(access(&dir).store);
    add(&mut s, "Good");
    assert!(s.save_as_now(&file));
    std::thread::sleep(Duration::from_millis(5));
    add(&mut s, "Mistake");
    assert!(s.save_as_now(&file));
    let mut h = window(&dir, Some(s), None);
    click(&mut h, "File");
    click(&mut h, "Recover an Earlier Version…");
    h.get_by_label("Earlier Versions");
    let buttons: Vec<_> = h.get_all_by_label("Open a Copy").collect();
    assert_eq!(buttons.len(), 2);
    buttons[1].click();
    drop(buttons);
    wait(&mut h, |a| {
        !a.jobs.busy() && a.session.as_ref().is_some_and(|s| s.path.is_none())
    });
    assert_eq!(comps(&h), ["Good"]);
    let there = mish_project::load(&file).expect("loads");
    assert_eq!(there.items.len(), 2, "the project is as it was");
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn leaving_waits_for_the_save_and_stays_if_it_fails() {
    let dir = scratch("waits");
    let file = dir.join("film.mish");
    let mut s = Session::untitled_in(access(&dir).store);
    add(&mut s, "Main");
    assert!(s.save_as_now(&file));
    add(&mut s, "More");
    let mut h = window(&dir, Some(s), None);
    // Saved from the question about unsaved changes.
    h.state_mut().leave(After::New);
    h.run_steps(3);
    // The title bar has a button of that name too; the question lies over it.
    let save = h.get_all_by_label("Save").last().expect("button");
    save.click();
    h.run_steps(4);
    wait(&mut h, |a| {
        a.session.as_ref().is_some_and(|s| s.path.is_none())
    });
    assert!(comps(&h).is_empty(), "a new project");
    assert_eq!(mish_project::load(&file).expect("loads").items.len(), 2);

    // A folder where the file should be: the save fails, and nothing is given up.
    h.state_mut().leave(After::Open(file.clone()));
    wait(&mut h, |a| !a.jobs.busy());
    let s = h.state_mut().session.as_mut().expect("session");
    add(s, "Unsaved");
    std::fs::remove_file(&file).expect("removed");
    std::fs::create_dir(&file).expect("folder");
    std::fs::write(file.join("x"), b"x").expect("written");
    assert!(h.state_mut().save());
    // Closing meanwhile waits too.
    h.state_mut().leave(After::Quit);
    wait(&mut h, |a| {
        !a.session.as_ref().is_some_and(Session::is_saving)
    });
    assert!(!h.state().allow_close && h.state().is_dirty());
    assert_eq!(comps(&h), ["Main", "More", "Unsaved"]);
    let _ = std::fs::remove_dir_all(dir);
}
