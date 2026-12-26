// SPDX-License-Identifier: GPL-3.0-only
//! Texts and controls that have to fit: in small windows, and in languages with long words.

use super::{Launch, MishApp};
use crate::dialogs::Dialog;
use crate::expressions::Place;
use crate::i18n::Lang;
use crate::panels::Panel;
use crate::queue::Queue;
use crate::session::Session;
use crate::settings_window::{Page, State};
use crate::theme::Theme;
use egui::accesskit::Role;
use egui::epaint::{ClippedShape, Shape, TextShape};
use egui::{Rect, Vec2, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use mish_core::{Command, Expression, LayerRef};

type Window = Harness<'static, MishApp>;

const LARGE: Vec2 = vec2(1440.0, 900.0);
/// The least the program can be made.
const SMALL: Vec2 = crate::scale::ROOM;
/// Short words, long ones, and another alphabet.
const LANGS: [Lang; 3] = [Lang::En, Lang::De, Lang::Ru];

fn texts<'a>(s: &'a Shape, clip: Rect, out: &mut Vec<(Rect, &'a TextShape)>) {
    match s {
        Shape::Vec(all) => all.iter().for_each(|s| texts(s, clip, out)),
        Shape::Text(t) if !t.galley.text().trim().is_empty() => out.push((clip, t)),
        _ => {}
    }
}

/// Texts that are cut without "…", lie over each other or are not on the screen.
fn faults(shapes: &[ClippedShape], screen: Rect) -> Vec<String> {
    let mut all = Vec::new();
    for s in shapes {
        texts(&s.shape, s.clip_rect, &mut all);
    }
    let mut out = Vec::new();
    let mut seen: Vec<(Rect, &str)> = Vec::new();
    for (clip, t) in all {
        let r = t.visual_bounding_rect();
        let text = t.galley.text();
        // What a list has scrolled away is cut by the list.
        if clip.contains_rect(screen) && !screen.expand(1.0).contains_rect(r) {
            out.push(format!("off the screen {text:?} {r}"));
        }
        let there = r.intersect(clip);
        if !there.is_positive() {
            continue;
        }
        if r.right() > clip.right() + 1.0 || r.left() < clip.left() - 1.0 {
            out.push(format!("cut {text:?} {r} by {clip}"));
        }
        for (other, name) in &seen {
            let both = there.intersect(*other);
            if both.width() > 2.0 && both.height() > 3.0 {
                out.push(format!("over each other {text:?} and {name:?} at {both}"));
            }
        }
        seen.push((there, text));
    }
    out
}

/// What was drawn of the window, or only of the dialog that is open over it.
fn in_front(h: &Window) -> &[ClippedShape] {
    let all = &h.output().shapes;
    let screen = h.ctx.content_rect();
    let dims = |s: &ClippedShape| match &s.shape {
        Shape::Rect(r) => r.rect.contains_rect(screen) && (1..255).contains(&r.fill.a()),
        _ => false,
    };
    let from = if h.state().dialog.is_open() {
        all.iter().rposition(dims).expect("a dimmed window") + 1
    } else {
        0
    };
    &all[from..]
}

fn faults_of(h: &Window) -> Vec<String> {
    faults(in_front(h), h.ctx.content_rect())
}

fn window(size: Vec2, lang: Lang, file: &str, look: Option<Theme>, show: &str) -> Window {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../examples/");
    // A copy: what a test changes would go into a journal next to the example.
    let path = std::path::PathBuf::from(format!("{dir}{file}.mish"));
    let session = Session::copy(&path, &path, file.to_owned(), None);
    let session = session.expect("the example");
    let layer = match file {
        "effects" => "Two colours",
        "text" => "Title",
        "expressions" => "Label",
        _ => "Shapes",
    };
    // Some dialogs take more frames than usual to come to rest, on Windows six.
    let b = Harness::builder().with_size(size).with_max_steps(20);
    // The runners have no fonts for some of the languages: there are boxes, as in the program.
    let b = b.allow_missing_glyphs();
    let light = look.is_some_and(|t| t.palette().light);
    let b = b.with_theme(if light {
        egui::Theme::Light
    } else {
        egui::Theme::Dark
    });
    let b = if look.is_some() { b.wgpu() } else { b };
    let mut h = b.build_eframe(|cc| {
        MishApp::new(
            cc,
            Launch {
                session: Some(session),
                adapter: "Apple M5 · Metal · IntegratedGpu".into(),
                lang: Some(lang),
                theme: look,
                show: (!show.is_empty()).then(|| show.to_owned()),
                layer: Some(layer.to_owned()),
                ..Launch::default()
            },
        )
    });
    h.run_steps(8);
    h
}

/// Three renders: a usual one, one with a long name under way, and one that failed.
fn queue(comp: mish_core::Id) -> Queue {
    let mut q = Queue::new(egui::Context::default());
    let long = "Opening titles, second version with the longer music";
    q.add(comp, "Main".into(), "/films/Main.mp4".into(), [0, 250]);
    let file = format!("/films/{long}.mov");
    q.add(comp, long.into(), file.into(), [0, 12_500]);
    q.add(comp, "Failed".into(), "/films/failed.mov".into(), [0, 250]);
    let (done, total) = (1200, 12_500);
    q.items[1].state = crate::queue::State::Rendering { done, total };
    let why = "the disk is full, nothing more can be written to it";
    q.items[2].state = crate::queue::State::Failed(why.into());
    q
}

fn versions() -> Dialog {
    let one = |n: u64| mish_project::store::Version {
        path: format!("{n}.mish").into(),
        at: std::time::SystemTime::now(),
        bytes: 1024 * n,
    };
    Dialog::Versions(crate::dialogs::VersionsState {
        project: Some("effects.mish".into()),
        versions: (1..40).map(one).collect(),
        ..Default::default()
    })
}

fn dialogs() -> Vec<Dialog> {
    let mut all = vec![
        Dialog::Shortcuts(Default::default()),
        versions(),
        Dialog::Welcome,
        Dialog::Palette(Default::default()),
        Dialog::Unsaved(crate::dialogs::After::Quit),
        Dialog::Comp(Box::new(crate::dialogs::CompForm::new("Main".into()))),
        Dialog::Precompose(crate::precompose::Form::new("Main".into(), true)),
        Dialog::Stretch(crate::stretch::Form::new(100.0, 10.0)),
    ];
    all.extend(Page::ALL.map(|p| Dialog::Settings(State::at(p))));
    all
}

#[test]
fn dialogs_fit_into_the_smallest_window() {
    // The edges of dialogs are thicker in some themes.
    let usual = LANGS.map(|lang| (lang, Theme::Graphite));
    for (lang, theme) in usual.into_iter().chain([(Lang::Ru, Theme::Zine)]) {
        let mut h = window(SMALL, lang, "effects", None, "");
        h.state_mut().settings.theme = theme;
        for dialog in dialogs() {
            let name = format!("{lang:?} {theme:?} {dialog:?}");
            h.state_mut().dialog = dialog;
            // The first frames only measure it.
            h.run_steps(6);
            assert_eq!(faults_of(&h), [""; 0], "{}", &name[..name.len().min(60)]);
        }
    }
}

/// Everything that is written in the open dialog, and where.
fn written(h: &Window) -> Vec<(String, Rect)> {
    let mut all = Vec::new();
    for s in in_front(h) {
        texts(&s.shape, s.clip_rect, &mut all);
    }
    let one = |(_, t): &(Rect, &TextShape)| (t.galley.text().to_owned(), t.visual_bounding_rect());
    all.iter().map(one).collect()
}

/// A dialog that is open while the window gets smaller, or everything in it larger, looks as if
/// it had been opened then.
#[test]
fn dialogs_get_smaller_with_the_window() {
    let steps = |h: &mut Window, size: Vec2| {
        for _ in 0..20 {
            h.set_size(size / h.ctx.zoom_factor());
            h.step();
        }
    };
    for (dialog, again) in dialogs().into_iter().zip(dialogs()) {
        let name = format!("{dialog:?}");
        let name = &name[..name.len().min(40)];
        let mut h = window(LARGE, Lang::Ru, "effects", None, "");
        h.state_mut().dialog = dialog;
        steps(&mut h, LARGE);
        // As with the slider in the settings.
        h.state_mut().settings.scale = 2.0;
        steps(&mut h, LARGE);
        assert!(h.ctx.zoom_factor() > 1.5);
        assert_eq!(faults_of(&h), [""; 0], "{name}");

        let mut other = window(LARGE, Lang::Ru, "effects", None, "");
        other.state_mut().settings.scale = 2.0;
        steps(&mut other, LARGE);
        other.state_mut().dialog = again;
        steps(&mut other, LARGE);
        let (now, then) = (written(&h), written(&other));
        assert_eq!(now.len(), then.len(), "{name}");
        for ((text, a), (_, b)) in now.iter().zip(&then) {
            assert!(
                (a.min - b.min).length() < 1.5,
                "{name}: {text:?} at {a}, not {b}"
            );
        }
    }
}

/// A text that is read from right to left begins at the right: what is left out is at the
/// left. egui cuts at the right, so it must not have to.
#[test]
fn texts_from_right_to_left_are_cut_at_their_end() {
    let from_right = |c: char| (0x0590..=0x08FF).contains(&u32::from(c));
    let mut dots = 0;
    for show in [
        "",
        "effect-controls",
        "effects",
        "character",
        "preview",
        "shortcuts",
    ] {
        for letters in [1.0, crate::settings::TEXT_MAX] {
            let mut h = window(SMALL, Lang::Ar, "text", None, show);
            h.state_mut().settings.letters.size = letters;
            h.run_steps(6);
            let mut all = Vec::new();
            for s in &h.output().shapes {
                texts(&s.shape, s.clip_rect, &mut all);
            }
            for (_, t) in all {
                let text = t.galley.text();
                if text.contains(from_right) {
                    assert!(!t.galley.elided, "{show} {letters}: {text:?}");
                    dots += usize::from(text.starts_with('…'));
                }
            }
        }
    }
    assert!(dots > 10, "{dots} texts are too long");
}

/// The menus, the name of the project, and the buttons at the end do not lie over each other,
/// with the longest words and the largest letters.
#[test]
fn the_title_bar_has_room_for_its_buttons() {
    let menus = [
        "file", "edit", "comp", "layer", "anim", "view", "window", "help",
    ];
    let actions = ["action-undo", "action-redo", "action-save"];
    for lang in Lang::ALL {
        for letters in [1.0, crate::settings::TEXT_MAX] {
            let mut h = window(SMALL, lang, "effects", None, "");
            h.state_mut().settings.letters.size = letters;
            h.run_steps(6);
            let name = format!("{lang:?} {letters}");
            let of = |key: &str| {
                let text = crate::i18n::tr_in(lang, key);
                let all = h.query_all_by_role_and_label(Role::Button, text);
                let top = all.map(|b| b.rect()).find(|r| r.top() < 40.0);
                top.unwrap_or_else(|| panic!("{name}: no {key}"))
            };
            let mut end = 0.0;
            for key in menus {
                let r = of(&format!("menu-{key}"));
                assert!(r.left() >= end - 0.5, "{name}: {key} at {r}, after {end}");
                end = r.right();
            }
            // The project between them, whole or cut or not at all.
            let mut all = Vec::new();
            for s in &h.output().shapes {
                texts(&s.shape, s.clip_rect, &mut all);
            }
            let title = |t: &TextShape| t.galley.text() == "effects" && t.pos.y < 40.0;
            if let Some((_, t)) = all.iter().find(|(_, t)| title(t)) {
                let r = t.visual_bounding_rect();
                assert!(r.left() >= end, "{name}: the project at {r}, after {end}");
                end = r.right();
                let menu = of("menu-help");
                assert!(off(r, menu) < 1.5, "{name}: {r} is not in line with {menu}");
            } else {
                // Only with no room for a few letters.
                let room = of(actions[0]).left() - end;
                assert!(letters > 1.0 && room < 80.0, "{name}: no project in {room}");
            }
            for key in actions {
                let r = of(key);
                assert!(r.left() >= end - 0.5, "{name}: {key} at {r}, after {end}");
                end = r.right();
            }
            assert!(end <= SMALL.x, "{name}: {end}");

            // The program's own name is there wherever there is room for it.
            h.set_size(LARGE);
            h.run_steps(4);
            let own = crate::i18n::tr_in(lang, "app-name");
            assert!(
                h.query_by_role_and_label(Role::Label, own).is_some(),
                "{name}"
            );
        }
    }
}

/// A window that has come to rest is asked for controls without a name; see `Harness::run`.
#[test]
fn everything_in_dialogs_has_a_name() {
    use mish_core::project::Footage;
    let mut h = window(LARGE, Lang::En, "effects", None, "");
    for dialog in dialogs() {
        h.state_mut().dialog = dialog;
        h.run();
    }
    let s = h.state_mut().session.as_mut().expect("open");
    let id = s.doc.project().peek_id();
    let (name, footage) = ("one.mov".into(), Footage::file("/nowhere/one.mov"));
    let parent = None;
    s.apply_in(
        mish_core::Command::AddFootage {
            id,
            name,
            parent,
            footage,
        },
        None,
    );
    let spaces = vec!["ACEScg".to_owned()];
    let form = crate::footage::Form::new(s.doc.project(), &[id], id, spaces);
    h.state_mut().dialog = Dialog::Footage(Box::new(form.expect("footage")));
    h.run();
}

#[test]
fn the_shortcuts_can_be_closed_and_reset_in_the_smallest_window() {
    let mut h = window(SMALL, Lang::En, "effects", None, "shortcuts");
    h.run_steps(4);
    let screen = h.ctx.content_rect();
    for name in ["Close", "Reset all"] {
        let r = h.get_by_role_and_label(Role::Button, name).rect();
        assert!(screen.contains_rect(r), "{name} at {r}");
    }
    h.get_by_role_and_label(Role::Button, "Close").click();
    h.run_steps(3);
    assert!(!h.state().dialog.is_open());
}

#[test]
fn the_render_queue_keeps_its_columns_apart() {
    let shown = |width: f32| {
        let mut h = Harness::builder()
            .with_size(vec2(width, 260.0))
            .build_ui_state(
                |ui, q: &mut Queue| crate::queue_panel::show(ui, q, None),
                queue(mish_core::Id(1)),
            );
        h.run_steps(3);
        faults(&h.output().shapes, h.ctx.content_rect())
    };
    for width in [320.0, 480.0, 610.0, 1100.0, 2000.0] {
        assert_eq!(shown(width), [""; 0], "{width}");
    }
}

/// The times of the ruler that are drawn.
fn times(h: &Window) -> Vec<String> {
    let mut all = Vec::new();
    for s in &h.output().shapes {
        texts(&s.shape, s.clip_rect, &mut all);
    }
    let size = |t: &TextShape| t.galley.job.sections[0].format.font_id.size;
    let time = |t: &str| t.len() == 8 && t.split(':').all(|n| n.parse::<u32>().is_ok());
    all.iter()
        .filter(|(_, t)| size(t) == 10.0 && time(t.galley.text()))
        .map(|(_, t)| t.galley.text().to_owned())
        .collect()
}

#[test]
fn the_ruler_has_no_part_of_a_time() {
    for size in [LARGE, SMALL] {
        let h = window(size, Lang::En, "effects", None, "");
        let cut = |f: &String| f.contains(":0");
        let found: Vec<String> = faults_of(&h).into_iter().filter(cut).collect();
        assert_eq!(found, [""; 0], "{size}");
        // The ones that fit are there.
        let times = times(&h);
        assert!(times.len() >= 2 && times[0] == "00:00:00", "{times:?}");
    }
}

#[test]
fn the_graph_says_and_offers_everything_in_a_small_window() {
    for lang in LANGS {
        let mut h = window(SMALL, lang, "effects", None, "graph");
        let hint = crate::i18n::tr_in(lang, "graph-empty");
        let about = |f: &String| f.contains(hint);
        let found: Vec<String> = faults_of(&h).into_iter().filter(about).collect();
        assert_eq!(found, [""; 0], "{lang:?}");
        // The last of the tools is beyond the edge, and can be scrolled to.
        let last = crate::i18n::tr_in(lang, "action-key-hold");
        let right = h.ctx.content_rect().right();
        let at = |h: &Window| h.get_by_role_and_label(Role::Button, last).rect();
        assert!(at(&h).right() > right, "{lang:?}: there is room for all");
        h.get_by_role_and_label(Role::Button, last).scroll_to_me();
        h.run_steps(30);
        assert!(at(&h).right() <= right, "{lang:?}: {}", at(&h));
    }
}

#[test]
fn long_names_in_lists_end_with_dots() {
    use crate::widgets::{Lead, Row};
    let name = "Opening titles, second version";
    for detail in ["", "1920×1080"] {
        let mut h = Harness::builder()
            .with_size(vec2(170.0, 60.0))
            .build_ui(move |ui| {
                let row = Row {
                    depth: 1,
                    fold: None,
                    lead: Lead::Icon(crate::icons::Icon::Comp),
                    name,
                    detail,
                    selected: false,
                    open: false,
                    alternate: false,
                };
                row.show(ui);
            });
        h.run_steps(2);
        assert_eq!(faults(&h.output().shapes, h.ctx.content_rect()), [""; 0]);
        // The pointer over it shows it whole.
        let row = h.get_by_role_and_label(Role::ListItem, name).rect();
        h.hover_at(row.center());
        h.run_steps(60);
        assert!(h.query_by_role_and_label(Role::Label, name).is_some());
    }
}

#[test]
fn the_tabs_fit_over_narrow_panels() {
    let panels = ["", "character", "paragraph", "info", "audio", "effects"];
    for lang in LANGS {
        for show in panels.into_iter().chain(["effect-controls"]) {
            let h = window(SMALL, lang, "effects", None, show);
            assert_eq!(faults_of(&h), [""; 0], "{lang:?} {show}");
            let screen = h.ctx.content_rect();
            for tab in h.get_all_by_role(Role::Tab) {
                assert!(screen.contains_rect(tab.rect()), "{lang:?}: {}", tab.rect());
            }
            // So there is nothing to scroll.
            let bars = h.query_all_by_role(Role::ScrollBar).map(|b| b.rect());
            assert_eq!(bars.filter(|b| b.width() > b.height()).count(), 0);
        }
    }
    let mut h = window(SMALL, Lang::En, "effects", None, "");
    let name = "Effect Controls";
    let tab = h.get_by_role_and_label(Role::Tab, name).rect();
    h.hover_at(tab.center());
    h.run_steps(60);
    assert!(h.query_by_role_and_label(Role::Label, name).is_some());
}

#[test]
fn the_tabs_follow_the_window() {
    let shown = |h: &Window| {
        let mut all = Vec::new();
        for s in &h.output().shapes {
            texts(&s.shape, s.clip_rect, &mut all);
        }
        let of = |t: &TextShape| t.galley.text() == "Effect Controls";
        let tab = all.iter().find(|(_, t)| of(t)).expect("the tab").1;
        !tab.galley.elided
    };
    let mut h = window(LARGE, Lang::En, "effects", None, "");
    assert!(shown(&h));
    for (size, whole) in [(SMALL, false), (LARGE, true)] {
        h.set_size(size);
        // It asks for the frame in which they are fitted; nothing else may come.
        let mut asked = false;
        for _ in 0..4 {
            h.step();
            let causes = h.ctx.repaint_causes();
            asked |= causes.iter().any(|c| c.file.ends_with("app.rs"));
        }
        assert!(asked, "{size}");
        assert_eq!(shown(&h), whole, "{size}");
    }
}

#[test]
fn the_lists_of_the_preview_fit_into_its_panel() {
    for lang in LANGS {
        for size in [SMALL, vec2(1100.0, 700.0), LARGE] {
            let h = window(size, lang, "effects", None, "preview");
            assert_eq!(faults_of(&h), [""; 0], "{lang:?} {size}");
            let tab = crate::i18n::tr_in(lang, "panel-preview");
            let tab = h.get_by_role_and_label(Role::Tab, tab).rect();
            let name = crate::i18n::tr_in(lang, "preview-range");
            let list = h.get_by_role_and_label(Role::ComboBox, name).rect();
            // The viewer begins where the panel ends.
            let viewer = crate::i18n::tr_in(lang, "panel-composition");
            let viewer = h.get_by_role_and_label(Role::Tab, viewer).rect();
            assert!(list.right() < viewer.left() - 4.0, "{lang:?} {list}");
            assert!(list.width() > 90.0 && list.top() > tab.bottom());
        }
    }
}

#[test]
fn hints_of_empty_panels_keep_off_the_edges() {
    for lang in LANGS {
        for size in [vec2(170.0, 200.0), vec2(170.0, 70.0), vec2(400.0, 200.0)] {
            let of = |key| crate::i18n::tr_in(lang, key);
            let (title, hint) = (of("empty-no-comp"), of("empty-pick-comp"));
            let mut h = Harness::builder().with_size(size).build_ui(move |ui| {
                crate::widgets::empty(ui, crate::icons::Icon::Layers, title, hint);
            });
            h.run_steps(2);
            let screen = h.ctx.content_rect();
            assert_eq!(
                faults(&h.output().shapes, screen),
                [""; 0],
                "{lang:?} {size}"
            );
            let mut all = Vec::new();
            for s in &h.output().shapes {
                texts(&s.shape, s.clip_rect, &mut all);
            }
            assert_eq!(all.len(), 2);
            for (_, t) in all {
                let r = t.visual_bounding_rect();
                let room = screen.shrink2(vec2(10.0, 0.0));
                assert!(room.contains_rect(r), "{lang:?} {size}: {r}");
            }
        }
    }
}

/// The scroll bars that can be seen in the dialog.
fn bars(h: &Window) -> usize {
    let boxes = in_front(h).iter().filter_map(|s| match &s.shape {
        Shape::Rect(r) if r.fill.a() > 60 => Some(r.rect),
        _ => None,
    });
    let boxes: Vec<Rect> = boxes.collect();
    let edge = boxes.iter().map(|r| r.right()).fold(0.0, f32::max);
    // At the right end, narrow and upright.
    let bar = |r: &&Rect| {
        r.right() > edge - 40.0 && (4.0..=8.0).contains(&r.width()) && r.height() > r.width() + 2.0
    };
    boxes.iter().filter(bar).count()
}

#[test]
fn dialogs_show_that_there_is_more_below() {
    let comp = || Dialog::Comp(Box::new(crate::dialogs::CompForm::new("Main".into())));
    let look = || Dialog::Settings(State::at(Page::Look));
    let short = || Dialog::Stretch(crate::stretch::Form::new(100.0, 10.0));
    let keys = || Dialog::Shortcuts(Default::default());
    let palette = || Dialog::Palette(Default::default());
    let all: [(Vec2, &dyn Fn() -> Dialog, usize); 8] = [
        (SMALL, &comp, 1),
        (SMALL, &look, 1),
        (SMALL, &keys, 1),
        (SMALL, &versions, 1),
        (SMALL, &palette, 1),
        (LARGE, &keys, 1),
        // Everything is there already.
        (SMALL, &short, 0),
        (LARGE, &comp, 0),
    ];
    for (size, dialog, count) in all {
        let mut h = window(size, Lang::En, "effects", None, "");
        h.state_mut().dialog = dialog();
        h.run_steps(20);
        let name = format!("{:?}", h.state().dialog);
        assert_eq!(bars(&h), count, "{size} {}", &name[..name.len().min(30)]);
    }
}

/// How far the middle of `r` is from the middle of the row that `of` is in.
fn off(r: Rect, of: Rect) -> f32 {
    (r.center().y - of.center().y).abs()
}

/// Whatever a value is changed with: numbers, colours, lists, check marks, curves and files.
#[test]
fn values_are_level_with_the_names_of_their_properties() {
    use mish_core::{Id, LayerRef, Time};
    let (comp, layer) = (Id(1), Id(2));
    let fields = [
        Role::Slider,
        Role::ColorWell,
        Role::ComboBox,
        Role::CheckBox,
        Role::Button,
    ];
    let mut kinds = std::collections::HashSet::new();
    for effect in crate::effects::ALL.iter() {
        let own = effect.of.props([100.0, 100.0]);
        let high = 40.0 * effect.params.len() as f32 + 40.0;
        let mut h = Harness::builder()
            .with_size(vec2(400.0, high))
            .build_ui(move |ui| {
                // As the theme has it.
                let space = ui.spacing_mut();
                space.interact_size.y = crate::widgets::ROW;
                space.button_padding = vec2(8.0, 4.0);
                for p in &effect.params {
                    let path = [p.param.id.to_owned()];
                    let prop = own.get(&path).expect("the parameter");
                    let (owner, at) = (("test", comp, layer), LayerRef { comp, layer });
                    crate::properties::property_row(
                        ui,
                        owner,
                        at,
                        p.key,
                        &path,
                        prop,
                        true,
                        Time::ZERO,
                    );
                }
            });
        h.run_steps(2);
        for p in &effect.params {
            // There are no layers to choose from without a project. It is the list that menus
            // have.
            if p.param.kind == mish_effects::ParamKind::Layer {
                continue;
            }
            let name = [("name", crate::i18n::tr(p.key).into())];
            let name = crate::i18n::trf("a11y-stopwatch", &name);
            // It is in the middle of the row, as the name is.
            let watch = h.get_by_role_and_label(Role::CheckBox, &name).rect();
            let mut found = 0;
            for role in fields {
                let there = h.query_all_by_role(role).map(|n| n.rect());
                for r in there.filter(|r| r.left() > watch.right() && off(*r, watch) < 12.0) {
                    let what = format!("{} {role:?} {r} at {watch}", p.key);
                    assert!(off(r, watch) < 0.1, "not level: {what}");
                    assert!(r.height() <= crate::fields::HEIGHT, "too high: {what}");
                    kinds.insert(format!("{role:?}"));
                    found += 1;
                }
            }
            assert!(found > 0, "{} has nothing to change it with", p.key);
        }
    }
    assert_eq!(kinds.len(), fields.len(), "{kinds:?}");
}

/// Show the properties of the selected layer in the timeline.
fn expand(h: &mut Window) {
    let comp = h.state().active_comp.expect("a composition");
    let st = h.state_mut().timelines.entry(comp).or_default();
    st.expanded.extend(st.selected.clone());
    h.run_steps(4);
}

#[test]
fn numbers_in_the_timeline_are_level_with_their_names() {
    // Only the rows that can be seen are there.
    let mut h = window(vec2(1440.0, 1600.0), Lang::En, "effects", None, "");
    expand(&mut h);
    let watches = h.query_all_by_role(Role::CheckBox);
    let watches: Vec<Rect> = watches.map(|w| w.rect()).collect();
    let mut found = 0;
    for field in h.query_all_by_role(Role::Slider) {
        let r = field.rect();
        // Only the timeline has the stopwatch behind the numbers, with the button of the
        // expression between them.
        let behind =
            |w: &&Rect| (0.0..40.0).contains(&(w.left() - r.right())) && off(r, **w) < 12.0;
        if let Some(w) = watches.iter().find(behind) {
            assert!(off(r, *w) < 0.1, "{r} at {w}");
            found += 1;
        }
    }
    assert!(found >= 4, "{found} numbers");
}

#[test]
fn names_of_themes_keep_apart() {
    for size in [SMALL, LARGE] {
        for letters in [1.0, crate::settings::TEXT_MAX] {
            let mut h = window(size, Lang::Ru, "effects", None, "");
            h.state_mut().settings.letters.size = letters;
            h.state_mut().dialog = Dialog::Settings(State::at(Page::Look));
            h.run_steps(8);
            assert_eq!(faults_of(&h), [""; 0], "{size} {letters}");
        }
    }
}

/// The drawings of a theme are in the title bar where nothing else is, whole, and gone where
/// there is no room for them.
#[test]
fn drawings_of_themes_keep_off_the_title_bar() {
    let drawn = |h: &Window| -> Vec<Rect> {
        let pictures = h.output().shapes.iter().filter_map(|s| match &s.shape {
            Shape::Mesh(m) if m.texture_id != egui::TextureId::default() => Some(m.calc_bounds()),
            _ => None,
        });
        // The logo is smaller, and the band along the lower edge is lower.
        let high = |r: &Rect| r.bottom() < 40.0 && r.height() > 30.0;
        pictures.filter(high).collect()
    };
    for (size, there) in [(SMALL, false), (LARGE, true)] {
        let mut h = window(size, Lang::Ru, "effects", None, "");
        assert_eq!(drawn(&h).len(), 0, "the usual theme has none");
        for t in Theme::FESTIVE.into_iter().chain(Theme::LOUD) {
            h.state_mut().settings.theme = t;
            h.run_steps(4);
            assert_eq!(faults_of(&h), [""; 0], "{size} {t:?}");
            let all = drawn(&h);
            assert_eq!(all.len(), usize::from(there), "{size} {t:?}");
            for r in all {
                let over = written(&h).into_iter().find(|(_, w)| w.intersects(r));
                assert_eq!(over, None, "{t:?}");
            }
        }
    }
}

/// A picture that is made brighter in a viewer without room for the number that does it.
/// Needs a GPU, as the viewer does.
#[test]
fn a_narrow_viewer_tells_what_changes_the_picture() {
    use egui::Key;
    let Some(_turn) = super::viewer_tests::gpu() else {
        return;
    };
    let mut h = window(SMALL, Lang::En, "effects", Some(Theme::Graphite), "");
    let comp = h.state().active_comp.expect("a composition");
    let of = |h: &Window, role: Role, key: &str| {
        let name = crate::i18n::tr_in(Lang::En, key);
        h.query_by_role_and_label(role, name).map(|n| n.rect())
    };
    let accent = Theme::Graphite.palette().accent;
    let lit = |h: &Window, r: Rect| {
        let in_accent = |s: &Shape| match s {
            Shape::Rect(s) => r.contains_rect(s.rect) && s.fill == accent,
            Shape::Mesh(m) => {
                r.contains_rect(m.calc_bounds()) && m.vertices.iter().any(|v| v.color == accent)
            }
            _ => false,
        };
        h.output().shapes.iter().any(|s| in_accent(&s.shape))
    };
    let press = |h: &mut Window, key: Key| {
        h.key_press(key);
        h.run_steps(4);
    };
    let plain = of(&h, Role::Button, "viewer-more").expect("the menu");
    assert!(!lit(&h, plain));

    h.state_mut().views.entry(comp).or_default().look.exposure = 1.0;
    h.run_steps(4);
    assert_eq!(of(&h, Role::Button, "viewer-more"), None);
    let r = of(&h, Role::Button, "viewer-more-changed").expect("it says so");
    assert!(lit(&h, r));

    // With the keyboard: to the menu, over the number to the button that resets it.
    let name = crate::i18n::tr_in(Lang::En, "viewer-more-changed");
    h.get_by_role_and_label(Role::Button, name).focus();
    h.run_steps(3);
    press(&mut h, Key::Enter);
    let number = crate::i18n::tr_in(Lang::En, "viewer-exposure");
    assert!(h.query_by_role_and_label(Role::Slider, number).is_some());
    press(&mut h, Key::ArrowDown);
    assert!(h.get_by_role_and_label(Role::Slider, number).is_focused());
    press(&mut h, Key::Tab);
    let reset = crate::i18n::tr_in(Lang::En, "viewer-exposure-reset");
    assert!(h.get_by_role_and_label(Role::Button, reset).is_focused());
    press(&mut h, Key::Enter);
    assert_eq!(h.state().views[&comp].look.exposure, 0.0);
    press(&mut h, Key::Escape);
    assert!(
        of(&h, Role::Slider, "viewer-exposure").is_none(),
        "it closes"
    );
    let r = of(&h, Role::Button, "viewer-more").expect("as before");
    assert!(!lit(&h, r));

    // The switches of the overlays are there too, and the channel.
    h.hover_at(r.center());
    h.drag_at(r.center());
    h.drop_at(r.center());
    h.run_steps(4);
    let grid = crate::i18n::tr_in(Lang::En, "action-grid");
    h.get_by_role_and_label(Role::CheckBox, grid).click();
    h.run_steps(4);
    assert!(h.state().views[&comp].grid);
    let red = crate::i18n::tr_in(Lang::En, "viewer-ch-red");
    h.get_by_role_and_label(Role::RadioButton, red).click();
    h.run_steps(4);
    assert!(of(&h, Role::Button, "viewer-more-changed").is_some());

    // With room for everything there is no such menu.
    h.set_size(LARGE);
    h.run_steps(8);
    for key in ["viewer-more", "viewer-more-changed"] {
        assert_eq!(of(&h, Role::Button, key), None, "{key}");
    }
}

/// Between the time, the transport and the zoom there is not always room for all the tools.
/// Needs a GPU, as the viewer does.
#[test]
fn tools_under_the_viewer_are_whole_or_not_there() {
    let Some(_turn) = super::viewer_tests::gpu() else {
        return;
    };
    let mut seen = [0, 0];
    for step in 0..18 {
        let size = vec2(800.0 + 40.0 * step as f32, 700.0);
        let h = window(size, Lang::En, "effects", Some(Theme::Graphite), "");
        let of = |role: Role, key: &str| {
            let name = crate::i18n::tr_in(Lang::En, key);
            h.query_by_role_and_label(role, name).map(|n| n.rect())
        };
        let play = of(Role::Button, "action-play").expect("the transport");
        // The transport is in the middle and has two more buttons at each side.
        let [left, right] = [play.left() - 40.0, play.right() + 40.0];
        for (i, key) in ["action-region", "viewer-exposure-reset"]
            .iter()
            .enumerate()
        {
            let role = [Role::CheckBox, Role::Button][i];
            seen[i] += usize::from(of(role, key).is_some());
        }
        let mut all = true;
        for key in ["transparency", "grid", "safe-zones", "rulers", "region"] {
            let key = format!("action-{key}");
            if let Some(r) = of(Role::CheckBox, &key) {
                assert!(r.right() <= left, "{size} {key}: {r}, up to {left}");
            } else {
                all = false;
            }
        }
        for (role, key) in [
            (Role::Button, "viewer-exposure-reset"),
            (Role::Slider, "viewer-exposure"),
        ] {
            if let Some(r) = of(role, key) {
                assert!(r.left() >= right, "{size} {key}: {r}, from {right}");
            } else {
                all = false;
            }
        }
        // What is not there is in a menu.
        let more = of(Role::Button, "viewer-more");
        assert_eq!(more.is_none(), all, "{size}: {more:?}");
        if let Some(r) = more {
            assert!(r.left() >= right, "{size}: {r}, from {right}");
        }
    }
    // Both kinds of width were among them.
    assert!(seen.iter().all(|n| (1..18).contains(n)), "{seen:?}");
}

#[test]
fn numbers_of_the_sound_scale_keep_apart() {
    for size in [SMALL, LARGE] {
        for letters in [1.0, crate::settings::TEXT_MAX] {
            // Higher, so that all of the panel is in view.
            let mut h = window(size + vec2(0.0, 300.0), Lang::Ru, "effects", None, "audio");
            h.state_mut().settings.letters.size = letters;
            h.run_steps(6);
            assert_eq!(faults_of(&h), [""; 0], "{size} {letters}");
            let mut all = Vec::new();
            for s in &h.output().shapes {
                texts(&s.shape, s.clip_rect, &mut all);
            }
            let count = |t: &str| all.iter().filter(|(_, s)| s.galley.text() == t).count();
            let some = ["-60", "-48", "-36", "-24"].map(count);
            assert!(some.iter().sum::<usize>() > 0, "{size} {letters}");
        }
    }
}

/// The tools of the graph that are beyond its edge: a bar under them says that they are there.
#[test]
fn the_graph_shows_that_there_are_more_tools() {
    let mut h = window(LARGE, Lang::Ru, "effects", None, "graph");
    for (size, there) in [(LARGE, false), (SMALL, true)] {
        h.set_size(size);
        h.run_steps(20);
        let fit = crate::i18n::tr_in(Lang::Ru, "graph-fit");
        let tools = h.get_by_role_and_label(Role::Button, fit).rect();
        let under = |s: &ClippedShape| match &s.shape {
            Shape::Rect(r) => {
                let at = r.rect;
                r.fill.a() > 60
                    && s.clip_rect.contains(at.center())
                    && (2.0..4.0).contains(&at.height())
                    && at.width() > 30.0
                    && (tools.center().y..tools.bottom() + 6.0).contains(&at.center().y)
            }
            _ => false,
        };
        let bars = h.output().shapes.iter().filter(|s| under(s)).count();
        assert_eq!(bars > 0, there, "{size}: {bars}");
    }
}

/// The times over the timeline, and the band of the work area under them.
#[test]
fn times_on_the_ruler_keep_off_the_band() {
    for letters in [1.0, crate::settings::TEXT_MAX] {
        let mut h = window(LARGE, Lang::En, "effects", None, "");
        h.state_mut().settings.letters.size = letters;
        h.run_steps(6);
        let row = h.get_by_role_and_label(Role::Row, "Changing").rect();
        let mut all = Vec::new();
        for s in &h.output().shapes {
            texts(&s.shape, s.clip_rect, &mut all);
        }
        let time = |t: &TextShape| t.galley.text() == "00:01:00";
        let (_, t) = all.iter().find(|(_, t)| time(t)).expect("a time");
        let low = t.pos.y + t.galley.size().y;
        // The band is four points high, right above the rows.
        assert!(
            low <= row.top() - 5.0,
            "{letters}: {low} over {}",
            row.top()
        );
    }
}

/// A list that is as wide as what is chosen in it pushed the colour next to it out of the
/// panel, and the columns under it went by that width.
#[test]
fn the_character_of_a_text_fits_into_a_narrow_panel() {
    for lang in LANGS {
        for letters in [1.0, crate::settings::TEXT_MAX] {
            let mut h = window(SMALL + vec2(0.0, 500.0), lang, "text", None, "character");
            h.state_mut().settings.letters.size = letters;
            h.run_steps(6);
            let cut = |f: &String| f.starts_with("cut");
            let found: Vec<String> = faults_of(&h).into_iter().filter(cut).collect();
            assert_eq!(found, [""; 0], "{lang:?} {letters}");
            for well in h.query_all_by_role(Role::ColorWell) {
                let r = well.rect();
                assert!(r.right() <= SMALL.x - 4.0, "{lang:?} {letters}: {r}");
            }
        }
    }
}

/// Names of layers, effects and properties that are too long for their column.
#[test]
fn long_names_in_the_timeline_end_with_dots() {
    for letters in [1.0, crate::settings::TEXT_MAX] {
        for show in ["", "effect-controls"] {
            // Higher, so that the properties are in view.
            let mut h = window(SMALL + vec2(0.0, 500.0), Lang::Ru, "effects", None, show);
            h.state_mut().settings.letters.size = letters;
            for kind in ["gaussian_blur", "directional_blur"] {
                let what = crate::effects::What::Effect(kind);
                h.state_mut().apply_effect(what, None);
            }
            expand(&mut h);
            h.run_steps(6);
            let cut = |f: &String| f.starts_with("cut");
            let found: Vec<String> = faults_of(&h).into_iter().filter(cut).collect();
            assert_eq!(found, [""; 0], "{letters} {show}");
        }
    }
    // The pointer over one shows it whole.
    let mut h = window(SMALL, Lang::Ru, "effects", None, "");
    h.state_mut().settings.letters.size = crate::settings::TEXT_MAX;
    h.run_steps(6);
    let name = "Under the lens";
    let row = h.get_by_role_and_label(Role::Row, name).rect();
    assert!(h.query_by_role_and_label(Role::Label, name).is_none());
    h.hover_at(row.center());
    h.run_steps(60);
    assert!(h.query_by_role_and_label(Role::Label, name).is_some());
}

/// Two numbers side by side, as a scale has, with the largest letters in narrow panels.
#[test]
fn numbers_keep_to_their_fields() {
    for (file, show) in [("effects", ""), ("text", "character")] {
        let mut h = window(SMALL + vec2(0.0, 500.0), Lang::Ru, file, None, show);
        h.state_mut().settings.letters.size = crate::settings::TEXT_MAX;
        h.run_steps(6);
        let mut all = Vec::new();
        for s in &h.output().shapes {
            texts(&s.shape, s.clip_rect, &mut all);
        }
        let mut found = 0;
        for field in h.query_all_by_role(Role::Slider) {
            let field = field.rect();
            for (_, t) in &all {
                let r = t.visual_bounding_rect();
                // A field that is scrolled away lies under the texts of another panel.
                let own = (r.left() - field.left() - 4.0).abs() < 3.0;
                if own && field.contains(r.left_center()) {
                    assert!(r.right() <= field.right() + 0.5, "{file}: {r} in {field}");
                    found += 1;
                }
            }
        }
        assert!(found > 5, "{file}: {found} numbers");
    }
}

/// The dots under a number say that it can be dragged: in the Character and Properties panels,
/// in Effect Controls and in the timeline.
#[test]
fn every_number_has_dots_under_it_at_every_scale() {
    let panels = [
        ("text", "character"),
        ("effects", "effect-controls"),
        ("effects", ""),
    ];
    for scale in [1.0, 1.25, 1.5, 2.0] {
        for (file, show) in panels {
            // As large on the screen as it has to be to have the same room.
            let size = vec2(1440.0, 1300.0) * scale;
            let mut h = window(size, Lang::En, file, None, show);
            h.state_mut().settings.scale = scale;
            for _ in 0..4 {
                h.set_size(size / h.ctx.zoom_factor());
                h.run_steps(1);
            }
            assert!((h.ctx.pixels_per_point() - scale).abs() < 1e-3);
            expand(&mut h);
            let name = format!("{file} {show} at {scale}");

            let shapes = &h.output().shapes;
            let mut lines = Vec::new();
            let mut all = Vec::new();
            for s in shapes {
                texts(&s.shape, s.clip_rect, &mut all);
                if let Shape::Mesh(m) = &s.shape {
                    lines.push((m.calc_bounds().intersect(s.clip_rect), m));
                }
            }
            let mut found = 0;
            for field in h.query_all_by_role(Role::Slider) {
                let r = field.rect();
                // Not what a panel has scrolled away.
                let shown = |(clip, t): &&(Rect, &TextShape)| {
                    clip.contains_rect(r) && r.contains(t.visual_bounding_rect().center())
                };
                if !all.iter().any(|t| shown(&t)) {
                    continue;
                }
                let line = lines
                    .iter()
                    .find(|(at, _)| at.is_positive() && r.contains_rect(*at));
                let (at, line) = line.unwrap_or_else(|| panic!("{name}: no dots in {r}"));
                assert!(at.width() > 0.4 * r.width(), "{name}: {at} in {r}");
                for v in &line.vertices {
                    let [x, y] = [v.pos.x, v.pos.y].map(|v| v * scale);
                    let off = (x - x.round()).abs().max((y - y.round()).abs());
                    assert!(off < 1e-2, "{name}: {x} {y}");
                }
                found += 1;
            }
            assert!(found >= 8, "{name}: {found} numbers");
        }
    }
}

/// The search of the Project panel, which is narrow in a small window.
fn search(h: &Window, lang: Lang) -> egui_kittest::Node<'_> {
    let name = crate::i18n::tr_in(lang, "project-search");
    h.get_by_role_and_label(Role::TextInput, name)
}

