// SPDX-License-Identifier: GPL-3.0-only
//! Proxies made by the program, through the window. Needs ffmpeg and the media helper; skipped
//! without them unless MISH_REQUIRE_FFMPEG=1.

use super::arrange_tests::{Window, press, window};
use super::scenario::{Folder, wait};
use crate::actions::Action;
use crate::session::Session;
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use mish_core::Id;
use mish_core::project::{Footage, ItemKind};
use mish_export::proxy::FOLDER;
use std::path::Path;
use std::process::Command;
use std::time::Duration;

const LONG: Duration = Duration::from_secs(60);

fn ready() -> bool {
    let ff = Command::new("ffmpeg").arg("-version").output();
    let helper = mish_media::client::HelperCommand::locate().is_ok();
    let ok = ff.is_ok_and(|o| o.status.success()) && helper;
    let needed = std::env::var("MISH_REQUIRE_FFMPEG").as_deref() == Ok("1");
    assert!(ok || !needed, "ffmpeg or the media helper is missing");
    ok
}

fn film(file: &Path, size: &str, seconds: &str) {
    let from = format!("testsrc2=s={size}:r=25:d={seconds}");
    let mut c = Command::new("ffmpeg");
    c.args(["-y", "-v", "error", "-f", "lavfi", "-i", &from]);
    c.args(["-c:v", "mpeg4", "-q:v", "4"]).arg(file);
    let o = c.output().expect("ffmpeg");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
}

/// The film imported, as the only item that is chosen.
fn with_film(file: &Path) -> (Window, Id) {
    let mut h = window();
    h.state_mut().import(vec![file.to_owned()]);
    wait(&mut h, LONG, |a| !a.jobs.busy());
    let s = h.state().session.as_ref().expect("session");
    let footage = |k: &ItemKind| matches!(k, ItemKind::Footage(_));
    let mut all = s.doc.project().items.iter();
    let (id, _) = all.find(|(_, i)| footage(&i.kind)).expect("imported");
    let id = *id;
    h.state_mut().project.choose([id]);
    h.run_steps(2);
    (h, id)
}

fn footage(h: &Window, id: Id) -> Footage {
    let p = h.state().session.as_ref().expect("session").doc.project();
    match &p.items[&id].kind {
        ItemKind::Footage(f) => f.clone(),
        k => panic!("{k:?}"),
    }
}

fn files(dir: &Path) -> usize {
    std::fs::read_dir(dir.join(FOLDER)).map_or(0, Iterator::count)
}

#[test]
fn a_proxy_is_made_and_switched_like_one_chosen_by_hand() {
    if !ready() {
        return;
    }
    let dir = Folder::new("mish-proxy-made");
    let file = dir.join("clip.mp4");
    film(&file, "640x360", "1");
    let (mut h, id) = with_film(&file);
    let before = footage(&h, id);
    assert!(!h.state().can_footage(Action::UseProxy));
    h.get_by_role_and_label(egui::Role::ListItem, "clip.mp4")
        .click_secondary();
    h.run_steps(4);
    h.get_by_label("Make Proxy").click();
    h.run_steps(3);
    assert!(!h.state().can_footage(Action::MakeProxy), "once is enough");
    wait(&mut h, LONG, |a| !a.proxies.has(id));
    let f = footage(&h, id);
    let proxy = f.proxy.clone().expect("a proxy");
    assert!(Path::new(&proxy).ends_with(format!("{FOLDER}/clip.mov")));
    assert!(Path::new(&proxy).is_file());
    assert!(f.use_proxy);
    let said = "clip.mp4 is shown from its proxy now. Renders are made from the file itself";
    assert_eq!(h.state().notice.as_deref(), Some(said));
    assert!(!h.state().can_footage(Action::MakeProxy), "it has one");

    // The layers are drawn from it.
    let media = mish_media::MediaClient::new().expect("client");
    let media = mish_render::FootageMedia::new(media);
    media.sync(h.state().session.as_ref().expect("session").doc.project());
    let info = media.info(id).and_then(|i| i.video).expect("video");
    assert_eq!([info.width, info.height], [320, 180]);
    assert!(mish_render::Media::frame(&media, id, 0.5).is_some());

    for on in [false, true] {
        h.state_mut().run(Action::UseProxy);
        h.run_steps(2);
        assert_eq!(footage(&h, id).use_proxy, on);
    }
    for _ in 0..3 {
        press(&mut h, Modifiers::COMMAND, Key::Z);
    }
    assert_eq!(footage(&h, id), before, "one step to undo");
}

#[test]
fn nothing_is_left_of_a_proxy_that_is_not_wanted_any_more() {
    if !ready() {
        return;
    }
    let dir = Folder::new("mish-proxy-stopped");
    let file = dir.join("clip.mp4");
    film(&file, "1280x720", "40");
    let (mut h, id) = with_film(&file);
    let begun = |a: &super::MishApp| a.proxies.now().is_some_and(|(_, p, _)| p.done > 2);
    h.state_mut().run(Action::MakeProxy);
    wait(&mut h, LONG, begun);
    assert_eq!(files(&dir), 1, "it is being written");
    h.get_by_label("Cancel").click();
    wait(&mut h, LONG, |a| !a.proxies.has(id));
    let said = "No more proxies are made, the unfinished one is removed";
    assert_eq!(h.state().notice.as_deref(), Some(said));
    assert_eq!((files(&dir), footage(&h, id).proxy), (0, None));

    // Another project is opened meanwhile: it hears nothing of it.
    h.state_mut().run(Action::MakeProxy);
    wait(&mut h, LONG, begun);
    h.state_mut().notice = None;
    h.state_mut().replace_session(Session::untitled());
    wait(&mut h, LONG, |a| !a.proxies.has(id));
    assert_eq!(h.state().notice, None);
    assert_eq!(files(&dir), 0);
}
