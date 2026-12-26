// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use egui_kittest::Harness;
use egui_kittest::kittest::Queryable;
use mish_core::layer::{BlendMode, LayerKind};
use mish_core::project::{CompSettings, MotionBlur};
use mish_core::property::Keyframe;
use mish_core::time::FLICKS_PER_SECOND;
use mish_core::value::Value;
use mish_core::{Doc, Project};

const COMP: Id = Id(100);

struct World {
    doc: Doc,
    st: TimelineState,
    frame: i64,
    /// Where the timeline was laid out, for the test to aim at.
    area: Rect,
    run: Option<Action>,
    columns: crate::settings::Columns,
    waves: crate::waveforms::Waveforms,
}

fn world(layers: usize) -> World {
    let mut doc = Doc::new(Project::new());
    doc.apply(Command::AddComp {
        id: COMP,
        name: "Main".into(),
        parent: None,
        settings: CompSettings {
            width: 640,
            height: 360,
            pixel_aspect: [1, 1],
            frame_rate: FrameRate::FPS_25,
            duration: Time(4 * FLICKS_PER_SECOND),
            start_time: Time::ZERO,
            background: [0.0; 3],
            motion_blur: MotionBlur::default(),
        },
    })
    .expect("comp");
    for i in 0..layers {
        let l = Layer::new(
            format!("Layer {}", i + 1),
            LayerKind::Null,
            Time::ZERO,
            Time(2 * FLICKS_PER_SECOND),
        );
        doc.apply(Command::AddLayer {
            comp: COMP,
            id: Id(i as u64 + 1),
            index: i,
            layer: Box::new(l),
        })
        .expect("layer");
    }
    World {
        doc,
        st: TimelineState {
            snap: false,
            ..TimelineState::default()
        },
        frame: 0,
        area: Rect::NOTHING,
        run: None,
        columns: Default::default(),
        waves: crate::waveforms::Waveforms::new(egui::Context::default()),
    }
}

fn harness(w: World) -> Harness<'static, World> {
    Harness::builder()
        .with_size(Vec2::new(1180.0, 420.0))
        // As fast as a screen, for double clicks.
        .with_step_dt(1.0 / 60.0)
        .build_ui_state(
            |ui, w: &mut World| {
                w.area = ui.available_rect_before_wrap();
                let project = w.doc.project().clone();
                let Some(comp) = project.comp(COMP) else {
                    return;
                };
                let mut edits = Vec::new();
                show(
                    ui,
                    &mut w.st,
                    Ctx {
                        project: &project,
                        comp_id: COMP,
                        comp,
                        frame: &mut w.frame,
                        edits: &mut edits,
                        keymap: &Keymap::default(),
                        can_paste: false,
                        columns: &mut w.columns,
                        waves: &mut w.waves,
                        style: Default::default(),
                        run: &mut w.run,
                        apply: &mut None,
                        cached: &[],
                        times: Default::default(),
                    },
                );
                for (cmd, gesture) in edits {
                    let what = format!("{cmd:?}");
                    if let Err(e) = w.doc.apply_in(cmd, gesture) {
                        panic!("{e:?}: {what}");
                    }
                }
            },
            w,
        )
}

/// The x of a frame and the y of a row, from the same geometry `show` uses.
fn aim(w: &World, frame: f64, row: usize) -> egui::Pos2 {
    let a = w.area;
    let list_w = columns::layout(a.width(), &w.columns).width;
    let left = a.left() + list_w + 1.0;
    let ppf = w.st.px_per_frame;
    let x = left + ((frame - w.st.start) as f32) * ppf;
    let y = a.top() + RULER + row as f32 * ROW + ROW / 2.0 - w.st.scroll;
    pos2(x, y)
}

fn drag(h: &mut Harness<'_, World>, from: egui::Pos2, to: egui::Pos2) {
    h.hover_at(from);
    h.step();
    h.drag_at(from);
    h.step();
    for k in 1..=6 {
        h.hover_at(from + (to - from) * (k as f32 / 6.0));
        h.step();
    }
    h.drop_at(to);
    h.step();
    h.step();
}

#[test]
fn dragging_a_bar_moves_the_layer_as_one_undo_step() {
    let mut h = harness(world(3));
    h.run_steps(2);
    let steps_before = h.state().doc.undo_labels().count();
    let w = h.state();
    let (from, to) = (aim(w, 20.0, 1), aim(w, 32.0, 1));
    drag(&mut h, from, to);
    let w = h.state();
    let l = &w.doc.project().comp(COMP).expect("comp").layers[&Id(2)];
    let fr = FrameRate::FPS_25;
    assert_eq!(fr.time_to_frame(l.in_point), 12, "moved by 12 frames");
    assert_eq!(fr.time_to_frame(l.out_point), 62);
    assert_eq!(fr.time_to_frame(l.start_time), 12);
    assert_eq!(
        w.doc.undo_labels().count(),
        steps_before + 1,
        "one undo step"
    );
    assert!(
        w.st.selected.contains(&Id(2)),
        "the dragged layer is selected"
    );
}

fn frames(w: &World, id: u64) -> [i64; 3] {
    let l = &w.doc.project().comp(COMP).expect("comp").layers[&Id(id)];
    [l.in_point, l.out_point, l.start_time].map(|t| FrameRate::FPS_25.time_to_frame(t))
}

fn order(w: &World) -> Vec<u64> {
    let c = w.doc.project().comp(COMP).expect("comp");
    c.order.iter().map(|id| id.0).collect()
}

fn lock(w: &mut World, id: u64) {
    w.doc
        .apply(Command::SetSwitch {
            at: LayerRef {
                comp: COMP,
                layer: Id(id),
            },
            switch: Switch::Lock,
            on: true,
        })
        .expect("lock");
}

#[test]
fn selected_layers_move_and_trim_together() {
    let mut w = world(5);
    lock(&mut w, 4);
    w.st.selected = [Id(1), Id(2), Id(4)].into();
    let mut h = harness(w);
    h.run_steps(2);
    let steps_before = h.state().doc.undo_labels().count();
    let w = h.state();
    let (from, to) = (aim(w, 20.0, 1), aim(w, 30.0, 1));
    drag(&mut h, from, to);
    let moved: Vec<[i64; 3]> = (1..=5).map(|id| frames(h.state(), id)).collect();
    let (stays, along) = ([0, 50, 0], [10, 60, 10]);
    assert_eq!(moved, [along, along, stays, stays, stays], "4 is locked");
    assert_eq!(h.state().doc.undo_labels().count(), steps_before + 1);
    // The ends too, both by the same number of frames.
    let w = h.state();
    let (from, to) = (aim(w, 59.7, 0), aim(w, 49.7, 0));
    drag(&mut h, from, to);
    assert_eq!(frames(h.state(), 1), [10, 50, 10]);
    assert_eq!(frames(h.state(), 2), [10, 50, 10]);
    // A layer that is not selected goes alone, and is selected then.
    let w = h.state();
    let (from, to) = (aim(w, 20.0, 4), aim(w, 25.0, 4));
    drag(&mut h, from, to);
    assert_eq!(frames(h.state(), 5), [5, 55, 5]);
    assert_eq!(frames(h.state(), 1), [10, 50, 10]);
    assert_eq!(h.state().st.selected, [Id(5)].into());
}

