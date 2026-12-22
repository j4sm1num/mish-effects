// SPDX-License-Identifier: GPL-3.0-only
//! The timeline: layers as rows with switches and names on the left and their time bars
//! on the right, the ruler with the playhead, work area and markers on top, and a
//! navigator of the whole composition at the bottom.
//!
//! Only the rows in view are laid out and drawn, so a composition with thousands of
//! layers costs what its visible rows cost. Every change goes out as a command; a drag
//! sends one command per change of position, all under one gesture, which makes it a
//! single undo step.

use crate::actions::{Action, Chord};
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::widgets::{self, ROW};
use egui::{Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, Ui, Vec2, pos2};
use mish_anim::time::{comp_time, layer_time};
use mish_core::command::{Command, LayerRef};
use mish_core::history::Gesture;
use mish_core::layer::{Switch, props};
use mish_core::project::Comp;
use mish_core::property::{Property, path};
use mish_core::time::FrameRate;
use mish_core::{Id, Layer, Time};
use std::collections::{BTreeSet, HashSet};
use std::sync::atomic::{AtomicU64, Ordering};

mod graph;
pub use graph::GraphState;

/// Height of the ruler with the work area and markers.
const RULER: f32 = 36.0;
/// Height of the navigator under the rows.
const NAV: f32 = 18.0;
/// Width of the layer list left of the time area.
const LIST: f32 = 380.0;
/// Pointer distance, in points, within which a drag snaps.
const SNAP: f32 = 8.0;
/// Grab width of a bar's ends for trimming.
const EDGE: f32 = 6.0;

/// A change to the project, possibly part of a drag.
pub type Edit = (Command, Option<Gesture>);

fn new_gesture() -> Gesture {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    // High bits keep timeline gestures apart from other panels' ones.
    Gesture((1 << 48) | NEXT.fetch_add(1, Ordering::Relaxed))
}

/// The transform properties shown under a layer: translation key and path.
pub fn transform_props(layer: &Layer) -> Vec<(&'static str, Vec<String>)> {
    let t = |n: &str| path(&[props::TRANSFORM, n]);
    let mut v = vec![("prop-anchor", t(props::ANCHOR))];
    if layer.position_separated {
        v.push(("prop-position-x", t(props::POSITION_X)));
        v.push(("prop-position-y", t(props::POSITION_Y)));
        v.push(("prop-position-z", t(props::POSITION_Z)));
    } else {
        v.push(("prop-position", t(props::POSITION)));
    }
    v.push(("prop-scale", t(props::SCALE)));
    v.push(("prop-rotation", t(props::ROTATION_Z)));
    v.push(("prop-opacity", t(props::OPACITY)));
    v.retain(|(_, p)| layer.props.get(p).is_some());
    v
}

/// A selected keyframe: layer, property path and its time in layer time.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct KeyRef {
    pub layer: Id,
    pub path: Vec<String>,
    pub time: Time,
}

#[derive(Clone, Debug)]
enum Drag {
    Scrub,
    /// Moving or trimming a layer bar. `last` is the frame delta sent last.
    Bar {
        layer: Id,
        part: BarPart,
        orig: (Time, Time, Time),
        from: f64,
        last: i64,
        gesture: Gesture,
    },
    Keys {
        from: f64,
        last: i64,
        orig: Vec<(Id, Vec<String>, Property)>,
        gesture: Gesture,
    },
    WorkArea {
        end: bool,
        gesture: Gesture,
    },
    Navigator {
        grab: f64,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum BarPart {
    Move,
    In,
    Out,
}

/// What the timeline of one composition remembers between frames.
#[derive(Clone, Debug)]
pub struct TimelineState {
    /// Frame at the left edge of the time area.
    pub start: f64,
    /// Points per frame; 0 fits the composition on the next draw.
    pub px_per_frame: f32,
    /// Vertical scroll, in points.
    pub scroll: f32,
    pub expanded: HashSet<Id>,
    pub selected: BTreeSet<Id>,
    pub keys: BTreeSet<KeyRef>,
    /// Selected property rows: layer and path.
    pub props: BTreeSet<(Id, Vec<String>)>,
    pub search: String,
    pub snap: bool,
    pub graph: GraphState,
    /// The row a Shift-click extends from.
    anchor: Option<Id>,
    drag: Option<Drag>,
}

impl Default for TimelineState {
    fn default() -> TimelineState {
        TimelineState {
            start: 0.0,
            px_per_frame: 0.0,
            scroll: 0.0,
            expanded: HashSet::new(),
            selected: BTreeSet::new(),
            keys: BTreeSet::new(),
            props: BTreeSet::new(),
            search: String::new(),
            snap: true,
            graph: GraphState::default(),
            anchor: None,
            drag: None,
        }
    }
}

/// One row of the list.
#[derive(Clone, Debug, PartialEq)]
pub enum RowKind {
    Layer,
    /// A property, by its index in [`transform_props`].
    Prop(usize),
}

#[derive(Clone, Debug, PartialEq)]
pub struct RowItem {
    pub layer: Id,
    /// Position in the stack, 0 for the top layer.
    pub index: usize,
    pub kind: RowKind,
}

/// The rows to show: layers top to bottom, each followed by its properties when
/// expanded. A search keeps layers whose name matches and properties whose name matches
/// (with their layer).
pub fn rows(comp: &Comp, st: &TimelineState) -> Vec<RowItem> {
    let q = st.search.trim().to_lowercase();
    let mut out = Vec::with_capacity(comp.order.len());
    for (index, (id, l)) in comp.layers_in_order().enumerate() {
        let expanded = st.expanded.contains(&id);
        if q.is_empty() {
            out.push(RowItem {
                layer: id,
                index,
                kind: RowKind::Layer,
            });
            if expanded {
                for i in 0..transform_props(l).len() {
                    out.push(RowItem {
                        layer: id,
                        index,
                        kind: RowKind::Prop(i),
                    });
                }
            }
            continue;
        }
        let props = transform_props(l);
        let name_hit = l.name.to_lowercase().contains(&q);
        let prop_hits: Vec<usize> = props
            .iter()
            .enumerate()
            .filter(|(_, (k, _))| tr(k).to_lowercase().contains(&q))
            .map(|(i, _)| i)
            .collect();
        if !name_hit && prop_hits.is_empty() {
            continue;
        }
        out.push(RowItem {
            layer: id,
            index,
            kind: RowKind::Layer,
        });
        let shown: Vec<usize> = if !prop_hits.is_empty() {
            prop_hits
        } else if expanded {
            (0..props.len()).collect()
        } else {
            Vec::new()
        };
        for i in shown {
            out.push(RowItem {
                layer: id,
                index,
                kind: RowKind::Prop(i),
            });
        }
    }
    out
}

/// The rows in view for a scroll offset and height: first index and count.
pub fn visible_range(total: usize, scroll: f32, height: f32) -> (usize, usize) {
    let first = ((scroll / ROW).floor().max(0.0) as usize).min(total);
    let count = (height / ROW).ceil() as usize + 1;
    (first, count.min(total - first))
}

/// Distance between ruler labels, in frames, so that they do not crowd.
pub fn tick_step(px_per_frame: f32, fps: i64) -> i64 {
    let fps = fps.max(1);
    [
        1,
        2,
        5,
        10,
        fps,
        2 * fps,
        5 * fps,
        10 * fps,
        30 * fps,
        60 * fps,
        300 * fps,
        600 * fps,
        1800 * fps,
    ]
    .into_iter()
    .find(|s| *s as f32 * px_per_frame >= 64.0)
    .unwrap_or(3600 * fps)
}

/// The candidate closest to `x` within `limit`, if any.
pub fn snap_to(x: f64, candidates: &[f64], limit: f64) -> Option<f64> {
    candidates
        .iter()
        .copied()
        .filter(|c| (c - x).abs() <= limit)
        .min_by(|a, b| (a - x).abs().total_cmp(&(b - x).abs()))
}

/// Label colours, by the layer's label index (0 = none). Muted so text stays readable.
pub fn label_color(label: u8) -> Option<Color32> {
    const LABELS: [Color32; 8] = [
        Color32::from_rgb(0xC9, 0x5B, 0x55),
        Color32::from_rgb(0xD0, 0x8A, 0x45),
        Color32::from_rgb(0xC8, 0xB4, 0x4E),
        Color32::from_rgb(0x6F, 0xA8, 0x5C),
        Color32::from_rgb(0x4E, 0xA3, 0x9E),
        Color32::from_rgb(0x5A, 0x82, 0xC4),
        Color32::from_rgb(0x8C, 0x6C, 0xC2),
        Color32::from_rgb(0xC0, 0x6A, 0xA0),
    ];
    match label {
        0 => None,
        n => Some(LABELS[(usize::from(n) - 1) % LABELS.len()]),
    }
}

/// `0:00:01:12` for frames, short enough for ruler labels.
fn short_time(frame: i64, fr: FrameRate) -> String {
    let base = fr.as_f64().round().max(1.0) as i64;
    let (s, f) = (frame / base, frame % base);
    if s >= 3600 {
        format!("{}:{:02}:{:02}:{f:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{:02}:{:02}:{f:02}", s / 60, s % 60)
    }
}

/// Everything the timeline needs from the application for one draw.
pub struct Ctx<'a> {
    pub comp_id: Id,
    pub comp: &'a Comp,
    /// The current frame; scrubbing moves it.
    pub frame: &'a mut i64,
    pub edits: &'a mut Vec<Edit>,
    /// The shortcut that splits layers, for the button's hint.
    pub split_key: Option<Chord>,
    /// An action asked for with a button.
    pub run: &'a mut Option<Action>,
}

impl Ctx<'_> {
    fn at(&self, layer: Id) -> LayerRef {
        LayerRef {
            comp: self.comp_id,
            layer,
        }
    }

