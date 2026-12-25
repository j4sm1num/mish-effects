// SPDX-License-Identifier: GPL-3.0-only
//! Expressions as a person writes them: two properties linked with the mouse, a text in the
//! editor with names to choose from, a mistake on its line, and the effects that hold values
//! for them.

use super::{Launch, MishApp};
use crate::effects::{Target, What};
use crate::i18n::Lang;
use crate::session::Session;
use egui::{Event, Key, Modifiers, Pos2, Role};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use mish_core::effect::Effect;
use mish_core::layer::{Layer, LayerKind, props};
use mish_core::property::path;
use mish_core::{Command, Expression, Id, LayerRef, Project, Property, Time, Value};
use std::time::{Duration, Instant};

const COMP: Id = Id(1);
const CLIP: Id = Id(2);
const NULL: Id = Id(3);

const fn at(layer: Id) -> LayerRef {
    LayerRef { comp: COMP, layer }
}

fn opacity() -> Vec<String> {
    path(&[props::TRANSFORM, props::OPACITY])
}

fn position() -> Vec<String> {
    path(&[props::TRANSFORM, props::POSITION])
}

struct Bench {
    h: Harness<'static, MishApp>,
}

impl Bench {
    /// `Clip`, a solid, above `Null`; both are open in the timeline.
    fn new() -> Bench {
        let mut s = Session::untitled();
        let settings = crate::dialogs::default_comp();
        let end = settings.duration;
        let mut run = |c| assert!(s.apply_in(c, None));
        run(Command::AddComp {
            id: COMP,
            name: "Main".into(),
            parent: None,
            settings,
        });
        let solid = LayerKind::Solid {
            color: [0.9, 0.3, 0.2, 1.0],
            width: 640,
            height: 360,
        };
        let layers = [(CLIP, "Clip", solid), (NULL, "Null", LayerKind::Null)];
        for (index, (id, name, kind)) in layers.into_iter().enumerate() {
            run(Command::AddLayer {
                comp: COMP,
                id,
                index,
                layer: Box::new(Layer::new(name, kind, Time::ZERO, end)),
            });
        }
        let h = Harness::builder()
            .with_size(egui::vec2(1600.0, 1000.0))
            .build_eframe(|cc| {
                MishApp::new(
                    cc,
                    Launch {
                        session: Some(s),
                        adapter: "test".into(),
                        lang: Some(Lang::En),
                        frame: Some(0),
                        ..Launch::default()
                    },
                )
            });
        let mut b = Bench { h };
        b.h.run_steps(2);
        let st = b.h.state_mut().timelines.entry(COMP).or_default();
        st.expanded.extend([CLIP, NULL]);
        b.wait();
        b
    }

    /// Until the values that belong to what is on the screen have come.
    fn wait(&mut self) {
        let start = Instant::now();
        self.h.run_steps(3);
        while self.h.state().expressions.watch.busy() {
            assert!(start.elapsed() < Duration::from_secs(20));
            std::thread::sleep(Duration::from_millis(5));
            self.h.run_steps(1);
        }
        self.h.run_steps(2);
    }

    fn project(&self) -> &Project {
        self.h.state().session.as_ref().expect("open").doc.project()
    }

    fn property(&self, layer: Id, path: &[String]) -> &Property {
        let l = &self.project().comp(COMP).expect("comp").layers[&layer];
        l.props.get(path).expect("the property")
    }

    fn text(&self, layer: Id, path: &[String]) -> Option<&str> {
        let e = self.property(layer, path).expression.as_ref();
        e.map(|e| e.text.as_str())
    }

    fn apply(&mut self, c: Command) {
        let s = self.h.state_mut().session.as_mut().expect("open");
        assert!(s.apply_in(c, None));
        self.wait();
    }

    fn write(&mut self, layer: Id, path: Vec<String>, text: &str) {
        self.apply(Command::SetExpression {
            at: at(layer),
            path,
            expression: Some(Expression::new(text)),
        });
    }

    /// The middles of all with this name in the timeline, from the top.
    fn all(&self, role: Role, label: &str) -> Vec<Pos2> {
        let nodes = self.h.query_all_by_role_and_label(role, label);
        let mut all: Vec<Pos2> = nodes.map(|n| n.rect().center()).collect();
        // The panels on the right may have them too.
        all.retain(|q| q.y > 500.0 && q.x < 1100.0);
        all.sort_by(|a, b| a.y.total_cmp(&b.y));
        all
    }

