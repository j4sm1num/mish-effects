// SPDX-License-Identifier: GPL-3.0-only
//! Masks, shapes and effects in the list: their rows with what is chosen for them, their menu, and
//! dragging them to another place.

use super::groups::Named;
use super::*;
use crate::effects::Target;
use crate::items::{self, Choice, Set};
use crate::widgets::Marks as _;
use mish_anim::drawing::{self, Item};
use mish_core::drawing::find;

/// Where the names of properties begin in the list, and how much further in those begin that
/// belong to something.
const LEFT: f32 = 96.0;
const STEP: f32 = 12.0;
/// Width of the button with the first choice, the same as that of the fields for values.
const CHOICE: f32 = 132.0;

/// Where a row that is `depth` steps in begins.
pub(super) fn inset(depth: usize) -> f32 {
    // Deep ones stay in the list.
    LEFT + STEP * depth.min(12) as f32
}

impl TimelineState {
    /// Nothing within the layers is selected any more: no keyframe, property, mask, shape or
    /// vertex.
    pub fn clear_parts(&mut self) {
        self.keys.clear();
        self.props.clear();
        self.items.clear();
        self.vertices.clear();
    }

    /// The selected masks and shapes that a layer has.
    pub fn items_of(&self, id: Id, l: &Layer) -> BTreeSet<Item> {
        let own = self.items.iter().filter(|(layer, _)| *layer == id);
        own.map(|(_, i)| *i)
            .filter(|i| drawing::name(l, *i).is_some())
            .collect()
    }

    /// The selected masks and shapes of a composition, by layer.
    pub fn chosen_items<'a>(&self, comp: &'a Comp) -> Vec<(Id, &'a Layer, BTreeSet<Item>)> {
        let layers = comp.layers_in_order();
        layers
            .map(|(id, l)| (id, l, self.items_of(id, l)))
            .filter(|(_, _, items)| !items.is_empty())
            .collect()
    }

    /// Select these masks and shapes of a layer and nothing else. They may be about to be
    /// added; they come into view once they are there.
    pub fn choose_items(&mut self, layer: Id, items: impl IntoIterator<Item = Item>) {
        self.clear_parts();
        self.selected = [layer].into();
        self.anchor = Some(layer);
        self.items = items.into_iter().map(|i| (layer, i)).collect();
        self.reveal_item = self.items.first().copied();
    }

    /// Open what a mask or a shape is in.
    pub(super) fn uncover(&mut self, layer: Id, l: &Layer, item: Item) {
        let group = match item {
            Item::Mask(_) => "prop-masks",
            Item::Effect(_) => "prop-effects",
            Item::Animator(id) => {
                if let Some((a, _)) = drawing::selector(l, id) {
                    self.open.insert((layer, Item::Animator(a.id)));
                }
                "prop-animators"
            }
            Item::Shape(id) => {
                let around = drawing::parents(l, id);
                self.open
                    .extend(around.into_iter().map(|p| (layer, Item::Shape(p))));
                "prop-contents"
            }
        };
        self.closed.remove(&(layer, group));
    }

    /// Show where these properties are.
    pub fn uncover_props<'a>(
        &mut self,
        comp: &Comp,
        paths: impl IntoIterator<Item = (Id, &'a [String])>,
    ) {
        for (layer, path) in paths {
            if let (Some(l), Some(item)) = (comp.layers.get(&layer), Item::of(path)) {
                self.uncover(layer, l, item);
                self.open.insert((layer, item));
            }
        }
    }
}

/// Select a mask or a shape; Shift and the primary key add it or take it away.
pub fn pick(st: &mut TimelineState, layer: Id, item: Item, m: egui::Modifiers) {
    let one = (layer, item);
    if m.shift || m.command {
        st.keys.clear();
        st.props.clear();
        st.vertices.clear();
        if !st.items.remove(&one) {
            st.items.insert(one);
        }
    } else {
        st.clear_parts();
        st.items.insert(one);
        st.selected.clear();
    }
    st.selected.insert(layer);
    st.anchor = Some(layer);
}