    fn fr(&self) -> FrameRate {
        self.comp.settings.frame_rate
    }
}

#[derive(Clone, Copy)]
struct Geo {
    time: Rect,
    ruler: Rect,
    nav: Rect,
    ppf: f32,
    start: f64,
}

impl Geo {
    fn x_of(&self, frame: f64) -> f32 {
        self.time.left() + ((frame - self.start) as f32) * self.ppf
    }

    fn frame_at(&self, x: f32) -> f64 {
        self.start + f64::from((x - self.time.left()) / self.ppf)
    }
}

/// Draw the timeline of a composition.
pub fn show(ui: &mut Ui, st: &mut TimelineState, mut cx: Ctx<'_>) {
    let p = widgets::palette(ui);
    let comp = cx.comp;
    let len = comp.settings.duration_frames().max(1);
    let full = ui.available_rect_before_wrap();
    ui.allocate_rect(full, Sense::hover());
    let list_w = LIST.min(full.width() * 0.6);
    let header = Rect::from_min_size(full.min, Vec2::new(full.width(), RULER));
    let body = Rect::from_min_max(
        pos2(full.left(), header.bottom()),
        pos2(full.right(), full.bottom() - NAV),
    );
    let list = Rect::from_min_max(body.min, pos2(body.left() + list_w, body.bottom()));
    let time = Rect::from_min_max(pos2(list.right() + 1.0, body.top()), body.max);
    let ruler = Rect::from_min_max(
        pos2(time.left(), header.top()),
        pos2(time.right(), header.bottom()),
    );
    let nav = Rect::from_min_max(
        pos2(time.left(), body.bottom()),
        pos2(time.right(), full.bottom()),
    );
    // Fit the whole composition at first.
    let margin = 12.0;
    if st.px_per_frame <= 0.0 && time.width() > 2.0 * margin {
        st.px_per_frame = ((time.width() - 2.0 * margin) / len as f32).max(0.005);
        st.start = -f64::from(margin / st.px_per_frame);
    }
    let rows = rows(comp, st);
    let content_h = rows.len() as f32 * ROW;
    let max_scroll = (content_h - body.height()).max(0.0);

    // Wheel: rows scroll vertically, horizontal scroll pans time, and a pinch or the
    // primary key with the wheel zooms time at the pointer.
    if ui.rect_contains_pointer(body) || ui.rect_contains_pointer(header) {
        let (zoom, scroll, pointer) =
            ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta, i.pointer.hover_pos()));
        if (zoom - 1.0).abs() > 1e-4 {
            let at = pointer.map_or(time.center().x, |q| q.x.clamp(time.left(), time.right()));
            let f = st.start + f64::from((at - time.left()) / st.px_per_frame);
            st.px_per_frame = (st.px_per_frame * zoom).clamp(0.005, 64.0);
            st.start = f - f64::from((at - time.left()) / st.px_per_frame);
        } else {
            // Over the graph the wheel moves the values, not the rows.
            if !(st.graph.on && ui.rect_contains_pointer(time)) {
                st.scroll -= scroll.y;
            }
            st.start -= f64::from(scroll.x / st.px_per_frame);
        }
    }
    st.scroll = st.scroll.clamp(0.0, max_scroll);
    let geo = Geo {
        time,
        ruler,
        nav,
        ppf: st.px_per_frame.max(0.005),
        start: st.start,
    };

    // Backgrounds and dividers.
    let painter = ui.painter().with_clip_rect(full);
    painter.rect_filled(header, CornerRadius::ZERO, p.panel);
    painter.rect_filled(time, CornerRadius::ZERO, p.base);
    painter.line_segment(
        [
            pos2(list.right() + 0.5, header.top()),
            pos2(list.right() + 0.5, full.bottom()),
        ],
        Stroke::new(1.0, p.line),
    );
    painter.line_segment(
        [header.left_bottom(), header.right_bottom()],
        Stroke::new(1.0, p.line),
    );
    // Beyond the composition's end.
    let end = geo.x_of(len as f64);
    if end < time.right() {
        painter.rect_filled(
            Rect::from_min_max(pos2(end.max(time.left()), time.top()), time.max),
            CornerRadius::ZERO,
            p.panel,
        );
    }

    header_list(
        ui,
        st,
        &mut cx,
        Rect::from_min_max(header.min, pos2(list.right(), header.bottom())),
    );
    ruler_ui(ui, st, &geo, &mut cx, len);

    // The rows in view, clipped to the body.
    let (first, count) = visible_range(rows.len(), st.scroll, body.height());
    let mut body_ui = ui.new_child(egui::UiBuilder::new().max_rect(body));
    body_ui.set_clip_rect(body);
    for (i, row) in rows.iter().enumerate().skip(first).take(count) {
        let y = body.top() + i as f32 * ROW - st.scroll;
        let r = Rect::from_min_size(pos2(full.left(), y), Vec2::new(full.width(), ROW));
        if let Some(l) = comp.layers.get(&row.layer) {
            row_ui(&mut body_ui, st, &geo, &mut cx, row, l, r, list_w, &rows);
        }
    }
    drags(ui, st, &geo, &mut cx, len);
    if st.graph.on {
        graph::show(ui, st, &geo, &mut cx, time);
    }

    // Playhead over the ruler and the rows.
    let x = geo.x_of(*cx.frame as f64);
    if (time.left()..=time.right()).contains(&x) {
        let pp = ui.painter().with_clip_rect(Rect::from_min_max(
            pos2(time.left(), header.top()),
            time.max,
        ));
        // In the graph editor it stops above the tool bar.
        let bottom = if st.graph.on {
            time.bottom() - graph::BAR
        } else {
            time.bottom()
        };
        pp.line_segment(
            [pos2(x, ruler.top() + 14.0), pos2(x, bottom)],
            Stroke::new(1.0, p.accent),
        );
        let head = vec![
            pos2(x - 5.0, ruler.top() + 4.0),
            pos2(x + 5.0, ruler.top() + 4.0),
            pos2(x + 5.0, ruler.top() + 10.0),
            pos2(x, ruler.top() + 15.0),
            pos2(x - 5.0, ruler.top() + 10.0),
        ];
        pp.add(egui::Shape::convex_polygon(head, p.accent, Stroke::NONE));
    }
    navigator(ui, st, &geo, comp, len);

    // Clicking below the last row clears the selection; the graph has its own.
    let right = if st.graph.on {
        list.right()
    } else {
        body.right()
    };
    let empty = Rect::from_min_max(
        pos2(
            full.left(),
            (body.top() + content_h - st.scroll).max(body.top()),
        ),
        pos2(right, body.bottom()),
    );
    if empty.height() > 1.0
        && ui
            .interact(
                empty,
                egui::Id::unique(("tl-empty", cx.comp_id)),
                Sense::click(),
            )
            .clicked()
    {
        st.selected.clear();
        st.keys.clear();
        st.props.clear();
    }
}

