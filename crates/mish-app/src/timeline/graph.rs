// SPDX-License-Identifier: GPL-3.0-only
//! The graph editor: the timeline's time area drawn as the curves of the shown
//! properties, their values or their speeds, with keys and Bezier handles to drag, a box
//! that scales the selected keys, and the easing presets.
//!
//! The time axis is the timeline's, so the ruler, the playhead and the navigator stay as
//! they are. All curves share one value axis, which fits them unless it was zoomed by
//! hand. As elsewhere in the timeline, a drag sends commands under one gesture and is a
//! single undo step.

use super::*;
use crate::widgets::Marks as _;
use egui::Pos2;
use mish_anim::eval::{segment_sides, speed_at, value_at};
use mish_core::property::{Ease, Interp, Keyframe};
use mish_core::time::FLICKS_PER_SECOND;
use mish_core::value::{Value, ValueKind};

/// Height of the tool bar under the curves.
pub(super) const BAR: f32 = 30.0;
/// Room above and below the curves.
const PAD: f32 = 18.0;
/// Half the size of the area that grabs a key or a handle.
const GRAB: f32 = 6.0;
/// Below this size, in points, a side of the selection box does not scale.
const BOX_MIN: f32 = 10.0;

/// What the graph editor remembers between frames.
#[derive(Clone, Debug)]
pub struct GraphState {
    /// The time area shows curves instead of layer bars.
    pub on: bool,
    /// The speed graph instead of the value graph.
    pub speed: bool,
    /// The value axis fits the curves in view on every draw.
    pub auto: bool,
    /// Values at the bottom and at the top of the curves.
    pub lo: f64,
    pub hi: f64,
    drag: Option<GDrag>,
}

