// SPDX-License-Identifier: GPL-3.0-only
//! Workspaces: how the panels are laid out. Four come with the program and the user can
//! save more. Each remembers how it was last left until it is reset.
//!
//! Layouts are kept in a form of our own, by panel names, and not as the dock library's
//! state: a settings file from a version with other panels, or edited by hand, gives the
//! layout without what is unknown.

use crate::panels::Panel;
use egui_dock::{DockState, Node, NodeIndex, Surface, Tree};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// Panels in one place, or two places side by side or one above the other. `share` is the
/// part the first one gets.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Area {
    Tabs {
        panels: Vec<String>,
        front: usize,
    },
    Row {
        share: f32,
        first: Box<Area>,
        second: Box<Area>,
    },
    Column {
        share: f32,
        first: Box<Area>,
        second: Box<Area>,
    },
}

/// Panels taken out of the window's layout, floating over it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Floating {
    pub area: Area,
    /// Left, top, width and height in points.
    #[serde(default)]
    pub place: Option<[f32; 4]>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Workspace {
    /// None if every panel is floating.
    pub main: Option<Area>,
    pub floating: Vec<Floating>,
}

fn tabs(panels: &[Panel]) -> Area {
    Area::Tabs {
        panels: panels.iter().map(|p| p.id().to_owned()).collect(),
        front: 0,
    }
}

fn row(share: f32, first: Area, second: Area) -> Area {
    Area::Row {
        share,
        first: Box::new(first),
        second: Box::new(second),
    }
}

fn column(share: f32, first: Area, second: Area) -> Area {
    Area::Column {
        share,
        first: Box::new(first),
        second: Box::new(second),
    }
}

impl Area {
    fn has(&self, p: Panel) -> bool {
        match self {
            Area::Tabs { panels, .. } => panels.iter().any(|n| n == p.id()),
            Area::Row { first, second, .. } | Area::Column { first, second, .. } => {
                first.has(p) || second.has(p)
            }
        }
    }

    /// Without unknown panels, panels in `seen`, and places left empty by that.
    fn clean(&self, seen: &mut Vec<Panel>) -> Option<Area> {
        let split = |share: f32| {
            if share.is_finite() {
                share.clamp(0.05, 0.95)
            } else {
                0.5
            }
        };
        match self {
            Area::Tabs { panels, front } => {
                let front = panels.get(*front);
                let mut kept = Vec::new();
                for name in panels {
                    if let Some(p) = Panel::from_id(name)
                        && !seen.contains(&p)
                    {
                        seen.push(p);
                        kept.push(name.clone());
                    }
                }
                let front = kept.iter().position(|n| Some(n) == front).unwrap_or(0);
                (!kept.is_empty()).then_some(Area::Tabs {
                    panels: kept,
                    front,
                })
            }
            Area::Row {
                share,
                first,
                second,
            } => match (first.clean(seen), second.clean(seen)) {
                (Some(a), Some(b)) => Some(row(split(*share), a, b)),
                (a, b) => a.or(b),
            },
            Area::Column {
                share,
                first,
                second,
            } => match (first.clean(seen), second.clean(seen)) {
                (Some(a), Some(b)) => Some(column(split(*share), a, b)),
                (a, b) => a.or(b),
            },
        }
    }

    /// The panels of the first place.
    fn corner(&self) -> Vec<Panel> {
        match self {
            Area::Tabs { panels, .. } => panels.iter().filter_map(|n| Panel::from_id(n)).collect(),
            Area::Row { first, .. } | Area::Column { first, .. } => first.corner(),
        }
    }

    /// Lay the area out in `node`, which holds its `corner` already.
    fn build(&self, tree: &mut Tree<Panel>, node: NodeIndex) {
        match self {
            Area::Tabs { front, .. } => {
                if let Ok(leaf) = tree.leaf_mut(node) {
                    let _ = leaf.set_active_tab(*front);
                }
            }
            Area::Row {
                share,
                first,
                second,
            } => {
                let [a, b] = tree.split_right(node, *share, second.corner());
                first.build(tree, a);
                second.build(tree, b);
            }
            Area::Column {
                share,
                first,
                second,
            } => {
                let [a, b] = tree.split_below(node, *share, second.corner());
                first.build(tree, a);
                second.build(tree, b);
            }
        }
    }