fn header_list(ui: &mut Ui, st: &mut TimelineState, cx: &mut Ctx<'_>, rect: Rect) {
    let p = widgets::palette(ui);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(Vec2::new(8.0, 4.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let (r, _) = child.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
    icons::paint(&child, Icon::Search, r, p.text_faint);
    child.add(
        egui::TextEdit::singleline(&mut st.search)
            .hint_text(tr("timeline-search"))
            .desired_width((rect.width() - 152.0).max(40.0)),
    );
    let t = cx.fr().frame_to_time(*cx.frame);
    let ready = st.selected.iter().any(|id| {
        let l = cx.comp.layers.get(id);
        l.is_some_and(|l| mish_anim::ops::can_split(l, t))
    });
    let tip = tr(Action::SplitLayer.label_key());
    let key = cx.split_key;
    if widgets::icon_button_with(&mut child, Icon::Split, tip, ready, |ui| {
        ui.horizontal(|ui| {
            ui.label(tip);
            if let Some(c) = key {
                widgets::shortcut(ui, c, p.text_dim);
            }
        });
        if !ready {
            let why = egui::RichText::new(tr("timeline-split-how")).size(11.0);
            ui.label(why.color(p.text_dim));
        }
    })
    .clicked()
    {
        *cx.run = Some(Action::SplitLayer);
    }
    let (icon, tip) = if st.snap {
        (Icon::Magnet, tr("timeline-snap-on"))
    } else {
        (Icon::MagnetOff, tr("timeline-snap-off"))
    };
    if widgets::icon_button_with(&mut child, icon, tip, true, |ui| {
        ui.label(tip);
    })
    .clicked()
    {
        st.snap = !st.snap;
    }
    let tip = if st.graph.on {
        tr("timeline-graph-off")
    } else {
        tr("timeline-graph-on")
    };
    if widgets::toggle(&mut child, Icon::Graph, st.graph.on, tip).clicked() {
        st.graph.on = !st.graph.on;
    }
}

fn ruler_ui(ui: &mut Ui, st: &mut TimelineState, geo: &Geo, cx: &mut Ctx<'_>, len: i64) {
    let p = widgets::palette(ui);
    let fr = cx.fr();
    let ruler = geo.ruler;
    let painter = ui.painter().with_clip_rect(ruler);
    let step = tick_step(geo.ppf, fr.as_f64().round() as i64);
    let minor = [step / 10, step / 5, step / 2]
        .into_iter()
        .find(|m| *m > 0 && *m as f32 * geo.ppf >= 6.0);
    let first = (geo.frame_at(ruler.left()) / step as f64).floor() as i64 * step;
    let last = (geo.frame_at(ruler.right()).ceil() as i64).min(len);
    let mut f = first.max(0);
    while f <= last {
        let x = geo.x_of(f as f64);
        painter.line_segment(
            [pos2(x, ruler.bottom() - 10.0), pos2(x, ruler.bottom())],
            Stroke::new(1.0, p.text_faint),
        );
        painter.text(
            pos2(x + 3.0, ruler.top() + 16.0),
            Align2::LEFT_TOP,
            short_time(f, fr),
            FontId::monospace(10.0),
            p.text_dim,
        );
        if let Some(m) = minor {
            let mut k = f + m;
            while k < f + step && k <= last {
                let mx = geo.x_of(k as f64);
                painter.line_segment(
                    [pos2(mx, ruler.bottom() - 4.0), pos2(mx, ruler.bottom())],
                    Stroke::new(1.0, p.line),
                );
                k += m;
            }
        }
        f += step;
    }
    // Work area: a band along the bottom of the ruler, with a handle at each end.
    let wa = cx.comp.work_area;
    let band = Rect::from_min_max(
        pos2(
            geo.x_of(fr.time_to_frame(wa[0]) as f64),
            ruler.bottom() - 4.0,
        ),
        pos2(
            geo.x_of(fr.time_to_frame(wa[1]) as f64),
            ruler.bottom() - 1.0,
        ),
    );
    painter.rect_filled(band, CornerRadius::ZERO, p.text_faint);
    // Composition markers.
    for m in &cx.comp.markers {
        let x = geo.x_of(fr.time_to_frame(m.time) as f64);
        let c = label_color(m.label).unwrap_or(p.text_dim);
        let tri = vec![
            pos2(x - 4.0, ruler.top() + 2.0),
            pos2(x + 4.0, ruler.top() + 2.0),
            pos2(x, ruler.top() + 8.0),
        ];
        painter.add(egui::Shape::convex_polygon(tri, c, Stroke::NONE));
    }

    let mut on_handle = false;
    for (end, x) in [(false, band.left()), (true, band.right())] {
        let h = Rect::from_center_size(pos2(x, band.center().y - 2.0), Vec2::new(8.0, 12.0));
        painter.rect_filled(
            Rect::from_center_size(pos2(x, band.center().y - 2.0), Vec2::new(3.0, 10.0)),
            CornerRadius::same(1),
            p.text_dim,
        );
        let resp = ui
            .interact(
                h,
                egui::Id::unique(("tl-wa", cx.comp_id, end)),
                Sense::drag(),
            )
            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
            .on_hover_text(tr("timeline-work-area"));
        on_handle |= resp.hovered() || resp.dragged();
        if resp.drag_started() {
            st.drag = Some(Drag::WorkArea {
                end,
                gesture: new_gesture(),
            });
        }
    }
    // Scrubbing.
    let resp = ui.interact(
        ruler,
        egui::Id::unique(("tl-ruler", cx.comp_id)),
        Sense::click_and_drag(),
    );
    if resp.drag_started() && st.drag.is_none() && !on_handle {
        st.drag = Some(Drag::Scrub);
    }
    let scrub = resp.clicked() && !on_handle || matches!(st.drag, Some(Drag::Scrub));
    if scrub && let Some(q) = ui.input(|i| i.pointer.interact_pos()) {
        *cx.frame = (geo.frame_at(q.x).round() as i64).clamp(0, (len - 1).max(0));
    }
}

/// Continue the drag in progress: send its command, end it when the button is up.
fn drags(ui: &mut Ui, st: &mut TimelineState, geo: &Geo, cx: &mut Ctx<'_>, len: i64) {
    let Some(mut drag) = st.drag.take() else {
        return;
    };
    let down = ui.input(|i| i.pointer.primary_down());
    let Some(q) = ui.input(|i| i.pointer.interact_pos()) else {
        st.drag = Some(drag);
        return;
    };
    let fr = cx.fr();
    let frame_now = geo.frame_at(q.x);
    // Snap to what lines up: the playhead, the ends of every layer, the work area.
    let limit = f64::from(SNAP / geo.ppf);
    let snapping = st.snap != ui.input(|i| i.modifiers.command);
    let snap_points = |skip: Id| -> Vec<f64> {
        let mut v = vec![*cx.frame as f64, 0.0, len as f64];
        for (id, l) in &cx.comp.layers {
            if *id != skip {
                v.push(fr.time_to_frame(l.in_point) as f64);
                v.push(fr.time_to_frame(l.out_point) as f64);
            }
        }
        v.push(fr.time_to_frame(cx.comp.work_area[0]) as f64);
        v.push(fr.time_to_frame(cx.comp.work_area[1]) as f64);
        v
    };
    if !down {
        // Released: moved keys stay selected at their new times.
        if let Drag::Keys { last, orig, .. } = &drag {
            let moved: Vec<(Id, &Vec<String>)> = orig.iter().map(|(l, p, _)| (*l, p)).collect();
            st.keys = st
                .keys
                .iter()
                .map(|r| match cx.comp.layers.get(&r.layer) {
                    Some(l) if moved.contains(&(r.layer, &r.path)) => KeyRef {
                        time: shift_key(l, r.time, *last, fr),
                        ..r.clone()
                    },
                    _ => r.clone(),
                })
                .collect();
        }
        return;
    }
    match &mut drag {
        Drag::Scrub => {}
        Drag::WorkArea { end, gesture } => {
            let f = frame_now.round().clamp(0.0, len as f64) as i64;
            let wa = cx.comp.work_area;
            let (a0, b0) = (fr.time_to_frame(wa[0]), fr.time_to_frame(wa[1]));
            let (a, b) = if *end {
                (a0, f.max(a0 + 1))
            } else {
                (f.min(b0 - 1), b0)
            };
            if (a, b) != (a0, b0) {
                cx.edits.push((
                    Command::SetWorkArea {
                        comp: cx.comp_id,
                        range: [fr.frame_to_time(a), fr.frame_to_time(b)],
                    },
                    Some(*gesture),
                ));
            }
        }
        Drag::Bar {
            layer,
            part,
            orig,
            from,
            last,
            gesture,
        } => {
            let (in0, out0, start0) = *orig;
            let mut delta = (frame_now - *from).round() as i64;
            let (fi, fo) = (fr.time_to_frame(in0), fr.time_to_frame(out0));
            if snapping {
                let pts = snap_points(*layer);
                let ends: &[i64] = match part {
                    BarPart::Move => &[fi, fo],
                    BarPart::In => &[fi],
                    BarPart::Out => &[fo],
                };
                // The end closest to something to snap to decides.
                let best = ends
                    .iter()
                    .filter_map(|e| {
                        let x = (e + delta) as f64;
                        snap_to(x, &pts, limit).map(|s| (s - x, *e))
                    })
                    .min_by(|a, b| a.0.abs().total_cmp(&b.0.abs()));
                if let Some((d, _)) = best {
                    delta += d.round() as i64;
                }
            }
            if delta != *last {
                *last = delta;
                let one = fr.frame_to_time(1);
                let shift = |t: Time, frames: i64| {
                    fr.frame_to_time(fr.time_to_frame(t) + frames)
                        .0
                        .saturating_add(t.0 - fr.frame_to_time(fr.time_to_frame(t)).0)
                };
                let (in_point, out_point, start_time) = match part {
                    BarPart::Move => (
                        Time(shift(in0, delta)),
                        Time(shift(out0, delta)),
                        Time(shift(start0, delta)),
                    ),
                    BarPart::In => (
                        Time(shift(in0, delta)).min(Time(out0.0 - one.0)),
                        out0,
                        start0,
                    ),
                    BarPart::Out => (
                        in0,
                        Time(shift(out0, delta)).max(Time(in0.0 + one.0)),
                        start0,
                    ),
                };
                if let Some(l) = cx.comp.layers.get(layer) {
                    cx.edits.push((
                        Command::SetTiming {
                            at: cx.at(*layer),
                            in_point,
                            out_point,
                            start_time,
                            stretch: l.stretch,
                        },
                        Some(*gesture),
                    ));
                }
            }
        }
        Drag::Keys {
            from,
            last,
            orig,
            gesture,
        } => {
            let delta = (frame_now - *from).round() as i64;
            if delta != *last {
                *last = delta;
                let mut cmds = Vec::new();
                for (layer, p, prop) in orig.iter() {
                    let Some(l) = cx.comp.layers.get(layer) else {
                        continue;
                    };
                    let picked = |t: Time| {
                        st.keys
                            .iter()
                            .any(|r| r.layer == *layer && &r.path == p && r.time == t)
                    };
                    let mut next = prop.clone();
                    mish_core::vector::retain(&mut next.keys, |k| !picked(k.time));
                    // Moved keys land on top of others at the same time, as in a paste.
                    for k in prop.keys.iter().filter(|k| picked(k.time)) {
                        let mut k = k.clone();
                        k.time = shift_key(l, k.time, delta, fr);
                        next.set_key(k);
                    }
                    cmds.push(Command::SetProperty {
                        at: cx.at(*layer),
                        path: p.clone(),
                        prop: next,
                    });
                }
                if !cmds.is_empty() {
                    cx.edits.push((
                        Command::Batch {
                            label: "cmd-move-keyframes".into(),
                            commands: cmds,
                        },
                        Some(*gesture),
                    ));
                }
            }
        }
        Drag::Navigator { grab } => {
            let k = len as f64 / f64::from(geo.nav.width().max(1.0));
            let span = f64::from(geo.time.width() / geo.ppf);
            st.start = (f64::from(q.x - geo.nav.left()) * k - *grab).clamp(-span * 0.5, len as f64);
        }
    }
    st.drag = Some(drag);
}

/// The translation key of a property's name, from its path.
fn key_name(p: &[String]) -> &'static str {
    match p.last().map(String::as_str) {
        Some(props::ANCHOR) => "prop-anchor",
        Some(props::POSITION) => "prop-position",
        Some(props::POSITION_X) => "prop-position-x",
        Some(props::POSITION_Y) => "prop-position-y",
        Some(props::POSITION_Z) => "prop-position-z",
        Some(props::SCALE) => "prop-scale",
        Some(props::ROTATION_Z) => "prop-rotation",
        Some(props::OPACITY) => "prop-opacity",
        _ => "prop-transform",
    }
}

/// How selected keyframes interpolate.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Interpolation {
    Linear,
    /// Bezier with speeds taken from the neighbours, smooth through the key.
    Auto,
    /// Slow in and out: Bezier with zero speed and a third of the segment's influence.
    Ease,
    /// Slow in and out over three quarters of the segment.
    EaseStrong,
    EaseIn,
    EaseOut,
    Hold,
}