fn button<'a>(h: &'a Window, lang: Lang, key: &str) -> Option<egui_kittest::Node<'a>> {
    h.query_by_role_and_label(Role::Button, crate::i18n::tr_in(lang, key))
}

#[test]
fn the_search_of_a_narrow_project_panel_has_room() {
    let apart = ["action-new-folder", "action-import"];
    for lang in LANGS {
        for (size, narrow) in [(SMALL, true), (LARGE, false)] {
            let mut h = window(size, lang, "effects", None, "");
            let name = format!("{lang:?} {size}");
            let hint = crate::i18n::tr_in(lang, "project-search");
            let mut all = Vec::new();
            for s in &h.output().shapes {
                texts(&s.shape, s.clip_rect, &mut all);
            }
            let hint = all.iter().find(|(_, t)| t.galley.text() == hint);
            assert!(!hint.expect("the hint").1.galley.elided, "{name}");
            let field = search(&h, lang).rect();
            assert!(field.width() > 60.0, "{name}: {field}");

            // The panel ends where the viewer begins.
            let viewer = crate::i18n::tr_in(lang, "panel-composition");
            let edge = h.get_by_role_and_label(Role::Tab, viewer).rect().left();
            let fits = |r: Rect| r.left() >= field.right() && r.right() <= edge;
            let add = button(&h, lang, "project-add").map(|b| b.rect());
            assert_eq!(add.is_some(), narrow, "{name}");
            for key in apart {
                let r = button(&h, lang, key).map(|b| b.rect());
                assert_eq!(r.is_some(), !narrow, "{name} {key}");
                assert!(r.or(add).is_some_and(fits), "{name} {key}: {r:?} {edge}");
            }

            // While something is looked for, the cross is there, and the field stays as it is.
            h.state_mut().project.search = "a".into();
            h.run_steps(3);
            assert_eq!(search(&h, lang).rect(), field, "{name}");
            let cross = button(&h, lang, "project-search-clear").expect("the cross");
            assert!(fits(cross.rect()), "{name}: {} {edge}", cross.rect());
            assert!(button(&h, lang, "project-add").is_none(), "{name}");
            if narrow {
                assert_eq!(Some(cross.rect()), add, "{name}");
            }
        }
    }
}