    fn of(tree: &Tree<Panel>, node: NodeIndex) -> Option<Area> {
        if node.0 >= tree.len() {
            return None;
        }
        let pair = || Some((Area::of(tree, node.left())?, Area::of(tree, node.right())?));
        match &tree[node] {
            Node::Empty => None,
            Node::Leaf(l) => (!l.tabs.is_empty()).then(|| Area::Tabs {
                panels: l.tabs.iter().map(|p| p.id().to_owned()).collect(),
                front: l.active.0,
            }),
            Node::Horizontal(s) => pair().map(|(a, b)| row(s.fraction, a, b)),
            Node::Vertical(s) => pair().map(|(a, b)| column(s.fraction, a, b)),
        }
    }

    /// Put `p` in front in the place that holds one of `near`. False if there is none.
    fn join(&mut self, p: Panel, near: &[Panel]) -> bool {
        match self {
            Area::Tabs { panels, front } => {
                if !near.iter().any(|n| panels.iter().any(|x| x == n.id())) {
                    return false;
                }
                *front = panels.iter().position(|x| x == p.id()).unwrap_or_else(|| {
                    panels.push(p.id().to_owned());
                    panels.len() - 1
                });
                true
            }
            Area::Row { first, second, .. } | Area::Column { first, second, .. } => {
                first.join(p, near) || second.join(p, near)
            }
        }
    }
}

impl Workspace {
    fn areas(&self) -> impl Iterator<Item = &Area> {
        self.main
            .iter()
            .chain(self.floating.iter().map(|f| &f.area))
    }

    pub fn has(&self, p: Panel) -> bool {
        self.areas().any(|a| a.has(p))
    }

    fn clean(&self) -> Workspace {
        let mut seen = Vec::new();
        let main = self.main.as_ref().and_then(|a| a.clean(&mut seen));
        let floating = self
            .floating
            .iter()
            .filter_map(|f| {
                Some(Floating {
                    area: f.area.clean(&mut seen)?,
                    place: f.place.filter(|r| {
                        r.iter().all(|v| v.is_finite()) && r[2] >= 50.0 && r[3] >= 50.0
                    }),
                })
            })
            .collect();
        Workspace { main, floating }
    }

    pub fn of(dock: &DockState<Panel>) -> Workspace {
        let mut out = Workspace::default();
        for surface in dock.iter_surfaces() {
            match surface {
                Surface::Empty => {}
                Surface::Main(tree) => out.main = Area::of(tree, NodeIndex::root()),
                Surface::Window(tree, state) => {
                    if let Some(area) = Area::of(tree, NodeIndex::root()) {
                        let r = state.rect();
                        out.floating.push(Floating {
                            area,
                            place: Some([r.min.x, r.min.y, r.width(), r.height()]),
                        });
                    }
                }
            }
        }
        // A window not drawn yet has no place.
        out.clean()
    }

    pub fn to_dock(&self) -> DockState<Panel> {
        let w = self.clean();
        let mut dock = DockState::new(w.main.as_ref().map(Area::corner).unwrap_or_default());
        if let Some(a) = &w.main {
            a.build(dock.main_surface_mut(), NodeIndex::root());
        }
        for f in &w.floating {
            let i = dock.add_window(f.area.corner());
            f.area.build(&mut dock[i], NodeIndex::root());
            if let (Some([x, y, w, h]), Some(state)) = (f.place, dock.get_window_state_mut(i)) {
                state
                    .set_position(egui::pos2(x, y))
                    .set_size(egui::vec2(w, h));
            }
        }
        dock
    }

    /// Put a panel in front, bringing it back if it was hidden: next to the panels it
    /// comes with in the Standard workspace, or else at its side of the window.
    pub fn reveal(&mut self, p: Panel) {
        let mut near = vec![p];
        near.extend(companions(p));
        // Where it is, before where its companions are.
        for near in [&near[..1], &near[..]] {
            let floating = self.floating.iter_mut().map(|f| &mut f.area);
            for a in self.main.iter_mut().chain(floating) {
                if a.join(p, near) {
                    return;
                }
            }
        }
        let new = tabs(&[p]);
        self.main = Some(match self.main.take() {
            None => new,
            Some(old) => match p {
                Panel::Project
                | Panel::Align
                | Panel::Character
                | Panel::Paragraph
                | Panel::Info
                | Panel::Audio
                | Panel::Preview
                | Panel::Effects => row(0.22, new, old),
                Panel::Properties | Panel::EffectControls | Panel::Expression => {
                    row(0.78, old, new)
                }
                Panel::Timeline | Panel::RenderQueue => column(0.6, old, new),
                Panel::Composition => column(0.6, new, old),
            },
        });
    }