#[test]
fn composition_layers_open_and_sources_are_replaced() {
    let mut w = solids(2);
    let inner = w.doc.project().peek_id();
    let settings = w.doc.project().comp(COMP).expect("comp").settings.clone();
    for c in [
        Command::AddComp {
            id: inner,
            name: "Inner".into(),
            parent: None,
            settings,
        },
        Command::SetLayerKind {
            at: at(2),
            kind: LayerKind::Comp { item: inner },
        },
    ] {
        w.doc.apply(c).expect("applies");
    }
    let mut h = harness(w);
    h.run_steps(2);
    let bar = aim(h.state(), 20.0, 0);
    double_click(&mut h, bar);
    assert_eq!(h.state_mut().run.take(), None, "a solid has no inside");
    let bar = aim(h.state(), 20.0, 1);
    double_click(&mut h, bar);
    assert_eq!(h.state_mut().run.take(), Some(Action::OpenLayer));

    // Room for the whole menu.
    h.set_size(Vec2::new(1180.0, 900.0));
    h.run_steps(2);
    let name = name_at(h.state(), 0);
    h.hover_at(name);
    h.step();
    for pressed in [true, false] {
        h.event(egui::Event::PointerButton {
            pos: name,
            button: egui::PointerButton::Secondary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    h.run_steps(3);
    click(&mut h, "Replace Source");
    assert!(h.query_by_label("Main").is_none(), "not the one it is in");
    click(&mut h, "Inner");
    assert_eq!(layer(&h, 1).kind, LayerKind::Comp { item: inner });
    assert_eq!(layer(&h, 1).name, "Layer 1", "its own name stays");
}

/// Markers of the composition by frame, with their comments.
fn marks(h: &Harness<'_, World>) -> Vec<(i64, String, u8)> {
    let c = h.state().doc.project().comp(COMP).expect("comp");
    let frame = |t| FrameRate::FPS_25.time_to_frame(t);
    c.markers
        .iter()
        .map(|m| (frame(m.time), m.comment.clone(), m.label))
        .collect()
}

#[test]
fn markers_are_dragged_named_and_removed() {
    let mut w = world(2);
    let fr = FrameRate::FPS_25;
    for f in [10, 30] {
        let comp = w.doc.project().comp(COMP).expect("comp").clone();
        let cmd = mark(COMP, &comp, &mut w.st, fr.frame_to_time(f), true);
        w.doc.apply(cmd.expect("a marker")).expect("applies");
    }
    w.st.selected.insert(Id(2));
    let comp = w.doc.project().comp(COMP).expect("comp").clone();
    let cmd = mark(COMP, &comp, &mut w.st, fr.frame_to_time(20), false);
    w.doc.apply(cmd.expect("a marker")).expect("applies");
    let mut h = harness(w);
    h.run_steps(2);
    let steps = h.state().doc.undo_labels().count();
    let at = |h: &Harness<'_, World>, f: i64| {
        let name = format!("Marker at frame {f}");
        h.get_by_label(&name).rect().center()
    };
    let ppf = h.state().st.px_per_frame;
    let from = at(&h, 10);
    drag(&mut h, from, from + Vec2::new(8.0 * ppf, 0.0));
    let frames = |h: &Harness<'_, World>| marks(h).iter().map(|m| m.0).collect::<Vec<_>>();
    assert_eq!(frames(&h), [18, 30]);
    assert_eq!(h.state().doc.undo_labels().count(), steps + 1);
    assert_eq!(h.state().frame, 0, "the playhead stays");
    // The one on the layer moves on its bar, and the bar stays.
    let from = at(&h, 20);
    drag(&mut h, from, from + Vec2::new(5.0 * ppf, 0.0));
    let l = layer(&h, 2);
    assert_eq!(fr.time_to_frame(l.markers[0].time), 25);
    assert_eq!(l.in_point, Time::ZERO);

    // A click opens its window, ready for the comment; it is all one step.
    let steps = h.state().doc.undo_labels().count();
    click(&mut h, "Marker at frame 30");
    h.event(egui::Event::Text("Drop".into()));
    h.run_steps(2);
    click(&mut h, "Green");
    assert_eq!(marks(&h)[1], (30, "Drop".into(), 4));
    assert_eq!(h.state().doc.undo_labels().count(), steps + 1);
    h.key_press(egui::Key::Escape);
    h.run_steps(4);
    click(&mut h, "Marker at frame 30");
    click(&mut h, "Delete Marker");
    assert_eq!(frames(&h), [18]);
    assert_eq!(h.state().doc.undo_labels().count(), steps + 2);
}

/// The name of a row, and the line above it.
fn name_at(w: &World, row: usize) -> egui::Pos2 {
    pos2(w.area.left() + 200.0, aim(w, 0.0, row).y)
}

#[test]
fn names_drag_layers_up_and_down() {
    let mut w = world(5);
    lock(&mut w, 5);
    let mut h = harness(w);
    h.run_steps(2);
    let steps_before = h.state().doc.undo_labels().count();
    let (from, to) = (name_at(h.state(), 3), name_at(h.state(), 1));
    drag(&mut h, from, to - Vec2::new(0.0, 6.0));
    assert_eq!(order(h.state()), [1, 4, 2, 3, 5]);
    assert_eq!(h.state().st.selected, [Id(4)].into());
    assert_eq!(h.state().doc.undo_labels().count(), steps_before + 1);
    // Several, to the end; they keep their order.
    h.state_mut().st.selected = [Id(1), Id(2)].into();
    h.run_steps(2);
    let (from, to) = (name_at(h.state(), 0), name_at(h.state(), 9));
    drag(&mut h, from, to);
    assert_eq!(order(h.state()), [4, 3, 5, 1, 2]);
    // To where they are: nothing to undo.
    let (from, to) = (name_at(h.state(), 3), name_at(h.state(), 4));
    drag(&mut h, from, to + Vec2::new(0.0, 6.0));
    assert_eq!(h.state().doc.undo_labels().count(), steps_before + 2);
    // A locked layer does not go anywhere.
    let (from, to) = (name_at(h.state(), 2), name_at(h.state(), 0));
    drag(&mut h, from, to);
    assert_eq!(order(h.state()), [4, 3, 5, 1, 2]);
}

#[test]
fn escape_leaves_the_order_as_it_was() {
    let mut h = harness(world(3));
    h.run_steps(2);
    let (from, to) = (name_at(h.state(), 0), name_at(h.state(), 2));
    h.hover_at(from);
    h.step();
    h.drag_at(from);
    h.step();
    h.hover_at(to);
    h.step();
    h.step();
    assert!(matches!(h.state().st.drag, Some(Drag::Order)));
    h.key_press(egui::Key::Escape);
    h.step();
    h.drop_at(to);
    h.run_steps(2);
    assert_eq!(order(h.state()), [1, 2, 3]);
}

#[test]
fn the_list_scrolls_while_a_layer_is_dragged_past_its_end() {
    let mut h = harness(world(60));
    h.run_steps(2);
    let from = name_at(h.state(), 0);
    let end = pos2(from.x, h.state().area.bottom() - NAV - 2.0);
    h.hover_at(from);
    h.step();
    h.drag_at(from);
    h.step();
    h.hover_at(end);
    h.run_steps(400);
    h.drop_at(end);
    h.run_steps(2);
    assert_eq!(order(h.state()).last(), Some(&1), "all the way down");
}

/// A layer and its properties are one block; between blocks is where layers go.
#[test]
fn gaps_are_between_layers_not_properties() {
    let mut w = world(3);
    w.st.expanded.insert(Id(2));
    let comp = w.doc.project().comp(COMP).expect("comp").clone();
    let rows = rows(&comp, &w.st);
    let block = rows.iter().filter(|r| r.layer == Id(2)).count();
    assert!(block > 1);
    let gap = |y: f32| arrange::gap_at(&rows, y);
    assert_eq!(gap(-3.0), Some((0, 0)));
    assert_eq!(gap(0.6), Some((1, 1)));
    assert_eq!(gap(1.0 + block as f32 * 0.4), Some((1, 1)));
    assert_eq!(gap(1.0 + block as f32 * 0.6), Some((2, 1 + block)));
    assert_eq!(gap(99.0), Some((3, 2 + block)));
    assert_eq!(arrange::gap_at(&[], 1.0), None);
}

/// Solids, which have a picture, instead of null layers.
fn solids(layers: usize) -> World {
    let mut w = world(layers);
    for i in 1..=layers as u64 {
        let kind = LayerKind::Solid {
            color: [1.0; 4],
            width: 64,
            height: 36,
        };
        w.doc
            .apply(Command::SetLayerKind { at: at(i), kind })
            .expect("solid");
    }
    w.columns.modes = true;
    w
}

fn at(id: u64) -> LayerRef {
    LayerRef {
        comp: COMP,
        layer: Id(id),
    }
}

fn layer(h: &Harness<'_, World>, id: u64) -> Layer {
    let c = h.state().doc.project().comp(COMP).expect("comp");
    c.layers[&Id(id)].clone()
}

fn click(h: &mut Harness<'_, World>, label: &str) {
    h.get_by_label(label).click();
    h.run_steps(4);
}

/// Open the menu of a cell and choose an entry.
fn pick(h: &mut Harness<'_, World>, cell: &str, entry: &str) {
    click(h, cell);
    click(h, entry);
    h.key_press(egui::Key::Escape);
    h.run_steps(4);
}

#[test]
fn switches_are_for_all_selected_layers() {
    let mut w = solids(4);
    w.st.selected = [Id(1), Id(3)].into();
    let mut h = harness(w);
    h.run_steps(2);
    let steps = |h: &Harness<'_, World>| h.state().doc.undo_labels().count();
    let before = steps(&h);
    let on = |h: &Harness<'_, World>, s: Switch| -> Vec<bool> {
        (1..=4).map(|id| layer(h, id).switches.get(s)).collect()
    };
    click(&mut h, "Solo: Layer 3");
    assert_eq!(on(&h, Switch::Solo), [true, false, true, false]);
    assert_eq!(steps(&h), before + 1, "one step");
    click(&mut h, "Guide layer: Layer 2");
    assert_eq!(on(&h, Switch::Guide), [false, true, false, false]);
    assert_eq!(h.state().st.selected.len(), 2, "and they stay selected");
    click(&mut h, "Video: Layer 4");
    assert_eq!(on(&h, Switch::Visible), [true, true, true, false]);
    // Solids are silent, and only compositions collapse.
    assert!(h.query_by_label("Sound: Layer 1").is_none());
    assert!(h.query_by_label("Collapse: Layer 1").is_none());

    // The first blurred layer switches the composition's motion blur on; later ones leave
    // it as it is.
    let blur = |h: &Harness<'_, World>| {
        let c = h.state().doc.project().comp(COMP).expect("comp");
        c.settings.motion_blur.enabled
    };
    assert!(!blur(&h));
    click(&mut h, "Motion blur: Layer 2");
    assert!(blur(&h));
    click(&mut h, "Motion blur, for the layers that have it on");
    assert!(!blur(&h));
    click(&mut h, "Motion blur: Layer 1");
    assert_eq!(on(&h, Switch::MotionBlur), [true, true, true, false]);
    assert!(!blur(&h));
}

