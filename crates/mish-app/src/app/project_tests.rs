// SPDX-License-Identifier: GPL-3.0-only
//! The settings of the project and of a composition, in their windows and in the viewer.

use super::arrange_tests::{Window, comp, press, window};
use super::handle_tests::{BOX, Bench, COMP as BENCH, the_box};
use crate::dialogs::Dialog;
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable;
use mish_core::layer::props;
use mish_core::project::{BitDepth, Footage, ItemKind, ProjectSettings};
use mish_core::{Command, Value};

const KEYS: Modifiers = Modifiers {
    alt: true,
    ..Modifiers::COMMAND
};

fn settings(h: &Window) -> ProjectSettings {
    let s = h.state().session.as_ref().expect("session");
    s.doc.project().settings.clone()
}

fn click(h: &mut Window, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(3);
}

#[test]
fn the_project_settings_are_one_step_to_undo() {
    let mut h = window();
    let before = comp(&h).settings.background;
    press(&mut h, KEYS, Key::J);
    assert!(matches!(h.state().dialog, Dialog::Project(_)));
    click(&mut h, "Mix colours in linear light");
    click(&mut h, "32 bits");
    click(&mut h, "Manage colour (ACES 2.0)");
    assert_eq!(settings(&h), ProjectSettings::default(), "not before OK");
    click(&mut h, "OK");
    let want = ProjectSettings {
        bit_depth: BitDepth::ThirtyTwo,
        working_space: Some("ACEScg".into()),
        linear_blending: true,
    };
    assert_eq!(settings(&h), want);
    assert_ne!(comp(&h).settings.background, before);
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(settings(&h), ProjectSettings::default());
    assert_eq!(comp(&h).settings.background, before);

    press(&mut h, KEYS, Key::J);
    click(&mut h, "16 bits");
    click(&mut h, "Cancel");
    assert_eq!(settings(&h), ProjectSettings::default());
}

#[test]
fn a_composition_gets_its_pixels_first_frame_and_shutter() {
    let mut h = window();
    let before = comp(&h).settings.clone();
    press(&mut h, KEYS, Key::C);
    click(&mut h, "Blur the layers that have it switched on");
    click(&mut h, "Pixel shape");
    click(&mut h, "Anamorphic  2:1");
    let Dialog::Comp(f) = &mut h.state_mut().dialog else {
        panic!("the composition settings");
    };
    f.start = "1:00:00:00".into();
    f.blur.shutter_angle = 360.0;
    f.blur.samples = 32;
    h.run_steps(2);
    click(&mut h, "OK");
    let now = comp(&h).settings.clone();
    assert_eq!(now.pixel_aspect, [2, 1]);
    let hour = 3600 * before.frame_rate.as_f64().round() as i64;
    assert_eq!(now.first_frame(), hour);
    assert!(now.motion_blur.enabled);
    assert_eq!(now.motion_blur.shutter_angle, 360.0);
    assert_eq!(now.motion_blur.samples, 32);
    assert_eq!(now.duration, before.duration);
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(comp(&h).settings, before);
}

#[test]
fn the_viewer_shows_pixels_in_their_shape() {
    let mut b = Bench::new(vec![(BOX, the_box())]);
    b.select(&[BOX]);
    let size = |b: &Bench| b.at("Resize Box (bottom right)") - b.at("Resize Box (top left)");
    let square = size(&b);
    assert!((square.x / square.y - 2.0).abs() < 0.02, "{square:?}");
    let s = b.h.state_mut().session.as_mut().expect("session");
    let c = s.doc.project().comp(BENCH).expect("comp");
    let mut settings = c.settings.clone();
    settings.pixel_aspect = [2, 1];
    let comp = BENCH;
    assert!(s.apply_in(Command::SetCompSettings { comp, settings }, None));
    b.h.run_steps(3);
    let wide = size(&b);
    assert!((wide.x / wide.y - 4.0).abs() < 0.04, "{wide:?}");

    // The layer goes where the pointer does, both ways.
    let from = b.at("Resize Box (top left)") + wide * 0.25;
    b.drag(from, from + wide * 0.5, Modifiers::NONE);
    let Value::Vec3([x, y, _]) = b.prop(BOX, props::POSITION).value else {
        panic!("a position");
    };
    assert!(
        (x - 420.0).abs() < 1.5 && (y - 230.0).abs() < 1.5,
        "{x} {y}"
    );
}

