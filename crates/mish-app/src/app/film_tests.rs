// SPDX-License-Identifier: GPL-3.0-only
//! A short film made through the interface, as release 0.1 promises: footage and an image
//! sequence in, a matte, a blending mode, a parent, a composition in a composition, sound that fades, saved,
//! rendered and opened again. What comes out is checked in the finished file.
//!
//! Needs ffmpeg, the media helper and a GPU, see `scenario`.

use super::scenario::{Dropped, ready, wait};
use super::{Launch, MishApp};
use crate::i18n::Lang;
use crate::session::Session;
use egui::accesskit::Role;
use egui::{Event, Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use mish_core::{Comp, Id, LayerKind};
use std::path::Path;
use std::process::Command;
use std::time::Duration;

type Window = Harness<'static, MishApp>;

fn ffmpeg(args: &[&str], file: &Path) {
    let mut c = Command::new("ffmpeg");
    c.args(["-y", "-v", "error"]).args(args).arg(file);
    let o = c.output().expect("ffmpeg");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
}

fn click(h: &mut Window, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(4);
}

fn menu(h: &mut Window, menu: &str, item: &str) {
    click(h, menu);
    click(h, item);
}

fn press(h: &mut Window, m: Modifiers, key: Key) {
    h.key_press_modifiers(m, key);
    h.run_steps(4);
}

fn comp(h: &Window, id: Id) -> &Comp {
    let s = h.state().session.as_ref().expect("session");
    s.doc.project().comp(id).expect("comp")
}

fn names(h: &Window, id: Id) -> Vec<String> {
    let all = comp(h, id).layers_in_order();
    all.map(|(_, l)| l.name.clone()).collect()
}

/// Red, green and blue at a point of a frame of the finished film.
fn pixel(film: &Path, frame: u32, x: usize, y: usize) -> [u8; 3] {
    let o = Command::new("ffmpeg")
        .args(["-v", "error", "-i"])
        .arg(film)
        .args(["-vf", &format!("select=eq(n\\,{frame})"), "-frames:v", "1"])
        .args(["-f", "rawvideo", "-pix_fmt", "rgb24", "-"])
        .output()
        .expect("ffmpeg");
    let i = 3 * (y * 320 + x);
    let p = o.stdout.get(i..i + 3).expect("a pixel");
    [p[0], p[1], p[2]]
}

/// The loudest sample of a part of the film, in dB.
fn loudness(film: &Path, from: &str) -> f64 {
    let o = Command::new("ffmpeg")
        .args(["-hide_banner", "-ss", from, "-t", "0.2", "-i"])
        .arg(film)
        .args(["-vn", "-af", "volumedetect", "-f", "null", "-"])
        .output()
        .expect("ffmpeg");
    let text = String::from_utf8_lossy(&o.stderr).into_owned();
    let (_, rest) = text.split_once("max_volume: ").expect("a level");
    let number = rest.split_whitespace().next().expect("a number");
    number.parse().expect("dB")
}

fn near(a: [u8; 3], b: [u8; 3]) -> bool {
    a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 10)
}

