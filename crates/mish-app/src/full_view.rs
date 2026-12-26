// SPDX-License-Identifier: GPL-3.0-only
//! The composition on the whole screen, with nothing over it: to look at, not to work on. A bar
//! with the time and the transport comes with the pointer and goes a moment after it rests.

use crate::actions::Action;
use crate::i18n::{tr, trf};
use crate::icons::Icon;
use crate::panels::{signed_timecode, timecode};
use crate::settings::Preview;
use crate::viewer::{self, FrameKey, Viewer};
use crate::{preview_panel, region, widgets};
use egui::{
    Align2, Color32, CornerRadius, FontId, Pos2, Rect, Response, Sense, Stroke, Ui, Vec2, pos2,
};
use mish_core::project::Comp;
use mish_core::{Id, Project};

/// How long the bar stays when the pointer rests, in seconds.
const STAYS: f64 = 2.5;
const BAR: f32 = 56.0;
/// Room beside what is in the bar.
const SIDE: f32 = 16.0;

/// The view while it is open.
#[derive(Debug)]
pub struct FullView {
    /// The window filled the screen before.
    pub was: bool,
    /// The system has brought it there, so that it can be told when somebody takes it back.
    there: bool,
    /// When the pointer moved last.
    moved: f64,
    /// While the line of the time is held: if it played before.
    held: Option<bool>,
}

/// What is asked of the application.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ask {
    Run(Action),
    /// Go to this frame, without playing.
    Seek(i64),
}

pub struct Ctx<'a> {
    pub project: &'a Project,
    pub revision: u64,
    pub id: Id,
    pub comp: &'a Comp,
    pub frame: i64,
    pub viewer: Option<&'a mut Viewer>,
    pub generation: u64,
    pub preview: &'a mut Preview,
    pub playing: bool,
    /// The queue renders and needs the graphics card.
    pub rendering: bool,
}

/// What can be done here. What changes the project cannot: nobody would see on what.
pub fn allows(a: Action) -> bool {
    matches!(
        a,
        Action::Play
            | Action::PrevFrame
            | Action::NextFrame
            | Action::Back10
            | Action::Forward10
            | Action::FirstFrame
            | Action::LastFrame
            | Action::PrevMarker
            | Action::NextMarker
            | Action::FullScreen
    )
}

impl FullView {
    /// `was`: the window fills the screen already. `now`: the time of the window.
    pub fn new(was: bool, now: f64) -> FullView {
        FullView {
            was,
            there: false,
            moved: now,
            held: None,
        }
    }

    /// The window was taken off the whole screen by other means.
    pub fn left(&mut self, on: Option<bool>) -> bool {
        self.there |= on == Some(true);
        self.there && on == Some(false)
    }

    /// Draw it over all of `ui`.
    pub fn show(&mut self, ui: &mut Ui, mut cx: Ctx<'_>) -> Vec<Ask> {
        let mut asks = Vec::new();
        let area = ui.max_rect();
        ui.painter()
            .rect_filled(area, CornerRadius::ZERO, Color32::BLACK);
        let picture = ui.interact(area, egui::Id::unique(("full_view", cx.id)), Sense::CLICK);
        self.picture(ui, area, &mut cx);
        if picture.clicked() {
            asks.push(Ask::Run(Action::Play));
        }
        if picture.double_clicked() {
            asks.push(Ask::Run(Action::FullScreen));
        }

        let bar = area.with_min_y(area.bottom() - BAR);
        let (now, moves, over, keys) = ui.input(|i| {
            let p = &i.pointer;
            (
                i.time,
                p.delta() != Vec2::ZERO || p.any_down(),
                p.hover_pos().is_some_and(|q| bar.contains(q)),
                i.key_pressed(egui::Key::Tab),
            )
        });
        if moves || keys {
            self.moved = now;
        }
        let rests = now - self.moved;
        if rests < STAYS || over || self.held.is_some() {
            self.bar(ui, bar, &mut cx, &mut asks);
            let left = (STAYS - rests).max(0.05);
            ui.ctx()
                .request_repaint_after(std::time::Duration::from_secs_f64(left));
        } else {
            ui.ctx().set_cursor_icon(egui::CursorIcon::None);
        }
        asks
    }

