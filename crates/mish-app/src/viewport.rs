// SPDX-License-Identifier: GPL-3.0-only
//! What the composition viewer draws over the frame and the tools that switch it: the
//! transparency grid, a grid, safe zones, rulers with guides, a snapshot to compare with,
//! and the channel and exposure the frame is looked at with.
//!
//! Everything here is about looking. The only change to the project is guides, which are
//! saved with the composition and undone like anything else.

use crate::actions::Action;
use crate::fields::{self, Format};
use crate::i18n::tr;
use crate::icons::Icon;
use crate::region;
use crate::theme::LEMON;
use crate::timeline::Edit;
use crate::viewer::View;
use crate::widgets;
use egui::{Align2, Color32, CornerRadius, FontId, Pos2, Rect, Sense, Stroke, Ui, Vec2, pos2};
use mish_core::Id;
use mish_core::command::Command;
use mish_core::history::Gesture;
use mish_core::project::{Comp, Guide};
use mish_render::Channel;

/// Width of the rulers along the top and the left of the viewer.
pub const RULER: f32 = 16.0;
/// The colour of guides.
const GUIDE: Color32 = Color32::from_rgb(0x4F, 0xB8, 0xD9);

/// A guide on the move: a new one from a ruler, or one already there.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GuideDrag {
    /// The guide's index; none for a new guide, which is added when it is dropped.
    pub index: Option<usize>,
    pub vertical: bool,
    pub gesture: Gesture,
}

/// Switch a viewer setting. Snapshots are taken by the application, which owns the
/// renderer.
pub fn toggle(view: &mut View, a: Action) {
    match a {
        Action::Grid => view.grid = !view.grid,
        Action::SafeZones => view.safe = !view.safe,
        Action::Rulers => {
            view.rulers = !view.rulers;
            view.guide_drag = None;
        }
        Action::Region => region::toggle(view),
        Action::Transparency => view.transparent = !view.transparent,
        Action::Compare => {
            view.compare = match view.compare {
                Some(_) => None,
                None => Some(0.5),
            }
        }
        _ => {}
    }
}

/// The frame is rendered without the background when the transparency grid or the
/// alpha channel is on.
pub fn transparent(view: &View) -> bool {
    view.transparent || view.look.channel == Channel::Alpha
}

/// A step of 1, 2 or 5 times a power of ten, in composition pixels, that keeps ruler
/// labels `min` points apart at `scale` points per pixel.
pub fn ruler_step(scale: f32, min: f32) -> f64 {
    let raw = f64::from(min / scale.max(1e-6));
    let p = 10f64.powf(raw.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|m| m * p)
        .find(|s| *s >= raw)
        .unwrap_or(10.0 * p)
        .max(1.0)
}

/// Where a composition pixel is on screen, for an image drawn in `img`.
fn to_screen(img: Rect, scale: Vec2, x: f64, y: f64) -> Pos2 {
    img.min + Vec2::new(x as f32, y as f32) * scale
}

fn to_comp(img: Rect, scale: Vec2, q: Pos2) -> (f64, f64) {
    let d = (q - img.min) / scale;
    (f64::from(d.x), f64::from(d.y))
}

/// A checkerboard under the frame, so that transparency shows.
pub fn checker(ui: &Ui, painter: &egui::Painter, img: Rect) {
    let id = egui::Id::unique("viewer_checker");
    let tex: egui::TextureHandle = match ui.data(|d| d.get_temp(id)) {
        Some(t) => t,
        None => {
            let (a, b) = (Color32::from_gray(0x5A), Color32::from_gray(0x46));
            let img = egui::ColorImage::new([2, 2], vec![a, b, b, a]);
            let opts = egui::TextureOptions {
                wrap_mode: egui::TextureWrapMode::Repeat,
                ..egui::TextureOptions::NEAREST
            };
            let t = ui.ctx().load_texture("viewer_checker", img, opts);
            ui.data_mut(|d| d.insert_temp(id, t.clone()));
            t
        }
    };
    // Squares of 8 points, whatever the zoom.
    let uv = Rect::from_min_size(Pos2::ZERO, img.size() / 16.0);
    painter.image(tex.id(), img, uv, Color32::WHITE);
}

