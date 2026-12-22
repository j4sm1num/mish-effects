// SPDX-License-Identifier: GPL-3.0-only
//! The Project panel driven with the mouse and the keys: folders, names, search, deleting,
//! and importing folders and image sequences.

use super::arrange_tests::{A, COMP, Window, comp, press, select, stack, window};
use crate::actions::Action;
use crate::dialogs::Dialog;
use crate::project_panel::{deletion, moves};
use egui::{Event, Key, Modifiers, PointerButton, Pos2};
use egui_kittest::kittest::Queryable;
use mish_core::layer::{Layer, LayerKind, Switch};
use mish_core::project::{Footage, ItemKind};
use mish_core::{Command, FrameRate, Id, LayerRef, Project, Time};
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::time::{Duration, Instant};

const CMD: Modifiers = Modifiers::COMMAND;

fn project(h: &Window) -> &Project {
    h.state().session.as_ref().expect("session").doc.project()
}

fn apply(h: &mut Window, c: Command) {
    let s = h.state_mut().session.as_mut().expect("session");
    assert!(s.apply_in(c, None));
    h.run_steps(2);
}

fn add_footage(h: &mut Window, name: &str, parent: Option<Id>) -> Id {
    let id = project(h).peek_id();
    let add = Command::AddFootage {
        id,
        name: name.into(),
        parent,
        footage: Footage::file(format!("/nowhere/{name}")),
    };
    apply(h, add);
    id
}

fn add_folder(h: &mut Window, name: &str, parent: Option<Id>) -> Id {
    let id = project(h).peek_id();
    let name = name.into();
    apply(h, Command::AddFolder { id, name, parent });
    id
}

/// The tree as text: folders end with a slash, the selected items are in brackets.
fn tree(h: &Window) -> String {
    let (p, st) = (project(h), &h.state().project);
    let rows = st.rows(p).into_iter().map(|r| {
        let it = &p.items[&r.item];
        let slash = if r.fold.is_some() { "/" } else { "" };
        let name = format!("{}{}{slash}", ">".repeat(r.depth), it.name);
        if st.selected.contains(&r.item) {
            format!("[{name}]")
        } else {
            name
        }
    });
    rows.collect::<Vec<_>>().join(" ")
}

/// Where the row of an item is: its name is also in the tab of the panel, so by role.
fn place(h: &Window, name: &str) -> Pos2 {
    h.get_by_role_and_label(egui::Role::ListItem, name)
        .rect()
        .center()
}

fn button(h: &mut Window, at: Pos2, pressed: bool, modifiers: Modifiers) {
    h.event(Event::PointerMoved(at));
    h.event(Event::PointerButton {
        pos: at,
        button: PointerButton::Primary,
        pressed,
        modifiers,
    });
    h.run_steps(1);
}

fn click(h: &mut Window, name: &str, m: Modifiers) {
    let at = place(h, name);
    h.event(Event::ModifiersChanged(m));
    button(h, at, true, m);
    button(h, at, false, m);
    h.event(Event::ModifiersChanged(Modifiers::NONE));
    // Longer than a double click.
    h.run_steps(30);
}

fn drag(h: &mut Window, from: &str, to: Pos2) {
    let at = place(h, from);
    button(h, at, true, Modifiers::NONE);
    for t in [0.3, 0.7, 1.0] {
        h.event(Event::PointerMoved(at + (to - at) * t));
        h.run_steps(1);
    }
    button(h, to, false, Modifiers::NONE);
    h.run_steps(3);
}

