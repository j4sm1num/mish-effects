// SPDX-License-Identifier: GPL-3.0-only
//! The dockable panels.

use crate::i18n::{tr, trf};
use crate::icons::Icon;
use crate::region;
use crate::session::Session;
use crate::text_panel;
use crate::theme;
use crate::timeline::{self, TimelineState};
use crate::viewer::{self, FrameKey, View, Viewer};
use crate::viewport;
use crate::widgets::{self, Lead, Row};
use egui::{Align2, CornerRadius, FontFamily, FontId, Rect, Stroke, Vec2};
use egui_dock::TabViewer;
use mish_core::project::ItemKind;
use mish_core::{Id, Project};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Panel {
    Project,
    Composition,
    Timeline,
    Properties,
    RenderQueue,
    Align,
    Character,
    Paragraph,
    Info,
    Audio,
    Preview,
}

impl Panel {
    /// In the order of the Window menu.
    pub const ALL: [Panel; 11] = [
        Panel::Project,
        Panel::Composition,
        Panel::Timeline,
        Panel::Properties,
        Panel::Align,
        Panel::Character,
        Panel::Paragraph,
        Panel::Info,
        Panel::Audio,
        Panel::Preview,
        Panel::RenderQueue,
    ];

    /// Stable name for saved workspaces.
    pub fn id(self) -> &'static str {
        match self {
            Panel::Project => "project",
            Panel::Composition => "composition",
            Panel::Timeline => "timeline",
            Panel::Properties => "properties",
            Panel::RenderQueue => "render-queue",
            Panel::Align => "align",
            Panel::Character => "character",
            Panel::Paragraph => "paragraph",
            Panel::Info => "info",
            Panel::Audio => "audio",
            Panel::Preview => "preview",
        }
    }

    pub fn from_id(id: &str) -> Option<Panel> {
        Panel::ALL.into_iter().find(|p| p.id() == id)
    }

    pub fn title_key(self) -> &'static str {
        match self {
            Panel::Project => "panel-project",
            Panel::Composition => "panel-composition",
            Panel::Timeline => "panel-timeline",
            Panel::Properties => "panel-properties",
            Panel::RenderQueue => "panel-render-queue",
            Panel::Align => "panel-align",
            Panel::Character => "panel-character",
            Panel::Paragraph => "panel-paragraph",
            Panel::Info => "panel-info",
            Panel::Audio => "panel-audio",
            Panel::Preview => "panel-preview",
        }
    }
}

pub struct Panels<'a> {
    pub session: Option<&'a Session>,
    pub active_comp: &'a mut Option<Id>,
    /// Commands from panel widgets, applied after the panels are drawn.
    pub pending: Vec<timeline::Edit>,
    pub timelines: &'a mut HashMap<Id, TimelineState>,
    pub viewer: Option<&'a mut Viewer>,
    pub views: &'a mut HashMap<Id, View>,
    pub times: &'a mut HashMap<Id, i64>,
    pub generation: u64,
    pub project_selected: &'a mut Option<Id>,
    /// What the panels ask of the window.
    pub requests: Vec<Request>,
    /// Playback is running.
    pub playing: bool,
    pub queue: &'a mut crate::queue::Queue,
    pub preview: &'a mut crate::settings::Preview,
    pub probe: &'a mut crate::info::Probe,
    pub meter: &'a crate::audio_panel::Meter,
    pub keymap: &'a crate::actions::Keymap,
    /// There is something to paste.
    pub can_paste: bool,
    pub columns: &'a mut crate::settings::Columns,
    pub waves: &'a mut crate::waveforms::Waveforms,
    /// The tab of each panel, to give it the focus.
    pub tabs: &'a mut HashMap<Panel, egui::Id>,
}

/// Work a panel asks the window to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Run(crate::actions::Action),
    CompFromFootage(Id),
    AddToComp(Id),
    CompSettings(Id),
    HidePanel(Panel),
}

