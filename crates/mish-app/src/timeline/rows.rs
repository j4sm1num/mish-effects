// SPDX-License-Identifier: GPL-3.0-only
//! The rows of the list: which there are, and one of them drawn with its switches, name
//! and values.

use super::*;

/// One row of the list.
#[derive(Clone, Debug, PartialEq)]
pub enum RowKind {
    Layer,
    /// A group of properties, by the key of its name.
    Group(&'static str),
    /// A property, by its index in [`all_props`].
    Prop(usize),
    /// The sound of footage: the left channel or the right one.
    Wave(usize),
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
    let shown = |(_, (_, l)): &(usize, (Id, &Layer))| !(st.hide_shy && l.switches.shy);
    for (index, (id, l)) in comp.layers_in_order().enumerate().filter(shown) {
        let expanded = st.expanded.contains(&id);
        if q.is_empty() {
            out.push(RowItem {
                layer: id,
                index,
                kind: RowKind::Layer,
            });
            if expanded {
                let closed = |name| st.closed.contains(&(id, name));
                for kind in groups::group_rows(l, closed) {
                    out.push(RowItem {
                        layer: id,
                        index,
                        kind,
                    });
                }
            }
            continue;
        }
        let props = all_props(l);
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

/// Where the names of properties begin in the list.
const PROP: f32 = 96.0;

#[allow(clippy::too_many_arguments)]
pub(super) fn row_ui(
    ui: &mut Ui,
    st: &mut TimelineState,
    geo: &Geo,
    cx: &mut Ctx<'_>,
    row: &RowItem,
    l: &Layer,
    r: Rect,
    lay: &columns::Layout,
    rows: &[RowItem],
) {
    let p = widgets::palette(ui);
    let fr = cx.fr();
    let selected = st.selected.contains(&row.layer);
    let list = Rect::from_min_max(r.min, pos2(r.left() + lay.width, r.bottom()));
    let time = Rect::from_min_max(
        pos2(geo.time.left(), r.top()),
        pos2(geo.time.right(), r.bottom()),
    );
    let painter = ui.painter().clone();
    let prop_selected = match row.kind {
        RowKind::Prop(i) => all_props(l)
            .get(i)
            .is_some_and(|(_, pp)| st.props.contains(&(row.layer, pp.clone()))),
        RowKind::Layer | RowKind::Group(_) | RowKind::Wave(_) => false,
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
            columns::cells(ui, st, cx, row.layer, l, list, lay);
            // Expand chevron.
            let open = st.expanded.contains(&row.layer);
            let chev = pos2(list.left() + columns::CHEVRON, cy);
            let chev = Rect::from_center_size(chev, Vec2::splat(16.0));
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
                pos2(list.left() + columns::NUMBER, cy),
                Align2::RIGHT_CENTER,
                format!("{}", row.index + 1),
                FontId::monospace(12.0),
                p.text_dim,
            );
            // The kind of layer, or a solid's colour.
            let lead = pos2(list.left() + columns::KIND, cy);
            let lead = Rect::from_center_size(lead, Vec2::splat(14.0));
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
            let [from, to] = lay.name.map(|x| list.left() + x);
            let name_area = Rect::from_min_max(pos2(from, r.top()), pos2(to, r.bottom()));
            painter.with_clip_rect(name_area).text(
                pos2(from + 4.0, cy),
                Align2::LEFT_CENTER,
                &l.name,
                FontId::proportional(13.0),
                if dim { p.text_faint } else { p.text },
            );
            name_ui(ui, st, cx, row.layer, l, name_area, rows);
            if !st.graph.on {
                bar_ui(ui, st, geo, cx, row.layer, l, time, rows);
            }
        }
        RowKind::Group(name) => {
            // The whole name opens and closes the group.
            let area = Rect::from_min_max(
                pos2(list.left() + PROP - 16.0, r.top()),
                pos2(list.right().min(list.left() + LIST), r.bottom()),
            );
            let resp = ui.interact(
                area,
                egui::Id::unique(("tl-group", cx.comp_id, row.layer, name)),
                Sense::click(),
            );
            let open = !st.closed.contains(&(row.layer, name));
            resp.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::CheckBox, true, open, tr(name))
            });
            let c = if resp.hovered() { p.text } else { p.text_dim };
            let icon = if open {
                Icon::ChevronDown
            } else {
                Icon::ChevronRight
            };
            let at = pos2(list.left() + PROP - 8.0, cy);
            icons::paint(ui, icon, Rect::from_center_size(at, Vec2::splat(12.0)), c);
            painter.text(
                pos2(list.left() + PROP + 2.0, cy),
                Align2::LEFT_CENTER,
                tr(name),
                FontId::proportional(12.0),
                c,
            );
            if resp.clicked() && !st.closed.remove(&(row.layer, name)) {
                st.closed.insert((row.layer, name));
            }
        }
        RowKind::Wave(channel) => {
            let inner = groups(l).len() > 1;
            let side = tr(["audio-left", "audio-right"][channel]);
            painter.text(
                pos2(list.left() + PROP + if inner { 10.0 } else { 0.0 }, cy),
                Align2::LEFT_CENTER,
                format!("{} {side}", tr("timeline-waveform")),
                FontId::proportional(12.0),
                p.text_dim,
            );
            if !st.graph.on {
                wave::wave_ui(ui, geo, cx, l, channel, time);
            }
        }
        RowKind::Prop(i) => {
            let groups = groups(l);
            // Under the row of its group a property stands further in.
            let inner = groups.len() > 1;
            let props: Vec<_> = groups.into_iter().flat_map(|g| g.props).collect();
            let inset = PROP + if inner { 10.0 } else { 0.0 };
            let Some((key, ppath)) = props.get(i) else {
                return;
            };
            let Some(prop) = l.props.get(ppath) else {
                return;
            };
            // The value fields sit at the right; the name takes what is left of them.
            // They stay near it when the list is wide.
            let fw = 132.0;
            let end = list.right().min(list.left() + LIST);
            let fields_left = end - 36.0 - fw;
            // Selecting the property shows its curves in the graph editor.
            let name_area = Rect::from_min_max(
                pos2(list.left() + inset - 4.0, r.top()),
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
                    pos2(list.left() + inset, cy),
                    Align2::LEFT_CENTER,
                    tr(key),
                    FontId::proportional(12.0),
                    p.text_dim,
                );
            let tau = layer_time(l, fr.frame_to_time(*cx.frame));
            let value = mish_anim::eval::value_at(prop, tau);
            // The value, editable: drag it or click and type.
            let fr_rect = Rect::from_min_max(
                pos2(fields_left, r.top() + 2.0),
                pos2(end - 36.0, r.bottom() - 2.0),
            );
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(fr_rect));
            if let mish_core::Value::Color(c) = value {
                let id = egui::Id::unique(("tl-val", cx.comp_id, row.layer, i));
                let encoded = cx.project.settings.working_space.is_none();
                if let Some(c) = crate::properties::colour_button(&mut child, c, encoded) {
                    let gesture = crate::properties::picker_gesture(&child, id);
                    let v = mish_core::Value::Color(c);
                    let cmd = crate::properties::set_command(cx.at(row.layer), ppath, prop, tau, v);
                    cx.edits.push((cmd, Some(gesture)));
                }
            } else if let Some((v, gesture)) = crate::properties::value_fields(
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
            let sw = Rect::from_center_size(pos2(end - 18.0, cy), Vec2::splat(20.0));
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

pub(super) fn select_prop(st: &mut TimelineState, layer: Id, path: &[String], m: egui::Modifiers) {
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

pub(super) fn select(st: &mut TimelineState, id: Id, rows: &[RowItem], m: egui::Modifiers) {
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