    fn seen(&self, label: &str) -> bool {
        self.h.query_all_by_label(label).next().is_some()
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.h.hover_at(from);
        self.h.step();
        self.h.drag_at(from);
        self.h.step();
        self.h.hover_at(from.lerp(to, 0.5));
        self.h.step();
        self.h.hover_at(to);
        self.h.run_steps(2);
        self.h.drop_at(to);
        self.h.run_steps(2);
        self.wait();
    }

    fn click(&mut self, q: Pos2) {
        self.h.hover_at(q);
        self.h.step();
        self.h.drag_at(q);
        self.h.step();
        self.h.drop_at(q);
        self.h.step();
        self.wait();
    }

    fn type_in(&mut self, text: &str) {
        self.h.event(Event::Text(text.into()));
        self.h.run_steps(1);
        self.wait();
    }

    fn key(&mut self, m: Modifiers, key: Key) {
        self.h.key_press_modifiers(m, key);
        self.h.run_steps(2);
        self.wait();
    }

    /// The effect comes from the menu of the layer.
    fn control(&mut self, layer: Id, kind: &'static str) -> Id {
        let to = Target { layer, index: None };
        self.h
            .state_mut()
            .apply_effect(What::Effect(kind), Some(to));
        self.wait();
        let l = &self.project().comp(COMP).expect("comp").layers[&layer];
        l.effects.last().expect("the effect").id
    }

    fn show(&mut self, p: crate::panels::Panel) {
        let dock = &mut self.h.state_mut().dock;
        let tab = dock.find_tab(&p).expect("the panel is in the window");
        dock.set_active_tab(tab).expect("the tab opens");
        self.h.run_steps(2);
    }
}

#[test]
fn two_properties_are_linked_with_the_mouse() {
    let mut b = Bench::new();
    let start = b.property(CLIP, &position()).clone();
    b.apply(Command::SetValue {
        at: at(NULL),
        path: position(),
        value: Value::Vec3([123.0, 45.0, 0.0]),
    });
    let from = b.all(Role::Button, "Expression of Position")[0];
    let to = b.all(Role::Row, "Position")[1];
    b.drag(from, to);
    let wanted = "thisComp.layer(\"Null\").transform.position";
    assert_eq!(b.text(CLIP, &position()), Some(wanted));
    // The row shows what it follows, the value underneath is as it was.
    assert!(b.seen("Position from its expression: 123, 45"));
    assert_eq!(b.property(CLIP, &position()).value, start.value);
    // It is one step to undo.
    b.key(Modifiers::COMMAND, Key::Z);
    assert_eq!(b.property(CLIP, &position()), &start);
    assert!(!b.seen("Position from its expression: 123, 45"));

    // One number of two, for a number: the second field of the position.
    let from = b.all(Role::Button, "Expression of Opacity")[0];
    let y = b.all(Role::Slider, "Position Y")[1];
    b.drag(from, y);
    let wanted = "thisComp.layer(\"Null\").transform.position[1]";
    assert_eq!(b.text(CLIP, &opacity()), Some(wanted));
    assert!(b.seen("Opacity from its expression: 45 %"));

    // Let go where nothing is, or over itself: nothing.
    let before = b.project().clone();
    let from = b.all(Role::Button, "Expression of Rotation")[0];
    b.drag(from, Pos2::new(700.0, 300.0));
    let itself = b.all(Role::Row, "Rotation")[0];
    b.drag(from, itself);
    // And a layer that is locked keeps what it has.
    assert!(b.project().items.ptr_eq(&before.items));
}

