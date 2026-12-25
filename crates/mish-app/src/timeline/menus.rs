// SPDX-License-Identifier: GPL-3.0-only
//! The menus that choose a layer's label, blending mode, matte and parent: opened from the
//! columns of the list and from the menu of a row.

use super::columns::{about, has_picture};
use super::*;
use crate::widgets::Marks as _;
use mish_anim::{nesting, parenting};
use mish_core::layer::{BlendMode, MatteMode, TrackMatte};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Picker {
    Blend,
    Matte,
    Parent,
    Label,
    /// Another footage item or composition to show.
    Source,
}

impl Picker {
    pub const COLUMNS: [Picker; 3] = [Picker::Blend, Picker::Matte, Picker::Parent];

    pub fn name_key(self) -> &'static str {
        match self {
            Picker::Blend => "column-blend",
            Picker::Matte => "column-matte",
            Picker::Parent => "column-parent",
            Picker::Label => "column-label",
            Picker::Source => "column-source",
        }
    }
}

/// Labels by their index: none, then the colours of [`label_color`].
const LABELS: [&str; 9] = [
    "label-none",
    "label-red",
    "label-orange",
    "label-yellow",
    "label-green",
    "label-teal",
    "label-blue",
    "label-purple",
    "label-pink",
];

/// Height of an entry in a long list.
const ENTRY: f32 = 24.0;

/// The menu under a control of the list, if it is open.
pub(super) fn popup(
    st: &mut TimelineState,
    cx: &mut Ctx<'_>,
    id: Id,
    l: &Layer,
    what: Picker,
    resp: &egui::Response,
) {
    let open = egui::Popup::is_id_open(&resp.ctx, egui::Popup::default_response_id(resp));
    if !open && !resp.clicked() {
        return;
    }
    // A matte is a layer and a way to use it: the menu stays for both.
    let close = if what == Picker::Matte {
        egui::PopupCloseBehavior::CloseOnClickOutside
    } else {
        egui::PopupCloseBehavior::CloseOnClick
    };
    egui::Popup::menu(resp)
        .close_behavior(close)
        .show(|ui| menu(ui, st, cx, id, l, what));
}

pub(super) fn menu(
    ui: &mut Ui,
    st: &mut TimelineState,
    cx: &mut Ctx<'_>,
    id: Id,
    l: &Layer,
    what: Picker,
) {
    let mut layers = about(st, id);
    // Locked ones cannot be changed.
    layers.retain(|id| cx.comp.layers.get(id).is_some_and(|l| !l.switches.lock));
    match what {
        Picker::Blend => blend_menu(ui, cx, l, &layers),
        Picker::Matte => matte_menu(ui, cx, l, &layers),
        Picker::Parent => parent_menu(ui, cx, l, &layers),
        Picker::Label => label_menu(ui, st, cx, l, &layers),
        Picker::Source => source_menu(ui, cx, l, &layers),
    }
}

/// The same change to each of the layers, as one step to undo.
fn change(
    cx: &mut Ctx<'_>,
    layers: &BTreeSet<Id>,
    label: &str,
    mut command: impl FnMut(LayerRef) -> Command,
) {
    let commands: Vec<Command> = layers.iter().map(|id| command(cx.at(*id))).collect();
    push(cx, label, commands);
}

fn push(cx: &mut Ctx<'_>, label: &str, commands: Vec<Command>) {
    if !commands.is_empty() {
        let label = label.into();
        cx.edits.push((Command::Batch { label, commands }, None));
    }
}

fn blend_menu(ui: &mut Ui, cx: &mut Ctx<'_>, l: &Layer, layers: &BTreeSet<Id>) {
    // Kinds of modes: a line after each last one.
    const LAST: [BlendMode; 6] = [
        BlendMode::DancingDissolve,
        BlendMode::DarkerColor,
        BlendMode::LighterColor,
        BlendMode::HardMix,
        BlendMode::Divide,
        BlendMode::Luminosity,
    ];
    ui.set_min_width(210.0);
    egui::ScrollArea::vertical()
        .max_height(360.0)
        .show(ui, |ui| {
            for mode in BlendMode::ALL {
                if ui
                    .choice(l.blend_mode == mode, tr(blend_key(mode)))
                    .clicked()
                {
                    change(cx, layers, "cmd-blending-mode", |at| {
                        Command::SetBlendMode { at, mode }
                    });
                }
                if LAST.contains(&mode) {
                    ui.separator();
                }
            }
        });
    ui.separator();
    let mut on = l.preserve_transparency;
    if ui
        .check(&mut on, tr("blend-preserve"))
        .on_hover_text(tr("blend-preserve-tip"))
        .clicked()
    {
        change(cx, layers, "cmd-preserve-transparency", |at| {
            Command::SetPreserveTransparency { at, on }
        });
    }
}

fn split_mode(m: MatteMode) -> (bool, bool) {
    (
        matches!(m, MatteMode::Luma | MatteMode::LumaInverted),
        matches!(m, MatteMode::AlphaInverted | MatteMode::LumaInverted),
    )
}

