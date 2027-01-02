// SPDX-License-Identifier: GPL-3.0-only
//! The Project panel: footage, compositions and folders as a tree. Items are found by name,
//! dragged into folders, renamed in place and deleted.

use crate::actions::{Action, Keymap};
use crate::bin::{self, Bin, Heirs, Press};
use crate::gone::Gone;
use crate::i18n::{tr, trf};
use crate::icons::{self, Icon};
use crate::panels::{Request, fps, timecode};
use crate::proxies::{self, Proxies};
use crate::timeline::Edit;
use crate::widgets::{self, Lead, ROW, Row};
use egui::{CornerRadius, FontId, Rect, Sense, Stroke, Ui, Vec2, pos2};
use mish_core::project::{Item, ItemKind};
use mish_core::{Command, Id, LayerRef, Project};
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// What the panel remembers between frames.
#[derive(Debug, Default)]
pub struct ProjectState {
    pub selected: BTreeSet<Id>,
    /// The item chosen last; a range starts here.
    anchor: Option<Id>,
    pub search: String,
    /// Folders that are folded; a new one is open.
    closed: HashSet<Id>,
    renaming: Option<Rename>,
    /// The selected items are being dragged.
    dragging: bool,
    /// Bring this item into view.
    reveal: Option<Id>,
    /// Who gets the focus from a row that is deleted.
    heirs: Heirs<Id>,
}

/// An item's name while it is edited in its row.
#[derive(Clone, Debug)]
struct Rename {
    item: Id,
    text: String,
    /// The field has not been shown yet.
    fresh: bool,
    /// The row was drawn in this frame.
    seen: bool,
}

/// A row of the tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TreeRow {
    pub item: Id,
    pub depth: usize,
    /// `Some(open)` for folders.
    pub fold: Option<bool>,
}

impl ProjectState {
    /// Select these items and nothing else.
    pub fn choose(&mut self, items: impl IntoIterator<Item = Id>) {
        self.selected = items.into_iter().collect();
        self.anchor = self.selected.last().copied();
        self.reveal = self.anchor;
    }

    /// The one item that things are done with: the one chosen last.
    pub fn main(&self) -> Option<Id> {
        let last = self.anchor.filter(|a| self.selected.contains(a));
        last.or_else(|| self.selected.first().copied())
    }

    /// The folder that new items go into: the selected one, or the one the selected item
    /// is in.
    pub fn folder(&self, p: &Project) -> Option<Id> {
        let id = self.main()?;
        let it = p.items.get(&id)?;
        match it.kind {
            ItemKind::Folder => Some(id),
            _ => it.parent,
        }
    }

    /// Edit the name of an item in its row, which comes into view.
    pub fn rename(&mut self, p: &Project, item: Id) {
        let Some(it) = p.items.get(&item) else { return };
        // Asked for again while it is being typed: go on.
        if self.renaming.as_ref().is_some_and(|r| r.item == item) {
            return;
        }
        if !self.rows(p).iter().any(|r| r.item == item) {
            self.search.clear();
            let mut up = it.parent;
            while let Some(f) = up {
                self.closed.remove(&f);
                up = p.items.get(&f).and_then(|f| f.parent);
            }
        }
        self.reveal = Some(item);
        self.renaming = Some(Rename {
            item,
            text: it.name.clone(),
            fresh: true,
            seen: false,
        });
    }

    /// The rows from the top: folders first, then by name. While searching, the items whose
    /// names have the text, with the folders they are in.
    pub fn rows(&self, p: &Project) -> Vec<TreeRow> {
        let query = self.search.trim().to_lowercase();
        let mut found: HashSet<Id> = HashSet::new();
        if !query.is_empty() {
            for (id, it) in p.items.iter() {
                if it.name.to_lowercase().contains(&query) {
                    let mut up = Some(*id);
                    // A folder already there has brought the ones above it.
                    while let Some(i) = up
                        && found.insert(i)
                    {
                        up = p.items.get(&i).and_then(|i| i.parent);
                    }
                }
            }
        }
        let mut inside: BTreeMap<Option<Id>, Vec<(Id, &Item)>> = BTreeMap::new();
        for (id, it) in p.items.iter() {
            if query.is_empty() || found.contains(id) {
                inside.entry(it.parent).or_default().push((*id, it));
            }
        }
        for items in inside.values_mut() {
            items.sort_by_cached_key(|(id, it)| {
                let folder = matches!(it.kind, ItemKind::Folder);
                (!folder, it.name.to_lowercase(), *id)
            });
        }
        let mut out = Vec::new();
        self.add_rows(&inside, None, 0, !query.is_empty(), &mut out);
        out
    }