/// The grid every 100 composition pixels, with lines every 25 when they are far enough
/// apart, and the safe zones: 90 % for action, 80 % for titles, and the centre.
pub fn overlays(painter: &egui::Painter, view: &View, img: Rect, size: [u32; 2], scale: Vec2) {
    let (w, h) = (f64::from(size[0]), f64::from(size[1]));
    if view.grid {
        for (step, alpha) in [(25.0, 0.10), (100.0, 0.24)] {
            if step as f32 * scale.min_elem() < 8.0 {
                continue;
            }
            let c = Color32::WHITE.gamma_multiply(alpha);
            let mut x = step;
            while x < w {
                let a = to_screen(img, scale, x, 0.0);
                painter.line_segment([a, pos2(a.x, img.bottom())], Stroke::new(1.0, c));
                x += step;
            }
            let mut y = step;
            while y < h {
                let a = to_screen(img, scale, 0.0, y);
                painter.line_segment([a, pos2(img.right(), a.y)], Stroke::new(1.0, c));
                y += step;
            }
        }
    }
    if view.safe {
        let c = Color32::WHITE.gamma_multiply(0.55);
        for k in [0.05f32, 0.10] {
            let r = img.shrink2(img.size() * k);
            painter.rect_stroke(
                r,
                CornerRadius::ZERO,
                Stroke::new(1.0, c),
                egui::StrokeKind::Middle,
            );
        }
        let m = img.center();
        let arm = (img.width().min(img.height()) * 0.03).max(6.0);
        painter.line_segment(
            [m - Vec2::new(arm, 0.0), m + Vec2::new(arm, 0.0)],
            Stroke::new(1.0, c),
        );
        painter.line_segment(
            [m - Vec2::new(0.0, arm), m + Vec2::new(0.0, arm)],
            Stroke::new(1.0, c),
        );
    }
}

/// Everything the rulers and guides need from the panel.
pub struct Guides<'a> {
    pub comp_id: Id,
    pub comp: &'a Comp,
    /// The viewing area and where the image is in it.
    pub area: Rect,
    pub img: Rect,
    /// Points per composition pixel.
    pub scale: Vec2,
    pub edits: &'a mut Vec<Edit>,
}

fn guides_with(comp: &Comp, index: Option<usize>, g: Option<Guide>) -> Vec<Guide> {
    let mut v: Vec<Guide> = comp.guides.iter().copied().collect();
    match (index, g) {
        (Some(i), Some(g)) if i < v.len() => v[i] = g,
        (Some(i), None) if i < v.len() => {
            v.remove(i);
        }
        (None, Some(g)) => v.push(g),
        _ => {}
    }
    v
}

