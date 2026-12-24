// SPDX-License-Identifier: GPL-3.0-only
//! Modal windows: the command palette, settings, the shortcut editor and the first-run
//! questions. One is open at a time; Escape or a click outside closes it.

use crate::actions::{Action, Chord, Group, Keymap};
use crate::i18n::{self, Lang, tr, trf};
use crate::icons::{self, Icon};
use crate::panels::{parse_timecode, signed_timecode};
use crate::session::Session;
use crate::settings::{SCALE_MAX, SCALE_MIN, Settings, VERSION_MINUTES};
use crate::theme::{MEDIUM, SEMIBOLD, Theme};
use crate::updates::{self, Mode, Problem, Release, State};
use crate::widgets::{self, ROW};
use egui::{
    Align2, Color32, CornerRadius, FontFamily, FontId, Frame, Margin, Rect, Sense, Stroke, Ui, Vec2,
};
use mish_core::project::{CompSettings, MotionBlur};
use mish_core::time::FrameRate;
use mish_project::store::Version;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[derive(Debug, Default)]
pub enum Dialog {
    #[default]
    None,
    Palette(PaletteState),
    Settings,
    Shortcuts(ShortcutsState),
    Welcome,
    /// The project has unsaved changes and is about to be closed.
    Unsaved(After),
    /// This project is open in another window.
    InUse(PathBuf),
    /// Earlier versions, and projects that were never saved.
    Versions(VersionsState),
    Comp(Box<CompForm>),
    Project(crate::project_settings::Form),
    /// What the check for updates found.
    Update,
    /// A name for the workspace being saved.
    Workspace(String),
    /// A name for the preset being saved.
    Preset(PresetForm),
    Precompose(crate::precompose::Form),
    Stretch(crate::stretch::Form),
    /// Numbered pictures were found among the files to import.
    Sequences(SequencesForm),
    /// How footage is read.
    Footage(Box<crate::footage::Form>),
    /// Deleting items takes layers along.
    DeleteItems(crate::project_panel::Deletion),
}

/// What to do with numbered pictures.
#[derive(Clone, Debug)]
pub struct SequencesForm {
    pub plan: crate::files::Plan,
    pub rate: FrameRate,
}

/// What to do once the unsaved changes are dealt with.
#[derive(Clone, Debug, PartialEq)]
pub enum After {
    New,
    Open(PathBuf),
    /// Open a project without a file, made from `source`: the project `original` itself, or
    /// an earlier version of it.
    Copy {
        source: PathBuf,
        original: PathBuf,
    },
    /// Go on with one of the projects a killed program left behind.
    Recover(usize),
    Quit,
}

/// Earlier versions to choose from.
#[derive(Debug, Default)]
pub struct VersionsState {
    /// The project they are of; `None` shows only projects that were never saved.
    pub project: Option<PathBuf>,
    pub versions: Vec<Version>,
    /// The project to delete, when the button was pressed once.
    pub sure: Option<usize>,
    /// What the user chose, for the application to do.
    pub choice: Option<Choice>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Choice {
    Version { source: PathBuf, original: PathBuf },
    Unsaved(usize),
    Delete(usize),
}

/// Frame rates offered for compositions.
pub const RATES: [(FrameRate, &str); 8] = [
    (FrameRate::FPS_23_976, "23.976"),
    (FrameRate::FPS_24, "24"),
    (FrameRate::FPS_25, "25"),
    (FrameRate::FPS_29_97, "29.97"),
    (FrameRate::FPS_30, "30"),
    (FrameRate::FPS_50, "50"),
    (FrameRate::FPS_59_94, "59.94"),
    (FrameRate::FPS_60, "60"),
];

/// Sizes offered for compositions: name key, width, height.
pub const SIZES: [(&str, u32, u32); 6] = [
    ("size-hd", 1920, 1080),
    ("size-uhd", 3840, 2160),
    ("size-720", 1280, 720),
    ("size-square", 1080, 1080),
    ("size-vertical", 1080, 1920),
    ("size-4-5", 1080, 1350),
];

/// The fields of the composition settings window.
#[derive(Clone, Debug)]
pub struct CompForm {
    /// The composition being changed; `None` makes a new one.
    pub editing: Option<mish_core::Id>,
    pub name: String,
    pub width: f64,
    pub height: f64,
    pub rate: FrameRate,
    pub seconds: f64,
    /// Width and height of a pixel.
    pub pixels: [u32; 2],
    /// The timecode of the first frame, as typed.
    pub start: String,
    pub blur: MotionBlur,
    pub background: [f64; 3],
    /// Keep other settings of an existing composition.
    pub base: CompSettings,
}

impl CompForm {
    pub fn new(name: String) -> CompForm {
        CompForm::from_settings(None, name, &default_comp())
    }

    pub fn from_settings(
        editing: Option<mish_core::Id>,
        name: String,
        c: &CompSettings,
    ) -> CompForm {
        CompForm {
            editing,
            name,
            width: f64::from(c.width),
            height: f64::from(c.height),
            rate: c.frame_rate,
            seconds: c.duration.as_seconds_f64(),
            pixels: c.pixel_aspect,
            start: signed_timecode(c.first_frame(), c.frame_rate.as_f64()),
            blur: c.motion_blur,
            background: c.background,
            base: c.clone(),
        }
    }

    /// The rates to choose from: the usual ones, and the composition's own if it is none of
    /// them, as that of footage often is.
    pub fn rates(&self) -> Vec<(FrameRate, String)> {
        let own = self.base.frame_rate;
        let usual = RATES.map(|(r, label)| (r, label.to_owned()));
        let mut all = usual.to_vec();
        if !all.iter().any(|(r, _)| *r == own) {
            all.push((own, trim_rate(own)));
        }
        all
    }

    /// The number of the first frame, if what is typed is a timecode.
    fn start_frame(&self) -> Option<i64> {
        let now = self.base.first_frame();
        // What the project had stays, also a time before zero.
        if self.start == signed_timecode(now, self.base.frame_rate.as_f64())
            && self.rate == self.base.frame_rate
        {
            return Some(now);
        }
        parse_timecode(&self.start, self.rate.as_f64())
    }

