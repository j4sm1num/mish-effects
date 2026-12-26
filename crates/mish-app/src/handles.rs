// SPDX-License-Identifier: GPL-3.0-only
//! The selected layers in the viewer: their box with handles that scale them, the
//! corners' outside that turns them, the anchor point, and the motion path of an animated
//! position with its keys and tangents. A click on the image selects the layer under the
//! pointer; a drag on a selected layer moves it.
//!
//! Every change goes out as commands under one gesture per drag, so a drag is one undo
//! step, and an animated property gets a key at the current time, as in the panels.

use crate::drawing::{self, Drawing, Tool};
use crate::properties::set_command;
use crate::text_panel::resized;
use crate::theme::{LEMON, ON_IMAGE};
use crate::timeline::{Edit, KeyRef, TimelineState};
use egui::{CornerRadius, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2};
use mish_anim::eval::{scalar_at, vec3_at};
use mish_anim::time::{is_active, layer_time};
use mish_anim::transform::{transform_at, world_matrix};
use mish_core::command::{Command, LayerRef};
use mish_core::history::Gesture;
use mish_core::layer::{LayerKind, props};
use mish_core::project::{Comp, ItemKind};
use mish_core::property::{Keyframe, path};
use mish_core::value::Value;
use mish_core::{Id, Layer, Project, Time};

/// Half the size of a handle's grab area, in points.
const GRAB: f32 = 6.0;
/// How far outside a corner turning starts and ends, in points.
const TURN: f32 = 18.0;

/// A 2D affine map: x' = a·x + b·y + c, y' = d·x + e·y + f.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine2 {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

impl Affine2 {
    pub const IDENTITY: Affine2 = Affine2 {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 0.0,
        e: 1.0,
        f: 0.0,
    };

    /// The x and y part of a layer matrix (2D layers have no depth to lose).
    pub fn of(m: &mish_anim::Mat4) -> Affine2 {
        Affine2 {
            a: m[0][0],
            b: m[0][1],
            c: m[0][3],
            d: m[1][0],
            e: m[1][1],
            f: m[1][3],
        }
    }

    pub fn apply(&self, p: [f64; 2]) -> [f64; 2] {
        [
            self.a * p[0] + self.b * p[1] + self.c,
            self.d * p[0] + self.e * p[1] + self.f,
        ]
    }

    /// A direction mapped without the translation.
    pub fn linear(&self, v: [f64; 2]) -> [f64; 2] {
        [self.a * v[0] + self.b * v[1], self.d * v[0] + self.e * v[1]]
    }

    pub fn inverse(&self) -> Option<Affine2> {
        let det = self.a * self.e - self.b * self.d;
        if det.abs() < 1e-12 || !det.is_finite() {
            return None;
        }
        let (a, b, d, e) = (self.e / det, -self.b / det, -self.d / det, self.a / det);
        Some(Affine2 {
            a,
            b,
            c: -(a * self.c + b * self.f),
            d,
            e,
            f: -(d * self.c + e * self.f),
        })
    }
}

/// The layer's source rectangle in layer pixels: left, top, right, bottom. None for
/// layers that draw nothing (cameras, lights) or whose size is not known yet.
pub fn source_rect(project: &Project, comp: &Comp, l: &Layer, tau: Time) -> Option<[f64; 4]> {
    let wide = |w: u32| f64::from(w) * mish_anim::nesting::stretch_in(project, l, &comp.settings);
    match &l.kind {
        LayerKind::Solid { width, height, .. } => {
            Some([0.0, 0.0, f64::from(*width), f64::from(*height)])
        }
        LayerKind::Footage { item } => match &project.items.get(item)?.kind {
            ItemKind::Footage(f) => f
                .meta
                .as_ref()
                .filter(|m| m.width > 0 && m.height > 0)
                .map(|m| [0.0, 0.0, wide(m.width), f64::from(m.height)]),
            _ => None,
        },
        LayerKind::Comp { item } => project.comp(*item).map(|c| {
            [
                0.0,
                0.0,
                wide(c.settings.width),
                f64::from(c.settings.height),
            ]
        }),
        LayerKind::Text { .. } => {
            let now = mish_anim::text::shown(l, tau);
            let LayerKind::Text { text, .. } = &now.kind else {
                return None;
            };
            mish_render::vector::still_bounds(&now, text, tau)
        }
        LayerKind::Null => Some([0.0, 0.0, 100.0, 100.0]),
        LayerKind::Shape => {
            mish_render::vector::shape_bounds(l, tau).map(|b| [b.x0, b.y0, b.x1, b.y1])
        }
        _ => None,
    }
}

/// Corners of a rectangle mapped by `m`, clockwise from the top left.
fn corners(m: &Affine2, r: [f64; 4]) -> [[f64; 2]; 4] {
    [[r[0], r[1]], [r[2], r[1]], [r[2], r[3]], [r[0], r[3]]].map(|p| m.apply(p))
}

