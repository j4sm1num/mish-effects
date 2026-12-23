// SPDX-License-Identifier: GPL-3.0-only
//! The region of interest used as a person would: drawn with the pointer after the switch
//! in the viewer's bar, resized by a handle, looked at through the Info panel, compared
//! with a snapshot, and taken away again.
//!
//! Needs a GPU, as the viewer does; without one it skips, unless MISH_REQUIRE_GPU=1.

use super::handle_tests::{BOX, Bench, COMP, the_box};
use super::viewer_tests::{gpu, shown_key, wait};
use crate::panels::Panel;
use egui::{Key, Modifiers};
use egui_kittest::kittest::Queryable as _;
use std::time::Duration;

const LIMIT: Duration = Duration::from_secs(20);

impl Bench {
    fn region(&self) -> Option<[u32; 4]> {
        self.h.state().views[&COMP].region
    }

    fn rendered(&mut self, region: Option<[u32; 4]>) -> bool {
        wait(&mut self.h, LIMIT, |a| {
            shown_key(a).is_some_and(|k| k.region == region)
        })
    }

    /// The Info panel comes to show this colour for a composition point.
    fn reads(&mut self, x: f64, y: f64, want: Option<[u8; 4]>) -> bool {
        let q = self.screen(x, y);
        self.h.hover_at(q);
        self.h.run_steps(2);
        // 8 bits from half floats: a value may round to the next one.
        let close = |got: [u8; 4]| want.is_some_and(|w| (0..4).all(|i| got[i].abs_diff(w[i]) <= 2));
        wait(&mut self.h, LIMIT, |a| {
            a.probe.color.map_or(want.is_none(), close)
        })
    }

    /// Draw a region from one composition point to another.
    fn draw_region(&mut self, from: [f64; 2], to: [f64; 2]) {
        self.h
            .key_press_modifiers(Modifiers::COMMAND | Modifiers::SHIFT, Key::R);
        self.h.run_steps(2);
        let (a, b) = (self.screen(from[0], from[1]), self.screen(to[0], to[1]));
        self.drag(a, b, Modifiers::NONE);
    }
}

fn near(got: Option<[u32; 4]>, want: [u32; 4]) -> bool {
    // A screen point is about a composition pixel here.
    got.is_some_and(|g| g.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 2))
}

#[test]
fn a_region_is_drawn_resized_and_taken_away() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    let box_before = b.selected();
    // Over the box, which stays where it is: the tool has the pointer.
    b.draw_region([200.0, 100.0], [400.0, 220.0]);
    let r = b.region();
    assert!(near(r, [200, 100, 200, 120]), "{r:?}");
    assert_eq!(b.selected(), box_before, "the layer under it is not picked");
    assert!(
        !b.h.state().views[&COMP].region_tool,
        "one region at a time"
    );
    assert!(b.rendered(r), "only the region is rendered");
    let (_, key, size) =
        b.h.state()
            .viewer
            .as_ref()
            .and_then(|v| v.shown())
            .expect("a frame");
    let [.., w, h] = mish_render::region_pixels([640, 360], r, key.downsample);
    assert_eq!(size, [w, h], "the frame is the region's size");

    // Colours are still read at the right place: the box is (0.9, 0.3, 0.2) from
    // (220, 130) on, the composition black; outside the region nothing is rendered.
    b.show(Panel::Info);
    assert!(b.reads(230.0, 140.0, Some([230, 77, 51, 255])));
    assert!(b.reads(210.0, 120.0, Some([0, 0, 0, 255])));
    assert!(b.reads(450.0, 200.0, None));

    // The right handle moves the right side alone.
    let from = b.at("Region of interest: right");
    let to = from + egui::vec2(60.0 * b.scale.x, 25.0);
    b.drag(from, to, Modifiers::NONE);
    let wider = b.region();
    assert!(near(wider, [200, 100, 260, 120]), "{wider:?}");
    assert!(b.rendered(wider));

    b.h.get_by_label("Region of Interest").click();
    b.h.run_steps(2);
    assert_eq!(b.region(), None);
    assert!(b.rendered(None), "the whole frame again");
    assert!(b.h.query_by_label("Region of interest: right").is_none());
}

#[test]
fn drawing_a_region_can_be_called_off() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    let armed = |b: &Bench| b.h.state().views[&COMP].region_tool;
    b.h.get_by_label("Region of Interest").click();
    b.h.run_steps(2);
    assert!(armed(&b));
    b.h.key_press(Key::Escape);
    b.h.run_steps(2);
    assert!(!armed(&b), "Escape");
    b.h.get_by_label("Region of Interest").click();
    b.h.run_steps(2);
    let at = b.screen(300.0, 200.0);
    b.click(at, Modifiers::NONE);
    assert!(!armed(&b), "a click");
    assert_eq!(b.region(), None);
    assert!(b.selected().is_empty(), "the click was for the tool");
}