    /// The settings the form describes.
    pub fn settings(&self) -> CompSettings {
        let fr = self.rate;
        // Whole frames: the duration rounds to the nearest frame of the rate.
        let frames = (self.seconds * fr.as_f64()).round().max(1.0) as i64;
        CompSettings {
            width: self.width.round().clamp(1.0, 30_000.0) as u32,
            height: self.height.round().clamp(1.0, 30_000.0) as u32,
            frame_rate: fr,
            duration: fr.frame_to_time(frames),
            background: self.background,
            pixel_aspect: self.pixels,
            start_time: match self.start_frame() {
                // Not moved to a whole frame if it was not touched.
                Some(n) if n == self.base.first_frame() && fr == self.base.frame_rate => {
                    self.base.start_time
                }
                Some(n) => fr.frame_to_time(n),
                None => self.base.start_time,
            },
            motion_blur: self.blur,
        }
    }
}

/// A frame rate as a number: `23.976`, `12.5`, `12`.
pub(crate) fn trim_rate(r: FrameRate) -> String {
    let label = format!("{:.3}", r.as_f64());
    label.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// A new composition's settings: full HD, 29.97 fps, ten seconds, dark grey.
pub fn default_comp() -> CompSettings {
    CompSettings {
        width: 1920,
        height: 1080,
        pixel_aspect: [1, 1],
        frame_rate: FrameRate::FPS_29_97,
        duration: FrameRate::FPS_29_97.frame_to_time(300),
        start_time: mish_core::Time::ZERO,
        background: [0.1, 0.1, 0.1],
        motion_blur: Default::default(),
    }
}

impl Dialog {
    pub fn is_open(&self) -> bool {
        !matches!(self, Dialog::None)
    }

    /// While a shortcut is being recorded every key goes to the editor.
    pub fn captures_keys(&self) -> bool {
        matches!(self, Dialog::Shortcuts(s) if s.recording.is_some())
    }
}

/// Effects that are to be kept, and what as.
#[derive(Debug)]
pub struct PresetForm {
    pub name: String,
    pub clip: mish_anim::drawing::DrawClip,
}

#[derive(Debug, Default)]
pub struct PaletteState {
    query: String,
    selected: usize,
}

#[derive(Debug, Default)]
pub struct ShortcutsState {
    query: String,
    /// The action whose next key press becomes a new shortcut.
    recording: Option<Action>,
}

/// What a dialog asks the application to do after it closed or changed something.
#[derive(Debug, PartialEq)]
pub enum Outcome {
    Stay,
    Close,
    Run(Action),
    Open(Dialog),
    /// Save, then go on.
    Save,
    /// Go on without saving.
    Discard,
    /// The form's OK button.
    Accept,
}

impl PartialEq for Dialog {
    fn eq(&self, other: &Dialog) -> bool {
        std::mem::discriminant(self) == std::mem::discriminant(other)
    }
}

pub(crate) fn frame(ui_ctx: &egui::Context) -> Frame {
    let p = widgets::palette_of(ui_ctx);
    Frame::new()
        .fill(p.panel)
        .stroke(Stroke::new(1.0, p.line))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::same(16))
        .shadow(egui::epaint::Shadow {
            offset: [0, 8],
            blur: 24,
            spread: 0,
            color: Color32::from_black_alpha(140),
        })
}

pub(crate) fn title(ui: &mut Ui, text: &str) {
    ui.label(
        egui::RichText::new(text)
            .font(FontId::new(15.0, FontFamily::Name(SEMIBOLD.into())))
            .color(widgets::palette(ui).text),
    );
}

pub(crate) fn section(ui: &mut Ui, text: &str) {
    ui.add_space(8.0);
    ui.label(
        egui::RichText::new(text.to_uppercase())
            .font(FontId::new(11.0, FontFamily::Name(MEDIUM.into())))
            .color(widgets::palette(ui).text_faint),
    );
    ui.add_space(2.0);
}

/// A shortcut drawn as a key cap.
fn keycap(ui: &mut Ui, c: Chord, warn: bool) -> egui::Response {
    let p = widgets::palette(ui);
    let w = widgets::shortcut_width(ui, c);
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(w + 12.0, 20.0), Sense::hover());
    let stroke = if warn { p.warn } else { p.line };
    ui.painter()
        .rect_filled(rect, CornerRadius::same(3), p.raised);
    ui.painter().rect_stroke(
        rect,
        CornerRadius::same(3),
        Stroke::new(1.0, stroke),
        egui::StrokeKind::Inside,
    );
    widgets::paint_shortcut(
        ui,
        egui::pos2(rect.left() + 6.0, rect.center().y),
        c,
        if warn { p.warn } else { p.text },
    );
    resp
}

/// Score of `query` as a subsequence of `text`, higher is better; word starts and runs of
/// matching letters count more. `None` if the letters do not all appear in order.
pub fn fuzzy(query: &str, text: &str) -> Option<i32> {
    let q: Vec<char> = query
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    if q.is_empty() {
        return Some(0);
    }
    let t: Vec<char> = text.to_lowercase().chars().collect();
    let (mut qi, mut score, mut run, mut prev) = (0, 0, 0, ' ');
    for &c in &t {
        if qi < q.len() && c == q[qi] {
            run += 1;
            score += 1 + run * 2 + if !prev.is_alphanumeric() { 6 } else { 0 };
            qi += 1;
        } else {
            run = 0;
        }
        prev = c;
    }
    (qi == q.len()).then_some(score - t.len() as i32 / 8)
}

/// The command palette: type to find any action, Enter runs it.
pub fn palette(ctx: &egui::Context, st: &mut PaletteState, keymap: &Keymap) -> Outcome {
    let mut matches: Vec<(i32, Action)> = Action::ALL
        .iter()
        .copied()
        .filter(|a| *a != Action::Palette)
        .filter_map(|a| {
            let here = fuzzy(&st.query, tr(a.label_key()));
            // English names work in every language, for people following English tutorials.
            let en = fuzzy(&st.query, i18n::tr_in(Lang::En, a.label_key())).map(|s| s - 1);
            here.max(en).map(|s| (s, a))
        })
        .collect();
    matches.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    st.selected = st.selected.min(matches.len().saturating_sub(1));
    let (up, down, enter) = ctx.input_mut(|i| {
        (
            i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
            i.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
            i.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
        )
    });
    if up {
        st.selected = st.selected.saturating_sub(1);
    }
    if down && st.selected + 1 < matches.len() {
        st.selected += 1;
    }
    let mut out = Outcome::Stay;
    if enter && let Some((_, a)) = matches.get(st.selected) {
        return Outcome::Run(*a);
    }
    let area = egui::Modal::default_area(egui::Id::unique("palette"))
        .anchor(Align2::CENTER_TOP, Vec2::new(0.0, 72.0));
    let resp = egui::Modal::new(egui::Id::unique("palette"))
        .area(area)
        .frame(frame(ctx).inner_margin(Margin::same(8)))
        .show(ctx, |ui| {
            ui.set_width(520.0);
            let p = widgets::palette(ui);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                icons::paint(ui, Icon::Search, r.shrink(2.0), p.text_dim);
                let edit = egui::TextEdit::singleline(&mut st.query)
                    .hint_text(tr("palette-hint"))
                    .frame(egui::Frame::NONE)
                    .desired_width(f32::INFINITY)
                    .font(FontId::proportional(14.0));
                let r = ui.add(edit);
                if r.changed() {
                    st.selected = 0;
                }
                r.request_focus();
                crate::focus::name(&r, tr("palette-hint"));
            });
            ui.add_space(6.0);
            let (line, _) =
                ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
            ui.painter().rect_filled(line, CornerRadius::ZERO, p.line);
            ui.add_space(4.0);
            if matches.is_empty() {
                ui.add_space(8.0);
                ui.label(egui::RichText::new(tr("palette-nothing")).color(p.text_dim));
                ui.add_space(8.0);
                return;
            }
            egui::ScrollArea::vertical()
                .max_height(360.0)
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    for (n, (_, a)) in matches.iter().enumerate() {
                        let (rect, r) = ui.allocate_exact_size(
                            Vec2::new(ui.available_width(), 28.0),
                            Sense::click(),
                        );
                        let selected = n == st.selected;
                        if r.hovered() && ui.input(|i| i.pointer.delta() != Vec2::ZERO) {
                            st.selected = n;
                        }
                        if selected {
                            ui.painter()
                                .rect_filled(rect, CornerRadius::same(4), p.selected);
                            ui.scroll_to_rect(rect, None);
                        }
                        let cy = rect.center().y;
                        ui.painter().text(
                            egui::pos2(rect.left() + 10.0, cy),
                            Align2::LEFT_CENTER,
                            tr(a.label_key()),
                            FontId::proportional(13.0),
                            p.text,
                        );
                        let mut right = rect.right() - 10.0;
                        if let Some(c) = keymap.first(*a) {
                            right -= widgets::shortcut_width(ui, c);
                            widgets::paint_shortcut(ui, egui::pos2(right, cy), c, p.text_dim);
                            right -= 16.0;
                        }
                        ui.painter().text(
                            egui::pos2(right, cy),
                            Align2::RIGHT_CENTER,
                            tr(a.group().label_key()),
                            FontId::proportional(11.0),
                            p.text_faint,
                        );
                        if r.clicked() {
                            out = Outcome::Run(*a);
                        }
                    }
                });
        });
    if out == Outcome::Stay && resp.should_close() {
        out = Outcome::Close;
    }
    out
}

