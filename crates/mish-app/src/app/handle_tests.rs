// SPDX-License-Identifier: GPL-3.0-only
//! Layer handles and motion paths driven with the pointer: picking, moving, scaling,
//! turning, path keys and tangents. Positions on screen come from the handles themselves,
//! found by their accessible names, and results are read from the project.
//!
//! Needs a GPU, as the viewer does; without one it skips, unless MISH_REQUIRE_GPU=1.

use super::viewer_tests::gpu;
use super::{Launch, MishApp};
use crate::i18n::Lang;
use crate::session::Session;
use egui::{Event, Modifiers, Pos2, Vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use mish_core::layer::{Layer, LayerKind, props};
use mish_core::project::{CompSettings, MotionBlur};
use mish_core::property::{Keyframe, Property, path};
use mish_core::time::{FLICKS_PER_SECOND, FrameRate};
use mish_core::{Command, Id, Time, Value};

pub(super) const COMP: Id = Id(1);
pub(super) const BOX: Id = Id(2);
pub(super) const OTHER: Id = Id(3);

pub(super) fn tr(name: &str) -> Vec<String> {
    path(&[props::TRANSFORM, name])
}

fn frame(n: i64) -> Time {
    FrameRate::FPS_25.frame_to_time(n)
}

/// A solid with its anchor point in the middle, which is at `at`.
pub(super) fn solid(name: &str, size: [u32; 2], at: [f64; 2]) -> Layer {
    let mut l = Layer::new(
        name,
        LayerKind::Solid {
            color: [0.9, 0.3, 0.2, 1.0],
            width: size[0],
            height: size[1],
        },
        Time::ZERO,
        Time(2 * FLICKS_PER_SECOND),
    );
    let middle = [f64::from(size[0]) / 2.0, f64::from(size[1]) / 2.0, 0.0];
    l.props
        .insert(&tr(props::ANCHOR), Property::spatial(Value::Vec3(middle)));
    l.props.insert(
        &tr(props::POSITION),
        Property::spatial(Value::Vec3([at[0], at[1], 0.0])),
    );
    l
}

/// 200×100 in the middle of the composition.
pub(super) fn the_box() -> Layer {
    solid("Box", [200, 100], [320.0, 180.0])
}

/// Its position goes from (120, 180) through (320, 180) to (520, 180).
pub(super) fn the_moving_box() -> Layer {
    let mut l = the_box();
    let mut p = Property::spatial(Value::Vec3([320.0, 180.0, 0.0]));
    for (f, x) in [(0, 120.0), (20, 320.0), (40, 520.0)] {
        p.set_key(Keyframe::linear(frame(f), Value::Vec3([x, 180.0, 0.0]), 1));
    }
    l.props.insert(&tr(props::POSITION), p);
    l
}

pub(super) struct Bench {
    pub(super) h: Harness<'static, MishApp>,
    /// Where the composition's corner is on screen, and points per composition pixel.
    origin: Pos2,
    pub(super) scale: Vec2,
}

impl Bench {
    /// A window with a 640×360 composition; the first layer is on top. `Box` has to be
    /// among them, unturned: the view is measured on its handles, then nothing is
    /// selected.
    pub(super) fn new(layers: Vec<(Id, Layer)>) -> Bench {
        let mut s = Session::untitled();
        s.apply_in(
            Command::AddComp {
                id: COMP,
                name: "Main".into(),
                parent: None,
                settings: CompSettings {
                    width: 640,
                    height: 360,
                    pixel_aspect: [1, 1],
                    frame_rate: FrameRate::FPS_25,
                    duration: Time(2 * FLICKS_PER_SECOND),
                    start_time: Time::ZERO,
                    background: [0.0; 3],
                    motion_blur: MotionBlur::default(),
                },
            },
            None,
        );
        // From the bottom up, so give a parent after its children.
        for (id, layer) in layers.into_iter().rev() {
            s.apply_in(
                Command::AddLayer {
                    comp: COMP,
                    id,
                    index: 0,
                    layer: Box::new(layer),
                },
                None,
            );
        }
        let mut h = Harness::builder()
            .with_size(egui::vec2(1440.0, 900.0))
            // Fonts of the computer have names in any letters.
            .allow_missing_glyphs()
            .wgpu()
            .build_eframe(|cc| {
                MishApp::new(
                    cc,
                    Launch {
                        session: Some(s),
                        adapter: "test".into(),
                        lang: Some(Lang::En),
                        ..Launch::default()
                    },
                )
            });
        h.run_steps(3);
        let mut b = Bench {
            h,
            origin: Pos2::ZERO,
            scale: Vec2::splat(1.0),
        };
        b.go_to(20);
        b.select(&[BOX]);
        let left = b.at("Resize Box (left)");
        let right = b.at("Resize Box (right)");
        b.scale = Vec2::splat((right.x - left.x) / 200.0);
        b.origin = left - Vec2::new(220.0, 180.0) * b.scale;
        assert!(b.scale.x > 0.2, "the view is too small: {}", b.scale);
        b.select(&[]);
        b.go_to(0);
        b
    }

    pub(super) fn go_to(&mut self, f: i64) {
        self.h.state_mut().times.insert(COMP, f);
        self.h.run_steps(2);
    }

    pub(super) fn select(&mut self, ids: &[Id]) {
        let st = self.h.state_mut().timelines.entry(COMP).or_default();
        st.selected = ids.iter().copied().collect();
        self.h.run_steps(2);
    }

    pub(super) fn selected(&self) -> Vec<Id> {
        self.h
            .state()
            .timelines
            .get(&COMP)
            .map(|t| t.selected.iter().copied().collect())
            .unwrap_or_default()
    }

    /// The middle of a control.
    pub(super) fn at(&self, label: &str) -> Pos2 {
        self.h.get_by_label(label).rect().center()
    }

    /// A composition point on screen.
    pub(super) fn screen(&self, x: f64, y: f64) -> Pos2 {
        self.origin + Vec2::new(x as f32, y as f32) * self.scale
    }

    pub(super) fn click(&mut self, at: Pos2, m: Modifiers) {
        self.h.event(Event::ModifiersChanged(m));
        self.h.hover_at(at);
        self.h.drag_at(at);
        self.h.drop_at(at);
        self.h.event(Event::ModifiersChanged(Modifiers::NONE));
        self.h.step();
        self.h.run_steps(2);
    }

    /// Press at `from`, go to `to` in steps, let go.
    pub(super) fn drag(&mut self, from: Pos2, to: Pos2, m: Modifiers) {
        self.h.event(Event::ModifiersChanged(m));
        self.h.hover_at(from);
        self.h.drag_at(from);
        for k in 1..=8 {
            self.h.hover_at(from + (to - from) * (k as f32 / 8.0));
        }
        self.h.drop_at(to);
        self.h.event(Event::ModifiersChanged(Modifiers::NONE));
        self.h.step();
        self.h.run_steps(2);
    }

    pub(super) fn undo(&mut self) {
        self.h.key_press_modifiers(Modifiers::COMMAND, egui::Key::Z);
        self.h.run_steps(3);
    }

    pub(super) fn prop(&self, id: Id, name: &str) -> Property {
        self.h
            .state()
            .session
            .as_ref()
            .and_then(|s| s.doc.project().comp(COMP))
            .and_then(|c| c.layers.get(&id))
            .and_then(|l| l.props.get(&tr(name)))
            .cloned()
            .expect("property")
    }

    #[track_caller]
    pub(super) fn assert_value(&self, id: Id, name: &str, want: &[f64]) {
        close(&self.prop(id, name).value.components(), want, name);
    }

    #[track_caller]
    pub(super) fn assert_key(&self, index: usize, want: &[f64]) {
        let p = self.prop(BOX, props::POSITION);
        close(&p.keys[index].value.components(), want, "key");
    }
}

/// Within a tenth of a pixel: the pointer's position is f32 points.
#[track_caller]
fn close(got: &[f64], want: &[f64], what: &str) {
    assert_eq!(got.len(), want.len(), "{what}: {got:?}");
    assert!(
        got.iter().zip(want).all(|(a, b)| (a - b).abs() < 0.1),
        "{what}: {got:?}, expected {want:?}"
    );
}

#[test]
fn a_click_picks_the_topmost_layer_that_can_be_picked() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut hidden = solid("Hidden", [200, 100], [320.0, 180.0]);
    hidden.switches.visible = false;
    let mut locked = solid("Locked", [200, 100], [320.0, 180.0]);
    locked.switches.lock = true;
    let mut b = Bench::new(vec![
        (Id(4), hidden),
        (Id(5), locked),
        (BOX, the_box()),
        (OTHER, solid("Other", [400, 200], [320.0, 180.0])),
    ]);
    let (on_box, on_other) = (b.screen(300.0, 170.0), b.screen(150.0, 180.0));
    b.click(on_box, Modifiers::NONE);
    assert_eq!(b.selected(), [BOX], "past the hidden and the locked one");
    b.click(on_other, Modifiers::SHIFT);
    assert_eq!(b.selected(), [BOX, OTHER], "Shift adds");
    b.click(on_other, Modifiers::COMMAND);
    assert_eq!(b.selected(), [BOX], "a second time takes it out");
    b.click(b.screen(20.0, 20.0), Modifiers::SHIFT);
    assert_eq!(b.selected(), [BOX], "Shift on nothing keeps the selection");
    b.click(b.screen(20.0, 20.0), Modifiers::NONE);
    assert!(b.selected().is_empty(), "a click on nothing clears it");
}