pub fn kind_key(kind: &mish_core::LayerKind) -> &'static str {
    use mish_core::LayerKind::*;
    match kind {
        Solid { .. } => "layer-solid",
        Footage { .. } => "layer-footage",
        Comp { .. } => "layer-comp",
        Null => "layer-null",
        Shape => "layer-shape",
        Text { .. } => "layer-text",
        Camera { .. } => "layer-camera",
        Light { .. } => "layer-light",
        Model { .. } => "layer-model",
    }
}

pub fn kind_lead(kind: &mish_core::LayerKind) -> Lead {
    use mish_core::LayerKind::*;
    match kind {
        Solid { color, .. } => Lead::Swatch(swatch(*color)),
        Footage { .. } => Lead::Icon(Icon::Footage),
        Comp { .. } => Lead::Icon(Icon::Comp),
        Null => Lead::Icon(Icon::Null),
        Shape => Lead::Icon(Icon::Shape),
        Text { .. } => Lead::Icon(Icon::Text),
        Camera { .. } => Lead::Icon(Icon::Camera),
        Light { .. } => Lead::Icon(Icon::Light),
        Model { .. } => Lead::Icon(Icon::Model),
    }
}

/// A solid's colour for its chip; project colours are linear or display values in 0..1, the
/// chip only needs to be recognisable.
fn swatch(c: [f64; 4]) -> egui::Color32 {
    let u = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    egui::Color32::from_rgb(u(c[0]), u(c[1]), u(c[2]))
}

/// `24 fps`, `29.97 fps` (`24 к/с` in Russian).
pub fn fps(rate: f64) -> String {
    let n = if (rate - rate.round()).abs() < 1e-6 {
        format!("{rate:.0}")
    } else {
        format!("{rate:.2}")
    };
    trf("fps", &[("rate", n.into())])
}

/// Duration as `H:MM:SS:FF` on the nominal frame rate.
pub fn timecode(frames: i64, rate: f64) -> String {
    let base = rate.round().max(1.0) as i64;
    let f = frames.max(0);
    let (s, ff) = (f / base, f % base);
    format!("{}:{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60, ff)
}

/// What the project tree needs to change selection and ask for work.
struct Tree<'a> {
    active: &'a mut Option<Id>,
    selected: &'a mut Option<Id>,
    requests: &'a mut Vec<Request>,
    row: usize,
}

