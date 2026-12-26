// SPDX-License-Identifier: GPL-3.0-only
//! The composition on the whole screen, used with the pointer and the keys.
//!
//! Needs a GPU, as the viewer does; without one it skips, unless MISH_REQUIRE_GPU=1.

use super::handle_tests::{BOX, Bench, COMP, the_box};
use super::viewer_tests::{gpu, shown_key, wait};
use egui::accesskit::Role;
use egui::{Key, Modifiers, vec2};
use egui_kittest::kittest::Queryable;
use std::time::Duration;

fn bench() -> Bench {
    let mut b = Bench::new(vec![(BOX, the_box())]);
    b.select(&[BOX]);
    b.h.state_mut().settings.preview.sound = false;
    b
}

fn frame(b: &Bench) -> i64 {
    b.h.state().times.get(&COMP).copied().unwrap_or(0)
}

fn layers(b: &Bench) -> usize {
    let s = b.h.state().session.as_ref().expect("a project");
    s.doc.project().comp(COMP).expect("comp").layers.len()
}

fn is_open(b: &Bench) -> bool {
    b.h.state().full.is_some()
}

#[test]
fn the_composition_fills_the_screen_and_plays_there() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = bench();
    b.h.get_by_label("Full Screen").click();
    b.h.run_steps(2);
    assert!(is_open(&b));
    assert!(b.h.query_by_label("Timeline").is_none(), "nothing else");
    assert!(wait(&mut b.h, Duration::from_secs(20), |a| {
        shown_key(a).is_some_and(|k| k.region.is_none() && !k.transparent)
    }));

    // Along the line of the time, and by frames.
    let line = b.h.get_by_role_and_label(Role::Slider, "Time").rect();
    let last = {
        let s = b.h.state().session.as_ref().expect("a project");
        let c = s.doc.project().comp(COMP).expect("comp");
        c.settings.duration_frames() - 1
    };
    b.click(line.center(), Modifiers::NONE);
    assert!((frame(&b) - last / 2).abs() <= 1, "{}", frame(&b));
    b.drag(
        line.center(),
        line.right_center() + vec2(500.0, 0.0),
        Modifiers::NONE,
    );
    assert_eq!(frame(&b), last);
    b.h.key_press(Key::ArrowLeft);
    b.h.run_steps(2);
    assert_eq!(frame(&b), last - 1);

    // What would change the project does nothing: nobody sees what is selected.
    b.h.key_press(Key::Delete);
    b.h.key_press_modifiers(Modifiers::COMMAND, Key::D);
    b.h.run_steps(2);
    assert_eq!(layers(&b), 1);

    // A click on the picture plays and stops. Held on the line it waits and then goes on.
    let middle = b.h.ctx.content_rect().center();
    b.click(middle, Modifiers::NONE);
    assert!(b.h.state().playback.is_some());
    b.h.hover_at(line.left_center() + vec2(20.0, 0.0));
    b.h.drag_at(line.left_center() + vec2(20.0, 0.0));
    b.h.run_steps(2);
    assert!(b.h.state().playback.is_none(), "it waits");
    assert!(frame(&b) < last / 4);
    b.h.drop_at(line.left_center() + vec2(20.0, 0.0));
    b.h.run_steps(2);
    assert!(b.h.state().playback.is_some(), "and goes on");
    b.h.key_press(Key::Space);
    b.h.run_steps(2);
    assert!(b.h.state().playback.is_none());

    // The bar goes when the pointer rests over the picture, and comes back with it.
    b.h.hover_at(middle);
    b.h.run_steps(300);
    assert!(b.h.query_by_label("Leave Full Screen").is_none());
    b.h.hover_at(middle + vec2(30.0, 0.0));
    b.h.run_steps(2);
    b.h.get_by_label("Leave Full Screen").click();
    b.h.run_steps(3);
    assert!(!is_open(&b));
    b.h.get_all_by_label("Timeline")
        .next()
        .expect("the window is back");

    // The key opens and closes it, Escape closes it, and a question does.
    b.h.key_press(Key::F);
    b.h.run_steps(2);
    assert!(is_open(&b));
    b.h.key_press(Key::Escape);
    b.h.run_steps(2);
    assert!(!is_open(&b));
    b.h.key_press(Key::F);
    b.h.run_steps(2);
    b.h.state_mut().run(crate::actions::Action::Settings);
    b.h.run_steps(2);
    assert!(!is_open(&b));
}

#[test]
#[ignore = "writes pictures to look at, into the folder MISH_LOOK"]
fn pictures_of_the_full_screen() {
    let Some(_turn) = gpu() else {
        return;
    };
    let dir = std::path::PathBuf::from(std::env::var_os("MISH_LOOK").expect("a folder"));
    let mut b = bench();
    let save = |b: &mut Bench, name: &str| {
        for _ in 0..30 {
            std::thread::sleep(Duration::from_millis(20));
            b.h.step();
        }
        let img = b.h.render().expect("a picture");
        img.save(dir.join(name)).expect("written");
    };
    save(&mut b, "before-full-screen.png");
    b.h.key_press(Key::F);
    b.go_to(20);
    b.h.hover_at(b.h.ctx.content_rect().center());
    save(&mut b, "full-screen.png");
    let line = b.h.ctx.content_rect().center_bottom() - vec2(300.0, 42.0);
    b.h.hover_at(line);
    save(&mut b, "full-screen-bar.png");
}
