// SPDX-License-Identifier: GPL-3.0-only
//! The project settings window: how exact colours are, how they are mixed, and whether the
//! project manages them.

use crate::colour::{from_display, to_display};
use crate::dialogs::{Outcome, body, buttons, frame, section, title};
use crate::i18n::tr;
use crate::widgets;
use egui::RichText;
use mish_core::command::Command;
use mish_core::project::{BitDepth, ItemKind, ProjectSettings};
use mish_core::property::Property;
use mish_core::{Id, LayerKind, LayerRef, Project, Value};

/// What a project works in when it starts managing colour.
const USUAL: &str = "ACEScg";

#[derive(Clone, Debug)]
pub struct Form {
    pub now: ProjectSettings,
    /// Working spaces to choose from.
    spaces: Vec<String>,
}

/// Spaces to work in: those of linear light, where mixing looks as it does in the world.
/// Colours of layers are kept as linear light too when a project manages colour.
fn linear(space: &str) -> bool {
    space == USUAL || space == "ACES2065-1" || space.starts_with("Linear ")
}

impl Form {
    pub fn new(now: &ProjectSettings) -> Form {
        use mish_color::ColorEngine;
        let all = mish_color::Ocio::new().spaces(mish_color::ACES_2_0);
        let mut spaces: Vec<String> = all.unwrap_or_default();
        spaces.retain(|s| linear(s) || now.working_space.as_ref() == Some(s));
        // The usual one first.
        spaces.sort_by_key(|s| s != USUAL);
        Form {
            now: now.clone(),
            spaces,
        }
    }
}

/// A property with all its colours changed by `f`; `None` if it has none.
fn recoloured(p: &Property, f: impl Fn([f64; 4]) -> [f64; 4]) -> Option<Property> {
    let each = |v: &mut Value| match v {
        Value::Color(c) => {
            *c = f(*c);
            true
        }
        Value::Gradient(g) => {
            g.stops.iter_mut().for_each(|s| s.color = f(s.color));
            true
        }
        _ => false,
    };
    let mut p = p.clone();
    let mut any = each(&mut p.value);
    for k in p.keys.iter_mut() {
        any |= each(&mut k.value);
    }
    any.then_some(p)
}

/// Footage whose colour space is a guess. A file can say what space it is in, as HDR video
/// does, but projects without colour management do not keep that at import.
#[derive(Clone, Debug, PartialEq)]
pub struct Guess {
    pub item: Id,
    pub file: String,
    pub sequence: Option<[u32; 2]>,
    /// The usual space for a file of its kind.
    pub space: &'static str,
}

/// What has to be guessed to change the settings of a project like this. The files are asked
/// afterwards, see [`corrected`]: that takes as long as they need to open.
pub fn guesses(p: &Project, next: &ProjectSettings) -> Vec<Guess> {
    if p.settings.working_space.is_some() || next.working_space.is_none() {
        return Vec::new();
    }
    let guess = |(id, item): (&Id, &mish_core::Item)| match &item.kind {
        ItemKind::Footage(f)
            if f.color_space.is_none() && f.meta.as_ref().is_none_or(|m| m.has_video) =>
        {
            Some(Guess {
                item: *id,
                file: f.path.clone(),
                sequence: f.sequence,
                space: mish_media::source::usual_color_space(&f.path),
            })
        }
        _ => None,
    };
    p.items.iter().filter_map(guess).collect()
}

/// Commands for what the files said, each with its guess. Footage that was changed in the
/// meantime stays as it is, and so does all of it if the project does not manage colour any
/// more.
pub fn corrected(p: &Project, told: &[(Guess, String)]) -> Vec<Command> {
    if p.settings.working_space.is_none() {
        return Vec::new();
    }
    let correct = |(g, space): &(Guess, String)| {
        let ItemKind::Footage(f) = &p.items.get(&g.item)?.kind else {
            return None;
        };
        let same = f.path == g.file && f.color_space.as_deref() == Some(g.space);
        (same && *space != g.space).then(|| {
            let mut footage = f.clone();
            footage.color_space = Some(space.clone());
            Command::SetFootage {
                id: g.item,
                footage,
            }
        })
    };
    told.iter().filter_map(correct).collect()
}