    /// Hide a panel. The last one stays.
    pub fn hide(&mut self, p: Panel) {
        let mut next = self.clone();
        let areas = next
            .main
            .iter_mut()
            .chain(next.floating.iter_mut().map(|f| &mut f.area));
        for a in areas {
            a.remove(p);
        }
        let next = next.clean();
        if next.areas().next().is_some() {
            *self = next;
        }
    }
}

impl Area {
    fn remove(&mut self, p: Panel) {
        match self {
            Area::Tabs { panels, front } => {
                if let Some(i) = panels.iter().position(|n| n == p.id()) {
                    panels.remove(i);
                    if *front >= i && *front > 0 {
                        *front -= 1;
                    }
                }
            }
            Area::Row { first, second, .. } | Area::Column { first, second, .. } => {
                first.remove(p);
                second.remove(p);
            }
        }
    }
}

/// The panels that share a place with `p` in the Standard workspace.
fn companions(p: Panel) -> Vec<Panel> {
    fn find(a: &Area, p: Panel) -> Option<Vec<Panel>> {
        match a {
            Area::Tabs { .. } => a.has(p).then(|| a.corner()),
            Area::Row { first, second, .. } | Area::Column { first, second, .. } => {
                find(first, p).or_else(|| find(second, p))
            }
        }
    }
    find(&Preset::Standard.area(), p).unwrap_or_default()
}

/// The workspaces that come with the program.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Preset {
    Standard,
    /// The timeline over the whole width, for keyframes and curves.
    Animation,
    /// Character, paragraph and the text itself next to a large image.
    Text,
    /// Almost only the image.
    Review,
}

impl Preset {
    pub const ALL: [Preset; 4] = [
        Preset::Standard,
        Preset::Animation,
        Preset::Text,
        Preset::Review,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Preset::Standard => "standard",
            Preset::Animation => "animation",
            Preset::Text => "text",
            Preset::Review => "review",
        }
    }

    /// Translation key of its name.
    pub fn name_key(self) -> &'static str {
        match self {
            Preset::Standard => "workspace-standard",
            Preset::Animation => "workspace-animation",
            Preset::Text => "workspace-text",
            Preset::Review => "workspace-review",
        }
    }

    pub fn from_key(key: &str) -> Option<Preset> {
        Preset::ALL.into_iter().find(|p| p.key() == key)
    }

    fn area(self) -> Area {
        use Panel::*;
        match self {
            Preset::Standard => row(
                0.22,
                column(
                    0.42,
                    tabs(&[Project, Effects]),
                    column(
                        0.45,
                        tabs(&[Align, Character, Paragraph]),
                        tabs(&[Info, Audio, Preview]),
                    ),
                ),
                column(
                    0.6,
                    row(
                        0.72,
                        tabs(&[Composition]),
                        tabs(&[Properties, EffectControls, Expression]),
                    ),
                    tabs(&[Timeline, RenderQueue]),
                ),
            ),
            Preset::Animation => column(
                0.5,
                row(
                    0.2,
                    tabs(&[Project, Effects, Align]),
                    row(
                        0.74,
                        tabs(&[Composition]),
                        tabs(&[Properties, EffectControls, Expression]),
                    ),
                ),
                tabs(&[Timeline, RenderQueue]),
            ),
            Preset::Text => row(
                0.76,
                column(0.68, tabs(&[Composition]), tabs(&[Timeline, RenderQueue])),
                column(
                    0.5,
                    tabs(&[Properties, Project]),
                    column(0.5, tabs(&[Character]), tabs(&[Paragraph, Align])),
                ),
            ),
            Preset::Review => column(0.8, tabs(&[Composition]), tabs(&[Timeline])),
        }
    }

    pub fn workspace(self) -> Workspace {
        Workspace {
            main: Some(self.area()),
            floating: Vec::new(),
        }
    }
}

/// Which workspace is open, the user's own ones, and how each was left.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Workspaces {
    /// A preset's key, or `own/` and the name of a saved one.
    pub current: String,
    #[serde(deserialize_with = "readable")]
    own: BTreeMap<String, Workspace>,
    /// Workspaces that look different from how they are saved, by the same keys.
    #[serde(deserialize_with = "readable")]
    left: BTreeMap<String, Workspace>,
}