#[test]
fn a_drag_moves_layers_in_one_undo_step() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(vec![
        (BOX, the_box()),
        (OTHER, solid("Other", [100, 60], [80.0, 60.0])),
    ]);
    // Not selected yet: the drag picks it. Off the middle, where the anchor point is.
    let from = b.screen(270.0, 160.0);
    b.drag(from, b.screen(310.0, 190.0), Modifiers::NONE);
    assert_eq!(b.selected(), [BOX]);
    b.assert_value(BOX, props::POSITION, &[360.0, 210.0, 0.0]);
    b.undo();
    b.assert_value(BOX, props::POSITION, &[320.0, 180.0, 0.0]);

    // Shift keeps the move on the longer axis.
    b.drag(from, b.screen(330.0, 180.0), Modifiers::SHIFT);
    b.assert_value(BOX, props::POSITION, &[380.0, 180.0, 0.0]);
    b.undo();

    // Both selected: both move, and one undo brings both back.
    b.select(&[BOX, OTHER]);
    b.drag(from, b.screen(290.0, 170.0), Modifiers::NONE);
    b.assert_value(BOX, props::POSITION, &[340.0, 190.0, 0.0]);
    b.assert_value(OTHER, props::POSITION, &[100.0, 70.0, 0.0]);
    b.undo();
    b.assert_value(BOX, props::POSITION, &[320.0, 180.0, 0.0]);
    b.assert_value(OTHER, props::POSITION, &[80.0, 60.0, 0.0]);
}