fn matte_mode(luma: bool, inverted: bool) -> MatteMode {
    match (luma, inverted) {
        (false, false) => MatteMode::Alpha,
        (false, true) => MatteMode::AlphaInverted,
        (true, false) => MatteMode::Luma,
        (true, true) => MatteMode::LumaInverted,
    }
}

/// Whether `matte` can be the matte of `layer`: it does not use that layer itself.
fn can_matte(comp: &Comp, layer: Id, matte: Id) -> bool {
    let mut cur = Some(matte);
    for _ in 0..=comp.layers.len() {
        match cur {
            None => return true,
            Some(id) if id == layer => return false,
            Some(id) => {
                let l = comp.layers.get(&id);
                cur = l.and_then(|l| l.track_matte).map(|m| m.layer);
            }
        }
    }
    false
}

fn matte_menu(ui: &mut Ui, cx: &mut Ctx<'_>, l: &Layer, layers: &BTreeSet<Id>) {
    let now = l.track_matte;
    let (luma, mut inverted) = now.map_or((false, false), |m| split_mode(m.mode));
    let mut mode = None;
    ui.add_enabled_ui(now.is_some(), |ui| {
        ui.horizontal(|ui| {
            for (key, is) in [("matte-alpha", false), ("matte-luma", true)] {
                if ui.choice(luma == is, tr(key)).clicked() {
                    mode = Some(matte_mode(is, inverted));
                }
            }
            if ui.check(&mut inverted, tr("matte-inverted")).clicked() {
                mode = Some(matte_mode(luma, inverted));
            }
        });
    });
    if let (Some(mode), Some(_)) = (mode, now) {
        // Every selected layer that has a matte keeps its own.
        let set = layers.iter().filter_map(|id| {
            let matte = cx.comp.layers.get(id)?.track_matte?;
            Some(Command::SetTrackMatte {
                at: cx.at(*id),
                matte: Some(TrackMatte { mode, ..matte }),
            })
        });
        let set = set.collect();
        push(cx, "cmd-track-matte", set);
    }
    ui.separator();
    let (project, comp) = (cx.project, cx.comp);
    let fits = |id: Id, l: &Layer| {
        has_picture(project, l) && layers.iter().all(|to| can_matte(comp, *to, id))
    };
    if let Some(to) = layer_list(ui, comp, now.map(|m| m.layer), fits) {
        let mut set: Vec<Command> = layers
            .iter()
            .filter(|id| {
                comp.layers
                    .get(*id)
                    .is_some_and(|l| has_picture(project, l))
            })
            .map(|id| Command::SetTrackMatte {
                at: cx.at(*id),
                matte: to.map(|layer| TrackMatte {
                    layer,
                    mode: now.map_or(MatteMode::Alpha, |m| m.mode),
                }),
            })
            .collect();
        // A matte is not a picture of its own any more.
        if let Some(id) = to
            && comp.layers.get(&id).is_some_and(|l| l.switches.visible)
        {
            set.push(Command::SetSwitch {
                at: cx.at(id),
                switch: Switch::Visible,
                on: false,
            });
        }
        push(cx, "cmd-track-matte", set);
    }
}

fn parent_menu(ui: &mut Ui, cx: &mut Ctx<'_>, l: &Layer, layers: &BTreeSet<Id>) {
    let comp = cx.comp;
    let fits = |id: Id, _: &Layer| layers.iter().all(|to| parenting::can_parent(comp, *to, id));
    if let Some(to) = layer_list(ui, comp, l.parent, fits) {
        let t = cx.fr().frame_to_time(*cx.frame);
        let drawn = crate::expressions::drawn(ui.ctx(), cx.comp_id, comp);
        let drawn = drawn.as_ref().unwrap_or(comp);
        let set = parenting::set_parent_drawn(cx.comp_id, comp, drawn, layers, to, t);
        push(cx, "cmd-parent", set);
    }
}

/// Entries one below the other, one line each; only those in view are laid out.
fn long_list(ui: &mut Ui, n: usize, mut entry: impl FnMut(&mut Ui, usize)) {
    egui::ScrollArea::vertical()
        .max_height(320.0)
        .show_rows(ui, ENTRY, n, |ui, seen| {
            for i in seen {
                let size = Vec2::new(ui.available_width(), ENTRY);
                let left = egui::Layout::top_down_justified(egui::Align::Min);
                ui.allocate_ui_with_layout(size, left, |ui| entry(ui, i));
            }
        });
}

/// "None" and the layers that fit, with their numbers. Returns what was chosen.
fn layer_list(
    ui: &mut Ui,
    comp: &Comp,
    now: Option<Id>,
    fits: impl Fn(Id, &Layer) -> bool,
) -> Option<Option<Id>> {
    let mut chosen = None;
    ui.set_min_width(210.0);
    if ui.choice(now.is_none(), tr("column-none")).clicked() {
        chosen = Some(None);
    }
    let layers: Vec<(usize, Id, &Layer)> = comp
        .layers_in_order()
        .enumerate()
        .filter(|(_, (id, l))| fits(*id, l))
        .map(|(i, (id, l))| (i + 1, id, l))
        .collect();
    long_list(ui, layers.len(), |ui, i| {
        let (n, id, l) = layers[i];
        let name: String = l.name.chars().take(40).collect();
        if ui.choice(now == Some(id), format!("{n}  {name}")).clicked() {
            chosen = Some(Some(id));
        }
    });
    chosen
}