/// Project items under `parent`, folders first, then by name.
fn item_tree(ui: &mut egui::Ui, p: &Project, parent: Option<Id>, depth: usize, t: &mut Tree<'_>) {
    let mut items: Vec<_> = p.items.iter().filter(|(_, i)| i.parent == parent).collect();
    items.sort_by_key(|(id, i)| {
        (
            !matches!(i.kind, ItemKind::Folder),
            i.name.to_lowercase(),
            **id,
        )
    });
    for (id, item) in items {
        t.row += 1;
        let alternate = t.row.is_multiple_of(2);
        match &item.kind {
            ItemKind::Folder => {
                let key = egui::Id::unique(("folder-open", id));
                let open = ui.data(|d| d.get_temp::<bool>(key)).unwrap_or(true);
                let r = Row {
                    depth,
                    fold: Some(open),
                    lead: Lead::Icon(if open { Icon::FolderOpen } else { Icon::Folder }),
                    name: &item.name,
                    detail: "",
                    selected: *t.selected == Some(*id),
                    alternate,
                }
                .show(ui);
                if r.clicked() {
                    ui.data_mut(|d| d.insert_temp(key, !open));
                    *t.selected = Some(*id);
                }
                if open {
                    item_tree(ui, p, Some(*id), depth + 1, t);
                }
            }
            ItemKind::Comp(c) => {
                let s = &c.settings;
                let rate = s.frame_rate.as_f64();
                let detail = format!(
                    "{}×{}  {}  {}",
                    s.width,
                    s.height,
                    fps(rate),
                    timecode(s.duration_frames(), rate)
                );
                let r = Row {
                    depth,
                    fold: None,
                    lead: Lead::Icon(Icon::Comp),
                    name: &item.name,
                    detail: &detail,
                    selected: *t.active == Some(*id) || *t.selected == Some(*id),
                    alternate,
                }
                .show(ui);
                if r.clicked() {
                    *t.active = Some(*id);
                    *t.selected = Some(*id);
                }
                let fits = t
                    .active
                    .is_some_and(|open| mish_anim::nesting::can_show(p, open, *id));
                r.context_menu(|ui| {
                    if ui.button(tr("project-open-comp")).clicked() {
                        *t.active = Some(*id);
                        ui.close();
                    }
                    let add = egui::Button::new(tr("project-add-to-comp"));
                    if ui.add_enabled(fits, add).clicked() {
                        t.requests.push(Request::AddToComp(*id));
                        ui.close();
                    }
                    if ui
                        .button(format!("{}…", tr("action-comp-settings")))
                        .clicked()
                    {
                        t.requests.push(Request::CompSettings(*id));
                        ui.close();
                    }
                });
            }
            ItemKind::Footage(f) => {
                let detail = match &f.meta {
                    Some(m) if m.has_video => {
                        format!("{}×{}  {}", m.width, m.height, fps(m.frame_rate.as_f64()))
                    }
                    Some(m) if m.has_audio => tr("footage-audio").to_owned(),
                    _ => String::new(),
                };
                let r = Row {
                    depth,
                    fold: None,
                    lead: Lead::Icon(Icon::Footage),
                    name: &item.name,
                    detail: &detail,
                    selected: *t.selected == Some(*id),
                    alternate,
                }
                .show(ui)
                .on_hover_text(&f.path);
                if r.clicked() {
                    *t.selected = Some(*id);
                }
                // Double click puts it in the open composition, or makes one for it.
                if r.double_clicked() {
                    t.requests.push(match t.active {
                        Some(_) => Request::AddToComp(*id),
                        None => Request::CompFromFootage(*id),
                    });
                }
                let has_comp = t.active.is_some();
                r.context_menu(|ui| {
                    if ui
                        .add_enabled(has_comp, egui::Button::new(tr("project-add-to-comp")))
                        .clicked()
                    {
                        t.requests.push(Request::AddToComp(*id));
                        ui.close();
                    }
                    if ui.button(tr("project-comp-from-footage")).clicked() {
                        t.requests.push(Request::CompFromFootage(*id));
                        ui.close();
                    }
                });
            }
        }
    }
}