/// Guides over the frame and, with rulers on, the rulers: drag from a ruler onto the
/// image for a new guide, drag a guide to move it, off the image to remove it.
pub fn guides(ui: &mut Ui, view: &mut View, g: Guides<'_>) {
    let p = widgets::palette(ui);
    let painter = ui.painter().with_clip_rect(g.area);
    let pointer = ui.input(|i| i.pointer.interact_pos());
    let dragging = view.guide_drag;
    // The guides, the one being dragged where the pointer is.
    for (i, guide) in g.comp.guides.iter().enumerate() {
        if dragging.is_some_and(|d| d.index == Some(i)) {
            continue;
        }
        draw_guide(&painter, &g, guide.vertical, guide.position, GUIDE);
    }
    if let (Some(d), Some(q)) = (dragging, pointer) {
        let (x, y) = to_comp(g.img, g.scale, q);
        let at = if d.vertical { x } else { y };
        let c = if g.img.contains(q) {
            LEMON
        } else {
            p.text_faint
        };
        draw_guide(&painter, &g, d.vertical, at.round(), c);
    }
    if !view.rulers {
        return;
    }
    rulers(ui, &g);
    // Grab the guides: a strip along each.
    for (i, guide) in g.comp.guides.iter().enumerate() {
        let strip = if guide.vertical {
            let x = to_screen(g.img, g.scale, guide.position, 0.0).x;
            Rect::from_min_max(pos2(x - 3.0, g.area.top()), pos2(x + 3.0, g.area.bottom()))
        } else {
            let y = to_screen(g.img, g.scale, 0.0, guide.position).y;
            Rect::from_min_max(pos2(g.area.left(), y - 3.0), pos2(g.area.right(), y + 3.0))
        };
        let resp = ui
            .interact(
                strip.intersect(g.area),
                egui::Id::unique(("viewer_guide", g.comp_id, i)),
                Sense::DRAG,
            )
            .on_hover_cursor(if guide.vertical {
                egui::CursorIcon::ResizeHorizontal
            } else {
                egui::CursorIcon::ResizeVertical
            });
        if resp.drag_started() {
            view.guide_drag = Some(GuideDrag {
                index: Some(i),
                vertical: guide.vertical,
                gesture: Gesture::fresh(),
            });
        }
    }
    // New guides come out of the rulers.
    let top = Rect::from_min_max(
        pos2(g.area.left() + RULER, g.area.top()),
        pos2(g.area.right(), g.area.top() + RULER),
    );
    let left = Rect::from_min_max(
        pos2(g.area.left(), g.area.top() + RULER),
        pos2(g.area.left() + RULER, g.area.bottom()),
    );
    for (band, vertical, name) in [
        (top, false, tr("viewer-ruler-top")),
        (left, true, tr("viewer-ruler-left")),
    ] {
        let resp = ui
            .interact(
                band,
                egui::Id::unique(("viewer_ruler", g.comp_id, vertical)),
                Sense::DRAG,
            )
            .on_hover_text(tr("viewer-ruler-tip"));
        resp.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, name));
        if resp.drag_started() {
            view.guide_drag = Some(GuideDrag {
                index: None,
                vertical,
                gesture: Gesture::fresh(),
            });
        }
    }
    // The drag: an existing guide follows the pointer; on release a new one is added,
    // and one dropped off the image goes.
    let Some(d) = view.guide_drag else {
        return;
    };
    let down = ui.input(|i| i.pointer.primary_down());
    let Some(q) = pointer else {
        return;
    };
    let (x, y) = to_comp(g.img, g.scale, q);
    let guide = Guide {
        vertical: d.vertical,
        position: if d.vertical { x } else { y }.round(),
    };
    let inside = g.img.contains(q);
    let next = if down {
        d.index.map(|i| guides_with(g.comp, Some(i), Some(guide)))
    } else {
        view.guide_drag = None;
        match (d.index, inside) {
            (None, true) => Some(guides_with(g.comp, None, Some(guide))),
            (None, false) => None,
            (Some(i), true) => Some(guides_with(g.comp, Some(i), Some(guide))),
            (Some(i), false) => Some(guides_with(g.comp, Some(i), None)),
        }
    };
    if let Some(guides) = next
        && guides != g.comp.guides.iter().copied().collect::<Vec<_>>()
    {
        g.edits.push((
            Command::SetGuides {
                comp: g.comp_id,
                guides,
            },
            Some(d.gesture),
        ));
    }
}

fn draw_guide(painter: &egui::Painter, g: &Guides<'_>, vertical: bool, at: f64, c: Color32) {
    if vertical {
        let x = to_screen(g.img, g.scale, at, 0.0).x;
        painter.line_segment(
            [pos2(x, g.area.top()), pos2(x, g.area.bottom())],
            Stroke::new(1.0, c),
        );
    } else {
        let y = to_screen(g.img, g.scale, 0.0, at).y;
        painter.line_segment(
            [pos2(g.area.left(), y), pos2(g.area.right(), y)],
            Stroke::new(1.0, c),
        );
    }
}

