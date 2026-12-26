// SPDX-License-Identifier: GPL-3.0-only
//! The timeline: layers as rows with switches and names on the left and their time bars
//! on the right, the ruler with the playhead, work area and markers on top, and a
//! navigator of the whole composition at the bottom.
//!
//! Only the rows in view are laid out and drawn, so a composition with thousands of
//! layers costs what its visible rows cost. Every change goes out as a command; a drag
//! sends one command per change of position, all under one gesture, which makes it a
//! single undo step.

use crate::actions::{Action, Keymap};
use crate::effects;
use crate::i18n::tr;
use crate::icons::{self, Icon};
use crate::widgets::{self, ROW};
use egui::{Align2, Color32, CornerRadius, FontId, Rect, Sense, Stroke, Ui, Vec2, pos2};
use mish_anim::drawing::Item;
use mish_anim::time::{comp_time, layer_time};
use mish_core::command::{Command, LayerRef};
use mish_core::history::Gesture;
use mish_core::layer::{Switch, props};
use mish_core::project::Comp;
use mish_core::property::{Property, path};
use mish_core::time::FrameRate;
use mish_core::{Id, Layer, Project, Time};
use std::collections::{BTreeSet, HashSet};

mod arrange;
mod bars;
mod columns;
mod drag;
mod easing;
mod graph;
mod groups;
mod items;
mod keyboard;
mod markers;
mod menus;
mod rows;
mod ruler;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod ui_tests;
mod wave;

use arrange::{Rename, check_rename, name_ui};
pub use bars::label_color;
use bars::{bar_ui, keys_ui};
pub use columns::{has_picture, motion_blur_command, offers, switch_command};
use drag::{BarPart, Drag, drags};
pub use easing::{Interpolation, PathKey, has_path_keys, interpolation_command, path_key_command};
pub use graph::GraphState;
use groups::key_name;
pub use groups::{What, all_props, groups};
pub use items::pick as pick_item;
pub use keyboard::{Retime, key_frame, nudge_keys, retime, step_layer};
use markers::{MarkerRef, Owner, markers_ui};
pub use markers::{mark, marker_frame};
use rows::{RowItem, row_ui, select};
pub use rows::{RowKind, rows, visible_range};
use ruler::label_room;
pub use ruler::tick_step;
use ruler::{header_list, navigator, ruler_ui};

/// Height of the ruler with the work area and markers.
const RULER: f32 = 36.0;
/// Height of the navigator under the rows.
const NAV: f32 = 18.0;
/// Least width of the layer list left of the time area, if there is room.
const LIST: f32 = 420.0;
/// Room before the first frame and after the last one, in points.
const MARGIN: f32 = 12.0;
/// Pointer distance, in points, within which a drag snaps.
const SNAP: f32 = 8.0;
/// Grab width of a bar's ends for trimming.
const EDGE: f32 = 6.0;

/// A change to the project, possibly part of a drag.
pub type Edit = (Command, Option<Gesture>);