#[test]
fn modes_mattes_and_labels_are_chosen_from_menus() {
    let mut w = solids(4);
    lock(&mut w, 4);
    w.st.selected = [Id(1), Id(2), Id(4)].into();
    let mut h = harness(w);
    h.run_steps(2);
    pick(&mut h, "Blending Mode: Layer 1", "Multiply");
    let modes: Vec<BlendMode> = (1..=4).map(|id| layer(&h, id).blend_mode).collect();
    let (m, n) = (BlendMode::Multiply, BlendMode::Normal);
    assert_eq!(modes, [m, m, n, n], "the locked one stays");
    pick(
        &mut h,
        "Blending Mode: Layer 3",
        "Preserve underlying transparency",
    );
    assert!(layer(&h, 3).preserve_transparency && !layer(&h, 1).preserve_transparency);

    // The layer that becomes a matte is hidden; the way it is used can be set at once.
    let steps_before = h.state().doc.undo_labels().count();
    click(&mut h, "Track Matte: Layer 1");
    click(&mut h, "3  Layer 3");
    assert_eq!(h.state().doc.undo_labels().count(), steps_before + 1);
    assert!(!layer(&h, 3).switches.visible);
    click(&mut h, "Luma");
    click(&mut h, "Inverted");
    h.key_press(egui::Key::Escape);
    h.run_steps(4);
    let matte = Some(mish_core::layer::TrackMatte {
        layer: Id(3),
        mode: mish_core::layer::MatteMode::LumaInverted,
    });
    assert_eq!(layer(&h, 1).track_matte, matte);
    assert_eq!(layer(&h, 2).track_matte, matte, "both selected ones");
    // Layers that use this one are not on offer, nor is the layer itself.
    click(&mut h, "Track Matte: Layer 3");
    assert!(h.query_by_label("1  Layer 1").is_none());
    assert!(h.query_by_label("3  Layer 3").is_none());
    click(&mut h, "4  Layer 4");
    h.key_press(egui::Key::Escape);
    h.run_steps(4);
    pick(&mut h, "Track Matte: Layer 3", "None");
    assert_eq!(layer(&h, 3).track_matte, None);

    pick(&mut h, "Label: Layer 2", "Teal");
    let labels: Vec<u8> = (1..=4).map(|id| layer(&h, id).label).collect();
    assert_eq!(labels, [5, 5, 0, 0]);
    pick(&mut h, "Label: Layer 3", "Select layers with this label");
    assert_eq!(h.state().st.selected, [Id(3), Id(4)].into());
}

#[test]
fn a_parent_is_chosen_without_a_jump() {
    let mut w = solids(3);
    let place = |x: f64| Property::spatial(Value::Vec3([x, 40.0, 0.0]));
    for (id, x) in [(1, 100.0), (2, 250.0)] {
        w.doc
            .apply(Command::SetProperty {
                at: at(id),
                path: path(&[props::TRANSFORM, props::POSITION]),
                prop: place(x),
            })
            .expect("place");
    }
    let mut h = harness(w);
    h.run_steps(2);
    let world = |h: &Harness<'_, World>, id: u64| {
        let c = h.state().doc.project().comp(COMP).expect("comp");
        mish_anim::world_matrix(c, Id(id), Time::ZERO)
    };
    let before = world(&h, 1);
    pick(&mut h, "Parent: Layer 1", "2  Layer 2");
    assert_eq!(layer(&h, 1).parent, Some(Id(2)));
    assert_eq!(world(&h, 1), before);
    let p = path(&[props::TRANSFORM, props::POSITION]);
    let position = layer(&h, 1).props.get(&p).map(|p| p.value.clone());
    assert_eq!(position, Some(Value::Vec3([-150.0, 0.0, 0.0])));
    // Its child cannot be its parent.
    click(&mut h, "Parent: Layer 2");
    assert!(h.query_by_label("1  Layer 1").is_none());
    h.get_by_label("3  Layer 3");
    h.key_press(egui::Key::Escape);
    h.run_steps(4);
    pick(&mut h, "Parent: Layer 1", "None");
    assert_eq!(layer(&h, 1).parent, None);
    assert_eq!(world(&h, 1), before);
}