#[test]
fn a_narrow_project_panel_is_used_from_the_keyboard() {
    use egui::{Event, Key};
    let (lang, clear) = (Lang::En, "project-search-clear");
    let mut h = window(SMALL, lang, "effects", None, "");
    let press = |h: &mut Window, key: Key| {
        h.key_press(key);
        h.run_steps(3);
    };
    let write = |h: &mut Window, text: &str| {
        h.event(Event::Text(text.into()));
        h.run_steps(3);
    };
    search(&h, lang).click();
    h.run_steps(3);
    write(&mut h, "zzz");
    press(&mut h, Key::Tab);
    assert!(button(&h, lang, clear).expect("the cross").is_focused());
    press(&mut h, Key::Enter);
    assert_eq!(h.state().project.search, "");
    // What is written next goes into the search again. With the mouse it is the same.
    write(&mut h, "yy");
    assert_eq!(h.state().project.search, "yy");
    button(&h, lang, clear).expect("the cross").click();
    h.run_steps(3);
    assert!(search(&h, lang).is_focused());
    assert_eq!(h.state().project.search, "");

    press(&mut h, Key::Tab);
    assert!(button(&h, lang, "project-add").expect("+").is_focused());
    let entries = |h: &Window| {
        let named = |n: &&str| h.query_by_role_and_label(Role::MenuItem, n).is_some();
        ["New Folder", "Import…", "Import Folder…"]
            .iter()
            .filter(|n| named(n))
            .count()
    };
    assert_eq!(entries(&h), 0);
    press(&mut h, Key::Enter);
    assert_eq!(entries(&h), 3);
    press(&mut h, Key::Escape);
    assert_eq!(entries(&h), 0, "Escape closes it");

    h.state_mut().project.selected.clear();
    let items = |h: &Window| {
        let s = h.state().session.as_ref().expect("open");
        s.doc.project().items.len()
    };
    let before = items(&h);
    button(&h, lang, "project-add").expect("+").focus();
    h.run_steps(3);
    press(&mut h, Key::Enter);
    press(&mut h, Key::ArrowDown);
    press(&mut h, Key::Enter);
    assert_eq!(items(&h), before + 1, "the first entry makes a folder");
    assert_eq!(entries(&h), 0);
}