/// One undo step that sets the interpolation of `keys`.
pub fn interpolation_command(
    comp_id: Id,
    comp: &Comp,
    keys: &BTreeSet<KeyRef>,
    how: Interpolation,
) -> Option<Command> {
    use mish_core::property::{Ease, Interp};
    let ease = Ease::new(0.0, 1.0 / 3.0);
    let strong = Ease::new(0.0, 0.75);
    let mut commands = Vec::new();
    for k in keys {
        let Some(prop) = comp.layers.get(&k.layer).and_then(|l| l.props.get(&k.path)) else {
            continue;
        };
        let Some(i) = prop.key_at(k.time) else {
            continue;
        };
        let mut key = prop.keys[i].clone();
        let dims = prop.temporal_dims();
        let eased = vec![ease; dims];
        let flat = vec![Ease::default(); dims];
        key.auto_bezier = false;
        key.continuous = false;
        match how {
            Interpolation::Linear => {
                key.in_interp = Interp::Linear;
                key.out_interp = Interp::Linear;
                key.in_ease = flat.clone();
                key.out_ease = flat;
            }
            Interpolation::Auto => {
                key.in_interp = Interp::Bezier;
                key.out_interp = Interp::Bezier;
                key.auto_bezier = true;
                key.continuous = true;
            }
            Interpolation::Ease => {
                key.in_interp = Interp::Bezier;
                key.out_interp = Interp::Bezier;
                key.in_ease = eased.clone();
                key.out_ease = eased;
            }
            Interpolation::EaseStrong => {
                key.in_interp = Interp::Bezier;
                key.out_interp = Interp::Bezier;
                key.in_ease = vec![strong; dims];
                key.out_ease = vec![strong; dims];
            }
            Interpolation::EaseIn => {
                key.in_interp = Interp::Bezier;
                key.in_ease = eased;
            }
            Interpolation::EaseOut => {
                key.out_interp = Interp::Bezier;
                key.out_ease = eased;
            }
            Interpolation::Hold => {
                key.out_interp = Interp::Hold;
            }
        }
        commands.push(Command::SetKey {
            at: LayerRef {
                comp: comp_id,
                layer: k.layer,
            },
            path: k.path.clone(),
            key,
        });
    }
    (!commands.is_empty()).then(|| Command::Batch {
        label: "cmd-keyframe-interpolation".into(),
        commands,
    })
}