/// The corners of a layer in composition pixels, where it is drawn.
fn quad(project: &Project, drawn: &Comp, t: Time, id: Id) -> Option<[[f64; 2]; 4]> {
    let l = drawn.layers.get(&id)?;
    let r = source_rect(project, drawn, l, layer_time(l, t))?;
    Some(corners(&Affine2::of(&world_matrix(drawn, id, t)), r))
}

/// The box around a layer in composition pixels: left, top, right, bottom.
pub fn bounds(project: &Project, drawn: &Comp, t: Time, id: Id) -> Option<[f64; 4]> {
    let q = quad(project, drawn, t, id)?;
    Some(q.iter().fold(
        [
            f64::INFINITY,
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NEG_INFINITY,
        ],
        |b, p| {
            [
                b[0].min(p[0]),
                b[1].min(p[1]),
                b[2].max(p[0]),
                b[3].max(p[1]),
            ]
        },
    ))
}

/// Commands that move a layer by `by` composition pixels at time `t`, whatever its parent
/// does. None come out if the parent is flattened to a line.
///
/// `l` is the layer as it is written, for that is what changes; `drawn` has its parents.
pub fn move_by(
    comp_id: Id,
    drawn: &Comp,
    t: Time,
    id: Id,
    l: &Layer,
    by: [f64; 2],
) -> Vec<Command> {
    let tr = |n: &str| path(&[props::TRANSFORM, n]);
    let parent = l.parent.map_or(Affine2::IDENTITY, |p| {
        Affine2::of(&world_matrix(drawn, p, t))
    });
    let Some(inv) = parent.inverse() else {
        return Vec::new();
    };
    let at = LayerRef {
        comp: comp_id,
        layer: id,
    };
    let (tau, dp) = (layer_time(l, t), inv.linear(by));
    if l.position_separated {
        return [(props::POSITION_X, dp[0]), (props::POSITION_Y, dp[1])]
            .into_iter()
            .filter_map(|(n, delta)| {
                let prop = l.props.get(&tr(n))?;
                let v = Value::Scalar(scalar_at(prop, tau) + delta);
                Some(set_command(at, &tr(n), prop, tau, v))
            })
            .collect();
    }
    let Some(prop) = l.props.get(&tr(props::POSITION)) else {
        return Vec::new();
    };
    let v = vec3_at(prop, tau);
    let next = with_xy(&prop.value, v[0] + dp[0], v[1] + dp[1]);
    vec![set_command(at, &tr(props::POSITION), prop, tau, next)]
}

/// One of the layer's parents is in `set`, so it moves when that one does.
fn carried(comp: &Comp, l: &Layer, set: &std::collections::BTreeSet<Id>) -> bool {
    let mut up = l.parent;
    while let Some(p) = up {
        let Some(pl) = comp.layers.get(&p) else {
            return false;
        };
        if set.contains(&p) && !pl.switches.lock {
            return true;
        }
        up = pl.parent;
    }
    false
}

/// True if `p` is inside the convex quad `q` (either winding).
pub fn inside(q: &[[f64; 2]; 4], p: [f64; 2]) -> bool {
    let mut sign = 0.0;
    for i in 0..4 {
        let (a, b) = (q[i], q[(i + 1) % 4]);
        let cross = (b[0] - a[0]) * (p[1] - a[1]) - (b[1] - a[1]) * (p[0] - a[0]);
        if cross.abs() < 1e-12 {
            continue;
        }
        if sign == 0.0 {
            sign = cross.signum();
        } else if cross.signum() != sign {
            return false;
        }
    }
    true
}

/// Scale factors for a handle at `h` (layer pixels) pulled to `p`, around the anchor
/// `a`. `axes` says which directions the handle works in; `keep` keeps the aspect.
pub fn scale_factors(
    a: [f64; 2],
    h: [f64; 2],
    p: [f64; 2],
    axes: (bool, bool),
    keep: bool,
) -> [f64; 2] {
    let along = |i: usize| {
        let span = h[i] - a[i];
        if span.abs() < 1e-9 {
            1.0
        } else {
            (p[i] - a[i]) / span
        }
    };
    let (sx, sy) = (
        if axes.0 { along(0) } else { 1.0 },
        if axes.1 { along(1) } else { 1.0 },
    );
    if !keep {
        return [sx, sy];
    }
    match axes {
        // A corner keeps the aspect by following the pointer along its diagonal.
        (true, true) => {
            let v = [h[0] - a[0], h[1] - a[1]];
            let len2 = v[0] * v[0] + v[1] * v[1];
            if len2 < 1e-12 {
                return [1.0, 1.0];
            }
            let k = ((p[0] - a[0]) * v[0] + (p[1] - a[1]) * v[1]) / len2;
            [k, k]
        }
        (true, false) => [sx, sx],
        _ => [sy, sy],
    }
}