/// The most the status bar can have to say at once, in the smallest window.
#[test]
fn texts_in_the_status_bar_keep_apart() {
    use crate::updates::State;
    let new = r#"[{"tag_name":"v70.10.0","body":"New."}]"#;
    for lang in LANGS {
        let why = "/films/a folder with a long name/effects.mish.journal";
        let said = [("why", why.into())];
        let said = crate::i18n::trf_in(lang, "status-journal-failed", &said);
        for card in [
            "Apple M5 · Metal · IntegratedGpu",
            "!llvmpipe (LLVM 19.1) · Vulkan · Cpu",
        ] {
            for update in [false, true] {
                let mut h = window(SMALL, lang, "effects", None, "");
                let a = h.state_mut();
                a.adapter = card.into();
                a.media_problem = Some("it is not there".into());
                a.notice = Some(said.clone());
                if update {
                    let url = crate::updates::tests::server("200 OK", new);
                    a.updates.use_server(url);
                    a.updates.check();
                    let begun = std::time::Instant::now();
                    while *h.state().updates.state() == State::Checking {
                        assert!(begun.elapsed().as_secs() < 20, "no answer");
                        std::thread::sleep(std::time::Duration::from_millis(5));
                        h.step();
                    }
                    assert!(h.state().updates.newer().is_some());
                }
                h.run_steps(3);
                let name = format!("{lang:?} {card} {update}");
                assert_eq!(faults_of(&h), [""; 0], "{name}");
                // Each has room to say what it is about, and is whole for screen readers.
                let media = crate::i18n::tr_in(lang, "status-no-media");
                for text in [media, &said] {
                    let r = h.get_by_role_and_label(Role::Label, text).rect();
                    assert!(r.width() > 80.0, "{name}: {text} at {r}");
                }
            }
        }
    }
}