/// A key's layer time moved by `delta` composition frames.
fn shift_key(l: &Layer, tau: Time, delta: i64, fr: FrameRate) -> Time {
    let f = fr.time_to_frame(comp_time(l, tau)) + delta;
    layer_time(l, fr.frame_to_time(f))
}

#[allow(clippy::too_many_arguments)]
fn row_ui(
    ui: &mut Ui,
    st: &mut TimelineState,
    geo: &Geo,
    cx: &mut Ctx<'_>,
    row: &RowItem,
    l: &Layer,
    r: Rect,
    list_w: f32,
    rows: &[RowItem],
) {
    let p = widgets::palette(ui);
    let fr = cx.fr();
    let selected = st.selected.contains(&row.layer);
    let list = Rect::from_min_max(r.min, pos2(r.left() + list_w, r.bottom()));
    let time = Rect::from_min_max(
        pos2(geo.time.left(), r.top()),
        pos2(geo.time.right(), r.bottom()),
    );
    let painter = ui.painter().clone();
    let prop_selected = match row.kind {
        RowKind::Prop(i) => transform_props(l)
            .get(i)
            .is_some_and(|(_, pp)| st.props.contains(&(row.layer, pp.clone()))),
        RowKind::Layer => false,
    };
    let bg = if (selected && row.kind == RowKind::Layer) || prop_selected {
        p.selected
    } else if row.index % 2 == 1 {
        p.row_alt
    } else {
        p.panel
    };
    painter.rect_filled(list, CornerRadius::ZERO, bg);
    let line_end = if st.graph.on { list.right() } else { r.right() };
    painter.line_segment(
        [
            pos2(r.left(), r.bottom() - 0.5),
            pos2(line_end, r.bottom() - 0.5),
        ],
        Stroke::new(1.0, p.line.gamma_multiply(0.5)),
    );
    let cy = r.center().y;
    match row.kind {
        RowKind::Layer => {
            if selected {
                painter.rect_filled(
                    Rect::from_min_size(list.min, Vec2::new(2.0, ROW)),
                    CornerRadius::ZERO,
                    p.accent,
                );
            }
            // Switches.
            let mut child = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(Rect::from_min_size(list.min, Vec2::new(48.0, ROW)))
                    .layout(egui::Layout::left_to_right(egui::Align::Center)),
            );
            child.spacing_mut().item_spacing = Vec2::ZERO;
            for (switch, on, on_icon, off_icon, tip) in [
                (
                    Switch::Visible,
                    l.switches.visible,
                    Icon::Eye,
                    Icon::EyeOff,
                    tr("switch-video"),
                ),
                (
                    Switch::Lock,
                    l.switches.lock,
                    Icon::Lock,
                    Icon::Unlock,
                    tr("switch-lock"),
                ),
            ] {
                if widgets::switch(&mut child, on_icon, off_icon, on, tip).clicked() {
                    cx.edits.push((
                        Command::SetSwitch {
                            at: cx.at(row.layer),
                            switch,
                            on: !on,
                        },
                        None,
                    ));
                }
            }
            // Expand chevron.
            let open = st.expanded.contains(&row.layer);
            let chev = Rect::from_center_size(pos2(list.left() + 60.0, cy), Vec2::splat(16.0));
            let cr = ui.interact(
                chev,
                egui::Id::unique(("tl-chev", cx.comp_id, row.layer)),
                Sense::click(),
            );
            icons::paint(
                ui,
                if open {
                    Icon::ChevronDown
                } else {
                    Icon::ChevronRight
                },
                chev.shrink(2.0),
                if cr.hovered() { p.text } else { p.text_dim },
            );
            cr.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::Role::CheckBox,
                    true,
                    open,
                    crate::i18n::trf("a11y-expand", &[("name", l.name.clone().into())]),
                )
            });
            if cr.clicked() {
                if open {
                    st.expanded.remove(&row.layer);
                } else {
                    st.expanded.insert(row.layer);
                }
            }
            painter.text(
                pos2(list.left() + 92.0, cy),
                Align2::RIGHT_CENTER,
                format!("{}", row.index + 1),
                FontId::monospace(12.0),
                p.text_dim,
            );
            if let Some(c) = label_color(l.label) {
                let chip =
                    Rect::from_center_size(pos2(list.left() + 104.0, cy), Vec2::new(4.0, 14.0));
                painter.rect_filled(chip, CornerRadius::same(1), c);
            }
            // The kind of layer, or a solid's colour.
            let lead = Rect::from_center_size(pos2(list.left() + 122.0, cy), Vec2::splat(14.0));
            match crate::panels::kind_lead(&l.kind) {
                widgets::Lead::Icon(icon) => icons::paint(ui, icon, lead, p.text_dim),
                widgets::Lead::Swatch(c) => {
                    painter.rect_filled(lead.shrink(2.0), CornerRadius::same(2), c);
                }
            }
            ui.interact(
                lead,
                egui::Id::unique(("tl-kind", cx.comp_id, row.layer)),
                Sense::hover(),
            )
            .on_hover_text(tr(crate::panels::kind_key(&l.kind)));
            let dim = !l.switches.visible;
            painter.with_clip_rect(list.shrink(1.0)).text(
                pos2(list.left() + 136.0, cy),
                Align2::LEFT_CENTER,
                &l.name,
                FontId::proportional(13.0),
                if dim { p.text_faint } else { p.text },
            );
            // Selecting: click, Shift-click for a range, primary-click to add or remove.
            let name_area = Rect::from_min_max(pos2(list.left() + 132.0, r.top()), list.max);
            let resp = ui.interact(
                name_area,
                egui::Id::unique(("tl-row", cx.comp_id, row.layer)),
                Sense::click(),
            );
            resp.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::Row, true, selected, &l.name)
            });
            if resp.clicked() {
                select(st, row.layer, rows, ui.input(|i| i.modifiers));
            }
            if !st.graph.on {
                bar_ui(ui, st, geo, cx, row.layer, l, time, selected);
            }
        }
        RowKind::Prop(i) => {
            let props = transform_props(l);
            let Some((key, ppath)) = props.get(i) else {
                return;
            };
            let Some(prop) = l.props.get(ppath) else {
                return;
            };
            // The value fields sit at the right; the name takes what is left of them.
            let fw = 132.0;
            let fields_left = list.right() - 36.0 - fw;
            // Selecting the property shows its curves in the graph editor.
            let name_area = Rect::from_min_max(
                pos2(list.left() + 92.0, r.top()),
                pos2(fields_left - 4.0, r.bottom()),
            );
            if name_area.width() > 0.0 {
                let resp = ui.interact(
                    name_area,
                    egui::Id::unique(("tl-prop", cx.comp_id, row.layer, i)),
                    Sense::click(),
                );
                resp.widget_info(|| {
                    egui::WidgetInfo::selected(egui::Role::Row, true, prop_selected, tr(key))
                });
                if resp.clicked() {
                    select_prop(st, row.layer, ppath, ui.input(|i| i.modifiers));
                }
            }
            painter
                .with_clip_rect(Rect::from_min_max(
                    pos2(list.left(), r.top()),
                    pos2(fields_left - 6.0, r.bottom()),
                ))
                .text(
                    pos2(list.left() + 96.0, cy),
                    Align2::LEFT_CENTER,
                    tr(key),
                    FontId::proportional(12.0),
                    p.text_dim,
                );
            let tau = layer_time(l, fr.frame_to_time(*cx.frame));
            let value = mish_anim::eval::value_at(prop, tau);
            // The value, editable: drag it or click and type.
            let fr_rect = Rect::from_min_max(
                pos2(list.right() - 36.0 - fw, r.top() + 2.0),
                pos2(list.right() - 36.0, r.bottom() - 2.0),
            );
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(fr_rect));
            if let Some((v, gesture)) = crate::properties::value_fields(
                &mut child,
                egui::Id::unique(("tl-val", cx.comp_id, row.layer, i)),
                key,
                &value,
                prop.is_animated(),
                fw,
            ) {
                let cmd = crate::properties::set_command(cx.at(row.layer), ppath, prop, tau, v);
                cx.edits.push((cmd, gesture));
            }
            // Stopwatch: start animating with a key here, or stop (keeping the value).
            let sw = Rect::from_center_size(pos2(list.right() - 18.0, cy), Vec2::splat(20.0));
            let resp = ui
                .interact(
                    sw,
                    egui::Id::unique(("tl-sw", cx.comp_id, row.layer, i)),
                    Sense::click(),
                )
                .on_hover_text(tr("timeline-stopwatch"));
            resp.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::Role::CheckBox,
                    true,
                    prop.is_animated(),
                    crate::i18n::trf("a11y-stopwatch", &[("name", tr(key).into())]),
                )
            });
            icons::paint(
                ui,
                Icon::Stopwatch,
                sw.shrink(3.0),
                if prop.is_animated() {
                    p.accent
                } else if resp.hovered() {
                    p.text
                } else {
                    p.text_faint
                },
            );
            if resp.clicked() {
                let cmd = crate::properties::stopwatch(cx.at(row.layer), ppath, prop, tau, value);
                cx.edits.push((cmd, None));
            }
            if !st.graph.on {
                keys_ui(ui, st, geo, cx, row.layer, l, ppath, prop, time);
            }
        }
    }
}