impl Default for GraphState {
    fn default() -> GraphState {
        GraphState {
            on: false,
            speed: false,
            auto: true,
            lo: 0.0,
            hi: 1.0,
            drag: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Edge {
    Left,
    Right,
    Top,
    Bottom,
}

/// A property as it was when a drag started.
type Orig = Vec<(Id, Vec<String>, Property)>;

#[derive(Clone, Debug)]
enum GDrag {
    /// Moving the selected keys: in time, and the grabbed curve's keys in value.
    Keys {
        at: Pos2,
        last: (i64, f64),
        orig: Orig,
        sel: BTreeSet<KeyRef>,
        grabbed: (Id, Vec<String>, usize),
        gesture: Gesture,
    },
    /// Pulling a Bezier handle of one key.
    Handle {
        layer: Id,
        path: Vec<String>,
        index: usize,
        dim: usize,
        incoming: bool,
        orig: Box<Property>,
        last: Option<Box<Keyframe>>,
        gesture: Gesture,
    },
    /// Scaling the selected keys by a side of their box, around the opposite side.
    Box {
        edge: Edge,
        at: Pos2,
        anchor: f64,
        from: f64,
        last: f64,
        orig: Orig,
        sel: BTreeSet<KeyRef>,
        dims: Vec<(Id, Vec<String>, usize)>,
        gesture: Gesture,
    },
    /// Selecting the keys inside a rectangle.
    Marquee { from: Pos2, add: bool },
}

/// The ease of a value-graph handle pulled `dt` seconds and `dv` value units away from
/// its key, in a segment of `dur` seconds: influence from the time, speed from the slope.
pub fn handle_ease(dur: f64, dt: f64, dv: f64, incoming: bool) -> Ease {
    let sign = if incoming { -1.0 } else { 1.0 };
    let influence = (sign * dt / dur).clamp(Ease::MIN_INFLUENCE, 1.0);
    Ease::new(sign * dv / (influence * dur), influence)
}

/// Key `i` of `prop` with the handle on one side set to `ease` in dimension `d`. An auto
/// Bezier key keeps the speeds it had on its other handles and becomes continuous; on a
/// continuous key the opposite handle follows the speed.
pub fn with_handle(prop: &Property, i: usize, d: usize, incoming: bool, ease: Ease) -> Keyframe {
    let n = prop.keys.len();
    let dims = prop.temporal_dims().max(1);
    let mut k = prop.keys[i].clone();
    k.in_ease.resize(dims, Ease::default());
    k.out_ease.resize(dims, Ease::default());
    if k.auto_bezier {
        for dd in 0..dims {
            if i > 0 {
                k.in_ease[dd] = segment_sides(prop, i - 1, dd).1.ease;
            }
            if i + 1 < n {
                k.out_ease[dd] = segment_sides(prop, i, dd).0.ease;
            }
        }
        k.auto_bezier = false;
        k.continuous = true;
    }
    let d = d.min(dims - 1);
    if incoming {
        k.in_interp = Interp::Bezier;
        k.in_ease[d] = ease;
        if k.continuous && k.out_interp == Interp::Bezier {
            k.out_ease[d].speed = ease.speed;
        }
    } else {
        k.out_interp = Interp::Bezier;
        k.out_ease[d] = ease;
        if k.continuous && k.in_interp == Interp::Bezier {
            k.in_ease[d].speed = ease.speed;
        }
    }
    k
}

/// A step of 1, 2 or 5 times a power of ten that keeps grid lines `min_px` apart.
pub fn value_step(span: f64, height: f32, min_px: f32) -> f64 {
    let raw = (span * f64::from(min_px / height.max(1.0))).max(1e-12);
    let p = 10f64.powf(raw.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|m| m * p)
        .find(|s| *s >= raw)
        .unwrap_or(10.0 * p)
}

/// The range that shows `values` with a margin; a flat run gets room around it.
pub fn fit_range(values: impl Iterator<Item = f64>) -> Option<(f64, f64)> {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for v in values.filter(|v| v.is_finite()) {
        lo = lo.min(v);
        hi = hi.max(v);
    }
    if lo > hi {
        return None;
    }
    let span = hi - lo;
    let pad = if span > 1e-9 {
        span * 0.08
    } else {
        (lo.abs() * 0.1).max(1.0)
    };
    Some((lo - pad, hi + pad))
}

fn label(v: f64, step: f64) -> String {
    let decimals = if step >= 1.0 {
        0
    } else {
        (-step.log10()).ceil() as usize
    };
    // No "-0" on the zero line.
    let v = if v.abs() < step * 1e-6 { 0.0 } else { v };
    format!("{v:.decimals$}")
}

/// The properties whose curves show: the selected property rows, or else the animated
/// properties of the selected layers.
pub fn shown(comp: &Comp, st: &TimelineState) -> Vec<(Id, Vec<String>, &'static str)> {
    let mut out = Vec::new();
    for (id, l) in comp.layers_in_order() {
        for (key, p) in all_props(l) {
            let picked = if st.props.is_empty() {
                st.selected.contains(&id) && l.props.get(&p).is_some_and(Property::is_animated)
            } else {
                st.props.contains(&(id, p.clone()))
            };
            // A path or a gradient has no curve.
            let has_curve = |p: &Property| p.kind.dims() > 0;
            if picked && l.props.get(&p).is_some_and(has_curve) {
                out.push((id, p, key));
            }
        }
    }
    out
}

fn secs(flicks: i64) -> f64 {
    Time(flicks).as_seconds_f64()
}

fn component(v: &Value, d: usize) -> f64 {
    v.components().get(d).copied().unwrap_or(0.0)
}

fn with_component(v: &Value, d: usize, x: f64) -> Value {
    let mut c = v.components();
    if let Some(slot) = c.get_mut(d) {
        *slot = x;
    }
    Value::from_components(v.kind(), &c).unwrap_or_else(|| v.clone())
}

/// Layer seconds per composition second: a speed in layer time times this is a speed
/// per composition second.
fn rate(l: &Layer) -> f64 {
    if l.stretch.num == 0 {
        return 1.0;
    }
    f64::from(l.stretch.den) / f64::from(l.stretch.num)
}

#[derive(Clone, Copy)]
struct Plot {
    geo: Geo,
    rect: Rect,
    lo: f64,
    hi: f64,
    fps: f64,
}

impl Plot {
    fn inner(&self) -> Rect {
        self.rect.shrink2(Vec2::new(0.0, PAD))
    }

    fn y_of(&self, v: f64) -> f32 {
        let r = self.inner();
        r.bottom() - ((v - self.lo) / (self.hi - self.lo)) as f32 * r.height()
    }

    fn value_at_y(&self, y: f32) -> f64 {
        let r = self.inner();
        self.lo + f64::from((r.bottom() - y) / r.height().max(1.0)) * (self.hi - self.lo)
    }

    fn frame_of(&self, l: &Layer, tau: Time) -> f64 {
        comp_time(l, tau).as_seconds_f64() * self.fps
    }

    fn x_of(&self, l: &Layer, tau: Time) -> f32 {
        self.geo.x_of(self.frame_of(l, tau))
    }

    fn tau_at(&self, l: &Layer, x: f32) -> Time {
        let s = self.geo.frame_at(x) / self.fps;
        layer_time(l, Time((s * FLICKS_PER_SECOND as f64).round() as i64))
    }
}

/// One curve: a component of a value, or a speed.
struct Curve<'a> {
    layer: Id,
    l: &'a Layer,
    path: Vec<String>,
    prop: &'a Property,
    name: String,
    dim: usize,
    color: Color32,
}

fn curves<'a>(comp: &'a Comp, st: &TimelineState, speed: bool) -> Vec<Curve<'a>> {
    const X: Color32 = Color32::from_rgb(0xD9, 0x67, 0x5F);
    const Y: Color32 = Color32::from_rgb(0x79, 0xB8, 0x60);
    const ONE: [Color32; 5] = [
        Color32::from_rgb(0xD9, 0xA4, 0x41),
        Color32::from_rgb(0x58, 0xA6, 0xC9),
        Color32::from_rgb(0xB0, 0x7C, 0xD8),
        Color32::from_rgb(0xD2, 0x7F, 0xA8),
        Color32::from_rgb(0x7F, 0xC8, 0xB5),
    ];
    let mut out = Vec::new();
    let mut single = 0;
    for (id, path, key) in shown(comp, st) {
        let Some(l) = comp.layers.get(&id) else {
            continue;
        };
        let Some(prop) = l.props.get(&path) else {
            continue;
        };
        let n = match prop.kind {
            ValueKind::Scalar => 1,
            // The second and third components of a 2D layer: x and y.
            ValueKind::Vec2 | ValueKind::Vec3 => 2,
            _ => 0,
        };
        // A motion path has one speed, along the path.
        let n = if speed && prop.spatial { n.min(1) } else { n };
        for d in 0..n {
            let (name, color) = if n == 1 {
                single += 1;
                (tr(key).to_owned(), ONE[(single - 1) % ONE.len()])
            } else {
                let axis = if key == "prop-audio-levels" {
                    [tr("audio-left"), tr("audio-right")][d]
                } else {
                    ["X", "Y"][d]
                };
                (format!("{} {axis}", tr(key)), [X, Y][d])
            };
            out.push(Curve {
                layer: id,
                l,
                path: path.clone(),
                prop,
                name,
                dim: d,
                color,
            });
        }
    }
    out
}

