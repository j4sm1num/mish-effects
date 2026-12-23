// SPDX-License-Identifier: GPL-3.0-only
//! The time each layer takes, for the timeline: measured in the background once the
//! picture has settled, on a graphics device of its own, so that the window never waits.
//!
//! The thread, its device and its media helper are there only while the column is shown.

use crate::i18n::trf;
use crate::theme::Palette;
use crate::viewer::{self, FrameKey};
use crate::worker::Worker;
use egui::{Align2, CornerRadius, FontId, Rect, Vec2, pos2};
use mish_core::{Id, Project};
use mish_render::{CancelToken, Engine, FootageMedia, Media, NoMedia, Profile};
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::Duration;

/// How long nothing may have changed before it measures.
const QUIET: Duration = Duration::from_millis(300);
/// Frames measured; each layer gets the middle one. They follow each other, so footage is
/// decoded anew for each as it is in playback.
const FRAMES: i64 = 3;

struct Question {
    key: FrameKey,
    project: Project,
    cancel: CancelToken,
}

struct Answer {
    key: FrameKey,
    result: Result<Profile, String>,
}

struct Thread {
    questions: Option<Sender<Question>>,
    answers: Receiver<Answer>,
    _worker: Worker,
}

impl Drop for Thread {
    fn drop(&mut self) {
        // Ends the thread, for which the worker waits.
        self.questions = None;
    }
}

#[derive(Default)]
pub struct Profiler {
    thread: Option<Thread>,
    asked: Option<FrameKey>,
    cancel: CancelToken,
    /// What was measured last, and for what.
    found: Option<(FrameKey, Profile)>,
    error: Option<String>,
}

/// What the timeline shows.
#[derive(Clone, Copy, Default)]
pub struct Times<'a> {
    pub profile: Option<&'a Profile>,
    /// It is of the frame on screen, not of the one before.
    pub fresh: bool,
    pub error: Option<&'a str>,
}

impl Profiler {
    /// Measure this frame; `None` for not now.
    pub fn ask(&mut self, ctx: &egui::Context, project: &Project, key: Option<FrameKey>) {
        if self.asked == key {
            return;
        }
        self.cancel.cancel();
        self.asked = key;
        let Some(key) = key else { return };
        // Back at the frame measured last.
        if self.found.as_ref().is_some_and(|(k, _)| *k == key) {
            return;
        }
        let thread = self.thread.get_or_insert_with(|| {
            let (questions, rx) = mpsc::channel();
            let (tx, answers) = mpsc::channel();
            let ctx = ctx.clone();
            let worker = Worker::spawn("mish-profiler", move || work(&rx, &tx, &ctx));
            Thread {
                questions: worker.is_ok().then_some(questions),
                answers,
                _worker: worker.unwrap_or_default(),
            }
        });
        self.cancel = CancelToken::new();
        let sent = thread.questions.as_ref().is_some_and(|q| {
            q.send(Question {
                key,
                project: project.clone(),
                cancel: self.cancel.clone(),
            })
            .is_ok()
        });
        if !sent {
            self.error = Some(crate::i18n::tr("viewer-stopped").to_owned());
        }
    }

    /// The column is hidden: give everything back.
    pub fn stop(&mut self) {
        self.cancel.cancel();
        *self = Profiler::default();
    }

    pub fn poll(&mut self) {
        let Some(t) = &self.thread else { return };
        for a in t.answers.try_iter() {
            match a.result {
                Ok(p) => {
                    self.found = Some((a.key, p));
                    self.error = None;
                }
                Err(e) if self.asked == Some(a.key) => self.error = Some(e),
                Err(_) => {}
            }
        }
    }

    /// Something is being measured, and other work would disturb it.
    pub fn is_busy(&self) -> bool {
        let done = self.found.as_ref().map(|(k, _)| *k);
        self.asked.is_some() && self.error.is_none() && done != self.asked
    }

    pub fn times(&self, comp: Id) -> Times<'_> {
        let found = self.found.as_ref().filter(|(k, _)| k.comp == comp);
        Times {
            profile: found.map(|(_, p)| p),
            fresh: found.is_some_and(|(k, _)| Some(*k) == self.asked),
            error: self.error.as_deref(),
        }
    }
}

struct Bench {
    engine: Engine,
    media: Option<FootageMedia>,
    /// The first frame of all builds the pipelines.
    warm: bool,
}

fn bench() -> Result<Bench, String> {
    let color = Arc::new(mish_color::Ocio::new());
    let mut engine =
        Engine::new(mish_gpu::AdapterChoice::Auto, color).map_err(|e| e.to_string())?;
    // Nothing is drawn twice, so there is nothing to keep.
    engine.cache_prefixes = false;
    let client = mish_media::client::MediaClient::new();
    Ok(Bench {
        engine,
        media: client.ok().map(FootageMedia::new),
        warm: false,
    })
}