fn select_prop(st: &mut TimelineState, layer: Id, path: &[String], m: egui::Modifiers) {
    let item = (layer, path.to_vec());
    if m.shift || m.command {
        if !st.props.remove(&item) {
            st.props.insert(item);
        }
    } else {
        st.props.clear();
        st.props.insert(item);
        st.selected.clear();
    }
    st.selected.insert(layer);
    st.anchor = Some(layer);
}

fn select(st: &mut TimelineState, id: Id, rows: &[RowItem], m: egui::Modifiers) {
    if m.shift
        && let Some(a) = st.anchor
    {
        let pos = |x: Id| {
            rows.iter()
                .position(|r| r.layer == x && r.kind == RowKind::Layer)
        };
        if let (Some(i), Some(j)) = (pos(a), pos(id)) {
            let (i, j) = (i.min(j), i.max(j));
            for r in &rows[i..=j] {
                if r.kind == RowKind::Layer {
                    st.selected.insert(r.layer);
                }
            }
            return;
        }
    }
    if m.command {
        if !st.selected.remove(&id) {
            st.selected.insert(id);
        }
    } else {
        st.selected.clear();
        st.selected.insert(id);
        st.keys.clear();
        st.props.clear();
    }
    st.anchor = Some(id);
}

#[allow(clippy::too_many_arguments)]
fn bar_ui(
    ui: &mut Ui,
    st: &mut TimelineState,
    geo: &Geo,
    cx: &mut Ctx<'_>,
    id: Id,
    l: &Layer,
    row: Rect,
    selected: bool,
) {
    let p = widgets::palette(ui);
    let fr = cx.fr();
    let (fi, fo) = (fr.time_to_frame(l.in_point), fr.time_to_frame(l.out_point));
    let bar = Rect::from_min_max(
        pos2(geo.x_of(fi as f64), row.top() + 4.0),
        pos2(geo.x_of(fo as f64), row.bottom() - 4.0),
    );
    let clip = row.intersect(geo.time);
    let painter = ui.painter().with_clip_rect(clip);
    let base = label_color(l.label).unwrap_or(Color32::from_gray(0x5A));
    let fill = if l.switches.visible {
        base.gamma_multiply(0.55)
    } else {
        base.gamma_multiply(0.25)
    };
    painter.rect_filled(bar, CornerRadius::same(2), fill);
    if selected {
        painter.rect_stroke(
            bar,
            CornerRadius::same(2),
            Stroke::new(1.0, p.accent),
            egui::StrokeKind::Inside,
        );
    }
    // Layer markers.
    for m in &l.markers {
        let x = geo.x_of(fr.time_to_frame(comp_time(l, m.time)) as f64);
        painter.line_segment(
            [pos2(x, bar.top() + 2.0), pos2(x, bar.bottom() - 2.0)],
            Stroke::new(1.5, label_color(m.label).unwrap_or(p.text)),
        );
    }
    // Keys of a collapsed layer, as small marks on its bar.
    if !st.expanded.contains(&id) {
        for (_, ppath) in transform_props(l) {
            if let Some(prop) = l.props.get(&ppath) {
                for k in &prop.keys {
                    let x = geo.x_of(fr.time_to_frame(comp_time(l, k.time)) as f64);
                    painter.circle_filled(pos2(x, row.center().y), 2.0, p.text);
                }
            }
        }
    }
    if l.switches.lock || bar.width() <= 0.0 {
        return;
    }
    // Ends trim, the middle moves.
    let edge = EDGE.min(bar.width() / 3.0);
    let parts = [
        (
            BarPart::In,
            Rect::from_min_max(bar.min, pos2(bar.left() + edge, bar.bottom())),
        ),
        (
            BarPart::Out,
            Rect::from_min_max(pos2(bar.right() - edge, bar.top()), bar.max),
        ),
        (
            BarPart::Move,
            Rect::from_min_max(
                pos2(bar.left() + edge, bar.top()),
                pos2(bar.right() - edge, bar.bottom()),
            ),
        ),
    ];
    for (part, area) in parts {
        let area = area.intersect(clip);
        if area.width() <= 0.0 {
            continue;
        }
        let resp = ui.interact(
            area,
            egui::Id::unique(("tl-bar", cx.comp_id, id, part as u8)),
            Sense::click_and_drag(),
        );
        let resp = if part == BarPart::Move {
            resp
        } else {
            resp.on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
        };
        if resp.clicked() && !selected {
            st.selected.clear();
            st.selected.insert(id);
            st.anchor = Some(id);
        }
        if resp.drag_started()
            && let Some(q) = ui.input(|i| i.pointer.press_origin())
        {
            if !selected {
                st.selected.clear();
                st.selected.insert(id);
            }
            st.drag = Some(Drag::Bar {
                layer: id,
                part,
                orig: (l.in_point, l.out_point, l.start_time),
                from: geo.frame_at(q.x),
                last: 0,
                gesture: new_gesture(),
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn keys_ui(
    ui: &mut Ui,
    st: &mut TimelineState,
    geo: &Geo,
    cx: &mut Ctx<'_>,
    id: Id,
    l: &Layer,
    ppath: &[String],
    prop: &Property,
    row: Rect,
) {
    let p = widgets::palette(ui);
    let fr = cx.fr();
    let clip = row.intersect(geo.time);
    let painter = ui.painter().with_clip_rect(clip);
    let cy = row.center().y;
    for k in &prop.keys {
        let x = geo.x_of(fr.time_to_frame(comp_time(l, k.time)) as f64);
        if x < clip.left() - 8.0 || x > clip.right() + 8.0 {
            continue;
        }
        let r = KeyRef {
            layer: id,
            path: ppath.to_vec(),
            time: k.time,
        };
        let on = st.keys.contains(&r);
        let c = if on { p.accent } else { p.text_dim };
        let shape = match (k.in_interp, k.out_interp) {
            (_, mish_core::property::Interp::Hold) => egui::Shape::rect_filled(
                Rect::from_center_size(pos2(x, cy), Vec2::splat(8.0)),
                CornerRadius::same(1),
                c,
            ),
            // Eased keys: an hourglass, rounded on the eased side.
            (mish_core::property::Interp::Bezier, _) | (_, mish_core::property::Interp::Bezier) => {
                egui::Shape::circle_filled(pos2(x, cy), 5.0, c)
            }
            _ => egui::Shape::convex_polygon(
                vec![
                    pos2(x, cy - 5.5),
                    pos2(x + 5.5, cy),
                    pos2(x, cy + 5.5),
                    pos2(x - 5.5, cy),
                ],
                c,
                Stroke::new(1.0, p.base),
            ),
        };
        painter.add(shape);
        let hit = Rect::from_center_size(pos2(x, cy), Vec2::splat(12.0)).intersect(clip);
        if hit.width() <= 0.0 {
            continue;
        }
        let resp = ui.interact(
            hit,
            egui::Id::unique(("tl-key", cx.comp_id, id, ppath.join("/"), k.time.0)),
            Sense::click_and_drag(),
        );
        let frame_no = fr.time_to_frame(comp_time(l, k.time));
        resp.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::ListItem,
                true,
                on,
                crate::i18n::trf(
                    "a11y-keyframe",
                    &[
                        ("name", tr(key_name(ppath)).into()),
                        ("frame", frame_no.into()),
                    ],
                ),
            )
        });
        let m = ui.input(|i| i.modifiers);
        resp.context_menu(|ui| {
            // The menu acts on the selection, which this key joins.
            if !st.keys.contains(&r) {
                st.keys.clear();
                st.keys.insert(r.clone());
            }
            for (how, key) in graph::PRESETS {
                if ui.button(tr(key)).clicked() {
                    if let Some(c) = interpolation_command(cx.comp_id, cx.comp, &st.keys, how) {
                        cx.edits.push((c, None));
                    }
                    ui.close();
                }
            }
        });
        if resp.clicked() {
            if m.shift || m.command {
                if !st.keys.remove(&r) {
                    st.keys.insert(r.clone());
                }
            } else {
                st.keys.clear();
                st.keys.insert(r.clone());
            }
            *cx.frame = fr.time_to_frame(comp_time(l, k.time));
        }
        if resp.drag_started()
            && let Some(q) = ui.input(|i| i.pointer.press_origin())
        {
            if !on {
                if !(m.shift || m.command) {
                    st.keys.clear();
                }
                st.keys.insert(r.clone());
            }
            // Every property with a selected key, as it is now.
            let mut orig: Vec<(Id, Vec<String>, Property)> = Vec::new();
            for kr in &st.keys {
                if orig.iter().any(|(a, b, _)| *a == kr.layer && *b == kr.path) {
                    continue;
                }
                if let Some(pr) = cx
                    .comp
                    .layers
                    .get(&kr.layer)
                    .and_then(|l| l.props.get(&kr.path))
                {
                    orig.push((kr.layer, kr.path.clone(), pr.clone()));
                }
            }
            st.drag = Some(Drag::Keys {
                from: geo.frame_at(q.x),
                last: 0,
                orig,
                gesture: new_gesture(),
            });
        }
    }
}

fn navigator(ui: &mut Ui, st: &mut TimelineState, geo: &Geo, comp: &Comp, len: i64) {
    let p = widgets::palette(ui);
    let nav = geo.nav;
    let painter = ui.painter().with_clip_rect(nav);
    painter.rect_filled(nav, CornerRadius::ZERO, p.panel);
    let fr = comp.settings.frame_rate;
    let k = nav.width() / len.max(1) as f32;
    // The layers in miniature: four thin lanes, each layer drawn faintly in one, so a
    // long stack shows where its layers are without turning into a block.
    let lane = (nav.height() - 6.0) / 4.0;
    for (i, (_, l)) in comp.layers_in_order().enumerate().take(256) {
        let a = nav.left() + fr.time_to_frame(l.in_point) as f32 * k;
        let b = nav.left() + fr.time_to_frame(l.out_point) as f32 * k;
        let y = nav.top() + 3.0 + (i % 4) as f32 * lane + lane * 0.5;
        let c = label_color(l.label).unwrap_or(p.text_faint);
        painter.line_segment(
            [pos2(a, y), pos2(b.max(a + 1.0), y)],
            Stroke::new(1.0, c.gamma_multiply(0.35)),
        );
    }
    // The part on screen.
    let a = nav.left() + st.start as f32 * k;
    let b = nav.left() + (geo.frame_at(geo.time.right()) as f32) * k;
    let window = Rect::from_min_max(pos2(a, nav.top() + 1.0), pos2(b, nav.bottom() - 1.0));
    painter.rect_stroke(
        window,
        CornerRadius::same(2),
        Stroke::new(1.0, p.text_dim),
        egui::StrokeKind::Inside,
    );
    let resp = ui.interact(
        nav,
        egui::Id::unique(("tl-nav", comp.settings.width, len)),
        Sense::click_and_drag(),
    );
    if resp.drag_started()
        && let Some(q) = ui.input(|i| i.pointer.press_origin())
    {
        let at = f64::from(q.x - nav.left()) / f64::from(k);
        let inside = (a..=b).contains(&q.x);
        // Grabbing the window keeps the grab point; elsewhere the window centres on it.
        let grab = if inside {
            at - st.start
        } else {
            f64::from((b - a) / k) * 0.5
        };
        st.drag = Some(Drag::Navigator { grab });
    }
    if resp.clicked()
        && let Some(q) = ui.input(|i| i.pointer.interact_pos())
    {
        let span = f64::from((b - a) / k);
        st.start = f64::from(q.x - nav.left()) / f64::from(k) - span * 0.5;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::layer::LayerKind;
    use mish_core::project::{CompSettings, MotionBlur};
    use mish_core::time::FLICKS_PER_SECOND;

    fn comp(n: usize) -> Comp {
        let mut c = Comp::new(CompSettings {
            width: 1920,
            height: 1080,
            pixel_aspect: [1, 1],
            frame_rate: FrameRate::FPS_25,
            duration: Time(10 * FLICKS_PER_SECOND),
            start_time: Time::ZERO,
            background: [0.0; 3],
            motion_blur: MotionBlur::default(),
        });
        for i in 0..n {
            let id = Id(i as u64 + 1);
            let l = Layer::new(
                format!("Layer {i}"),
                LayerKind::Null,
                Time::ZERO,
                Time(10 * FLICKS_PER_SECOND),
            );
            c.layers.insert(id, l);
            c.order.push_back(id);
        }
        c
    }

    #[test]
    fn rows_expand_and_filter() {
        let c = comp(3);
        let mut st = TimelineState::default();
        assert_eq!(rows(&c, &st).len(), 3);
        st.expanded.insert(Id(2));
        let r = rows(&c, &st);
        assert_eq!(r.len(), 3 + 5);
        assert_eq!(r[1].layer, Id(2));
        assert_eq!(r[2].kind, RowKind::Prop(0));
        st.search = "layer 2".into();
        let r = rows(&c, &st);
        assert_eq!(r.len(), 1);
        assert_eq!(r[0].layer, Id(3));
        // A property name finds that property on every layer.
        st.search = crate::i18n::tr("prop-opacity").to_lowercase();
        let r = rows(&c, &st);
        assert_eq!(r.len(), 6);
        assert!(
            r.iter()
                .filter(|x| matches!(x.kind, RowKind::Prop(_)))
                .count()
                == 3
        );
    }

    #[test]
    fn only_rows_in_view_are_drawn() {
        assert_eq!(visible_range(500, 0.0, 240.0), (0, 11));
        assert_eq!(visible_range(500, 24.0 * 100.0 + 5.0, 240.0), (100, 11));
        assert_eq!(visible_range(500, 24.0 * 495.0, 240.0), (495, 5));
        assert_eq!(visible_range(3, 0.0, 240.0), (0, 3));
        assert_eq!(visible_range(0, 0.0, 240.0), (0, 0));
    }

    #[test]
    fn easing_slows_the_start_and_the_end() {
        use mish_core::property::Keyframe;
        use mish_core::value::Value;
        let mut c = comp(1);
        let p = path(&[props::TRANSFORM, props::OPACITY]);
        let fr = FrameRate::FPS_25;
        {
            let l = c.layers.get_mut(&Id(1)).expect("layer");
            let prop = l.props.get_mut(&p).expect("opacity");
            prop.set_key(Keyframe::linear(Time::ZERO, Value::Scalar(0.0), 1));
            prop.set_key(Keyframe::linear(
                fr.frame_to_time(20),
                Value::Scalar(100.0),
                1,
            ));
        }
        let keys: BTreeSet<KeyRef> = [Time::ZERO, fr.frame_to_time(20)]
            .into_iter()
            .map(|time| KeyRef {
                layer: Id(1),
                path: p.clone(),
                time,
            })
            .collect();
        let cmd = interpolation_command(Id(9), &c, &keys, Interpolation::Ease).expect("command");
        let Command::Batch { commands, .. } = &cmd else {
            panic!("{cmd:?}");
        };
        assert_eq!(commands.len(), 2);
        let mut l = c.layers[&Id(1)].clone();
        for sub in commands {
            if let Command::SetKey { key, .. } = sub {
                assert_eq!(key.in_interp, mish_core::property::Interp::Bezier);
                assert!((key.out_ease[0].influence - 1.0 / 3.0).abs() < 1e-12);
                l.props.get_mut(&p).expect("opacity").set_key(key.clone());
            }
        }
        let at = |f: i64| {
            mish_anim::eval::scalar_at(l.props.get(&p).expect("opacity"), fr.frame_to_time(f))
        };
        // Linear would be 25 at a quarter of the way; eased it is well below.
        assert!(at(5) < 20.0, "eased start {}", at(5));
        assert!((at(10) - 50.0).abs() < 1.0, "symmetric middle {}", at(10));
        assert!(at(15) > 80.0, "eased end {}", at(15));
    }

    #[test]
    fn ruler_steps_and_snapping() {
        assert_eq!(tick_step(10.0, 25), 10);
        assert_eq!(tick_step(1.0, 25), 125);
        assert_eq!(tick_step(64.0, 25), 1);
        assert_eq!(snap_to(10.3, &[0.0, 10.0, 12.0], 0.5), Some(10.0));
        assert_eq!(snap_to(11.2, &[0.0, 10.0, 12.0], 0.5), None);
        assert_eq!(short_time(25 * 61 + 3, FrameRate::FPS_25), "01:01:03");
    }
}

/// The timeline driven by simulated pointer input, with its commands applied to a
/// document as the application does.
#[cfg(test)]
mod ui_tests {
    use super::*;
    use egui_kittest::Harness;
    use egui_kittest::kittest::Queryable;
    use mish_core::layer::LayerKind;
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
        }
    }

    fn harness(w: World) -> Harness<'static, World> {
        Harness::builder()
            .with_size(Vec2::new(1180.0, 420.0))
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
                            comp_id: COMP,
                            comp,
                            frame: &mut w.frame,
                            edits: &mut edits,
                            split_key: None,
                            run: &mut None,
                        },
                    );
                    for (cmd, gesture) in edits {
                        w.doc.apply_in(cmd, gesture).expect("command applies");
                    }
                },
                w,
            )
    }

    /// The x of a frame and the y of a row, from the same geometry `show` uses.
    fn aim(w: &World, frame: f64, row: usize) -> egui::Pos2 {
        let a = w.area;
        let list_w = LIST.min(a.width() * 0.6);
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
}