/// The turn, in degrees, from `from` to `to` around `c`, between -180 and 180.
pub fn turn(c: [f64; 2], from: [f64; 2], to: [f64; 2]) -> f64 {
    let a0 = (from[1] - c[1]).atan2(from[0] - c[0]);
    let a1 = (to[1] - c[1]).atan2(to[0] - c[0]);
    let mut d = (a1 - a0).to_degrees();
    while d > 180.0 {
        d -= 360.0;
    }
    while d < -180.0 {
        d += 360.0;
    }
    d
}

/// What a drag in the viewer is doing.
#[derive(Clone, Debug)]
enum Grab {
    Move {
        press: Pos2,
        layers: Vec<(Id, Layer)>,
        gesture: Gesture,
    },
    Scale {
        press: Pos2,
        id: Id,
        layer: Layer,
        /// The handle and what the pointer is measured from, in layer pixels, and the
        /// directions it scales.
        handle: [f64; 2],
        around: [f64; 2],
        axes: (bool, bool),
        anchor: [f64; 2],
        world: Affine2,
        gesture: Gesture,
    },
    Turn {
        /// Where the pointer was last, and the turn so far in degrees: summed up from
        /// step to step, so it can pass half a circle.
        last: Pos2,
        turned: f64,
        id: Id,
        layer: Layer,
        /// In the composition.
        anchor: [f64; 2],
        gesture: Gesture,
    },
    PathKey {
        press: Pos2,
        id: Id,
        layer: Layer,
        index: usize,
        gesture: Gesture,
    },
    Tangent {
        id: Id,
        layer: Layer,
        index: usize,
        out: bool,
        gesture: Gesture,
    },
}

/// Everything the handles need from the composition panel.
pub struct Handles<'a> {
    pub comp_id: Id,
    pub project: &'a Project,
    /// The composition as it is written: what is changed is a value or a keyframe of this one.
    pub comp: &'a Comp,
    /// The same as it is drawn, with what the expressions give in their place: handles, boxes
    /// and outlines are where the picture has them. See [`crate::expressions::drawn`].
    pub drawn: &'a Comp,
    /// The current time in the composition.
    pub t: Time,
    /// Where the image is, and points per composition pixel.
    pub img: Rect,
    pub scale: Vec2,
    pub st: &'a mut TimelineState,
    /// The tool in use.
    pub drawing: &'a mut Drawing,
    pub edits: &'a mut Vec<Edit>,
}

impl Handles<'_> {
    fn screen(&self, p: [f64; 2]) -> Pos2 {
        self.screen_fn()(p)
    }

    /// `screen` that does not keep `self` borrowed, for loops that also change the selection.
    fn screen_fn(&self) -> impl Fn([f64; 2]) -> Pos2 + use<> {
        let (min, scale) = (self.img.min, self.scale);
        move |p| min + Vec2::new(p[0] as f32, p[1] as f32) * scale
    }

    fn comp_point(&self, q: Pos2) -> [f64; 2] {
        let d = (q - self.img.min) / self.scale;
        [f64::from(d.x), f64::from(d.y)]
    }

    pub fn world(&self, id: Id) -> Affine2 {
        Affine2::of(&world_matrix(self.drawn, id, self.t))
    }

    /// Parent space to composition space.
    fn parent(&self, l: &Layer) -> Affine2 {
        l.parent.map_or(Affine2::IDENTITY, |p| self.world(p))
    }

    pub fn at(&self, layer: Id) -> LayerRef {
        LayerRef {
            comp: self.comp_id,
            layer,
        }
    }

    /// The layer's box in composition pixels.
    fn quad(&self, id: Id) -> Option<[[f64; 2]; 4]> {
        quad(self.project, self.drawn, self.t, id)
    }

    /// The topmost visible, unlocked layer under a point of the screen, for what is dropped
    /// there, with its corners.
    pub fn under_pointer(&self, q: Pos2) -> Option<(Id, [Pos2; 4])> {
        let id = self.pick(self.comp_point(q))?;
        let quad = self.quad(id)?;
        let to = |p: [f64; 2]| self.img.min + Vec2::new(p[0] as f32, p[1] as f32) * self.scale;
        Some((id, quad.map(to)))
    }

    /// The topmost visible, unlocked layer under a composition point.
    fn pick(&self, p: [f64; 2]) -> Option<Id> {
        self.comp
            .layers_in_order()
            .filter(|(_, l)| l.switches.visible && !l.switches.lock && is_active(l, self.t))
            .find(|(id, _)| self.quad(*id).is_some_and(|q| inside(&q, p)))
            .map(|(id, _)| id)
    }
}

/// The memory slot of the drag in progress.
fn slot(comp: Id) -> egui::Id {
    egui::Id::unique(("viewer_handles", comp))
}

