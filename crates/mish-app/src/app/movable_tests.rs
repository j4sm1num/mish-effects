// SPDX-License-Identifier: GPL-3.0-only
//! Windows over the program moved by their title.

use super::layout_tests::{LARGE, Window, dialogs, project, window};
use crate::dialogs::{After, Dialog, SequencesForm};
use crate::i18n::Lang;
use crate::settings_window::{Page, State};
use egui::accesskit::Role;
use egui::{CursorIcon, Event, Id, Key, Modifiers, PointerButton, Pos2, Rect, Vec2, pos2, vec2};
use egui_kittest::kittest::Queryable as _;
use mish_core::project::{Footage, ProjectSettings};
use mish_core::{Command, FrameRate};

fn open(h: &mut Window, d: Dialog) {
    h.state_mut().dialog = d;
    h.run_steps(8);
}

fn place(h: &Window, id: &str) -> Rect {
    let r = h.ctx.memory(|m| m.area_rect(Id::unique(id)));
    r.expect("the window")
}

fn press(h: &mut Window, pos: Pos2, pressed: bool) {
    h.event(Event::PointerMoved(pos));
    h.event(Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Modifiers::NONE,
    });
    h.run_steps(1);
}

/// Take what is at `from` and go to `to` with it.
fn take(h: &mut Window, from: Pos2, to: Pos2) {
    press(h, from, true);
    for t in [0.2, 0.6, 1.0] {
        h.event(Event::PointerMoved(from + (to - from) * t));
        h.run_steps(1);
    }
}

fn drag(h: &mut Window, from: Pos2, to: Pos2) {
    take(h, from, to);
    press(h, to, false);
    // Longer than a double click.
    h.run_steps(30);
}

fn click(h: &mut Window, at: Pos2) {
    press(h, at, true);
    press(h, at, false);
    h.run_steps(30);
}

fn double_click(h: &mut Window, at: Pos2) {
    // A frame takes a quarter of a second here.
    let slow = |o: &mut egui::Options| o.input_options.max_double_click_delay = 2.0;
    h.ctx.options_mut(slow);
    for pressed in [true, false, true, false] {
        press(h, at, pressed);
    }
    h.run_steps(30);
}

#[track_caller]
fn near(a: Pos2, b: Pos2, what: &str) {
    assert!((a - b).length() < 1.5, "{what}: at {a}, not {b}");
}

/// Everything that opens over the program, with the name of its window.
fn everything(h: &mut Window) -> Vec<(&'static str, Dialog)> {
    let id = project(h).peek_id();
    let add = Command::AddFootage {
        id,
        name: "clip.mov".into(),
        parent: None,
        footage: Footage::file("/nowhere/clip.mov"),
    };
    let s = h.state_mut().session.as_mut().expect("a project");
    assert!(s.apply_in(add, None));
    let footage = crate::footage::Form::new(project(h), &[id], id, Vec::new());
    let settings = crate::project_settings::Form::new(&ProjectSettings::default());
    let left = mish_interop::svg::LeftOut {
        what: mish_interop::svg::What::Font,
        times: 2,
        at: "hello".into(),
    };
    let clip = {
        let c = h.state().active_comp.and_then(|c| project(h).comp(c));
        let l = c.and_then(|c| c.layers.values().find(|l| !l.effects.is_empty()));
        let l = l.expect("a layer with effects");
        let one = mish_anim::drawing::Item::Effect(l.effects[0].id);
        mish_anim::drawing::copy(l, &[one].into())
    };
    let sequences = SequencesForm {
        plan: crate::files::Plan::default(),
        rate: FrameRate::FPS_25,
    };
    let deletion = crate::project_panel::Deletion {
        commands: Vec::new(),
        items: 2,
        layers: 3,
    };
    let preset = crate::dialogs::PresetForm {
        name: "Glow".into(),
        clip,
    };
    let more = [
        Dialog::Update,
        Dialog::InUse("/films/titles.mish".into()),
        Dialog::Sequences(sequences),
        Dialog::DeleteItems(deletion),
        Dialog::Missed(crate::drawings::Missed(vec![(
            "logo.svg".into(),
            vec![left],
        )])),
        Dialog::Lost(crate::drawings::Lost {
            name: "logo.json".into(),
            list: vec![(mish_interop::lottie::save::Lost::Sound, 2, "Voice".into())],
        }),
        Dialog::Footage(Box::new(footage.expect("footage"))),
        Dialog::Project(settings),
        Dialog::Workspace("Mine".into()),
        Dialog::Preset(preset),
    ];
    let all = dialogs().into_iter().chain(more);
    all.map(|d| {
        let id = match &d {
            Dialog::None => unreachable!("nothing is open"),
            Dialog::Palette(_) => "palette",
            Dialog::Settings(_) => "settings",
            Dialog::Shortcuts(_) => "shortcuts",
            Dialog::Welcome => "welcome",
            Dialog::Unsaved(_) => "unsaved",
            Dialog::InUse(_) => "in-use",
            Dialog::Versions(_) => "versions",
            Dialog::Comp(_) => "comp_settings",
            Dialog::Project(_) => "project_settings",
            Dialog::Update => "update",
            Dialog::Workspace(_) | Dialog::Preset(_) => "workspace",
            Dialog::Precompose(_) => "precompose",
            Dialog::Stretch(_) => "stretch",
            Dialog::Sequences(_) => "sequences",
            Dialog::Footage(_) => "footage_settings",
            Dialog::DeleteItems(_) => "delete-items",
            Dialog::Missed(_) => "drawing-missed",
            Dialog::Lost(_) => "lottie-lost",
        };
        (id, d)
    })
    .collect()
}