/// What a control in the row of `item` is about: all that is selected in the layer, if it is
/// one of them.
fn about(st: &TimelineState, id: Id, l: &Layer, item: Item) -> BTreeSet<Item> {
    let chosen = st.items_of(id, l);
    if chosen.contains(&item) {
        chosen
    } else {
        [item].into()
    }
}

fn change(cx: &mut Ctx<'_>, id: Id, l: &Layer, about: &BTreeSet<Item>, set: Set) {
    let command = items::set(cx.at(id), l, about, set);
    cx.edits.extend(command.map(|c| (c, None)));
}

/// The parts of a row, from the left edge of the list.
pub(super) struct Row<'a> {
    pub layer: Id,
    pub l: &'a Layer,
    pub depth: usize,
    pub r: Rect,
    pub list: Rect,
    /// The properties of the layer.
    pub props: &'a [Named],
}

impl Row<'_> {
    /// Where the controls at the right end.
    pub fn end(&self) -> f32 {
        self.list.right().min(self.list.left() + LIST)
    }

    /// The place of the stopwatch in the row of a property.
    pub fn last(&self) -> Rect {
        let at = pos2(self.end() - 18.0, self.r.center().y);
        Rect::from_center_size(at, Vec2::splat(20.0))
    }

    /// A column of the switches of layers.
    fn column(&self, i: usize) -> Rect {
        let at = pos2(
            self.list.left() + columns::CELL * (i as f32 + 0.5),
            self.r.center().y,
        );
        Rect::from_center_size(at, Vec2::splat(columns::CELL))
    }
}

/// An icon that is a button; `on` is for one that can be on or off.
fn icon_ui(
    ui: &Ui,
    r: Rect,
    id: egui::Id,
    icon: Icon,
    on: Option<bool>,
    enabled: bool,
    label: &str,
) -> egui::Response {
    let p = widgets::palette(ui);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let resp = ui.interact(r, id, sense);
    let hot = enabled && resp.hovered();
    if hot {
        ui.painter()
            .rect_filled(r.shrink(1.0), CornerRadius::same(4), p.hover);
    }
    let tint = match on {
        _ if hot => p.text,
        Some(false) => p.text_faint,
        _ => p.text_dim,
    };
    icons::paint(ui, icon, r.shrink(4.0), tint);
    resp.widget_info(|| match on {
        Some(on) => egui::WidgetInfo::selected(egui::Role::CheckBox, enabled, on, label),
        None => egui::WidgetInfo::labeled(egui::Role::Button, enabled, label),
    });
    resp
}

/// What a control does and to which mask or shape, for screen readers.
fn named(what: &str, name: &str) -> String {
    let args = [("what", what.to_owned().into()), ("name", name.into())];
    crate::i18n::trf("a11y-layer-control", &args)
}

