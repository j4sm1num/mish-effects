// SPDX-License-Identifier: GPL-3.0-only
//! What menus and keys do with masks and shapes.

use super::MishApp;
use super::arrange::Moved;
use crate::actions::Action;
use crate::drawing::convert;
use crate::i18n::tr;
use mish_anim::drawing::{self, Item, Shift};
use mish_anim::layer_time;
use mish_core::{Command, Id, LayerKind, LayerRef};
use std::collections::BTreeSet;

fn batch(label: &str, commands: Vec<Command>) -> Command {
    Command::Batch {
        label: label.into(),
        commands,
    }
}

/// Selected masks and shapes, by layer.
type Chosen = Vec<(Id, BTreeSet<Item>)>;

impl MishApp {
    /// The composition, and its layers with selected masks and shapes.
    fn items(&self) -> Option<(Id, Chosen)> {
        let id = self.active_comp?;
        let c = self.session.as_ref()?.doc.project().comp(id)?;
        let chosen = self.timelines.get(&id)?.chosen_items(c);
        let all: Chosen = chosen.into_iter().map(|(id, _, i)| (id, i)).collect();
        (!all.is_empty()).then_some((id, all))
    }

    /// Change the selected masks and shapes of each layer with `f`, which gives commands and
    /// what is selected then. False if there are none; locked layers stay.
    fn change_items(
        &mut self,
        label: &str,
        f: impl Fn(&mish_core::Project, LayerRef, &mish_core::Layer, &BTreeSet<Item>) -> drawing::Added,
    ) -> bool {
        let Some((comp, all)) = self.items() else {
            return false;
        };
        let Some(s) = &mut self.session else {
            return false;
        };
        // One layer after the other, so that each gets ids of its own.
        let mut p = s.doc.project().clone();
        let (mut commands, mut chosen) = (Vec::new(), BTreeSet::new());
        for (layer, items) in all {
            let at = LayerRef { comp, layer };
            let l = p.comp(comp).and_then(|c| c.layers.get(&layer)).cloned();
            let Some(l) = l.filter(|l| !l.switches.lock) else {
                continue;
            };
            let (own, new) = f(&p, at, &l, &items);
            if own.is_empty() {
                continue;
            }
            let own = batch(label, own);
            if own.apply(&mut p).is_ok() {
                commands.push(own);
                chosen.extend(new.into_iter().map(|i| (layer, i)));
            }
        }
        if !commands.is_empty() && s.apply_in(batch(label, commands), None) {
            let st = self.timelines.entry(comp).or_default();
            st.clear_parts();
            st.items = chosen;
        }
        true
    }

    pub(super) fn duplicate_items(&mut self) -> bool {
        self.change_items("cmd-duplicate", drawing::duplicate)
    }

    pub(super) fn group_shapes(&mut self) {
        self.change_items("cmd-group-shapes", |p, at, l, items| {
            let mut maker = crate::items::Maker::new(p.peek_id(), Some(l), Default::default());
            let name = maker.name("shape-group");
            let made = drawing::group(p, at, l, items, name);
            made.map(|(c, item)| (c, vec![item])).unwrap_or_default()
        });
    }

    pub(super) fn ungroup_shapes(&mut self) {
        self.change_items("cmd-ungroup-shapes", |_, at, l, items| {
            drawing::ungroup(at, l, items)
        });
    }

    pub(super) fn shapes_to_paths(&mut self) {
        self.change_items("cmd-shapes-to-paths", |p, at, l, items| {
            let c = p.comp(at.comp);
            c.map(|c| convert::to_paths(at, l, items, &c.settings))
                .unwrap_or_default()
        });
    }

    /// The selected texts that can be changed.
    pub(super) fn texts_to_shape(&self) -> Vec<Id> {
        let found = self.active_comp.and_then(|id| {
            let c = self.session.as_ref()?.doc.project().comp(id)?;
            let chosen = &self.timelines.get(&id)?.selected;
            let text = |l: &mish_core::Layer| {
                !l.switches.lock && matches!(l.kind, mish_core::LayerKind::Text { .. })
            };
            let all = c
                .layers_in_order()
                .filter(|(id, l)| chosen.contains(id) && text(l));
            Some(all.map(|(id, _)| id).collect())
        });
        found.unwrap_or_default()
    }