/// By its letters, by the edge over them and by the row beside them; opened again it is where
/// it was left, and a double click brings it back.
#[test]
fn every_window_is_moved_by_its_title() {
    let mut h = window(LARGE, Lang::En, "effects", None, "");
    for (id, dialog) in everything(&mut h) {
        // It has nothing to be held by.
        if id == "palette" {
            continue;
        }
        let what = format!("{dialog:?}");
        let what = &what[..what.len().min(40)];
        open(&mut h, dialog);
        let usual = place(&h, id);
        let holds = [
            vec2(30.0, 27.0),
            vec2(40.0, 4.0),
            vec2(usual.width() * 0.5, 12.0),
        ];
        let mut at = usual.min;
        for (hold, by) in
            holds
                .into_iter()
                .zip([vec2(-120.0, -40.0), vec2(210.0, 90.0), vec2(-60.0, -70.0)])
        {
            let from = at + hold;
            h.hover_at(from);
            h.run_steps(2);
            let cursor = h.output().platform_output.cursor_icon;
            assert_eq!(cursor, CursorIcon::Grab, "{what}");
            drag(&mut h, from, from + by);
            at += by;
            near(place(&h, id).min, at, what);
            assert!(h.state().dialog.is_open(), "{what}");
        }
        // What is in it goes along, and is as large as it was.
        assert!(
            (place(&h, id).size() - usual.size()).length() < 1.0,
            "{what}"
        );

        let dialog = std::mem::take(&mut h.state_mut().dialog);
        h.run_steps(4);
        open(&mut h, dialog);
        near(place(&h, id).min, at, &format!("{what} again"));
        double_click(&mut h, at + holds[1]);
        near(place(&h, id).min, usual.min, &format!("{what} back"));
        open(&mut h, Dialog::None);
    }
}

/// The line under the name of the program lies beside its mark: it is not a text to be marked.
#[test]
fn the_welcome_is_moved_by_all_of_its_head() {
    let mut h = window(LARGE, Lang::En, "effects", None, "");
    open(&mut h, Dialog::Welcome);
    let before = place(&h, "welcome").min;
    let line = crate::i18n::tr_in(Lang::En, "welcome-subtitle");
    let from = h.get_by_label(line).rect().center();
    let by = vec2(90.0, -40.0);
    drag(&mut h, from, from + by);
    near(place(&h, "welcome").min, before + by, "by the line");
}