/// Rulers in composition pixels along the top and the left, 0 at the image's corner.
fn rulers(ui: &Ui, g: &Guides<'_>) {
    let p = widgets::palette(ui);
    let painter = ui.painter().with_clip_rect(g.area);
    let top = Rect::from_min_max(g.area.min, pos2(g.area.right(), g.area.top() + RULER));
    let left = Rect::from_min_max(g.area.min, pos2(g.area.left() + RULER, g.area.bottom()));
    painter.rect_filled(top, CornerRadius::ZERO, p.panel);
    painter.rect_filled(left, CornerRadius::ZERO, p.panel);
    painter.line_segment(
        [top.left_bottom(), top.right_bottom()],
        Stroke::new(1.0, p.line),
    );
    painter.line_segment(
        [left.right_top(), left.right_bottom()],
        Stroke::new(1.0, p.line),
    );
    let steps = |scale: f32| {
        let step = ruler_step(scale, 56.0);
        let fine = step as f32 * scale / 10.0 >= 5.0;
        (step, step / if fine { 10.0 } else { 5.0 })
    };
    let font = FontId::monospace(9.0);
    // Along the top.
    let (step, minor) = steps(g.scale.x);
    let (x0, _) = to_comp(g.img, g.scale, pos2(top.left() + RULER, 0.0));
    let (x1, _) = to_comp(g.img, g.scale, pos2(top.right(), 0.0));
    let mut v = (x0 / minor).floor() * minor;
    for _ in 0..2000 {
        if v > x1 {
            break;
        }
        let x = to_screen(g.img, g.scale, v, 0.0).x;
        let major = ((v / step) - (v / step).round()).abs() < 1e-6;
        let len = if major { RULER * 0.6 } else { RULER * 0.25 };
        if x > top.left() + RULER {
            painter.line_segment(
                [pos2(x, top.bottom() - len), pos2(x, top.bottom())],
                Stroke::new(1.0, p.text_faint),
            );
            if major {
                painter.text(
                    pos2(x + 2.0, top.top() + 1.0),
                    Align2::LEFT_TOP,
                    format!("{v:.0}"),
                    font.clone(),
                    p.text_dim,
                );
            }
        }
        v += minor;
    }
    // Down the left: labels are left out, the rows are too short for them.
    let (step, minor) = steps(g.scale.y);
    let (_, y0) = to_comp(g.img, g.scale, pos2(0.0, left.top() + RULER));
    let (_, y1) = to_comp(g.img, g.scale, pos2(0.0, left.bottom()));
    let mut v = (y0 / minor).floor() * minor;
    for _ in 0..2000 {
        if v > y1 {
            break;
        }
        let y = to_screen(g.img, g.scale, 0.0, v).y;
        let major = ((v / step) - (v / step).round()).abs() < 1e-6;
        let len = if major { RULER * 0.6 } else { RULER * 0.25 };
        if y > left.top() + RULER {
            painter.line_segment(
                [pos2(left.right() - len, y), pos2(left.right(), y)],
                Stroke::new(1.0, p.text_faint),
            );
        }
        v += minor;
    }
    painter.rect_filled(
        Rect::from_min_size(g.area.min, Vec2::splat(RULER)),
        CornerRadius::ZERO,
        p.panel,
    );
}