#[test]
fn the_dividers_between_panels_have_a_name() {
    for lang in LANGS {
        let h = window(LARGE, lang, "effects", None, "");
        let name = crate::i18n::tr_in(lang, "panel-divider");
        let all = h.query_all_by_role(Role::Splitter).count();
        let named = h.query_all_by_role_and_label(Role::Splitter, name).count();
        assert!(all > 3 && named == all, "{lang:?}: {named} of {all}");
    }
}

/// Takes pictures of windows to look at, into the folder `MISH_LOOK`.
struct Camera {
    dir: std::path::PathBuf,
    lang: Lang,
    /// How large everything is drawn, and the letters alone.
    scale: f32,
    letters: f32,
}

impl Camera {
    /// `MISH_LOOK_LANG` says the language, `MISH_LOOK_SCALE` and `MISH_LOOK_LETTERS` the sizes
    /// in percent.
    fn new() -> Camera {
        let percent = |name: &str| {
            let given = std::env::var(name).map_or(100.0, |v| v.parse().expect("a number"));
            given / 100.0
        };
        let lang = std::env::var("MISH_LOOK_LANG").expect("a language");
        Camera {
            dir: std::env::var_os("MISH_LOOK").expect("a folder").into(),
            lang: Lang::from_key(&lang).expect("a language"),
            scale: percent("MISH_LOOK_SCALE"),
            letters: percent("MISH_LOOK_LETTERS"),
        }
    }