/// What is set with the pointer is set, and the window stays where it is.
#[test]
fn a_drag_in_a_window_does_not_move_it() {
    let mut h = window(LARGE, Lang::En, "effects", None, "");
    let by = vec2(70.0, 30.0);
    let stays = |h: &mut Window, id: &str, from: Pos2, what: &str| {
        let before = place(h, id);
        drag(h, from, from + by);
        assert_eq!(place(h, id).min, before.min, "{what}");
        assert!(h.state().dialog.is_open(), "{what}");
    };

    open(&mut h, Dialog::Settings(State::at(Page::Size)));
    // A page of the list, and the ground below the pages.
    let page = h.get_by_role_and_label(Role::Tab, "Projects").rect();
    stays(&mut h, "settings", page.center(), "a page");
    let below = page.center_bottom() + vec2(0.0, 90.0);
    stays(&mut h, "settings", below, "the ground");
    open(&mut h, Dialog::Settings(State::at(Page::Size)));
    let (before, scale) = (place(&h, "settings"), h.state().settings.scale);
    let slider = h.get_by_role_and_label(Role::Slider, "Interface scale");
    let at = slider.rect().left_center() + vec2(40.0, 0.0);
    take(&mut h, at, at + by);
    assert_eq!(place(&h, "settings").min, before.min, "a slider");
    press(&mut h, at + by, false);
    h.run_steps(4);
    // Only now is everything drawn in another size.
    assert_ne!(h.state().settings.scale, scale);
    h.state_mut().settings.scale = scale;
    h.run_steps(4);

    open(
        &mut h,
        Dialog::Stretch(crate::stretch::Form::new(100.0, 10.0)),
    );
    let field = h.get_by_role_and_label(Role::Slider, "Stretch factor");
    let at = field.rect().center();
    stays(&mut h, "stretch", at, "a number");
    let Dialog::Stretch(f) = &h.state().dialog else {
        panic!("closed")
    };
    assert!(f.percent > 100.0, "{}", f.percent);

    let form = crate::dialogs::CompForm::new("A long name to be marked".into());
    open(&mut h, Dialog::Comp(Box::new(form)));
    let field = h.get_by_role_and_label(Role::TextInput, "Name");
    let at = field.rect().left_center() + vec2(8.0, 0.0);
    stays(&mut h, "comp_settings", at, "a text");
    let marked = egui::text_edit::TextEditState::load(
        &h.ctx,
        h.ctx.memory(|m| m.focused()).expect("the field"),
    );
    let marked = marked.and_then(|s| s.cursor.char_range()).expect("a range");
    assert!(!marked.is_empty(), "nothing is marked");

    open(&mut h, Dialog::Shortcuts(Default::default()));
    let at = place(&h, "shortcuts").center();
    stays(&mut h, "shortcuts", at, "a list");
}

/// The controls in the row of the title are pressed as before.
#[test]
fn buttons_in_the_title_work() {
    let mut h = window(LARGE, Lang::En, "effects", None, "");
    let a = crate::actions::Action::Play;
    h.state_mut().keymap.set(a, Vec::new());
    open(&mut h, Dialog::Shortcuts(Default::default()));
    let row = place(&h, "shortcuts").min + vec2(200.0, 20.0);
    drag(&mut h, row, row + vec2(-90.0, 50.0));
    let reset = h.get_by_role_and_label(Role::Button, "Reset all").rect();
    click(&mut h, reset.center());
    assert_eq!(h.state().keymap.chords(a), a.defaults());

    open(&mut h, Dialog::Settings(State::at(Page::General)));
    let row = place(&h, "settings").min + vec2(300.0, 10.0);
    drag(&mut h, row, row + vec2(50.0, -60.0));
    let id = place(&h, "settings");
    let all = h.query_all_by_role_and_label(Role::Button, "Close");
    let close = all.map(|n| n.rect()).find(|r| id.contains_rect(*r));
    let close = close.expect("the way out").center();
    click(&mut h, close);
    assert!(!h.state().dialog.is_open());
}

/// The part of the title that can be taken, as it is on the screen.
fn title(h: &Window, id: &str) -> Rect {
    let r = place(h, id);
    let row = Rect::from_min_size(r.min, vec2(r.width(), 35.0));
    row.intersect(h.ctx.content_rect())
}

/// However far it is pulled, and however small the program gets, there is enough of the title
/// left to take it again; in more room it goes back to where it was put.
#[test]
fn a_window_is_never_lost() {
    let mut h = window(LARGE, Lang::En, "effects", None, "");
    let whole = |h: &Window, what: &str| {
        let (t, r) = (title(h, "unsaved"), place(h, "unsaved"));
        assert!(t.height() > 34.0, "{what}: {t}");
        assert!(t.width() > r.width() / 2.0 - 1.0, "{what}: {t} of {r}");
    };
    let corners = [
        pos2(-500.0, -500.0),
        pos2(3000.0, -500.0),
        pos2(-500.0, 3000.0),
        pos2(3000.0, 3000.0),
    ];
    for corner in corners {
        open(&mut h, Dialog::Unsaved(After::Quit));
        // Where there is a part of the title at every corner.
        let from = title(&h, "unsaved").center_top() + vec2(0.0, 8.0);
        drag(&mut h, from, corner);
        // That was beside the window, and no click.
        assert!(h.state().dialog.is_open(), "{corner}");
        whole(&h, &format!("{corner}"));
    }
    let far = place(&h, "unsaved").min;

    h.set_size(vec2(820.0, 520.0));
    h.run_steps(6);
    whole(&h, "a small program");
    assert!(place(&h, "unsaved").min.x < far.x - 300.0);
    // It can be taken there, and that is its place from now on.
    let from = title(&h, "unsaved").center();
    drag(&mut h, from, from - vec2(100.0, 80.0));
    let here = place(&h, "unsaved").min;
    h.set_size(LARGE);
    h.run_steps(6);
    near(place(&h, "unsaved").min, here, "in more room");

    let from = title(&h, "unsaved").center();
    drag(&mut h, from, LARGE.to_pos2());
    let far = place(&h, "unsaved").min;
    for scale in [1.5, 1.0] {
        h.state_mut().settings.scale = scale;
        for _ in 0..6 {
            h.set_size(LARGE / h.ctx.zoom_factor());
            h.run_steps(1);
        }
        assert!((h.ctx.zoom_factor() - scale).abs() < 1e-3);
        whole(&h, &format!("{scale}"));
    }
    near(place(&h, "unsaved").min, far, "at the usual scale");
}

