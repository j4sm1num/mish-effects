// SPDX-License-Identifier: GPL-3.0-only
//! The dockable panels.

use crate::actions::Action;
use crate::effects;
use crate::i18n::{tr, trf};
use crate::icons::Icon;
use crate::project_panel::{self, ProjectState};
use crate::region;
use crate::session::Session;
use crate::text_panel;
use crate::theme;
use crate::timeline::{self, TimelineState};
use crate::viewer::{self, FrameKey, View, Viewer};
use crate::viewport;
use crate::widgets::{self, Lead};
use egui::{Align2, CornerRadius, FontFamily, FontId, Rect, Stroke, Vec2};
use egui_dock::{TabStyle, TabViewer};
use mish_core::Id;
use mish_core::project::ItemKind;
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Panel {
    Project,
    Composition,
    Timeline,
    Properties,
    EffectControls,
    /// The expression of a property.
    Expression,
    Effects,
    RenderQueue,
    Align,
    Character,
    Paragraph,
    Info,
    Audio,
    Preview,
    /// Following points of a picture.
    Tracker,
}

impl Panel {
    /// In the order of the Window menu.
    pub const ALL: [Panel; 15] = [
        Panel::Project,
        Panel::Composition,
        Panel::Timeline,
        Panel::Properties,
        Panel::EffectControls,
        Panel::Expression,
        Panel::Effects,
        Panel::Align,
        Panel::Character,
        Panel::Paragraph,
        Panel::Info,
        Panel::Audio,
        Panel::Preview,
        Panel::Tracker,
        Panel::RenderQueue,
    ];

    /// Stable name for saved workspaces.
    pub fn id(self) -> &'static str {
        match self {
            Panel::Project => "project",
            Panel::Composition => "composition",
            Panel::Timeline => "timeline",
            Panel::Properties => "properties",
            Panel::EffectControls => "effect-controls",
            Panel::Expression => "expression",
            Panel::Effects => "effects",
            Panel::RenderQueue => "render-queue",
            Panel::Align => "align",
            Panel::Character => "character",
            Panel::Paragraph => "paragraph",
            Panel::Info => "info",
            Panel::Audio => "audio",
            Panel::Preview => "preview",
            Panel::Tracker => "tracker",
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
            Panel::EffectControls => "panel-effect-controls",
            Panel::Expression => "panel-expression",
            Panel::Effects => "panel-effects",
            Panel::RenderQueue => "panel-render-queue",
            Panel::Align => "panel-align",
            Panel::Character => "panel-character",
            Panel::Paragraph => "panel-paragraph",
            Panel::Info => "panel-info",
            Panel::Audio => "panel-audio",
            Panel::Preview => "panel-preview",
            Panel::Tracker => "panel-tracker",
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
    pub project: &'a mut ProjectState,
    pub gone: &'a crate::gone::Gone,
    pub proxies: &'a crate::proxies::Proxies,
    /// What the panels ask of the window.
    pub requests: Vec<Request>,
    /// Playback is running.
    pub playing: bool,
    pub queue: &'a mut crate::queue::Queue,
    pub templates: &'a mut Vec<crate::queue::Template>,
    pub preview: &'a mut crate::settings::Preview,
    pub surround: crate::settings::Surround,
    pub probe: &'a mut crate::info::Probe,
    pub meter: &'a crate::audio_panel::Meter,
    pub keymap: &'a crate::actions::Keymap,
    /// There is something to paste.
    pub can_paste: bool,
    pub columns: &'a mut crate::settings::Columns,
    pub waves: &'a mut crate::waveforms::Waveforms,
    /// The tool in the viewer.
    pub drawing: &'a mut crate::drawing::Drawing,
    /// The Tracker panel.
    pub trackers: &'a mut crate::tracker::Trackers,
    /// The Effects & Presets panel.
    pub browser: &'a mut effects::browser::State,
    /// Effects whose parameters are hidden in their panel.
    pub closed_effects: &'a mut std::collections::HashSet<(Id, Id)>,
    /// Where expressions are written.
    pub expression: &'a mut crate::expressions::Editor,
    /// The tab of each panel, to give it the focus.
    pub tabs: &'a mut HashMap<Panel, egui::Id>,
    /// Their names in the room there is.
    pub fitted: &'a HashMap<Panel, crate::tabs::Tab>,
}

/// Work a panel asks the window to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Request {
    Run(crate::actions::Action),
    CompFromFootage(Id),
    AddToComp(Id),
    CompSettings(Id),
    /// Delete what is selected in the Project panel.
    DeleteItems,
    /// This item of the project, or all the selected ones if it is one of them.
    DeleteItem(Id),
    /// Something of the open composition.
    Delete(timeline::Delete),
    HidePanel(Panel),
    /// Go to the texts whose fonts are not on this computer.
    ShowMissingFonts,
    /// Put an effect or a preset there, or on the selected layers.
    Effect(effects::What, Option<effects::Target>),
    /// By its place in the list.
    DeletePreset(usize),
    /// Of the Tracker panel.
    Track(crate::tracker::Ask),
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

/// The same for a time that can be before zero, as a layer can start before its composition.
pub fn signed_timecode(frames: i64, rate: f64) -> String {
    let sign = if frames < 0 { "-" } else { "" };
    format!("{sign}{}", timecode(frames.saturating_abs(), rate))
}

/// What was typed as a timecode, in frames: up to four numbers, the last one frames.
pub fn parse_timecode(text: &str, rate: f64) -> Option<i64> {
    let base = rate.round().max(1.0) as i64;
    let parts: Vec<&str> = text.trim().split([':', ';', '.', ',']).collect();
    if parts.len() > 4 {
        return None;
    }
    let mut frames = 0i64;
    for (part, unit) in parts.iter().rev().zip([1, base, base * 60, base * 3600]) {
        let digits = !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
        let n = part.parse::<i64>().ok().filter(|_| digits)?;
        frames = frames.checked_add(n.checked_mul(unit)?)?;
    }
    // A day and more is a slip of the finger.
    (frames < base * 3600 * 100).then_some(frames)
}

impl TabViewer for Panels<'_> {
    type Tab = Panel;