impl Curve<'_> {
    /// The curve's height at layer time `tau`: a component of the value, or a speed per
    /// composition second. On a key, `after` picks the side that leaves it.
    fn at(&self, tau: Time, speed: bool, after: bool) -> f64 {
        if speed {
            let s = speed_at(self.prop, tau, self.dim, after) * rate(self.l);
            return if self.prop.spatial { s.abs() } else { s };
        }
        let keys = &self.prop.keys;
        // Arriving at a key after a hold, the value is still the held one.
        if !after
            && let Some(i) = keys.iter().position(|k| k.time == tau)
            && i > 0
            && keys[i - 1].out_interp == Interp::Hold
        {
            return component(&keys[i - 1].value, self.dim);
        }
        component(&value_at(self.prop, tau), self.dim)
    }

    fn key_ref(&self, i: usize) -> KeyRef {
        KeyRef {
            layer: self.layer,
            path: self.path.clone(),
            time: self.prop.keys[i].time,
        }
    }

    /// Where key `i` sits.
    fn key_point(&self, plot: &Plot, i: usize, speed: bool) -> Pos2 {
        let k = &self.prop.keys[i];
        let after = i + 1 < self.prop.keys.len();
        pos2(
            plot.x_of(self.l, k.time),
            plot.y_of(self.at(k.time, speed, after)),
        )
    }

    /// The end of key `i`'s Bezier handle on one side, if that side is Bezier.
    fn handle(&self, plot: &Plot, i: usize, incoming: bool, speed: bool) -> Option<Pos2> {
        let keys = &self.prop.keys;
        let k = &keys[i];
        // Handles of a motion path are its speed; a reversed layer has none to pull.
        if k.roving || rate(self.l) <= 0.0 || (!speed && self.prop.spatial) {
            return None;
        }
        let (seg, side) = if incoming {
            if i == 0 || k.in_interp != Interp::Bezier {
                return None;
            }
            (i - 1, segment_sides(self.prop, i - 1, self.dim).1)
        } else {
            if i + 1 >= keys.len() || k.out_interp != Interp::Bezier {
                return None;
            }
            (i, segment_sides(self.prop, i, self.dim).0)
        };
        let dur = secs(keys[seg + 1].time.0 - keys[seg].time.0);
        let reach = side.ease.clamped_influence() * dur;
        let sign = if incoming { -1.0 } else { 1.0 };
        let tau = Time(k.time.0 + (sign * reach * FLICKS_PER_SECOND as f64).round() as i64);
        let y = if speed {
            let s = side.ease.speed * rate(self.l);
            if self.prop.spatial { s.abs() } else { s }
        } else {
            component(&k.value, self.dim) + sign * side.ease.speed * reach
        };
        Some(pos2(plot.x_of(self.l, tau), plot.y_of(y)))
    }

    /// Points across the visible part of the curve as (x, height), with both sides of
    /// every key, so that a hold or a jump in speed draws as a step.
    fn samples(&self, plot: &Plot, speed: bool) -> Vec<(f32, f64)> {
        let keys = &self.prop.keys;
        let (left, right) = (plot.rect.left(), plot.rect.right());
        let n = keys.len();
        if n == 0 {
            let v = if speed {
                0.0
            } else {
                component(&self.prop.value, self.dim)
            };
            return vec![(left, v), (right, v)];
        }
        let pt = |tau: Time, after: bool| (plot.x_of(self.l, tau), self.at(tau, speed, after));
        let mut out = Vec::new();
        let first = pt(keys[0].time, false);
        out.push((left.min(first.0), first.1));
        out.push(first);
        for i in 0..n - 1 {
            let (t0, t1) = (keys[i].time, keys[i + 1].time);
            let (a, b) = (pt(t0, true), pt(t1, false));
            out.push(a);
            let w = b.0 - a.0;
            if w > 0.0 && b.0 >= left && a.0 <= right {
                let ua = ((left - a.0) / w).clamp(0.0, 1.0);
                let ub = ((right - a.0) / w).clamp(0.0, 1.0);
                let m = ((ub - ua) * w / 3.0).ceil().clamp(1.0, 800.0) as usize;
                for j in 0..=m {
                    let u = f64::from(ua + (ub - ua) * j as f32 / m as f32);
                    if u <= 0.0 || u >= 1.0 {
                        continue;
                    }
                    let tau = Time(t0.0 + ((t1.0 - t0.0) as f64 * u).round() as i64);
                    out.push(pt(tau, true));
                }
            }
            out.push(b);
        }
        let last = pt(keys[n - 1].time, true);
        out.push(last);
        out.push((right.max(last.0), last.1));
        out
    }
}

