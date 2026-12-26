// SPDX-License-Identifier: GPL-3.0-only
//! The rows of the list: which there are, and one of them drawn with its switches, name
//! and values.

use super::groups::Named;
use super::*;
use crate::expressions::row::{MARK, mark};
use mish_anim::drawing::Item;

/// One row of the list.
#[derive(Clone, Debug, PartialEq)]
pub enum RowKind {
    Layer,
    /// A group of properties, by the key of its name.
    Group(&'static str),
    /// A mask or a shape.
    Item(Item),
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
    /// How far in it stands under its layer.
    pub depth: usize,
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
        let mut found = Vec::new();
        if !q.is_empty() {
            found = groups::found_rows(l, |name| name.to_lowercase().contains(&q));
            if found.is_empty() && !l.name.to_lowercase().contains(&q) {
                continue;
            }
        }
        if found.is_empty() && st.expanded.contains(&id) {
            let closed = |name| st.closed.contains(&(id, name));
            found = groups::group_rows(l, closed, |item| st.open.contains(&(id, item)));
        }
        let head = (0, RowKind::Layer);
        out.extend(
            [head]
                .into_iter()
                .chain(found)
                .map(|(depth, kind)| RowItem {
                    layer: id,
                    index,
                    depth,
                    kind,
                }),
        );
    }
    out
}

/// The rows in view for a scroll offset and height: first index and count.
pub fn visible_range(total: usize, scroll: f32, height: f32) -> (usize, usize) {
    let first = ((scroll / ROW).floor().max(0.0) as usize).min(total);
    let count = (height / ROW).ceil() as usize + 1;
    (first, count.min(total - first))
}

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
    own: &[Named],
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
        RowKind::Prop(i) => own
            .get(i)
            .is_some_and(|(_, pp)| st.props.contains(&(row.layer, pp.clone()))),
        RowKind::Item(item) => st.items.contains(&(row.layer, item)),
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
    let left = list.left() + items::inset(row.depth);
    let parts = items::Row {
        layer: row.layer,
        l,
        depth: row.depth,
        r,
        list,
        props: own,
    };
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
            let [from, mut to] = lay.name.map(|x| list.left() + x);
            // The name ends before the mark: it would hide the last letters.
            let uid = egui::Id::unique(("tl-wrong", cx.comp_id, row.layer));
            let at = pos2(to - MARK / 2.0, cy);
            if mark(ui, uid, at, cx.at(row.layer)) {
                to -= MARK;
            }
            let name_area = Rect::from_min_max(pos2(from, r.top()), pos2(to, r.bottom()));
            let room = name_area.with_min_x(from + 4.0);
            let color = if dim { p.text_faint } else { p.text };
            let font = FontId::proportional(13.0);
            let cut = widgets::text_in(ui, room, &l.name, font, color);
            let resp = name_ui(ui, st, cx, row.layer, l, name_area, rows);
            if cut {
                resp.on_hover_text(&l.name);
            }
            crate::expressions::whip::target(ui, list, cx.at(row.layer), None, None);
            if !st.graph.on {
                bar_ui(ui, st, geo, cx, row.layer, l, time, rows, own);
            }
        }
        RowKind::Group(name) => {
            // The whole name opens and closes the group.
            let list_of_items = groups::is_list(name);
            let room = if list_of_items { 32.0 } else { 0.0 };
            let area = Rect::from_min_max(
                pos2(left - 16.0, r.top()),
                pos2(parts.end() - room, r.bottom()),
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
            let at = pos2(left - 8.0, cy);
            icons::paint(ui, icon, Rect::from_center_size(at, Vec2::splat(12.0)), c);
            let room = area.with_min_x(left + 2.0);
            widgets::text_in(ui, room, tr(name), FontId::proportional(12.0), c);
            if resp.clicked() && !st.closed.remove(&(row.layer, name)) {
                st.closed.insert((row.layer, name));
            }
            if list_of_items {
                items::add_ui(ui, st, cx, &parts, name);
            }
        }
        RowKind::Item(item) => {
            items::item_ui(ui, st, cx, &parts, item);
            if !st.graph.on && !st.open.contains(&(row.layer, item)) {
                items::marks(ui, geo, cx, &parts, item, time);
            }
        }
        RowKind::Wave(channel) => {
            let side = tr(["audio-left", "audio-right"][channel]);
            painter.text(
                pos2(left, cy),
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
            let Some((key, ppath)) = own.get(i) else {
                return;
            };
            let Some(prop) = l.props.get(ppath) else {
                return;
            };
            // The value fields sit at the right; the name takes what is left of them.
            // They stay near it when the list is wide.
            let fw = 132.0;
            let end = parts.end();
            let fields_left = end - 56.0 - fw;
            // Selecting the property shows its curves in the graph editor.
            let name_area = Rect::from_min_max(
                pos2(left - 4.0, r.top()),
                pos2(fields_left - 4.0, r.bottom()),
            );
            let room = Rect::from_min_max(pos2(left, r.top()), pos2(fields_left - 6.0, r.bottom()));
            let font = FontId::proportional(12.0);
            let cut = widgets::text_in(ui, room, tr(key), font, p.text_dim);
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
                if cut {
                    resp.on_hover_text(tr(key));
                }
            }
            let tau = layer_time(l, fr.frame_to_time(*cx.frame));
            let value = mish_anim::eval::value_at(prop, tau);
            // The value, editable: drag it or click and type.
            let fr_rect = Rect::from_min_max(
                pos2(fields_left, r.top() + 2.0),
                pos2(end - 56.0, r.bottom() - 2.0),
            );
            let free = !l.switches.lock;
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(fr_rect));
            if !free {
                child.disable();
            }
            let encoded = cx.project.settings.working_space.is_none();
            let at = cx.at(row.layer);
            let own = crate::expressions::row::Row {
                at,
                path: ppath,
                key,
                prop,
            };
            let uid = |what: &str| egui::Id::unique((what, cx.comp_id, row.layer, i));
            own.button(ui, uid("tl-expression"), pos2(end - 40.0, cy));
            let fields = Some((fr_rect, crate::properties::components(&value).len()));
            crate::expressions::whip::target(ui, list, at, Some(ppath), fields);
            if let Some((v, gesture)) = own.value(&mut child, uid("tl-val"), &value, fw, encoded) {
                let cmd = crate::properties::set_command(cx.at(row.layer), ppath, prop, tau, v);
                cx.edits.push((cmd, gesture));
            }
            // Stopwatch: start animating with a key here, or stop (keeping the value).
            let sw = Rect::from_center_size(pos2(end - 18.0, cy), Vec2::splat(20.0));
            let resp = ui
                .interact(
                    sw,
                    egui::Id::unique(("tl-sw", cx.comp_id, row.layer, i)),
                    if free { Sense::click() } else { Sense::hover() },
                )
                .on_hover_text(tr("timeline-stopwatch"));
            resp.widget_info(|| {
                egui::WidgetInfo::selected(
                    egui::Role::CheckBox,
                    free,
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
                } else if resp.hovered() && free {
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
    st.items.clear();
    st.vertices.clear();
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
    st.items.clear();
    st.vertices.clear();
    st.anchor = Some(id);
}