/// Draw the handles of the selected layers and act on the pointer. `area` is the
/// viewer's own response, for clicks and drags on the image itself.
pub fn show(ui: &mut Ui, area: &Response, mut h: Handles<'_>) {
    let key = slot(h.comp_id);
    let mut grab: Option<Grab> = ui.data(|d| d.get_temp(key));
    let m = ui.input(|i| i.modifiers);
    // A tool, or a path under the pointer, comes before the layers.
    let taken = drawing::input(ui, area, &mut h);
    let selecting = h.drawing.tool() == Tool::Select;
    let selected: Vec<Id> = h
        .comp
        .layers_in_order()
        .map(|(id, _)| id)
        .filter(|id| h.st.selected.contains(id))
        .collect();

    // A click picks the layer under the pointer; Shift or the primary key adds to the
    // selection, a click on nothing clears it.
    if area.clicked()
        && !taken
        && let Some(q) = area.interact_pointer_pos()
    {
        let hit = h.pick(h.comp_point(q));
        match hit {
            Some(id) if m.shift || m.command => {
                if !h.st.selected.remove(&id) {
                    h.st.selected.insert(id);
                }
            }
            Some(id) => {
                h.st.selected.clear();
                h.st.selected.insert(id);
                h.st.clear_parts();
            }
            None if !(m.shift || m.command) => {
                h.st.selected.clear();
                h.st.clear_parts();
            }
            None => {}
        }
    }
    // A drag on the image moves the selected layers; on another layer it picks that
    // one first.
    if area.drag_started_by(egui::PointerButton::Primary)
        && !taken
        && grab.is_none()
        && let Some(q) = ui.input(|i| i.pointer.press_origin())
    {
        let p = h.comp_point(q);
        let on_selected = selected
            .iter()
            .any(|id| h.quad(*id).is_some_and(|quad| inside(&quad, p)));
        if !on_selected && let Some(id) = h.pick(p) {
            h.st.selected.clear();
            h.st.selected.insert(id);
            h.st.clear_parts();
        }
        let layers: Vec<(Id, Layer)> =
            h.st.selected
                .iter()
                .filter_map(|id| h.comp.layers.get(id).map(|l| (*id, l.clone())))
                .filter(|(_, l)| !l.switches.lock && !carried(h.comp, l, &h.st.selected))
                .collect();
        if !layers.is_empty() && (on_selected || h.pick(p).is_some()) {
            grab = Some(Grab::Move {
                press: q,
                layers,
                gesture: Gesture::fresh(),
            });
        }
    }

    for id in &selected {
        let Some(l) = h.comp.layers.get(id) else {
            continue;
        };
        // With another tool the layers stay where they are.
        if selecting {
            motion_path(ui, &mut h, *id, l, &mut grab);
        }
        // Selected vertices have a box of their own.
        let handles = selected.len() == 1 && selecting && !drawing::frame::is_shown(&h);
        layer_box(ui, &mut h, *id, l, handles, &mut grab);
    }
    drawing::show(ui, area, &mut h);

    // The drag in progress.
    let (down, released, pointer) = ui.input(|i| {
        (
            i.pointer.primary_down(),
            i.pointer.primary_released(),
            i.pointer.interact_pos(),
        )
    });
    // The last move can come in the same frame as the release.
    if let (Some(g), Some(q)) = (&mut grab, pointer)
        && (down || released)
    {
        drag(&mut h, g, q, m.shift);
    }
    if !down {
        grab = None;
    }
    // egui ends the writing in a text field with a click elsewhere, but not with a drag; the
    // next undo would be about the text and not about what was dragged.
    if grab.is_some() || h.drawing.is_busy() {
        ui.memory_mut(|m| m.stop_text_input());
    }
    ui.data_mut(|d| match grab {
        Some(g) => {
            d.insert_temp(key, g);
        }
        None => d.remove::<Grab>(key),
    });
}

