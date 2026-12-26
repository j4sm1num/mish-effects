// SPDX-License-Identifier: GPL-3.0-only
//! What is above and below the rows: search and buttons, the ruler with the work area,
//! markers and the playhead, and the navigator.

use super::*;

pub(super) fn header_list(ui: &mut Ui, st: &mut TimelineState, cx: &mut Ctx<'_>, rect: Rect) {
    let p = widgets::palette(ui);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(Vec2::new(8.0, 4.0)))
            .layout(egui::Layout::left_to_right(egui::Align::Center)),
    );
    let (r, _) = child.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
    icons::paint(&child, Icon::Search, r, p.text_faint);
    let width = (rect.width() - 274.0).max(40.0);
    let hint = widgets::hint(&child, tr("timeline-search"), width);
    let field = egui::TextEdit::singleline(&mut st.search).hint_text(hint);
    let search = child.add(field.desired_width(width));
    child.spacing_mut().item_spacing.x = 2.0;
    crate::focus::name(&search, tr("timeline-search"));
    let t = cx.fr().frame_to_time(*cx.frame);
    let ready = st.selected.iter().any(|id| {
        let l = cx.comp.layers.get(id);
        l.is_some_and(|l| mish_anim::ops::can_split(l, t))
    });
    let tip = tr(Action::SplitLayer.label_key());
    let key = cx.keymap.first(Action::SplitLayer);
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
    // What the list leaves out, and what it shows of each layer.
    let tip = tr("timeline-hide-shy");
    if widgets::toggle(&mut child, Icon::Shy, st.hide_shy, tip).clicked() {
        st.hide_shy = !st.hide_shy;
    }
    let blur = cx.comp.settings.motion_blur.enabled;
    let tip = tr("timeline-motion-blur");
    if widgets::toggle(&mut child, Icon::MotionBlur, blur, tip).clicked() {
        let command = motion_blur_command(cx.comp_id, cx.comp, !blur);
        cx.edits.extend(command.map(|c| (c, None)));
    }
    for (icon, on, key) in [
        (
            Icon::Switches,
            &mut cx.columns.switches,
            "timeline-show-switches",
        ),
        (Icon::Blend, &mut cx.columns.modes, "timeline-show-modes"),
        (
            Icon::Stopwatch,
            &mut cx.columns.times,
            "timeline-show-times",
        ),
    ] {
        if widgets::toggle(&mut child, icon, *on, tr(key)).clicked() {
            *on = !*on;
        }
    }
}

/// `0:00:01:12` for frames, short enough for ruler labels.
pub(super) fn short_time(frame: i64, fr: FrameRate) -> String {
    let base = fr.as_f64().round().max(1.0) as i64;
    let (s, f) = (frame / base, frame % base);
    if s >= 3600 {
        format!("{}:{:02}:{:02}:{f:02}", s / 3600, s / 60 % 60, s % 60)
    } else {
        format!("{:02}:{:02}:{f:02}", s / 60, s % 60)
    }
}

/// The room a label takes, in points.
pub(super) fn label_room(ui: &Ui) -> f32 {
    let longest = ui.painter().layout_no_wrap(
        "0:00:00:00".to_owned(),
        FontId::monospace(10.0),
        egui::Color32::WHITE,
    );
    (longest.size().x + 4.0).max(64.0)
}

/// Distance between ruler labels, in frames, so that they do not crowd.
pub fn tick_step(px_per_frame: f32, fps: i64, room: f32) -> i64 {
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
    .find(|s| *s as f32 * px_per_frame >= room)
    .unwrap_or(3600 * fps)
}

pub(super) fn ruler_ui(ui: &mut Ui, st: &mut TimelineState, geo: &Geo, cx: &mut Ctx<'_>, len: i64) {
    let p = widgets::palette(ui);
    let fr = cx.fr();
    let ruler = geo.ruler;
    let painter = ui.painter().with_clip_rect(ruler);
    let step = tick_step(geo.ppf, fr.as_f64().round() as i64, label_room(ui));
    let minor = [step / 10, step / 5, step / 2]
        .into_iter()
        .find(|m| *m > 0 && *m as f32 * geo.ppf >= 6.0);
    let start = cx.comp.settings.first_frame();
    let first = (geo.frame_at(ruler.left()) / step as f64).floor() as i64 * step;
    let last = (geo.frame_at(ruler.right()).ceil() as i64).min(len);
    let mut f = first.max(0);
    while f <= last {
        let x = geo.x_of(f as f64);
        painter.line_segment(
            [pos2(x, ruler.bottom() - 10.0), pos2(x, ruler.bottom())],
            Stroke::new(1.0, p.text_faint),
        );
        let font = FontId::monospace(10.0);
        let time = painter.layout_no_wrap(short_time(f + start, fr), font, p.text_dim);
        let left = x + 3.0;
        // Whole or not at all: a part of a time reads as another time.
        if left >= ruler.left() && left + time.size().x <= ruler.right() {
            // Off the band at the bottom, also with large letters.
            let lowest = ruler.bottom() - 6.0 - time.size().y;
            let top = (ruler.top() + 16.0).min(lowest);
            painter.galley(pos2(left, top), time, p.text_dim);
        }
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
    crate::cache_bar::paint(cx.cached, &painter, ruler, &p, |f| geo.x_of(f));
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
                Sense::CLICK | Sense::DRAG,
            )
            .on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
            .on_hover_text(tr("timeline-work-area"));
        on_handle |= resp.hovered() || resp.dragged();
        // Back to the whole composition.
        if resp.double_clicked() {
            let range = [Time::ZERO, cx.comp.settings.duration];
            let comp = cx.comp_id;
            cx.edits.push((Command::SetWorkArea { comp, range }, None));
        }
        if resp.drag_started() {
            st.drag = Some(Drag::WorkArea {
                end,
                gesture: Gesture::fresh(),
            });
        }
    }
    // Scrubbing.
    let resp = ui.interact(
        ruler,
        egui::Id::unique(("tl-ruler", cx.comp_id)),
        Sense::CLICK | Sense::DRAG,
    );
    if resp.drag_started() && st.drag.is_none() && !on_handle {
        st.drag = Some(Drag::Scrub);
    }
    let scrub = resp.clicked() && !on_handle || matches!(st.drag, Some(Drag::Scrub));
    if scrub && let Some(q) = ui.input(|i| i.pointer.interact_pos()) {
        // Past an edge it stays at the last frame in view, and the view goes along.
        let frame = if q.x > ruler.right() {
            geo.frame_at(ruler.right()).floor()
        } else if q.x < ruler.left() {
            geo.frame_at(ruler.left()).ceil()
        } else {
            geo.frame_at(q.x).round()
        };
        *cx.frame = (frame as i64).clamp(0, (len - 1).max(0));
    }
    // Over the ruler, so that they are what is clicked and dragged.
    markers_ui(ui, st, geo, cx, Owner::Comp, ruler.top() + 2.0, ruler);
}

pub(super) fn navigator(ui: &mut Ui, st: &mut TimelineState, geo: &Geo, comp: &Comp, len: i64) {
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
        Sense::CLICK | Sense::DRAG,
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
        st.hold(geo.time.width(), extent(comp, len));
    }
}
