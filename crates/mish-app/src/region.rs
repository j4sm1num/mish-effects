// SPDX-License-Identifier: GPL-3.0-only
//! The region of interest: the part of the composition the viewer renders, so that a heavy
//! frame answers quickly while one place is worked on. It is drawn with the pointer and
//! belongs to the view: exports and the project know nothing of it.

use crate::i18n::{tr, trf};
use crate::theme::{LEMON, ON_IMAGE};
use crate::viewer::View;
use egui::{Align2, CornerRadius, CursorIcon, FontId, PointerButton, Pos2, Rect, Sense, Stroke};
use egui::{StrokeKind, Ui, Vec2};
use mish_core::Id;
use mish_render::region_pixels;

/// Left, top, width and height in composition pixels.
pub type Region = [u32; 4];

/// A region being drawn or resized. The frame follows when the pointer is let go: a new
/// frame size on every move would only make the drag heavier.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RegionDrag {
    /// The corner that stays, in composition pixels.
    fixed: [f64; 2],
    /// The corner that follows the pointer, and in which directions it may.
    moving: [f64; 2],
    axes: [bool; 2],
}

impl RegionDrag {
    fn region(&self, size: [u32; 2]) -> Option<Region> {
        let side = |i: usize| {
            let end = |v: f64| v.round().clamp(0.0, f64::from(size[i])) as u32;
            let (a, b) = (end(self.fixed[i]), end(self.moving[i]));
            (a.min(b), a.abs_diff(b))
        };
        let ((x, w), (y, h)) = (side(0), side(1));
        (w > 0 && h > 0).then_some([x, y, w, h])
    }
}

/// The part of the region inside a composition of this size. None when nothing is left or
/// it is all of the composition: the whole frame is rendered then.
pub fn within(region: Option<Region>, size: [u32; 2]) -> Option<Region> {
    let r = region_pixels(size, region, 1);
    (r != [0, 0, size[0], size[1]]).then_some(r)
}

/// The rectangle of a region on screen, for a composition drawn in `img`.
pub fn on_screen(r: Region, img: Rect, scale: Vec2) -> Rect {
    let [x, y, w, h] = r.map(|v| v as f32);
    Rect::from_min_size(img.min + Vec2::new(x, y) * scale, Vec2::new(w, h) * scale)
}

/// Where a frame rendered with `region` at 1/`downsample` belongs on screen. It covers
/// whole render pixels, so it can reach a little past the region.
pub fn frame_on_screen(
    size: [u32; 2],
    region: Option<Region>,
    downsample: u32,
    img: Rect,
    scale: Vec2,
) -> Rect {
    if region.is_none() {
        return img;
    }
    let d = downsample.max(1);
    on_screen(region_pixels(size, region, d).map(|v| v * d), img, scale)
}

/// Take the region away, or let one be drawn.
pub fn toggle(view: &mut View) {
    let on = active(view);
    view.region = None;
    view.region_drag = None;
    view.region_tool = !on;
}

/// There is a region, or one is about to be drawn.
pub fn active(view: &View) -> bool {
    view.region.is_some() || view.region_tool
}