/// The snapshot over the left part of the image, up to a split that can be dragged.
/// `place` is where the snapshot belongs: all of `img`, or the region it was taken of.
pub fn compare(
    ui: &mut Ui,
    view: &mut View,
    snapshot: egui::TextureId,
    place: Rect,
    img: Rect,
    area: Rect,
) {
    let Some(f) = view.compare else {
        return;
    };
    let f = f.clamp(0.0, 1.0);
    let x = img.left() + img.width() * f;
    let painter = ui.painter().with_clip_rect(area);
    let part = Rect::from_min_max(img.min, pos2(x, img.bottom()));
    let left = painter.with_clip_rect(part.intersect(area));
    if place != img {
        // The rest of the snapshot's side is empty, not the current frame.
        left.rect_filled(part, CornerRadius::ZERO, widgets::palette(ui).base);
    }
    left.image(
        snapshot,
        place,
        Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)),
        Color32::WHITE,
    );
    painter.line_segment(
        [pos2(x, img.top()), pos2(x, img.bottom())],
        Stroke::new(1.0, LEMON),
    );
    let knob = Rect::from_center_size(pos2(x, img.center().y), Vec2::new(8.0, 28.0));
    painter.rect_filled(knob, CornerRadius::same(2), LEMON);
    let resp = ui
        .interact(
            knob.expand(4.0),
            egui::Id::unique("viewer_compare_split"),
            Sense::DRAG,
        )
        .on_hover_cursor(egui::CursorIcon::ResizeHorizontal);
    resp.widget_info(|| egui::WidgetInfo::slider(true, f64::from(f), tr("action-compare")));
    if resp.dragged()
        && let Some(q) = ui.input(|i| i.pointer.interact_pos())
    {
        view.compare = Some(((q.x - img.left()) / img.width().max(1.0)).clamp(0.0, 1.0));
    }
}

/// The switches of what lies over the picture, from the left.
const OVERLAYS: [(Icon, Action); 5] = [
    (Icon::Checker, Action::Transparency),
    (Icon::Grid, Action::Grid),
    (Icon::Safe, Action::SafeZones),
    (Icon::Ruler, Action::Rulers),
    (Icon::Region, Action::Region),
];

fn is_on(view: &View, a: Action) -> bool {
    match a {
        Action::Transparency => view.transparent,
        Action::Grid => view.grid,
        Action::SafeZones => view.safe,
        Action::Rulers => view.rulers,
        Action::Region => region::active(view),
        _ => view.compare.is_some(),
    }
}

/// The tools at the right, from the right edge inwards.
#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Compare,
    Snapshot,
    Exposure,
    Channel,
}

const TOOLS: [Tool; 4] = [Tool::Compare, Tool::Snapshot, Tool::Exposure, Tool::Channel];

/// A small button, the gap between two, and the wider one between groups.
const BUTTON: f32 = 20.0;
const GAP: f32 = 2.0;
const GROUPS: f32 = 6.0;
const EXPOSURE: f32 = 40.0;

const CHANNELS: [(Channel, &str, &str); 5] = [
    (Channel::Rgb, "viewer-ch-rgb", "viewer-ch-short-rgb"),
    (Channel::Red, "viewer-ch-red", "viewer-ch-short-red"),
    (Channel::Green, "viewer-ch-green", "viewer-ch-short-green"),
    (Channel::Blue, "viewer-ch-blue", "viewer-ch-short-blue"),
    (Channel::Alpha, "viewer-ch-alpha", "viewer-ch-short-alpha"),
];

/// How many of these go into `room` one after the other; each has its own gap before it.
fn fitting(widths: &[f32], room: f32) -> usize {
    let mut end = 0.0;
    let fits = |w: &&f32| {
        end += **w;
        end <= room
    };
    widths.iter().take_while(fits).count()
}

/// The least room at the right: for the button with what does not fit.
pub const LEAST: f32 = BUTTON + GAP;