    /// A picture, and what is wrong with the texts in it.
    fn take(&self, h: &mut Window, name: &str) {
        let only = self.lang.key();
        enlarge(h, self.scale, self.letters);
        for f in faults_of(h) {
            println!("{only} {name}: {f}");
        }
        let mut all = Vec::new();
        for s in in_front(h) {
            texts(&s.shape, s.clip_rect, &mut all);
        }
        for (_, t) in all.iter().filter(|(_, t)| t.galley.elided) {
            println!("{only} {name}: dots {:?}", t.galley.text());
        }
        let img = h.render().expect("a picture");
        let file = self.dir.join(format!("{only}-{name}.png"));
        img.save(file).expect("written");
    }
}

/// Where expressions are seen and written.
#[derive(Clone, Copy, Debug)]
enum Scene {
    /// One of three lines, with what it gives.
    Written,
    /// The values in the panel of properties and in the timeline.
    Values,
    /// One that is being written, with a mistake in its second line.
    Mistake,
    /// Names to choose from while typing: those of members, and those of layers.
    Names,
    Layers,
    /// The menu of what can be written.
    Insert,
    /// A layer with a long name, whose expression does not work.
    Broken,
    /// The effects that hold values for expressions.
    Controls,
    /// No property.
    Nothing,
}

const LONG: &str = "Opening titles, second version with the longer music";

impl Scene {
    const ALL: [Scene; 9] = [
        Scene::Written,
        Scene::Values,
        Scene::Mistake,
        Scene::Names,
        Scene::Layers,
        Scene::Insert,
        Scene::Broken,
        Scene::Controls,
        Scene::Nothing,
    ];