/// The row of a mask or a shape.
pub(super) fn item_ui(
    ui: &mut Ui,
    st: &mut TimelineState,
    cx: &mut Ctx<'_>,
    row: &Row<'_>,
    item: Item,
) {
    let (id, l) = (row.layer, row.l);
    let Some(name) = items::name(l, item) else {
        return;
    };
    let p = widgets::palette(ui);
    let free = !l.switches.lock;
    let comp_id = cx.comp_id;
    let uid = |what: &str| egui::Id::unique(("tl_item", what, comp_id, id, item));
    let cy = row.r.center().y;
    let left = row.list.left() + inset(row.depth);

    let open = st.open.contains(&(id, item));
    let chev = Rect::from_center_size(pos2(left - 8.0, cy), Vec2::splat(16.0));
    let resp = ui.interact(chev, uid("chevron"), Sense::click());
    let icon = if open {
        Icon::ChevronDown
    } else {
        Icon::ChevronRight
    };
    let tint = if resp.hovered() { p.text } else { p.text_dim };
    icons::paint(ui, icon, chev.shrink(2.0), tint);
    resp.widget_info(|| {
        let label = crate::i18n::trf("a11y-expand", &[("name", name.into())]);
        egui::WidgetInfo::selected(egui::Role::CheckBox, true, open, label)
    });
    if resp.clicked() && !st.open.remove(&(id, item)) {
        st.open.insert((id, item));
    }

    let mask = match item {
        Item::Mask(m) => drawing::mask(l, m),
        Item::Shape(_) | Item::Effect(_) | Item::Animator(_) => None,
    };
    let shown = items::is_on(l, item);
    // In the columns that the switches of layers are in.
    if let Some(m) = mask {
        let (icon, r) = if m.locked {
            (Icon::Lock, row.column(3))
        } else {
            (Icon::Unlock, row.column(3))
        };
        let label = named(tr("switch-lock"), name);
        let resp = icon_ui(ui, r, uid("lock"), icon, Some(m.locked), free, &label);
        if resp.on_hover_text(tr("switch-lock")).clicked() {
            change(cx, id, l, &about(st, id, l, item), Set::Locked(!m.locked));
        }
        let label = named(tr("mask-inverted"), name);
        let changes = free && !m.locked;
        let r = row.last();
        let on = Some(m.inverted);
        let resp = icon_ui(ui, r, uid("invert"), Icon::Invert, on, changes, &label);
        if resp.on_hover_text(tr("mask-inverted")).clicked() {
            let about = about(st, id, l, item);
            change(cx, id, l, &about, Set::Inverted(!m.inverted));
        }
    } else {
        let icon = if shown { Icon::Eye } else { Icon::EyeOff };
        let what = tr(items::on_key(item));
        let label = named(what, name);
        let r = row.column(0);
        let resp = icon_ui(ui, r, uid("eye"), icon, Some(shown), free, &label);
        if resp.on_hover_text(what).clicked() {
            change(cx, id, l, &about(st, id, l, item), Set::Visible(!shown));
        }
    }

    if let Item::Animator(a) = item
        && drawing::animator(l, a).is_some()
    {
        let label = named(tr("part-add"), name);
        let r = row.last();
        let resp = icon_ui(ui, r, uid("add"), Icon::Plus, None, free, &label);
        let resp = resp.on_hover_text(tr("part-add"));
        egui::Popup::menu(&resp).show(|ui| animator_menu(ui, st, cx, id, l, Some(a)));
    }

    // The first choice is in the row, the others are in the menu.
    let mut end = row.end() - 36.0;
    if let Some(c) = items::choices(l, item).first() {
        let r = Rect::from_min_max(
            pos2(end - CHOICE, row.r.top() + 2.0),
            pos2(end, row.r.bottom() - 2.0),
        );
        let changes = free && mask.is_none_or(|m| !m.locked);
        let resp = choice_button(ui, r, uid("choice"), c, name, changes);
        egui::Popup::menu(&resp).show(|ui| {
            if let Some(set) = options(ui, c) {
                change(cx, id, l, &about(st, id, l, item), set);
            }
        });
        end = r.left();
    }

    let lead = Rect::from_center_size(pos2(left + 8.0, cy), Vec2::splat(12.0));
    let tint = mask
        .and_then(|m| label_color(m.label))
        .unwrap_or(p.text_dim);
    icons::paint(ui, items::icon(l, item), lead, tint);
    let area = Rect::from_min_max(
        pos2(left, row.r.top()),
        pos2((end - 4.0).max(left + 20.0), row.r.bottom()),
    );
    let color = if shown { p.text } else { p.text_faint };
    let room = area.with_min_x(left + 20.0);
    let cut = widgets::text_in(ui, room, name, FontId::proportional(12.0), color);
    let resp = name_ui(ui, st, cx, row, item, name, area);
    if cut {
        resp.on_hover_text(name);
    }
}