/// Language, theme, interface scale; changes apply at once.
/// `clear` is set when the cache is to be emptied.
pub fn settings(
    ctx: &egui::Context,
    s: &mut Settings,
    now: &crate::cache_settings::Now,
    clear: &mut bool,
) -> Outcome {
    let mut out = Outcome::Stay;
    let resp = egui::Modal::new(egui::Id::unique("settings"))
        .frame(frame(ctx))
        .show(ctx, |ui| {
            ui.set_width(440.0);
            title(ui, tr("settings-title"));
            body(ui, |ui| {
                ui.add_space(4.0);
                section(ui, tr("settings-language"));
                language_choice(ui, s, true);
                section(ui, tr("settings-theme"));
                theme_choice(ui, s, true);
                section(ui, tr("settings-scale"));
                ui.horizontal(|ui| {
                    let mut pct = (s.scale * 100.0).round();
                    let slider = egui::Slider::new(&mut pct, SCALE_MIN * 100.0..=SCALE_MAX * 100.0)
                        .step_by(10.0)
                        .suffix(" %");
                    if ui.add(slider).changed() {
                        s.scale = pct / 100.0;
                    }
                    if (s.scale - 1.0).abs() > f32::EPSILON
                        && ui.button(tr("settings-scale-reset")).clicked()
                    {
                        s.scale = 1.0;
                    }
                });
                section(ui, tr("settings-keyboard"));
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(Vec2::splat(16.0), Sense::hover());
                    icons::paint(ui, Icon::Keyboard, r, widgets::palette(ui).text_dim);
                    if ui.button(tr("settings-edit-shortcuts")).clicked() {
                        out = Outcome::Open(Dialog::Shortcuts(ShortcutsState::default()));
                    }
                });
                section(ui, tr("settings-versions"));
                ui.horizontal_wrapped(|ui| {
                    for m in VERSION_MINUTES {
                        let text = trf("settings-versions-every", &[("n", i64::from(m).into())]);
                        if ui.radio(s.version_minutes == m, text).clicked() {
                            s.version_minutes = m;
                        }
                    }
                });
                ui.label(
                    egui::RichText::new(tr("settings-versions-hint"))
                        .size(11.0)
                        .color(widgets::palette(ui).text_faint),
                );
                section(ui, tr("settings-cache"));
                *clear = crate::cache_settings::show(ui, &mut s.cache, now);
                section(ui, tr("settings-updates"));
                update_choice(ui, s);
                ui.add_space(4.0);
                if ui.button(tr("update-check-now")).clicked() {
                    out = Outcome::Run(Action::CheckUpdates);
                }
            });
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(tr("button-close")).clicked() {
                    out = Outcome::Close;
                }
            });
        });
    if out == Outcome::Stay && resp.should_close() {
        out = Outcome::Close;
    }
    out
}

/// When to look for updates, and what the request gives away.
fn update_choice(ui: &mut Ui, s: &mut Settings) {
    ui.horizontal_wrapped(|ui| {
        for (mode, key) in [
            (Mode::AtStart, "update-at-start"),
            (Mode::Manual, "update-manual"),
        ] {
            if ui.radio(s.updates == Some(mode), tr(key)).clicked() {
                s.updates = Some(mode);
            }
        }
    });
    ui.label(
        egui::RichText::new(tr("update-privacy"))
            .size(11.0)
            .color(widgets::palette(ui).text_faint),
    );
}

fn language_choice(ui: &mut Ui, s: &mut Settings, offer_system: bool) {
    let system = trf(
        "settings-language-system",
        &[("name", Lang::system().native_name().into())],
    );
    let shown = match s.language {
        None if offer_system => system.clone(),
        _ => s.effective_language().native_name().to_owned(),
    };
    let list = egui::ComboBox::from_id_salt("language")
        .selected_text(shown)
        .width(220.0)
        .height(420.0)
        .show_ui(ui, |ui| {
            if offer_system {
                ui.selectable_value(&mut s.language, None, system);
                ui.separator();
            }
            for l in Lang::offered() {
                let on = s.language == Some(*l) || !offer_system && s.effective_language() == *l;
                if ui.selectable_label(on, l.native_name()).clicked() {
                    s.language = Some(*l);
                }
            }
        });
    crate::focus::name(&list.response, tr("settings-language"));
}

/// The program's own themes, and with `known` those from elsewhere below them.
fn theme_choice(ui: &mut Ui, s: &mut Settings, known: bool) {
    let rows = Theme::OWN
        .chunks(3)
        .chain(Theme::KNOWN.chunks(3).filter(|_| known));
    for row in rows {
        ui.horizontal(|ui| {
            for t in row {
                if theme_swatch(ui, *t, s.theme == *t).clicked() {
                    s.theme = *t;
                }
            }
        });
    }
}