    fn picture(&self, ui: &Ui, area: Rect, cx: &mut Ctx<'_>) {
        let s = &cx.comp.settings;
        let (size, pixel) = ([s.width, s.height], s.pixel_ratio() as f32);
        let whole = Vec2::new(size[0] as f32 * pixel, size[1] as f32);
        let scale = (area.width() / whole.x).min(area.height() / whole.y);
        let img = Rect::from_center_size(area.center(), whole * scale);
        let fine = scale * ui.ctx().pixels_per_point() * pixel.max(1.0);
        let base = match cx.preview.downsample {
            0 => viewer::auto_downsample(fine),
            d => d,
        };
        let base = viewer::fitting_downsample(size, None, base);
        let Some(v) = cx.viewer.as_deref_mut() else {
            return;
        };
        let down = cx.preview.adaptive && self.held.is_some();
        let now = (cx.id, cx.revision, if cx.playing { 0 } else { cx.frame });
        let key = FrameKey {
            generation: cx.generation,
            comp: cx.id,
            frame: cx.frame,
            downsample: v.adaptive.resolution(down, now, base),
            revision: cx.revision,
            transparent: false,
            look: Default::default(),
            region: None,
            shaders: v.shaders.edition,
        };
        v.base = base;
        v.request(cx.project, key);
        let ahead = cx.preview.ahead && !cx.rendering && !v.adaptive.is_dragging();
        v.look_ahead(cx.project, key, ahead, cx.preview.range, cx.playing);
        let painter = ui.painter().with_clip_rect(area);
        // The newest finished frame stays up while the next one renders; at first it is the one
        // of the panel, which may be a part.
        if let Some((tex, key, _)) = v.shown()
            && key.comp == cx.id
        {
            let scale = Vec2::new(scale * pixel, scale);
            let place = region::frame_on_screen(size, key.region, key.downsample, img, scale);
            let part = key.region.map_or(img, |r| region::on_screen(r, img, scale));
            let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
            painter
                .with_clip_rect(part.intersect(area))
                .image(tex, place, uv, Color32::WHITE);
        }
        if let Some(e) = &v.error {
            painter.text(
                area.center(),
                Align2::CENTER_CENTER,
                trf("viewer-error", &[("why", e.clone().into())]),
                FontId::proportional(13.0),
                widgets::palette(ui).error,
            );
        }
    }

    fn bar(&mut self, ui: &mut Ui, bar: Rect, cx: &mut Ctx<'_>, asks: &mut Vec<Ask>) {
        let p = widgets::palette(ui);
        // What is under it is not clicked through it.
        ui.interact(bar, egui::Id::unique("full_view_bar"), Sense::CLICK);
        let painter = ui.painter().clone();
        painter.rect_filled(bar, CornerRadius::ZERO, p.panel);
        painter.line_segment([bar.left_top(), bar.right_top()], Stroke::new(1.0, p.line));
        self.line(ui, bar, cx, asks);

        let s = &cx.comp.settings;
        let (rate, cy) = (s.frame_rate.as_f64(), bar.bottom() - 18.0);
        let time = painter.text(
            pos2(bar.left() + SIDE, cy),
            Align2::LEFT_CENTER,
            signed_timecode(cx.frame + s.first_frame(), rate),
            FontId::monospace(12.0),
            p.text,
        );
        painter.text(
            pos2(time.right() + 6.0, cy),
            Align2::LEFT_CENTER,
            format!("/ {}", timecode(s.duration_frames(), rate)),
            FontId::monospace(12.0),
            p.text_dim,
        );
        let middle = Rect::from_center_size(
            pos2(bar.center().x, cy),
            Vec2::new(preview_panel::TRANSPORT, 22.0),
        );
        asks.extend(preview_panel::transport(ui, middle, cx.playing).map(Ask::Run));

        let right = Rect::from_min_max(
            pos2(middle.right() + 8.0, cy - 11.0),
            pos2(bar.right() - SIDE + 4.0, cy + 11.0),
        );
        let layout = egui::Layout::right_to_left(egui::Align::Center);
        let mut ui = ui.new_child(egui::UiBuilder::new().max_rect(right).layout(layout));
        ui.spacing_mut().item_spacing.x = 4.0;
        if widgets::icon_button_small(&mut ui, Icon::Window, tr("full-view-leave")).clicked() {
            asks.push(Ask::Run(Action::FullScreen));
        }
        let o = &mut *cx.preview;
        let sound = if o.sound { Icon::Sound } else { Icon::SoundOff };
        if widgets::toggle_small(&mut ui, sound, o.sound, true, tr("preview-sound")).clicked() {
            o.sound = !o.sound;
        }
        if widgets::toggle_small(&mut ui, Icon::Loop, o.repeat, true, tr("preview-loop")).clicked()
        {
            o.repeat = !o.repeat;
        }
    }