/// Commands that change the settings of a project. Turning colour management on or off
/// changes what the numbers of a colour mean, so colours are converted to look the same,
/// and footage that does not say what space it is in gets the usual one of its kind.
pub fn commands(p: &Project, next: &ProjectSettings) -> Vec<Command> {
    if p.settings == *next {
        return Vec::new();
    }
    let mut out = vec![Command::SetProjectSettings {
        settings: next.clone(),
    }];
    let managed = |s: &ProjectSettings| s.working_space.is_some();
    let (was, is) = (managed(&p.settings), managed(next));
    if was == is {
        return out;
    }
    let turn = |c: [f64; 4]| from_display(to_display(c, !was), !is);
    for (id, item) in &p.items {
        if let ItemKind::Comp(c) = &item.kind {
            colours_of(*id, c, &turn, &mut out);
        }
    }
    for g in guesses(p, next) {
        if let Some(ItemKind::Footage(f)) = p.items.get(&g.item).map(|i| &i.kind) {
            let mut footage = f.clone();
            footage.color_space = Some(g.space.to_owned());
            out.push(Command::SetFootage {
                id: g.item,
                footage,
            });
        }
    }
    out
}

fn colours_of(
    comp: Id,
    c: &mish_core::Comp,
    turn: &impl Fn([f64; 4]) -> [f64; 4],
    out: &mut Vec<Command>,
) {
    let [r, g, b] = c.settings.background;
    let [r, g, b, _] = turn([r, g, b, 1.0]);
    let mut settings = c.settings.clone();
    settings.background = [r, g, b];
    if settings != c.settings {
        out.push(Command::SetCompSettings { comp, settings });
    }
    for (id, l) in &c.layers {
        let at = LayerRef { comp, layer: *id };
        if let LayerKind::Solid { color, .. } = &l.kind {
            let mut kind = l.kind.clone();
            if let LayerKind::Solid { color: next, .. } = &mut kind {
                *next = turn(*color);
            }
            out.push(Command::SetLayerKind { at, kind });
        }
        for (path, prop) in l.props.walk() {
            if let Some(prop) = recoloured(prop, turn) {
                out.push(Command::SetProperty { at, path, prop });
            }
        }
    }
}