/// Draw the graph editor in `area`, the timeline's time area under the ruler.
pub(super) fn show(ui: &mut Ui, st: &mut TimelineState, geo: &Geo, cx: &mut Ctx<'_>, area: Rect) {
    let p = widgets::palette(ui);
    let comp = cx.comp;
    let fr = cx.fr();
    let speed = st.graph.speed;
    let rect = Rect::from_min_max(area.min, pos2(area.right(), area.bottom() - BAR));
    let bar = Rect::from_min_max(pos2(area.left(), rect.bottom()), area.max);
    let curves = curves(comp, st, speed);
    let mut plot = Plot {
        geo: *geo,
        rect,
        lo: st.graph.lo,
        hi: st.graph.hi,
        fps: fr.as_f64(),
    };

    // The wheel pans the values, with Alt it zooms them at the pointer; the time axis
    // is the timeline's.
    if ui.rect_contains_pointer(rect) {
        let (scroll, alt, pointer) = ui.input(|i| {
            (
                i.smooth_scroll_delta.y,
                i.modifiers.alt,
                i.pointer.hover_pos(),
            )
        });
        if scroll.abs() > 0.0 {
            let (lo, hi) = (plot.lo, plot.hi);
            if alt {
                let at = pointer.map_or((lo + hi) * 0.5, |q| plot.value_at_y(q.y));
                let k = (-f64::from(scroll) * 0.004).exp();
                st.graph.lo = at - (at - lo) * k;
                st.graph.hi = at + (hi - at) * k;
            } else {
                let dv = f64::from(scroll / plot.inner().height().max(1.0)) * (hi - lo);
                st.graph.lo = lo + dv;
                st.graph.hi = hi + dv;
            }
            st.graph.auto = false;
        }
    }
    let samples: Vec<Vec<(f32, f64)>> = curves.iter().map(|c| c.samples(&plot, speed)).collect();
    // Fit the values in view, but not under a drag, where the curves would slide away
    // from the pointer.
    if st.graph.auto && st.graph.drag.is_none() {
        let (l, r) = (rect.left() - 1.0, rect.right() + 1.0);
        let vals = samples
            .iter()
            .flatten()
            .filter(|(x, _)| (l..=r).contains(x))
            .map(|(_, v)| *v);
        if let Some((lo, hi)) = fit_range(vals) {
            st.graph.lo = lo;
            st.graph.hi = hi;
        }
    }
    if !(st.graph.hi - st.graph.lo).is_finite() || st.graph.hi - st.graph.lo < 1e-9 {
        st.graph.hi = st.graph.lo + 1.0;
    }
    plot.lo = st.graph.lo;
    plot.hi = st.graph.hi;

    grid(ui, &plot, cx);
    if curves.is_empty() {
        widgets::note_in(ui, rect.shrink2(Vec2::new(28.0, 0.0)), tr("graph-empty"));
    }

    // Under everything: a drag selects keys in a rectangle, a click clears them.
    let bg = ui.interact(
        rect,
        egui::Id::unique(("gr-bg", cx.comp_id)),
        Sense::CLICK | Sense::DRAG,
    );
    let m = ui.input(|i| i.modifiers);
    if bg.clicked() && !(m.shift || m.command) {
        st.keys.clear();
    }
    if bg.drag_started()
        && st.graph.drag.is_none()
        && let Some(q) = ui.input(|i| i.pointer.press_origin())
    {
        st.graph.drag = Some(GDrag::Marquee {
            from: q,
            add: m.shift || m.command,
        });
    }

    // The curves.
    let painter = ui.painter().with_clip_rect(rect);
    for (c, pts) in curves.iter().zip(&samples) {
        let line: Vec<Pos2> = pts.iter().map(|(x, v)| pos2(*x, plot.y_of(*v))).collect();
        painter.add(egui::Shape::line(
            line,
            Stroke::new(1.5, p.line_colour(c.color)),
        ));
    }
    if !speed {
        selection_box(ui, st, &plot, cx, &curves);
    }
    keys(ui, st, &plot, cx, &curves, speed);
    drags(ui, st, &plot, cx, &curves, speed);
    toolbar(ui, st, cx, bar, &curves, &plot);
}

/// Value lines with their labels, and a line at each labelled frame of the ruler.
fn grid(ui: &Ui, plot: &Plot, cx: &Ctx<'_>) {
    let p = widgets::palette(ui);
    let rect = plot.rect;
    let painter = ui.painter().with_clip_rect(rect);
    let step = tick_step(
        plot.geo.ppf,
        cx.fr().as_f64().round() as i64,
        label_room(ui),
    );
    let mut f = (plot.geo.frame_at(rect.left()) / step as f64).floor() as i64 * step;
    while (f as f64) <= plot.geo.frame_at(rect.right()) {
        let x = plot.geo.x_of(f as f64);
        painter.line_segment(
            [pos2(x, rect.top()), pos2(x, rect.bottom())],
            Stroke::new(1.0, p.line.gamma_multiply(0.45)),
        );
        f += step;
    }
    let step = value_step(plot.hi - plot.lo, plot.inner().height(), 36.0);
    let mut v = (plot.lo / step).ceil() * step;
    for _ in 0..200 {
        if v > plot.hi {
            break;
        }
        let y = plot.y_of(v);
        painter.line_segment(
            [pos2(rect.left(), y), pos2(rect.right(), y)],
            Stroke::new(1.0, p.line.gamma_multiply(0.7)),
        );
        painter.text(
            pos2(rect.left() + 4.0, y - 1.0),
            Align2::LEFT_BOTTOM,
            label(v, step),
            FontId::monospace(10.0),
            p.text_faint,
        );
        v += step;
    }
}