/// The tools in the bar under the viewer: what lies over the picture in the room at the left,
/// and channel, exposure and the snapshot from the right edge of the other one. Those that
/// there is no room for are in a menu. Returns an action for the application to run.
pub fn tools(
    ui: &mut Ui,
    view: &mut View,
    [left, right]: [Rect; 2],
    has_snapshot: bool,
) -> Option<Action> {
    let mut out = None;
    let side = |ui: &mut Ui, rect: Rect, layout: egui::Layout| {
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(rect).layout(layout));
        child.set_clip_rect(rect);
        child.spacing_mut().item_spacing.x = GAP;
        child
    };
    let center = egui::Align::Center;
    let mut over = side(ui, left, egui::Layout::left_to_right(center));
    let row = [
        BUTTON,
        BUTTON + GAP,
        BUTTON + GAP,
        BUTTON + GAP,
        BUTTON + GAP,
    ];
    let (here, hidden) = OVERLAYS.split_at(fitting(&row, left.width()));
    for (icon, action) in here {
        let (on, name) = (is_on(view, *action), tr(action.label_key()));
        if widgets::toggle_small(&mut over, *icon, on, true, name).clicked() {
            toggle(view, *action);
        }
    }

    let mut bar = side(ui, right, egui::Layout::right_to_left(center));
    let ui = &mut bar;
    let now = CHANNELS.iter().find(|(c, ..)| *c == view.look.channel);
    let short = tr(now.map_or("", |(.., short)| *short));
    let font = egui::FontId::proportional(11.0);
    let line = ui.painter();
    let line = line.layout_no_wrap(short.into(), font, Color32::WHITE);
    let widths = [
        BUTTON,
        GAP + BUTTON,
        GAP + GROUPS + EXPOSURE + GAP + BUTTON,
        GAP + 4.0 + line.size().x + 2.0 * ui.spacing().button_padding.x,
    ];
    let mut n = fitting(&widths, right.width());
    let more = n < TOOLS.len() || !hidden.is_empty();
    if more {
        n = fitting(&widths, right.width() - LEAST);
    }
    let (here, rest) = TOOLS.split_at(n);
    for tool in here {
        match tool {
            Tool::Compare => {
                let tip = tr(compare_key(has_snapshot));
                let on = view.compare.is_some();
                let r = widgets::toggle_small(ui, Icon::Compare, on, has_snapshot, tip);
                if r.clicked() {
                    toggle(view, Action::Compare);
                }
            }
            Tool::Snapshot => {
                let name = tr("action-snapshot");
                if widgets::icon_button_small(ui, Icon::Snapshot, name).clicked() {
                    out = Some(Action::Snapshot);
                }
            }
            Tool::Exposure => {
                ui.add_space(GROUPS);
                exposure(ui, view, "viewer_exposure");
                let name = tr("viewer-exposure-reset");
                if widgets::icon_button_small(ui, Icon::Exposure, name).clicked() {
                    view.look.exposure = 0.0;
                }
            }
            Tool::Channel => {
                ui.add_space(4.0);
                let name = crate::i18n::trf("viewer-channel-is", &[("channel", short.into())]);
                let label = egui::RichText::new(short).size(11.0);
                let label = if view.look.channel == Channel::Rgb {
                    label
                } else {
                    label.color(widgets::palette(ui).accent)
                };
                ui.menu_button(label, |ui| channels(ui, view))
                    .response
                    .on_hover_text(tr("viewer-channel"))
                    .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &name));
            }
        }
    }
    if more {
        // What changes the picture and cannot be seen here has to be told.
        let changed = rest.contains(&Tool::Exposure) && view.look.exposure != 0.0
            || rest.contains(&Tool::Channel) && view.look.channel != Channel::Rgb;
        let name = tr(if changed {
            "viewer-more-changed"
        } else {
            "viewer-more"
        });
        let r = widgets::icon_button_lit(ui, Icon::More, changed, name);
        egui::Popup::menu(&r)
            .close_behavior(egui::PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                let asked = others(ui, view, hidden, rest, has_snapshot);
                out = out.or(asked);
            });
    }
    out
}

fn compare_key(has_snapshot: bool) -> &'static str {
    if has_snapshot {
        "action-compare"
    } else {
        "viewer-no-snapshot"
    }
}

