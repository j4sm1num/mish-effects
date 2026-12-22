// SPDX-License-Identifier: GPL-3.0-only
//! Arranging layers in the list: dragging them up and down the stack, editing their names
//! in place, and the menu of a row.

use super::menus::Picker;
use super::*;

/// A layer's name while it is edited in its row.
#[derive(Clone, Debug)]
pub(super) struct Rename {
    layer: Id,
    text: String,
    /// The field has not been shown yet.
    fresh: bool,
    /// The row was drawn in this frame.
    seen: bool,
}

impl TimelineState {
    /// Select these layers and nothing else; the first one comes into view.
    pub fn choose(&mut self, layers: impl IntoIterator<Item = Id>) {
        let layers: Vec<Id> = layers.into_iter().collect();
        self.keys.clear();
        self.props.clear();
        self.anchor = layers.first().copied();
        self.reveal = self.anchor;
        self.selected = layers.into_iter().collect();
    }

    /// Bring a layer into view on the next draw.
    pub fn reveal(&mut self, layer: Option<Id>) {
        self.reveal = layer;
    }

    /// Edit the name of the layer selected last, or the topmost selected one. False if
    /// there is none that is not locked.
    pub fn rename(&mut self, comp: &Comp) -> bool {
        let chosen = |id: &Id| {
            let l = comp.layers.get(id);
            self.selected.contains(id) && l.is_some_and(|l| !l.switches.lock)
        };
        let mut all = self.anchor.iter().chain(&comp.order);
        let Some(id) = all.find(|id| chosen(id)).copied() else {
            return false;
        };
        self.start_rename(id, &comp.layers[&id].name);
        if !rows(comp, self).iter().any(|r| r.layer == id) {
            self.search.clear();
        }
        self.reveal = Some(id);
        true
    }

    fn start_rename(&mut self, layer: Id, name: &str) {
        // Asked for again while it is being typed: go on.
        if self.renaming.as_ref().is_none_or(|r| r.layer != layer) {
            self.renaming = Some(Rename {
                layer,
                text: name.to_owned(),
                fresh: true,
                seen: false,
            });
        }
    }
}

/// The name of a layer: selecting it, dragging it, its menu, and editing it.
#[allow(clippy::too_many_arguments)]
pub(super) fn name_ui(
    ui: &mut Ui,
    st: &mut TimelineState,
    cx: &mut Ctx<'_>,
    id: Id,
    l: &Layer,
    area: Rect,
    rows: &[RowItem],
) {
    let selected = st.selected.contains(&id);
    let resp = ui.interact(
        area,
        egui::Id::unique(("tl-row", cx.comp_id, id)),
        Sense::click() | Sense::DRAG,
    );
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Row, true, selected, &l.name));
    let locked = l.switches.lock;
    if resp.double_clicked() && !locked {
        select(st, id, rows, egui::Modifiers::NONE);
        st.start_rename(id, &l.name);
    } else if resp.clicked() {
        // Shift-click for a range, primary-click to add or remove.
        select(st, id, rows, ui.input(|i| i.modifiers));
    }
    if resp.drag_started_by(egui::PointerButton::Primary) && !locked {
        if !selected {
            select(st, id, rows, egui::Modifiers::NONE);
        }
        st.drag = Some(Drag::Order);
    }
    if resp.secondary_clicked() {
        // The menu is about layers: the ones selected, if this is one of them.
        st.keys.clear();
        if !selected {
            select(st, id, rows, egui::Modifiers::NONE);
        }
    }
    resp.context_menu(|ui| row_menu(ui, st, cx, id, l));
    name_field(ui, st, cx, id, l, area, &resp);
}

/// What can be done with the selected layers.
fn row_menu(ui: &mut Ui, st: &mut TimelineState, cx: &mut Ctx<'_>, id: Id, l: &Layer) {
    const ITEMS: [&[Action]; 3] = [
        &[
            Action::RenameLayer,
            Action::Duplicate,
            Action::SplitLayer,
            Action::Precompose,
            Action::OpenLayer,
        ],
        &[Action::Cut, Action::Copy, Action::Paste, Action::Delete],
        &[
            Action::LayerUp,
            Action::LayerDown,
            Action::LayerTop,
            Action::LayerBottom,
        ],
    ];
    widgets::menu_frame(ui, 280.0);
    for (n, group) in ITEMS.iter().enumerate() {
        if n > 0 {
            ui.separator();
        }
        for a in *group {
            let ready = match a {
                Action::Paste => cx.can_paste,
                Action::OpenLayer => matches!(l.kind, mish_core::LayerKind::Comp { .. }),
                Action::Precompose => !l.switches.lock,
                _ => true,
            };
            let keys = cx.keymap.first(*a);
            if widgets::menu_item(ui, tr(a.label_key()), keys, ready).clicked() {
                *cx.run = Some(*a);
                ui.close();
            }
        }
    }
    ui.separator();
    for what in Picker::COLUMNS
        .into_iter()
        .chain([Picker::Label, Picker::Source])
    {
        let fits = match what {
            Picker::Parent | Picker::Label => true,
            Picker::Source => mish_anim::nesting::is_replaceable(l),
            Picker::Blend | Picker::Matte => columns::has_picture(cx.project, l),
        };
        let ready = fits && !l.switches.lock;
        ui.add_enabled_ui(ready, |ui| {
            ui.menu_button(tr(what.name_key()), |ui| {
                menus::menu(ui, st, cx, id, l, what);
            });
        });
    }
}