/// The box, its eight handles, the turning areas outside its corners and the anchor.
fn layer_box(
    ui: &mut Ui,
    h: &mut Handles<'_>,
    id: Id,
    l: &Layer,
    alone: bool,
    grab: &mut Option<Grab>,
) {
    let p = ON_IMAGE;
    let Some(drawn) = h.drawn.layers.get(&id) else {
        return;
    };
    let tau = layer_time(drawn, h.t);
    let Some(r) = source_rect(h.project, h.drawn, drawn, tau) else {
        return;
    };
    let world = h.world(id);
    let q = corners(&world, r).map(|c| h.screen(c));
    let painter = ui.painter().with_clip_rect(h.img.expand(TURN * 2.0));
    let color = if l.switches.lock { p.text_faint } else { LEMON };
    painter.add(egui::Shape::closed_line(
        q.to_vec(),
        Stroke::new(1.0, color),
    ));
    // The anchor point.
    let anchor = transform_at(drawn, tau).anchor;
    let anchor = [anchor[0], anchor[1]];
    let a = h.screen(world.apply(anchor));
    painter.circle_stroke(a, 4.0, Stroke::new(1.0, color));
    painter.line_segment(
        [a - Vec2::X * 7.0, a + Vec2::X * 7.0],
        Stroke::new(1.0, color),
    );
    painter.line_segment(
        [a - Vec2::Y * 7.0, a + Vec2::Y * 7.0],
        Stroke::new(1.0, color),
    );
    if l.switches.lock || !alone {
        return;
    }
    let (cx, cy) = ((r[0] + r[2]) * 0.5, (r[1] + r[3]) * 0.5);
    // Clockwise from the top left: corners scale both ways, edges one way.
    let handles: [([f64; 2], (bool, bool), &str); 8] = [
        ([r[0], r[1]], (true, true), "viewer-handle-tl"),
        ([cx, r[1]], (false, true), "viewer-handle-t"),
        ([r[2], r[1]], (true, true), "viewer-handle-tr"),
        ([r[2], cy], (true, false), "viewer-handle-r"),
        ([r[2], r[3]], (true, true), "viewer-handle-br"),
        ([cx, r[3]], (false, true), "viewer-handle-b"),
        ([r[0], r[3]], (true, true), "viewer-handle-bl"),
        ([r[0], cy], (true, false), "viewer-handle-l"),
    ];
    let centre = h.screen(world.apply([cx, cy]));
    for (i, (hp, axes, where_key)) in handles.iter().enumerate() {
        let s = h.screen(world.apply(*hp));
        // Turning: the area just outside each corner.
        if axes.0 && axes.1 {
            let out = (s - centre).normalized() * (TURN * 0.6);
            let resp = ui
                .interact(
                    Rect::from_center_size(s + out, Vec2::splat(TURN)),
                    egui::Id::unique(("viewer_turn", h.comp_id, id, i)),
                    Sense::DRAG,
                )
                .on_hover_cursor(egui::CursorIcon::Alias);
            resp.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::Role::Button,
                    true,
                    crate::i18n::trf(
                        "a11y-rotate",
                        &[
                            ("name", l.name.clone().into()),
                            ("where", crate::i18n::tr(where_key).into()),
                        ],
                    ),
                )
            });
            if resp.drag_started()
                && let Some(press) = ui.input(|i| i.pointer.press_origin())
            {
                *grab = Some(Grab::Turn {
                    last: press,
                    turned: 0.0,
                    id,
                    layer: l.clone(),
                    anchor: world.apply(anchor),
                    gesture: Gesture::fresh(),
                });
            }
        }
        let sq = Rect::from_center_size(s, Vec2::splat(7.0));
        painter.rect_filled(sq, CornerRadius::ZERO, p.base);
        painter.rect_stroke(
            sq,
            CornerRadius::ZERO,
            Stroke::new(1.0, LEMON),
            egui::StrokeKind::Inside,
        );
        // Which way the handle goes on screen, also on a layer that is turned.
        let arm = |on: bool, p: [f64; 2]| match on {
            true => (h.screen(world.apply(p)) - centre).normalized(),
            false => Vec2::ZERO,
        };
        let way = arm(axes.0, [hp[0], cy]) + arm(axes.1, [cx, hp[1]]);
        let resp = ui
            .interact(
                Rect::from_center_size(s, Vec2::splat(2.0 * GRAB)),
                egui::Id::unique(("viewer_scale", h.comp_id, id, i)),
                Sense::DRAG,
            )
            .on_hover_cursor(resize_cursor(way));
        resp.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                true,
                crate::i18n::trf(
                    "a11y-resize",
                    &[
                        ("name", l.name.clone().into()),
                        ("where", crate::i18n::tr(where_key).into()),
                    ],
                ),
            )
        });
        if resp.drag_started()
            && let Some(press) = ui.input(|i| i.pointer.press_origin())
        {
            *grab = Some(Grab::Scale {
                press,
                id,
                layer: l.clone(),
                handle: *hp,
                // The anchor of a text is at its first letter, right beside some of the
                // handles: measured from there, a few pixels would be many times its size.
                around: match l.kind {
                    LayerKind::Text { .. } => [r[0] + r[2] - hp[0], r[1] + r[3] - hp[1]],
                    _ => anchor,
                },
                anchor,
                axes: *axes,
                world,
                gesture: Gesture::fresh(),
            });
        }
    }
}

/// The pointer over a handle that is pulled this way on screen.
fn resize_cursor(way: Vec2) -> egui::CursorIcon {
    // To the nearest eighth of a circle; there and back look the same.
    let eighth = (way.angle() / std::f32::consts::FRAC_PI_4).round() as i32;
    match eighth.rem_euclid(4) {
        0 => egui::CursorIcon::ResizeHorizontal,
        1 => egui::CursorIcon::ResizeNwSe,
        2 => egui::CursorIcon::ResizeVertical,
        _ => egui::CursorIcon::ResizeNeSw,
    }
}

/// The layer has one place and one size, whatever the time.
fn is_still(l: &Layer) -> bool {
    let place: &[&str] = if l.position_separated {
        &[props::POSITION_X, props::POSITION_Y]
    } else {
        &[props::POSITION]
    };
    place.iter().chain(&[props::SCALE]).all(|n| {
        let p = l.props.get(&path(&[props::TRANSFORM, n]));
        p.is_none_or(|p| p.keys.is_empty() && p.expression.as_ref().is_none_or(|e| !e.enabled))
    })
}

