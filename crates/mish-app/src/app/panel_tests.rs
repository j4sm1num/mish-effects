// SPDX-License-Identifier: GPL-3.0-only
//! The panels beside the viewer, used as a person would: a button or field is found by its
//! name, and the result is read from the project or the viewer.
//!
//! Needs a GPU, as the viewer does; without one it skips, unless MISH_REQUIRE_GPU=1.

use super::handle_tests::{BOX, Bench, COMP, OTHER, solid, the_box};
use super::viewer_tests::{gpu, shown_key, wait};
use crate::panels::Panel;
use crate::queue::Preset;
use egui::{Key, Modifiers, Vec2};
use egui_kittest::kittest::Queryable as _;
use mish_core::command::Command;
use mish_core::layer::{Layer, props};
use mish_core::project::CompSettings;
use mish_core::property::path;
use mish_core::{Id, Value};
use std::time::Duration;

const CHILD: Id = Id(4);

impl Bench {
    /// Bring a panel's tab to the front.
    pub(super) fn show(&mut self, p: Panel) {
        let dock = &mut self.h.state_mut().dock;
        let tab = dock.find_tab(&p).expect("the panel is in the window");
        dock.set_active_tab(tab).expect("the tab opens");
        self.h.run_steps(2);
    }

    /// Change the settings of the composition.
    fn edit_comp(&mut self, change: impl FnOnce(&mut CompSettings)) {
        let s = self.h.state_mut().session.as_mut().expect("open");
        let mut settings = s.doc.project().comp(COMP).expect("there").settings.clone();
        change(&mut settings);
        let c = Command::SetCompSettings {
            comp: COMP,
            settings,
        };
        s.apply_in(c, None);
        self.h.run_steps(2);
    }

    fn press(&mut self, label: &str) {
        let at = self.at(label);
        self.click(at, Modifiers::NONE);
    }

    /// Click a number field and type into it.
    fn enter(&mut self, label: &str, text: &str) {
        // The row's caption has the same name.
        // The Properties panel, on the right, may have the field too.
        let fields = self.h.get_all_by_role_and_label(egui::Role::Slider, label);
        let at = fields
            .map(|f| f.rect().center())
            .min_by(|a, b| a.x.total_cmp(&b.x))
            .expect("the field");
        self.click(at, Modifiers::NONE);
        self.h.event(egui::Event::Text(text.into()));
        self.h.run_steps(2);
        self.h.key_press(Key::Enter);
        self.h.run_steps(3);
    }
}

/// `Box`, and a parent with its child: 100×100 at 100…200 across, the child 20×20 with its
/// middle at (320, 120).
fn family() -> Vec<(Id, Layer)> {
    let mut child = solid("Child", [20, 20], [220.0, 70.0]);
    child.parent = Some(OTHER);
    vec![
        (CHILD, child),
        (OTHER, solid("Other", [100, 100], [150.0, 100.0])),
        (BOX, the_box()),
    ]
}

/// Both used to move, so the child went twice as far as the pointer.
#[test]
fn dragging_a_parent_with_its_child_moves_the_child_once() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(family());
    b.select(&[OTHER, CHILD]);
    let from = b.screen(130.0, 130.0);
    b.drag(
        from,
        from + Vec2::new(40.0, 20.0) * b.scale,
        Modifiers::NONE,
    );
    assert_eq!(b.selected(), [OTHER, CHILD]);
    b.assert_value(OTHER, props::POSITION, &[190.0, 120.0, 0.0]);
    b.assert_value(CHILD, props::POSITION, &[220.0, 70.0, 0.0]);
}

#[test]
fn audio_changes_the_levels_of_the_selected_layer() {
    let Some(_turn) = gpu() else {
        return;
    };
    let sounding = solid("Other", [40, 40], [100.0, 50.0]).with_audio();
    let mut b = Bench::new(vec![(BOX, the_box()), (OTHER, sounding)]);
    b.show(Panel::Audio);
    b.select(&[BOX]);
    assert!(b.h.query_by_label("Select a layer with sound").is_some());
    b.select(&[OTHER]);
    b.enter("Audio Levels R", "-6");
    let s = b.h.state().session.as_ref().expect("session");
    let l = &s.doc.project().comp(COMP).expect("comp").layers[&OTHER];
    let p = l.props.get(&path(&[props::AUDIO, props::AUDIO_LEVELS]));
    assert_eq!(p.expect("levels").value, Value::Vec2([0.0, -6.0]));
}