impl TabViewer for Panels<'_> {
    type Tab = Panel;

    fn id(&mut self, tab: &mut Panel) -> egui::Id {
        egui::Id::unique(*tab)
    }

    fn title(&mut self, tab: &mut Panel) -> egui::WidgetText {
        egui::RichText::new(tr(tab.title_key()))
            .font(FontId::new(12.0, FontFamily::Name(theme::MEDIUM.into())))
            .into()
    }

    fn is_closeable(&self, _tab: &Panel) -> bool {
        false
    }

    fn on_tab_button(&mut self, tab: &mut Panel, response: &egui::Response) {
        self.tabs.insert(*tab, response.id);
    }

    fn context_menu(&mut self, ui: &mut egui::Ui, tab: &mut Panel, _path: egui_dock::NodePath) {
        if ui.button(tr("panel-hide")).clicked() {
            self.requests.push(Request::HidePanel(*tab));
            ui.close();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Panel) {
        let no_comp = tr("empty-no-comp");
        let pick_comp = tr("empty-pick-comp");
        match (*tab, self.session) {
            (Panel::Project, None) => widgets::empty(
                ui,
                Icon::Folder,
                tr("empty-no-project"),
                tr("empty-open-hint"),
            ),
            (Panel::Project, Some(s)) if s.doc.project().items.is_empty() => widgets::empty(
                ui,
                Icon::Folder,
                tr("empty-project"),
                tr("empty-project-hint"),
            ),
            (Panel::Project, Some(s)) => {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let mut t = Tree {
                            active: self.active_comp,
                            selected: self.project_selected,
                            requests: &mut self.requests,
                            row: 0,
                        };
                        item_tree(ui, s.doc.project(), None, 0, &mut t);
                        crate::focus::follow(ui);
                    });
            }
            (Panel::Composition, s) => {
                let comp = s.and_then(|s| {
                    let p = s.doc.project();
                    let id = (*self.active_comp)?;
                    Some((p.items.get(&id)?.name.clone(), p.comp(id)?.settings.clone()))
                });
                match comp {
                    Some((_, cs)) if self.viewer.is_some() => {
                        let (Some(s), Some(id)) = (s, *self.active_comp) else {
                            return;
                        };
                        self.composition(ui, s, id, &cs);
                    }
                    Some((name, cs)) => {
                        let rate = cs.frame_rate.as_f64();
                        let hint = format!(
                            "{}×{}  ·  {}  ·  {}",
                            cs.width,
                            cs.height,
                            fps(rate),
                            timecode(cs.duration_frames(), rate)
                        );
                        widgets::empty(ui, Icon::Comp, &name, &hint);
                    }
                    None if s.is_none() => {
                        widgets::empty(ui, Icon::Comp, tr("empty-no-project"), "")
                    }
                    None => widgets::empty(ui, Icon::Comp, no_comp, pick_comp),
                }
            }
            (Panel::Timeline, Some(s)) => {
                let p = s.doc.project();
                match self.active_comp.and_then(|id| p.comp(id)) {
                    Some(c) if !c.order.is_empty() => {
                        let id = self.active_comp.unwrap_or(Id(0));
                        let st = self.timelines.entry(id).or_default();
                        let frame = self.times.entry(id).or_insert(0);
                        let mut run = None;
                        timeline::show(
                            ui,
                            st,
                            timeline::Ctx {
                                project: p,
                                comp_id: id,
                                comp: c,
                                frame,
                                edits: &mut self.pending,
                                keymap: self.keymap,
                                can_paste: self.can_paste,
                                columns: self.columns,
                                waves: self.waves,
                                run: &mut run,
                            },
                        );
                        self.requests.extend(run.map(Request::Run));
                    }
                    Some(_) => widgets::empty(ui, Icon::Layers, tr("empty-no-layers"), ""),
                    None => widgets::empty(ui, Icon::Layers, no_comp, pick_comp),
                }
            }
            (Panel::Timeline, None) => widgets::empty(ui, Icon::Layers, tr("empty-no-project"), ""),
            (Panel::RenderQueue, s) => {
                let project = s.map(|s| s.doc.project());
                crate::queue_panel::show(ui, self.queue, project);
            }
            (Panel::Align, s) => {
                let open = s.and_then(|s| {
                    let id = (*self.active_comp)?;
                    Some((s.doc.project(), id, s.doc.project().comp(id)?))
                });
                let Some((project, id, comp)) = open else {
                    widgets::empty(ui, Icon::LayersLeft, no_comp, "");
                    return;
                };
                let frame = self.times.get(&id).copied().unwrap_or(0);
                let selected = &self.timelines.entry(id).or_default().selected;
                let scene = crate::align::Scene {
                    project,
                    comp_id: id,
                    comp,
                    t: comp.settings.frame_rate.frame_to_time(frame),
                };
                let layers = scene.layers(|l| selected.contains(&l));
                crate::align::show(ui, &scene, &layers, &mut self.pending);
            }
            (Panel::Character | Panel::Paragraph, s) => {
                let texts = s.and_then(|s| {
                    let p = s.doc.project();
                    let id = (*self.active_comp)?;
                    let comp = p.comp(id)?;
                    let selected = &self.timelines.get(&id)?.selected;
                    let frame = self.times.get(&id).copied().unwrap_or(0);
                    text_panel::Texts::of(
                        id,
                        comp,
                        comp.settings.frame_rate.frame_to_time(frame),
                        p.settings.working_space.is_none(),
                        |l| selected.contains(&l),
                    )
                });
                match texts {
                    Some(t) => {
                        text_panel::show(ui, *tab == Panel::Paragraph, &t, &mut self.pending)
                    }
                    None => widgets::empty(ui, Icon::Text, tr("empty-no-text-layer"), ""),
                }
            }
            (Panel::Preview, _) => {
                let a = padded(ui, |ui| {
                    crate::preview_panel::panel(ui, self.preview, self.playing)
                });
                self.requests.extend(a.map(Request::Run));
            }
            (Panel::Info | Panel::Audio, s) => {
                let open = s.and_then(|s| {
                    let id = (*self.active_comp)?;
                    Some((id, s.doc.project().comp(id)?))
                });
                let Some((id, comp)) = open else {
                    widgets::empty(ui, Icon::Comp, no_comp, pick_comp);
                    return;
                };
                let first = self
                    .timelines
                    .get(&id)
                    .and_then(|t| t.selected.iter().next().copied());
                if *tab == Panel::Info {
                    let layer = first.and_then(|l| comp.layers.get(&l));
                    padded(ui, |ui| crate::info::panel(ui, self.probe, comp, layer));
                    return;
                }
                let frame = self.times.get(&id).copied().unwrap_or(0);
                let sound = first.map(|layer| crate::audio_panel::LayerSound {
                    comp_id: id,
                    comp,
                    layer,
                    t: comp.settings.frame_rate.frame_to_time(frame),
                });
                padded(ui, |ui| {
                    crate::audio_panel::panel(ui, self.meter, sound, &mut self.pending)
                });
            }
            (Panel::Properties, s) => {
                let picked = s.and_then(|s| {
                    let id = (*self.active_comp)?;
                    let layer = self.timelines.get(&id)?.selected.iter().next().copied()?;
                    Some((s, id, layer))
                });
                match picked {
                    None => widgets::empty(ui, Icon::Sliders, tr("empty-no-layer-selected"), ""),
                    Some((s, id, layer)) => {
                        let p = s.doc.project();
                        let Some(comp) = p.comp(id) else {
                            return;
                        };
                        let frame = self.times.get(&id).copied().unwrap_or(0);
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                crate::properties::panel(
                                    ui,
                                    id,
                                    comp,
                                    layer,
                                    frame,
                                    p.settings.working_space.is_none(),
                                    &mut self.pending,
                                );
                                crate::focus::follow(ui);
                            });
                    }
                }
            }
        }
    }
}

