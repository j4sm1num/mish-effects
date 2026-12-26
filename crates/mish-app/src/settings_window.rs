// SPDX-License-Identifier: GPL-3.0-only
//! The settings window: its pages on the left, and what they have on the right. Changes apply
//! at once, except for sizes that are dragged: those wait until the slider is let go, or it
//! would run away from under the pointer.

use crate::actions::Action;
use crate::cache_settings::Now;
use crate::dialogs::{
    Dialog, Outcome, ShortcutsState, frame, language_choice, scrolled, section, theme_choice,
    title, update_choice,
};
use crate::i18n::{self, Lang, tr, trf};
use crate::icons::{self, Icon};
use crate::settings::{
    Letters, SCALE_MIN, Settings, Surround, TEXT_MAX, TEXT_MIN, TEXT_POINTS, Tips, VERSION_MINUTES,
};
use crate::widgets::Marks as _;
use crate::{font_picker, scale, theme, widgets};
use egui::{CornerRadius, FontId, RichText, Sense, Ui, Vec2};
use std::sync::mpsc;

const PAGES: f32 = 148.0;
const PAGE: f32 = 440.0;
const HEIGHT: f32 = 440.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Page {
    #[default]
    General,
    Look,
    Size,
    Projects,
    Cache,
}

impl Page {
    pub const ALL: [Page; 5] = [
        Page::General,
        Page::Look,
        Page::Size,
        Page::Projects,
        Page::Cache,
    ];

    pub fn name_key(self) -> &'static str {
        match self {
            Page::General => "settings-page-general",
            Page::Look => "settings-page-look",
            Page::Size => "settings-page-size",
            Page::Projects => "settings-page-projects",
            Page::Cache => "settings-page-cache",
        }
    }
}

/// The fonts that can be chosen: looking at all there are takes a moment.
#[derive(Debug, Default)]
struct Fonts {
    interface: Vec<String>,
    numbers: Vec<String>,
}

#[derive(Debug)]
enum Offer {
    Looking(mpsc::Receiver<Fonts>),
    Here(Fonts),
}

impl Offer {
    fn new(ctx: &egui::Context, lang: Lang) -> Offer {
        let (tx, rx) = mpsc::channel();
        let ctx = ctx.clone();
        let look = move || {
            let read = |f: &&String| theme::can_be_read(f, lang);
            let interface: Vec<String> =
                mish_text::families().iter().filter(read).cloned().collect();
            let even = |f: &&String| mish_text::digits_are_even(f);
            let numbers = interface.iter().filter(even).cloned().collect();
            let _ = tx.send(Fonts { interface, numbers });
            ctx.request_repaint();
        };
        match std::thread::Builder::new()
            .name("fonts to choose".into())
            .spawn(look)
        {
            Ok(_) => Offer::Looking(rx),
            Err(_) => Offer::Here(Fonts::default()),
        }
    }
}

/// The window while it is open.
#[derive(Debug, Default)]
pub struct State {
    pub page: Page,
    /// A size that is being dragged.
    scale: Option<f32>,
    text: Option<f32>,
    /// For this language.
    fonts: Option<(Lang, Offer)>,
}

impl State {
    pub fn at(page: Page) -> State {
        State {
            page,
            ..State::default()
        }
    }
}

/// `most` is the largest scale there is room for. `clear` is set when the cache is to be
/// emptied.
pub fn show(
    ctx: &egui::Context,
    st: &mut State,
    s: &mut Settings,
    most: f32,
    now: &Now,
    clear: &mut bool,
) -> Outcome {
    let mut out = Outcome::Stay;
    let resp = egui::Modal::new(egui::Id::unique("settings"))
        .frame(frame(ctx))
        .show(ctx, |ui| {
            let room = ctx.content_rect().size() - Vec2::new(48.0, 130.0);
            let page = PAGE.min(room.x - PAGES - 16.0).max(200.0);
            // The same height for all pages: the list on the left stays where it is.
            let height = HEIGHT.min(room.y).max(120.0);
            ui.set_width(PAGES + 16.0 + page);
            title(ui, tr("settings-title"));
            ui.add_space(8.0);
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 16.0;
                ui.allocate_ui(Vec2::new(PAGES, height), |ui| {
                    ui.set_min_size(Vec2::new(PAGES, height));
                    ui.vertical(|ui| pages(ui, st));
                });
                ui.allocate_ui(Vec2::new(page, height), |ui| {
                    ui.set_min_size(Vec2::new(page, height));
                    scrolled(ui)
                        .id_salt(st.page.name_key())
                        .auto_shrink([false, false])
                        .max_height(height)
                        .show(ui, |ui| {
                            ui.vertical(|ui| {
                                // The bar lies over the right end.
                                ui.set_max_width(page - 12.0);
                                ui.spacing_mut().item_spacing.x = 8.0;
                                match st.page {
                                    Page::General => general(ui, s, &mut out),
                                    Page::Look => look(ui, s),
                                    Page::Size => sizes(ui, st, s, most),
                                    Page::Projects => projects(ui, s),
                                    Page::Cache => {
                                        section(ui, tr("settings-cache"));
                                        *clear = crate::cache_settings::show(ui, &mut s.cache, now);
                                    }
                                }
                            });
                        });
                });
            });
            ui.add_space(12.0);
            crate::dialogs::last_row(ui, |ui| {
                if ui.button(tr("button-close")).clicked() {
                    out = Outcome::Close;
                }
            });
        });
    if matches!(out, Outcome::Stay) && resp.should_close() {
        out = Outcome::Close;
    }
    out
}