/// Esc and a click beside it close a window wherever it is, also over its usual place, and
/// the end of a drag does not.
#[test]
fn a_moved_window_is_closed_as_before() {
    let mut h = window(LARGE, Lang::En, "effects", None, "");
    let middle = (LARGE / 2.0).to_pos2();
    let away = |h: &mut Window| {
        open(h, Dialog::Unsaved(After::Quit));
        let from = place(h, "unsaved").min + vec2(200.0, 10.0);
        drag(h, from, pos2(230.0, 20.0));
        assert!(!place(h, "unsaved").contains(middle));
    };
    away(&mut h);
    // Let go outside: the window cannot follow so far down.
    let from = place(&h, "unsaved").min + vec2(200.0, 10.0);
    drag(&mut h, from, pos2(230.0, LARGE.y - 1.0));
    assert!(h.state().dialog.is_open());
    click(&mut h, middle);
    assert!(!h.state().dialog.is_open(), "a click beside it");

    away(&mut h);
    h.key_press(Key::Escape);
    h.run_steps(3);
    assert!(!h.state().dialog.is_open(), "Esc");

    away(&mut h);
    h.get_by_role_and_label(Role::Button, "Cancel").click();
    h.run_steps(3);
    assert!(!h.state().dialog.is_open(), "a button");

    // Closed in the middle of a drag, it is not held when it comes again.
    away(&mut h);
    let from = place(&h, "unsaved").min + vec2(200.0, 10.0);
    take(&mut h, from, from + vec2(40.0, 40.0));
    h.state_mut().dialog = Dialog::None;
    h.run_steps(2);
    press(&mut h, from + vec2(40.0, 40.0), false);
    open(&mut h, Dialog::Unsaved(After::Quit));
    let at = place(&h, "unsaved").min;
    h.event(Event::PointerMoved(from + vec2(300.0, 200.0)));
    h.run_steps(3);
    near(place(&h, "unsaved").min, at, "not held");
}

/// Tab goes through the buttons of a question and never to its title.
#[test]
fn the_keyboard_passes_over_the_title() {
    let mut h = window(LARGE, Lang::En, "effects", None, "");
    open(&mut h, Dialog::Unsaved(After::Quit));
    let mut seen = std::collections::HashSet::new();
    for _ in 0..6 {
        h.key_press(Key::Tab);
        h.run_steps(2);
        let at = h.ctx.memory(|m| m.focused()).expect("something");
        let r = h.ctx.read_response(at).expect("there").rect;
        assert!(r.width() < 200.0, "{r}");
        seen.insert(at);
    }
    assert_eq!(seen.len(), 3, "the three buttons");
}

/// Pictures to look at: windows moved aside, into the folder `MISH_LOOK`.
#[test]
#[ignore = "writes pictures to look at, into the folder MISH_LOOK"]
fn pictures_of_moved_windows() {
    use crate::theme::Theme;
    let dir = std::path::PathBuf::from(std::env::var_os("MISH_LOOK").expect("a folder"));
    let themes = [
        ("dark", Theme::Graphite),
        ("light", Theme::Light),
        ("loud", Theme::Zine),
    ];
    for (shade, theme) in themes {
        for scale in [1.0, 1.5] {
            let mut h = window(LARGE, Lang::En, "effects", Some(theme), "");
            h.state_mut().settings.scale = scale;
            for _ in 0..12 {
                std::thread::sleep(std::time::Duration::from_millis(12));
                h.set_size(LARGE / h.ctx.zoom_factor());
                h.step();
            }
            let usual = [("settings", State::at(Page::Look))];
            for (id, state) in usual {
                open(&mut h, Dialog::Settings(state));
                let from = place(&h, id).min + Vec2::new(300.0, 12.0);
                drag(&mut h, from, from + vec2(420.0, 130.0));
                let img = h.render().expect("a picture");
                let file = format!("window-{id}-{shade}-{}.png", scale * 100.0);
                img.save(dir.join(file)).expect("written");
            }
        }
    }
}