    /// The line of the time: what is ready to play, where it is, and where to go.
    fn line(&mut self, ui: &mut Ui, bar: Rect, cx: &Ctx<'_>, asks: &mut Vec<Ask>) -> Response {
        let p = widgets::palette(ui);
        let s = &cx.comp.settings;
        let len = s.duration_frames().max(1);
        let line = Rect::from_center_size(
            pos2(bar.center().x, bar.top() + 14.0),
            Vec2::new((bar.width() - 2.0 * SIDE).max(1.0), 4.0),
        );
        let x_of = |f: f64| line.left() + (f / len as f64) as f32 * line.width();
        let frame_at = |x: f32| {
            let part = f64::from((x - line.left()) / line.width());
            ((part * len as f64).floor() as i64).clamp(0, len - 1)
        };
        let painter = ui.painter().clone();
        painter.rect_filled(line, CornerRadius::same(2), p.line);
        let fr = s.frame_rate;
        let [a, b] = cx.comp.work_area.map(|t| x_of(fr.time_to_frame(t) as f64));
        let work = Rect::from_x_y_ranges(a..=b.max(a), line.y_range());
        painter.rect_filled(work.intersect(line), CornerRadius::same(2), p.text_faint);
        if let Some(v) = cx.viewer.as_deref() {
            let above = line.translate(Vec2::new(0.0, -4.0));
            crate::cache_bar::paint(v.marks(cx.id), &painter, above, &p, x_of);
        }
        let x = x_of(cx.frame as f64);
        let head = Rect::from_center_size(pos2(x, line.center().y), Vec2::new(4.0, 14.0));
        painter.rect_filled(head, CornerRadius::same(2), p.accent);

        let resp = ui.interact(
            line.expand2(Vec2::new(6.0, 9.0)),
            egui::Id::unique(("full_view_line", cx.id)),
            Sense::CLICK | Sense::DRAG,
        );
        resp.widget_info(|| egui::WidgetInfo::slider(true, cx.frame as f64, tr("full-view-time")));
        let at = ui.input(|i| i.pointer.interact_pos());
        if resp.is_pointer_button_down_on() {
            self.held.get_or_insert(cx.playing);
            asks.extend(at.map(|q| Ask::Seek(frame_at(q.x))));
        } else if let Some(true) = self.held.take() {
            // On from where it was let go.
            asks.push(Ask::Run(Action::Play));
        }
        let rate = fr.as_f64();
        let there = ui.input(|i| i.pointer.hover_pos()).map(|q| frame_at(q.x));
        resp.on_hover_text_at_pointer(signed_timecode(
            there.unwrap_or(cx.frame) + s.first_frame(),
            rate,
        ))
    }
}
