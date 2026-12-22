// SPDX-License-Identifier: GPL-3.0-only
//! Footage in the window: its settings, another file for it, files that moved, proxies, and
//! collecting the project.

use super::arrange_tests::{Window, press, window};
use crate::actions::Action;
use crate::dialogs::Dialog;
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use mish_core::project::{AlphaMode, FieldMode, Footage, FootageMeta, ItemKind};
use mish_core::{Command, FrameRate, Id, Time};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

const CMD: Modifiers = Modifiers::COMMAND;

fn add(h: &mut Window, name: &str, footage: Footage) -> Id {
    let s = h.state_mut().session.as_mut().expect("session");
    let id = s.doc.project().peek_id();
    let c = Command::AddFootage {
        id,
        name: name.into(),
        parent: None,
        footage,
    };
    assert!(s.apply_in(c, None));
    h.run_steps(2);
    id
}

fn movie(path: &Path) -> Footage {
    let mut f = Footage::file(path.to_string_lossy());
    f.meta = Some(FootageMeta {
        width: 640,
        height: 360,
        frame_rate: FrameRate::FPS_30,
        duration: Time::from_seconds(2),
        frames: 60,
        has_video: true,
        has_audio: false,
        still: false,
    });
    f
}

fn footage(h: &Window, id: Id) -> Footage {
    let p = h.state().session.as_ref().expect("session").doc.project();
    match &p.items[&id].kind {
        ItemKind::Footage(f) => f.clone(),
        k => panic!("{k:?}"),
    }
}

fn choose(h: &mut Window, ids: &[Id]) {
    h.state_mut().project.choose(ids.iter().copied());
    h.run_steps(2);
}

fn run(h: &mut Window, a: Action) {
    h.state_mut().run(a);
    h.run_steps(3);
}

/// Until the background work is over.
fn settle(h: &mut Window) {
    let start = Instant::now();
    while h.state().jobs.busy() && start.elapsed() < Duration::from_secs(30) {
        std::thread::sleep(Duration::from_millis(10));
        h.run_steps(1);
    }
    h.run_steps(2);
}

/// Until the look at the disk has found this many items without their files.
fn gone(h: &mut Window, n: usize) {
    let start = Instant::now();
    loop {
        h.run_steps(1);
        let st = h.state();
        let p = st.session.as_ref().expect("session").doc.project();
        if st.gone.count(p) == n {
            break;
        }
        assert!(start.elapsed() < Duration::from_secs(30), "not {n}");
        std::thread::sleep(Duration::from_millis(10));
    }
    h.run_steps(2);
}

fn folder(name: &str) -> PathBuf {
    let name = format!("mish-footage-{name}-{}", std::process::id());
    let dir = std::env::temp_dir().join(name);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    dir
}

#[test]
fn the_settings_change_what_was_touched_in_all_chosen_footage() {
    let mut h = window();
    let one = add(&mut h, "one.mov", movie(Path::new("/nowhere/one.mov")));
    let mut other = movie(Path::new("/nowhere/two.mov"));
    other.loops = 3;
    let two = add(&mut h, "two.mov", other.clone());
    choose(&mut h, &[one, two]);
    press(&mut h, CMD, Key::J);
    assert!(matches!(h.state().dialog, Dialog::Footage(_)));
    h.get_by_label("Premultiplied").click();
    h.run_steps(2);
    h.get_by_label("Lower field first").click();
    h.run_steps(2);
    h.get_by_label("OK").click();
    h.run_steps(3);
    assert!(!h.state().dialog.is_open());
    let want = |f: &Footage| Footage {
        alpha: AlphaMode::Premultiplied,
        fields: FieldMode::LowerFirst,
        ..f.clone()
    };
    let first = movie(Path::new("/nowhere/one.mov"));
    assert_eq!(footage(&h, one), want(&first));
    assert_eq!(footage(&h, two), want(&other), "its repeats stay");
    press(&mut h, CMD, Key::Z);
    assert_eq!((footage(&h, one), footage(&h, two)), (first, other));

    // Cancelled: nothing.
    press(&mut h, CMD, Key::J);
    h.get_by_label("Ignore").click();
    h.run_steps(2);
    h.get_by_label("Cancel").click();
    h.run_steps(3);
    assert_eq!(footage(&h, one).alpha, AlphaMode::Straight);
}