    fn add_rows(
        &self,
        inside: &BTreeMap<Option<Id>, Vec<(Id, &Item)>>,
        parent: Option<Id>,
        depth: usize,
        all_open: bool,
        out: &mut Vec<TreeRow>,
    ) {
        for (id, it) in inside.get(&parent).into_iter().flatten() {
            let folder = matches!(it.kind, ItemKind::Folder);
            let open = all_open || !self.closed.contains(id);
            out.push(TreeRow {
                item: *id,
                depth,
                fold: folder.then_some(open),
            });
            if folder && open {
                self.add_rows(inside, Some(*id), depth + 1, all_open, out);
            }
        }
    }

    fn toggle(&mut self, folder: Id) {
        if !self.closed.remove(&folder) {
            self.closed.insert(folder);
        }
    }

    /// A click on a row: Shift selects up to it, the primary key adds or removes it.
    fn click(&mut self, id: Id, rows: &[TreeRow], m: egui::Modifiers) {
        let place = |id: Id| rows.iter().position(|r| r.item == id);
        if m.shift
            && let (Some(a), Some(b)) = (self.anchor.and_then(place), place(id))
        {
            let range = rows[a.min(b)..=a.max(b)].iter();
            self.selected = range.map(|r| r.item).collect();
        } else if m.command {
            if !self.selected.remove(&id) {
                self.selected.insert(id);
            }
            self.anchor = Some(id);
        } else {
            self.selected = BTreeSet::from([id]);
            self.anchor = Some(id);
        }
    }
}

/// True if `item` is `folder` or lies inside it.
fn within(p: &Project, item: Id, folder: Id) -> bool {
    let mut up = Some(item);
    while let Some(i) = up {
        if i == folder {
            return true;
        }
        up = p.items.get(&i).and_then(|i| i.parent);
    }
    false
}

/// The items to move so that all of `items` get into `folder`: not what a chosen folder
/// brings along, nor what is there already. None if a folder would go into itself.
pub fn moves(p: &Project, items: &BTreeSet<Id>, folder: Option<Id>) -> Option<Vec<Command>> {
    if let Some(f) = folder
        && items.iter().any(|i| within(p, f, *i))
    {
        return None;
    }
    let brought = |it: &Item| {
        it.parent
            .is_some_and(|up| items.iter().any(|i| within(p, up, *i)))
    };
    let commands = items.iter().filter_map(|id| {
        let it = p.items.get(id)?;
        (!brought(it) && it.parent != folder).then_some(Command::MoveItem {
            id: *id,
            parent: folder,
        })
    });
    Some(commands.collect())
}

/// What deleting items takes.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Deletion {
    pub commands: Vec<Command>,
    /// Items that go, with what is in the folders.
    pub items: usize,
    /// Layers of the compositions that stay, which show these items and go as well.
    pub layers: usize,
}

/// Delete items, everything in their folders, and the layers that show any of it.
pub fn deletion(p: &Project, chosen: &BTreeSet<Id>) -> Deletion {
    let gone: BTreeSet<Id> = p
        .items
        .keys()
        .filter(|i| chosen.iter().any(|c| within(p, **i, *c)))
        .copied()
        .collect();
    let mut commands = Vec::new();
    let mut layers = 0;
    for (comp, _, c) in p.comps().filter(|(id, _, _)| !gone.contains(id)) {
        for (layer, l) in c.layers.iter() {
            if l.kind.source_item().is_some_and(|i| gone.contains(&i)) {
                let at = LayerRef {
                    comp,
                    layer: *layer,
                };
                if l.switches.lock {
                    commands.push(Command::SetSwitch {
                        at,
                        switch: mish_core::layer::Switch::Lock,
                        on: false,
                    });
                }
                commands.push(Command::RemoveLayer { at });
                layers += 1;
            }
        }
    }
    // A composition goes before what it shows, a folder after what is in it.
    let mut order = Vec::new();
    let mut seen = HashSet::new();
    for id in &gone {
        shown_last(p, *id, &gone, &mut seen, &mut order);
    }
    order.reverse();
    let (folders, others): (Vec<Id>, Vec<Id>) = order
        .into_iter()
        .partition(|i| matches!(p.items.get(i).map(|i| &i.kind), Some(ItemKind::Folder)));
    let mut folders: Vec<(usize, Id)> = folders.into_iter().map(|f| (depth(p, f), f)).collect();
    folders.sort_by_key(|(d, _)| std::cmp::Reverse(*d));
    let all = others
        .into_iter()
        .chain(folders.into_iter().map(|(_, f)| f));
    commands.extend(all.map(|id| Command::RemoveItem { id }));
    Deletion {
        commands,
        items: gone.len(),
        layers,
    }
}

