// SPDX-License-Identifier: GPL-3.0-only
//! The time side of a row: a layer's bar and a property's keyframes.

use super::*;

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

#[allow(clippy::too_many_arguments)]
pub(super) fn bar_ui(
    ui: &mut Ui,
    st: &mut TimelineState,
    geo: &Geo,
    cx: &mut Ctx<'_>,
    id: Id,
    l: &Layer,
    row: Rect,
    rows: &[RowItem],
) {
    let selected = st.selected.contains(&id);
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
            Sense::CLICK | Sense::DRAG,
        );
        let resp = if part == BarPart::Move {
            resp
        } else {
            resp.on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
        };
        if resp.clicked() {
            select(st, id, rows, ui.input(|i| i.modifiers));
        }
        // Into the composition the layer shows.
        if resp.double_clicked() && matches!(l.kind, mish_core::LayerKind::Comp { .. }) {
            *cx.run = Some(Action::OpenLayer);
        }
        if resp.drag_started()
            && let Some(q) = ui.input(|i| i.pointer.press_origin())
        {
            if !selected {
                select(st, id, rows, egui::Modifiers::NONE);
            }
            // The other selected layers come along.
            let chosen = st.selected.iter().filter_map(|id| {
                let l = cx.comp.layers.get(id).filter(|l| !l.switches.lock)?;
                Some((*id, (l.in_point, l.out_point, l.start_time)))
            });
            st.drag = Some(Drag::Bar {
                layer: id,
                part,
                orig: chosen.collect(),
                from: geo.frame_at(q.x),
                last: 0,
                gesture: Gesture::fresh(),
            });
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub(super) fn keys_ui(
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
            let orig = keyboard::with_selected_keys(cx.comp, &st.keys);
            st.drag = Some(Drag::Keys {
                from: geo.frame_at(q.x),
                last: 0,
                orig,
                gesture: Gesture::fresh(),
            });
        }
    }
}