#[test]
fn shy_layers_leave_the_list_when_asked() {
    let mut h = harness(solids(4));
    h.run_steps(2);
    click(&mut h, "Shy: Layer 2");
    let shown = |h: &Harness<'_, World>| -> Vec<u64> {
        let w = h.state();
        let c = w.doc.project().comp(COMP).expect("comp");
        rows(c, &w.st).iter().map(|r| r.layer.0).collect()
    };
    assert_eq!(shown(&h), [1, 2, 3, 4]);
    click(&mut h, "Hide shy layers from the list");
    assert_eq!(shown(&h), [1, 3, 4]);
    // Dropped between two of those seen, a layer lands between them.
    let (from, to) = (name_at(h.state(), 2), name_at(h.state(), 1));
    drag(&mut h, from, to - Vec2::new(0.0, 6.0));
    assert_eq!(shown(&h), [1, 4, 3]);
    click(&mut h, "Hide shy layers from the list");
    assert_eq!(shown(&h), [1, 2, 4, 3]);
}

#[test]
fn columns_are_shown_and_names_get_more_room() {
    let mut w = solids(2);
    w.columns = Default::default();
    let mut h = harness(w);
    h.run_steps(2);
    let blend = |h: &Harness<'_, World>| h.query_by_label("Blending Mode: Layer 1").is_some();
    let shy = |h: &Harness<'_, World>| h.query_by_label("Shy: Layer 1").is_some();
    assert!(!blend(&h) && shy(&h));
    click(&mut h, "Show blending modes, mattes and parents");
    click(&mut h, "Show the layer switches");
    assert!(blend(&h) && !shy(&h));
    click(&mut h, "Show blending modes, mattes and parents");
    // The line between the list and the bars.
    let a = h.state().area;
    let from = pos2(a.left() + LIST + 0.5, a.center().y);
    drag(&mut h, from, from + Vec2::new(60.0, 0.0));
    let width = columns::layout(a.width(), &h.state().columns).width;
    assert!((width - LIST - 60.0).abs() < 1.5, "{width}");
}

fn double_click(h: &mut Harness<'_, World>, at: egui::Pos2) {
    h.hover_at(at);
    // Not a third click of the last one.
    h.run_steps(30);
    for pressed in [true, false, true, false] {
        h.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        });
    }
    h.run_steps(4);
}

fn name(w: &World, id: u64) -> String {
    let c = w.doc.project().comp(COMP).expect("comp");
    c.layers[&Id(id)].name.clone()
}

#[test]
fn a_name_is_edited_in_its_row() {
    let mut w = world(3);
    lock(&mut w, 3);
    let mut h = harness(w);
    h.run_steps(2);
    let field = |h: &Harness<'_, World>| h.query_by_label_contains("New name of").is_some();
    let steps_before = h.state().doc.undo_labels().count();
    // The whole name is marked, so typing replaces it.
    let at = name_at(h.state(), 1);
    double_click(&mut h, at);
    assert!(field(&h));
    h.event(egui::Event::Text("Sky".into()));
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert!(!field(&h));
    assert_eq!(name(h.state(), 2), "Sky");
    assert_eq!(h.state().doc.undo_labels().count(), steps_before + 1);
    // Escape keeps the old name.
    double_click(&mut h, at);
    assert!(field(&h));
    h.event(egui::Event::Text("Ground".into()));
    h.run_steps(2);
    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    assert!(!field(&h));
    assert_eq!(name(h.state(), 2), "Sky");
    // An empty name is no name; a click elsewhere takes what was typed.
    double_click(&mut h, at);
    h.event(egui::Event::Text(" ".into()));
    h.run_steps(2);
    h.key_press(egui::Key::Enter);
    h.run_steps(3);
    assert_eq!(name(h.state(), 2), "Sky");
    double_click(&mut h, at);
    assert!(field(&h));
    h.event(egui::Event::Text("Sea".into()));
    h.run_steps(2);
    let other = name_at(h.state(), 0);
    drag(&mut h, other, other);
    assert!(!field(&h));
    assert_eq!(name(h.state(), 2), "Sea");
    // Not of a locked layer.
    let at = name_at(h.state(), 2);
    double_click(&mut h, at);
    assert!(!field(&h));
    assert_eq!(h.state().doc.undo_labels().count(), steps_before + 2);
}

#[test]
fn a_row_has_a_menu_for_the_selected_layers() {
    let mut w = world(3);
    w.st.keys.insert(key_at(10));
    let mut h = harness(w);
    h.run_steps(2);
    let right_click = |h: &mut Harness<'_, World>, at: egui::Pos2| {
        h.hover_at(at);
        h.step();
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Secondary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            });
        }
        h.run_steps(3);
    };
    let at = name_at(h.state(), 1);
    right_click(&mut h, at);
    assert_eq!(h.state().st.selected, [Id(2)].into());
    assert!(h.state().st.keys.is_empty(), "the menu is about the layer");
    h.get_by_label("Duplicate").click();
    h.run_steps(3);
    assert_eq!(h.state_mut().run.take(), Some(Action::Duplicate));
    assert!(h.query_by_label("Duplicate").is_none(), "the menu closes");
    // On one of several they stay selected.
    h.state_mut().st.selected = [Id(1), Id(3)].into();
    let at = name_at(h.state(), 2);
    right_click(&mut h, at);
    assert_eq!(h.state().st.selected, [Id(1), Id(3)].into());
}

#[test]
fn trimming_an_end_keeps_the_rest() {
    let mut h = harness(world(2));
    h.run_steps(2);
    let w = h.state();
    // The out point is at frame 50.
    let (from, to) = (aim(w, 49.7, 0), aim(w, 40.0, 0));
    drag(&mut h, from, to);
    let l = &h.state().doc.project().comp(COMP).expect("comp").layers[&Id(1)];
    let fr = FrameRate::FPS_25;
    assert_eq!(fr.time_to_frame(l.in_point), 0);
    assert_eq!(fr.time_to_frame(l.start_time), 0);
    assert!(
        (39..=41).contains(&fr.time_to_frame(l.out_point)),
        "{}",
        fr.time_to_frame(l.out_point)
    );
}

#[test]
fn snapping_pulls_an_end_to_the_playhead() {
    let mut w = world(2);
    w.st.snap = true;
    w.frame = 30;
    let mut h = harness(w);
    h.run_steps(2);
    let w = h.state();
    // Drag the out point (50) to just past the playhead (30): it lands on 30.
    let ppf = w.st.px_per_frame;
    let near = 30.0 + f64::from(4.0 / ppf);
    let (from, to) = (aim(w, 49.7, 0), aim(w, near, 0));
    drag(&mut h, from, to);
    let l = &h.state().doc.project().comp(COMP).expect("comp").layers[&Id(1)];
    assert_eq!(FrameRate::FPS_25.time_to_frame(l.out_point), 30);
}