#[test]
fn an_expression_is_written_with_a_mistake_and_put_right() {
    let mut b = Bench::new();
    let button = b.all(Role::Button, "Expression of Opacity")[0];
    b.click(button);
    assert!(b.seen("Clip › Opacity"));
    // The list of names: what is typed, a choice with the arrows, Tab.
    b.type_in("thisComp.layer(\"Nu");
    b.key(Modifiers::NONE, Key::Tab);
    b.type_in(").");
    b.type_in("ro");
    assert!(b.seen("rotation"));
    b.key(Modifiers::NONE, Key::Enter);
    let written = "thisComp.layer(\"Null\").rotation";
    assert_eq!(b.h.state().expressions.editor.text(), written);
    // It is tried out before it counts.
    assert!(b.seen("Gives: 0"));
    assert_eq!(b.text(CLIP, &opacity()), None);
    b.type_in(" + 1");
    b.key(Modifiers::NONE, Key::Enter);
    b.type_in(" + lost");
    let wrong = "Line 2, column 4: ";
    let found = |b: &Bench| {
        let all = b.h.query_all_by_role(Role::Label);
        let mut all = all.filter_map(|n| n.accesskit_node().value());
        all.find(|l| l.starts_with(wrong))
    };
    let told = found(&b).expect("the mistake is told with its place");
    assert!(told.contains("lost"), "{told}");
    // Escape first gives the draft up only if there is no list; it stays closed.
    b.key(Modifiers::COMMAND, Key::Enter);
    let all = format!("{written} + 1\n + lost");
    assert_eq!(b.text(CLIP, &opacity()), Some(all.as_str()));
    assert!(found(&b).is_some(), "the same for the expression itself");
    // On its layer as well, and the value of the keyframes counts.
    assert!(b.seen("1 expression does not work"));
    assert!(!b.seen("Opacity from its expression: 1 %"));
    for _ in 0..4 {
        b.key(Modifiers::NONE, Key::Backspace);
    }
    b.type_in("4");
    // A click somewhere else is as good as the keys.
    b.click(Pos2::new(700.0, 300.0));
    let all = format!("{written} + 1\n + 4");
    assert_eq!(b.text(CLIP, &opacity()), Some(all.as_str()));
    assert!(b.seen("Opacity from its expression: 5 %"));
    assert!(!b.seen("1 expression does not work"));

    // Off and on, and away.
    b.h.get_by_label("Expression is on").click();
    b.wait();
    let e = b.property(CLIP, &opacity()).expression.clone();
    assert!(e.is_some_and(|e| !e.enabled));
    assert!(b.seen("The expression is off"));
    b.h.get_by_label("Remove the expression").click();
    b.wait();
    assert_eq!(b.text(CLIP, &opacity()), None);
    b.key(Modifiers::COMMAND, Key::Z);
    assert!(b.text(CLIP, &opacity()).is_some());
}

#[test]
fn a_draft_is_given_up_with_escape_and_kept_by_a_shortcut() {
    let mut b = Bench::new();
    b.write(CLIP, opacity(), "50");
    let button = b.all(Role::Button, "Expression of Opacity")[0];
    b.click(button);
    b.type_in(" + ti");
    assert!(b.seen("time"));
    // The list first, then the draft.
    b.key(Modifiers::NONE, Key::Escape);
    assert_eq!(b.h.state().expressions.editor.text(), "50 + ti");
    b.key(Modifiers::NONE, Key::Escape);
    assert_eq!(b.h.state().expressions.editor.text(), "50");
    // Whatever is done with the project gets what was typed.
    b.click(button);
    b.type_in(" / 2");
    b.h.state_mut().run(crate::actions::Action::Snapshot);
    b.wait();
    assert_eq!(b.text(CLIP, &opacity()), Some("50 / 2"));
    // The property that is selected comes into the editor.
    let row = b.all(Role::Row, "Rotation")[1];
    b.click(row);
    assert!(b.seen("Null › Rotation"));
}

#[test]
fn a_name_is_dragged_into_the_text() {
    let mut b = Bench::new();
    let slider = b.control(NULL, "slider_control");
    b.show(crate::panels::Panel::Timeline);
    let button = b.all(Role::Button, "Expression of Opacity")[0];
    b.click(button);
    b.type_in("100 - ");
    let st = b.h.state_mut().timelines.entry(COMP).or_default();
    let item = mish_anim::drawing::Item::Effect(slider);
    st.open.insert((NULL, item));
    st.scroll = 0.0;
    b.wait();
    let link =
        b.h.get_by_label("Drag onto a property or a layer to write its name");
    let link = link.rect().center();
    let to = b.all(Role::Row, "Slider")[0];
    b.drag(link, to);
    b.type_in(" * 2");
    let wanted = "100 - thisComp.layer(\"Null\").effect(\"slider_control\")(\"slider\") * 2";
    assert_eq!(b.h.state().expressions.editor.text(), wanted);
    b.key(Modifiers::COMMAND, Key::Enter);
    assert_eq!(b.text(CLIP, &opacity()), Some(wanted));
    b.apply(Command::SetValue {
        at: at(NULL),
        path: Effect::prop(slider, "slider"),
        value: Value::Scalar(15.0),
    });
    assert!(b.seen("Opacity from its expression: 70 %"));
}