#[test]
fn a_child_follows_the_pointer_whatever_its_parent_does() {
    let Some(_turn) = gpu() else {
        return;
    };
    // The parent is turned by 90° and twice as large.
    let mut parent = solid("Other", [20, 20], [320.0, 180.0]);
    parent
        .props
        .insert(&tr(props::ROTATION_Z), Property::new(Value::Scalar(90.0)));
    parent.props.insert(
        &tr(props::SCALE),
        Property::new(Value::Vec3([200.0, 200.0, 100.0])),
    );
    let mut child = solid("Child", [40, 40], [10.0, 40.0]);
    child.parent = Some(OTHER);
    let mut b = Bench::new(vec![(Id(4), child), (OTHER, parent), (BOX, the_box())]);
    // Its middle: (10, 40) from the parent's anchor (10, 10), so 60 to the left.
    let from = b.screen(270.0, 170.0);
    b.drag(
        from,
        from + Vec2::new(40.0, 20.0) * b.scale,
        Modifiers::NONE,
    );
    assert_eq!(b.selected(), [Id(4)]);
    // Right by 40 on screen is up by 20 in the parent, down by 20 is right by 10.
    b.assert_value(Id(4), props::POSITION, &[20.0, 20.0, 0.0]);
}

#[test]
fn handles_scale_around_the_anchor_point() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    b.select(&[BOX]);
    let right = b.at("Resize Box (right)");
    b.drag(right, b.screen(470.0, 230.0), Modifiers::NONE);
    b.assert_value(BOX, props::SCALE, &[150.0, 100.0, 100.0]);
    // The handle is where the pointer left it.
    close(
        &[f64::from(b.at("Resize Box (right)").x)],
        &[f64::from(b.screen(470.0, 0.0).x)],
        "handle",
    );
    b.undo();
    b.assert_value(BOX, props::SCALE, &[100.0, 100.0, 100.0]);

    let corner = b.at("Resize Box (bottom right)");
    b.drag(corner, b.screen(370.0, 280.0), Modifiers::NONE);
    b.assert_value(BOX, props::SCALE, &[50.0, 200.0, 100.0]);
    b.undo();
    // Shift keeps the aspect: along the diagonal, whatever the pointer does across it.
    let along = Vec2::new(50.0, 25.0);
    let across = Vec2::new(-10.0, 20.0);
    b.drag(
        corner,
        corner + (along + across) * b.scale,
        Modifiers::SHIFT,
    );
    b.assert_value(BOX, props::SCALE, &[150.0, 150.0, 100.0]);
    b.undo();
    // Past the anchor point the layer is mirrored.
    b.drag(right, b.screen(220.0, 180.0), Modifiers::NONE);
    b.assert_value(BOX, props::SCALE, &[-100.0, 100.0, 100.0]);
}