fn exposure(ui: &mut Ui, view: &mut View, id: &str) {
    let now = view.look.exposure;
    let fmt = Format::plain(0.02).range(-10.0, 10.0);
    let (id, name) = (egui::Id::unique(id), tr("viewer-exposure"));
    let c = fields::number(ui, id, now.into(), fmt, EXPOSURE, now != 0.0, name);
    if let Some(c) = c {
        view.look.exposure = c.value as f32;
    }
}

fn channels(ui: &mut Ui, view: &mut View) {
    for (c, key, _) in CHANNELS {
        if ui.radio(view.look.channel == c, tr(key)).clicked() {
            view.look.channel = c;
            ui.close();
        }
    }
}

/// The menu with the tools that there is no room for.
fn others(
    ui: &mut Ui,
    view: &mut View,
    overlays: &[(Icon, Action)],
    tools: &[Tool],
    has_snapshot: bool,
) -> Option<Action> {
    let mut out = None;
    widgets::menu_frame(ui, 240.0);
    if tools.contains(&Tool::Exposure) {
        ui.label(tr("viewer-exposure"));
        ui.horizontal(|ui| {
            exposure(ui, view, "viewer_exposure_more");
            if ui.button(tr("viewer-exposure-reset")).clicked() {
                view.look.exposure = 0.0;
            }
        });
        ui.separator();
    }
    if tools.contains(&Tool::Channel) {
        ui.label(tr("viewer-channel"));
        channels(ui, view);
        ui.separator();
    }
    let compare = tools.contains(&Tool::Compare);
    let compare = compare.then_some((has_snapshot, compare_key(has_snapshot), Action::Compare));
    let overlays = overlays.iter().map(|(_, a)| (true, a.label_key(), *a));
    for (enabled, key, action) in overlays.chain(compare) {
        let mut on = is_on(view, action);
        let check = egui::Checkbox::new(&mut on, tr(key));
        if ui.add_enabled(enabled, check).clicked() {
            toggle(view, action);
        }
    }
    if tools.contains(&Tool::Snapshot) && ui.button(tr("action-snapshot")).clicked() {
        out = Some(Action::Snapshot);
        ui.close();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ruler_steps_keep_labels_apart() {
        assert_eq!(ruler_step(0.5, 56.0), 200.0);
        assert_eq!(ruler_step(1.0, 56.0), 100.0);
        assert_eq!(ruler_step(4.0, 56.0), 20.0);
        assert_eq!(ruler_step(100.0, 56.0), 1.0);
    }

    #[test]
    fn guides_are_added_moved_and_removed() {
        let mut c = Comp::new(mish_core::project::CompSettings {
            width: 100,
            height: 100,
            pixel_aspect: [1, 1],
            frame_rate: mish_core::time::FrameRate::FPS_25,
            duration: mish_core::Time(mish_core::time::FLICKS_PER_SECOND),
            start_time: mish_core::Time::ZERO,
            background: [0.0; 3],
            motion_blur: Default::default(),
        });
        let a = Guide {
            vertical: true,
            position: 10.0,
        };
        let b = Guide {
            vertical: false,
            position: 20.0,
        };
        assert_eq!(guides_with(&c, None, Some(a)), vec![a]);
        c.guides = vec![a].into_iter().collect();
        assert_eq!(guides_with(&c, Some(0), Some(b)), vec![b]);
        assert!(guides_with(&c, Some(0), None).is_empty());
        assert_eq!(
            guides_with(&c, Some(5), None),
            vec![a],
            "a stale index changes nothing"
        );
    }

    #[test]
    fn the_alpha_channel_is_looked_at_without_the_background() {
        let mut v = View::default();
        assert!(!transparent(&v));
        v.look.channel = Channel::Alpha;
        assert!(transparent(&v));
        v.look.channel = Channel::Rgb;
        toggle(&mut v, Action::Transparency);
        assert!(transparent(&v));
        toggle(&mut v, Action::Compare);
        assert_eq!(v.compare, Some(0.5));
        toggle(&mut v, Action::Compare);
        assert_eq!(v.compare, None);
    }
}