#[test]
fn a_new_folder_is_named_at_once_and_items_are_dragged_into_it() {
    let mut h = window();
    add_footage(&mut h, "one.png", None);
    add_footage(&mut h, "two.png", None);
    press(&mut h, CMD | Modifiers::SHIFT, Key::N);
    h.event(Event::Text("Plates".into()));
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(tree(&h), "[Plates/] Main one.png two.png");

    click(&mut h, "one.png", Modifiers::NONE);
    click(&mut h, "two.png", Modifiers::SHIFT);
    assert_eq!(tree(&h), "Plates/ Main [one.png] [two.png]");
    let to = place(&h, "Plates");
    drag(&mut h, "two.png", to);
    assert_eq!(tree(&h), "Plates/ [>one.png] [>two.png] Main");

    // Below the rows is out of all folders; one step to undo.
    click(&mut h, "two.png", Modifiers::NONE);
    let below = place(&h, "Main") + egui::vec2(0.0, 90.0);
    drag(&mut h, "two.png", below);
    assert_eq!(tree(&h), "Plates/ >one.png Main [two.png]");
    press(&mut h, CMD, Key::Z);
    assert_eq!(tree(&h), "Plates/ >one.png [>two.png] Main");

    // What is made next goes where the selection is.
    press(&mut h, CMD | Modifiers::SHIFT, Key::N);
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert_eq!(tree(&h), "Plates/ [>New Folder/] >one.png >two.png Main");
    // A folder does not go into one that is in it.
    let to = place(&h, "New Folder");
    drag(&mut h, "Plates", to);
    assert_eq!(tree(&h), "[Plates/] >New Folder/ >one.png >two.png Main");
}

#[test]
fn a_folder_takes_its_content_along() {
    let mut h = window();
    let out = add_folder(&mut h, "out", None);
    let into = add_folder(&mut h, "in", None);
    let clip = add_footage(&mut h, "clip", Some(out));
    let p = project(&h);
    let both = BTreeSet::from([out, clip]);
    let want = vec![Command::MoveItem {
        id: out,
        parent: Some(into),
    }];
    assert_eq!(moves(p, &both, Some(into)), Some(want));
    assert_eq!(moves(p, &both, Some(out)), None);
    assert_eq!(moves(p, &BTreeSet::from([clip]), Some(out)), Some(vec![]));
}

#[test]
fn search_shows_what_has_the_text_and_where_it_is() {
    let mut h = window();
    let f = add_folder(&mut h, "Съёмка", None);
    add_footage(&mut h, "Город.mov", Some(f));
    add_footage(&mut h, "city.mov", None);
    h.get_by_label("Search").click();
    h.run_steps(3);
    h.event(Event::Text("ГОР".into()));
    h.run_steps(3);
    assert_eq!(tree(&h), "Съёмка/ >Город.mov");
    h.event(Event::Text("!".into()));
    h.run_steps(3);
    assert_eq!(tree(&h), "");
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert_eq!(tree(&h), "Съёмка/ >Город.mov city.mov Main");
}

#[test]
fn editing_keys_are_about_the_panel_clicked_last() {
    let mut h = window();
    add_footage(&mut h, "one.png", None);
    select(&mut h, &[A]);
    click(&mut h, "one.png", Modifiers::NONE);
    assert!(h.state().on_items());
    assert_eq!(h.state().action_text(Action::RenameLayer), "Rename");
    press(&mut h, Modifiers::NONE, Key::F2);
    h.event(Event::Text("two.png".into()));
    h.run_steps(2);
    h.key_press(Key::Enter);
    h.run_steps(3);
    assert_eq!(tree(&h), "Main [two.png]");
    press(&mut h, Modifiers::NONE, Key::Delete);
    assert_eq!(tree(&h), "Main");
    assert_eq!(stack(&h), "[A] B C", "layers stay");
    press(&mut h, CMD, Key::A);
    assert_eq!(tree(&h), "[Main]");

    let row = h.get_by_role_and_label(egui::Role::Row, "B").rect();
    button(&mut h, row.center(), true, Modifiers::NONE);
    button(&mut h, row.center(), false, Modifiers::NONE);
    h.run_steps(3);
    assert!(!h.state().on_items());
    press(&mut h, Modifiers::NONE, Key::Delete);
    assert_eq!(stack(&h), "A C");
    assert_eq!(tree(&h), "[Main]", "items stay");
}