/// What `id` shows, then `id` itself.
fn shown_last(p: &Project, id: Id, gone: &BTreeSet<Id>, seen: &mut HashSet<Id>, out: &mut Vec<Id>) {
    if !gone.contains(&id) || !seen.insert(id) {
        return;
    }
    if let Some(c) = p.comp(id) {
        for i in c.layers.values().filter_map(|l| l.kind.source_item()) {
            shown_last(p, i, gone, seen, out);
        }
    }
    out.push(id);
}

fn depth(p: &Project, id: Id) -> usize {
    let up = |i: &Id| p.items.get(i).and_then(|i| i.parent);
    std::iter::successors(Some(id), up).count()
}

/// What the panel works with.
pub struct Ctx<'a> {
    pub project: &'a Project,
    pub active: &'a mut Option<Id>,
    pub requests: &'a mut Vec<Request>,
    pub edits: &'a mut Vec<Edit>,
    pub keymap: &'a Keymap,
    pub gone: &'a Gone,
    pub proxies: &'a Proxies,
}

pub fn show(ui: &mut Ui, st: &mut ProjectState, cx: &mut Ctx<'_>) {
    st.selected.retain(|i| cx.project.items.contains_key(i));
    toolbar(ui, st, cx);
    if cx.project.items.is_empty() {
        let asked = widgets::empty_with(
            ui,
            Icon::Folder,
            tr("empty-project"),
            tr("empty-project-hint"),
            cx.keymap,
            &[Action::Import, Action::NewComp],
            None,
        );
        cx.requests.extend(asked.map(Request::Run));
        return;
    }
    // After the list: something new before it would give the rows other ids, and an open
    // menu would close.
    let mut line = ui.available_rect_before_wrap();
    let lost = cx.gone.count(cx.project);
    let fonts = cx.gone.fonts();
    let lines = u8::from(lost > 0) + u8::from(!fonts.is_empty());
    let taken = MISSING * f32::from(lines);
    line.min.y = line.max.y - taken;
    list(ui, st, cx, taken);
    let (above, below) = line.split_top_bottom_at_y(line.max.y - MISSING);
    if lost > 0 {
        let text = trf("project-missing", &[("n", (lost as i64).into())]);
        let line = if fonts.is_empty() { below } else { above };
        if missing(ui, line, &text, tr("project-missing-find"), &text) {
            cx.requests.push(Request::Run(Action::FindMissing));
        }
    }
    if !fonts.is_empty() {
        let text = trf(
            "project-fonts-missing",
            &[("n", (fonts.len() as i64).into())],
        );
        let names: Vec<&str> = fonts.iter().map(String::as_str).collect();
        if missing(
            ui,
            below,
            &text,
            tr("project-fonts-show"),
            &names.join("\n"),
        ) {
            cx.requests.push(Request::ShowMissingFonts);
        }
    }
}