fn pages(ui: &mut Ui, st: &mut State) {
    let p = widgets::palette(ui);
    ui.spacing_mut().item_spacing.y = 2.0;
    for page in Page::ALL {
        let on = st.page == page;
        let name = tr(page.name_key());
        let (rect, r) = ui.allocate_exact_size(Vec2::new(PAGES, 28.0), Sense::click());
        r.widget_info(|| egui::WidgetInfo::selected(egui::Role::Tab, true, on, name));
        let fill = if on {
            Some(p.selected)
        } else {
            r.hovered().then_some(p.hover)
        };
        if let Some(fill) = fill {
            ui.painter().rect_filled(rect, CornerRadius::same(4), fill);
        }
        ui.painter()
            .with_clip_rect(rect.shrink2(Vec2::new(4.0, 0.0)))
            .text(
                rect.left_center() + Vec2::new(8.0, 0.0),
                egui::Align2::LEFT_CENTER,
                name,
                FontId::proportional(13.0),
                if on { p.text } else { p.text_dim },
            );
        if r.clicked() {
            st.page = page;
        }
    }
}

fn hint(ui: &mut Ui, text: &str) {
    let color = widgets::palette(ui).text_faint;
    ui.label(RichText::new(text).size(11.0).color(color));
}

fn choices<T: Copy + PartialEq>(
    ui: &mut Ui,
    now: &mut T,
    all: impl IntoIterator<Item = T>,
    name: impl Fn(T) -> String,
) {
    ui.horizontal_wrapped(|ui| {
        for v in all {
            if ui.choice(*now == v, name(v)).clicked() {
                *now = v;
            }
        }
    });
}

fn general(ui: &mut Ui, s: &mut Settings, out: &mut Outcome) {
    section(ui, tr("settings-language"));
    language_choice(ui, s, true);
    section(ui, tr("settings-keyboard"));
    ui.horizontal(|ui| {
        let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
        icons::paint(ui, Icon::Keyboard, r, widgets::palette(ui).text_dim);
        if ui.button(tr("settings-edit-shortcuts")).clicked() {
            *out = Outcome::Open(Dialog::Shortcuts(ShortcutsState::default()));
        }
    });
    section(ui, tr("settings-tips"));
    choices(ui, &mut s.tips, Tips::ALL, |t| tr(t.name_key()).to_owned());
    section(ui, tr("settings-updates"));
    update_choice(ui, s);
    ui.add_space(4.0);
    if ui.button(tr("update-check-now")).clicked() {
        *out = Outcome::Run(Action::CheckUpdates);
    }
}

fn look(ui: &mut Ui, s: &mut Settings) {
    section(ui, tr("settings-theme"));
    theme_choice(ui, s, true);
    section(ui, tr("settings-surround"));
    choices(ui, &mut s.surround, Surround::ALL, |v| {
        tr(v.name_key()).to_owned()
    });
    hint(ui, tr("settings-surround-hint"));
    section(ui, tr("settings-movement"));
    ui.check(&mut s.motion, tr("settings-motion"));
    ui.check(&mut s.scroll_bars, tr("settings-scroll-bars"));
}

/// How a size is shown on its slider.
struct Unit {
    /// What a size of 1 is called.
    one: f32,
    step: f32,
    suffix: &'static str,
}

const PERCENT: Unit = Unit {
    one: 100.0,
    step: 5.0,
    suffix: " %",
};

const POINTS: Unit = Unit {
    one: TEXT_POINTS,
    step: 0.5,
    suffix: " pt",
};