/// The name of a mask or a shape: selecting, dragging, renaming it, and its menu.
fn name_ui(
    ui: &mut Ui,
    st: &mut TimelineState,
    cx: &mut Ctx<'_>,
    row: &Row<'_>,
    item: Item,
    name: &str,
    area: Rect,
) -> egui::Response {
    let (id, l) = (row.layer, row.l);
    let free = !l.switches.lock && drawing::is_free(l, item);
    let selected = st.items.contains(&(id, item));
    let uid = egui::Id::unique(("tl_item_name", cx.comp_id, id, item));
    let resp = ui.interact(area, uid, Sense::click() | Sense::DRAG);
    resp.widget_info(|| egui::WidgetInfo::selected(egui::Role::Row, true, selected, name));
    if resp.double_clicked() && free {
        pick(st, id, item, egui::Modifiers::NONE);
        st.start_rename(id, Some(item), name);
    } else if resp.clicked() {
        pick(st, id, item, ui.input(|i| i.modifiers));
    }
    let taken = resp.drag_started_by(egui::PointerButton::Primary) && free;
    if (taken || resp.secondary_clicked()) && !selected {
        pick(st, id, item, egui::Modifiers::NONE);
    }
    if taken {
        st.drag = Some(Drag::Items { layer: id, item });
    }
    if resp.secondary_clicked() {
        // The menu is about masks and shapes, not about what is selected in them.
        st.keys.clear();
        st.props.clear();
        st.vertices.clear();
    }
    resp.context_menu(|ui| menu(ui, st, cx, id, l, item));
    let field = area.with_min_x(area.left() + 16.0);
    arrange::name_field(ui, st, cx, (id, l, Some(item)), name, field, &resp);
    resp
}

/// A button that shows what is chosen and opens a list.
fn choice_button(
    ui: &Ui,
    r: Rect,
    id: egui::Id,
    c: &Choice,
    name: &str,
    enabled: bool,
) -> egui::Response {
    let p = widgets::palette(ui);
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let resp = ui.interact(r, id, sense);
    let hot = enabled && resp.hovered();
    let bg = if hot { p.hover } else { p.raised };
    ui.painter().rect_filled(r, CornerRadius::same(3), bg);
    let color = if enabled { p.text } else { p.text_faint };
    let room = Rect::from_x_y_ranges(r.left() + 6.0..=r.right() - 14.0, r.y_range());
    let text = c.text();
    let cut = widgets::text_in(ui, room, text, FontId::proportional(11.0), color);
    let at = pos2(r.right() - 9.0, r.center().y);
    let at = Rect::from_center_size(at, Vec2::splat(9.0));
    icons::paint(ui, Icon::ChevronDown, at, p.text_dim);
    resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::ComboBox, enabled, named(tr(c.name), name))
    });
    let resp = resp.on_hover_text(tr(c.name));
    if cut { resp.on_hover_text(text) } else { resp }
}

/// The options of a choice, the present one marked.
fn options(ui: &mut Ui, c: &Choice) -> Option<Set> {
    ui.set_min_width(160.0);
    let mut chosen = None;
    for (key, set) in &c.options {
        if ui.choice(c.now == *set, tr(key)).clicked() {
            chosen = Some(*set);
            ui.close();
        }
    }
    chosen
}