/// The rows, without the `taken` points at the bottom.
fn list(ui: &mut Ui, st: &mut ProjectState, cx: &mut Ctx<'_>, taken: f32) {
    let rows = st.rows(cx.project);
    if rows.is_empty() {
        widgets::empty(ui, Icon::Search, tr("project-nothing-found"), "");
        return;
    }
    let mut area = ui.available_rect_before_wrap();
    area.max.y -= taken;
    egui::ScrollArea::vertical()
        .max_height(area.height())
        .auto_shrink([false, false])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            let mut places = Vec::with_capacity(rows.len());
            let heir = st.heirs.take(ui, |id| rows.iter().any(|r| r.item == *id));
            for (n, r) in rows.iter().enumerate() {
                places.push(row(ui, st, cx, r, n, &rows));
            }
            if let Some(item) = heir {
                bin::focus(ui, bin_id(item));
            }
            st.heirs.among(rows.iter().map(|r| r.item));
            // Below the rows: a click selects nothing, and the menu makes a folder.
            let rest = ui.available_size().max(Vec2::new(0.0, ROW));
            let (free, r) = ui.allocate_exact_size(rest, Sense::CLICK);
            // To the very edge of the panel, which keeps its content off it.
            let free = free.intersect(area);
            let floor = if taken > 0.0 { 0.0 } else { 8.0 };
            widgets::person(ui, free.with_max_y(free.bottom() + floor));
            if r.clicked() {
                st.selected.clear();
            }
            r.context_menu(|ui| {
                widgets::menu_frame(ui, 260.0);
                new_items(ui, cx);
            });
            drag(ui, st, cx, &rows, &places, area);
            crate::focus::follow(ui);
        });
    // A name whose row is not there any more is done.
    if let Some(r) = &mut st.renaming
        && !std::mem::take(&mut r.seen)
    {
        finish_rename(st, cx, false);
    }
}

/// The least room for the search. If the buttons leave less, there is one with a menu.
const SEARCH: f32 = 96.0;

/// The search field, and buttons for a new folder and import.
fn toolbar(ui: &mut Ui, st: &mut ProjectState, cx: &mut Ctx<'_>) {
    let p = widgets::palette(ui);
    let inner = egui::Margin::symmetric(8, 4);
    egui::Frame::new().inner_margin(inner).show(ui, |ui| {
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
            icons::paint(ui, Icon::Search, r.shrink(1.0), p.text_dim);
            let hint = tr("project-search");
            // A small button and the gap next to it.
            const BUTTON: f32 = 28.0;
            let room = ui.available_width();
            let narrow = room - 3.0 * BUTTON < SEARCH;
            let buttons = if narrow { BUTTON } else { 3.0 * BUTTON };
            let field = egui::TextEdit::singleline(&mut st.search)
                .hint_text(hint)
                .desired_width((room - buttons).max(40.0));
            let r = ui.add(field);
            crate::focus::name(&r, hint);
            if r.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Escape)) {
                st.search.clear();
            }
            if !st.search.is_empty() {
                let clear = tr("project-search-clear");
                if widgets::icon_button_small(ui, Icon::Close, clear).clicked() {
                    st.search.clear();
                    // The next search can be typed at once.
                    r.request_focus();
                }
            } else if narrow {
                let add = widgets::icon_button_small(ui, Icon::Plus, tr("project-add"));
                egui::Popup::menu(&add).show(|ui| {
                    widgets::menu_frame(ui, 260.0);
                    new_items(ui, cx);
                });
            }
            if narrow {
                return;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                for (icon, a) in [
                    (Icon::Plus, Action::Import),
                    (Icon::Folder, Action::NewFolder),
                ] {
                    if widgets::icon_button_small(ui, icon, tr(a.label_key())).clicked() {
                        cx.requests.push(Request::Run(a));
                    }
                }
            });
        });
    });
}

/// Room for the button that deletes, at the end of a row.
const BIN: f32 = 24.0;

/// Height of the line about missing files.
const MISSING: f32 = 34.0;

/// Says that files are not there, and offers to look for them. At the bottom: it comes up
/// by itself, and above the list it would move the rows away from under the mouse.
fn missing(ui: &mut Ui, line: egui::Rect, text: &str, button: &str, tip: &str) -> bool {
    let p = widgets::palette(ui);
    let mut clicked = false;
    let mut below = ui.new_child(egui::UiBuilder::new().max_rect(line));
    let inner = egui::Margin::symmetric(8, 4);
    egui::Frame::new()
        .inner_margin(inner)
        .show(&mut below, |ui| {
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                icons::paint(ui, Icon::Warning, r.shrink(1.0), p.warn);
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    clicked = ui.button(button).clicked();
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        widgets::label(ui, text, 13.0, p.warn).on_hover_text(tip);
                    });
                });
            });
        });
    clicked
}

fn detail(it: &Item, gone: &Gone) -> String {
    let text = facts(it);
    match &it.kind {
        ItemKind::Footage(f) if gone.is_gone(f) => tr("project-file-missing").to_owned(),
        ItemKind::Footage(f) if f.use_proxy => format!("{}  {text}", tr("project-proxy")),
        _ => text,
    }
}