    /// Make a shape layer of each selected text, with a figure for every letter as it is now. The
    /// texts stay, hidden.
    pub(super) fn text_to_shapes(&mut self) {
        let texts = self.texts_to_shape();
        let Some(comp) = self.active_comp.filter(|_| !texts.is_empty()) else {
            return;
        };
        let frame = self.times.get(&comp).copied().unwrap_or(0);
        let Some(s) = &mut self.session else {
            return;
        };
        let mut p = s.doc.project().clone();
        let drawn = p.comp(comp);
        let Some(own) = drawn else { return };
        let drawn = crate::expressions::drawn(&self.ctx, comp, own);
        let t = own.settings.frame_rate.frame_to_time(frame);
        let drawn = mish_anim::text::settled(drawn.as_ref().unwrap_or(own), t).into_owned();
        let (mut commands, mut made) = (Vec::new(), Vec::new());
        for text in texts {
            let at = LayerRef { comp, layer: text };
            let now = drawn.layers.get(&text);
            let Some((own, new)) = crate::drawing::text_shapes::to_shapes(&p, at, frame, now)
            else {
                continue;
            };
            let own = batch("cmd-text-to-shapes", own);
            if own.apply(&mut p).is_ok() {
                commands.push(own);
                made.push(new);
            }
        }
        if commands.is_empty() {
            self.notice = Some(tr("status-no-letters").to_owned());
            return;
        }
        if s.apply_in(batch("cmd-text-to-shapes", commands), None) {
            self.timelines.entry(comp).or_default().choose(made);
        }
    }

    /// Whether figures are selected that are no paths yet.
    pub(super) fn can_be_paths(&self) -> bool {
        let c = self.active_comp.and_then(|id| {
            let c = self.session.as_ref()?.doc.project().comp(id)?;
            Some(self.timelines.get(&id)?.chosen_items(c))
        });
        let all = c.unwrap_or_default();
        all.iter()
            .any(|(_, l, items)| !l.switches.lock && convert::can(l, items))
    }

    /// Whether shapes are selected, or with `apart` groups of shapes.
    pub(super) fn can_group(&self, apart: bool) -> bool {
        let c = self.active_comp.and_then(|id| {
            let c = self.session.as_ref()?.doc.project().comp(id)?;
            Some(self.timelines.get(&id)?.chosen_items(c))
        });
        c.unwrap_or_default().iter().any(|(_, l, items)| {
            items.iter().any(|i| match i {
                Item::Shape(id) => mish_core::drawing::find(&l.shapes, *id)
                    .is_some_and(|s| !apart || s.items().is_some()),
                Item::Mask(_) | Item::Effect(_) | Item::Animator(_) => false,
            })
        })
    }

    /// Move the selected masks and shapes in their lists. False if none are selected.
    pub(super) fn shift_items(&mut self, a: Action) -> bool {
        let Some((comp, all)) = self.items() else {
            return false;
        };
        let how = match a {
            Action::LayerUp => Shift::Up,
            Action::LayerDown => Shift::Down,
            Action::LayerTop => Shift::Top,
            _ => Shift::Bottom,
        };
        let mut moved = BTreeSet::new();
        let mut commands = Vec::new();
        for (layer, items) in all {
            let at = LayerRef { comp, layer };
            let p = self.session.as_ref().map(|s| s.doc.project());
            let l = p.and_then(|p| p.comp(comp)?.layers.get(&layer));
            if let Some(l) = l.filter(|l| !l.switches.lock) {
                commands.extend(drawing::shift(at, l, &items, how));
                moved.extend(items.into_iter().map(|i| (layer, i)));
            }
        }
        if commands.is_empty() {
            return true;
        }
        let what = Moved::Items(moved);
        let gesture = self.moving(&what);
        self.nudge = Some((what, gesture));
        if let Some(s) = &mut self.session {
            s.apply_in(batch("cmd-reorder-items", commands), Some(gesture));
        }
        true
    }

