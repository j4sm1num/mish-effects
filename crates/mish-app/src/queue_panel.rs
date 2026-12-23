// SPDX-License-Identifier: GPL-3.0-only
//! The Render Queue panel: what will be written, where, how, and how far it is.

use crate::i18n::{tr, trf};
use crate::icons::{self, Icon};
use crate::queue::{Preset, Queue, State};
use crate::theme::LEMON;
use crate::widgets::{self, ROW};
use egui::{Align2, CornerRadius, FontId, Rect, Sense, Ui, Vec2, pos2};
use mish_core::Project;
use mish_export::Unfit;

pub fn show(ui: &mut Ui, q: &mut Queue, project: Option<&Project>) {
    let p = widgets::palette(ui);
    ui.horizontal(|ui| {
        let ready = project.filter(|p| q.can_start(p));
        if q.rendering() {
            if ui.button(tr("rq-stop")).clicked() {
                q.stop();
            }
        } else {
            let render = egui::Button::new(egui::RichText::new(tr("rq-render")).color(
                if ready.is_some() {
                    egui::Color32::BLACK
                } else {
                    p.text_faint
                },
            ))
            .fill(if ready.is_some() { LEMON } else { p.raised });
            if ui.add_enabled(ready.is_some(), render).clicked()
                && let Some(project) = ready
            {
                q.start(project);
            }
        }
    });
    ui.add_space(6.0);
    if q.items.is_empty() {
        widgets::empty(ui, Icon::Layers, tr("rq-empty"), tr("rq-empty-hint"));
        return;
    }
    let mut remove = None;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            for item in &mut q.items {
                let (rect, _) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), ROW * 2.0 + 8.0),
                    Sense::hover(),
                );
                let painter = ui.painter().clone();
                painter.rect_filled(rect, CornerRadius::same(4), p.raised);
                let top = rect.top() + 4.0 + ROW / 2.0;
                painter.text(
                    pos2(rect.left() + 10.0, top),
                    Align2::LEFT_CENTER,
                    &item.name,
                    FontId::proportional(13.0),
                    p.text,
                );
                painter.text(
                    pos2(rect.left() + 220.0, top),
                    Align2::LEFT_CENTER,
                    trf(
                        "rq-frames",
                        &[
                            ("from", item.range[0].into()),
                            ("to", (item.range[1] - 1).into()),
                        ],
                    ),
                    FontId::proportional(11.0),
                    p.text_dim,
                );
                let idle = matches!(
                    item.state,
                    State::Queued | State::Done(_) | State::Failed(_) | State::Stopped
                );
                // Preset, while it can still change.
                let preset_rect = Rect::from_min_size(
                    pos2(rect.left() + 360.0, rect.top() + 4.0),
                    Vec2::new(220.0, ROW),
                );
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(preset_rect));
                child.add_enabled_ui(item.state == State::Queued, |ui| {
                    egui::ComboBox::from_id_salt(("rq_preset", item.id))
                        .selected_text(tr(item.preset.label_key()))
                        .width(210.0)
                        .show_ui(ui, |ui| {
                            for pr in Preset::ALL {
                                if ui
                                    .selectable_label(item.preset == pr, tr(pr.label_key()))
                                    .clicked()
                                {
                                    item.preset = pr;
                                    item.out.set_extension(pr.extension());
                                }
                            }
                        });
                });
                // Output file: its name, the whole path on hover, click to choose another.
                let out_rect = Rect::from_min_max(
                    pos2(rect.left() + 10.0, rect.top() + 4.0 + ROW),
                    pos2(rect.right() - 280.0, rect.bottom() - 4.0),
                );
                let name = item
                    .out
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let r = ui
                    .interact(
                        out_rect,
                        egui::Id::unique(("rq_out", item.id)),
                        Sense::click(),
                    )
                    .on_hover_text(format!(
                        "{}\n{}",
                        item.out.display(),
                        tr("rq-change-output")
                    ));
                painter.with_clip_rect(out_rect).text(
                    pos2(out_rect.left(), out_rect.center().y),
                    Align2::LEFT_CENTER,
                    name,
                    FontId::monospace(12.0),
                    if r.hovered() { p.text } else { p.text_dim },
                );
                if r.clicked()
                    && item.state == State::Queued
                    && let Some(path) = crate::files::pick_export(&item.name)
                {
                    item.preset = Preset::for_path(&path);
                    item.out = path;
                }
                // State: a progress bar while rendering, a line of text otherwise.
                let state_rect = Rect::from_min_max(
                    pos2(rect.right() - 270.0, rect.top() + 4.0 + ROW),
                    pos2(rect.right() - 36.0, rect.bottom() - 4.0),
                );
                match &item.state {
                    State::Rendering { done, total } if *total > 0 => {
                        let bar = Rect::from_min_size(
                            pos2(state_rect.left(), state_rect.center().y - 3.0),
                            Vec2::new(state_rect.width() * 0.45, 6.0),
                        );
                        painter.rect_filled(bar, CornerRadius::same(3), p.base);
                        let k = (*done as f32 / *total as f32).clamp(0.0, 1.0);
                        painter.rect_filled(
                            Rect::from_min_size(bar.min, Vec2::new(bar.width() * k, bar.height())),
                            CornerRadius::same(3),
                            p.accent,
                        );
                        painter.text(
                            pos2(bar.right() + 8.0, state_rect.center().y),
                            Align2::LEFT_CENTER,
                            trf(
                                "rq-progress",
                                &[("done", (*done).into()), ("total", (*total).into())],
                            ),
                            FontId::proportional(11.0),
                            p.text_dim,
                        );
                    }
                    state => {
                        let unfit = project.and_then(|p| item.unfit(p));
                        let (text, color) = match state {
                            State::Queued if let Some(Unfit::OddSides(w, h)) = unfit => {
                                let sides = [("w", w.into()), ("h", h.into())];
                                (trf("rq-odd-sides", &sides), p.error)
                            }
                            State::Queued => (tr("rq-queued").to_owned(), p.text_dim),
                            State::Rendering { .. } => (tr("rq-starting").to_owned(), p.text_dim),
                            State::Done(what) => {
                                (trf("rq-done", &[("what", what.clone().into())]), p.text)
                            }
                            State::Failed(why) => {
                                (trf("rq-failed", &[("why", why.clone().into())]), p.error)
                            }
                            State::Stopped => (tr("rq-stopped").to_owned(), p.text_dim),
                        };
                        let resp = ui.interact(
                            state_rect,
                            egui::Id::unique(("rq_state", item.id)),
                            Sense::hover(),
                        );
                        painter.with_clip_rect(state_rect).text(
                            pos2(state_rect.left(), state_rect.center().y),
                            Align2::LEFT_CENTER,
                            &text,
                            FontId::proportional(11.0),
                            color,
                        );
                        resp.on_hover_text(text);
                    }
                }
                // Remove, unless it is being rendered.
                if idle {
                    let x = Rect::from_center_size(
                        pos2(rect.right() - 18.0, rect.center().y),
                        Vec2::splat(20.0),
                    );
                    let resp = ui
                        .interact(x, egui::Id::unique(("rq_x", item.id)), Sense::click())
                        .on_hover_text(tr("rq-remove"));
                    icons::paint(
                        ui,
                        Icon::Close,
                        x.shrink(4.0),
                        if resp.hovered() { p.text } else { p.text_faint },
                    );
                    if resp.clicked() {
                        remove = Some(item.id);
                    }
                }
                ui.add_space(4.0);
            }
        });
    if let Some(id) = remove {
        q.remove(id);
    }
}