fn facts(it: &Item) -> String {
    match &it.kind {
        ItemKind::Folder => String::new(),
        ItemKind::Comp(c) => {
            let s = &c.settings;
            let rate = s.frame_rate.as_f64();
            let time = timecode(s.duration_frames(), rate);
            format!("{}×{}  {}  {time}", s.width, s.height, fps(rate))
        }
        ItemKind::Footage(f) => match &f.meta {
            Some(m) if m.still => format!("{}×{}", m.width, m.height),
            Some(m) if m.has_video => {
                let rate = f.rate().unwrap_or(m.frame_rate);
                format!("{}×{}  {}", m.width, m.height, fps(rate.as_f64()))
            }
            Some(m) if m.has_audio => tr("footage-audio").to_owned(),
            _ => String::new(),
        },
    }
}

/// The button that deletes an item.
fn bin_id(item: Id) -> egui::Id {
    egui::Id::unique(("item-bin", item))
}

/// One item; returns where its row is.
fn row(
    ui: &mut Ui,
    st: &mut ProjectState,
    cx: &mut Ctx<'_>,
    r: &TreeRow,
    n: usize,
    rows: &[TreeRow],
) -> Rect {
    let p = cx.project;
    let Some(it) = p.items.get(&r.item) else {
        return Rect::NOTHING;
    };
    let id = r.item;
    let resp = Row {
        depth: r.depth,
        fold: r.fold,
        lead: Lead::Icon(match (&it.kind, r.fold) {
            (ItemKind::Folder, Some(false)) => Icon::Folder,
            (ItemKind::Folder, _) => Icon::FolderOpen,
            (ItemKind::Comp(_), _) => Icon::Comp,
            (ItemKind::Footage(f), _) if cx.gone.is_gone(f) => Icon::Warning,
            (ItemKind::Footage(_), _) => Icon::Footage,
        }),
        name: &it.name,
        detail: &detail(it, cx.gone),
        selected: st.selected.contains(&id),
        open: *cx.active == Some(id),
        alternate: n % 2 == 1,
        kept: BIN,
    }
    .show(ui);
    let rect = resp.rect;
    let mut resp = resp.interact(Sense::DRAG);
    // There may be thousands of items: those that are scrolled away have none.
    if ui.is_rect_visible(rect) {
        let label = || {
            let what = ("what", tr("action-delete").to_owned().into());
            trf(
                "a11y-layer-control",
                &[what, ("name", it.name.clone().into())],
            )
        };
        let bin = Bin {
            id: bin_id(id),
            label: &label,
            keys: cx.keymap.first(Action::Delete),
            kept: None,
            seen: st.selected.contains(&id) || !st.dragging && ui.rect_contains_pointer(rect),
        };
        let place = pos2(rect.right() - 18.0, rect.center().y);
        let place = Rect::from_center_size(place, Vec2::splat(20.0));
        if let Some(by) = bin.show(ui, place) {
            cx.requests.push(Request::DeleteItem(id));
            if by == Press::Keys {
                st.heirs.press(id);
            }
        }
    }
    if let ItemKind::Footage(f) = &it.kind {
        let sounds = crate::footage::heard(f).map(|s| format!("\n{s}"));
        resp = resp.on_hover_text(format!("{}{}", f.path, sounds.unwrap_or_default()));
    }
    if st.reveal == Some(id) {
        st.reveal = None;
        ui.scroll_to_rect(rect, None);
    }
    if resp.hovered() {
        match it.kind {
            ItemKind::Comp(_) => widgets::explain(ui.ctx(), "hint-comp"),
            ItemKind::Footage(_) => widgets::explain(ui.ctx(), "hint-footage"),
            ItemKind::Folder => {}
        }
    }
    let m = ui.input(|i| i.modifiers);
    let plain = !m.shift && !m.command;
    if resp.clicked() {
        let at = resp.interact_pointer_pos();
        let on_arrow = at.is_some_and(|at| at.x < rect.left() + Row::name_at(r.depth) - 24.0);
        if r.fold.is_some() && (on_arrow || at.is_none()) {
            st.toggle(id);
        }
        if !on_arrow || r.fold.is_none() {
            st.click(id, rows, m);
            if plain && matches!(it.kind, ItemKind::Comp(_)) {
                *cx.active = Some(id);
            }
        }
    }
    if resp.double_clicked() && plain {
        match it.kind {
            ItemKind::Folder => st.toggle(id),
            ItemKind::Comp(_) => {}
            // In the open composition, or in one made for it.
            ItemKind::Footage(_) => cx.requests.push(match open_comp(cx) {
                Some(_) => Request::AddToComp(id),
                None => Request::CompFromFootage(id),
            }),
        }
    }
    let held = resp.drag_started_by(egui::PointerButton::Primary);
    if (held || resp.secondary_clicked()) && !st.selected.contains(&id) {
        st.click(id, rows, egui::Modifiers::NONE);
    }
    if resp.secondary_clicked() {
        // The menu is about this one first.
        st.anchor = Some(id);
    }
    st.dragging |= held && st.renaming.is_none();
    resp.context_menu(|ui| menu(ui, st, cx, id, it));
    name_field(ui, st, cx, it, id, rect, r.depth, &resp);
    rect
}