    /// Delete the selected vertices. False if none are selected.
    pub(super) fn delete_vertices(&mut self) -> bool {
        let now = self.active_comp.and_then(|id| self.times.get(&id).copied());
        let pen = self.drawing.tool() == crate::drawing::Tool::Pen;
        let Some((id, c, st)) = self.on_timeline() else {
            return false;
        };
        let t = c.settings.frame_rate.frame_to_time(now.unwrap_or(0));
        let commands = crate::drawing::delete_vertices(id, c, t, &st.vertices);
        // The pen goes on from the last one that is left.
        let one = st.vertices.iter().next().copied();
        let before = one.filter(|_| st.vertices.len() == 1);
        st.vertices.clear();
        if commands.is_empty() {
            return false;
        }
        if let Some((layer, item, i)) = before
            && i > 0
            && pen
        {
            st.vertices.insert((layer, item, i - 1));
        }
        if let Some(s) = &mut self.session {
            s.apply_in(batch("cmd-delete-vertices", commands), None);
        }
        true
    }

    /// The layer that a new mask goes on, and the box of its picture: the topmost selected
    /// one that has a picture.
    pub(super) fn mask_place(&self) -> Option<(Id, Id, [f64; 4])> {
        let comp = self.active_comp?;
        let p = self.session.as_ref()?.doc.project();
        let (c, st) = (p.comp(comp)?, self.timelines.get(&comp)?);
        let frame = self.times.get(&comp).copied().unwrap_or(0);
        let t = c.settings.frame_rate.frame_to_time(frame);
        // Around what is seen: the size of a text can be up to an expression.
        let drawn = self.expressions.watch.seen(comp).map(|s| s.drawn(c));
        let c = drawn.as_ref().unwrap_or(c);
        let mut chosen = c.layers_in_order();
        chosen.find_map(|(id, l)| {
            let fits =
                st.selected.contains(&id) && !l.switches.lock && crate::timeline::has_picture(p, l);
            let around = || crate::handles::source_rect(p, c, l, layer_time(l, t));
            let r = fits.then(around)??;
            Some((comp, id, r))
        })
    }

    /// A mask around the whole layer, to be changed then.
    pub(super) fn new_mask(&mut self) {
        let (Some((comp, layer, r)), Some(s)) = (self.mask_place(), &mut self.session) else {
            return;
        };
        let p = s.doc.project();
        let Some(l) = p.comp(comp).and_then(|c| c.layers.get(&layer)) else {
            return;
        };
        let at = LayerRef { comp, layer };
        let (add, item) = crate::drawing::full_mask(p.peek_id(), at, l, r);
        if s.apply_in(add, None) {
            let st = self.timelines.entry(comp).or_default();
            st.expanded.insert(layer);
            st.choose_items(layer, [item]);
        }
    }

    /// A shape layer without shapes, its middle in the middle of the frame.
    pub(super) fn new_shape_layer(&mut self) {
        let Some((id, [w, h], _)) = self.comp_info() else {
            return;
        };
        let p = self.session.as_ref().map(|s| s.doc.project());
        let Some(c) = p.and_then(|p| p.comp(id)) else {
            return;
        };
        let middle = [f64::from(w) / 2.0, f64::from(h) / 2.0];
        let layer = crate::drawing::empty_layer(c, middle);
        debug_assert_eq!(layer.kind, LayerKind::Shape);
        self.insert_layer(id, layer);
        // The row to add shapes with is there at once.
        let st = self.timelines.entry(id).or_default();
        let new: Vec<Id> = st.selected.iter().copied().collect();
        st.expanded.extend(new);
        self.notice = Some(tr("status-new-shape-layer").to_owned());
    }
}