/// A small picture of a theme: its panel, a row and the accent.
fn theme_swatch(ui: &mut Ui, t: Theme, selected: bool) -> egui::Response {
    let p = widgets::palette(ui);
    let tp = t.palette();
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(132.0, 76.0), Sense::click());
    resp.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::RadioButton, true, selected, t.name())
    });
    let pic = Rect::from_min_size(rect.min, Vec2::new(rect.width(), 52.0));
    let painter = ui.painter();
    painter.rect_filled(pic, CornerRadius::same(4), tp.base);
    let panel = pic.shrink2(Vec2::new(8.0, 8.0));
    painter.rect_filled(panel, CornerRadius::same(2), tp.panel);
    let row = Rect::from_min_size(
        panel.min + Vec2::new(0.0, 8.0),
        Vec2::new(panel.width(), 10.0),
    );
    painter.rect_filled(row, CornerRadius::ZERO, tp.selected);
    painter.rect_filled(
        Rect::from_min_size(row.min, Vec2::new(2.0, row.height())),
        CornerRadius::ZERO,
        tp.accent,
    );
    painter.rect_filled(
        Rect::from_min_size(row.min + Vec2::new(8.0, 3.5), Vec2::new(40.0, 3.0)),
        CornerRadius::same(1),
        tp.text,
    );
    painter.rect_filled(
        Rect::from_min_size(row.min + Vec2::new(8.0, 17.5), Vec2::new(56.0, 3.0)),
        CornerRadius::same(1),
        tp.text_dim,
    );
    let outline = if selected {
        Stroke::new(1.5, p.accent)
    } else if resp.hovered() {
        Stroke::new(1.0, p.text_faint)
    } else {
        Stroke::new(1.0, p.line)
    };
    painter.rect_stroke(
        pic,
        CornerRadius::same(4),
        outline,
        egui::StrokeKind::Outside,
    );
    painter.text(
        egui::pos2(rect.left() + 2.0, rect.bottom() - 10.0),
        Align2::LEFT_CENTER,
        t.name(),
        FontId::proportional(12.0),
        if selected { p.text } else { p.text_dim },
    );
    resp
}

/// Every action with its shortcuts: search, add, remove, reset, conflicts in amber.
pub fn shortcuts(ctx: &egui::Context, st: &mut ShortcutsState, keymap: &mut Keymap) -> Outcome {
    let mut out = Outcome::Stay;
    if let Some(a) = st.recording {
        let pressed = ctx.input_mut(|i| {
            let mut got = None;
            i.events.retain(|e| match e {
                egui::Event::Key {
                    key,
                    physical_key,
                    pressed: true,
                    modifiers,
                    ..
                } if got.is_none() => {
                    got = Some((physical_key.unwrap_or(*key), *modifiers));
                    false
                }
                _ => true,
            });
            got
        });
        match pressed {
            Some((egui::Key::Escape, m)) if m.is_none() => st.recording = None,
            Some((key, m)) => {
                if let Some(c) = Chord::from_event(key, m) {
                    let mut chords = keymap.chords(a).to_vec();
                    if !chords.contains(&c) {
                        chords.push(c);
                    }
                    keymap.set(a, chords);
                }
                st.recording = None;
            }
            None => {}
        }
    }
    let conflicts = keymap.conflicts();
    let conflict_of = |a: Action, c: Chord| -> Vec<Action> {
        conflicts
            .iter()
            .find(|(cc, _)| *cc == c)
            .map(|(_, v)| v.iter().copied().filter(|x| *x != a).collect())
            .unwrap_or_default()
    };
    let resp = egui::Modal::new(egui::Id::unique("shortcuts"))
        .frame(frame(ctx))
        .show(ctx, |ui| {
            ui.set_width(600.0);
            let p = widgets::palette(ui);
            ui.horizontal(|ui| {
                title(ui, tr("shortcuts-title"));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let modified = Action::ALL
                        .iter()
                        .any(|a| keymap.chords(*a) != a.defaults());
                    if ui
                        .add_enabled(modified, egui::Button::new(tr("shortcuts-reset-all")))
                        .clicked()
                    {
                        *keymap = Keymap::default();
                    }
                });
            });
            ui.label(
                egui::RichText::new(tr("shortcuts-physical-note"))
                    .size(11.0)
                    .color(p.text_dim),
            );
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                let (r, _) = ui.allocate_exact_size(Vec2::splat(20.0), Sense::hover());
                icons::paint(ui, Icon::Search, r.shrink(2.0), p.text_dim);
                let r = ui.add(
                    egui::TextEdit::singleline(&mut st.query)
                        .hint_text(tr("shortcuts-search"))
                        .desired_width(f32::INFINITY),
                );
                crate::focus::name(&r, tr("shortcuts-search"));
            });
            ui.add_space(4.0);
            egui::ScrollArea::vertical()
                .max_height(420.0)
                .show(ui, |ui| {
                    for g in Group::ALL {
                        let rows: Vec<Action> = Action::ALL
                            .iter()
                            .copied()
                            .filter(|a| a.group() == g)
                            .filter(|a| {
                                let keys: String = keymap
                                    .chords(*a)
                                    .iter()
                                    .map(|c| c.text())
                                    .collect::<Vec<_>>()
                                    .join(" ");
                                st.query.is_empty()
                                    || fuzzy(&st.query, tr(a.label_key())).is_some()
                                    || fuzzy(&st.query, i18n::tr_in(Lang::En, a.label_key()))
                                        .is_some()
                                    || keys.to_lowercase().contains(&st.query.to_lowercase())
                            })
                            .collect();
                        if rows.is_empty() {
                            continue;
                        }
                        section(ui, tr(g.label_key()));
                        for a in rows {
                            ui.horizontal(|ui| {
                                ui.set_min_height(ROW + 4.0);
                                ui.allocate_ui_with_layout(
                                    Vec2::new(220.0, ROW),
                                    egui::Layout::left_to_right(egui::Align::Center),
                                    |ui| {
                                        ui.set_min_width(220.0);
                                        ui.add(egui::Label::new(tr(a.label_key())).truncate());
                                    },
                                );
                                let mut remove = None;
                                for c in keymap.chords(a).to_vec() {
                                    let others = conflict_of(a, c);
                                    let r = keycap(ui, c, !others.is_empty());
                                    if !others.is_empty() {
                                        let names: Vec<&str> =
                                            others.iter().map(|o| tr(o.label_key())).collect();
                                        r.on_hover_text(trf(
                                            "shortcuts-conflict",
                                            &[("actions", names.join(", ").into())],
                                        ));
                                    }
                                    if widgets::icon_button_small(
                                        ui,
                                        Icon::Close,
                                        tr("shortcuts-remove"),
                                    )
                                    .clicked()
                                    {
                                        remove = Some(c);
                                    }
                                }
                                if let Some(c) = remove {
                                    let rest = keymap
                                        .chords(a)
                                        .iter()
                                        .copied()
                                        .filter(|x| *x != c)
                                        .collect();
                                    keymap.set(a, rest);
                                }
                                if st.recording == Some(a) {
                                    ui.label(
                                        egui::RichText::new(tr("shortcuts-press"))
                                            .color(widgets::palette(ui).accent)
                                            .font(FontId::new(
                                                12.0,
                                                FontFamily::Name(MEDIUM.into()),
                                            )),
                                    );
                                } else if widgets::icon_button_small(
                                    ui,
                                    Icon::Plus,
                                    tr("shortcuts-add"),
                                )
                                .clicked()
                                {
                                    st.recording = Some(a);
                                }
                                ui.with_layout(
                                    egui::Layout::right_to_left(egui::Align::Center),
                                    |ui| {
                                        if keymap.chords(a) != a.defaults()
                                            && widgets::icon_button_small(
                                                ui,
                                                Icon::Reset,
                                                tr("shortcuts-reset"),
                                            )
                                            .clicked()
                                        {
                                            keymap.reset(a);
                                        }
                                    },
                                );
                            });
                        }
                    }
                });
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(tr("button-close")).clicked() {
                    out = Outcome::Close;
                }
            });
        });
    // Escape while recording only cancels the recording.
    if out == Outcome::Stay && st.recording.is_none() && resp.should_close() {
        out = Outcome::Close;
    }
    out
}