/// The motion path of an animated position: a dot per frame, the keys, which drag, and
/// their tangents, which drag too; Alt with a drag from a key pulls tangents out of it.
fn motion_path(ui: &mut Ui, h: &mut Handles<'_>, id: Id, l: &Layer, grab: &mut Option<Grab>) {
    let p = ON_IMAGE;
    if l.position_separated || l.switches.lock {
        return;
    }
    let ppath = path(&[props::TRANSFORM, props::POSITION]);
    let Some(prop) = l.props.get(&ppath) else {
        return;
    };
    if prop.keys.len() < 2 {
        return;
    }
    let parent = h.parent(l);
    let fr = h.comp.settings.frame_rate;
    let screen = h.screen_fn();
    let to_screen = |v: [f64; 3]| screen(parent.apply([v[0], v[1]]));
    let painter = ui.painter().with_clip_rect(h.img.expand(200.0));
    // A dot per composition frame between the first key and the last.
    let first = fr.time_to_frame(mish_anim::comp_time(l, prop.keys[0].time));
    let last = fr.time_to_frame(mish_anim::comp_time(l, prop.keys[prop.keys.len() - 1].time));
    let (a, b) = (first.min(last), first.max(last));
    let step = ((b - a) / 2000).max(1);
    let mut line = Vec::new();
    let mut f = a;
    while f <= b {
        let tau = layer_time(l, fr.frame_to_time(f));
        let s = to_screen(vec3_at(prop, tau));
        line.push(s);
        f += step;
    }
    painter.add(egui::Shape::line(
        line.clone(),
        Stroke::new(1.0, p.text_dim),
    ));
    for s in &line {
        painter.circle_filled(*s, 1.4, p.text);
    }
    let m = ui.input(|i| i.modifiers);
    for (i, k) in prop.keys.iter().enumerate() {
        let v = k.value.components();
        let kv = [
            v.first().copied().unwrap_or(0.0),
            v.get(1).copied().unwrap_or(0.0),
            0.0,
        ];
        let s = to_screen(kv);
        let r = KeyRef {
            layer: id,
            path: ppath.clone(),
            time: k.time,
        };
        let on = h.st.keys.contains(&r);
        let frame_no = fr.time_to_frame(mish_anim::comp_time(l, k.time));
        // Tangents, where the key has them.
        for (out, t) in [(false, k.spatial_in), (true, k.spatial_out)] {
            if t[0] == 0.0 && t[1] == 0.0 {
                continue;
            }
            let hs = to_screen([kv[0] + t[0], kv[1] + t[1], 0.0]);
            painter.line_segment([s, hs], Stroke::new(1.0, p.text_dim));
            painter.circle_filled(hs, 3.0, LEMON);
            let resp = ui.interact(
                Rect::from_center_size(hs, Vec2::splat(2.0 * GRAB)),
                egui::Id::unique(("viewer_tangent", h.comp_id, id, i, out)),
                Sense::DRAG,
            );
            let a11y = if out {
                "a11y-tangent-out"
            } else {
                "a11y-tangent-in"
            };
            resp.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::Role::Button,
                    true,
                    crate::i18n::trf(
                        a11y,
                        &[("name", l.name.clone().into()), ("frame", frame_no.into())],
                    ),
                )
            });
            if resp.drag_started() {
                *grab = Some(Grab::Tangent {
                    id,
                    layer: l.clone(),
                    index: i,
                    out,
                    gesture: Gesture::fresh(),
                });
            }
        }
        let sq = Rect::from_center_size(s, Vec2::splat(7.0));
        painter.rect_filled(sq, CornerRadius::ZERO, if on { LEMON } else { p.base });
        painter.rect_stroke(
            sq,
            CornerRadius::ZERO,
            Stroke::new(1.0, if on { LEMON } else { p.text }),
            egui::StrokeKind::Inside,
        );
        let resp = ui.interact(
            Rect::from_center_size(s, Vec2::splat(2.0 * GRAB)),
            egui::Id::unique(("viewer_path_key", h.comp_id, id, i)),
            Sense::CLICK | Sense::DRAG,
        );
        resp.widget_info(|| {
            egui::WidgetInfo::selected(
                egui::Role::ListItem,
                true,
                on,
                crate::i18n::trf(
                    "a11y-path-key",
                    &[("name", l.name.clone().into()), ("frame", frame_no.into())],
                ),
            )
        });
        if resp.clicked() {
            if !(m.shift || m.command) {
                h.st.keys.clear();
            }
            h.st.keys.insert(r.clone());
        }
        if resp.drag_started()
            && let Some(press) = ui.input(|i| i.pointer.press_origin())
        {
            *grab = Some(if m.alt {
                Grab::Tangent {
                    id,
                    layer: l.clone(),
                    index: i,
                    out: true,
                    gesture: Gesture::fresh(),
                }
            } else {
                Grab::PathKey {
                    press,
                    id,
                    layer: l.clone(),
                    index: i,
                    gesture: Gesture::fresh(),
                }
            });
        }
    }
}