/// A slider for a size. What it is dragged to is in `held` until it is let go.
fn size(
    ui: &mut Ui,
    name: &str,
    held: &mut Option<f32>,
    value: &mut f32,
    range: [f32; 2],
    unit: &Unit,
) {
    // Whole percents, and tenths of a point.
    let fine = if unit.step < 1.0 { 10.0 } else { 1.0 };
    let shown = |v: f32| (v * unit.one * fine).round() / fine;
    let mut n = shown(held.unwrap_or(*value));
    let slider = egui::Slider::new(&mut n, shown(range[0])..=shown(range[1]))
        .step_by(f64::from(unit.step))
        .max_decimals(usize::from(unit.step < 1.0))
        .update_while_editing(false)
        .suffix(unit.suffix);
    ui.spacing_mut().slider_width = 240.0;
    let r = ui.add_enabled(range[1] > range[0], slider);
    crate::focus::name(&r, name);
    if r.dragged() {
        *held = Some(n / unit.one);
    } else if let Some(v) = held.take() {
        *value = v;
    } else if r.changed() {
        *value = n / unit.one;
    }
}

fn sizes(ui: &mut Ui, st: &mut State, s: &mut Settings, most: f32) {
    let lang = i18n::lang();
    if st.fonts.as_ref().is_none_or(|(l, _)| *l != lang) {
        st.fonts = Some((lang, Offer::new(ui.ctx(), lang)));
    }
    if let Some((_, o)) = &mut st.fonts
        && let Offer::Looking(rx) = o
        && let Ok(found) = rx.try_recv()
    {
        *o = Offer::Here(found);
    }

    section(ui, tr("settings-scale"));
    let drawn = s.scale.min(most);
    let mut scale = drawn;
    size(
        ui,
        tr("settings-scale"),
        &mut st.scale,
        &mut scale,
        [SCALE_MIN, most],
        &PERCENT,
    );
    if scale != drawn {
        s.scale = scale;
    }
    let n = |v: f32| scale::percent(v).into();
    if s.scale > most {
        let text = trf(
            "settings-scale-waits",
            &[("n", n(s.scale)), ("most", n(most))],
        );
        hint(ui, &text);
    } else if most < crate::settings::SCALE_MAX {
        hint(ui, &trf("settings-scale-room", &[("most", n(most))]));
    }

    section(ui, tr("settings-text-size"));
    size(
        ui,
        tr("settings-text-size"),
        &mut st.text,
        &mut s.letters.size,
        [TEXT_MIN, TEXT_MAX],
        &POINTS,
    );
    hint(ui, tr("settings-text-size-hint"));

    let none = Fonts::default();
    let (fonts, ready) = match &st.fonts {
        Some((_, Offer::Here(f))) => (f, true),
        _ => (&none, false),
    };
    for (label, own, family, all) in [
        (
            tr("settings-font"),
            "IBM Plex Sans",
            &mut s.letters.font,
            &fonts.interface,
        ),
        (
            tr("settings-number-font"),
            "IBM Plex Mono",
            &mut s.letters.numbers,
            &fonts.numbers,
        ),
    ] {
        section(ui, label);
        ui.add_enabled_ui(ready, |ui| {
            let chosen = font_picker::interface(ui, label, family.as_deref(), own, all, 260.0);
            if let Some(f) = chosen {
                *family = f;
            }
        });
        if let Some(f) = family
            .as_ref()
            .filter(|f| !mish_text::families().contains(f))
        {
            let text = trf(
                "settings-font-missing",
                &[("name", f.clone().into()), ("own", own.into())],
            );
            hint(ui, &text);
        }
    }

    // What is being dragged is shown here first.
    section(ui, tr("settings-sample"));
    let larger = st.scale.map_or(1.0, |v| v / drawn) * st.text.map_or(1.0, |v| v / s.letters.size);
    let p = widgets::palette(ui);
    egui::Frame::new()
        .fill(p.base)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(egui::Margin::same(10))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let size = TEXT_POINTS * larger;
            let text = RichText::new(tr("settings-sample-text")).size(size);
            ui.add(egui::Label::new(text.color(p.text)).wrap());
            let numbers = FontId::monospace(12.0 * larger);
            ui.label(
                RichText::new("0:00:12:05   1920 × 1080   0123456789")
                    .font(numbers)
                    .color(p.text_dim),
            );
        });

    ui.add_space(8.0);
    let changed = s.scale != 1.0 || s.letters != Letters::default();
    if ui
        .add_enabled(changed, egui::Button::new(tr("settings-size-reset")))
        .clicked()
    {
        s.scale = 1.0;
        s.letters = Letters::default();
    }
}

fn projects(ui: &mut Ui, s: &mut Settings) {
    section(ui, tr("settings-start"));
    ui.check(&mut s.reopen, tr("settings-reopen"));
    section(ui, tr("settings-versions"));
    choices(ui, &mut s.version_minutes, VERSION_MINUTES, |m| {
        trf("settings-versions-every", &[("n", i64::from(m).into())])
    });
    hint(ui, tr("settings-versions-hint"));
}