#[test]
fn dragging_outside_a_corner_turns_the_layer() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    b.select(&[BOX]);
    let centre = b.screen(320.0, 180.0);
    // Clear of the corner's own handle, which lies over the middle of the turning area.
    let corner = b.at("Resize Box (top right)");
    let from = corner + (corner - centre).normalized() * 14.0;
    let turned =
        |deg: f32| centre + egui::emath::Rot2::from_angle(deg.to_radians()) * (from - centre);
    b.drag(from, turned(30.0), Modifiers::NONE);
    b.assert_value(BOX, props::ROTATION_Z, &[30.0]);
    b.undo();
    b.assert_value(BOX, props::ROTATION_Z, &[0.0]);
    b.drag(from, turned(80.0), Modifiers::SHIFT);
    b.assert_value(BOX, props::ROTATION_Z, &[90.0]);
}

#[test]
fn a_turn_goes_past_half_a_circle() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    b.select(&[BOX]);
    let centre = b.screen(320.0, 180.0);
    let corner = b.at("Resize Box (top right)");
    let from = corner + (corner - centre).normalized() * 14.0;
    b.h.hover_at(from);
    b.h.drag_at(from);
    // Around the centre by 450°, a step at a time.
    for k in 1..=45 {
        let rot = egui::emath::Rot2::from_angle((k as f32 * 10.0).to_radians());
        b.h.hover_at(centre + rot * (from - centre));
    }
    b.h.step();
    b.h.drop_at(centre + egui::emath::Rot2::from_angle(90f32.to_radians()) * (from - centre));
    b.h.step();
    b.h.run_steps(2);
    b.assert_value(BOX, props::ROTATION_Z, &[450.0]);
}

#[test]
fn a_fast_release_keeps_the_last_move() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    let from = b.screen(270.0, 160.0);
    b.h.hover_at(from);
    b.h.drag_at(from);
    b.h.hover_at(b.screen(290.0, 160.0));
    b.h.step();
    // The last move and the release reach the window in one frame.
    let to = b.screen(330.0, 160.0);
    let events = &mut b.h.input_mut().events;
    events.push(Event::PointerMoved(to));
    events.push(Event::PointerButton {
        pos: to,
        button: egui::PointerButton::Primary,
        pressed: false,
        modifiers: Modifiers::NONE,
    });
    b.h.step();
    b.h.run_steps(2);
    b.assert_value(BOX, props::POSITION, &[380.0, 180.0, 0.0]);
    b.undo();
    b.assert_value(BOX, props::POSITION, &[320.0, 180.0, 0.0]);
}

#[test]
fn an_animated_layer_gets_a_key_at_the_current_time() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(vec![(BOX, the_moving_box())]);
    b.go_to(10);
    b.select(&[BOX]);
    // Half way to the second key: the middle is at (220, 180).
    let from = b.screen(180.0, 160.0);
    b.drag(from, b.screen(180.0, 220.0), Modifiers::NONE);
    let p = b.prop(BOX, props::POSITION);
    assert_eq!(p.keys.len(), 4);
    assert_eq!(p.keys[1].time, frame(10));
    b.assert_key(1, &[220.0, 240.0, 0.0]);
    b.undo();
    assert_eq!(b.prop(BOX, props::POSITION).keys.len(), 3);
}