/// First run: language and theme, before anything else.
pub fn welcome(ctx: &egui::Context, s: &mut Settings, logo: &egui::TextureHandle) -> Outcome {
    let mut out = Outcome::Stay;
    egui::Modal::new(egui::Id::unique("welcome"))
        .frame(frame(ctx).inner_margin(Margin::same(24)))
        .show(ctx, |ui| {
            ui.set_width(440.0);
            let p = widgets::palette(ui);
            ui.horizontal(|ui| {
                ui.add(egui::Image::new(logo).fit_to_exact_size(Vec2::splat(40.0)));
                ui.vertical(|ui| {
                    title(ui, tr("welcome-title"));
                    ui.label(egui::RichText::new(tr("welcome-subtitle")).color(p.text_dim));
                });
            });
            ui.add_space(8.0);
            section(ui, tr("settings-language"));
            language_choice(ui, s, false);
            section(ui, tr("settings-theme"));
            theme_choice(ui, s, false);
            section(ui, tr("settings-updates"));
            update_choice(ui, s);
            ui.add_space(8.0);
            ui.label(
                egui::RichText::new(tr("welcome-later"))
                    .size(11.0)
                    .color(p.text_faint),
            );
            ui.add_space(16.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let start = egui::Button::new(
                    egui::RichText::new(tr("welcome-start")).color(Color32::BLACK),
                )
                .fill(widgets::palette(ui).main)
                .min_size(Vec2::new(96.0, 28.0));
                // Going online is the user's choice, so none is made for them.
                let ready = s.updates.is_some();
                let start = ui
                    .add_enabled(ready, start)
                    .on_disabled_hover_text(tr("welcome-choose"));
                if start.clicked() {
                    out = Outcome::Close;
                }
            });
        });
    // The questions are answered with the button only, so the first choice is deliberate.
    out
}

/// The check for updates: under way, nothing new, what is new, or why it failed.
pub fn update(ctx: &egui::Context, state: &State) -> Outcome {
    let mut out = Outcome::Stay;
    let resp = egui::Modal::new(egui::Id::unique("update"))
        .frame(frame(ctx))
        .show(ctx, |ui| {
            ui.set_width(480.0);
            let p = widgets::palette(ui);
            let dim = |text: String| egui::RichText::new(text).color(p.text_dim);
            let have = trf(
                "update-have",
                &[("version", updates::current().to_string().into())],
            );
            // The button that goes on, if there is one.
            let mut main = None;
            match state {
                State::Unknown | State::Checking => {
                    title(ui, tr("update-checking"));
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.add(egui::Spinner::new().size(14.0).color(p.text_dim));
                        ui.label(dim(have));
                    });
                }
                State::Newest => {
                    title(ui, tr("update-newest"));
                    ui.add_space(4.0);
                    ui.label(dim(have));
                }
                State::Found(list) => {
                    if let Some(r) = list.first() {
                        let version = r.version.to_string();
                        title(ui, &trf("update-found", &[("version", version.into())]));
                    }
                    ui.add_space(4.0);
                    ui.label(dim(have));
                    ui.add_space(8.0);
                    egui::ScrollArea::vertical()
                        .max_height(320.0)
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            for r in list {
                                release_notes(ui, r);
                            }
                        });
                    main = Some((tr("update-open-page"), Outcome::Accept));
                }
                State::Failed(problem) => {
                    title(ui, tr("update-failed"));
                    ui.add_space(4.0);
                    let (text, why) = match problem {
                        Problem::NoConnection(why) => (tr("update-no-connection"), why.as_str()),
                        Problem::TooMany => (tr("update-too-many"), ""),
                        Problem::BadAnswer(why) => (tr("update-bad-answer"), why.as_str()),
                    };
                    ui.label(dim(text.to_owned()));
                    if !why.is_empty() {
                        ui.label(egui::RichText::new(why).size(11.0).color(p.text_faint));
                    }
                    main = Some((tr("update-again"), Outcome::Run(Action::CheckUpdates)));
                }
            }
            ui.add_space(16.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if let Some((text, then)) = main {
                    let b = egui::Button::new(egui::RichText::new(text).color(Color32::BLACK));
                    if ui.add(b.fill(widgets::palette(ui).main)).clicked() {
                        out = then;
                    }
                }
                if ui.button(tr("button-close")).clicked() {
                    out = Outcome::Close;
                }
            });
        });
    if out == Outcome::Stay && resp.should_close() {
        out = Outcome::Close;
    }
    out
}

/// One version's changes. Of Markdown only headings and list items are told apart.
fn release_notes(ui: &mut Ui, r: &Release) {
    let p = widgets::palette(ui);
    section(ui, &r.version.to_string());
    if r.notes.trim().is_empty() {
        ui.label(egui::RichText::new(tr("update-no-notes")).color(p.text_dim));
    }
    for line in r.notes.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if line.starts_with('#') {
            let text = egui::RichText::new(line.trim_start_matches('#').trim())
                .font(FontId::new(13.0, FontFamily::Name(MEDIUM.into())));
            ui.label(text.color(p.text));
        } else if let Some(item) = line.strip_prefix("- ").or_else(|| line.strip_prefix("* ")) {
            ui.horizontal_top(|ui| {
                ui.label(egui::RichText::new("•").color(p.text_faint));
                ui.add(egui::Label::new(egui::RichText::new(item).color(p.text)).wrap());
            });
        } else {
            ui.label(egui::RichText::new(line).color(p.text));
        }
    }
}

/// Unsaved changes: save, discard or stay.
pub fn unsaved(ctx: &egui::Context, project: &str) -> Outcome {
    let mut out = Outcome::Stay;
    let resp = egui::Modal::new(egui::Id::unique("unsaved"))
        .frame(frame(ctx))
        .show(ctx, |ui| {
            ui.set_width(400.0);
            title(ui, &trf("unsaved-title", &[("name", project.into())]));
            ui.add_space(4.0);
            ui.label(egui::RichText::new(tr("unsaved-body")).color(widgets::palette(ui).text_dim));
            ui.add_space(16.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let save = egui::Button::new(
                    egui::RichText::new(tr("unsaved-save")).color(Color32::BLACK),
                )
                .fill(widgets::palette(ui).main);
                if ui.add(save).clicked() {
                    out = Outcome::Save;
                }
                if ui.button(tr("button-cancel")).clicked() {
                    out = Outcome::Close;
                }
                ui.add_space(24.0);
                if ui.button(tr("unsaved-discard")).clicked() {
                    out = Outcome::Discard;
                }
            });
        });
    if out == Outcome::Stay && resp.should_close() {
        out = Outcome::Close;
    }
    out
}

