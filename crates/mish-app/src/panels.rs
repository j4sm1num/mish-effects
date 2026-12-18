// SPDX-License-Identifier: GPL-3.0-only
//! The dockable panels.

use crate::i18n::{tr, trf};
use crate::icons::{self, Icon};
use crate::session::Session;
use crate::theme;
use crate::viewer::{self, FrameKey, View, Viewer};
use crate::widgets::{self, Lead, ROW, Row};
use egui::{Align2, CornerRadius, FontFamily, FontId, Rect, Stroke, Vec2};
use egui_dock::TabViewer;
use mish_core::layer::Switch;
use mish_core::project::ItemKind;
use mish_core::{Id, Project};
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Panel {
    Project,
    Composition,
    Timeline,
    EffectControls,
}

impl Panel {
    #[cfg(test)]
    pub const ALL: [Panel; 4] = [
        Panel::Project,
        Panel::Composition,
        Panel::Timeline,
        Panel::EffectControls,
    ];

    pub fn title_key(self) -> &'static str {
        match self {
            Panel::Project => "panel-project",
            Panel::Composition => "panel-composition",
            Panel::Timeline => "panel-timeline",
            Panel::EffectControls => "panel-effect-controls",
        }
    }
}

pub struct Panels<'a> {
    pub session: Option<&'a Session>,
    pub active_comp: &'a mut Option<Id>,
    /// Commands from panel widgets, applied after the panels are drawn.
    pub pending: Vec<mish_core::Command>,
    pub viewer: Option<&'a mut Viewer>,
    pub views: &'a mut HashMap<Id, View>,
    pub times: &'a mut HashMap<Id, i64>,
}

fn kind_key(kind: &mish_core::LayerKind) -> &'static str {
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

fn kind_lead(kind: &mish_core::LayerKind) -> Lead {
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

/// Project items under `parent`, folders first, then by name.
fn item_tree(
    ui: &mut egui::Ui,
    p: &Project,
    parent: Option<Id>,
    depth: usize,
    active: &mut Option<Id>,
    row: &mut usize,
) {
    let mut items: Vec<_> = p.items.iter().filter(|(_, i)| i.parent == parent).collect();
    items.sort_by_key(|(id, i)| {
        (
            !matches!(i.kind, ItemKind::Folder),
            i.name.to_lowercase(),
            **id,
        )
    });
    for (id, item) in items {
        *row += 1;
        let alternate = (*row).is_multiple_of(2);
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
                    selected: false,
                    alternate,
                }
                .show(ui);
                if r.clicked() {
                    ui.data_mut(|d| d.insert_temp(key, !open));
                }
                if open {
                    item_tree(ui, p, Some(*id), depth + 1, active, row);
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
                    selected: *active == Some(*id),
                    alternate,
                }
                .show(ui);
                if r.clicked() {
                    *active = Some(*id);
                }
            }
            ItemKind::Footage(f) => {
                let detail = match &f.meta {
                    Some(m) if m.has_video => {
                        format!("{}×{}  {}", m.width, m.height, fps(m.frame_rate.as_f64()))
                    }
                    Some(m) if m.has_audio => tr("footage-audio").to_owned(),
                    _ => String::new(),
                };
                Row {
                    depth,
                    fold: None,
                    lead: Lead::Icon(Icon::Footage),
                    name: &item.name,
                    detail: &detail,
                    selected: false,
                    alternate,
                }
                .show(ui)
                .on_hover_text(&f.path);
            }
        }
    }
}