    fn id(&mut self, tab: &mut Panel) -> egui::Id {
        egui::Id::unique(*tab)
    }

    fn title(&mut self, tab: &mut Panel) -> egui::WidgetText {
        if let Some(t) = self.fitted.get(tab) {
            return t.name.clone().into();
        }
        egui::RichText::new(tr(tab.title_key()))
            .font(FontId::new(12.0, FontFamily::Name(theme::MEDIUM.into())))
            .into()
    }

    fn is_closeable(&self, _tab: &Panel) -> bool {
        false
    }

    fn tab_style_override(&self, tab: &Panel, usual: &TabStyle) -> Option<TabStyle> {
        let minimum_width = Some(self.fitted.get(tab)?.width);
        Some(TabStyle {
            minimum_width,
            ..usual.clone()
        })
    }

    fn on_tab_button(&mut self, tab: &mut Panel, response: &egui::Response) {
        self.tabs.insert(*tab, response.id);
        if self.fitted.get(tab).is_some_and(|t| t.cut) {
            response.clone().on_hover_text(tr(tab.title_key()));
        }
    }

    fn context_menu(&mut self, ui: &mut egui::Ui, tab: &mut Panel, _path: egui_dock::NodePath) {
        if ui.button(tr("panel-hide")).clicked() {
            self.requests.push(Request::HidePanel(*tab));
            ui.close();
        }
    }