#[test]
fn a_composition_is_as_long_as_the_footage_is_set_to_play() {
    let mut h = window();
    let mut f = movie(Path::new("/nowhere/slow.mov"));
    f.frame_rate = FrameRate::new(15, 1).ok();
    f.loops = 2;
    let id = add(&mut h, "slow.mov", f);
    h.state_mut().comp_from_footage(id);
    h.run_steps(2);
    let st = h.state();
    let p = st.session.as_ref().expect("session").doc.project();
    let c = p.comp(st.active_comp.expect("open")).expect("comp");
    // 60 frames at 15 a second, twice.
    assert_eq!(c.settings.duration, Time::from_seconds(8));
    let l = c.layers.values().next().expect("layer");
    assert_eq!(l.out_point, Time::from_seconds(8));
}

#[test]
fn proxies_are_switched_together() {
    let mut h = window();
    let mut f = movie(Path::new("/nowhere/a.mov"));
    let plain = add(&mut h, "plain.mov", f.clone());
    choose(&mut h, &[plain]);
    assert!(!h.state().can_footage(Action::UseProxy), "it has none");
    f.proxy = Some("/nowhere/small.mov".into());
    let a = add(&mut h, "a.mov", f.clone());
    f.use_proxy = true;
    let b = add(&mut h, "b.mov", f);
    choose(&mut h, &[plain, a, b]);
    let on = |h: &Window| [plain, a, b].map(|i| footage(h, i).use_proxy);
    run(&mut h, Action::UseProxy);
    assert_eq!(on(&h), [false, true, true]);
    run(&mut h, Action::UseProxy);
    assert_eq!(on(&h), [false, false, false]);
}

#[test]
fn moved_files_are_noticed_and_found() {
    let dir = folder("moved");
    let new = dir.join("new/day");
    std::fs::create_dir_all(&new).expect("dir");
    std::fs::write(new.join("a.mov"), b"a").expect("write");
    let mut h = window();
    let a = add(&mut h, "a.mov", movie(&dir.join("old/day/a.mov")));
    let lost = dir.join("old/day/lost.mov");
    let b = add(&mut h, "lost.mov", movie(&lost));
    gone(&mut h, 2);
    h.get_by_label("2 files are missing");
    assert!(h.state().can_footage(Action::FindMissing));
    h.state_mut().find_missing(dir.join("new"));
    settle(&mut h);
    let notice = h.state().notice.clone();
    assert_eq!(notice.as_deref(), Some("Found 1 of 2 missing files"));
    assert!(Path::new(&footage(&h, a).path).is_file());
    assert_eq!(footage(&h, b).path, lost.to_string_lossy());
    gone(&mut h, 1);
    h.get_by_label("1 file is missing");
    // It comes back by itself: seen when the user returns to the window.
    std::fs::create_dir_all(dir.join("old/day")).expect("dir");
    std::fs::write(&lost, b"b").expect("write");
    h.event(egui::Event::WindowFocused(true));
    gone(&mut h, 0);
    assert!(!h.state().can_footage(Action::FindMissing));
    std::fs::remove_dir_all(&dir).expect("remove");
}