/// What can be done with the selected masks and shapes.
fn menu(ui: &mut Ui, st: &mut TimelineState, cx: &mut Ctx<'_>, id: Id, l: &Layer, item: Item) {
    const EDIT: [Action; 6] = [
        Action::RenameLayer,
        Action::Duplicate,
        Action::Cut,
        Action::Copy,
        Action::Paste,
        Action::Delete,
    ];
    const MOVE: [(Action, &str); 4] = [
        (Action::LayerUp, "part-up"),
        (Action::LayerDown, "part-down"),
        (Action::LayerTop, "part-top"),
        (Action::LayerBottom, "part-bottom"),
    ];
    let free = !l.switches.lock && drawing::is_free(l, item);
    widgets::menu_frame(ui, 260.0);
    let mut entry = |ui: &mut Ui, a: Action, key: &str, ready: bool| {
        if widgets::menu_item(ui, tr(key), cx.keymap.first(a), ready).clicked() {
            *cx.run = Some(a);
            ui.close();
        }
    };
    for a in EDIT {
        let (key, ready) = match a {
            Action::RenameLayer => ("part-rename", free),
            Action::Copy => (a.label_key(), true),
            Action::Paste => (a.label_key(), cx.can_paste),
            _ => (a.label_key(), free),
        };
        entry(ui, a, key, ready);
    }
    ui.separator();
    for (a, key) in MOVE {
        entry(ui, a, key, free);
    }
    if let Item::Shape(shape) = item {
        let group = find(&l.shapes, shape).is_some_and(|s| s.items().is_some());
        for (a, ready) in [(Action::GroupShapes, free), (Action::UngroupShapes, group)] {
            entry(ui, a, a.label_key(), ready && free);
        }
        let figures = crate::drawing::convert::can(l, &[item].into());
        let a = Action::ShapesToPaths;
        entry(ui, a, a.label_key(), figures && free);
    }
    ui.separator();
    if let Item::Effect(_) = item {
        let a = Action::SavePreset;
        entry(ui, a, a.label_key(), true);
        return;
    }
    let of = about(st, id, l, item);
    let mut set = None;
    ui.add_enabled_ui(free, |ui| {
        if let Item::Animator(a) = item {
            ui.menu_button(tr("part-add"), |ui| {
                animator_menu(ui, st, cx, id, l, Some(a));
            });
        }
        if let Item::Shape(shape) = item {
            ui.menu_button(tr("part-add"), |ui| {
                if let Some(kind) = items::add_menu(ui) {
                    add(st, cx, id, l, Some(shape), kind);
                }
            });
        }
        for c in items::choices(l, item) {
            ui.menu_button(tr(c.name), |ui| set = set.or(options(ui, &c)));
        }
        if let Item::Mask(m) = item
            && let Some(m) = drawing::mask(l, m)
        {
            let mut inverted = m.inverted;
            if ui.check(&mut inverted, tr("mask-inverted")).clicked() {
                set = Some(Set::Inverted(inverted));
                ui.close();
            }
            ui.menu_button(tr("column-label"), |ui| {
                set = set.or(menus::label_chips(ui, m.label).map(Set::Label));
            });
        }
        path_menu(ui, cx, id, l, item);
    });
    if let Some(set) = set {
        change(cx, id, l, &of, set);
    }
}

/// For something with a path of its own: whether it is closed.
fn path_menu(ui: &mut Ui, cx: &mut Ctx<'_>, id: Id, l: &Layer, item: Item) {
    let path = item.prop(props::PATH);
    let Some(prop) = l.props.get(&path) else {
        return;
    };
    let tau = layer_time(l, cx.fr().frame_to_time(*cx.frame));
    let mish_core::Value::Path(now) = mish_anim::value_at(prop, tau) else {
        return;
    };
    let mut closed = now.closed;
    let enough = now.vertices.len() > 1;
    let check = ui.check_if(enough, &mut closed, tr("part-closed"));
    if check.clicked() {
        let prop = crate::drawing::edit::everywhere(prop, |p| p.closed = closed);
        let close = Command::SetProperty {
            at: cx.at(id),
            path,
            prop,
        };
        cx.edits.push((close, None));
        ui.close();
    }
}

/// Add a shape and select it.
fn add(
    st: &mut TimelineState,
    cx: &mut Ctx<'_>,
    id: Id,
    l: &Layer,
    near: Option<Id>,
    kind: mish_core::drawing::ShapeKind,
) {
    let next = cx.project.peek_id();
    let (command, item) = items::add_shape(next, cx.at(id), l, near, kind, cx.style);
    cx.edits.push((command, None));
    st.choose_items(id, [item]);
}