fn with_xy(v: &Value, x: f64, y: f64) -> Value {
    match v {
        Value::Vec2(_) => Value::Vec2([x, y]),
        Value::Vec3(a) => Value::Vec3([x, y, a[2]]),
        other => other.clone(),
    }
}

/// Apply the drag in progress for the pointer at `q`.
fn drag(h: &mut Handles<'_>, g: &mut Grab, q: Pos2, shift: bool) {
    let tr = |n: &str| path(&[props::TRANSFORM, n]);
    match g {
        Grab::Move {
            press,
            layers,
            gesture,
        } => {
            let mut d = (q - *press) / h.scale;
            // Shift keeps the move horizontal or vertical.
            if shift {
                if d.x.abs() > d.y.abs() {
                    d.y = 0.0;
                } else {
                    d.x = 0.0;
                }
            }
            let mut commands = Vec::new();
            for (id, l) in layers {
                let by = [f64::from(d.x), f64::from(d.y)];
                commands.extend(move_by(h.comp_id, h.drawn, h.t, *id, l, by));
            }
            push(h, commands, *gesture);
        }
        Grab::Scale {
            press,
            id,
            layer,
            handle,
            around,
            axes,
            anchor,
            world,
            gesture,
        } => {
            let Some(inv) = world.inverse() else {
                return;
            };
            let tau = layer_time(layer, h.t);
            // How far the pointer went counts: the handle may be taken beside its middle.
            let d = (q - *press) / h.scale;
            let d = inv.linear([f64::from(d.x), f64::from(d.y)]);
            let p = [handle[0] + d[0], handle[1] + d[1]];
            // Letters keep their form at a corner, and Shift lets go of it; elsewhere Shift
            // is what keeps it.
            let text = matches!(layer.kind, LayerKind::Text { .. });
            let keep = shift != (text && *axes == (true, true));
            let mut k = scale_factors(*around, *handle, p, *axes, keep);
            let Some(prop) = layer.props.get(&tr(props::SCALE)) else {
                return;
            };
            let s = vec3_at(prop, tau);
            let next = with_xy(&prop.value, s[0] * k[0], s[1] * k[1]);
            let mut commands = vec![set_command(h.at(*id), &tr(props::SCALE), prop, tau, next)];
            // Letters as a whole get another size in points, not a part of the one they have.
            if text
                && k[0] == k[1]
                && !prop.is_animated()
                && let Some((grown, all)) = resized(h.at(*id), layer, tau, k[0])
            {
                (k, commands) = ([grown; 2], all);
            }
            // A layer grows from its anchor point: put what is to stay back in its place. Not
            // where that would change what is seen at other times.
            if around != anchor && is_still(layer) {
                let off = [0, 1].map(|i| (around[i] - anchor[i]) * (1.0 - k[i]));
                let by = world.linear(off);
                commands.extend(move_by(h.comp_id, h.drawn, h.t, *id, layer, by));
            }
            push(h, commands, *gesture);
        }
        Grab::Turn {
            last,
            turned,
            id,
            layer,
            anchor,
            gesture,
        } => {
            let tau = layer_time(layer, h.t);
            *turned += turn(*anchor, h.comp_point(*last), h.comp_point(q));
            *last = q;
            let mut deg = *turned;
            let Some(prop) = layer.props.get(&tr(props::ROTATION_Z)) else {
                return;
            };
            let r0 = scalar_at(prop, tau);
            // Shift turns in steps of 45°.
            if shift {
                deg = ((r0 + deg) / 45.0).round() * 45.0 - r0;
            }
            let cmd = set_command(
                h.at(*id),
                &tr(props::ROTATION_Z),
                prop,
                tau,
                Value::Scalar(r0 + deg),
            );
            push(h, vec![cmd], *gesture);
        }
        Grab::PathKey {
            press,
            id,
            layer,
            index,
            gesture,
        } => {
            let Some(prop) = layer.props.get(&tr(props::POSITION)) else {
                return;
            };
            let Some(k) = prop.keys.get(*index) else {
                return;
            };
            let Some(inv) = h.parent(layer).inverse() else {
                return;
            };
            let d = (q - *press) / h.scale;
            let dp = inv.linear([f64::from(d.x), f64::from(d.y)]);
            let c = k.value.components();
            let (x, y) = (
                c.first().copied().unwrap_or(0.0),
                c.get(1).copied().unwrap_or(0.0),
            );
            let key = Keyframe {
                value: with_xy(&k.value, x + dp[0], y + dp[1]),
                ..k.clone()
            };
            push(
                h,
                vec![Command::SetKey {
                    at: h.at(*id),
                    path: tr(props::POSITION),
                    key,
                }],
                *gesture,
            );
        }
        Grab::Tangent {
            id,
            layer,
            index,
            out,
            gesture,
        } => {
            let Some(prop) = layer.props.get(&tr(props::POSITION)) else {
                return;
            };
            let Some(k) = prop.keys.get(*index) else {
                return;
            };
            let Some(inv) = h.parent(layer).inverse() else {
                return;
            };
            let c = k.value.components();
            let at = inv.apply(h.comp_point(q));
            let v = [
                at[0] - c.first().copied().unwrap_or(0.0),
                at[1] - c.get(1).copied().unwrap_or(0.0),
                0.0,
            ];
            let mut key = k.clone();
            // Tangents that were opposite (or not there) stay opposite: a smooth path.
            let (this, other) = if *out {
                (k.spatial_out, k.spatial_in)
            } else {
                (k.spatial_in, k.spatial_out)
            };
            let smooth = (this[0] + other[0]).abs() < 1e-6 && (this[1] + other[1]).abs() < 1e-6;
            let mirrored = [-v[0], -v[1], 0.0];
            if *out {
                key.spatial_out = v;
                if smooth {
                    key.spatial_in = mirrored;
                }
            } else {
                key.spatial_in = v;
                if smooth {
                    key.spatial_out = mirrored;
                }
            }
            key.spatial_auto = false;
            push(
                h,
                vec![Command::SetKey {
                    at: h.at(*id),
                    path: tr(props::POSITION),
                    key,
                }],
                *gesture,
            );
        }
    }
}