/// The transform properties shown under a layer: translation key and path.
fn transform_props(layer: &Layer) -> Vec<(&'static str, Vec<String>)> {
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
    /// Groups of properties that are closed, by layer and name.
    closed: HashSet<(Id, &'static str)>,
    /// Masks and shapes that are open, by layer.
    pub open: HashSet<(Id, Item)>,
    pub selected: BTreeSet<Id>,
    pub keys: BTreeSet<KeyRef>,
    /// Selected property rows: layer and path.
    pub props: BTreeSet<(Id, Vec<String>)>,
    /// Selected masks and shapes, by layer.
    pub items: BTreeSet<(Id, Item)>,
    /// Selected vertices of the paths of masks and shapes, by their index.
    pub vertices: BTreeSet<(Id, Item, usize)>,
    pub search: String,
    pub snap: bool,
    /// Leave shy layers out of the list.
    pub hide_shy: bool,
    pub graph: GraphState,
    /// The row a Shift-click extends from.
    anchor: Option<Id>,
    /// A layer to scroll to on the next draw.
    reveal: Option<Id>,
    /// A mask or a shape to open the way to and to scroll to, once it is there.
    reveal_item: Option<(Id, Item)>,
    /// Bring the current time into view on the next draw.
    pub reveal_time: bool,
    /// While it plays: the frame before the current one. If that was in view, the view goes
    /// along on the next draw.
    pub follow: Option<i64>,
    drag: Option<Drag>,
    renaming: Option<Rename>,
    /// A marker whose window opens on the next draw.
    open_marker: Option<MarkerRef>,
}

impl Default for TimelineState {
    fn default() -> TimelineState {
        TimelineState {
            start: 0.0,
            px_per_frame: 0.0,
            scroll: 0.0,
            expanded: HashSet::new(),
            closed: HashSet::new(),
            open: HashSet::new(),
            selected: BTreeSet::new(),
            keys: BTreeSet::new(),
            props: BTreeSet::new(),
            items: BTreeSet::new(),
            vertices: BTreeSet::new(),
            search: String::new(),
            snap: true,
            hide_shy: false,
            graph: GraphState::default(),
            anchor: None,
            reveal: None,
            reveal_item: None,
            reveal_time: false,
            follow: None,
            drag: None,
            renaming: None,
            open_marker: None,
        }
    }
}

/// Points per frame with all `len` frames in `width` points.
fn fit(width: f32, len: i64) -> f32 {
    ((width - 2.0 * MARGIN) / len as f32).max(0.005)
}

/// The composition, and the layers and keyframes that begin before it or end after it, in
/// frames.
fn extent(comp: &Comp, len: i64) -> [f64; 2] {
    let fr = comp.settings.frame_rate;
    let all = comp.layers.values();
    let [first, last] = all.fold([0, len], |ends, l| {
        // The keys of a property are in order: its first and last one tell.
        let keys = l.props.walk().into_iter().flat_map(|(_, p)| {
            let ends = [p.keys.front(), p.keys.last()];
            ends.into_iter().flatten().map(|k| comp_time(l, k.time))
        });
        let all = keys.chain([l.in_point, l.out_point]);
        all.map(|t| fr.time_to_frame(t))
            .fold(ends, |[a, b], f| [a.min(f), b.max(f)])
    });
    [first as f64, last as f64]
}

impl TimelineState {
    /// Zoom time around the point `at` of a time area of `width` points: the frame there
    /// stays there, as long as the composition stays in view. All of it is the most that is
    /// shown.
    fn zoom(&mut self, by: f32, at: f32, width: f32, comp: &Comp, len: i64) {
        let [under, near] = [at, MARGIN].map(|x| f64::from(x / self.px_per_frame));
        let under = self.start + under;
        let least = fit(width, len);
        self.px_per_frame = (self.px_per_frame * by).clamp(least, least.max(64.0));
        self.start = under - f64::from(at / self.px_per_frame);
        let whole = self.px_per_frame <= least;
        let within = (-near..=len as f64 + near).contains(&under);
        self.hold(
            width,
            if whole || within {
                [0.0, len as f64]
            } else {
                extent(comp, len)
            },
        );
    }

    /// Keep the view from going past these frames.
    fn hold(&mut self, width: f32, [first, last]: [f64; 2]) {
        let [span, margin] = [width, MARGIN].map(|x| f64::from(x / self.px_per_frame));
        self.start = self.start.min(last + margin - span).max(first - margin);
    }
}

/// Everything the timeline needs from the application for one draw.
pub struct Ctx<'a> {
    pub project: &'a Project,
    pub comp_id: Id,
    pub comp: &'a Comp,
    /// The current frame; scrubbing moves it.
    pub frame: &'a mut i64,
    pub edits: &'a mut Vec<Edit>,
    /// The shortcuts, for menus and hints.
    pub keymap: &'a Keymap,
    /// There is something to paste.
    pub can_paste: bool,
    pub columns: &'a mut crate::settings::Columns,
    pub waves: &'a mut crate::waveforms::Waveforms,
    /// How new shapes are painted.
    pub style: crate::items::Style,
    /// An action asked for with a button.
    pub run: &'a mut Option<Action>,
    /// An effect chosen for a layer or dropped on it.
    pub apply: &'a mut Option<(effects::What, effects::Target)>,
    /// The frames that need not be drawn again.
    pub cached: &'a [crate::cache_bar::Mark],
    /// How long the layers take.
    pub times: crate::profiler::Times<'a>,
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
    /// The rows, the list and the time area.
    body: Rect,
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
    let lay = columns::layout(full.width(), cx.columns);
    let list_w = lay.width;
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
    if st.px_per_frame <= 0.0 && time.width() > 2.0 * MARGIN {
        st.px_per_frame = fit(time.width(), len);
        st.start = -f64::from(MARGIN / st.px_per_frame);
    }
    if let Some((id, item)) = st.reveal_item
        && let Some(l) = comp.layers.get(&id)
        && mish_anim::drawing::name(l, item).is_some()
    {
        st.uncover(id, l, item);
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
            st.zoom(zoom, at - time.left(), time.width(), comp, len);
        } else {
            // Over the graph the wheel moves the values, not the rows.
            if !(st.graph.on && ui.rect_contains_pointer(time)) {
                st.scroll -= scroll.y;
            }
            if scroll.x != 0.0 {
                st.start -= f64::from(scroll.x / st.px_per_frame);
                st.hold(time.width(), extent(comp, len));
            }
        }
    }
    let wanted = |r: &RowItem| match st.reveal_item {
        Some((id, item)) => r.layer == id && r.kind == RowKind::Item(item),
        None => false,
    };
    let found = rows.iter().position(wanted);
    if found.is_some() {
        st.reveal_item = None;
        st.reveal = None;
    }
    let layer = st.reveal.take();
    let layer = layer.and_then(|id| rows.iter().position(|r| r.layer == id));
    if let Some(i) = found.or(layer) {
        let top = i as f32 * ROW;
        st.scroll = st.scroll.min(top).max(top + ROW - body.height());
    }
    if std::mem::take(&mut st.reveal_time) {
        let span = f64::from(time.width() / st.px_per_frame);
        let at = *cx.frame as f64 - st.start;
        if at < 0.0 || at > span {
            st.start = *cx.frame as f64 - span * 0.5;
            st.hold(time.width(), [0.0, len as f64]);
        }
    }
    // What plays takes the view along, a page at a time, unless the view was taken elsewhere.
    if let Some(before) = st.follow.take()
        && st.drag.is_none()
    {
        let span = f64::from(time.width() / st.px_per_frame);
        let seen = |f: i64| (0.0..=span).contains(&(f as f64 - st.start));
        if seen(before) && !seen(*cx.frame) {
            st.start = *cx.frame as f64 - f64::from(MARGIN / st.px_per_frame);
            st.hold(time.width(), [0.0, len as f64]);
        }
    }
    st.scroll = st.scroll.clamp(0.0, max_scroll);
    let geo = Geo {
        body,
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
    // The properties of the layer whose rows are being drawn.
    let mut own: Option<(Id, Vec<groups::Named>)> = None;
    for (i, row) in rows.iter().enumerate().skip(first).take(count) {
        let y = body.top() + i as f32 * ROW - st.scroll;
        let r = Rect::from_min_size(pos2(full.left(), y), Vec2::new(full.width(), ROW));
        if let Some(l) = comp.layers.get(&row.layer) {
            let known = own.take().filter(|(id, _)| *id == row.layer);
            let (_, props) = own.insert(known.unwrap_or_else(|| (row.layer, all_props(l))));
            row_ui(
                &mut body_ui,
                st,
                &geo,
                &mut cx,
                row,
                l,
                r,
                &lay,
                &rows,
                props,
            );
        }
    }
    check_rename(st, &mut cx);
    drags(ui, st, &geo, &mut cx, len, &rows);
    items::effect_drop(ui, st, &geo, &mut cx, &rows);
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
    columns::divider(ui, &mut cx, list.right() + 0.5, full);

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
                Sense::CLICK,
            )
            .clicked()
    {
        st.selected.clear();
        st.clear_parts();
    }
}

/// A key's layer time moved by `delta` composition frames.
fn shift_key(l: &Layer, tau: Time, delta: i64, fr: FrameRate) -> Time {
    let f = fr.time_to_frame(comp_time(l, tau)) + delta;
    layer_time(l, fr.frame_to_time(f))
}