pub fn dialog(ctx: &egui::Context, f: &mut Form) -> Outcome {
    let mut out = Outcome::Stay;
    let resp = egui::Modal::new(egui::Id::unique("project_settings"))
        .frame(frame(ctx))
        .show(ctx, |ui| {
            ui.set_width(440.0);
            let dim = widgets::palette(ui).text_dim;
            let note = |ui: &mut egui::Ui, key: &str| {
                ui.add(egui::Label::new(RichText::new(tr(key)).size(11.0).color(dim)).wrap());
            };
            title(ui, tr("project-settings-title"));
            ui.add_space(6.0);
            body(ui, |ui| {
                section(ui, tr("project-depth"));
                ui.horizontal(|ui| {
                    for (depth, key) in [
                        (BitDepth::Eight, "project-depth-8"),
                        (BitDepth::Sixteen, "project-depth-16"),
                        (BitDepth::ThirtyTwo, "project-depth-32"),
                    ] {
                        ui.radio_value(&mut f.now.bit_depth, depth, tr(key));
                    }
                });
                let managed = f.now.working_space.is_some();
                note(
                    ui,
                    match f.now.bit_depth {
                        BitDepth::Eight if managed => "project-depth-8-managed",
                        BitDepth::Eight => "project-depth-8-note",
                        BitDepth::Sixteen => "project-depth-16-note",
                        BitDepth::ThirtyTwo => "project-depth-32-note",
                    },
                );
                section(ui, tr("project-colour"));
                let mut on = managed;
                let manage = egui::Checkbox::new(&mut on, tr("project-colour-manage"));
                let can = !f.spaces.is_empty();
                if ui.add_enabled(can, manage).changed() {
                    f.now.working_space = on.then(|| f.spaces[0].clone());
                }
                if let Some(space) = &mut f.now.working_space {
                    let combo = egui::ComboBox::from_id_salt("project_space")
                        .width(300.0)
                        .selected_text(space.as_str())
                        .show_ui(ui, |ui| {
                            for s in &f.spaces {
                                ui.selectable_value(space, s.clone(), s);
                            }
                        });
                    crate::focus::name(&combo.response, tr("project-colour-space"));
                    note(ui, "project-colour-on-note");
                } else {
                    note(ui, "project-colour-off-note");
                }
                section(ui, tr("project-mixing"));
                let managed = f.now.working_space.is_some();
                // Working spaces are linear, so with colour management it is always so.
                let mut linear = managed || f.now.linear_blending;
                let mix = egui::Checkbox::new(&mut linear, tr("project-mixing-linear"));
                if ui.add_enabled(!managed, mix).changed() {
                    f.now.linear_blending = linear;
                }
                note(
                    ui,
                    if managed {
                        "project-mixing-managed"
                    } else {
                        "project-mixing-note"
                    },
                );
            });
            buttons(ui, true, &mut out);
        });
    if out == Outcome::Stay && resp.should_close() {
        out = Outcome::Close;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::project::Footage;
    use mish_core::property::path;
    use mish_core::value::{Gradient, GradientStop};
    use mish_core::{Doc, Keyframe, Layer, Time};

    fn doc() -> Doc {
        let mut d = Doc::new(Project::new());
        let mut settings = crate::dialogs::default_comp();
        settings.background = [0.5, 0.25, 0.0];
        let add = |id: u64| Id(id);
        d.apply(Command::AddComp {
            id: add(1),
            name: "c".into(),
            parent: None,
            settings,
        })
        .expect("comp");
        let solid = LayerKind::Solid {
            color: [0.5, 0.0, 1.0, 0.5],
            width: 10,
            height: 10,
        };
        let mut layer = Layer::new("l", solid, Time::ZERO, Time(1000));
        let mut fill = Property::new(Value::Color([0.5; 4]));
        fill.keys = [Keyframe::linear(Time::ZERO, Value::Color([0.5; 4]), 4)]
            .into_iter()
            .collect();
        layer.props.insert(&path(&["fill"]), fill);
        let ramp = Gradient {
            stops: vec![GradientStop {
                at: 0.0,
                color: [0.5; 4],
            }],
        };
        let ramp = Property::new(Value::Gradient(ramp));
        layer.props.insert(&path(&["ramp"]), ramp);
        d.apply(Command::AddLayer {
            comp: Id(1),
            id: add(2),
            index: 0,
            layer: Box::new(layer),
        })
        .expect("layer");
        for (id, file) in [(3, "a.png"), (4, "b.exr"), (5, "c.mov")] {
            d.apply(Command::AddFootage {
                id: Id(id),
                name: file.into(),
                parent: None,
                footage: Footage::file(file),
            })
            .expect("footage");
        }
        d
    }

    fn set(d: &mut Doc, next: &ProjectSettings) {
        for c in commands(d.project(), next) {
            d.apply(c).expect("applies");
        }
    }

    #[test]
    fn colours_look_the_same_with_colour_management_and_without() {
        let mut d = doc();
        let before = d.project().clone();
        let mut next = before.settings.clone();
        next.working_space = Some(USUAL.into());
        set(&mut d, &next);
        let half = mish_color::srgb_to_linear(0.5);
        let c = d.project().comp(Id(1)).expect("comp");
        assert!((c.settings.background[0] - half).abs() < 1e-12);
        let l = &c.layers[&Id(2)];
        let LayerKind::Solid { color, .. } = l.kind else {
            panic!("a solid");
        };
        assert!((color[0] - half).abs() < 1e-12);
        assert_eq!(color[3], 0.5, "opacity is no colour");
        let fill = l.props.get(&path(&["fill"])).expect("fill");
        for v in [&fill.value, &fill.keys[0].value] {
            let Value::Color(c) = v else { panic!("{v:?}") };
            assert!((c[1] - half).abs() < 1e-12);
        }
        let ramp = l.props.get(&path(&["ramp"])).expect("ramp");
        let Value::Gradient(g) = &ramp.value else {
            panic!("a gradient");
        };
        assert!((g.stops[0].color[2] - half).abs() < 1e-12);

        // And back.
        set(&mut d, &before.settings);
        let c = d.project().comp(Id(1)).expect("comp");
        for (now, was) in c.settings.background.iter().zip([0.5, 0.25, 0.0]) {
            assert!((now - was).abs() < 1e-12);
        }
    }

    /// What the files say comes later, when some of the footage may be another one.
    #[test]
    fn a_guess_is_corrected_where_it_still_stands() {
        const PQ: &str = "Rec.2100-PQ - Display";
        let mut d = doc();
        let plain = d.project().settings.clone();
        let mut next = plain.clone();
        next.working_space = Some(USUAL.into());
        let all = guesses(d.project(), &next);
        let files: Vec<&str> = all.iter().map(|g| g.file.as_str()).collect();
        assert_eq!(files, ["a.png", "b.exr", "c.mov"]);
        assert_eq!(guesses(d.project(), &plain), [], "nothing is turned on");
        let told: Vec<(Guess, String)> = all.into_iter().map(|g| (g, PQ.to_owned())).collect();
        assert_eq!(corrected(d.project(), &told), [], "not managed yet");
        set(&mut d, &next);

        // One was given another space by hand, one another file.
        let mut own = Footage::file("a.png");
        own.color_space = Some("ACES2065-1".into());
        let mut other = Footage::file("d.exr");
        other.color_space = Some("Linear Rec.709 (sRGB)".into());
        for (id, footage) in [(Id(3), own), (Id(4), other)] {
            d.apply(Command::SetFootage { id, footage }).expect("set");
        }
        for c in corrected(d.project(), &told) {
            d.apply(c).expect("applies");
        }
        let space = |id: u64| match &d.project().items[&Id(id)].kind {
            ItemKind::Footage(f) => f.color_space.clone().unwrap_or_default(),
            _ => String::new(),
        };
        let spaces = [3, 4, 5].map(space);
        assert_eq!(spaces, ["ACES2065-1", "Linear Rec.709 (sRGB)", PQ]);
        assert_eq!(corrected(d.project(), &told), [], "once is enough");
    }

    #[test]
    fn footage_gets_a_space_only_if_it_has_none() {
        let mut d = doc();
        let mut own = Footage::file("b.exr");
        own.color_space = Some("ACES2065-1".into());
        let id = Id(4);
        d.apply(Command::SetFootage { id, footage: own })
            .expect("set");
        let mut next = d.project().settings.clone();
        next.working_space = Some(USUAL.into());
        set(&mut d, &next);
        let space = |id: u64| match &d.project().items[&Id(id)].kind {
            ItemKind::Footage(f) => f.color_space.clone().unwrap_or_default(),
            _ => String::new(),
        };
        assert_eq!(space(3), "sRGB Encoded Rec.709 (sRGB)");
        assert_eq!(space(4), "ACES2065-1");
        assert_eq!(space(5), "Rec.1886 Rec.709 - Display");
        // They are names the engine knows.
        use mish_color::ColorEngine;
        let all = mish_color::Ocio::new().spaces(mish_color::ACES_2_0);
        let all = all.expect("spaces");
        for s in [space(3), space(4), space(5)] {
            assert!(all.contains(&s), "{s}");
        }
    }

    #[test]
    fn nothing_changed_is_nothing_to_undo() {
        let d = doc();
        assert!(commands(d.project(), &d.project().settings).is_empty());
        let mut next = d.project().settings.clone();
        next.bit_depth = BitDepth::Sixteen;
        assert_eq!(commands(d.project(), &next).len(), 1);
        let f = Form::new(&next);
        assert_eq!(f.spaces.first().map(String::as_str), Some(USUAL));
        assert!(f.spaces.len() >= 4, "{:?}", f.spaces);
        assert!(
            !f.spaces.iter().any(|s| s.contains("Log")),
            "{:?}",
            f.spaces
        );
    }
}