/// The list of what can be added to an animator, or to the text, and adding it.
fn animator_menu(
    ui: &mut Ui,
    st: &mut TimelineState,
    cx: &mut Ctx<'_>,
    id: Id,
    l: &Layer,
    near: Option<Id>,
) {
    let Some(new) = crate::animators::menu(ui, l, near) else {
        return;
    };
    let tau = layer_time(l, cx.fr().frame_to_time(*cx.frame));
    let next = cx.project.peek_id();
    let made = crate::animators::add(next, cx.at(id), l, near, new, tau);
    if let Some((command, item)) = made {
        cx.edits.push((command, None));
        st.choose_items(id, [item]);
        st.open.insert((id, item));
        if let Some(a) = near {
            st.open.insert((id, Item::Animator(a)));
        }
    }
}

/// The button at the end of the row of the masks or of the shapes: another one.
pub(super) fn add_ui(
    ui: &mut Ui,
    st: &mut TimelineState,
    cx: &mut Ctx<'_>,
    row: &Row<'_>,
    name: &'static str,
) {
    let (id, l) = (row.layer, row.l);
    let free = !l.switches.lock;
    let masks = name == "prop-masks";
    let effects = name == "prop-effects";
    let tip = tr(match name {
        "prop-masks" => "mask-new",
        "prop-effects" => "effects-add",
        "prop-animators" => "animator-add",
        _ => "part-add",
    });
    let uid = egui::Id::unique(("tl_item_add", cx.comp_id, id, name));
    let label = named(tip, &l.name);
    let resp = icon_ui(ui, row.last(), uid, Icon::Plus, None, free, &label).on_hover_text(tip);
    if effects {
        egui::Popup::menu(&resp).show(|ui| {
            let picture = columns::has_picture(cx.project, l);
            if let Some(n) = crate::effects::menu(ui, picture) {
                let to = Target {
                    layer: id,
                    index: None,
                };
                *cx.apply = Some((crate::effects::What::Effect(n.of.id), to));
            }
        });
    } else if name == "prop-animators" {
        egui::Popup::menu(&resp).show(|ui| animator_menu(ui, st, cx, id, l, None));
    } else if !masks {
        egui::Popup::menu(&resp).show(|ui| {
            if let Some(kind) = items::add_menu(ui) {
                add(st, cx, id, l, None, kind);
            }
        });
    } else if resp.clicked() {
        if !st.selected.contains(&id) || st.selected.len() > 1 {
            st.choose([id]);
        }
        *cx.run = Some(Action::NewMask);
    }
}

/// Keyframes of what is in a closed mask or shape, as small marks.
pub(super) fn marks(ui: &Ui, geo: &Geo, cx: &Ctx<'_>, row: &Row<'_>, item: Item, time: Rect) {
    let inside: BTreeSet<Item> = match item {
        Item::Mask(_) | Item::Effect(_) => [item].into(),
        Item::Animator(id) => match drawing::animator(row.l, id) {
            Some(a) => a.ids().map(Item::Animator).collect(),
            None => [item].into(),
        },
        Item::Shape(id) => {
            let all = find(&row.l.shapes, id)
                .map(|s| s.walk())
                .unwrap_or_default();
            all.iter().map(|s| Item::Shape(s.id)).collect()
        }
    };
    let own = row.props.iter().filter(|(_, path)| {
        let of = Item::of(path);
        of.is_some_and(|i| inside.contains(&i))
    });
    let color = widgets::palette(ui).text_faint;
    let painter = ui.painter().with_clip_rect(row.r.intersect(time));
    for prop in own.filter_map(|(_, path)| row.l.props.get(path)) {
        for k in &prop.keys {
            let frame = cx.fr().time_to_frame(comp_time(row.l, k.time));
            let at = pos2(geo.x_of(frame as f64), row.r.center().y);
            painter.circle_filled(at, 2.0, color);
        }
    }
}