    fn ui(&mut self, ui: &mut egui::Ui, tab: &mut Panel) {
        // Also under the edge that keeps the content off the sides.
        let body = ui.max_rect().expand(8.0).intersect(ui.clip_rect());
        crate::backdrop::paint(ui.painter(), body);
        let no_comp = tr("empty-no-comp");
        // One can be chosen only if there is one.
        let comps = self.session.is_some_and(|s| {
            let mut all = s.doc.project().items.values();
            all.any(|i| matches!(i.kind, ItemKind::Comp(_)))
        });
        let pick_comp = tr(if comps {
            "empty-pick-comp"
        } else {
            "empty-first-comp"
        });
        match (*tab, self.session) {
            (Panel::Project, None) => {
                let title = tr("empty-no-project");
                let offers = [Action::OpenProject, Action::NewProject];
                self.offer(ui, (Icon::Folder, title, ""), &offers, true);
            }
            (Panel::Project, Some(s)) => {
                let mut cx = project_panel::Ctx {
                    project: s.doc.project(),
                    active: self.active_comp,
                    requests: &mut self.requests,
                    edits: &mut self.pending,
                    keymap: self.keymap,
                    gone: self.gone,
                    proxies: self.proxies,
                };
                project_panel::show(ui, self.project, &mut cx);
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
                    None => self.offer(
                        ui,
                        (Icon::Comp, no_comp, pick_comp),
                        &[Action::NewComp],
                        true,
                    ),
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
                        let mut delete = None;
                        let mut apply = None;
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
                                style: self.drawing.style,
                                run: &mut run,
                                delete: &mut delete,
                                apply: &mut apply,
                                cached: self.viewer.as_deref().map_or(&[], |v| v.marks(id)),
                                times: self
                                    .viewer
                                    .as_deref()
                                    .map_or_else(Default::default, |v| v.profiler.times(id)),
                            },
                        );
                        self.requests.extend(run.map(Request::Run));
                        self.requests.extend(delete.map(Request::Delete));
                        let apply = apply.map(|(what, to)| Request::Effect(what, Some(to)));
                        self.requests.extend(apply);
                    }
                    Some(_) => {
                        let offers = [Action::NewText, Action::NewSolid, Action::NewShape];
                        let title = tr("empty-no-layers");
                        self.offer(ui, (Icon::Layers, title, ""), &offers, true);
                    }
                    None => self.offer(
                        ui,
                        (Icon::Layers, no_comp, pick_comp),
                        &[Action::NewComp],
                        false,
                    ),
                }
            }
            (Panel::Timeline, None) => widgets::empty(ui, Icon::Layers, tr("empty-no-project"), ""),
            (Panel::Effects, s) => {
                let ready = s.is_some_and(|s| {
                    let p = s.doc.project();
                    let open = self.active_comp.and_then(|id| {
                        let selected = &self.timelines.get(&id)?.selected;
                        Some((p.comp(id)?, selected))
                    });
                    open.is_some_and(|(c, selected)| {
                        let mut layers = selected.iter().filter_map(|l| c.layers.get(l));
                        layers.any(|l| !l.switches.lock && effects::fits(p, l, None))
                    })
                });
                effects::browser::show(ui, self.browser, ready, &mut self.requests);
            }
            (Panel::EffectControls, s) => {
                let picked = s.and_then(|s| {
                    let id = (*self.active_comp)?;
                    let comp = s.doc.project().comp(id)?;
                    let layer = self.timelines.get(&id)?.selected.first().copied()?;
                    Some((s.doc.project(), id, comp, layer))
                });
                let Some((project, comp_id, comp, layer)) = picked else {
                    let hint = self.pick_layer();
                    widgets::empty(ui, Icon::Effect, tr("empty-no-layer-selected"), hint);
                    return;
                };
                let frame = self.times.get(&comp_id).copied().unwrap_or(0);
                let mut cx = effects::controls::Ctx {
                    project,
                    comp_id,
                    comp,
                    layer,
                    t: comp.settings.frame_rate.frame_to_time(frame),
                    st: self.timelines.entry(comp_id).or_default(),
                    closed: self.closed_effects,
                    edits: &mut self.pending,
                    requests: &mut self.requests,
                    keymap: self.keymap,
                    can_paste: self.can_paste,
                    can_keep: self.browser.folder.is_some(),
                    timed: &mut self.columns.times,
                    times: self
                        .viewer
                        .as_deref()
                        .map_or_else(Default::default, |v| v.profiler.times(comp_id)),
                };
                effects::controls::show(ui, &mut cx);
            }
            (Panel::RenderQueue, s) => {
                let project = s.map(|s| s.doc.project());
                let open = self.active_comp.and_then(|id| project?.comp(id));
                let keymap = open.map(|_| self.keymap);
                let mut cx = crate::queue_panel::Ctx {
                    project,
                    gone: self.gone,
                    templates: self.templates,
                    keymap,
                };
                let asked = crate::queue_panel::show(ui, self.queue, &mut cx);
                self.requests.extend(asked.map(Request::Run));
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
                let drawn = crate::expressions::drawn(ui.ctx(), id, comp);
                let scene = crate::align::Scene {
                    project,
                    comp_id: id,
                    comp,
                    drawn: drawn.as_ref().unwrap_or(comp),
                    t: comp.settings.frame_rate.frame_to_time(frame),
                };
                let layers = scene.layers(|l| selected.contains(&l));
                crate::align::show(ui, &scene, &layers, &mut self.pending);
            }
            (Panel::Character | Panel::Paragraph, s) => {
                // With the texts of this moment: it is their letters that are set.
                let settled = s.and_then(|s| {
                    let id = (*self.active_comp)?;
                    let comp = s.doc.project().comp(id)?;
                    let frame = self.times.get(&id).copied().unwrap_or(0);
                    let t = comp.settings.frame_rate.frame_to_time(frame);
                    Some(mish_anim::text::settled(comp, t))
                });
                let texts = s.and_then(|s| {
                    let p = s.doc.project();
                    let id = (*self.active_comp)?;
                    let comp = settled.as_deref()?;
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
                        let t = t.marking(ui.ctx());
                        text_panel::show(ui, *tab == Panel::Paragraph, &t, &mut self.pending)
                    }
                    None if settled.is_some() => {
                        let title = tr("empty-no-text-layer");
                        self.offer(ui, (Icon::Text, title, ""), &[Action::NewText], false);
                    }
                    None => widgets::empty(ui, Icon::Text, tr("empty-no-text-layer"), ""),
                }
            }
            (Panel::Tracker, s) => {
                let open = s.and_then(|s| {
                    let p = s.doc.project();
                    let id = (*self.active_comp)?;
                    Some((p, id, p.comp(id)?))
                });
                let layer = open.and_then(|(p, id, _)| {
                    let selected = &self.timelines.get(&id)?.selected;
                    self.trackers.layer(p, id, selected.first().copied())
                });
                let Some(((project, comp_id, comp), layer)) = open.zip(layer) else {
                    let title = tr("tracker-no-layer");
                    widgets::empty(ui, Icon::Tracker, title, tr("tracker-no-layer-hint"));
                    return;
                };
                let mut cx = crate::tracker::panel::Ctx {
                    project,
                    comp_id,
                    comp,
                    layer,
                    frame: self.times.entry(comp_id).or_insert(0),
                    edits: &mut self.pending,
                    requests: &mut self.requests,
                };
                crate::tracker::panel::show(ui, self.trackers, &mut cx);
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
            (Panel::Expression, s) => {
                let empty = mish_core::Project::default();
                let p = s.map_or(&empty, |s| s.doc.project());
                self.expression.show(ui, p, &mut self.pending);
            }
            (Panel::Properties, s) => {
                let picked = s.and_then(|s| {
                    let id = (*self.active_comp)?;
                    let layer = self.timelines.get(&id)?.selected.iter().next().copied()?;
                    Some((s, id, layer))
                });
                match picked {
                    None => {
                        let hint = self.pick_layer();
                        widgets::empty(ui, Icon::Sliders, tr("empty-no-layer-selected"), hint);
                    }
                    Some((s, id, layer)) => {
                        let p = s.doc.project();
                        let Some(comp) = p.comp(id) else {
                            return;
                        };
                        let frame = self.times.get(&id).copied().unwrap_or(0);
                        let t = comp.settings.frame_rate.frame_to_time(frame);
                        let comp = &*mish_anim::text::settled(comp, t);
                        let st = self.timelines.entry(id).or_default();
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
                                    p.peek_id(),
                                    st,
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
    /// An empty panel with buttons to go on with. The first is the main one if this is the
    /// `next` step.
    fn offer(
        &mut self,
        ui: &mut egui::Ui,
        (icon, title, hint): (Icon, &str, &str),
        all: &[Action],
        next: bool,
    ) {
        let main = all.first().copied().filter(|_| next);
        let asked = widgets::empty_with(ui, icon, title, hint, self.keymap, all, main);
        self.requests.extend(asked.map(Request::Run));
    }

    /// How a layer is selected, if there is one.
    fn pick_layer(&self) -> &'static str {
        let comp = self
            .session
            .and_then(|s| s.doc.project().comp((*self.active_comp)?));
        match comp {
            Some(c) if !c.order.is_empty() => tr("empty-pick-layer"),
            _ => "",
        }
    }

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
        let mut area = full.with_max_y(full.bottom() - bar_h);
        // The tools down the left side, unless there is no room for the picture then.
        let strip = area.with_max_x(area.left() + 32.0);
        if area.width() > 160.0 {
            area.min.x = strip.right();
            let encoded = s.doc.project().settings.working_space.is_none();
            let tool = crate::drawing::strip(ui, strip, self.drawing, self.keymap, encoded);
            self.requests.extend(tool.map(Request::Run));
        }
        let resp = ui.allocate_rect(area, egui::Sense::CLICK | egui::Sense::DRAG);
        let view = self.views.entry(id).or_default();
        view.panel = area.size();
        let pixel = cs.pixel_ratio() as f32;

        // Zoom: pinch, or the wheel with the primary key, keeps the point under the
        // pointer still. Pan: two-finger scroll or the wheel, middle-button drag.
        if resp.hovered() {
            let (zoom_delta, scroll, pointer) =
                ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta, i.pointer.hover_pos()));
            if (zoom_delta - 1.0).abs() > 1e-4 {
                let from = view.zoom_of(size, pixel, area.size(), ppp);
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
        // Also over what lies on the picture, like the handles of a layer.
        if ui.rect_contains_pointer(area) {
            use crate::drawing::Tool;
            let picking = crate::pick::now(ui.ctx());
            widgets::explain(
                ui.ctx(),
                match self.drawing.tool() {
                    _ if picking.is_some_and(|p| p.objects) => "hint-pick-objects",
                    _ if picking.is_some() => "hint-pick",
                    Tool::Select => "hint-select",
                    Tool::Pen => "hint-pen",
                    Tool::Text => "hint-text",
                    Tool::Rectangle | Tool::Ellipse | Tool::Polygon | Tool::Star => "hint-figure",
                },
            );
        }
        // Two quick clicks with a tool are two clicks.
        let selecting = self.drawing.tool() == crate::drawing::Tool::Select;
        if resp.double_clicked() && selecting && crate::pick::now(ui.ctx()).is_none() {
            view.fit();
        }
        let scale = view.scale(size, pixel, area.size(), ppp);
        // The picture has to be fine enough both ways.
        let fine = scale * ppp * pixel.max(1.0);
        let zoom = scale * ppp;
        let scale = Vec2::new(scale * pixel, scale);
        let img = Rect::from_center_size(
            area.center() + view.pan,
            Vec2::new(size[0] as f32, size[1] as f32) * scale,
        );
        let downsample = match self.preview.downsample {
            0 => viewer::auto_downsample(fine),
            d => d,
        };
        let wanted = region::within(view.region, size);
        let base = viewer::fitting_downsample(size, wanted, downsample);
        let now = (id, s.doc.revision(), if self.playing { 0 } else { frame });
        let down = self.preview.adaptive && ui.input(|i| i.pointer.any_down());
        let downsample = match self.viewer.as_deref_mut() {
            Some(v) => v.adaptive.resolution(down, now, base),
            None => base,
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
        painter.rect_filled(area, CornerRadius::ZERO, p.around_image(self.surround));
        let transparent = viewport::transparent(view);
        if transparent && view.look.channel != mish_render::Channel::Alpha {
            let part = wanted.map_or(img, |r| region::on_screen(r, img, scale));
            viewport::checker(ui, &painter.with_clip_rect(part.intersect(area)), img);
        }
        let picking = crate::pick::now(ui.ctx()).filter(|_| self.viewer.is_some());
        let other = picking.map(|p| p.project(s.doc.project(), s.doc.revision()));
        let (project, revision) = match &other {
            Some((p, n)) => (p, *n),
            None => (s.doc.project(), s.doc.revision()),
        };
        let mut busy = false;
        let mut error = None;
        let mut snapshot = None;
        if let Some(v) = self.viewer.as_deref_mut() {
            let key = FrameKey {
                generation: self.generation,
                comp: id,
                frame,
                downsample,
                revision,
                transparent,
                look: match picking {
                    Some(_) => mish_render::Look::default(),
                    None => view.look,
                },
                region: wanted,
                shaders: v.shaders.edition,
                raw: picking.is_some(),
            };
            v.base = base;
            v.request(project, key);
            let calm = picking.is_none();
            let ahead =
                calm && self.preview.ahead && !self.queue.busy() && !v.adaptive.is_dragging();
            let calm = calm && !self.playing && !self.queue.busy() && !v.adaptive.is_dragging();
            v.measure(ui.ctx(), project, key, self.columns.times, calm);
            v.count(ui.ctx(), project, key, calm);
            v.look_ahead(project, key, ahead, self.preview.range, self.playing);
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
                let k = Vec2::new(k, k / pixel);
                let place = region::frame_on_screen(of, key.region, key.downsample, img, k);
                (tex, place)
            });
            if let Some(p) = picking {
                if p.objects {
                    let t = cs.frame_rate.frame_to_time(frame);
                    pick_object(ui, &resp, p, (s.doc.project(), id, t), (img, scale));
                } else {
                    pick_color(ui, &resp, v, (p, revision), size, self.probe.at);
                }
            } else if self.probe.wanted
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
        // All that lies over the picture ends where the viewer does, for the pointer too: at a
        // large zoom the picture is wider than that, and so are frames, handles and paths.
        let whole = ui.clip_rect();
        ui.set_clip_rect(area.intersect(whole));
        let over = ui.painter().with_clip_rect(img.intersect(ui.clip_rect()));
        viewport::overlays(&over, view, img, size, scale);
        // The next click is for the colour, whatever lies there.
        let all = s.doc.project().comp(id).filter(|_| picking.is_none());
        if let Some(c) = all {
            let dragged = effects::dragged_over(ui, area);
            let drawn = crate::expressions::drawn(ui.ctx(), id, c);
            // And with the texts of this moment.
            let t = cs.frame_rate.frame_to_time(frame);
            let drawn = mish_anim::text::settled(drawn.as_ref().unwrap_or(c), t);
            let handles = crate::handles::Handles {
                comp_id: id,
                project: s.doc.project(),
                comp: c,
                drawn: &drawn,
                t: cs.frame_rate.frame_to_time(frame),
                img,
                scale,
                st: self.timelines.entry(id).or_default(),
                drawing: self.drawing,
                edits: &mut self.pending,
            };
            // An effect held over the picture is for the layer under the pointer.
            if let Some((what, q, dropped)) = dragged
                && let Some((layer, quad)) = handles.under_pointer(q)
            {
                let line = egui::Shape::closed_line(quad.to_vec(), Stroke::new(2.0, p.accent));
                ui.painter().add(line);
                if dropped {
                    let to = effects::Target { layer, index: None };
                    self.requests.push(Request::Effect(what, Some(to)));
                }
            }
            let (right, q) =
                ui.input(|i| (i.pointer.secondary_clicked(), i.pointer.interact_pos()));
            let under = q.filter(|_| right).and_then(|q| handles.under_pointer(q));
            let held = crate::handles::show(ui, &resp, handles);
            // Over the handles, and so before them.
            if self.trackers.is_shown(ui.ctx()) {
                let selected = self.timelines.get(&id);
                let selected = selected.and_then(|t| t.selected.first().copied());
                if let Some(l) = self.trackers.layer(s.doc.project(), id, selected) {
                    let picture = crate::tracker::view::Picture {
                        comp_id: id,
                        comp: c,
                        drawn: &drawn,
                        t,
                        area,
                        img,
                        scale,
                        edits: &mut self.pending,
                    };
                    crate::tracker::view::show(ui, self.trackers, l, picture);
                }
            }
            // A right click is about the layer under the pointer, which it selects, or about the
            // picture. The handles around a small layer may be all there is of it. A tool has uses
            // of its own for such a click.
            if selecting {
                let slot = egui::Id::unique("picture-menu");
                let asks = resp.secondary_clicked() || right && held.is_some();
                if asks {
                    let layer = held.or(under.map(|(l, _)| l));
                    let st = self.timelines.entry(id).or_default();
                    if let Some(l) = layer
                        && !st.selected.contains(&l)
                    {
                        st.selected.clear();
                        st.selected.insert(l);
                        st.clear_parts();
                    }
                    ui.data_mut(|d| d.insert_temp(slot, layer));
                }
                let about: Option<Id> = ui.data(|d| d.get_temp(slot)).flatten();
                let layer = about.and_then(|l| c.layers.get(&l));
                let (keymap, can_paste) = (self.keymap, self.can_paste);
                let set = if asks {
                    Some(true)
                } else {
                    resp.clicked().then_some(false)
                };
                let mut asked = None;
                egui::Popup::menu(&resp)
                    .open_memory(set.map(egui::SetOpenCommand::Bool))
                    .at_pointer_fixed()
                    .show(|ui| asked = viewport::menu(ui, keymap, layer, can_paste));
                self.requests.extend(asked.map(Request::Run));
            }
        }
        if let Some(c) = all {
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
        if picking.is_none() {
            region::show(ui, view, id, size, area, img, scale);
        }
        ui.set_clip_rect(whole);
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
        // The font and its size can be chosen, so what comes next goes by where this ends.
        let time = painter.text(
            egui::pos2(bar.left() + 8.0, cy),
            Align2::LEFT_CENTER,
            signed_timecode(frame + cs.first_frame(), rate),
            FontId::monospace(12.0),
            p.text,
        );
        // Transport, in the middle of the bar.
        let r = Rect::from_center_size(
            bar.center(),
            Vec2::new(crate::preview_panel::TRANSPORT, 22.0),
        );
        let label = painter.layout_no_wrap(
            trf("viewer-frame", &[("n", frame.into())]),
            FontId::proportional(11.0),
            p.text_dim,
        );
        let from = (time.right() + 12.0).max(bar.left() + 96.0);
        let mut used = from;
        if from + label.size().x + 4.0 <= r.left() {
            used += label.size().x + 12.0;
            painter.galley(
                egui::pos2(from, cy - label.size().y / 2.0),
                label,
                p.text_dim,
            );
        }
        if let Some(a) = crate::preview_panel::transport(ui, r, self.playing) {
            self.requests.push(Request::Run(a));
        }
        // Overlays after the time; channel, exposure and the snapshot between the
        // transport and the resolution.
        let view = self.views.entry(id).or_default();
        let left = Rect::from_min_max(
            egui::pos2(used.max(bar.left() + 168.0), bar.top() + 1.0),
            egui::pos2(bar.center().x - 68.0, bar.bottom() - 1.0),
        );
        // There may be none.
        let left = left.with_max_x(left.max.x.max(left.min.x));
        let end = viewport::Ends::new(ui, downsample, zoom);
        // The last thing in the bar, whatever else has room.
        let corner = Rect::from_center_size(egui::pos2(bar.right() - 14.0, cy), Vec2::splat(20.0));
        let whole = crate::actions::Action::FullScreen;
        let mut child = ui.new_child(egui::UiBuilder::new().max_rect(corner));
        let name = tr(whole.label_key());
        let button = widgets::icon_button_small(&mut child, crate::icons::Icon::FullScreen, name);
        if button.clicked() {
            self.requests.push(Request::Run(whole));
        }
        let at = egui::pos2(corner.left() - 4.0 - end.width(), cy);
        let mut right = Rect::from_min_max(
            egui::pos2(bar.center().x + 68.0, bar.top() + 1.0),
            egui::pos2((at.x - 8.0).min(bar.right() - 112.0), bar.bottom() - 1.0),
        );
        // The tools say why the picture looks as it does, which matters more than its size.
        if right.width() >= viewport::LEAST {
            end.show(ui, at, view, self.preview, ppp);
        } else {
            right.max.x = corner.left() - 4.0;
        }
        if right.width() >= viewport::LEAST
            && let Some(a) = viewport::tools(ui, view, [left, right], has_snapshot)
        {
            self.requests.push(Request::Run(a));
        }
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

/// A click in the picture that is for an object.
fn pick_object(
    ui: &egui::Ui,
    resp: &egui::Response,
    pick: crate::pick::Pick,
    (project, comp, t): (&mish_core::Project, Id, mish_core::Time),
    (img, scale): (Rect, Vec2),
) {
    let ctx = ui.ctx();
    if ui.input(|i| i.key_pressed(egui::Key::Escape) || i.pointer.secondary_clicked()) {
        crate::pick::cancel(ctx);
        return;
    }
    if resp.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
    }
    let q = resp.interact_pointer_pos().filter(|_| resp.clicked());
    let Some((q, c)) = q.zip(project.comp(comp)) else {
        return;
    };
    let at = (q - img.min) / scale;
    let drawn = crate::expressions::drawn(ctx, comp, c);
    let at = [f64::from(at.x), f64::from(at.y)];
    pick.look(ctx, project, drawn.as_ref().unwrap_or(c), t, at);
}

/// The pipette over the picture: a patch with the colour under it, and the click that takes it.
fn pick_color(
    ui: &egui::Ui,
    resp: &egui::Response,
    v: &mut Viewer,
    (pick, revision): (crate::pick::Pick, u64),
    size: [u32; 2],
    under: Option<[i64; 2]>,
) {
    let ctx = ui.ctx();
    if ui.input(|i| i.key_pressed(egui::Key::Escape) || i.pointer.secondary_clicked()) {
        crate::pick::cancel(ctx);
        return;
    }
    if resp.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::Crosshair);
    }
    if resp.clicked()
        && let Some(at) = under
    {
        pick.click(ctx, at);
    }
    let Some(at) = pick.clicked.or(under) else {
        return;
    };
    // Where there is nothing, there is no colour.
    let seen = v.mean(ctx, size, at, revision).filter(|c| c[3] > 0.0);
    let Some([r, g, b, a]) = seen else {
        return;
    };
    let color = [r, g, b].map(|c| f64::from(c / a).min(1.0));
    if pick.clicked.is_some() {
        pick.give(ctx, color);
        return;
    }
    if let Some(q) = ui.input(|i| i.pointer.hover_pos()) {
        let p = widgets::palette(ui);
        let [r, g, b] = color.map(|c| (c * 255.0).round() as u8);
        let patch = Rect::from_min_size(q + Vec2::splat(12.0), Vec2::splat(28.0));
        let painter = ui.painter().with_clip_rect(resp.rect);
        let round = CornerRadius::same(3);
        painter.rect_filled(patch, round, egui::Color32::from_rgb(r, g, b));
        let line = Stroke::new(1.0, p.line);
        painter.rect_stroke(patch, round, line, egui::StrokeKind::Outside);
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
        assert_eq!(signed_timecode(-30, 25.0), "-0:00:01:05");
        assert_eq!(parse_timecode("1:00:00:13", 24.0), Some(86_413));
        assert_eq!(parse_timecode(" 01;02 ", 30000.0 / 1001.0), Some(32));
        assert_eq!(parse_timecode("40", 25.0), Some(40));
        for wrong in ["", ":", "1::2", "-5", "+5", "a", "1:2:3:4:5", "999:0:0:0"] {
            assert_eq!(parse_timecode(wrong, 25.0), None, "{wrong}");
        }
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