/// The box around the selected keys, whose sides scale them in time and value.
fn selection_box(
    ui: &mut Ui,
    st: &mut TimelineState,
    plot: &Plot,
    cx: &mut Ctx<'_>,
    curves: &[Curve<'_>],
) {
    let p = widgets::palette(ui);
    let mut pts = Vec::new();
    let (mut f0, mut f1) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut v0, mut v1) = (f64::INFINITY, f64::NEG_INFINITY);
    let mut dims = Vec::new();
    for c in curves {
        dims.push((c.layer, c.path.clone(), c.dim));
        for (i, k) in c.prop.keys.iter().enumerate() {
            if !st.keys.contains(&c.key_ref(i)) {
                continue;
            }
            pts.push(c.key_point(plot, i, false));
            let f = plot.frame_of(c.l, k.time);
            let v = component(&k.value, c.dim);
            (f0, f1) = (f0.min(f), f1.max(f));
            (v0, v1) = (v0.min(v), v1.max(v));
        }
    }
    if pts.len() < 2 {
        return;
    }
    let b = Rect::from_points(&pts);
    if b.width() < BOX_MIN && b.height() < BOX_MIN {
        return;
    }
    let shown = b.expand(5.0);
    let painter = ui.painter().with_clip_rect(plot.rect);
    painter.rect_stroke(
        shown,
        CornerRadius::ZERO,
        Stroke::new(1.0, p.text_dim),
        egui::StrokeKind::Middle,
    );
    let mut sides = Vec::new();
    if b.width() >= BOX_MIN {
        sides.push((Edge::Left, shown.left_center(), f1, f0));
        sides.push((Edge::Right, shown.right_center(), f0, f1));
    }
    if b.height() >= BOX_MIN {
        sides.push((Edge::Top, shown.center_top(), v0, v1));
        sides.push((Edge::Bottom, shown.center_bottom(), v1, v0));
    }
    for (edge, mid, anchor, from) in sides {
        let horizontal = matches!(edge, Edge::Left | Edge::Right);
        let strip = if horizontal {
            Rect::from_center_size(mid, Vec2::new(8.0, shown.height()))
        } else {
            Rect::from_center_size(mid, Vec2::new(shown.width(), 8.0))
        };
        painter.rect_filled(
            Rect::from_center_size(mid, Vec2::splat(6.0)),
            CornerRadius::ZERO,
            p.text_dim,
        );
        let resp = ui
            .interact(
                strip,
                egui::Id::unique(("gr-box", cx.comp_id, edge as u8)),
                Sense::DRAG,
            )
            .on_hover_cursor(if horizontal {
                egui::CursorIcon::ResizeHorizontal
            } else {
                egui::CursorIcon::ResizeVertical
            });
        if resp.drag_started()
            && st.graph.drag.is_none()
            && let Some(q) = ui.input(|i| i.pointer.press_origin())
        {
            let sel = st.keys.clone();
            st.graph.drag = Some(GDrag::Box {
                edge,
                at: q,
                anchor,
                from,
                last: 1.0,
                orig: super::keyboard::with_selected_keys(cx.comp, &sel),
                sel,
                dims: dims.clone(),
                gesture: Gesture::fresh(),
            });
        }
    }
}

/// Keys and the handles of the selected ones: drawn, and grabbed.
fn keys(
    ui: &mut Ui,
    st: &mut TimelineState,
    plot: &Plot,
    cx: &mut Ctx<'_>,
    curves: &[Curve<'_>],
    speed: bool,
) {
    let p = widgets::palette(ui);
    let fr = cx.fr();
    let rect = plot.rect;
    let painter = ui.painter().with_clip_rect(rect);
    let m = ui.input(|i| i.modifiers);
    for c in curves {
        for i in 0..c.prop.keys.len() {
            let at = c.key_point(plot, i, speed);
            if !rect.expand(GRAB).contains(at) {
                continue;
            }
            let r = c.key_ref(i);
            let on = st.keys.contains(&r);
            let square = Rect::from_center_size(at, Vec2::splat(7.0));
            if on {
                painter.rect_filled(square, CornerRadius::ZERO, p.accent);
            } else {
                painter.rect_filled(square, CornerRadius::ZERO, p.base);
                painter.rect_stroke(
                    square,
                    CornerRadius::ZERO,
                    Stroke::new(1.5, p.line_colour(c.color)),
                    egui::StrokeKind::Inside,
                );
            }
            let frame_no = fr.time_to_frame(comp_time(c.l, r.time));
            let id = (cx.comp_id, c.layer, c.path.join("/"), c.dim, r.time.0);
            let resp = ui.interact(
                Rect::from_center_size(at, Vec2::splat(2.0 * GRAB)).intersect(rect),
                egui::Id::unique(("gr-key", id.clone())),
                Sense::click_and_drag(),
            );
            resp.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::Role::ListItem,
                    true,
                    on,
                    crate::i18n::trf(
                        "a11y-keyframe",
                        &[("name", c.name.clone().into()), ("frame", frame_no.into())],
                    ),
                )
            });
            resp.context_menu(|ui| {
                if !st.keys.contains(&r) {
                    st.keys.clear();
                    st.keys.insert(r.clone());
                }
                super::easing::key_menu(ui, st, cx);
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
                *cx.frame = frame_no;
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
                let sel = st.keys.clone();
                st.graph.drag = Some(GDrag::Keys {
                    at: q,
                    last: (0, 0.0),
                    orig: super::keyboard::with_selected_keys(cx.comp, &sel),
                    sel,
                    grabbed: (c.layer, c.path.clone(), c.dim),
                    gesture: Gesture::fresh(),
                });
            }
            if !on {
                continue;
            }
            for incoming in [true, false] {
                let Some(h) = c.handle(plot, i, incoming, speed) else {
                    continue;
                };
                // In the speed graph a handle is level: its height is the speed.
                let root = if speed { pos2(at.x, h.y) } else { at };
                painter.line_segment([root, h], Stroke::new(1.0, p.text_dim));
                painter.circle_filled(h, 3.5, p.accent);
                let resp = ui.interact(
                    Rect::from_center_size(h, Vec2::splat(2.0 * GRAB)).intersect(rect),
                    egui::Id::unique(("gr-handle", id.clone(), incoming)),
                    Sense::DRAG,
                );
                let a11y = if incoming {
                    "a11y-handle-in"
                } else {
                    "a11y-handle-out"
                };
                resp.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Button,
                        true,
                        crate::i18n::trf(
                            a11y,
                            &[("name", c.name.clone().into()), ("frame", frame_no.into())],
                        ),
                    )
                });
                if resp.drag_started() && !c.l.switches.lock {
                    st.graph.drag = Some(GDrag::Handle {
                        layer: c.layer,
                        path: c.path.clone(),
                        index: i,
                        dim: c.dim,
                        incoming,
                        orig: Box::new(c.prop.clone()),
                        last: None,
                        gesture: Gesture::fresh(),
                    });
                }
            }
        }
    }
}