/// The project is open in another window: offer a copy.
pub fn in_use(ctx: &egui::Context, path: &Path) -> Outcome {
    let mut out = Outcome::Stay;
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let resp = egui::Modal::new(egui::Id::unique("in-use"))
        .frame(frame(ctx))
        .show(ctx, |ui| {
            ui.set_width(440.0);
            title(
                ui,
                &trf("in-use-title", &[("name", name.into_owned().into())]),
            );
            ui.add_space(4.0);
            ui.label(egui::RichText::new(tr("in-use-body")).color(widgets::palette(ui).text_dim));
            ui.add_space(16.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let copy =
                    egui::Button::new(egui::RichText::new(tr("in-use-copy")).color(Color32::BLACK));
                if ui.add(copy.fill(widgets::palette(ui).main)).clicked() {
                    out = Outcome::Accept;
                }
                if ui.button(tr("button-cancel")).clicked() {
                    out = Outcome::Close;
                }
            });
        });
    if out == Outcome::Stay && resp.should_close() {
        out = Outcome::Close;
    }
    out
}

/// Numbered pictures: movies or pictures. [`Outcome::Accept`] for sequences,
/// [`Outcome::Discard`] for separate pictures.
pub fn sequences(ctx: &egui::Context, f: &mut SequencesForm) -> Outcome {
    const SHOWN: usize = 6;
    let mut out = Outcome::Stay;
    let resp = egui::Modal::new(egui::Id::unique("sequences"))
        .frame(frame(ctx))
        .show(ctx, |ui| {
            ui.set_width(480.0);
            let p = widgets::palette(ui);
            let all: Vec<_> = f.plan.sequences().collect();
            let n = |n: usize| [("n", (n as i64).into())];
            title(ui, tr("project-sequences-title"));
            ui.add_space(4.0);
            let body = trf("project-sequences-body", &n(all.len()));
            ui.label(egui::RichText::new(body).color(p.text_dim));
            ui.add_space(8.0);
            for (first, range) in all.iter().take(SHOWN) {
                let frames = (range[1] - range[0]) as usize + 1;
                ui.horizontal(|ui| {
                    let count = trf("comp-frames", &n(frames));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(egui::RichText::new(count).color(p.text_dim));
                        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                            let name = mish_media::sequences::name(first, *range);
                            ui.add(egui::Label::new(name).truncate());
                        });
                    });
                });
            }
            if all.len() > SHOWN {
                let more = trf("project-sequences-more", &n(all.len() - SHOWN));
                ui.label(egui::RichText::new(more).color(p.text_dim));
            }
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                let label = ui.label(tr("comp-rate"));
                let own = trim_rate(f.rate);
                let usual = RATES.iter().find(|(r, _)| *r == f.rate);
                egui::ComboBox::from_id_salt("sequence_rate")
                    .selected_text(usual.map_or(own.as_str(), |(_, l)| l))
                    .show_ui(ui, |ui| {
                        for (r, text) in RATES {
                            ui.selectable_value(&mut f.rate, r, text);
                        }
                    })
                    .response
                    .labelled_by(label.id);
            });
            ui.add_space(16.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let text = trf("project-sequences-join", &n(all.len()));
                let join = egui::Button::new(egui::RichText::new(text).color(Color32::BLACK));
                if ui.add(join.fill(widgets::palette(ui).main)).clicked() {
                    out = Outcome::Accept;
                }
                if ui.button(tr("project-sequences-separate")).clicked() {
                    out = Outcome::Discard;
                }
                if ui.button(tr("button-cancel")).clicked() {
                    out = Outcome::Close;
                }
            });
        });
    if out == Outcome::Stay && resp.should_close() {
        out = Outcome::Close;
    }
    out
}

/// Deleting items that layers show takes the layers along.
pub fn delete_items(ctx: &egui::Context, d: &crate::project_panel::Deletion) -> Outcome {
    let mut out = Outcome::Stay;
    let resp = egui::Modal::new(egui::Id::unique("delete-items"))
        .frame(frame(ctx))
        .show(ctx, |ui| {
            ui.set_width(420.0);
            let n = |n: usize| [("n", (n as i64).into())];
            title(ui, &trf("project-delete-title", &n(d.items)));
            ui.add_space(4.0);
            let body = trf("project-delete-body", &n(d.layers));
            ui.label(egui::RichText::new(body).color(widgets::palette(ui).text_dim));
            ui.add_space(16.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let text = egui::RichText::new(tr("project-delete-all")).color(Color32::BLACK);
                if ui
                    .add(egui::Button::new(text).fill(widgets::palette(ui).main))
                    .clicked()
                {
                    out = Outcome::Accept;
                }
                if ui.button(tr("button-cancel")).clicked() {
                    out = Outcome::Close;
                }
            });
        });
    if out == Outcome::Stay && resp.should_close() {
        out = Outcome::Close;
    }
    out
}

/// Projects that were never saved, and the earlier versions of the open one. What the user
/// picks goes to `st.choice`.
pub fn versions(ctx: &egui::Context, st: &mut VersionsState, left: &[Session]) -> Outcome {
    let mut out = Outcome::Stay;
    let resp = egui::Modal::new(egui::Id::unique("versions"))
        .frame(frame(ctx))
        .show(ctx, |ui| {
            ui.set_width(520.0);
            let dim = widgets::palette(ui).text_dim;
            title(
                ui,
                tr(match st.project {
                    Some(_) => "versions-title",
                    None => "unsaved-found-title",
                }),
            );
            ui.add_space(4.0);
            egui::ScrollArea::vertical()
                .max_height(420.0)
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if !left.is_empty() {
                        if st.project.is_some() {
                            section(ui, tr("unsaved-found-title"));
                        }
                        ui.label(egui::RichText::new(tr("unsaved-found-body")).color(dim));
                        ui.add_space(4.0);
                    }
                    for (i, s) in left.iter().enumerate() {
                        left_row(ui, st, i, s);
                    }
                    let Some(project) = st.project.clone() else {
                        return;
                    };
                    let name = project.file_name().unwrap_or_default().to_string_lossy();
                    ui.add_space(12.0);
                    ui.label(
                        egui::RichText::new(name)
                            .font(FontId::new(13.0, FontFamily::Name(MEDIUM.into()))),
                    );
                    let text = match st.versions.is_empty() {
                        true => "versions-none",
                        false => "versions-body",
                    };
                    ui.label(egui::RichText::new(tr(text)).color(dim));
                    ui.add_space(4.0);
                    for v in &st.versions {
                        let size = trf("size-kb", &[("n", (v.bytes.div_ceil(1024) as i64).into())]);
                        row(ui, &ago(v.at), &size, |ui| {
                            if ui.button(tr("versions-open")).clicked() {
                                st.choice = Some(Choice::Version {
                                    source: v.path.clone(),
                                    original: project.clone(),
                                });
                            }
                        });
                    }
                });
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let close = match st.project {
                    Some(_) => "button-close",
                    None => "unsaved-found-later",
                };
                if ui.button(tr(close)).clicked() {
                    out = Outcome::Close;
                }
            });
        });
    if out == Outcome::Stay && resp.should_close() {
        out = Outcome::Close;
    }
    out
}