#[test]
fn a_file_is_replaced_and_the_layers_stay() {
    if mish_media::client::HelperCommand::locate().is_err() {
        assert_ne!(std::env::var("MISH_REQUIRE_FFMPEG").as_deref(), Ok("1"));
        return;
    }
    let dir = folder("replaced");
    let picture = image::RgbaImage::from_pixel(32, 16, image::Rgba([200, 40, 40, 255]));
    picture.save(dir.join("new.png")).expect("write");
    for n in 1..=4 {
        let file = dir.join(format!("s_{n:02}.png"));
        picture.save(file).expect("write");
    }
    let mut h = window();
    let mut old = movie(Path::new("/nowhere/old.mov"));
    old.alpha = AlphaMode::Ignore;
    old.proxy = Some("/nowhere/small.mov".into());
    old.use_proxy = true;
    let id = add(&mut h, "old.mov", old.clone());
    let named = add(&mut h, "Sky", old.clone());
    let name = |h: &Window, id: Id| {
        let p = h.state().session.as_ref().expect("session").doc.project();
        p.items[&id].name.clone()
    };
    h.state_mut().replace_file(id, dir.join("new.png"));
    settle(&mut h);
    let f = footage(&h, id);
    assert!(f.path.ends_with("new.png"), "{}", f.path);
    assert_eq!(
        f.meta.as_ref().map(|m| (m.width, m.still)),
        Some((32, true))
    );
    assert_eq!(
        (f.alpha, f.proxy, f.use_proxy),
        (AlphaMode::Ignore, None, false)
    );
    assert_eq!(name(&h, id), "new.png");
    press(&mut h, CMD, Key::Z);
    assert_eq!((footage(&h, id), name(&h, id)), (old, "old.mov".into()));

    // One frame of a sequence is asked about, as in importing.
    h.state_mut().replace_file(named, dir.join("s_02.png"));
    settle(&mut h);
    assert!(matches!(h.state().dialog, Dialog::Sequences(_)));
    h.get_by_label("Import as Sequence").click();
    h.run_steps(2);
    settle(&mut h);
    assert_eq!(footage(&h, named).sequence, Some([1, 4]));
    assert_eq!(name(&h, named), "Sky", "a name given by hand stays");

    // A file that cannot be read changes nothing.
    std::fs::write(dir.join("bad.mov"), b"no movie").expect("write");
    h.state_mut().replace_file(named, dir.join("bad.mov"));
    settle(&mut h);
    assert_eq!(footage(&h, named).sequence, Some([1, 4]));
    let notice = h.state().notice.clone().unwrap_or_default();
    assert!(notice.contains("bad.mov"), "{notice}");
    std::fs::remove_dir_all(&dir).expect("remove");
}

#[test]
fn the_project_is_collected_and_stays_as_it_is() {
    let dir = folder("collected");
    std::fs::write(dir.join("a.mov"), b"movie").expect("write");
    let mut h = window();
    let a = add(&mut h, "a.mov", movie(&dir.join("a.mov")));
    add(&mut h, "lost.mov", movie(&dir.join("lost.mov")));
    let before = footage(&h, a);
    h.state_mut().collect_into(dir.clone());
    settle(&mut h);
    let copy = dir.join("Untitled").join("Untitled.mish");
    let notice = h.state().notice.clone().unwrap_or_default();
    assert!(notice.starts_with("Copied 1 file, 0.0 MB: "), "{notice}");
    assert!(notice.ends_with("1 file was not found"), "{notice}");
    assert!(copy.is_file());
    assert_eq!(footage(&h, a), before);
    std::fs::remove_dir_all(&dir).expect("remove");
}

#[test]
fn the_menu_of_an_item_opens_its_settings() {
    let mut h = window();
    let mut f = movie(Path::new("/nowhere/a.mov"));
    f.proxy = Some("/nowhere/small.mov".into());
    f.use_proxy = true;
    let id = add(&mut h, "a.mov", f);
    h.get_by_role_and_label(egui::Role::ListItem, "a.mov")
        .click_secondary();
    h.run_steps(4);
    h.get_by_label("Use Original").click();
    h.run_steps(4);
    assert!(!footage(&h, id).use_proxy);
    h.get_by_role_and_label(egui::Role::ListItem, "a.mov")
        .click_secondary();
    h.run_steps(4);
    h.get_by_label("Footage Settings…").click();
    h.run_steps(4);
    assert!(matches!(h.state().dialog, Dialog::Footage(_)));
    h.get_by_label("Remove").click();
    h.run_steps(2);
    h.get_by_label("OK").click();
    h.run_steps(3);
    assert_eq!(footage(&h, id).proxy, None);
}

/// The line about missing files can come up at any moment, also between a press of the
/// mouse and its release.
#[test]
fn the_list_stays_in_place_when_files_are_missed() {
    let mut h = window();
    let place = |h: &Window| {
        let row = h.get_by_role_and_label(egui::Role::ListItem, "Main");
        row.rect()
    };
    let before = place(&h);
    add(&mut h, "z.mov", movie(Path::new("/nowhere/z.mov")));
    gone(&mut h, 1);
    let line = h.get_by_label("1 file is missing").rect();
    assert_eq!(place(&h), before);
    assert!(line.top() > before.bottom());
}