    /// `large` is how large everything is drawn, and the letters alone.
    fn window(self, size: Vec2, lang: Lang, look: Option<Theme>, large: [f32; 2]) -> Window {
        let show = match self {
            Scene::Values | Scene::Broken => "",
            Scene::Controls => "effect-controls",
            _ => "expression",
        };
        // There is room for the transform where the values are.
        let more = if show.is_empty() { 400.0 } else { 0.0 };
        let size = size + vec2(0.0, more);
        let mut h = window(size, lang, "expressions", look, show);
        // First, as a person has it: a menu that is open keeps the size it has.
        enlarge(&mut h, large[0], large[1]);
        let comp = h.state().active_comp.expect("a composition");
        let layer = |h: &Window, name: &str| {
            let c = project(h).comp(comp).expect("the composition");
            let own = c.layers.iter().find(|(_, l)| l.name == name);
            LayerRef {
                comp,
                layer: *own.expect("the layer").0,
            }
        };
        let label = layer(&h, "Label");
        let position = Place::new(label, &["transform", "position"].map(str::to_owned));
        let write = |h: &mut Window, text: &str| {
            let p = project(h).clone();
            let editor = &mut h.state_mut().expressions.editor;
            editor.open(position.clone(), &p, true);
            h.run_steps(2);
            h.key_press_modifiers(egui::Modifiers::COMMAND, egui::Key::A);
            h.event(egui::Event::Text(text.to_owned()));
        };
        match self {
            Scene::Written => {}
            Scene::Values => {
                // It has no text, whose settings would stand above the values.
                let card = layer(&h, "Loose card").layer;
                let st = h.state_mut().timelines.entry(comp).or_default();
                st.selected = [card].into();
                h.run_steps(2);
                unfold(&mut h);
            }
            Scene::Mistake => write(
                &mut h,
                "card = thisComp.layer('Loose card');\ncard.position + lost.value",
            ),
            Scene::Names | Scene::Layers => {
                let to = layer(&h, "Follower 1");
                let name = LONG.to_owned();
                run(&mut h, Command::RenameLayer { at: to, name });
                let begun = match self {
                    Scene::Names => "wiggle(2, 30) + thisComp.",
                    _ => "wiggle(2, 30) + thisComp.layer(\"",
                };
                write(&mut h, begun);
            }
            Scene::Insert => {
                h.run_steps(4);
                h.get_by_label(crate::i18n::tr_in(lang, "expression-insert"))
                    .click();
            }
            Scene::Broken => {
                let name = LONG.to_owned();
                run(&mut h, Command::RenameLayer { at: label, name });
                let expression = Some(Expression::new("lost.value"));
                let Place { at, path } = position.clone();
                let set = Command::SetExpression {
                    at,
                    path,
                    expression,
                };
                run(&mut h, set);
                unfold(&mut h);
            }
            Scene::Controls => {
                let all = mish_effects::ALL.iter().map(|e| e.id);
                for kind in all.filter(|k| k.ends_with("_control")) {
                    let what = crate::effects::What::Effect(kind);
                    h.state_mut().apply_effect(what, None);
                }
            }
            Scene::Nothing => {
                h.state_mut().expressions.editor = Default::default();
            }
        }
        // Until the values have come.
        h.run_steps(3);
        let start = std::time::Instant::now();
        while h.state().expressions.watch.busy() {
            assert!(start.elapsed() < std::time::Duration::from_secs(20));
            std::thread::sleep(std::time::Duration::from_millis(5));
            h.step();
        }
        h.run_steps(2);
        h
    }
}

/// Show the properties of the selected layer at the top of the timeline.
fn unfold(h: &mut Window) {
    expand(h);
    let comp = h.state().active_comp.expect("a composition");
    let above = {
        let c = project(h).comp(comp).expect("the composition");
        let chosen = &h.state().timelines[&comp].selected;
        c.order.iter().take_while(|l| !chosen.contains(l)).count()
    };
    let st = h.state_mut().timelines.entry(comp).or_default();
    st.scroll = above as f32 * 24.0;
    h.run_steps(2);
}

fn project(h: &Window) -> &mish_core::Project {
    h.state().session.as_ref().expect("open").doc.project()
}

fn run(h: &mut Window, c: Command) {
    let s = h.state_mut().session.as_mut().expect("open");
    assert!(s.apply_in(c, None));
    h.run_steps(2);
}

/// Draw everything as large as this, and the letters alone, in a window that stays as large
/// on the screen.
fn enlarge(h: &mut Window, scale: f32, letters: f32) {
    let size = h.ctx.content_rect().size() * h.ctx.zoom_factor();
    let set = &mut h.state_mut().settings;
    (set.scale, set.letters.size) = (scale, letters);
    for _ in 0..12 {
        std::thread::sleep(std::time::Duration::from_millis(12));
        h.set_size(size / h.ctx.zoom_factor());
        h.step();
    }
}

/// The rooms and shades that everything is looked at in.
const ROOMS: [(Vec2, &str); 2] = [(LARGE, "large"), (SMALL, "small")];
const SHADES: [(Theme, &str); 2] = [(Theme::Graphite, "dark"), (Theme::Light, "light")];

/// Windows in which the panels are narrow: the smallest one, and a usual one with everything
/// larger; how large everything is drawn, and the letters alone.
const NARROW: [(Vec2, [f32; 2]); 3] = [
    (SMALL, [1.0, 1.0]),
    (SMALL, [1.0, 1.3]),
    (LARGE, [1.5, 1.3]),
];

/// The text, the buttons and what is wrong stay in the panel, and the reason is all there.
#[test]
fn a_mistake_can_be_read_in_a_narrow_panel() {
    for lang in LANGS.into_iter().chain([Lang::Ar]) {
        for (size, large) in NARROW {
            let h = Scene::Mistake.window(size, lang, None, large);
            let what = format!("{lang:?} {size} {large:?}");
            let faults = faults_of(&h);
            assert!(faults.is_empty(), "{what}: {faults:#?}");
            let mut all = Vec::new();
            for s in in_front(&h) {
                texts(&s.shape, s.clip_rect, &mut all);
            }
            let reason = all
                .iter()
                .map(|(_, t)| t)
                .find(|t| t.galley.text().contains("ReferenceError"));
            let reason = reason.expect("the reason");
            let rows: Vec<String> = reason.galley.rows.iter().map(|r| r.text()).collect();
            assert!(!reason.galley.elided, "{what}: {rows:?}");
            let screen = h.ctx.content_rect();
            for key in ["expression-apply", "button-cancel"] {
                let button = button(&h, lang, key).expect("the button").rect();
                assert!(screen.contains_rect(button), "{what}: {key} at {button}");
            }
            // It looks like the sign that gives a draft up, but takes the expression away.
            let remove = button(&h, lang, "expression-remove");
            assert!(remove.is_none(), "{what}");
        }
    }
}

/// The mark of a layer with a broken expression stands behind its name, not on it.
#[test]
fn a_broken_expression_does_not_hide_the_name_of_its_layer() {
    for (size, large) in NARROW {
        let h = Scene::Broken.window(size, Lang::En, None, large);
        let mark = "1 expression does not work";
        let mark = h.get_by_role_and_label(Role::Button, mark).rect();
        let mut all = Vec::new();
        for s in in_front(&h) {
            texts(&s.shape, s.clip_rect, &mut all);
        }
        let names = all.iter().filter(|(_, t)| t.galley.text() == LONG);
        let names = names.map(|(clip, t)| t.visual_bounding_rect().intersect(*clip));
        // The panel of properties has it too.
        let own: Vec<Rect> = names.filter(|r| off(*r, mark) < 6.0).collect();
        assert_eq!(own.len(), 1, "{size} {large:?}");
        let ends = own[0].right();
        assert!(ends < mark.left(), "{size} {large:?}: {ends}, {mark}");
    }
}