#[test]
fn deleting_what_layers_show_asks_and_takes_them_along() {
    let mut h = window();
    let f = add_folder(&mut h, "clips", None);
    let clip = add_footage(&mut h, "clip.mov", Some(f));
    // The clip is in a locked layer here, and in a composition that goes as well.
    let inner = project(&h).peek_id();
    let settings = comp(&h).settings.clone();
    let layer = |item| {
        let kind = LayerKind::Footage { item };
        Box::new(Layer::new("clip", kind, Time::ZERO, Time(1_000_000)))
    };
    apply(
        &mut h,
        Command::AddComp {
            id: inner,
            name: "inner".into(),
            parent: Some(f),
            settings,
        },
    );
    for (comp, id) in [(COMP, inner.0 + 1), (inner, inner.0 + 2)] {
        let id = Id(id);
        let (index, layer) = (0, layer(clip));
        apply(
            &mut h,
            Command::AddLayer {
                comp,
                id,
                index,
                layer,
            },
        );
    }
    let at = LayerRef {
        comp: COMP,
        layer: Id(inner.0 + 1),
    };
    let (switch, on) = (Switch::Lock, true);
    apply(&mut h, Command::SetSwitch { at, switch, on });
    let before = project(&h).clone();

    let d = deletion(&before, &BTreeSet::from([f]));
    assert_eq!((d.items, d.layers), (3, 1));
    click(&mut h, "clips", Modifiers::NONE);
    press(&mut h, Modifiers::NONE, Key::Delete);
    assert!(matches!(h.state().dialog, Dialog::DeleteItems(_)));
    assert_eq!(*project(&h), before, "nothing yet");
    h.get_by_label("Delete All").click();
    h.run_steps(4);
    assert_eq!(tree(&h), "Main");
    assert_eq!(stack(&h), "A B C");
    press(&mut h, CMD, Key::Z);
    assert_eq!(*project(&h), before, "one step");
}

#[derive(Debug)]
struct Dropped(PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        &self.0
    }

    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}

fn settle(h: &mut Window) {
    let start = Instant::now();
    while h.state().jobs.busy() && start.elapsed() < Duration::from_secs(30) {
        std::thread::sleep(Duration::from_millis(10));
        h.run_steps(1);
    }
    h.run_steps(2);
}

#[test]
fn a_dropped_folder_comes_with_its_folders_and_sequences() {
    if mish_media::client::HelperCommand::locate().is_err() {
        assert_ne!(std::env::var("MISH_REQUIRE_FFMPEG").as_deref(), Ok("1"));
        return;
    }
    let dir = std::env::temp_dir().join(format!("mish-items-{}", std::process::id()));
    let plates = dir.join("shoot").join("plates");
    std::fs::create_dir_all(&plates).expect("dir");
    let picture = image::RgbaImage::from_pixel(32, 16, image::Rgba([200, 40, 40, 255]));
    for n in 1..=4 {
        let file = plates.join(format!("p_{n:03}.png"));
        picture.save(file).expect("write");
    }
    picture.save(dir.join("shoot/logo.png")).expect("write");

    let mut h = window();
    let drop = |h: &mut Window| {
        let folder = std::sync::Arc::new(Dropped(dir.join("shoot")));
        h.input_mut().dropped_files.push(folder);
        h.run_steps(1);
        settle(h);
    };
    drop(&mut h);
    let Dialog::Sequences(form) = &h.state().dialog else {
        panic!("not asked: {:?}", h.state().notice);
    };
    let rate = comp(&h).settings.frame_rate;
    assert_eq!(form.rate, rate, "that of the open composition");
    h.get_by_label("Import as Sequence").click();
    h.run_steps(2);
    settle(&mut h);
    assert_eq!(
        tree(&h),
        "[shoot/] >plates/ >>p_[001-004].png >logo.png Main"
    );
    let p = project(&h);
    let find = |name: &str| p.items.values().find(|i| i.name == name).expect("there");
    let ItemKind::Footage(f) = &find("p_[001-004].png").kind else {
        panic!("not footage");
    };
    let m = f.meta.as_ref().expect("meta");
    assert_eq!((f.sequence, m.frames, m.still), (Some([1, 4]), 4, false));
    assert_eq!(m.duration, rate.frame_to_time(4));
    assert_ne!(rate, FrameRate::FPS_30);
    press(&mut h, CMD, Key::Z);
    assert_eq!(tree(&h), "Main", "one step");

    drop(&mut h);
    h.get_by_label("As Separate Pictures").click();
    h.run_steps(2);
    settle(&mut h);
    std::fs::remove_dir_all(&dir).expect("remove");
    let names = "[shoot/] >plates/ >>p_001.png >>p_002.png >>p_003.png >>p_004.png >logo.png Main";
    assert_eq!(tree(&h), names);
}