/// Column header of the timeline layer list.
fn timeline_header(ui: &mut egui::Ui) {
    let p = widgets::palette(ui);
    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.line_segment(
        [rect.left_bottom(), rect.right_bottom()],
        Stroke::new(1.0, p.line),
    );
    let small = FontId::proportional(11.0);
    let cy = rect.center().y;
    for (x, icon) in [(12.0, Icon::Eye), (36.0, Icon::Lock)] {
        icons::paint(
            ui,
            icon,
            Rect::from_center_size(egui::pos2(rect.left() + x, cy), Vec2::splat(12.0)),
            p.text_faint,
        );
    }
    painter.text(
        egui::pos2(rect.left() + 76.0, cy),
        Align2::RIGHT_CENTER,
        "#",
        small.clone(),
        p.text_faint,
    );
    painter.text(
        egui::pos2(rect.left() + 108.0, cy),
        Align2::LEFT_CENTER,
        tr("timeline-layer-name"),
        small.clone(),
        p.text_faint,
    );
    painter.text(
        egui::pos2(rect.right() - 8.0, cy),
        Align2::RIGHT_CENTER,
        tr("timeline-type"),
        small,
        p.text_faint,
    );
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
            (Panel::Project, Some(s)) if s.doc.project().items.is_empty() => {
                widgets::empty(ui, Icon::Folder, tr("empty-project"), "")
            }
            (Panel::Project, Some(s)) => {
                egui::ScrollArea::vertical()
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let mut row = 0;
                        item_tree(ui, s.doc.project(), None, 0, self.active_comp, &mut row);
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
                        let comp = self.active_comp.unwrap_or(Id(0));
                        timeline_header(ui);
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.spacing_mut().item_spacing = Vec2::ZERO;
                                for (n, (id, l)) in c.layers_in_order().enumerate() {
                                    let at = mish_core::LayerRef { comp, layer: id };
                                    self.layer_row(ui, n, at, l);
                                }
                            });
                    }
                    Some(_) => widgets::empty(ui, Icon::Layers, tr("empty-no-layers"), ""),
                    None => widgets::empty(ui, Icon::Layers, no_comp, pick_comp),
                }
            }
            (Panel::Timeline, None) => widgets::empty(ui, Icon::Layers, tr("empty-no-project"), ""),
            (Panel::EffectControls, _) => {
                widgets::empty(ui, Icon::Sliders, tr("empty-no-layer-selected"), "")
            }
        }
    }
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
        let resp = ui.allocate_rect(area, egui::Sense::click_and_drag());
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
            *view = View {
                panel: view.panel,
                ..View::default()
            };
        }
        let scale = view.scale(size, area.size(), ppp);
        let zoom = scale * ppp;
        let img = Rect::from_center_size(
            area.center() + view.pan,
            Vec2::new(size[0] as f32, size[1] as f32) * scale,
        );
        let downsample = viewer::auto_downsample(zoom);

        let painter = ui.painter().with_clip_rect(area);
        painter.rect_filled(area, CornerRadius::ZERO, p.base);
        let mut busy = false;
        let mut error = None;
        if let Some(v) = self.viewer.as_deref_mut() {
            v.request(
                s.doc.project(),
                FrameKey {
                    comp: id,
                    frame,
                    downsample,
                    revision: s.doc.revision(),
                },
            );
            busy = v.busy();
            error = v.error.clone();
            // The newest finished frame stays up while the next one renders.
            if let Some((tex, key, _)) = v.shown()
                && key.comp == id
            {
                painter.image(
                    tex,
                    img,
                    Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                    egui::Color32::WHITE,
                );
            }
        }
        painter.rect_stroke(
            img.expand(0.5),
            CornerRadius::ZERO,
            Stroke::new(1.0, p.line),
            egui::StrokeKind::Outside,
        );
        if let Some(e) = &error {
            painter.text(
                area.center_bottom() - Vec2::new(0.0, 16.0),
                Align2::CENTER_BOTTOM,
                trf("viewer-error", &[("why", e.clone().into())]),
                FontId::proportional(12.0),
                theme::ERROR,
            );
        }

        // The viewer's bar: time on the left, resolution and zoom on the right.
        let bar = Rect::from_min_max(
            egui::pos2(full.left(), area.bottom()),
            egui::pos2(full.right(), full.bottom()),
        );
        ui.allocate_rect(bar, egui::Sense::hover());
        let painter = ui.painter();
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
        let res = match downsample {
            1 => tr("viewer-res-full").to_owned(),
            d => trf("viewer-res-part", &[("d", i64::from(d).into())]),
        };
        painter.text(
            egui::pos2(bar.right() - 8.0, cy),
            Align2::RIGHT_CENTER,
            format!("{res}   {:.0} %", zoom * 100.0),
            FontId::proportional(11.0),
            p.text_dim,
        );
        if busy {
            painter.text(
                egui::pos2(bar.center().x, cy),
                Align2::CENTER_CENTER,
                tr("viewer-rendering"),
                FontId::proportional(11.0),
                p.text_faint,
            );
        }
    }

    /// One layer: switches, number, kind, name. The switches issue commands.
    fn layer_row(
        &mut self,
        ui: &mut egui::Ui,
        n: usize,
        at: mish_core::LayerRef,
        l: &mish_core::Layer,
    ) {
        let p = widgets::palette(ui);
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(Vec2::new(width, ROW), egui::Sense::hover());
        if !n.is_multiple_of(2) {
            ui.painter()
                .rect_filled(rect, CornerRadius::ZERO, p.row_alt);
        }
        let mut child = ui.new_child(
            egui::UiBuilder::new()
                .max_rect(rect)
                .layout(egui::Layout::left_to_right(egui::Align::Center)),
        );
        child.spacing_mut().item_spacing = Vec2::ZERO;
        let dim = !l.switches.visible;
        for (switch, on, on_icon, off_icon, tip) in [
            (
                Switch::Visible,
                l.switches.visible,
                Icon::Eye,
                Icon::EyeOff,
                tr("switch-video"),
            ),
            (
                Switch::Lock,
                l.switches.lock,
                Icon::Lock,
                Icon::Unlock,
                tr("switch-lock"),
            ),
        ] {
            let r = widgets::switch(&mut child, on_icon, off_icon, on, tip);
            if r.clicked() {
                self.pending.push(mish_core::Command::SetSwitch {
                    at,
                    switch,
                    on: !on,
                });
            }
        }
        let painter = ui.painter();
        let cy = rect.center().y;
        painter.text(
            egui::pos2(rect.left() + 76.0, cy),
            Align2::RIGHT_CENTER,
            format!("{}", n + 1),
            FontId::monospace(12.0),
            p.text_dim,
        );
        let lead = Rect::from_center_size(egui::pos2(rect.left() + 92.0, cy), Vec2::splat(16.0));
        match kind_lead(&l.kind) {
            Lead::Icon(icon) => icons::paint(ui, icon, lead, p.text_dim),
            Lead::Swatch(c) => {
                let r = lead.shrink(2.5);
                painter.rect_filled(r, CornerRadius::same(2), c);
                painter.rect_stroke(
                    r,
                    CornerRadius::same(2),
                    Stroke::new(1.0, egui::Color32::from_white_alpha(40)),
                    egui::StrokeKind::Inside,
                );
            }
        }
        let text = if dim { p.text_faint } else { p.text };
        painter
            .with_clip_rect(rect.with_max_x(rect.right() - 96.0))
            .text(
                egui::pos2(rect.left() + 108.0, cy),
                Align2::LEFT_CENTER,
                &l.name,
                FontId::proportional(13.0),
                text,
            );
        painter.text(
            egui::pos2(rect.right() - 8.0, cy),
            Align2::RIGHT_CENTER,
            tr(kind_key(&l.kind)),
            FontId::proportional(11.0),
            p.text_dim,
        );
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