#[test]
fn keys_drag_together_and_stay_selected() {
    let mut w = world(1);
    let p = path(&[props::TRANSFORM, props::OPACITY]);
    for (f, v) in [(10, 0.0), (20, 100.0)] {
        w.doc
            .apply(Command::SetKey {
                at: LayerRef {
                    comp: COMP,
                    layer: Id(1),
                },
                path: p.clone(),
                key: Keyframe::linear(FrameRate::FPS_25.frame_to_time(f), Value::Scalar(v), 1),
            })
            .expect("key");
    }
    w.st.expanded.insert(Id(1));
    let mut h = harness(w);
    h.run_steps(2);
    let steps_before = h.state().doc.undo_labels().count();
    // Opacity is the fifth property row under the layer.
    let w = h.state();
    let (from, to) = (aim(w, 10.0, 5), aim(w, 15.0, 5));
    drag(&mut h, from, to);
    let w = h.state();
    let l = &w.doc.project().comp(COMP).expect("comp").layers[&Id(1)];
    let times: Vec<i64> = l
        .props
        .get(&p)
        .expect("opacity")
        .keys
        .iter()
        .map(|k| FrameRate::FPS_25.time_to_frame(k.time))
        .collect();
    assert_eq!(times, vec![15, 20]);
    assert_eq!(w.doc.undo_labels().count(), steps_before + 1);
    assert_eq!(
        w.st.keys
            .iter()
            .map(|k| FrameRate::FPS_25.time_to_frame(k.time))
            .collect::<Vec<_>>(),
        vec![15]
    );
}

/// Keyframes stop at the ends of the composition, together, however far the pointer goes: with
/// the pointer, with the keys, and in the graph.
#[test]
fn keys_stay_in_the_composition() {
    let frames = |w: &World| -> Vec<i64> {
        let keys = opacity_keys(w).into_iter();
        keys.map(|k| FrameRate::FPS_25.time_to_frame(k.time))
            .collect()
    };
    let mut w = world(1);
    let p = path(&[props::TRANSFORM, props::OPACITY]);
    for (f, v) in [(10, 0.0), (20, 100.0)] {
        let key = Keyframe::linear(FrameRate::FPS_25.frame_to_time(f), Value::Scalar(v), 1);
        let (at, path) = (at(1), p.clone());
        w.doc.apply(Command::SetKey { at, path, key }).expect("key");
    }
    w.st.expanded.insert(Id(1));
    let both = |f: i64| KeyRef {
        layer: Id(1),
        path: p.clone(),
        time: FrameRate::FPS_25.frame_to_time(f),
    };
    w.st.keys = [both(10), both(20)].into();
    let mut h = harness(w);
    h.run_steps(2);
    let (from, right) = (aim(h.state(), 20.0, 5), h.state().area.right());
    drag(&mut h, from, pos2(right + 300.0, from.y));
    // The composition has 100 frames.
    assert_eq!(frames(h.state()), [89, 99]);
    let picked: Vec<i64> = {
        let keys = h.state().st.keys.iter();
        keys.map(|k| FrameRate::FPS_25.time_to_frame(k.time))
            .collect()
    };
    assert_eq!(picked, [89, 99], "they stay selected");
    let from = aim(h.state(), 89.0, 5);
    drag(&mut h, from, pos2(0.0, from.y));
    assert_eq!(frames(h.state()), [0, 10]);
    let nudge = |h: &mut Harness<'static, World>, delta: i64| {
        let w = h.state_mut();
        let comp = w.doc.project().comp(COMP).expect("comp").clone();
        let c = nudge_keys(COMP, &comp, &mut w.st, delta);
        let there = c.is_some();
        if let Some(c) = c {
            w.doc.apply(c).expect("nudge");
        }
        there
    };
    assert!(!nudge(&mut h, -1), "there is nowhere to go");
    assert!(nudge(&mut h, 200));
    assert_eq!(frames(h.state()), [89, 99]);

    // One that is outside, from another program or a longer composition, comes back in.
    let key = Keyframe::linear(FrameRate::FPS_25.frame_to_time(130), Value::Scalar(5.0), 1);
    let (at, path) = (at(1), p.clone());
    let w = h.state_mut();
    w.doc.apply(Command::SetKey { at, path, key }).expect("key");
    w.st.keys = [both(130)].into();
    assert!(!nudge(&mut h, 5), "not farther");
    // It can be scrolled to.
    let mid = aim(h.state(), 40.0, 0);
    wheel(&mut h, mid, 8.0);
    pan(&mut h, mid, -90_000.0);
    assert!(aim(h.state(), 130.0, 0).x < h.state().area.right());
    assert!(nudge(&mut h, -35));
    assert_eq!(frames(h.state()), [89, 95, 99]);
}

/// Held past the edge of what is in view, the playhead takes the view along, to the ends of the
/// composition and no farther.
#[test]
fn the_view_goes_along_with_a_drag() {
    let mut h = harness(world(1));
    h.run_steps(2);
    h.state_mut().st.px_per_frame *= 8.0;
    h.state_mut().st.start = 0.0;
    h.run_steps(2);
    let mut at = aim(h.state(), 5.0, 0);
    at.y = h.state().area.top() + 10.0;
    h.hover_at(at);
    h.step();
    h.drag_at(at);
    h.step();
    let area = h.state().area;
    let hold = |h: &mut Harness<'static, World>, x: f32, steps: usize| {
        for _ in 0..steps {
            h.hover_at(pos2(x, at.y));
            h.step();
            let w = h.state();
            let playhead = aim(w, w.frame as f64, 0).x;
            assert!(
                playhead <= area.right() + 1.0 && playhead >= aim(w, w.st.start, 0).x - 1.0,
                "frame {} is out of view",
                w.frame
            );
        }
    };
    hold(&mut h, area.right() + 60.0, 5);
    let soon = h.state().st.start;
    assert!(soon > 0.0, "it has begun to move");
    hold(&mut h, area.right() + 60.0, 1200);
    assert_eq!(h.state().frame, 99, "the last frame");
    let end = aim(h.state(), 100.0, 0).x;
    assert!((area.right() - end - 12.0).abs() < 1.0, "and no farther");
    hold(&mut h, area.left(), 1200);
    assert_eq!(h.state().frame, 0);
    assert!((gaps(h.state())[0] - 12.0).abs() < 1.0);
    h.drop_at(pos2(area.left(), at.y));
    h.run_steps(2);
}

#[test]
fn the_ruler_moves_the_playhead() {
    let mut h = harness(world(1));
    h.run_steps(2);
    let w = h.state();
    let mut at = aim(w, 37.0, 0);
    at.y = w.area.top() + 10.0;
    h.hover_at(at);
    h.step();
    h.drag_at(at);
    h.step();
    h.drop_at(at);
    h.run_steps(2);
    assert_eq!(h.state().frame, 37);
}

#[test]
fn rows_are_selected_with_click_shift_and_primary() {
    let mut h = harness(world(5));
    h.run_steps(2);
    let click = |h: &mut Harness<'_, World>, row: usize, m: egui::Modifiers| {
        let mut at = aim(h.state(), 0.0, row);
        at.x = h.state().area.left() + 200.0;
        h.hover_at(at);
        h.step();
        h.event_modifiers(
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: m,
            },
            m,
        );
        h.event_modifiers(
            egui::Event::PointerButton {
                pos: at,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: m,
            },
            m,
        );
        h.run_steps(2);
    };
    click(&mut h, 1, egui::Modifiers::NONE);
    click(&mut h, 3, egui::Modifiers::SHIFT);
    let sel: Vec<Id> = h.state().st.selected.iter().copied().collect();
    assert_eq!(sel, vec![Id(2), Id(3), Id(4)]);
    click(&mut h, 2, egui::Modifiers::COMMAND);
    let sel: Vec<Id> = h.state().st.selected.iter().copied().collect();
    assert_eq!(sel, vec![Id(2), Id(4)]);
}