/// Where dragged masks or shapes go.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Place {
    Mask(usize),
    Shape(Option<Id>, usize),
    Effect(usize),
    Animator(usize),
}

/// How that is shown: a line above a row, or a group that takes them in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Mark {
    Line { row: usize, depth: usize },
    Into { row: usize },
}

/// Where something dropped at `y`, in rows from the top, would go.
pub(super) fn place_at(
    rows: &[RowItem],
    layer: Id,
    l: &Layer,
    props: &[Named],
    item: Item,
    y: f32,
) -> Option<(Place, Mark)> {
    let n = y.max(0.0) as usize;
    let part = y - n as f32;
    let row = rows.get(n).filter(|r| r.layer == layer)?;
    let (over, on_head) = match &row.kind {
        RowKind::Item(i) => (*i, true),
        RowKind::Prop(i) => (Item::of(&props.get(*i)?.1)?, false),
        _ => return None,
    };
    let head = |r: &RowItem| r.layer == layer && r.kind == RowKind::Item(over);
    let first = rows.iter().position(head)?;
    let depth = rows[first].depth;
    // The row after all that is in it.
    let inside = |r: &&RowItem| r.layer == layer && r.depth > depth;
    let next = first + 1 + rows[first + 1..].iter().take_while(inside).count();
    let above = on_head && part < 0.5;
    let line = |row| Mark::Line { row, depth };
    let mark = if above { line(first) } else { line(next) };
    match (item, over) {
        (Item::Mask(_), Item::Mask(m)) => {
            let i = l.masks.iter().position(|x| x.id == m)?;
            Some((Place::Mask(i + usize::from(!above)), mark))
        }
        (Item::Effect(_), Item::Effect(e)) => {
            let i = l.effects.iter().position(|x| x.id == e)?;
            Some((Place::Effect(i + usize::from(!above)), mark))
        }
        (Item::Animator(moved), Item::Animator(a)) => {
            // Selectors change places with the keys, and are no place for an animator.
            drawing::animator(l, moved)?;
            let i = l.animators.iter().position(|x| x.id == a)?;
            Some((Place::Animator(i + usize::from(!above)), mark))
        }
        (Item::Shape(_), Item::Shape(s)) => {
            let group = find(&l.shapes, s)?.items().is_some();
            if on_head && group && (0.3..0.7).contains(&part) {
                return Some((Place::Shape(Some(s), 0), Mark::Into { row: first }));
            }
            // Right under the head of an open group is its top.
            let opened = rows.get(first + 1).is_some_and(|r| inside(&r));
            if on_head && !above && group && opened {
                let depth = depth + 1;
                let row = first + 1;
                return Some((Place::Shape(Some(s), 0), Mark::Line { row, depth }));
            }
            let (parent, i) = drawing::place(l, s)?;
            Some((Place::Shape(parent, i + usize::from(!above)), mark))
        }
        _ => None,
    }
}