#[test]
fn path_keys_and_tangents_drag() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(vec![(BOX, the_moving_box())]);
    b.select(&[BOX]);
    let key = b.at("Path keyframe of Box at frame 20");
    close(
        &[f64::from(key.x), f64::from(key.y)],
        &[
            f64::from(b.screen(320.0, 180.0).x),
            f64::from(b.screen(320.0, 180.0).y),
        ],
        "the key is on the path",
    );
    // The key moves in space, not in time.
    b.drag(key, b.screen(350.0, 100.0), Modifiers::NONE);
    b.assert_key(1, &[350.0, 100.0, 0.0]);
    assert_eq!(b.prop(BOX, props::POSITION).keys[1].time, frame(20));
    b.undo();
    b.assert_key(1, &[320.0, 180.0, 0.0]);

    // Alt pulls tangents out, opposite each other.
    b.drag(key, b.screen(380.0, 240.0), Modifiers::ALT);
    let k = b.prop(BOX, props::POSITION).keys[1].clone();
    close(&k.spatial_out, &[60.0, 60.0, 0.0], "outgoing tangent");
    close(&k.spatial_in, &[-60.0, -60.0, 0.0], "incoming tangent");
    b.assert_key(1, &[320.0, 180.0, 0.0]);

    // Pulling the incoming one keeps the path smooth.
    let handle = b.at("Incoming tangent of Box at frame 20");
    b.drag(handle, b.screen(240.0, 180.0), Modifiers::NONE);
    let k = b.prop(BOX, props::POSITION).keys[1].clone();
    close(&k.spatial_in, &[-80.0, 0.0, 0.0], "incoming tangent");
    close(&k.spatial_out, &[80.0, 0.0, 0.0], "outgoing tangent");
    b.undo();
    let k = b.prop(BOX, props::POSITION).keys[1].clone();
    close(&k.spatial_in, &[-60.0, -60.0, 0.0], "undone");
}

#[test]
fn a_locked_layer_stays_put() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut l = the_moving_box();
    l.switches.lock = true;
    // Measured on another box of the same size and place.
    let mut b = Bench::new(vec![(OTHER, l), (BOX, the_box())]);
    b.select(&[OTHER]);
    assert!(b.h.query_by_label("Resize Box (right)").is_none());
    let before = b.prop(OTHER, props::POSITION);
    // At frame 0 its middle is at (120, 180), clear of the other one.
    let from = b.screen(60.0, 160.0);
    b.drag(from, b.screen(60.0, 220.0), Modifiers::NONE);
    assert_eq!(b.prop(OTHER, props::POSITION), before);
}

/// How far a point on screen is from where it should be, in points.
#[track_caller]
fn near(got: Pos2, want: Pos2, what: &str) {
    assert!((got - want).length() < 1.0, "{what}: {got:?}, not {want:?}");
}

/// The corners of a text by the names of their handles, each with the one across from it.
const CORNERS: [(&str, &str); 4] = [
    ("top left", "bottom right"),
    ("top right", "bottom left"),
    ("bottom right", "top left"),
    ("bottom left", "top right"),
];

fn handle_of_line(b: &Bench, name: &str) -> Pos2 {
    b.at(&format!("Resize Line ({name})"))
}

fn layer_of_line(b: &Bench) -> Layer {
    let s = b.h.state().session.as_ref().expect("session");
    let c = s.doc.project().comp(COMP).expect("comp");
    c.layers.get(&OTHER).expect("the line").clone()
}

fn text_value(l: &Layer, name: &str) -> Option<Value> {
    let p = l.props.get(&path(&[props::TEXT, name]))?;
    Some(p.value.clone())
}

fn size_of_line(b: &Bench) -> f64 {
    match text_value(&layer_of_line(b), props::FONT_SIZE) {
        Some(Value::Scalar(v)) => v,
        other => panic!("{other:?}"),
    }
}