/// Opacity keys at frames 10 (0) and 20 (100) on the selected layer, the first eased
/// out, with the graph editor on.
fn graph_world() -> World {
    use mish_core::property::{Ease, Interp};
    let mut w = world(1);
    let fr = FrameRate::FPS_25;
    let mut a = Keyframe::linear(fr.frame_to_time(10), Value::Scalar(0.0), 1);
    a.out_interp = Interp::Bezier;
    a.out_ease = vec![Ease::new(0.0, 0.25)];
    let b = Keyframe::linear(fr.frame_to_time(20), Value::Scalar(100.0), 1);
    for key in [a, b] {
        w.doc
            .apply(Command::SetKey {
                at: LayerRef {
                    comp: COMP,
                    layer: Id(1),
                },
                path: opacity(),
                key,
            })
            .expect("key");
    }
    w.st.selected.insert(Id(1));
    w.st.graph.on = true;
    w
}

fn opacity() -> Vec<String> {
    path(&[props::TRANSFORM, props::OPACITY])
}

fn key_at(frame: i64) -> KeyRef {
    KeyRef {
        layer: Id(1),
        path: opacity(),
        time: FrameRate::FPS_25.frame_to_time(frame),
    }
}

fn opacity_keys(w: &World) -> Vec<Keyframe> {
    let l = &w.doc.project().comp(COMP).expect("comp").layers[&Id(1)];
    l.props
        .get(&opacity())
        .expect("opacity")
        .keys
        .iter()
        .cloned()
        .collect()
}

#[test]
fn the_graph_pulls_a_handle_into_an_ease() {
    let mut w = graph_world();
    w.st.keys.insert(key_at(10));
    let mut h = harness(w);
    h.run_steps(3);
    let steps_before = h.state().doc.undo_labels().count();
    let from = h
        .get_by_label("Outgoing handle of Opacity at frame 10")
        .rect()
        .center();
    // Further along and higher: more influence, and the key leaves rising.
    drag(&mut h, from, from + Vec2::new(30.0, -40.0));
    let keys = opacity_keys(h.state());
    let out = keys[0].out_ease[0];
    assert_eq!(keys[0].out_interp, mish_core::property::Interp::Bezier);
    assert!(out.influence > 0.4, "influence {}", out.influence);
    assert!(out.speed > 0.0, "speed {}", out.speed);
    assert_eq!(keys[1].value, Value::Scalar(100.0), "the other key stays");
    assert_eq!(h.state().doc.undo_labels().count(), steps_before + 1);
}

#[test]
fn graph_keys_move_in_time_and_value() {
    let mut h = harness(graph_world());
    h.run_steps(3);
    let ppf = h.state().st.px_per_frame;
    let from = h
        .get_by_label("Opacity keyframe at frame 20")
        .rect()
        .center();
    drag(&mut h, from, from + Vec2::new(-2.0 * ppf, 30.0));
    let keys = opacity_keys(h.state());
    let fr = FrameRate::FPS_25;
    assert_eq!(fr.time_to_frame(keys[1].time), 18);
    let Value::Scalar(v) = keys[1].value else {
        panic!("scalar");
    };
    assert!(v < 100.0 && v > 50.0, "value {v}");
    assert_eq!(fr.time_to_frame(keys[0].time), 10, "the other key stays");
    assert_eq!(
        h.state().st.keys.iter().cloned().collect::<Vec<_>>(),
        vec![key_at(18)]
    );
}

#[test]
fn the_box_scales_the_selected_keys_in_time() {
    let mut w = graph_world();
    w.st.keys.extend([key_at(10), key_at(20)]);
    let mut h = harness(w);
    h.run_steps(3);
    let ppf = h.state().st.px_per_frame;
    let a = h
        .get_by_label("Opacity keyframe at frame 10")
        .rect()
        .center();
    let b = h
        .get_by_label("Opacity keyframe at frame 20")
        .rect()
        .center();
    // The right side of the box, halfway up: twice as long around the first key.
    let from = pos2(b.x + 5.0, (a.y + b.y) * 0.5);
    drag(&mut h, from, from + Vec2::new(10.0 * ppf, 0.0));
    let fr = FrameRate::FPS_25;
    let frames: Vec<i64> = opacity_keys(h.state())
        .iter()
        .map(|k| fr.time_to_frame(k.time))
        .collect();
    assert_eq!(frames, vec![10, 30]);
    assert_eq!(h.state().st.keys.len(), 2, "both stay selected");
}

#[test]
fn a_rectangle_in_the_graph_selects_keys() {
    let mut h = harness(graph_world());
    h.run_steps(3);
    let a = h
        .get_by_label("Opacity keyframe at frame 10")
        .rect()
        .center();
    drag(&mut h, a - Vec2::splat(15.0), a + Vec2::splat(15.0));
    assert_eq!(
        h.state().st.keys.iter().cloned().collect::<Vec<_>>(),
        vec![key_at(10)]
    );
}

#[test]
fn the_graph_shows_selected_properties_or_animated_ones() {
    let w = graph_world();
    let comp = w.doc.project().comp(COMP).expect("comp").clone();
    let names = |st: &TimelineState| -> Vec<&'static str> {
        graph::shown(&comp, st)
            .into_iter()
            .map(|(_, _, k)| k)
            .collect()
    };
    assert_eq!(names(&w.st), vec!["prop-opacity"], "the animated one");
    let mut st = w.st.clone();
    st.props
        .insert((Id(1), path(&[props::TRANSFORM, props::ROTATION_Z])));
    assert_eq!(names(&st), vec!["prop-rotation"], "a picked row wins");
    st.props.clear();
    st.selected.clear();
    assert!(names(&st).is_empty());
}

/// Where the first frame of the composition and its end are, from the edges of the time
/// area: a margin of 12 points when all of it is in view.
fn gaps(w: &World) -> [f32; 2] {
    let [first, end] = [0.0, 100.0].map(|f| aim(w, f, 0).x);
    let left = w.area.left() + columns::layout(w.area.width(), &w.columns).width + 1.0;
    [first - left, w.area.right() - end]
}

/// The wheel with the primary key, which zooms at the pointer.
fn wheel(h: &mut Harness<'_, World>, at: egui::Pos2, turns: f32) {
    h.hover_at(at);
    h.step();
    let modifiers = egui::Modifiers::COMMAND;
    h.event(egui::Event::ModifiersChanged(modifiers));
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Line,
        delta: Vec2::new(0.0, turns),
        source: egui::MouseWheelSource::Wheel,
        phase: egui::TouchPhase::Move,
        modifiers,
    });
    h.run_steps(40);
    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
    h.run_steps(2);
}

fn pan(h: &mut Harness<'_, World>, at: egui::Pos2, points: f32) {
    h.hover_at(at);
    h.step();
    h.event(egui::Event::MouseWheel {
        unit: egui::MouseWheelUnit::Point,
        delta: Vec2::new(points, 0.0),
        source: egui::MouseWheelSource::Trackpad,
        phase: egui::TouchPhase::Move,
        modifiers: egui::Modifiers::NONE,
    });
    h.run_steps(60);
}