fn source_menu(ui: &mut Ui, cx: &mut Ctx<'_>, l: &Layer, layers: &BTreeSet<Id>) {
    let p = cx.project;
    let mut items: Vec<(&Id, &str)> = p
        .items
        .iter()
        .filter(|(id, _)| nesting::can_show(p, cx.comp_id, **id))
        .map(|(id, i)| (id, i.name.as_str()))
        .collect();
    items.sort_by_key(|(id, name)| (name.to_lowercase(), **id));
    ui.set_min_width(210.0);
    if items.is_empty() {
        ui.weak(tr("source-none"));
    }
    let now = l.kind.source_item();
    let mut chosen = None;
    long_list(ui, items.len(), |ui, n| {
        let (id, name) = items[n];
        let name: String = name.chars().take(40).collect();
        if ui.choice(now == Some(*id), name).clicked() {
            chosen = Some(*id);
        }
    });
    if let Some(item) = chosen {
        let commands = nesting::replace_source(p, cx.comp_id, layers, item);
        push(cx, "cmd-replace-source", commands);
    }
}

fn label_menu(
    ui: &mut Ui,
    st: &mut TimelineState,
    cx: &mut Ctx<'_>,
    l: &Layer,
    layers: &BTreeSet<Id>,
) {
    ui.set_max_width(210.0);
    if let Some(label) = label_chips(ui, l.label) {
        change(cx, layers, "cmd-label", |at| Command::SetLayerLabel {
            at,
            label,
        });
    }
    ui.separator();
    if widgets::menu_item(ui, tr("label-select"), None, true).clicked() {
        let same = rows(cx.comp, st).into_iter().filter(|r| {
            let other = cx.comp.layers.get(&r.layer);
            r.kind == RowKind::Layer && other.is_some_and(|o| o.label == l.label)
        });
        let same: Vec<Id> = same.map(|r| r.layer).collect();
        st.choose(same);
        ui.close();
    }
}

/// The colours to choose from, `now` marked. Returns the one that was clicked.
pub(super) fn label_chips(ui: &mut Ui, now: u8) -> Option<u8> {
    let p = widgets::palette(ui);
    let mut chosen = None;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for (label, key) in (0u8..).zip(LABELS) {
            let (r, resp) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::click());
            let on = now == label;
            resp.widget_info(|| {
                egui::WidgetInfo::selected(egui::Role::RadioButton, true, on, tr(key))
            });
            let chip = r.shrink(4.0);
            match label_color(label) {
                Some(c) => {
                    ui.painter().rect_filled(chip, CornerRadius::same(2), c);
                }
                None => icons::paint(ui, Icon::Close, chip, p.text_dim),
            }
            if on || resp.hovered() {
                let c = if on { p.text } else { p.text_faint };
                ui.painter().rect_stroke(
                    r.shrink(1.0),
                    CornerRadius::same(3),
                    Stroke::new(1.0, c),
                    egui::StrokeKind::Inside,
                );
            }
            if resp.on_hover_text(tr(key)).clicked() {
                chosen = Some(label);
            }
        }
    });
    chosen
}

pub(super) fn blend_key(m: BlendMode) -> &'static str {
    use BlendMode::*;
    match m {
        Normal => "blend-normal",
        Dissolve => "blend-dissolve",
        DancingDissolve => "blend-dancing-dissolve",
        Darken => "blend-darken",
        Multiply => "blend-multiply",
        ColorBurn => "blend-color-burn",
        ClassicColorBurn => "blend-classic-color-burn",
        LinearBurn => "blend-linear-burn",
        DarkerColor => "blend-darker-color",
        Add => "blend-add",
        Lighten => "blend-lighten",
        Screen => "blend-screen",
        ColorDodge => "blend-color-dodge",
        ClassicColorDodge => "blend-classic-color-dodge",
        LinearDodge => "blend-linear-dodge",
        LighterColor => "blend-lighter-color",
        Overlay => "blend-overlay",
        SoftLight => "blend-soft-light",
        HardLight => "blend-hard-light",
        LinearLight => "blend-linear-light",
        VividLight => "blend-vivid-light",
        PinLight => "blend-pin-light",
        HardMix => "blend-hard-mix",
        Difference => "blend-difference",
        ClassicDifference => "blend-classic-difference",
        Exclusion => "blend-exclusion",
        Subtract => "blend-subtract",
        Divide => "blend-divide",
        Hue => "blend-hue",
        Saturation => "blend-saturation",
        Color => "blend-color",
        Luminosity => "blend-luminosity",
        StencilAlpha => "blend-stencil-alpha",
        StencilLuma => "blend-stencil-luma",
        SilhouetteAlpha => "blend-silhouette-alpha",
        SilhouetteLuma => "blend-silhouette-luma",
        AlphaAdd => "blend-alpha-add",
        LuminescentPremul => "blend-luminescent-premul",
    }
}