/// The anchor point of a text is at its first letter, on the line: next to some of the
/// handles. Pulling one of those a little must not blow the text up.
#[test]
fn a_text_grows_with_its_corner_and_keeps_its_form() {
    let Some(_turn) = gpu() else {
        return;
    };
    for turned in [0.0, 45.0] {
        let line = super::writing_tests::line("Hello", turned);
        let mut b = Bench::new(vec![(OTHER, line), (BOX, the_box())]);
        b.select(&[OTHER]);
        for (name, across) in CORNERS {
            let (from, fixed) = (handle_of_line(&b, name), handle_of_line(&b, across));
            // Half as large again, along the diagonal.
            let to = fixed + (from - fixed) * 1.5;
            b.drag(from, to, Modifiers::NONE);
            // The letters are larger, in points; the layer is not scaled.
            assert_eq!(size_of_line(&b), 60.0, "{name}, {turned}°");
            b.assert_value(OTHER, props::SCALE, &[100.0, 100.0, 100.0]);
            near(handle_of_line(&b, name), to, "the handle is at the pointer");
            near(handle_of_line(&b, across), fixed, "the one across stays");
            b.undo();
            assert_eq!(size_of_line(&b), 40.0);
            b.assert_value(OTHER, props::POSITION, &[100.0, 100.0, 0.0]);

            // Straight down the 45° of the screen, away from the text: larger, by about as
            // much as the pointer went, and still with its form.
            let away = Vec2::new(
                (from.x - fixed.x).signum() * 30.0,
                (from.y - fixed.y).signum() * 30.0,
            );
            b.drag(from, from + away, Modifiers::NONE);
            let size = size_of_line(&b);
            assert!((42.0..100.0).contains(&size), "{name}, {turned}°: {size}");
            b.undo();
        }
    }
}

#[test]
fn a_text_is_stretched_by_its_edges_and_with_shift() {
    let Some(_turn) = gpu() else {
        return;
    };
    let line = super::writing_tests::line("Hello", 0.0);
    let mut b = Bench::new(vec![(OTHER, line), (BOX, the_box())]);
    b.select(&[OTHER]);
    for (name, across, want) in [
        ("left", "right", [150.0, 100.0, 100.0]),
        ("right", "left", [150.0, 100.0, 100.0]),
        ("top", "bottom", [100.0, 150.0, 100.0]),
        ("bottom", "top", [100.0, 150.0, 100.0]),
    ] {
        let (from, fixed) = (handle_of_line(&b, name), handle_of_line(&b, across));
        b.drag(from, fixed + (from - fixed) * 1.5, Modifiers::NONE);
        b.assert_value(OTHER, props::SCALE, &want);
        near(handle_of_line(&b, across), fixed, "the edge across stays");
        b.undo();
    }
    // Shift lets a corner go where it likes.
    let (from, fixed) = (
        handle_of_line(&b, "bottom right"),
        handle_of_line(&b, "top left"),
    );
    let to = fixed + (from - fixed) * Vec2::new(1.5, 2.0);
    b.drag(from, to, Modifiers::SHIFT);
    b.assert_value(OTHER, props::SCALE, &[150.0, 200.0, 100.0]);
    near(handle_of_line(&b, "bottom right"), to, "the handle");
}

/// Where the place or the size of a text is animated, scaling leaves its place alone: a key
/// or a value of it would change what is seen at other times.
#[test]
fn scaling_an_animated_text_does_not_move_it() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut line = super::writing_tests::line("Hello", 0.0);
    let mut scale = Property::new(Value::Vec3([100.0; 3]));
    scale.set_key(Keyframe::linear(frame(0), Value::Vec3([100.0; 3]), 3));
    line.props.insert(&tr(props::SCALE), scale);
    let mut b = Bench::new(vec![(OTHER, line), (BOX, the_box())]);
    b.go_to(10);
    b.select(&[OTHER]);
    let place = b.prop(OTHER, props::POSITION);
    let (from, fixed) = (
        handle_of_line(&b, "bottom left"),
        handle_of_line(&b, "top right"),
    );
    b.drag(from, fixed + (from - fixed) * 1.5, Modifiers::NONE);
    assert_eq!(b.prop(OTHER, props::POSITION), place);
    let keys = b.prop(OTHER, props::SCALE).keys;
    assert_eq!(keys.len(), 2);
    close(&keys[1].value.components(), &[150.0, 150.0, 100.0], "scale");
}

/// A handle can be taken beside its middle: the layer must not jump by that much.
#[test]
fn a_handle_taken_beside_its_middle_does_not_jump() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut b = Bench::new(vec![(BOX, the_box())]);
    b.select(&[BOX]);
    let from = b.at("Resize Box (right)") + Vec2::new(4.0, 0.0);
    b.drag(from, from + Vec2::new(50.0, 0.0) * b.scale, Modifiers::NONE);
    b.assert_value(BOX, props::SCALE, &[150.0, 100.0, 100.0]);
}