#[test]
fn a_first_film() {
    let _turn = super::viewer_tests::gpu_turn();
    if !ready() {
        return;
    }
    let dir = std::env::temp_dir().join("mish-first-film");
    std::fs::create_dir_all(&dir).expect("dir");
    let clip = dir.join("clip.mp4");
    // A dark blue shot with a tone, and numbered pictures: white on the right half for a
    // second, then on the left one.
    ffmpeg(
        &[
            "-f",
            "lavfi",
            "-i",
            "color=c=0x102840:s=320x180:r=25:d=2",
            "-f",
            "lavfi",
            "-i",
            "sine=f=440:d=2",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
        ],
        &clip,
    );
    let halves = "color=black:s=320x180:r=25:d=2,\
        drawbox=x=160:y=0:w=160:h=180:c=white:t=fill:enable='lt(n,25)',\
        drawbox=x=0:y=0:w=160:h=180:c=white:t=fill:enable='gte(n,25)'";
    ffmpeg(&["-f", "lavfi", "-i", halves], &dir.join("m_%02d.png"));
    let pictures = (1..=50).map(|n| dir.join(format!("m_{n:02}.png")));
    const MASK: &str = "m_[01-50].png";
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

    // Footage, and a composition of it.
    for file in pictures.chain([clip]) {
        let dropped = std::sync::Arc::new(Dropped(file));
        h.input_mut().dropped_files.push(dropped);
    }
    h.step();
    wait(&mut h, Duration::from_secs(30), |a| a.dialog.is_open());
    h.get_by_role_and_label(Role::ComboBox, "Frame rate")
        .click();
    h.run_steps(3);
    click(&mut h, "25");
    click(&mut h, "Import as Sequence");
    wait(&mut h, Duration::from_secs(30), |a| {
        let items = |s: &Session| s.doc.project().items.len();
        !a.jobs.busy() && a.session.as_ref().is_some_and(|s| items(s) == 2)
    });
    h.get_by_label("clip.mp4").click_secondary();
    h.run_steps(3);
    click(&mut h, "New Composition from Footage");
    let main = h.state().active_comp.expect("open");
    h.get_by_role_and_label(Role::ListItem, MASK)
        .click_secondary();
    h.run_steps(3);
    click(&mut h, "Add to Composition");

    // A colour over the right half: a solid with the picture as its luma matte, added to
    // what is under it, and moved by a null.
    menu(&mut h, "Layer", "New Solid Layer");
    click(&mut h, "Show blending modes, mattes and parents");
    click(&mut h, "Track Matte: Solid 1");
    click(&mut h, &format!("2  {MASK}"));
    click(&mut h, "Luma");
    press(&mut h, Modifiers::NONE, Key::Escape);
    click(&mut h, "Blending Mode: Solid 1");
    h.get_by_label("Add").scroll_to_me();
    h.run_steps(4);
    click(&mut h, "Add");
    press(&mut h, Modifiers::NONE, Key::Escape);
    menu(&mut h, "Layer", "New Null Layer");
    click(&mut h, "Parent: Solid 1");
    click(&mut h, "1  Null 1");
    assert_eq!(names(&h, main), ["Null 1", "Solid 1", MASK, "clip.mp4"]);

    // All of that goes into a composition of its own.
    h.get_by_role_and_label(Role::Row, "Null 1").click();
    h.run_steps(2);
    let last = h.get_by_role_and_label(Role::Row, MASK);
    last.click_modifiers(Modifiers::SHIFT);
    h.run_steps(4);
    press(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, Key::C);
    h.event(Event::Text("Colour".into()));
    h.run_steps(2);
    press(&mut h, Modifiers::NONE, Key::Enter);
    assert_eq!(names(&h, main), ["Colour", "clip.mp4"]);
    // As one layer it covers what is below; in this film it is added, like its parts were.
    click(&mut h, "Blending Mode: Colour");
    click(&mut h, "Add");
    press(&mut h, Modifiers::NONE, Key::Escape);

    // The sound fades out: a keyframe at the start and a quiet one at the end.
    h.get_by_role_and_label(Role::Row, "clip.mp4").click();
    h.run_steps(3);
    click(&mut h, "Show the properties of clip.mp4");
    let in_timeline = |h: &Window, role: Role, label: &str| {
        // The Properties panel has the same control higher up.
        let all = h.get_all_by_role_and_label(role, label);
        let at = all.map(|n| n.rect().center());
        at.max_by(|a, b| a.y.total_cmp(&b.y)).expect("the control")
    };
    let click_at = |h: &mut Window, at: egui::Pos2| {
        h.hover_at(at);
        h.drag_at(at);
        h.drop_at(at);
        h.run_steps(4);
    };
    let watch = in_timeline(&h, Role::CheckBox, "Animate Audio Levels");
    click_at(&mut h, watch);
    press(&mut h, Modifiers::NONE, Key::End);
    for side in ["Audio Levels L", "Audio Levels R"] {
        let field = in_timeline(&h, Role::Slider, side);
        click_at(&mut h, field);
        h.event(Event::Text("-60".into()));
        h.run_steps(2);
        press(&mut h, Modifiers::NONE, Key::Enter);
    }

    // Saved, rendered, and opened again.
    let file = dir.join("film.mish");
    let s = h.state_mut().session.as_mut().expect("session");
    assert!(s.save_as_now(&file));
    let made = s.doc.project().clone();
    let film = dir.join("film.mp4");
    let _ = std::fs::remove_file(&film);
    let queue = &mut h.state_mut().queue;
    queue.add(main, "Main".into(), film.clone(), [0, 50]);
    click(&mut h, "Render Queue");
    click(&mut h, "Render");
    wait(&mut h, Duration::from_secs(180), |a| !a.queue.rendering());
    let state = h.state().queue.items[0].state.clone();
    assert!(matches!(state, crate::queue::State::Done(_)), "{state:?}");

    let blue = [0x10, 0x28, 0x40];
    // The first solid's colour and the blue together, where the pictures are white.
    let sum = [0.85, 0.32, 0.27].map(|v: f64| (v * 255.0).round() as u8);
    let sum = [0, 1, 2].map(|i| sum[i].saturating_add(blue[i]));
    for (frame, left, right) in [
        (10, blue, sum),
        (24, blue, sum),
        (25, sum, blue),
        (40, sum, blue),
    ] {
        let got = [60, 260].map(|x| pixel(&film, frame, x, 90));
        let same = near(got[0], left) && near(got[1], right);
        assert!(same, "frame {frame}: {got:?}, not {left:?} and {right:?}");
    }
    let (start, end) = (loudness(&film, "0"), loudness(&film, "1.75"));
    assert!(start - end > 30.0, "the sound fades: {start} to {end} dB");

    let again = Session::open(&file, &crate::session::Access::default()).expect("opens");
    assert_eq!(*again.doc.project(), made);
    let p = again.doc.project();
    let inner = p.comp(main).expect("comp").layers_in_order().next();
    let Some((_, LayerKind::Comp { item })) = inner.map(|(id, l)| (id, l.kind.clone())) else {
        panic!("the composition in the composition");
    };
    assert_eq!(p.comp(item).expect("inner").layers.len(), 3);
}