/// Draw the region with its handles, and act on the pointer: a rectangle drawn while the
/// tool is on, a handle dragged. `area` is the viewer, `img` the composition in it.
pub fn show(
    ui: &mut Ui,
    view: &mut View,
    comp: Id,
    size: [u32; 2],
    area: Rect,
    img: Rect,
    scale: Vec2,
) {
    let to_comp = |q: Pos2| {
        let d = (q - img.min) / scale;
        [f64::from(d.x), f64::from(d.y)]
    };
    if (view.region_tool || view.region_drag.is_some())
        && ui.input(|i| i.key_pressed(egui::Key::Escape))
    {
        view.region_tool = false;
        view.region_drag = None;
    }
    if view.region_tool {
        let resp = ui
            .interact(
                area,
                egui::Id::unique(("viewer_region_draw", comp)),
                Sense::CLICK | Sense::DRAG,
            )
            .on_hover_cursor(CursorIcon::Crosshair);
        resp.widget_info(|| {
            egui::WidgetInfo::labeled(egui::Role::Button, true, tr("viewer-region-draw"))
        });
        if resp.drag_started_by(PointerButton::Primary)
            && let Some(q) = ui.input(|i| i.pointer.press_origin())
        {
            view.region_drag = Some(RegionDrag {
                fixed: to_comp(q),
                moving: to_comp(q),
                axes: [true, true],
            });
        } else if resp.clicked() {
            // A click without a drag: no region after all.
            view.region_tool = false;
        }
    }
    let shown = within(view.region, size);
    if let Some(r) = shown {
        handles(ui, view, comp, r, area, img, scale);
    }

    let (down, released, pointer) = ui.input(|i| {
        (
            i.pointer.primary_down(),
            i.pointer.primary_released(),
            i.pointer.interact_pos(),
        )
    });
    // The last move can come in the same frame as the release.
    if let (Some(d), Some(q)) = (&mut view.region_drag, pointer)
        && (down || released)
    {
        let at = to_comp(q);
        for ((moving, at), free) in d.moving.iter_mut().zip(at).zip(d.axes) {
            if free {
                *moving = at;
            }
        }
    }
    let drawn = view.region_drag.and_then(|d| d.region(size));
    if !down && view.region_drag.take().is_some() {
        view.region_tool = false;
        // One pulled down to nothing leaves the region as it was.
        if drawn.is_some() {
            view.region = within(drawn, size);
        }
    }

    let Some(r) = drawn.or(shown) else {
        return;
    };
    let painter = ui.painter().with_clip_rect(area);
    let rect = on_screen(r, img, scale);
    // Lemon while it changes; otherwise quiet, over dark and light pictures alike.
    let (outer, inner) = if view.region_drag.is_some() {
        (ON_IMAGE.base, LEMON)
    } else {
        (ON_IMAGE.base, ON_IMAGE.text)
    };
    for (grow, color) in [(1.0, outer), (0.0, inner)] {
        painter.rect_stroke(
            rect.expand(grow),
            CornerRadius::ZERO,
            Stroke::new(1.0, color),
            StrokeKind::Outside,
        );
    }
    // Squares over the edge where it can be taken.
    let half = rect.size() * 0.5;
    for (sx, sy) in (-1..=1).flat_map(|x| (-1..=1).map(move |y| (x, y))) {
        if (sx, sy) == (0, 0) {
            continue;
        }
        let at = rect.center() + Vec2::new(half.x * sx as f32, half.y * sy as f32);
        let sq = Rect::from_center_size(at, Vec2::splat(5.0));
        painter.rect_filled(sq.expand(1.0), CornerRadius::ZERO, ON_IMAGE.base);
        painter.rect_filled(sq, CornerRadius::ZERO, inner);
    }
    if view.region_drag.is_some() {
        let text = painter.layout_no_wrap(
            format!("{} × {}", r[2], r[3]),
            FontId::monospace(11.0),
            ON_IMAGE.text,
        );
        let at = Align2::LEFT_TOP.anchor_size(rect.left_bottom() + Vec2::splat(6.0), text.size());
        painter.rect_filled(at.expand(3.0), CornerRadius::same(2), ON_IMAGE.panel);
        painter.galley(at.min, text, ON_IMAGE.text);
    }
}