/// In the lowest window the program can have, the buttons are still there.
#[test]
fn the_settings_fit_into_a_low_window() {
    let mut h = window();
    h.set_size(egui::vec2(800.0, 500.0));
    h.run_steps(2);
    for key in [Key::J, Key::C] {
        press(&mut h, KEYS, key);
        assert!(h.state().dialog.is_open());
        let ok = h.get_by_label("OK").rect();
        assert!(ok.bottom() < 500.0 && ok.top() > 0.0, "{key:?}: {ok:?}");
        click(&mut h, "Cancel");
        assert!(!h.state().dialog.is_open());
    }
}

/// HDR video says what it is. Without colour management the project does not keep that, so
/// the file is asked again when it is turned on, in the background and in the same step.
///
/// Needs ffmpeg, the media helper and a GPU, see `scenario`.
#[test]
fn files_are_asked_for_their_colour_when_it_starts_to_matter() {
    let _turn = super::viewer_tests::gpu_turn();
    if !super::scenario::ready() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("mish-spaces-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("dir");
    let clip = |name: &str, tags: &str| {
        let file = dir.join(name);
        // By a filter: newer versions do not take all of it from options of the encoder.
        let picture = format!("color=c=gray:s=64x36:r=25:d=0.2{tags}");
        let o = std::process::Command::new("ffmpeg")
            .args(["-y", "-v", "error", "-f", "lavfi", "-i", &picture])
            .args(["-c:v", "libx264", "-pix_fmt", "yuv420p"])
            .arg(&file)
            .output()
            .expect("ffmpeg");
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        file.to_string_lossy().into_owned()
    };
    let pq = ",setparams=color_primaries=bt2020:color_trc=smpte2084:colorspace=bt2020nc";
    let files = [
        clip("hdr.mp4", pq),
        clip("plain.mp4", ""),
        "/nowhere/gone.mov".to_owned(),
    ];

    let mut h = window();
    let mut items = Vec::new();
    for file in &files {
        let s = h.state_mut().session.as_mut().expect("session");
        let id = s.doc.project().peek_id();
        let add = Command::AddFootage {
            id,
            name: "clip".into(),
            parent: None,
            footage: Footage::file(file.as_str()),
        };
        assert!(s.apply_in(add, None));
        items.push(id);
    }
    h.run_steps(2);
    let spaces = |h: &Window| -> Vec<Option<String>> {
        let s = h.state().session.as_ref().expect("session");
        let space = |id| match &s.doc.project().items[id].kind {
            ItemKind::Footage(f) => f.color_space.clone(),
            _ => None,
        };
        items.iter().map(space).collect()
    };
    let turn_on = |h: &mut Window| {
        press(h, KEYS, Key::J);
        click(h, "Manage colour (ACES 2.0)");
        click(h, "OK");
    };
    let usual = Some("Rec.1886 Rec.709 - Display".to_owned());
    let said = Some("Rec.2100-PQ - Display".to_owned());

    assert_eq!(spaces(&h), [None, None, None]);
    turn_on(&mut h);
    // At once, whatever the files will say.
    assert!(settings(&h).working_space.is_some());
    assert_eq!(spaces(&h)[1..], [usual.clone(), usual.clone()]);
    let limit = std::time::Duration::from_secs(30);
    super::scenario::wait(&mut h, limit, |a| !a.jobs.busy());
    assert_eq!(spaces(&h), [said.clone(), usual.clone(), usual.clone()]);

    // One step to undo, with the answers in it.
    press(&mut h, Modifiers::COMMAND, Key::Z);
    assert_eq!(settings(&h), ProjectSettings::default());
    assert_eq!(spaces(&h), [None, None, None]);
    press(&mut h, Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
    assert_eq!(spaces(&h)[0], said);
    let _ = std::fs::remove_dir_all(&dir);
}