fn open_comp(cx: &Ctx<'_>) -> Option<Id> {
    cx.active.filter(|id| cx.project.comp(*id).is_some())
}

/// The entries of a menu for what is new in a project.
fn new_items(ui: &mut Ui, cx: &mut Ctx<'_>) {
    for a in [Action::NewFolder, Action::Import, Action::ImportFolder] {
        action_item(ui, cx, a);
    }
}

fn action_item(ui: &mut Ui, cx: &mut Ctx<'_>, a: Action) {
    let more = matches!(a, Action::Import | Action::ImportFolder);
    let text = format!("{}{}", tr(a.label_key()), if more { "…" } else { "" });
    if widgets::menu_item(ui, &text, cx.keymap.first(a), true).clicked() {
        cx.requests.push(Request::Run(a));
        ui.close();
    }
}

/// What can be done with an item, or with all the selected ones.
fn menu(ui: &mut Ui, st: &mut ProjectState, cx: &mut Ctx<'_>, id: Id, it: &Item) {
    widgets::menu_frame(ui, 280.0);
    let item = |ui: &mut Ui, text: &str, a: Option<Action>, on: bool| {
        let keys = a.and_then(|a| cx.keymap.first(a));
        let clicked = widgets::menu_item(ui, text, keys, on).clicked();
        if clicked {
            ui.close();
        }
        clicked
    };
    let open = cx.active.filter(|id| cx.project.comp(*id).is_some());
    let add = tr("project-add-to-comp");
    match &it.kind {
        ItemKind::Folder => {}
        ItemKind::Comp(_) => {
            let fits = open.is_some_and(|c| mish_anim::nesting::can_show(cx.project, c, id));
            if item(ui, tr("project-open-comp"), None, true) {
                *cx.active = Some(id);
            }
            if item(ui, add, None, fits) {
                cx.requests.push(Request::AddToComp(id));
            }
            let settings = format!("{}…", tr("action-comp-settings"));
            if item(ui, &settings, None, true) {
                cx.requests.push(Request::CompSettings(id));
            }
            ui.separator();
        }
        ItemKind::Footage(f) => {
            if item(ui, add, None, open.is_some()) {
                cx.requests.push(Request::AddToComp(id));
            }
            if item(ui, tr("project-comp-from-footage"), None, true) {
                cx.requests.push(Request::CompFromFootage(id));
            }
            ui.separator();
            let one = st.selected.len() == 1;
            for (a, on) in [
                (Action::FootageSettings, true),
                (Action::ReplaceFootage, one),
            ] {
                if item(ui, &format!("{}…", tr(a.label_key())), Some(a), on) {
                    cx.requests.push(Request::Run(a));
                }
            }
            let a = Action::MakeProxy;
            let can = proxies::wanted(f, cx.gone) && !cx.proxies.has(id);
            if item(ui, tr(a.label_key()), Some(a), can) {
                cx.requests.push(Request::Run(a));
            }
            let key = match f.use_proxy {
                true => "project-proxy-off",
                false => "action-use-proxy",
            };
            let a = Action::UseProxy;
            if item(ui, tr(key), Some(a), f.proxy.is_some()) {
                cx.requests.push(Request::Run(a));
            }
            ui.separator();
        }
    }
    if item(ui, tr("project-rename"), Some(Action::RenameLayer), true) {
        st.rename(cx.project, id);
    }
    if item(ui, tr("action-delete"), Some(Action::Delete), true) {
        cx.requests.push(Request::DeleteItems);
    }
    ui.separator();
    for a in [Action::NewFolder, Action::Import, Action::ImportFolder] {
        action_item(ui, cx, a);
    }
}