fn work(rx: &Receiver<Question>, tx: &Sender<Answer>, ctx: &egui::Context) {
    let mut tools: Option<Bench> = None;
    let mut next = rx.recv().ok();
    while let Some(q) = next.take() {
        if let Ok(newer) = rx.recv_timeout(QUIET) {
            next = Some(newer);
            continue;
        }
        if tools.is_none() {
            match bench() {
                Ok(b) => tools = Some(b),
                Err(e) => {
                    let _ = tx.send(Answer {
                        key: q.key,
                        result: Err(e),
                    });
                    ctx.request_repaint();
                }
            }
        }
        if let Some(b) = &mut tools {
            let result = measure(b, &q);
            b.engine.clear_cache();
            b.engine.drop_spares();
            if !q.cancel.is_cancelled() {
                let _ = tx.send(Answer { key: q.key, result });
                ctx.request_repaint();
            }
        }
        next = rx.recv().ok();
    }
}

fn measure(b: &mut Bench, q: &Question) -> Result<Profile, String> {
    let len = q
        .project
        .comp(q.key.comp)
        .map_or(0, |c| c.settings.duration_frames());
    let media: &dyn Media = match &b.media {
        Some(m) => {
            m.sync(&q.project);
            m
        }
        None => &NoMedia,
    };
    let engine = &mut b.engine;
    let mut one = |frame: i64| {
        let plan = viewer::plan_of(&q.project, &FrameKey { frame, ..q.key })?;
        engine
            .profile(&plan, media, &q.cancel)
            .map_err(|e| e.to_string())
    };
    if !b.warm {
        one(q.key.frame)?;
        b.warm = true;
        // Its footage has been decoded now, which the second look would not show.
        if let Some(m) = &b.media {
            m.clear_cache();
        }
    }
    let last = (q.key.frame + FRAMES).min(len.max(q.key.frame + 1));
    let all: Result<Vec<Profile>, String> = (q.key.frame..last).map(&mut one).collect();
    Ok(Profile::median(&all?))
}

/// A number of milliseconds as the column shows it.
pub fn ms(d: Duration) -> String {
    let v = d.as_secs_f64() * 1000.0;
    let n = if v < 9.95 {
        format!("{v:.1}")
    } else {
        format!("{v:.0}")
    };
    trf("profile-ms", &[("n", n.into())])
}

/// The cell of a layer: its time over a bar that shows its part of the slowest layer.
pub fn cell(ui: &egui::Ui, id: egui::Id, name: &str, layer: Id, t: &Times<'_>, r: Rect) {
    let p: Palette = crate::widgets::palette(ui);
    let text = |s: &str, c| {
        ui.painter().text(
            pos2(r.right() - 4.0, r.center().y),
            Align2::RIGHT_CENTER,
            s,
            FontId::proportional(11.0),
            c,
        );
    };
    if let Some(e) = t.error {
        text("–", p.error);
        ui.interact(r, id, egui::Sense::hover())
            .on_hover_text(trf("profile-error", &[("why", e.into())]));
        return;
    }
    let Some(profile) = t.profile else { return };
    let Some(own) = profile.of(layer) else { return };
    let most = profile.layers.iter().map(|l| l.total()).max();
    let part = own.total().as_secs_f64() / most.unwrap_or_default().as_secs_f64().max(1e-9);
    let area = r.shrink2(Vec2::new(0.0, 4.0));
    let bar = Rect::from_min_max(
        pos2(area.right() - area.width() * part as f32, area.top()),
        area.max,
    );
    ui.painter()
        .rect_filled(bar, CornerRadius::same(2), p.accent.gamma_multiply(0.14));
    let shown = ms(own.total());
    text(&shown, if t.fresh { p.text } else { p.text_faint });
    let resp = ui.interact(r, id, egui::Sense::hover());
    resp.widget_info(|| {
        let label = trf(
            "a11y-layer-time",
            &[
                ("name", name.to_owned().into()),
                ("time", shown.clone().into()),
            ],
        );
        egui::WidgetInfo::labeled(egui::Role::Label, true, label)
    });
    resp.on_hover_ui(|ui| {
        ui.label(trf("profile-cpu", &[("time", ms(own.cpu).into())]));
        ui.label(trf("profile-gpu", &[("time", ms(own.gpu).into())]));
        ui.label(trf(
            "profile-total",
            &[("time", ms(profile.total()).into())],
        ));
    });
}