/// A line of a list: what it is, more about it in grey, and buttons on the right.
fn row(ui: &mut Ui, what: &str, more: &str, buttons: impl FnOnce(&mut Ui)) {
    let p = widgets::palette(ui);
    let size = Vec2::new(ui.available_width(), ROW + 4.0);
    let layout = egui::Layout::right_to_left(egui::Align::Center);
    ui.allocate_ui_with_layout(size, layout, |ui| {
        buttons(ui);
        ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.label(egui::RichText::new(what).color(p.text));
            ui.add(
                egui::Label::new(egui::RichText::new(more).size(11.0).color(p.text_faint))
                    .truncate(),
            );
        });
    });
}

fn left_row(ui: &mut Ui, st: &mut VersionsState, i: usize, s: &Session) {
    let project = s.doc.project();
    // Its compositions tell a project without a name from another.
    let names: Vec<&str> = project
        .comps()
        .filter_map(|(id, _, _)| project.items.get(&id))
        .map(|item| item.name.as_str())
        .collect();
    let what = if names.is_empty() {
        s.title()
    } else {
        names.join(", ")
    };
    let what = match what.char_indices().nth(36) {
        Some((end, _)) => format!("{}…", what[..end].trim_end()),
        None => what,
    };
    let when = s.changed_at().map(ago).unwrap_or_default();
    row(ui, &what, &when, |ui| {
        if ui.button(tr("unsaved-found-open")).clicked() {
            st.choice = Some(Choice::Unsaved(i));
        }
        let sure = st.sure == Some(i);
        let text = if sure {
            egui::RichText::new(tr("unsaved-found-sure")).color(widgets::palette(ui).warn)
        } else {
            egui::RichText::new(tr("unsaved-found-delete"))
        };
        if ui.button(text).clicked() {
            st.sure = (!sure).then_some(i);
            if sure {
                st.choice = Some(Choice::Delete(i));
            }
        }
    });
}

/// How long ago, in the largest unit that fits.
fn ago(t: SystemTime) -> String {
    let minutes = t.elapsed().unwrap_or_default().as_secs() / 60;
    let (key, n) = match minutes {
        0 => ("ago-now", 0),
        1..=59 => ("ago-minutes", minutes),
        60..=1439 => ("ago-hours", minutes / 60),
        _ => ("ago-days", minutes / 1440),
    };
    trf(key, &[("n", (n as i64).into())])
}

/// Save something under a name. `heading` and `replaces` are the keys of the window's title
/// and of what it says for a name that is `taken`.
pub fn naming(
    ctx: &egui::Context,
    [heading, replaces]: [&str; 2],
    name: &mut String,
    taken: impl Fn(&str) -> bool,
) -> Outcome {
    let note = replaces;
    let mut out = Outcome::Stay;
    let resp = egui::Modal::new(egui::Id::unique("workspace"))
        .frame(frame(ctx))
        .show(ctx, |ui| {
            ui.set_width(360.0);
            title(ui, tr(heading));
            section(ui, tr("workspace-name"));
            let field = ui.add(
                egui::TextEdit::singleline(name)
                    .char_limit(60)
                    .desired_width(f32::INFINITY),
            );
            crate::focus::name(&field, tr("workspace-name"));
            // Ready to type at once.
            let shown = egui::Id::unique("workspace-shown");
            let fresh = ui.data(|d| d.get_temp::<bool>(shown)).is_none();
            if fresh {
                field.request_focus();
                ui.data_mut(|d| d.insert_temp(shown, true));
            }
            let valid = !name.trim().is_empty();
            let replaces = valid && taken(name.trim());
            ui.add_space(4.0);
            ui.label(
                egui::RichText::new(if replaces { tr(note) } else { "" })
                    .size(11.0)
                    .color(widgets::palette(ui).text_dim),
            );
            ui.add_space(8.0);
            let enter = field.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let label = tr(if replaces {
                    "button-replace"
                } else {
                    "button-save"
                });
                let ok = egui::Button::new(egui::RichText::new(label).color(Color32::BLACK))
                    .fill(widgets::palette(ui).main)
                    .min_size(Vec2::new(80.0, 26.0));
                if ui.add_enabled(valid, ok).clicked() || valid && enter {
                    out = Outcome::Accept;
                }
                if ui.button(tr("button-cancel")).clicked() {
                    out = Outcome::Close;
                }
            });
        });
    if out == Outcome::Stay && resp.should_close() {
        out = Outcome::Close;
    }
    if out != Outcome::Stay {
        ctx.data_mut(|d| d.remove::<bool>(egui::Id::unique("workspace-shown")));
    }
    out
}

/// The fields of a window: they scroll if the program is too low for all of them.
pub(crate) fn body(ui: &mut Ui, fields: impl FnOnce(&mut Ui)) {
    let room = ui.ctx().content_rect().height() - 160.0;
    egui::ScrollArea::vertical()
        .max_height(room.max(120.0))
        .auto_shrink([false, true])
        .show(ui, fields);
}

/// OK and Cancel at the bottom of a window.
pub(crate) fn buttons(ui: &mut Ui, valid: bool, out: &mut Outcome) {
    ui.add_space(16.0);
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let text = egui::RichText::new(tr("button-ok")).color(Color32::BLACK);
        let ok = egui::Button::new(text)
            .fill(widgets::palette(ui).main)
            .min_size(Vec2::new(80.0, 26.0));
        if ui.add_enabled(valid, ok).clicked() {
            *out = Outcome::Accept;
        }
        if ui.button(tr("button-cancel")).clicked() {
            *out = Outcome::Close;
        }
    });
}

/// How long the shutter of a composition is open, and when.
fn motion_blur(ui: &mut Ui, b: &mut MotionBlur) {
    use crate::fields::{self, Format};
    ui.checkbox(&mut b.enabled, tr("comp-blur-on"));
    let samples = f64::from(b.samples);
    let turn = Format::plain(1.0).suffix("°");
    ui.horizontal(|ui| {
        for (id, key, value, format) in [
            (
                "comp_angle",
                "comp-blur-angle",
                b.shutter_angle,
                turn.range(0.0, 720.0),
            ),
            (
                "comp_phase",
                "comp-blur-phase",
                b.shutter_phase,
                turn.range(-360.0, 360.0),
            ),
            (
                "comp_samples",
                "comp-blur-samples",
                samples,
                Format::plain(0.2).range(2.0, 64.0),
            ),
        ] {
            ui.vertical(|ui| {
                let dim = widgets::palette(ui).text_dim;
                ui.label(egui::RichText::new(tr(key)).size(11.0).color(dim));
                let id = egui::Id::unique(id);
                let Some(c) = fields::number(ui, id, value, format, 90.0, false, tr(key)) else {
                    return;
                };
                match key {
                    "comp-blur-angle" => b.shutter_angle = c.value.clamp(0.0, 720.0),
                    "comp-blur-phase" => b.shutter_phase = c.value.clamp(-360.0, 360.0),
                    _ => b.samples = c.value.round().clamp(2.0, 64.0) as u32,
                }
            });
            ui.add_space(12.0);
        }
    });
}