/// Where the bar in the first row ends, and where the ruler has this time, as drawn.
fn bar_and_ruler(h: &Harness<'_, World>, time: &str) -> [f32; 2] {
    let row = aim(h.state(), 0.0, 0).y;
    let (mut bar, mut said) = (None, None);
    for s in &h.output().shapes {
        match &s.shape {
            egui::Shape::Rect(r) if r.rect.height() == ROW - 8.0 && r.rect.center().y == row => {
                bar = Some(r.rect.right());
            }
            // The times stand three points after their lines.
            egui::Shape::Text(t) if t.galley.text() == time => said = Some(t.pos.x - 3.0),
            _ => {}
        }
    }
    [bar.expect("the bar"), said.expect("the time")]
}

#[test]
fn zooming_keeps_the_composition_in_view() {
    let mut h = harness(world(3));
    h.run_steps(2);
    let near = |a: [f32; 2], b: [f32; 2]| (a[0] - b[0]).abs() < 0.5 && (a[1] - b[1]).abs() < 0.5;
    assert!(near(gaps(h.state()), [12.0, 12.0]), "{:?}", gaps(h.state()));
    let fit = h.state().st.px_per_frame;

    // At the pointer: what is under it stays there.
    let at = aim(h.state(), 40.0, 0);
    wheel(&mut h, at, 8.0);
    assert!(h.state().st.px_per_frame > 1.5 * fit, "it zooms in");
    let moved = aim(h.state(), 40.0, 0).x - at.x;
    assert!(moved.abs() < 0.5, "{moved}");
    // The bar of the layer, which is two seconds long, ends where the ruler says so.
    let [bar, said] = bar_and_ruler(&h, "00:02:00");
    assert!((bar - said).abs() < 0.5, "{bar} and {said}");
    let end = aim(h.state(), 50.0, 0).x;
    assert!((bar - end).abs() < 0.5, "{bar} and {end}");

    // In at one end and out at the other is the whole composition again.
    let last = aim(h.state(), 60.0, 0);
    wheel(&mut h, last, 10.0);
    let first = pos2(at.x - 200.0, at.y);
    wheel(&mut h, first, -60.0);
    assert!(near(gaps(h.state()), [12.0, 12.0]), "{:?}", gaps(h.state()));

    // Over the names of the layers the beginning does not run away from the edge.
    let name = name_at(h.state(), 0);
    wheel(&mut h, name, 20.0);
    assert!(h.state().st.px_per_frame > 4.0 * fit);
    let left = gaps(h.state())[0];
    assert!((left - 12.0).abs() < 0.5, "{left}");
}

#[test]
fn the_view_goes_as_far_as_there_is_something() {
    let mut h = harness(world(1));
    h.run_steps(2);
    let mid = aim(h.state(), 40.0, 0);
    wheel(&mut h, mid, 8.0);
    pan(&mut h, mid, 90_000.0);
    assert!(
        (gaps(h.state())[0] - 12.0).abs() < 0.5,
        "{:?}",
        gaps(h.state())
    );
    pan(&mut h, mid, -90_000.0);
    assert!(
        (gaps(h.state())[1] - 12.0).abs() < 0.5,
        "{:?}",
        gaps(h.state())
    );

    // The end of a layer that is longer than the composition can be got at.
    let c = Command::SetTiming {
        at: at(1),
        in_point: Time::ZERO,
        out_point: Time(12 * FLICKS_PER_SECOND),
        start_time: Time::ZERO,
        stretch: layer(&h, 1).stretch,
    };
    h.state_mut().doc.apply(c).expect("longer");
    h.run_steps(2);
    pan(&mut h, mid, -90_000.0);
    let end = aim(h.state(), 300.0, 0).x;
    let right = h.state().area.right();
    assert!((right - end - 12.0).abs() < 0.5, "{right} {end}");
    // And out of there all of the composition is one turn of the wheel away.
    wheel(&mut h, mid, -60.0);
    assert!(
        (gaps(h.state())[0] - 12.0).abs() < 0.5,
        "{:?}",
        gaps(h.state())
    );

    // The current time comes into view without the empty room before the first frame.
    wheel(&mut h, mid, 20.0);
    pan(&mut h, mid, -90_000.0);
    h.state_mut().frame = 0;
    h.state_mut().st.reveal_time = true;
    h.run_steps(2);
    assert!(
        (gaps(h.state())[0] - 12.0).abs() < 0.5,
        "{:?}",
        gaps(h.state())
    );
}

/// While it plays, the current time is followed to where it goes out of view, but not when
/// the view was taken elsewhere.
#[test]
fn the_view_goes_along_with_what_plays() {
    let mut h = harness(world(1));
    h.run_steps(2);
    let seen = |w: &World| {
        let x = aim(w, w.frame as f64, 0).x;
        x >= aim(w, w.st.start, 0).x && x <= w.area.right()
    };
    let play = |h: &mut Harness<'static, World>, to: i64| {
        let w = h.state_mut();
        w.st.follow = Some(w.frame);
        w.frame = to;
        h.step();
    };
    // Eight times as near: some twelve of the hundred frames are in view.
    h.state_mut().st.px_per_frame *= 8.0;
    h.state_mut().st.start = 0.0;
    h.run_steps(2);
    let mut pages = 0;
    for f in 1..100 {
        let before = h.state().st.start;
        play(&mut h, f);
        assert!(seen(h.state()), "frame {f} from {}", h.state().st.start);
        pages += usize::from(h.state().st.start != before);
    }
    assert!((5..=12).contains(&pages), "by the page: {pages}");
    // Round again to the beginning.
    play(&mut h, 0);
    assert!(seen(h.state()), "back at the start");

    // Taken elsewhere, the view stays there until the current time comes by.
    h.state_mut().st.start = 50.0;
    h.run_steps(1);
    for f in 1..45 {
        play(&mut h, f);
        assert_eq!(h.state().st.start, 50.0, "frame {f}");
    }
    for f in 45..80 {
        play(&mut h, f);
    }
    assert!(seen(h.state()), "and then goes along again");

    // Standing still is not playing.
    h.state_mut().frame = 0;
    let before = h.state().st.start;
    h.run_steps(2);
    assert_eq!(h.state().st.start, before);
}

/// Layers with everything that can be pulled at: keys on three of them, markers, one that
/// begins late and one that is locked; the first two are open.
fn busy_world() -> World {
    let mut w = world(5);
    let fr = FrameRate::FPS_25;
    let at = |layer: u64| LayerRef {
        comp: COMP,
        layer: Id(layer),
    };
    for (id, frames) in [(1, [5, 20, 45]), (2, [0, 1, 60]), (4, [10, 30, 90])] {
        for (i, f) in frames.into_iter().enumerate() {
            let v = Value::Scalar([0.0, 100.0, 40.0][i]);
            w.doc
                .apply(Command::SetKey {
                    at: at(id),
                    path: opacity(),
                    key: Keyframe::linear(fr.frame_to_time(f), v, 1),
                })
                .expect("key");
        }
        w.st.expanded.insert(Id(id));
    }
    w.doc
        .apply(Command::SetTiming {
            at: at(3),
            in_point: fr.frame_to_time(30),
            out_point: fr.frame_to_time(140),
            start_time: fr.frame_to_time(-10),
            stretch: mish_core::layer::Stretch::NORMAL,
        })
        .expect("timing");
    lock(&mut w, 5);
    w.st.snap = true;
    w
}