/// A layer without a picture takes the effects that only hold values, and no other.
#[test]
fn control_effects_are_chosen_from_and_read() {
    let mut b = Bench::new();
    let to = Target {
        layer: NULL,
        index: None,
    };
    b.h.state_mut().apply_effect(What::Effect("tint"), Some(to));
    let effects = |b: &Bench| {
        b.project().comp(COMP).expect("comp").layers[&NULL]
            .effects
            .len()
    };
    assert_eq!(effects(&b), 0);
    let menu = b.control(NULL, "dropdown_menu_control");
    let layer = b.control(NULL, "layer_control");
    b.show(crate::panels::Panel::EffectControls);
    b.apply(Command::SetValue {
        at: at(NULL),
        path: Effect::prop(menu, "items"),
        value: Value::Text("Slow\nFast".into()),
    });
    let right = |b: &Bench, role, label: &str| {
        let nodes = b.h.query_all_by_role_and_label(role, label);
        let mut all = nodes.map(|n| n.rect().center());
        all.find(|q| q.x > 1100.0).expect("in the panel")
    };
    let q = right(&b, Role::ComboBox, "Menu");
    b.click(q);
    b.h.get_by_label("Fast").click();
    b.wait();
    let of = |id, name| Effect::prop(id, name);
    assert_eq!(b.property(NULL, &of(menu, "menu")).value, Value::Enum(1));
    let q = right(&b, Role::ComboBox, "Layer");
    b.click(q);
    b.h.get_by_label("1. Clip").click();
    b.wait();
    let chosen = b.property(NULL, &of(layer, "layer")).value.clone();
    assert_eq!(chosen, Value::Layer(Some(CLIP)));
    // Counted from one, and the layer is one.
    b.write(
        CLIP,
        opacity(),
        "const n = thisComp.layer(\"Null\");
        n.effect(\"Layer Control\")(\"layer\").width / 64 + n.effect(1)(\"Menu\")",
    );
    assert!(b.seen("Opacity from its expression: 12 %"));
    // A menu follows an expression and shows the name of its choice.
    b.write(NULL, of(menu, "menu"), "1");
    assert!(b.seen("Menu from its expression: Slow"));
}

/// What stands over the picture goes by the same values as the picture.
#[test]
fn a_composition_is_known_as_it_is_drawn() {
    let mut b = Bench::new();
    b.write(NULL, position(), "[100 * time, 50 * time]");
    b.write(CLIP, position(), "value + [10, 20]");
    b.write(CLIP, opacity(), "no_such_thing");
    b.apply(Command::SetAutoOrient {
        at: at(NULL),
        mode: mish_core::layer::AutoOrient::AlongPath,
    });
    b.apply(Command::SetParent {
        at: at(CLIP),
        parent: Some(NULL),
    });
    b.h.state_mut().times.insert(COMP, 30);
    b.wait();
    let project = b.project().clone();
    let comp = project.comp(COMP).expect("comp").clone();
    let t = comp.settings.frame_rate.frame_to_time(30);
    let drawn = |b: &Bench, comp| {
        b.h.state()
            .expressions
            .watch
            .seen(COMP)
            .map(|s| s.drawn(comp))
    };
    let now = drawn(&b, &comp).expect("known");
    let own = now.layers[&NULL].props.get(&position()).expect("there");
    assert!(own.expression.is_none());
    for id in [CLIP, NULL] {
        let host = mish_render::plan::host();
        let c = comp.clone();
        let of = mish_expr::with(&project, host, move |_, e| e.place(COMP, &c, id, t));
        let (place, opacity) = of.expect("expressions");
        assert_eq!(mish_anim::world_matrix(&now, id, t), place, "{id:?}");
        // The one that fails leaves what was there.
        assert_eq!(opacity, 100.0);
    }
    assert_ne!(
        mish_anim::world_matrix(&comp, CLIP, t),
        mish_anim::world_matrix(&now, CLIP, t)
    );

    // Layers change places without changing themselves.
    let ctx = b.h.ctx.clone();
    let shown = |c| crate::expressions::drawn(&ctx, COMP, c);
    assert_eq!(shown(&comp), Some(now.clone()));
    let mut other = comp.clone();
    other.order = comp.order.iter().rev().copied().collect();
    let seen = shown(&other).expect("known");
    assert_eq!((seen.order, seen.layers), (other.order, now.layers));

    // What was known a moment ago is not put where there is no expression any more.
    let mut without = comp.clone();
    for id in [CLIP, NULL] {
        let l = without.layers.get_mut(&id).expect("there");
        for path in [position(), opacity()] {
            l.props.get_mut(&path).expect("there").expression = None;
        }
    }
    assert_eq!(drawn(&b, &without), Some(without.clone()));
}