/// A panel's content, scrolled when it does not fit.
fn padded<R>(ui: &mut egui::Ui, content: impl FnOnce(&mut egui::Ui) -> R) -> R {
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::new().inner_margin(8).show(ui, content).inner
        })
        .inner
}

impl Panels<'_> {
    /// The composition on screen, with zoom and pan.
    fn composition(
        &mut self,
        ui: &mut egui::Ui,
        s: &Session,
        id: Id,
        cs: &mish_core::project::CompSettings,
    ) {
        let p = widgets::palette(ui);
        let ppp = ui.ctx().pixels_per_point();
        let size = [cs.width, cs.height];
        let frame = self
            .times
            .get(&id)
            .copied()
            .unwrap_or(0)
            .clamp(0, (cs.duration_frames() - 1).max(0));
        let bar_h = 24.0;
        let full = ui.available_rect_before_wrap();
        let area = full.with_max_y(full.bottom() - bar_h);
        let resp = ui.allocate_rect(area, egui::Sense::CLICK | egui::Sense::DRAG);
        let view = self.views.entry(id).or_default();
        view.panel = area.size();

        // Zoom: pinch, or the wheel with the primary key, keeps the point under the
        // pointer still. Pan: two-finger scroll or the wheel, middle-button drag.
        if resp.hovered() {
            let (zoom_delta, scroll, pointer) =
                ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta, i.pointer.hover_pos()));
            if (zoom_delta - 1.0).abs() > 1e-4 {
                let from = view.zoom_of(size, area.size(), ppp);
                let to = (from * zoom_delta).clamp(viewer::ZOOM_STEPS[0], 16.0);
                let anchor = pointer.map_or(Vec2::ZERO, |q| q - area.center());
                view.zoom_at(from, to, anchor, ppp);
            } else if scroll != Vec2::ZERO {
                view.pan += scroll;
            }
        }
        if resp.dragged_by(egui::PointerButton::Middle) {
            view.pan += resp.drag_delta();
        }
        if resp.double_clicked() {
            view.fit();
        }
        let scale = view.scale(size, area.size(), ppp);
        let zoom = scale * ppp;
        let img = Rect::from_center_size(
            area.center() + view.pan,
            Vec2::new(size[0] as f32, size[1] as f32) * scale,
        );
        let downsample = match self.preview.downsample {
            0 => viewer::auto_downsample(zoom),
            d => d,
        };
        // The pixel under the pointer, for the Info panel.
        self.probe.at = ui
            .input(|i| i.pointer.hover_pos())
            .filter(|_| ui.rect_contains_pointer(area))
            .map(|q| (q - img.min) / scale)
            .map(|d| [d.x.floor() as i64, d.y.floor() as i64])
            .filter(|[x, y]| {
                (0..i64::from(size[0])).contains(x) && (0..i64::from(size[1])).contains(y)
            });

        let painter = ui.painter().with_clip_rect(area);
        painter.rect_filled(area, CornerRadius::ZERO, p.base);
        let transparent = viewport::transparent(view);
        let wanted = region::within(view.region, size);
        if transparent && view.look.channel != mish_render::Channel::Alpha {
            let part = wanted.map_or(img, |r| region::on_screen(r, img, scale));
            viewport::checker(ui, &painter.with_clip_rect(part.intersect(area)), img);
        }
        let mut busy = false;
        let mut error = None;
        let mut snapshot = None;
        if let Some(v) = self.viewer.as_deref_mut() {
            v.request(
                s.doc.project(),
                FrameKey {
                    generation: self.generation,
                    comp: id,
                    frame,
                    downsample,
                    revision: s.doc.revision(),
                    transparent,
                    look: view.look,
                    region: wanted,
                },
            );
            busy = v.busy();
            error = v.error.clone();
            // The newest finished frame stays up while the next one renders.
            if let Some((tex, key, _)) = v.shown()
                && key.comp == id
            {
                let place = region::frame_on_screen(size, key.region, key.downsample, img, scale);
                let part = key.region.map_or(img, |r| region::on_screen(r, img, scale));
                painter.with_clip_rect(part.intersect(area)).image(
                    tex,
                    place,
                    Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            }
            snapshot = v.snapshot().map(|(tex, key, _)| {
                // The snapshot may be of another composition, stretched over this one.
                let of = s
                    .doc
                    .project()
                    .comp(key.comp)
                    .map_or(size, |c| [c.settings.width, c.settings.height]);
                let k = img.width() / of[0].max(1) as f32;
                let place = region::frame_on_screen(of, key.region, key.downsample, img, k);
                (tex, place)
            });
            if self.probe.wanted
                && let Some(at) = self.probe.at
            {
                let c = v.pixel(ui.ctx(), size, at);
                self.probe.color = c.map(crate::info::straight);
            }
        }
        painter.rect_stroke(
            img.expand(0.5),
            CornerRadius::ZERO,
            Stroke::new(1.0, p.line),
            egui::StrokeKind::Outside,
        );
        match snapshot {
            Some((tex, place)) => viewport::compare(ui, view, tex, place, img, area),
            None => view.compare = None,
        }
        viewport::overlays(&ui.painter().with_clip_rect(img), view, img, size, scale);
        if let Some(c) = s.doc.project().comp(id) {
            crate::handles::show(
                ui,
                &resp,
                crate::handles::Handles {
                    comp_id: id,
                    project: s.doc.project(),
                    comp: c,
                    t: cs.frame_rate.frame_to_time(frame),
                    img,
                    scale,
                    st: self.timelines.entry(id).or_default(),
                    edits: &mut self.pending,
                },
            );
        }
        if let Some(c) = s.doc.project().comp(id) {
            viewport::guides(
                ui,
                view,
                viewport::Guides {
                    comp_id: id,
                    comp: c,
                    area,
                    img,
                    scale,
                    edits: &mut self.pending,
                },
            );
        }
        region::show(ui, view, id, size, area, img, scale);
        let has_snapshot = snapshot.is_some();
        if let Some(e) = &error {
            painter.text(
                area.center_bottom() - Vec2::new(0.0, 16.0),
                Align2::CENTER_BOTTOM,
                trf("viewer-error", &[("why", e.clone().into())]),
                FontId::proportional(12.0),
                p.error,
            );
        }

        // The viewer's bar: time on the left, resolution and zoom on the right.
        let bar = Rect::from_min_max(
            egui::pos2(full.left(), area.bottom()),
            egui::pos2(full.right(), full.bottom()),
        );
        ui.allocate_rect(bar, egui::Sense::hover());
        let painter = ui.painter().clone();
        painter.line_segment([bar.left_top(), bar.right_top()], Stroke::new(1.0, p.line));
        let cy = bar.center().y;
        let rate = cs.frame_rate.as_f64();
        painter.text(
            egui::pos2(bar.left() + 8.0, cy),
            Align2::LEFT_CENTER,
            timecode(frame, rate),
            FontId::monospace(12.0),
            p.text,
        );
        painter.text(
            egui::pos2(bar.left() + 96.0, cy),
            Align2::LEFT_CENTER,
            trf("viewer-frame", &[("n", frame.into())]),
            FontId::proportional(11.0),
            p.text_dim,
        );
        // Transport, in the middle of the bar.
        let r = Rect::from_center_size(
            bar.center(),
            Vec2::new(crate::preview_panel::TRANSPORT, 22.0),
        );
        if let Some(a) = crate::preview_panel::transport(ui, r, self.playing) {
            self.requests.push(Request::Run(a));
        }
        // Overlays after the time; channel, exposure and the snapshot between the
        // transport and the resolution.
        let view = self.views.entry(id).or_default();
        let left = Rect::from_min_max(
            egui::pos2(bar.left() + 168.0, bar.top() + 1.0),
            egui::pos2(bar.center().x - 68.0, bar.bottom() - 1.0),
        );
        if left.width() > 20.0 {
            viewport::overlay_tools(ui, view, left);
        }
        let right = Rect::from_min_max(
            egui::pos2(bar.center().x + 68.0, bar.top() + 1.0),
            egui::pos2(bar.right() - 112.0, bar.bottom() - 1.0),
        );
        if right.width() > 20.0
            && let Some(a) = viewport::tools(ui, view, right, has_snapshot)
        {
            self.requests.push(Request::Run(a));
        }
        let res = crate::preview_panel::resolution_name(downsample);
        painter.text(
            egui::pos2(bar.right() - 8.0, cy),
            Align2::RIGHT_CENTER,
            format!("{res}   {:.0} %", zoom * 100.0),
            FontId::proportional(11.0),
            p.text_dim,
        );
        if busy {
            // Over the corner of the panel: the bar has no room left for it.
            let text = painter.layout_no_wrap(
                tr("viewer-rendering").to_owned(),
                FontId::proportional(11.0),
                p.text_dim,
            );
            let size = text.size() + Vec2::new(12.0, 6.0);
            let r = Rect::from_min_size(area.right_bottom() - size - Vec2::splat(6.0), size);
            painter.rect_filled(r, CornerRadius::same(4), p.panel);
            painter.galley(r.min + Vec2::new(6.0, 3.0), text, p.text_dim);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::{Lang, tr_in};

    #[test]
    fn frame_rates_and_durations() {
        assert_eq!(timecode(240, 24.0), "0:00:10:00");
        assert_eq!(timecode(86_413, 24.0), "1:00:00:13");
        assert_eq!(timecode(300, 30000.0 / 1001.0), "0:00:10:00");
        let f = |rate: f64, lang| {
            let n = if (rate - rate.round()).abs() < 1e-6 {
                format!("{rate:.0}")
            } else {
                format!("{rate:.2}")
            };
            crate::i18n::trf_in(lang, "fps", &[("rate", n.into())])
        };
        assert_eq!(f(24.0, Lang::En), "24 fps");
        assert_eq!(f(30000.0 / 1001.0, Lang::En), "29.97 fps");
        assert_eq!(f(25.0, Lang::Ru), "25 к/с");
    }

    #[test]
    fn panel_and_layer_names_are_translated() {
        for p in Panel::ALL {
            for lang in Lang::ALL {
                assert_ne!(tr_in(lang, p.title_key()), p.title_key());
            }
        }
        use mish_core::LayerKind;
        for k in [LayerKind::Null, LayerKind::Shape] {
            assert_ne!(tr_in(Lang::Ru, kind_key(&k)), kind_key(&k));
        }
    }
}