/// Presses, drags, turns of the wheel and changes of the time anywhere in the timeline, one after
/// another. Every command it gives can be carried out, the view stays where something is, and
/// undoing all of it gives the project back as it was. Gives how many changes there were.
fn anything_goes(seed: u64, steps: usize) -> usize {
    let mut w = busy_world();
    if seed.is_multiple_of(3) {
        w.st.graph.on = true;
        w.st.selected.insert(Id(1));
    }
    let before = w.doc.project().clone();
    let undone = w.doc.undo_labels().count();
    let mut h = harness(w);
    h.run_steps(2);
    let mut state = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
    let mut roll = |n: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state >> 11) as usize % n
    };
    for step in 0..steps {
        // A menu that is still open would take what comes next.
        h.key_press(egui::Key::Escape);
        h.step();
        let (a, w) = (h.state().area, h.state());
        let mut place = || {
            // Mostly on the bars and keys, else anywhere.
            if roll(10) < 7 {
                let frame = [0, 1, 5, 10, 20, 30, 45, 60, 90, roll(100)][roll(10)];
                return aim(w, frame as f64, roll(14));
            }
            let [x, y] = [roll(1000), roll(1000)].map(|v| v as f32 / 1000.0);
            pos2(a.left() + a.width() * x, a.top() + a.height() * y)
        };
        let (from, to) = (place(), place());
        let m = [
            egui::Modifiers::NONE,
            egui::Modifiers::NONE,
            egui::Modifiers::SHIFT,
            egui::Modifiers::COMMAND,
            egui::Modifiers::ALT,
        ][roll(5)];
        h.event(egui::Event::ModifiersChanged(m));
        match roll(10) {
            9 => {
                // Locked or free again, with whatever is selected in it.
                let at = LayerRef {
                    comp: COMP,
                    layer: Id(1 + roll(5) as u64),
                };
                let doc = &mut h.state_mut().doc;
                let on = !doc.project().comp(COMP).expect("comp").layers[&at.layer]
                    .switches
                    .lock;
                let switch = Switch::Lock;
                doc.apply(Command::SetSwitch { at, switch, on })
                    .expect("lock");
                h.step();
            }
            0..=4 => drag(&mut h, from, to),
            5 | 6 => {
                h.hover_at(from);
                h.drag_at(from);
                h.drop_at(from);
                h.step();
            }
            7 => {
                let turns = roll(9) as f32 - 4.0;
                h.hover_at(from);
                h.event(egui::Event::MouseWheel {
                    unit: egui::MouseWheelUnit::Line,
                    delta: Vec2::new(roll(9) as f32 - 4.0, turns),
                    source: egui::MouseWheelSource::Wheel,
                    phase: egui::TouchPhase::Move,
                    modifiers: m,
                });
                h.run_steps(8);
            }
            _ => {
                let to = roll(100) as i64;
                let w = h.state_mut();
                w.st.follow = Some(w.frame);
                w.frame = to;
                h.step();
            }
        }
        h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
        h.step();
        let w = h.state();
        let what = format!("seed {seed}, step {step}");
        assert!((0..100).contains(&w.frame), "{what}: frame {}", w.frame);
        let st = &w.st;
        assert!(
            st.px_per_frame.is_finite() && st.px_per_frame > 0.0,
            "{what}"
        );
        assert!(st.start.is_finite() && st.scroll.is_finite(), "{what}");
        let c = w.doc.project().comp(COMP).expect("comp");
        for (id, l) in &c.layers {
            assert!(l.in_point < l.out_point, "{what}: {id:?} is empty");
        }
        for k in &st.keys {
            let there = c.layers.get(&k.layer).and_then(|l| l.props.get(&k.path));
            let there = there.is_some_and(|p| p.keys.iter().any(|o| o.time == k.time));
            assert!(there, "{what}: a selected key that is not there: {k:?}");
        }
    }
    let doc = &mut h.state_mut().doc;
    let changes = doc.undo_labels().count() - undone;
    while doc.undo_labels().count() > undone {
        assert!(doc.undo());
    }
    assert!(
        *doc.project() == before,
        "seed {seed}: undone, but not as before"
    );
    changes
}

#[test]
fn whatever_is_done_to_the_timeline_can_be_undone() {
    let seeds: u64 = std::env::var("MISH_SEEDS").map_or(6, |v| v.parse().expect("a number"));
    let from: u64 = std::env::var("MISH_SEED_FROM").map_or(1, |v| v.parse().expect("a number"));
    let changes: usize = (from..from + seeds).map(|s| anything_goes(s, 40)).sum();
    println!("{changes} changes");
    assert!(changes as u64 > 2 * seeds, "too little was done: {changes}");
}

/// A locked layer keeps its values and keys, whatever is pulled at, and does not hold back the
/// others that are selected with it.
#[test]
fn a_locked_layer_keeps_what_it_has() {
    let opacity_of = |w: &World, id: u64| {
        let l = &w.doc.project().comp(COMP).expect("comp").layers[&Id(id)];
        l.props.get(&opacity()).expect("opacity").clone()
    };
    let frames = |p: &Property| -> Vec<i64> {
        let of = |k: &Keyframe| FrameRate::FPS_25.time_to_frame(k.time);
        p.keys.iter().map(of).collect()
    };
    for graph in [false, true] {
        let mut w = busy_world();
        lock(&mut w, 1);
        w.st.snap = false;
        w.st.graph.on = graph;
        for (id, f) in [(1, 20), (2, 60)] {
            w.st.selected.insert(Id(id));
            let layer = Id(id);
            w.st.keys.insert(KeyRef { layer, ..key_at(f) });
        }
        let kept = opacity_of(&w, 1);
        let mut h = harness(w);
        h.run_steps(3);
        // The key at frame 60 is that of the free layer, the one at 20 of the locked one.
        for (at, moved) in [(60, vec![0, 1, 65]), (20, vec![0, 1, 70])] {
            let key = format!("Opacity keyframe at frame {at}");
            let mut all = h.get_all_by_label(&key);
            let from = all.next().expect("the key").rect().center();
            drop(all);
            let by = 5.0 * h.state().st.px_per_frame;
            drag(&mut h, from, from + Vec2::new(by, 0.0));
            let w = h.state();
            assert!(opacity_of(w, 1) == kept, "the locked one, graph {graph}");
            assert_eq!(frames(&opacity_of(w, 2)), moved, "graph {graph}, from {at}");
            // Both are still selected, where they are now.
            assert_eq!(w.st.keys.len(), 2);
            assert!(w.st.keys.contains(&key_at(20)));
        }
    }

    // Its values do not follow the pointer, and its stopwatches do not go off.
    let mut w = busy_world();
    lock(&mut w, 1);
    let mut h = harness(w);
    h.run_steps(3);
    let before = h.state().doc.project().clone();
    let field = h.get_all_by_label("Scale X").next().expect("a field");
    let field = field.rect().center();
    drag(&mut h, field, field + Vec2::new(40.0, 0.0));
    let watch = h.get_all_by_label("Animate Scale").next();
    let watch = watch.expect("a stopwatch").rect().center();
    h.hover_at(watch);
    h.drag_at(watch);
    h.drop_at(watch);
    h.run_steps(2);
    assert!(*h.state().doc.project() == before);
}