/// Continue the drag in progress, and end it when the button is up.
fn drags(
    ui: &mut Ui,
    st: &mut TimelineState,
    plot: &Plot,
    cx: &mut Ctx<'_>,
    curves: &[Curve<'_>],
    speed: bool,
) {
    let Some(mut drag) = st.graph.drag.take() else {
        return;
    };
    let p = widgets::palette(ui);
    let (down, pointer, shift) = ui.input(|i| {
        (
            i.pointer.primary_down(),
            i.pointer.interact_pos(),
            i.modifiers.shift,
        )
    });
    let Some(q) = pointer else {
        st.graph.drag = Some(drag);
        return;
    };
    let comp = cx.comp;
    let fr = cx.fr();
    if !down {
        if let GDrag::Marquee { from, add } = drag {
            let area = Rect::from_two_pos(from, q);
            if !add {
                st.keys.clear();
            }
            for c in curves {
                for i in 0..c.prop.keys.len() {
                    if area.contains(c.key_point(plot, i, speed)) {
                        st.keys.insert(c.key_ref(i));
                    }
                }
            }
        }
        return;
    }
    match &mut drag {
        GDrag::Marquee { from, .. } => {
            let area = Rect::from_two_pos(*from, q);
            let painter = ui.painter().with_clip_rect(plot.rect);
            painter.rect_filled(area, CornerRadius::ZERO, p.selected.gamma_multiply(0.35));
            painter.rect_stroke(
                area,
                CornerRadius::ZERO,
                Stroke::new(1.0, p.text_dim),
                egui::StrokeKind::Inside,
            );
        }
        GDrag::Keys {
            at,
            last,
            orig,
            sel,
            grabbed,
            gesture,
        } => {
            let (mut dx, mut dy) = (q.x - at.x, q.y - at.y);
            // Shift keeps the move to one direction.
            if shift {
                if dx.abs() > dy.abs() {
                    dy = 0.0;
                } else {
                    dx = 0.0;
                }
            }
            let df = f64::from(dx / plot.geo.ppf).round() as i64;
            let df = super::keyboard::within(comp, orig, sel, df);
            let dv = if speed {
                0.0
            } else {
                plot.value_at_y(at.y + dy) - plot.value_at_y(at.y)
            };
            if (df, dv) != *last {
                *last = (df, dv);
                let mut commands = Vec::new();
                for (layer, path, prop) in orig.iter() {
                    let Some(l) = comp.layers.get(layer) else {
                        continue;
                    };
                    let picked = |t: Time| {
                        sel.iter()
                            .any(|r| r.layer == *layer && &r.path == path && r.time == t)
                    };
                    let mut next = prop.clone();
                    mish_core::vector::retain(&mut next.keys, |k| !picked(k.time));
                    for k in prop.keys.iter().filter(|k| picked(k.time)) {
                        let mut k = k.clone();
                        k.time = shift_key(l, k.time, df, fr);
                        if *layer == grabbed.0 && *path == grabbed.1 && dv != 0.0 {
                            let v = component(&k.value, grabbed.2) + dv;
                            k.value = with_component(&k.value, grabbed.2, v);
                        }
                        next.set_key(k);
                    }
                    commands.push(Command::SetProperty {
                        at: cx.at(*layer),
                        path: path.clone(),
                        prop: next,
                    });
                }
                if !commands.is_empty() {
                    cx.edits.push((
                        Command::Batch {
                            label: "cmd-move-keyframes".into(),
                            commands,
                        },
                        Some(*gesture),
                    ));
                }
                st.keys = sel
                    .iter()
                    .map(|r| match comp.layers.get(&r.layer) {
                        // Those of a locked layer stayed where they were.
                        Some(l) if !l.switches.lock => KeyRef {
                            time: shift_key(l, r.time, df, fr),
                            ..r.clone()
                        },
                        _ => r.clone(),
                    })
                    .collect();
            }
        }
        GDrag::Handle {
            layer,
            path,
            index,
            dim,
            incoming,
            orig,
            last,
            gesture,
        } => {
            let (Some(l), Some(k)) = (comp.layers.get(layer), orig.keys.get(*index)) else {
                return;
            };
            let (a, b) = if *incoming {
                (*index - 1, *index)
            } else {
                (*index, *index + 1)
            };
            let dur = secs(orig.keys[b].time.0 - orig.keys[a].time.0);
            let dt = secs(plot.tau_at(l, q.x).0 - k.time.0);
            let ease = if speed {
                let sign = if *incoming { -1.0 } else { 1.0 };
                let influence = (sign * dt / dur).clamp(Ease::MIN_INFLUENCE, 1.0);
                Ease::new(plot.value_at_y(q.y) / rate(l), influence)
            } else {
                let dv = plot.value_at_y(q.y) - component(&k.value, *dim);
                handle_ease(dur, dt, dv, *incoming)
            };
            let key = with_handle(orig, *index, *dim, *incoming, ease);
            if last.as_deref() != Some(&key) {
                *last = Some(Box::new(key.clone()));
                cx.edits.push((
                    Command::SetKey {
                        at: cx.at(*layer),
                        path: path.clone(),
                        key,
                    },
                    Some(*gesture),
                ));
            }
        }
        GDrag::Box {
            edge,
            at,
            anchor,
            from,
            last,
            orig,
            sel,
            dims,
            gesture,
        } => {
            let horizontal = matches!(edge, Edge::Left | Edge::Right);
            let extent = if horizontal {
                // Not out of the composition.
                let last = (comp.settings.duration_frames() - 1).max(0) as f64;
                let to = *from + f64::from((q.x - at.x) / plot.geo.ppf);
                to.clamp(from.min(0.0), from.max(last))
            } else {
                *from + plot.value_at_y(q.y) - plot.value_at_y(at.y)
            };
            let k = (extent - *anchor) / (*from - *anchor);
            if k.is_finite() && (!horizontal || k > 0.0) && (k - *last).abs() > 1e-9 {
                let scaled = if horizontal {
                    scale_times(comp, plot, orig, sel, *anchor, k)
                } else {
                    Some(scale_values(orig, sel, dims, *anchor, k))
                };
                if let Some((props, keys)) = scaled {
                    *last = k;
                    let commands = props
                        .into_iter()
                        .map(|(layer, path, prop)| Command::SetProperty {
                            at: cx.at(layer),
                            path,
                            prop,
                        })
                        .collect();
                    cx.edits.push((
                        Command::Batch {
                            label: "cmd-scale-keyframes".into(),
                            commands,
                        },
                        Some(*gesture),
                    ));
                    st.keys = keys;
                }
            }
        }
    }
    st.graph.drag = Some(drag);
}

/// The selected keys' times scaled by `k` around frame `anchor`, landing on frames; none
/// when two keys of a property would land on one frame.
fn scale_times(
    comp: &Comp,
    plot: &Plot,
    orig: &Orig,
    sel: &BTreeSet<KeyRef>,
    anchor: f64,
    k: f64,
) -> Option<(Orig, BTreeSet<KeyRef>)> {
    let fr = comp.settings.frame_rate;
    let mut props = Vec::new();
    let mut keys = BTreeSet::new();
    for (layer, path, prop) in orig {
        let l = comp.layers.get(layer)?;
        let picked = |t: Time| {
            sel.iter()
                .any(|r| r.layer == *layer && &r.path == path && r.time == t)
        };
        let mut next = prop.clone();
        mish_core::vector::retain(&mut next.keys, |key| !picked(key.time));
        let fixed: HashSet<Time> = next.keys.iter().map(|key| key.time).collect();
        let mut landed = HashSet::new();
        for key in prop.keys.iter().filter(|key| picked(key.time)) {
            let f = plot.frame_of(l, key.time);
            let to = (anchor + (f - anchor) * k).round() as i64;
            let tau = layer_time(l, fr.frame_to_time(to));
            if fixed.contains(&tau) || !landed.insert(tau) {
                return None;
            }
            let mut key = key.clone();
            key.time = tau;
            next.set_key(key);
            keys.insert(KeyRef {
                layer: *layer,
                path: path.clone(),
                time: tau,
            });
        }
        props.push((*layer, path.clone(), next));
    }
    // Selected keys of properties not in the snapshot stay as they are.
    for r in sel {
        if !orig.iter().any(|(a, b, _)| *a == r.layer && *b == r.path) {
            keys.insert(r.clone());
        }
    }
    Some((props, keys))
}

/// The selected keys' values on the shown curves scaled by `k` around `anchor`.
fn scale_values(
    orig: &Orig,
    sel: &BTreeSet<KeyRef>,
    dims: &[(Id, Vec<String>, usize)],
    anchor: f64,
    k: f64,
) -> (Orig, BTreeSet<KeyRef>) {
    let mut props = Vec::new();
    for (layer, path, prop) in orig {
        let mut next = prop.clone();
        for key in next.keys.iter_mut() {
            let r = KeyRef {
                layer: *layer,
                path: path.clone(),
                time: key.time,
            };
            if !sel.contains(&r) {
                continue;
            }
            for (_, _, d) in dims.iter().filter(|(a, b, _)| a == layer && b == path) {
                let v = component(&key.value, *d);
                key.value = with_component(&key.value, *d, anchor + (v - anchor) * k);
            }
        }
        props.push((*layer, path.clone(), next));
    }
    (props, sel.clone())
}

/// The presets of the tool bar and of a key's menu.
pub(super) const PRESETS: [(Interpolation, &str); 7] = [
    (Interpolation::Linear, "action-key-linear"),
    (Interpolation::Auto, "action-key-auto"),
    (Interpolation::Ease, "action-key-ease"),
    (Interpolation::EaseStrong, "action-key-ease-strong"),
    (Interpolation::EaseIn, "action-key-ease-in"),
    (Interpolation::EaseOut, "action-key-ease-out"),
    (Interpolation::Hold, "action-key-hold"),
];

/// The shape of each preset's curve, for the tool bar.
const PRESET_ICONS: [Icon; 7] = [
    Icon::KeyLinear,
    Icon::KeyAuto,
    Icon::KeyEase,
    Icon::KeyEaseStrong,
    Icon::KeyEaseIn,
    Icon::KeyEaseOut,
    Icon::KeyHold,
];

/// Fit the selected keys, or every key of the shown curves, in time; the values follow.
fn fit(st: &mut TimelineState, curves: &[Curve<'_>], plot: &Plot) {
    let any = curves
        .iter()
        .any(|c| (0..c.prop.keys.len()).any(|i| st.keys.contains(&c.key_ref(i))));
    let mut frames = Vec::new();
    for c in curves {
        for (i, k) in c.prop.keys.iter().enumerate() {
            if !any || st.keys.contains(&c.key_ref(i)) {
                frames.push(plot.frame_of(c.l, k.time));
            }
        }
    }
    let (Some(a), Some(b)) = (
        frames.iter().copied().reduce(f64::min),
        frames.iter().copied().reduce(f64::max),
    ) else {
        return;
    };
    let (a, b) = if b - a < 10.0 {
        let mid = (a + b) * 0.5;
        (mid - 5.0, mid + 5.0)
    } else {
        (a, b)
    };
    let margin = 48.0;
    let width = (plot.rect.width() - 2.0 * margin).max(10.0);
    st.px_per_frame = (width / (b - a) as f32).clamp(0.005, 64.0);
    st.start = a - f64::from(margin / st.px_per_frame);
    st.graph.auto = true;
}

fn toolbar(
    ui: &mut Ui,
    st: &mut TimelineState,
    cx: &mut Ctx<'_>,
    bar: Rect,
    curves: &[Curve<'_>],
    plot: &Plot,
) {
    let p = widgets::palette(ui);
    ui.painter().rect_filled(bar, CornerRadius::ZERO, p.panel);
    ui.painter()
        .line_segment([bar.left_top(), bar.right_top()], Stroke::new(1.0, p.line));
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(bar.shrink2(Vec2::new(8.0, 3.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    child.set_clip_rect(bar);
    child.spacing_mut().item_spacing.x = 4.0;
    // Next to a wide list there is less room than the tools need.
    child.style_mut().always_scroll_the_only_direction = true;
    // The bar is thin, and always there: nothing else says that there are more.
    let bar = &mut child.spacing_mut().scroll;
    (bar.bar_width, bar.floating_width) = (3.0, 3.0);
    bar.bar_outer_margin = 0.0;
    bar.dormant_handle_opacity = bar.active_handle_opacity;
    egui::ScrollArea::horizontal()
        .id_salt("graph_tools")
        .auto_shrink([false, false])
        .show(&mut child, |ui| {
            ui.horizontal_centered(|ui| tools(ui, st, cx, curves, plot));
        });
}

fn tools(ui: &mut Ui, st: &mut TimelineState, cx: &mut Ctx<'_>, curves: &[Curve<'_>], plot: &Plot) {
    for (speed, key) in [(false, "graph-value"), (true, "graph-speed")] {
        if ui
            .selectable_label(st.graph.speed == speed, tr(key))
            .clicked()
        {
            st.graph.speed = speed;
            st.graph.auto = true;
        }
    }
    ui.separator();
    if ui
        .button(tr("graph-fit"))
        .on_hover_text(tr("graph-fit-tip"))
        .clicked()
    {
        fit(st, curves, plot);
    }
    let mut auto = st.graph.auto;
    if ui
        .check(&mut auto, tr("graph-auto-height"))
        .on_hover_text(tr("graph-auto-height-tip"))
        .changed()
    {
        st.graph.auto = auto;
    }
    ui.separator();
    let enabled = !st.keys.is_empty();
    for ((how, key), icon) in PRESETS.into_iter().zip(PRESET_ICONS) {
        let name = tr(key);
        if widgets::icon_button_with(ui, icon, name, enabled, |ui| {
            ui.label(name);
        })
        .clicked()
            && let Some(cmd) = interpolation_command(cx.comp_id, cx.comp, &st.keys, how)
        {
            cx.edits.push((cmd, None));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_handle_gives_back_the_ease_it_was_drawn_from() {
        // An outgoing handle a quarter into a 2 s segment, rising 10 units: speed 20/s.
        let e = handle_ease(2.0, 0.5, 10.0, false);
        assert!((e.influence - 0.25).abs() < 1e-12);
        assert!((e.speed - 20.0).abs() < 1e-12);
        // The incoming one sits before its key and below it for a rising curve.
        let e = handle_ease(2.0, -1.0, -10.0, true);
        assert!((e.influence - 0.5).abs() < 1e-12);
        assert!((e.speed - 10.0).abs() < 1e-12);
        // Pulled past the neighbour or onto the key, influence stays in range.
        assert_eq!(handle_ease(2.0, 5.0, 0.0, false).influence, 1.0);
        assert_eq!(
            handle_ease(2.0, -1.0, 0.0, false).influence,
            Ease::MIN_INFLUENCE
        );
    }

    #[test]
    fn steps_and_ranges_read_well() {
        assert_eq!(value_step(100.0, 400.0, 36.0), 10.0);
        assert_eq!(value_step(1000.0, 400.0, 36.0), 100.0);
        assert_eq!(value_step(3.0, 300.0, 36.0), 0.5);
        assert_eq!(label(0.5, 0.5), "0.5");
        assert_eq!(label(-1e-17, 0.1), "0.0");
        let (lo, hi) = fit_range([0.0, 100.0].into_iter()).expect("range");
        assert!(lo < 0.0 && hi > 100.0);
        let (lo, hi) = fit_range([5.0, 5.0].into_iter()).expect("range");
        assert!(lo < 5.0 && hi > 5.0);
        assert!(fit_range(std::iter::empty()).is_none());
    }

    #[test]
    fn pulling_an_auto_key_keeps_its_other_side() {
        use mish_core::property::Keyframe;
        let mut p = Property::new(Value::Scalar(0.0));
        let s = FLICKS_PER_SECOND;
        for (t, v) in [(0, 0.0), (s, 50.0), (2 * s, 0.0)] {
            let mut k = Keyframe::linear(Time(t), Value::Scalar(v), 1).with_interp(Interp::Bezier);
            k.auto_bezier = true;
            p.set_key(k);
        }
        let before = segment_sides(&p, 1, 0).0.ease;
        let k = with_handle(&p, 1, 0, true, Ease::new(30.0, 0.5));
        assert!(!k.auto_bezier && k.continuous);
        assert_eq!(k.in_ease[0], Ease::new(30.0, 0.5));
        // Continuous: the outgoing speed follows, its influence is what auto gave.
        assert_eq!(k.out_ease[0].speed, 30.0);
        assert_eq!(k.out_ease[0].influence, before.influence);
    }
}