/// An effect dragged here from its panel: the layer under the pointer is marked and gets it,
/// among its effects where they are shown.
pub(super) fn effect_drop(
    ui: &Ui,
    st: &TimelineState,
    geo: &Geo,
    cx: &mut Ctx<'_>,
    rows: &[RowItem],
) {
    let Some((what, q, dropped)) = crate::effects::dragged_over(ui, geo.body) else {
        return;
    };
    let y = (q.y - geo.body.top() + st.scroll) / ROW;
    let Some(row) = rows.get(y.max(0.0) as usize) else {
        return;
    };
    let layer = row.layer;
    let Some(l) = cx.comp.layers.get(&layer) else {
        return;
    };
    if l.switches.lock || !crate::effects::fits(cx.project, l, Some(what)) {
        ui.ctx().set_cursor_icon(egui::CursorIcon::NotAllowed);
        return;
    }
    let props = all_props(l);
    let near = l.effects.front().map(|e| Item::Effect(e.id));
    let place = near.and_then(|item| place_at(rows, layer, l, &props, item, y));
    let top = |row: usize| geo.body.top() + row as f32 * ROW - st.scroll;
    let painter = ui.painter().with_clip_rect(geo.body);
    let stroke = Stroke::new(2.0, widgets::palette(ui).accent);
    let index = match place {
        Some((Place::Effect(i), Mark::Line { row, depth })) => {
            let left = geo.body.left() + inset(depth) - 8.0;
            painter.hline(left..=geo.time.left() - 1.0, top(row), stroke);
            Some(i)
        }
        _ => {
            let own = |r: &RowItem| r.layer == layer;
            let first = rows.iter().position(own).unwrap_or(0);
            let r = Rect::from_min_max(
                pos2(geo.body.left(), top(first)),
                pos2(geo.time.left() - 1.0, top(first + 1)),
            );
            let kind = egui::StrokeKind::Inside;
            painter.rect_stroke(r.shrink(1.0), CornerRadius::same(3), stroke, kind);
            None
        }
    };
    if dropped {
        *cx.apply = Some((what, Target { layer, index }));
    }
}

/// Dragging masks or shapes: shows where they would go, and moves them there at the end.
#[allow(clippy::too_many_arguments)]
pub(super) fn items_drag(
    ui: &mut Ui,
    st: &mut TimelineState,
    geo: &Geo,
    cx: &mut Ctx<'_>,
    rows: &[RowItem],
    (layer, item): (Id, Item),
    y: f32,
    dropped: bool,
) {
    let Some(l) = cx.comp.layers.get(&layer) else {
        return;
    };
    ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    if !dropped {
        arrange::scroll_near_edge(ui, st, geo, y, rows.len());
    }
    let at = (y - geo.body.top() + st.scroll) / ROW;
    let Some((place, mark)) = place_at(rows, layer, l, &all_props(l), item, at) else {
        return;
    };
    let chosen = st.items_of(layer, l);
    let (label, commands) = match place {
        Place::Mask(i) => ("cmd-mask", drawing::move_masks(cx.at(layer), l, &chosen, i)),
        Place::Shape(parent, i) => {
            let moves = drawing::move_into(cx.at(layer), l, &chosen, parent, i);
            ("cmd-shape", moves)
        }
        Place::Effect(i) => {
            let moves = drawing::move_effects(cx.at(layer), l, &chosen, i);
            ("cmd-effect", moves)
        }
        Place::Animator(i) => {
            let moves = drawing::move_animators(cx.at(layer), l, &chosen, i);
            ("cmd-animator", moves)
        }
    };
    // Where they are already, or inside of one of them.
    if commands.is_empty() {
        return;
    }
    if dropped {
        st.reveal_item = Some((layer, item));
        let label = label.into();
        cx.edits.push((Command::Batch { label, commands }, None));
        return;
    }
    let y = |row: usize| geo.body.top() + row as f32 * ROW - st.scroll;
    let right = geo.time.left() - 1.0;
    let painter = ui.painter().with_clip_rect(geo.body);
    let stroke = Stroke::new(2.0, widgets::palette(ui).accent);
    match mark {
        Mark::Line { row, depth } => {
            let left = geo.body.left() + inset(depth) - 8.0;
            painter.line_segment([pos2(left, y(row)), pos2(right, y(row))], stroke);
        }
        Mark::Into { row } => {
            let left = geo.body.left() + inset(rows[row].depth) - 12.0;
            let r = Rect::from_min_max(pos2(left, y(row)), pos2(right, y(row + 1)));
            painter.rect_stroke(
                r.shrink(1.0),
                CornerRadius::same(3),
                stroke,
                egui::StrokeKind::Inside,
            );
        }
    }
}