/// The names to choose from while typing: a long one ends with dots, and the others can be got
/// at with the wheel, the bar and the keys.
#[test]
fn all_names_to_choose_from_can_be_seen() {
    // The list, and which of the names are in view.
    let list = |h: &Window| {
        let area = egui::Id::unique("expression-list");
        let area = h.ctx.memory(|m| m.area_rect(area)).expect("the list");
        let all = h.query_all_by_role(Role::ListBoxOption);
        let seen = all.filter(|n| area.contains(n.rect().center()));
        let seen = seen.map(|n| n.accesskit_node().label().expect("a name"));
        (area, seen.collect::<Vec<String>>())
    };
    for (size, large) in NARROW {
        let what = format!("{size} {large:?}");
        let mut h = Scene::Layers.window(size, Lang::En, None, large);
        let cut = |f: &String| f.starts_with("cut") && f.contains(LONG);
        assert!(!faults_of(&h).iter().any(cut), "{what}");
        let (area, first) = list(&h);
        assert_eq!((first.len(), first[1].as_str()), (8, LONG), "{what}");

        // The wheel.
        h.hover_at(area.center());
        h.step();
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -2000.0),
            source: egui::MouseWheelSource::Wheel,
            phase: egui::TouchPhase::Move,
            modifiers: egui::Modifiers::NONE,
        });
        h.run_steps(40);
        let last = "Bar 10".to_owned();
        assert!(list(&h).1.contains(&last), "{what}: {:?}", list(&h).1);

        // The bar, back to the top; a click on it closes nothing.
        let bar = egui::pos2(area.right() - 6.0, area.bottom() - 30.0);
        h.hover_at(bar);
        h.step();
        h.drag_at(bar);
        h.step();
        h.drop_at(bar);
        h.run_steps(3);
        h.drag_at(bar);
        h.step();
        let top = egui::pos2(bar.x, area.top() - 100.0);
        h.hover_at(top);
        h.run_steps(3);
        h.drop_at(top);
        h.run_steps(3);
        assert_eq!(list(&h).1, first, "{what}");

        // The keys: up from the first one is the last.
        h.key_press(egui::Key::ArrowUp);
        h.run_steps(40);
        assert!(list(&h).1.contains(&last), "{what}: {:?}", list(&h).1);
        h.key_press(egui::Key::Enter);
        h.run_steps(3);
        let text = h.state().expressions.editor.text().to_owned();
        assert!(text.contains("layer(\"Bar 10"), "{what}: {text}");
    }
}

/// In a narrow panel the button of the expression left nothing of the names but their dots.
#[test]
fn names_of_properties_can_be_read_in_a_narrow_panel() {
    let names = [
        (Scene::Values, ["prop-position", "prop-rotation"]),
        (
            Scene::Controls,
            // Not the check box: in German it is longer than the panel.
            ["effect-angle_control-angle", "effect-color_control-color"],
        ),
    ];
    for lang in [Lang::De, Lang::Ru] {
        for (size, large) in NARROW {
            for (scene, keys) in names {
                let h = scene.window(size, lang, None, large);
                let what = format!("{lang:?} {size} {large:?} {scene:?}");
                let mut all = Vec::new();
                for s in in_front(&h) {
                    texts(&s.shape, s.clip_rect, &mut all);
                }
                // The panels on the right.
                let left = h.ctx.content_rect().right() - 210.0;
                for key in keys {
                    let name = crate::i18n::tr_in(lang, key);
                    let mut own = all.iter().map(|(_, t)| t);
                    let own = own.find(|t| t.pos.x > left && t.galley.text() == name);
                    let own = own.unwrap_or_else(|| panic!("{what}: no {name}"));
                    assert!(!own.galley.elided, "{what}: {name}");
                }
            }
        }
    }
}

/// What is broken into lines for a narrow panel is read from the first line to the last, also in
/// a language that goes from right to left. Such a text is drawn with its words turned around.
#[test]
fn lines_from_right_to_left_are_in_their_order() {
    let lang = Lang::Ar;
    for (size, large) in NARROW {
        let lines = |scene: Scene, part: &str| {
            let h = scene.window(size, lang, None, large);
            let mut all = Vec::new();
            for s in in_front(&h) {
                texts(&s.shape, s.clip_rect, &mut all);
            }
            let mut all = all.iter().map(|(_, t)| &t.galley);
            let text = all.find(|g| g.text().contains(part)).expect("the text");
            let lines: Vec<String> = text.text().lines().map(str::to_owned).collect();
            assert!(lines.len() > 1, "{size} {large:?}: {lines:?}");
            // egui would have begun with the last words.
            assert_eq!(text.rows.len(), lines.len(), "{size} {large:?}: {lines:?}");
            lines
        };
        // The hint of an empty panel, word by word.
        let hint = crate::i18n::tr_in(lang, "expression-none-hint");
        let read = |line: &str| line.split(' ').rev().map(str::to_owned).collect::<Vec<_>>();
        let word = hint.split(' ').next().expect("the last word");
        let shown: Vec<String> = lines(Scene::Nothing, word)
            .iter()
            .flat_map(|l| read(l))
            .collect();
        assert_eq!(shown, read(hint), "{size} {large:?}");
        // A mistake: first where it is, then what it is.
        let reason = lines(Scene::Mistake, "ReferenceError");
        let at = |part: &str| reason.iter().position(|l| l.contains(part));
        let order = ["17", "ReferenceError:", "defined"].map(|p| at(p).expect("a part"));
        assert_eq!(order[0], 0, "{size} {large:?}: {reason:?}");
        assert!(order.is_sorted(), "{size} {large:?}: {reason:?}");
    }
}

#[test]
#[ignore = "writes pictures to look at, into the folder MISH_LOOK"]
fn pictures_of_expressions() {
    let camera = Camera::new();
    // All of them, or those that are named.
    let only = std::env::var("MISH_LOOK_SCENE").unwrap_or_default();
    let asked = |s: &Scene| only.is_empty() || only.contains(&format!("{s:?}"));
    for (size, room) in ROOMS {
        for (theme, shade) in SHADES {
            for scene in Scene::ALL.into_iter().filter(asked) {
                let large = [camera.scale, camera.letters];
                let mut h = scene.window(size, camera.lang, Some(theme), large);
                camera.take(&mut h, &format!("{room}-{shade}-expression-{scene:?}"));
            }
        }
    }
}

#[test]
#[ignore = "writes pictures to look at, into the folder MISH_LOOK"]
fn pictures_of_windows_and_dialogs() {
    let camera = Camera::new();
    let lang = camera.lang;
    let save = |h: &mut Window, name: &str| camera.take(h, name);
    let dark = Some(Theme::Graphite);
    for (size, room) in ROOMS {
        for (theme, shade) in SHADES.map(|(t, name)| (Some(t), name)) {
            for file in ["effects", "text", "shapes"] {
                let mut h = window(size, lang, file, theme, "");
                save(&mut h, &format!("{room}-{shade}-{file}"));
            }
            // Whatever values are changed with, also in the timeline, in a higher window.
            let tall = size + vec2(0.0, 400.0);
            for show in ["", "effect-controls"] {
                let mut h = window(tall, lang, "effects", theme, show);
                // In the first one there is room for the transform in the timeline.
                let kinds = ["gaussian_blur", "levels", "curves", "lut"];
                for kind in kinds.into_iter().filter(|_| !show.is_empty()) {
                    let what = crate::effects::What::Effect(kind);
                    h.state_mut().apply_effect(what, None);
                }
                expand(&mut h);
                save(&mut h, &format!("{room}-{shade}-values-{show}"));
            }
        }
        for show in super::SHOWABLE {
            let mut h = window(size, lang, "effects", dark, show);
            save(&mut h, &format!("{room}-show-{show}"));
        }
        let mut h = window(size, lang, "effects", dark, "");
        for page in Page::ALL {
            h.state_mut().dialog = Dialog::Settings(State::at(page));
            save(&mut h, &format!("{room}-page-{page:?}"));
        }
        let form = crate::precompose::Form::new("Main 1".into(), true);
        h.state_mut().dialog = Dialog::Precompose(form);
        save(&mut h, &format!("{room}-precompose"));
        h.state_mut().dialog = Dialog::Stretch(crate::stretch::Form::new(100.0, 10.0));
        save(&mut h, &format!("{room}-stretch"));
        h.state_mut().dialog = versions();
        save(&mut h, &format!("{room}-versions"));
        h.state_mut().dialog = Dialog::None;
        let a = h.state_mut();
        a.queue = queue(a.active_comp.expect("a composition"));
        let tab = a.dock.find_tab(&Panel::RenderQueue).expect("the panel");
        a.dock.set_active_tab(tab).expect("the tab opens");
        save(&mut h, &format!("{room}-queue"));
    }
}

#[test]
#[ignore = "writes pictures to look at, into the folder MISH_LOOK"]
fn pictures_of_themes() {
    let camera = Camera::new();
    for t in Theme::FESTIVE.into_iter().chain(Theme::LOUD) {
        let mut h = window(LARGE, camera.lang, "text", Some(t), "");
        camera.take(&mut h, &format!("theme-{}", t.key()));
        // A window over it, with its edge and its shadow.
        h.state_mut().dialog =
            Dialog::Precompose(crate::precompose::Form::new("Main 1".into(), true));
        camera.take(&mut h, &format!("theme-{}-dialog", t.key()));
    }
    let mut h = window(
        vec2(900.0, 1250.0),
        camera.lang,
        "text",
        Some(Theme::Graphite),
        "",
    );
    h.state_mut().dialog = Dialog::Settings(State::at(Page::Look));
    h.run_steps(8);
    h.get_by_label(Theme::Acid.name()).scroll_to_me();
    h.run_steps(20);
    camera.take(&mut h, "themes");
}