#[test]
fn info_shows_the_pixel_under_the_pointer() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    b.show(Panel::Info);
    let limit = Duration::from_secs(20);
    // The box is (0.9, 0.3, 0.2), the composition black.
    for (at, want) in [
        ([320.0, 180.0], [230u8, 77, 51]),
        ([20.0, 20.0], [0, 0, 0]),
        ([330.0, 170.0], [230, 77, 51]),
    ] {
        let q = b.screen(at[0] + 0.5, at[1] + 0.5);
        b.h.hover_at(q);
        let near = |c: [u8; 4]| (0..3).all(|i| c[i].abs_diff(want[i]) <= 2) && c[3] == 255;
        let seen = wait(&mut b.h, limit, |a| a.probe.color.is_some_and(near));
        let probe = b.h.state().probe;
        assert!(seen, "at {at:?}: {:?}", probe.color);
        let [x, y] = probe.at.expect("the pointer is over the composition");
        assert!(x.abs_diff(at[0] as i64) <= 1 && y.abs_diff(at[1] as i64) <= 1);
    }
    let q = b.at("Info");
    b.h.hover_at(q);
    b.h.run_steps(2);
    assert_eq!(b.h.state().probe.at, None, "outside the viewer");
}

#[test]
fn preview_sets_the_resolution_and_plays_once() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    b.show(Panel::Preview);
    let limit = Duration::from_secs(20);
    b.h.state_mut().settings.preview.downsample = 4;
    let quarter = |a: &super::MishApp| shown_key(a).is_some_and(|k| k.downsample == 4);
    assert!(wait(&mut b.h, limit, quarter), "drawn at a quarter");

    b.press("Loop");
    b.press("Play sound");
    let p = b.h.state().settings.preview;
    assert!(!p.repeat && !p.sound);
    b.go_to(45);
    b.h.key_press(Key::Space);
    b.h.run_steps(2);
    assert!(b.h.state().playback.is_some());
    let stopped = wait(&mut b.h, limit, |a| a.playback.is_none());
    assert!(stopped, "stops at the end of the work area");
    assert_eq!(b.h.state().times.get(&COMP), Some(&49), "on the last frame");
}

#[test]
fn a_film_of_odd_sides_is_not_offered_for_rendering() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    b.edit_comp(|s| s.width = 641);
    b.show(Panel::RenderQueue);
    let add = |b: &mut Bench, file: &str| {
        let q = &mut b.h.state_mut().queue;
        q.add(COMP, file.into(), file.into(), [0, 10]);
        b.h.run_steps(2);
    };
    let can = |b: &Bench| {
        let a = b.h.state();
        let p = a.session.as_ref().expect("open").doc.project();
        a.queue.can_start(p)
    };
    add(&mut b, "a.mp4");
    assert!(!can(&b), "H.264 needs even sides");
    b.press("Render");
    assert!(!b.h.state().queue.rendering());
    // Another format will do, and so will another size.
    b.h.state_mut().queue.items[0].preset = Preset::ProRes422Hq;
    assert!(can(&b));
    b.h.state_mut().queue.items[0].preset = Preset::H264;
    b.edit_comp(|s| s.width = 640);
    assert!(can(&b));
}

/// A composition longer than a texture may be is shown at the resolution that fits, whatever
/// is asked for, and a part of it as sharp as it is.
#[test]
fn a_composition_of_20_000_pixels_is_shown() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    b.edit_comp(|s| [s.width, s.height] = [20_000, 1000]);
    b.h.state_mut().settings.preview.downsample = 1;
    let limit = Duration::from_secs(20);
    let at = |d: u32| move |a: &super::MishApp| shown_key(a).is_some_and(|k| k.downsample == d);
    assert!(wait(&mut b.h, limit, at(4)), "at a quarter");
    let v = b.h.state().viewer.as_ref().expect("a viewer");
    assert_eq!(v.error, None);
    assert_eq!(v.shown().map(|(_, _, size)| size), Some([5000, 250]));
    // The box is (0.9, 0.3, 0.2) around (260, 160).
    let px = v.shown_pixels();
    let i = (40 * 5000 + 65) * 4;
    assert!(px[i].abs_diff(230) <= 2 && px[i + 1].abs_diff(77) <= 2);

    b.h.state_mut().views.entry(COMP).or_default().region = Some([100, 100, 400, 300]);
    assert!(wait(&mut b.h, limit, at(1)), "a part of it at full size");
}