/// Eight handles on the region's edge. They start a drag that [`show`] carries on.
fn handles(ui: &mut Ui, view: &mut View, comp: Id, r: Region, area: Rect, img: Rect, scale: Vec2) {
    let rect = on_screen(r, img, scale);
    let [x, y, w, h] = r.map(f64::from);
    use CursorIcon::*;
    // Which side each handle moves: -1 left or top, 1 right or bottom, 0 neither.
    for (sx, sy, cursor, place) in [
        (-1, -1, ResizeNwSe, "viewer-handle-tl"),
        (0, -1, ResizeVertical, "viewer-handle-t"),
        (1, -1, ResizeNeSw, "viewer-handle-tr"),
        (1, 0, ResizeHorizontal, "viewer-handle-r"),
        (1, 1, ResizeNwSe, "viewer-handle-br"),
        (0, 1, ResizeVertical, "viewer-handle-b"),
        (-1, 1, ResizeNeSw, "viewer-handle-bl"),
        (-1, 0, ResizeHorizontal, "viewer-handle-l"),
    ] {
        let half = rect.size() * 0.5;
        let at = rect.center() + Vec2::new(half.x * sx as f32, half.y * sy as f32);
        let hit = Rect::from_center_size(at, Vec2::splat(12.0)).intersect(area);
        if !hit.is_positive() {
            continue;
        }
        let resp = ui
            .interact(
                hit,
                egui::Id::unique(("viewer_region", comp, sx, sy)),
                Sense::DRAG,
            )
            .on_hover_cursor(cursor);
        resp.widget_info(|| {
            egui::WidgetInfo::labeled(
                egui::Role::Button,
                true,
                trf("viewer-region-handle", &[("where", tr(place).into())]),
            )
        });
        if resp.drag_started_by(PointerButton::Primary) {
            let ends = |s: i32, a: f64, len: f64| if s < 0 { (a + len, a) } else { (a, a + len) };
            let ((fx, mx), (fy, my)) = (ends(sx, x, w), ends(sy, y, h));
            view.region_drag = Some(RegionDrag {
                fixed: [fx, fy],
                moving: [mx, my],
                axes: [sx != 0, sy != 0],
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SIZE: [u32; 2] = [200, 100];

    fn drag(fixed: [f64; 2], moving: [f64; 2]) -> Option<Region> {
        RegionDrag {
            fixed,
            moving,
            axes: [true, true],
        }
        .region(SIZE)
    }

    #[test]
    fn a_rectangle_can_be_drawn_from_any_corner_and_stays_inside() {
        assert_eq!(drag([10.2, 20.4], [50.0, 60.0]), Some([10, 20, 40, 40]));
        assert_eq!(drag([50.0, 60.0], [10.2, 20.4]), Some([10, 20, 40, 40]));
        assert_eq!(drag([-30.0, 50.0], [900.0, 900.0]), Some([0, 50, 200, 50]));
        assert_eq!(drag([10.0, 10.0], [10.3, 90.0]), None, "nothing across");
    }

    #[test]
    fn a_region_follows_the_composition_size() {
        assert_eq!(within(None, SIZE), None);
        assert_eq!(within(Some([0, 0, 200, 100]), SIZE), None, "all of it");
        assert_eq!(
            within(Some([150, 50, 100, 100]), SIZE),
            Some([150, 50, 50, 50])
        );
        // The composition was made smaller than where the region is.
        assert_eq!(within(Some([300, 50, 10, 10]), SIZE), None);
    }

    #[test]
    fn a_frame_lies_on_the_grid_of_the_whole_one() {
        let img = Rect::from_min_size(Pos2::new(10.0, 20.0), Vec2::new(100.0, 50.0));
        let r = frame_on_screen(SIZE, Some([41, 23, 10, 10]), 4, img, Vec2::splat(0.5));
        // Render pixels 10..13 and 5..9 of four composition pixels each.
        assert_eq!(r.min, Pos2::new(10.0 + 20.0, 20.0 + 10.0));
        assert_eq!(r.size(), Vec2::new(6.0, 8.0));
        assert_eq!(frame_on_screen(SIZE, None, 4, img, Vec2::splat(0.5)), img);
    }

    #[test]
    fn the_switch_arms_the_tool_and_then_takes_the_region_away() {
        let mut v = View::default();
        toggle(&mut v);
        assert!(v.region_tool && v.region.is_none());
        toggle(&mut v);
        assert!(!active(&v), "changed one's mind");
        v.region = Some([1, 2, 3, 4]);
        toggle(&mut v);
        assert!(!active(&v));
    }
}