/// New composition or composition settings.
/// `encoded` says how the project keeps colours, see [`crate::colour`].
pub fn comp(ctx: &egui::Context, f: &mut CompForm, encoded: bool) -> Outcome {
    use crate::fields::{self, Format};
    let mut out = Outcome::Stay;
    let resp = egui::Modal::new(egui::Id::unique("comp_settings"))
        .frame(frame(ctx))
        .show(ctx, |ui| {
            ui.set_width(440.0);
            title(
                ui,
                tr(if f.editing.is_some() {
                    "comp-title-edit"
                } else {
                    "comp-title-new"
                }),
            );
            ui.add_space(6.0);
            body(ui, |ui| {
                section(ui, tr("comp-name"));
                let r =
                    ui.add(egui::TextEdit::singleline(&mut f.name).desired_width(f32::INFINITY));
                crate::focus::name(&r, tr("comp-name"));
                section(ui, tr("comp-size"));
                ui.horizontal(|ui| {
                    if let Some(c) = fields::number(
                        ui,
                        egui::Id::unique("comp_w"),
                        f.width,
                        Format::plain(4.0).range(1.0, 30_000.0),
                        90.0,
                        false,
                        tr("comp-width"),
                    ) {
                        f.width = c.value.round();
                    }
                    ui.label("×");
                    if let Some(c) = fields::number(
                        ui,
                        egui::Id::unique("comp_h"),
                        f.height,
                        Format::plain(4.0).range(1.0, 30_000.0),
                        90.0,
                        false,
                        tr("comp-height"),
                    ) {
                        f.height = c.value.round();
                    }
                    let current = SIZES
                        .iter()
                        .find(|(_, w, h)| f64::from(*w) == f.width && f64::from(*h) == f.height)
                        .map_or(tr("size-custom"), |(k, _, _)| tr(k));
                    egui::ComboBox::from_id_salt("comp_size_presets")
                        .selected_text(current)
                        .show_ui(ui, |ui| {
                            for (k, w, h) in SIZES {
                                let text = format!("{}  {w}×{h}", tr(k));
                                if ui
                                    .selectable_label(
                                        f.width == f64::from(w) && f.height == f64::from(h),
                                        text,
                                    )
                                    .clicked()
                                {
                                    f.width = f64::from(w);
                                    f.height = f64::from(h);
                                }
                            }
                        });
                });
                section(ui, tr("footage-pixels"));
                crate::footage::pixels(ui, "comp_pixels", &mut f.pixels);
                section(ui, tr("comp-rate"));
                ui.horizontal_wrapped(|ui| {
                    for (rate, label) in f.rates() {
                        if ui.selectable_label(f.rate == rate, label).clicked() {
                            f.rate = rate;
                        }
                    }
                });
                section(ui, tr("comp-duration"));
                ui.horizontal(|ui| {
                    if let Some(c) = fields::number(
                        ui,
                        egui::Id::unique("comp_d"),
                        f.seconds,
                        Format::plain(0.1)
                            .suffix(tr("unit-seconds"))
                            .range(0.04, 86_400.0),
                        110.0,
                        false,
                        tr("comp-duration"),
                    ) {
                        f.seconds = c.value;
                    }
                    let frames = (f.seconds * f.rate.as_f64()).round().max(1.0) as i64;
                    ui.label(
                        egui::RichText::new(trf("comp-frames", &[("n", frames.into())]))
                            .color(widgets::palette(ui).text_dim),
                    );
                });
                section(ui, tr("comp-start"));
                ui.horizontal(|ui| {
                    let p = widgets::palette(ui);
                    let good = f.start_frame().is_some();
                    let edit = egui::TextEdit::singleline(&mut f.start)
                        .desired_width(110.0)
                        .font(FontId::monospace(12.0))
                        .text_color(if good { p.text } else { p.error });
                    let r = ui.add(edit);
                    crate::focus::name(&r, tr("comp-start"));
                    ui.label(egui::RichText::new(tr("comp-start-hint")).color(p.text_dim));
                });
                section(ui, tr("comp-background"));
                let [r, g, b] = f.background;
                if let Some(c) = crate::colour::button_with(ui, [r, g, b, 1.0], encoded, false) {
                    f.background = [c[0], c[1], c[2]];
                }
                section(ui, tr("comp-blur"));
                motion_blur(ui, &mut f.blur);
            });
            let valid = !f.name.trim().is_empty() && f.start_frame().is_some();
            buttons(ui, valid, &mut out);
        });
    if out == Outcome::Stay && resp.should_close() {
        out = Outcome::Close;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_composition_keeps_a_rate_that_is_not_in_the_list() {
        let own = CompSettings {
            frame_rate: FrameRate::new(12, 1).expect("rate"),
            duration: FrameRate::new(12, 1).expect("rate").frame_to_time(30),
            ..default_comp()
        };
        let form = CompForm::from_settings(None, "c".into(), &own);
        assert_eq!(form.settings(), own);
        assert_eq!(form.rates().last(), Some(&(own.frame_rate, "12".into())));
        let phone = CompSettings {
            frame_rate: FrameRate::new(5997, 100).expect("rate"),
            ..default_comp()
        };
        let form = CompForm::from_settings(None, "c".into(), &phone);
        assert_eq!(form.settings().frame_rate, phone.frame_rate);
        assert_eq!(form.rates().last().map(|r| &*r.1), Some("59.97"));
        let usual = CompForm::new("c".into());
        assert_eq!(usual.rates().len(), RATES.len());
        assert_eq!(usual.settings(), default_comp());
    }

    #[test]
    fn a_composition_starts_at_the_timecode_typed() {
        let mut form = CompForm::new("c".into());
        assert_eq!(form.start, "0:00:00:00");
        form.start = "1:00:00:00".into();
        form.rate = FrameRate::FPS_25;
        let s = form.settings();
        assert_eq!(s.first_frame(), 90_000);
        // At another rate it is still an hour.
        let mut form = CompForm::from_settings(None, "c".into(), &s);
        assert_eq!(form.start, "1:00:00:00");
        form.rate = FrameRate::FPS_30;
        assert_eq!(form.settings().first_frame(), 108_000);
        form.start = "an hour".into();
        assert_eq!(form.start_frame(), None);
        // What a file has stays as it is, also between frames and before zero.
        let odd = CompSettings {
            start_time: mish_core::Time(-12_345),
            pixel_aspect: [7, 3],
            ..default_comp()
        };
        let form = CompForm::from_settings(None, "c".into(), &odd);
        assert_eq!(form.settings(), odd);
        assert!(form.start_frame().is_some());
    }

    #[test]
    fn fuzzy_prefers_word_starts_and_runs() {
        assert!(fuzzy("", "Save").is_some());
        assert!(fuzzy("sv", "Save").is_some());
        assert!(fuzzy("vs", "Save").is_none());
        let undo = fuzzy("un", "Undo").unwrap_or_default();
        let sun = fuzzy("un", "Sun and moon").unwrap_or_default();
        assert!(undo > sun);
        assert!(
            fuzzy("отм", "Отменить").is_some(),
            "Cyrillic is matched case-blind"
        );
        assert!(fuzzy("ОТМ", "отменить").is_some());
    }
}