/// Everything in a text that is measured in pixels grows with its letters, so that it breaks
/// into the same lines and looks the same, only larger.
#[test]
fn what_belongs_to_a_text_grows_with_it() {
    let Some(_turn) = gpu() else {
        return;
    };
    let mut line = super::writing_tests::line("Small and LARGE letters in a box", 0.0);
    for (name, v) in [
        (props::BOX_SIZE, Value::Vec2([200.0, 0.0])),
        (props::BOX_POSITION, Value::Vec2([-20.0, -10.0])),
        (props::LEADING, Value::Scalar(50.0)),
        (props::TRACKING, Value::Scalar(30.0)),
    ] {
        line.props
            .insert(&path(&[props::TEXT, name]), Property::new(v));
    }
    let LayerKind::Text { letters, .. } = &mut line.kind else {
        panic!("a text");
    };
    letters.set(10..15, props::FONT_SIZE, Some(&Value::Scalar(20.0)));
    let lines = |l: &Layer| {
        let LayerKind::Text { text, .. } = &l.kind else {
            panic!("a text");
        };
        let laid = mish_text::layout(text, &mish_render::text_style(l, Time::ZERO));
        laid.lines.len()
    };
    let mut b = Bench::new(vec![(OTHER, line), (BOX, the_box())]);
    b.select(&[OTHER]);
    let before = layer_of_line(&b);
    let (from, fixed) = (
        handle_of_line(&b, "bottom right"),
        handle_of_line(&b, "top left"),
    );
    b.drag(from, fixed + (from - fixed) * 1.5, Modifiers::NONE);
    let l = layer_of_line(&b);
    assert_eq!(size_of_line(&b), 60.0);
    for (name, want) in [
        (props::BOX_SIZE, Value::Vec2([300.0, 0.0])),
        (props::BOX_POSITION, Value::Vec2([-30.0, -15.0])),
        (props::LEADING, Value::Scalar(75.0)),
        // In thousandths of the size.
        (props::TRACKING, Value::Scalar(30.0)),
    ] {
        assert_eq!(text_value(&l, name), Some(want), "{name}");
    }
    let LayerKind::Text { letters, .. } = &l.kind else {
        panic!("a text");
    };
    let own = letters.at(12).and_then(|o| o.get(props::FONT_SIZE));
    assert_eq!(own, Some(&Value::Scalar(30.0)));
    assert_eq!(lines(&l), lines(&before));
    near(handle_of_line(&b, "top left"), fixed, "the one across");
    // All of it is one step.
    b.undo();
    assert_eq!(layer_of_line(&b), before);

    // Smaller than a point it does not get, and it does not turn over.
    b.drag(from, fixed + (fixed - from) * 0.5, Modifiers::NONE);
    assert_eq!(size_of_line(&b), 1.0);
}

/// A mask has pixels of its own, which would not grow with the letters: then the layer is
/// scaled as a whole.
#[test]
fn a_text_with_a_mask_is_scaled_with_it() {
    let Some(_turn) = gpu() else {
        return;
    };
    let line = super::writing_tests::line("Hello", 0.0);
    let mut b = Bench::new(vec![(OTHER, line), (BOX, the_box())]);
    let mask = mish_core::drawing::Mask::new(Id(50), "Mask");
    let rect = mish_core::value::BezierPath {
        vertices: vec![[0.0, -40.0], [80.0, -40.0], [80.0, 20.0], [0.0, 20.0]],
        in_tangents: vec![[0.0; 2]; 4],
        out_tangents: vec![[0.0; 2]; 4],
        closed: true,
        ..Default::default()
    };
    let add = Command::AddMask {
        at: mish_core::command::LayerRef {
            comp: COMP,
            layer: OTHER,
        },
        index: 0,
        mask,
        props: mish_core::drawing::Mask::props(rect),
    };
    let s = b.h.state_mut().session.as_mut().expect("session");
    s.apply_in(add, None);
    b.select(&[OTHER]);
    let (from, fixed) = (
        handle_of_line(&b, "bottom right"),
        handle_of_line(&b, "top left"),
    );
    b.drag(from, fixed + (from - fixed) * 1.5, Modifiers::NONE);
    assert_eq!(size_of_line(&b), 40.0);
    b.assert_value(OTHER, props::SCALE, &[150.0, 150.0, 100.0]);
}