fn push(h: &mut Handles<'_>, commands: Vec<Command>, gesture: Gesture) {
    if commands.is_empty() {
        return;
    }
    h.edits.push((
        Command::Batch {
            label: "cmd-transform-layer".into(),
            commands,
        },
        Some(gesture),
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn affine_inverse_round_trips() {
        let m = Affine2 {
            a: 0.5,
            b: -0.8,
            c: 10.0,
            d: 0.8,
            e: 0.5,
            f: -4.0,
        };
        let inv = m.inverse().expect("invertible");
        let p = [3.0, 7.0];
        let back = inv.apply(m.apply(p));
        assert!((back[0] - p[0]).abs() < 1e-9 && (back[1] - p[1]).abs() < 1e-9);
        let flat = Affine2 {
            e: 0.0,
            b: 0.0,
            ..Affine2::IDENTITY
        };
        assert!(flat.inverse().is_none());
    }

    #[test]
    fn quads_contain_their_inside() {
        let q = [[0.0, 0.0], [10.0, 0.0], [10.0, 5.0], [0.0, 5.0]];
        assert!(inside(&q, [5.0, 2.0]));
        assert!(!inside(&q, [11.0, 2.0]));
        let mut rev = q;
        rev.reverse();
        assert!(inside(&rev, [5.0, 2.0]), "either winding");
    }

    #[test]
    fn handles_scale_around_the_anchor() {
        let a = [50.0, 50.0];
        // The right edge pulled from 100 to 150: 2× wide, height unchanged.
        assert_eq!(
            scale_factors(a, [100.0, 50.0], [150.0, 80.0], (true, false), false),
            [2.0, 1.0]
        );
        // A corner, free and with the aspect kept.
        assert_eq!(
            scale_factors(a, [100.0, 100.0], [150.0, 75.0], (true, true), false),
            [2.0, 0.5]
        );
        let k = scale_factors(a, [100.0, 100.0], [150.0, 150.0], (true, true), true);
        assert!((k[0] - 2.0).abs() < 1e-12 && k[0] == k[1]);
        // A handle on the anchor's line does not divide by zero.
        assert_eq!(
            scale_factors(a, [50.0, 100.0], [80.0, 100.0], (true, true), false),
            [1.0, 1.0]
        );
    }

    #[test]
    fn the_pointer_shows_which_way_a_handle_goes() {
        use egui::CursorIcon as C;
        let at = |deg: f32| resize_cursor(Vec2::angled(deg.to_radians()));
        // y grows downwards.
        for (deg, want) in [
            (0.0, C::ResizeHorizontal),
            (180.0, C::ResizeHorizontal),
            (-179.0, C::ResizeHorizontal),
            (45.0, C::ResizeNwSe),
            (-135.0, C::ResizeNwSe),
            (90.0, C::ResizeVertical),
            (-90.0, C::ResizeVertical),
            (-45.0, C::ResizeNeSw),
            (135.0, C::ResizeNeSw),
        ] {
            assert_eq!(at(deg), want, "{deg}°");
        }
    }

    #[test]
    fn turning_is_clockwise_on_screen() {
        // y grows downwards: from the right of the centre to below it is +90°.
        assert!((turn([0.0, 0.0], [10.0, 0.0], [0.0, 10.0]) - 90.0).abs() < 1e-9);
        assert!((turn([0.0, 0.0], [10.0, 0.0], [-10.0, -0.001]) + 180.0).abs() < 0.01);
    }
}