/// The entries that can be read: one that cannot must not take the others with it.
fn readable<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<BTreeMap<String, Workspace>, D::Error> {
    let all = BTreeMap::<String, serde_json::Value>::deserialize(d)?;
    Ok(all
        .into_iter()
        .filter_map(|(k, v)| Some((k, serde_json::from_value(v).ok()?)))
        .collect())
}

impl Default for Workspaces {
    fn default() -> Workspaces {
        Workspaces {
            current: Preset::Standard.key().to_owned(),
            own: BTreeMap::new(),
            left: BTreeMap::new(),
        }
    }
}

const OWN: &str = "own/";

impl Workspaces {
    pub fn own_key(name: &str) -> String {
        format!("{OWN}{name}")
    }

    /// Names of the user's own workspaces.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.own.keys().map(String::as_str)
    }

    pub fn has_own(&self, name: &str) -> bool {
        self.own.contains_key(name)
    }

    /// The open workspace as it was saved.
    fn saved(&self) -> Workspace {
        self.current
            .strip_prefix(OWN)
            .and_then(|name| self.own.get(name).cloned())
            .or_else(|| Preset::from_key(&self.current).map(Preset::workspace))
            .unwrap_or_else(|| Preset::Standard.workspace())
    }

    /// The open workspace as it was left.
    pub fn open(&self) -> Workspace {
        self.left
            .get(&self.current)
            .cloned()
            .unwrap_or_else(|| self.saved())
    }

    /// Remember how the open workspace looks now.
    pub fn keep(&mut self, now: Workspace) {
        // Untouched ones follow the program's: a new version may improve them.
        if now == self.saved().clean() {
            self.left.remove(&self.current);
        } else {
            self.left.insert(self.current.clone(), now);
        }
    }

    pub fn switch(&mut self, key: &str, now: Workspace) -> Workspace {
        self.keep(now);
        self.current = key.to_owned();
        self.open()
    }

    pub fn reset(&mut self) -> Workspace {
        self.left.remove(&self.current);
        self.saved()
    }

    /// Save how the panels are now under `name` and go on in that one.
    pub fn save_as(&mut self, name: &str, now: Workspace) {
        // The one it was made from goes back to how it was saved.
        self.left.remove(&self.current);
        self.own.insert(name.to_owned(), now);
        self.current = Workspaces::own_key(name);
        self.left.remove(&self.current);
    }

    /// Delete one of the user's own. Returns what to show if it was open.
    pub fn delete(&mut self, name: &str) -> Option<Workspace> {
        let key = Workspaces::own_key(name);
        self.own.remove(name);
        self.left.remove(&key);
        (self.current == key).then(|| {
            self.current = Preset::Standard.key().to_owned();
            self.open()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(w: &Workspace) -> usize {
        Panel::ALL.iter().filter(|p| w.has(**p)).count()
    }

    #[test]
    fn every_panel_is_in_the_standard_workspace() {
        for p in Panel::ALL {
            assert!(Preset::Standard.workspace().has(p), "{p:?}");
            assert_eq!(Panel::from_id(p.id()), Some(p));
        }
        for p in Preset::ALL {
            let w = p.workspace();
            assert_eq!(w.clean(), w, "{p:?} is in order as it is");
            assert!(w.has(Panel::Composition) && w.has(Panel::Timeline));
            assert_eq!(Preset::from_key(p.key()), Some(p));
        }
    }

    #[test]
    fn layouts_survive_the_dock_and_the_settings_file() {
        let mut all: Vec<Workspace> = Preset::ALL.into_iter().map(Preset::workspace).collect();
        let mut fronts = Preset::Standard.workspace();
        fronts.reveal(Panel::Paragraph);
        fronts.reveal(Panel::RenderQueue);
        all.push(fronts);
        all.push(Workspace {
            main: Some(tabs(&[Panel::Composition])),
            floating: vec![Floating {
                area: column(0.3, tabs(&[Panel::Timeline]), tabs(&[Panel::Project])),
                place: None,
            }],
        });
        all.push(Workspace {
            main: None,
            floating: vec![Floating {
                area: tabs(&[Panel::Project]),
                place: None,
            }],
        });
        for w in all {
            assert_eq!(Workspace::of(&w.to_dock()), w);
            let json = serde_json::to_string(&w).expect("json");
            assert_eq!(serde_json::from_str::<Workspace>(&json).expect("reads"), w);
        }
    }

    #[test]
    fn unknown_repeated_and_broken_parts_are_left_out() {
        let json = r#"{"main":{"row":{"share":7.0,
            "first":{"tabs":{"panels":["scopes","timeline","timeline"],"front":1}},
            "second":{"column":{"share":0.5,
                "first":{"tabs":{"panels":["hologram"],"front":0}},
                "second":{"tabs":{"panels":["project","timeline"],"front":9}}}}}},
            "floating":[{"area":{"tabs":{"panels":["align"],"front":0}},"place":[0,0,1,1]}]}"#;
        let w: Workspace = serde_json::from_str(json).expect("reads");
        let w = Workspace::of(&w.to_dock());
        assert_eq!(
            w.main,
            Some(row(0.95, tabs(&[Panel::Timeline]), tabs(&[Panel::Project])))
        );
        assert_eq!(w.floating[0].place, None, "too small to be a place");
        // Nothing left at all still makes a window.
        assert_eq!(shown(&Workspace::of(&Workspace::default().to_dock())), 0);
    }

    #[test]
    fn panels_hide_and_come_back_near_their_companions() {
        let standard = Preset::Standard.workspace();
        for p in Panel::ALL {
            let mut w = standard.clone();
            w.hide(p);
            assert!(!w.has(p), "{p:?}");
            assert_eq!(shown(&w), Panel::ALL.len() - 1);
            w.reveal(p);
            assert!(w.has(p), "{p:?}");
            assert_eq!(shown(&w), Panel::ALL.len());
            assert_eq!(w.clean(), w);
        }
        let mut w = standard.clone();
        w.hide(Panel::Character);
        w.reveal(Panel::Character);
        let near = [Panel::Align, Panel::Paragraph, Panel::Character];
        let Some(Area::Row { first, .. }) = &w.main else {
            panic!("{w:?}");
        };
        let mut place = tabs(&near);
        if let Area::Tabs { front, .. } = &mut place {
            *front = 2;
        }
        let below = tabs(&[Panel::Info, Panel::Audio, Panel::Preview]);
        let tools = column(0.45, place, below);
        let above = tabs(&[Panel::Project, Panel::Effects]);
        assert_eq!(**first, column(0.42, above, tools));

        // The last panel stays.
        let mut w = Workspace {
            main: Some(tabs(&[Panel::Timeline])),
            floating: Vec::new(),
        };
        w.hide(Panel::Timeline);
        assert!(w.has(Panel::Timeline));
    }

    #[test]
    fn workspaces_remember_how_they_were_left() {
        let mut s = Workspaces::default();
        let mut now = s.open();
        now.hide(Panel::Project);
        let animation = s.switch("animation", now.clone());
        assert_eq!(animation, Preset::Animation.workspace());
        assert_eq!(s.switch("standard", animation), now, "as it was left");
        assert_eq!(s.left.len(), 1, "an untouched one is not stored");
        assert_eq!(s.reset(), Preset::Standard.workspace());

        s.save_as("Mine", now.clone());
        assert_eq!(s.current, "own/Mine");
        assert_eq!(s.names().collect::<Vec<_>>(), ["Mine"]);
        let mut changed = now.clone();
        changed.hide(Panel::Align);
        s.keep(changed.clone());
        let json = serde_json::to_string(&s).expect("json");
        let mut s: Workspaces = serde_json::from_str(&json).expect("reads");
        assert_eq!(s.open(), changed, "over a restart too");
        assert_eq!(s.reset(), now);
        assert_eq!(s.delete("Mine"), Some(Preset::Standard.workspace()));
        assert_eq!(s, Workspaces::default());
    }

    #[test]
    fn one_unreadable_workspace_does_not_lose_the_others() {
        let good = serde_json::to_string(&Preset::Text.workspace()).expect("json");
        let json =
            format!(r#"{{"current":"own/Gone","own":{{"Bad":5,"Good":{good}}},"left":{{}}}}"#);
        let s: Workspaces = serde_json::from_str(&json).expect("reads");
        assert_eq!(s.names().collect::<Vec<_>>(), ["Good"]);
        assert_eq!(
            s.open(),
            Preset::Standard.workspace(),
            "the open one is gone"
        );
    }
}