/// The field over an item's name while it is edited: Enter or a click elsewhere keeps the
/// new name, Escape the old one.
#[allow(clippy::too_many_arguments)]
fn name_field(
    ui: &mut Ui,
    st: &mut ProjectState,
    cx: &mut Ctx<'_>,
    it: &Item,
    id: Id,
    row: Rect,
    depth: usize,
    resp: &egui::Response,
) {
    let Some(r) = st.renaming.as_mut().filter(|r| r.item == id) else {
        return;
    };
    r.seen = true;
    let mut area = row.shrink2(Vec2::new(4.0, 1.0));
    area.min.x = (row.left() + Row::name_at(depth) - 4.0).min(area.max.x - 40.0);
    let edit = egui::Id::unique(("item-name", id));
    // Over the row, without moving the ones below.
    let mut over = ui.new_child(egui::UiBuilder::new().max_rect(area));
    let field = over.put(
        area,
        egui::TextEdit::singleline(&mut r.text)
            .id(edit)
            .font(FontId::proportional(13.0))
            .margin(egui::Margin::symmetric(4, 2)),
    );
    let label = trf("a11y-rename", &[("name", it.name.clone().into())]);
    crate::focus::name(&field, &label);
    if std::mem::take(&mut r.fresh) {
        field.request_focus();
        widgets::select_all(ui, edit, &r.text);
        return;
    }
    if field.has_focus() {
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
        resp.request_focus();
    }
    finish_rename(st, cx, escape);
}

fn finish_rename(st: &mut ProjectState, cx: &mut Ctx<'_>, keep_old: bool) {
    let Some(r) = st.renaming.take() else { return };
    let name = r.text.trim();
    let old = cx.project.items.get(&r.item).map(|i| i.name.as_str());
    if !keep_old && !name.is_empty() && old.is_some_and(|o| o != name) {
        let rename = Command::RenameItem {
            id: r.item,
            name: name.to_owned(),
        };
        cx.edits.push((rename, None));
    }
}

/// The selected items are dragged: show the folder they would go into, and put them there.
fn drag(
    ui: &mut Ui,
    st: &mut ProjectState,
    cx: &mut Ctx<'_>,
    rows: &[TreeRow],
    places: &[Rect],
    area: Rect,
) {
    if !st.dragging {
        return;
    }
    let (at, down, escape) = ui.input(|i| {
        (
            i.pointer.interact_pos(),
            i.pointer.primary_down(),
            i.key_pressed(egui::Key::Escape),
        )
    });
    if escape {
        st.dragging = false;
        return;
    }
    if !down {
        st.dragging = false;
    }
    let Some(at) = at.filter(|at| area.contains(*at)) else {
        return;
    };
    // On a folder, or on something in it; below the rows, out of all folders.
    let over = places.iter().position(|r| r.contains(at));
    let folder = over.and_then(|n| match rows[n].fold {
        Some(_) => Some(rows[n].item),
        None => cx.project.items.get(&rows[n].item)?.parent,
    });
    let commands = moves(cx.project, &st.selected, folder);
    if !down {
        if let Some(commands) = commands.filter(|c| !c.is_empty()) {
            let label = "cmd-move-item".into();
            cx.edits.push((Command::Batch { label, commands }, None));
        }
        return;
    }
    let Some(commands) = commands else {
        ui.set_cursor_icon(egui::CursorIcon::NotAllowed);
        return;
    };
    ui.set_cursor_icon(egui::CursorIcon::Grabbing);
    // The list follows a pointer at its edge.
    ui.scroll_to_rect(Rect::from_center_size(at, Vec2::splat(ROW * 1.5)), None);
    if commands.is_empty() {
        return;
    }
    let p = widgets::palette(ui);
    let place = folder.and_then(|f| rows.iter().position(|r| r.item == f));
    let mark = place.map_or(area, |n| places[n]);
    ui.painter().rect_stroke(
        mark.shrink(1.0),
        CornerRadius::same(2),
        Stroke::new(1.5, p.accent),
        egui::StrokeKind::Inside,
    );
}