/// The field over a layer's name while it is edited: Enter or a click elsewhere keeps the
/// new name, Escape the old one.
fn name_field(
    ui: &mut Ui,
    st: &mut TimelineState,
    cx: &mut Ctx<'_>,
    id: Id,
    l: &Layer,
    area: Rect,
    row: &egui::Response,
) {
    let Some(r) = st.renaming.as_mut().filter(|r| r.layer == id) else {
        return;
    };
    r.seen = true;
    let edit = egui::Id::unique(("tl-name", cx.comp_id, id));
    let resp = ui.put(
        area.shrink2(Vec2::new(0.0, 1.0)),
        egui::TextEdit::singleline(&mut r.text)
            .id(edit)
            .font(FontId::proportional(13.0))
            .margin(egui::Margin::symmetric(4, 2)),
    );
    let label = crate::i18n::trf("a11y-rename", &[("name", l.name.clone().into())]);
    crate::focus::name(&resp, &label);
    if std::mem::take(&mut r.fresh) {
        resp.request_focus();
        widgets::select_all(ui, edit, &r.text);
        return;
    }
    if resp.has_focus() {
        return;
    }
    let (enter, escape) = ui.input(|i| {
        (
            i.key_pressed(egui::Key::Enter),
            i.key_pressed(egui::Key::Escape),
        )
    });
    if enter || escape {
        // Back on the row, so that Tab goes on from here.
        row.request_focus();
    }
    finish_rename(st, cx, l, escape);
}

fn finish_rename(st: &mut TimelineState, cx: &mut Ctx<'_>, l: &Layer, keep_old: bool) {
    let Some(r) = st.renaming.take() else {
        return;
    };
    let name = r.text.trim();
    if !keep_old && !name.is_empty() && name != l.name && !l.switches.lock {
        let rename = Command::RenameLayer {
            at: cx.at(r.layer),
            name: name.to_owned(),
        };
        cx.edits.push((rename, None));
    }
}

/// After the rows: a name whose row went out of view is done.
pub(super) fn check_rename(st: &mut TimelineState, cx: &mut Ctx<'_>) {
    let Some(r) = &mut st.renaming else {
        return;
    };
    if std::mem::take(&mut r.seen) {
        return;
    }
    match cx.comp.layers.get(&r.layer) {
        Some(l) => finish_rename(st, cx, l, false),
        None => st.renaming = None,
    }
}

/// Where layers dropped at `y`, in rows from the top, would go: the place in the stack and
/// the row it begins at. A layer and its properties are one block.
pub(super) fn gap_at(rows: &[RowItem], y: f32) -> Option<(usize, usize)> {
    let mut gap = None;
    let mut first = 0;
    for block in rows.chunk_by(|a, b| a.layer == b.layer) {
        let next = first + block.len();
        if y < (first + next) as f32 / 2.0 {
            return Some((block[0].index, first));
        }
        gap = Some((block[0].index + 1, next));
        first = next;
    }
    gap
}

/// Dragging the selected layers up and down: a line shows where they go.
pub(super) fn order_drag(ui: &mut Ui, st: &mut TimelineState, geo: &Geo, y: f32, rows: &[RowItem]) {
    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    let body = geo.body;
    // Near the top and the bottom the list scrolls, faster further out.
    let (top, bottom) = (body.top() + ROW, body.bottom() - ROW);
    let past = (y - bottom).max(0.0) + (y - top).min(0.0);
    let most = (rows.len() as f32 * ROW - body.height()).max(0.0);
    if past != 0.0 && most > 0.0 {
        let dt = ui.input(|i| i.stable_dt).min(0.1);
        let step = past.clamp(-2.0 * ROW, 2.0 * ROW) * 12.0 * dt;
        st.scroll = (st.scroll + step).clamp(0.0, most);
        ui.ctx().request_repaint();
    }
    let Some((_, row)) = gap_at(rows, (y - body.top() + st.scroll) / ROW) else {
        return;
    };
    let at = body.top() + row as f32 * ROW - st.scroll;
    let end = if st.graph.on {
        geo.time.left() - 1.0
    } else {
        body.right()
    };
    let painter = ui.painter().with_clip_rect(body);
    painter.line_segment(
        [pos2(body.left(), at), pos2(end, at)],
        Stroke::new(2.0, widgets::palette(ui).accent),
    );
}

/// The layers were dropped.
pub(super) fn order_drop(
    st: &TimelineState,
    geo: &Geo,
    cx: &mut Ctx<'_>,
    y: f32,
    rows: &[RowItem],
) {
    let Some((gap, _)) = gap_at(rows, (y - geo.body.top() + st.scroll) / ROW) else {
        return;
    };
    let commands = mish_anim::arrange::reorder_layers(cx.comp_id, cx.comp, &st.selected, gap);
    if !commands.is_empty() {
        let reorder = Command::Batch {
            label: "cmd-reorder-layers".into(),
            commands,
        };
        cx.edits.push((reorder, None));
    }
}
