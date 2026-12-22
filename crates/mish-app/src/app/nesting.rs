// SPDX-License-Identifier: GPL-3.0-only
//! Compositions in compositions, and what layers show: precomposing, opening the
//! composition of a layer, adding items as layers, and replacing a source.

use super::MishApp;
use crate::dialogs::Dialog;
use crate::i18n::{tr, trf};
use crate::precompose::Form;
use mish_anim::nesting;
use mish_core::project::ItemKind;
use mish_core::{Command, Id, Layer, LayerKind, Project};

impl MishApp {
    /// The place of a new layer: above the topmost selected one, or on top of all.
    pub(super) fn above_selection(&self, comp: Id) -> usize {
        let c = self
            .session
            .as_ref()
            .and_then(|s| s.doc.project().comp(comp));
        let st = self.timelines.get(&comp);
        let (Some(c), Some(st)) = (c, st) else {
            return 0;
        };
        let top = c.order.iter().position(|l| st.selected.contains(l));
        top.unwrap_or(0)
    }

    /// The selected layers that are not locked, from the top.
    pub(super) fn free_selection(&self) -> Vec<(Id, &Layer)> {
        let found = self.active_comp.and_then(|id| {
            let c = self.session.as_ref()?.doc.project().comp(id)?;
            Some((c, self.timelines.get(&id)?))
        });
        let Some((c, st)) = found else {
            return Vec::new();
        };
        let free = |(id, l): &(Id, &Layer)| st.selected.contains(id) && !l.switches.lock;
        c.layers_in_order().filter(free).collect()
    }

    pub(super) fn can_precompose(&self) -> bool {
        !self.free_selection().is_empty()
    }

    pub(super) fn precompose_dialog(&mut self) {
        let layers = self.free_selection();
        let Some(p) = self.session.as_ref().map(|s| s.doc.project()) else {
            return;
        };
        let form = match layers[..] {
            [] => return,
            [(_, l)] => Form::new(l.name.clone(), nesting::has_source(p, l)),
            _ => {
                let taken = |n: &str| p.items.values().any(|i| i.name == n);
                let name = (1i64..)
                    .map(|n| trf("precompose-default-name", &[("n", n.into())]))
                    .find(|n| !taken(n));
                Form::new(name.unwrap_or_default(), false)
            }
        };
        self.dialog = Dialog::Precompose(form);
    }

    pub(super) fn accept_precompose(&mut self, f: &Form) {
        let layers = self
            .free_selection()
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        let (Some(s), Some(comp)) = (&mut self.session, self.active_comp) else {
            return;
        };
        let p = s.doc.project();
        let Some(c) = p.comp(comp) else { return };
        let frame = self.times.get(&comp).copied().unwrap_or(0);
        let t = c.settings.frame_rate.frame_to_time(frame);
        let made = match nesting::precompose(p, comp, &layers, f.name.trim(), f.how, t) {
            Ok(made) => made,
            Err(e) => {
                self.notice = Some(crate::i18n::command_error(&e));
                return;
            }
        };
        let label = "cmd-precompose".into();
        let commands = made.commands;
        if s.apply_in(Command::Batch { label, commands }, None) {
            self.timelines.entry(comp).or_default().choose([made.layer]);
            if f.open {
                self.times.insert(made.comp, frame);
                self.active_comp = Some(made.comp);
            }
        }
    }

    /// The composition the selected layer shows.
    fn layer_comp(&self) -> Option<Id> {
        let comp = self.active_comp?;
        let c = self.session.as_ref()?.doc.project().comp(comp)?;
        let st = self.timelines.get(&comp)?;
        c.layers_in_order().find_map(|(id, l)| match l.kind {
            LayerKind::Comp { item } if st.selected.contains(&id) => Some(item),
            _ => None,
        })
    }

    pub(super) fn can_open_layer(&self) -> bool {
        self.layer_comp().is_some()
    }

    pub(super) fn open_layer(&mut self) {
        if let Some(id) = self.layer_comp() {
            self.playback = None;
            self.active_comp = Some(id);
        }
    }

    /// The item selected in the Project panel, if layers can show it.
    fn new_source(&self) -> Option<Id> {
        let (comp, item) = (self.active_comp?, self.project_selected?);
        let p = self.session.as_ref()?.doc.project();
        nesting::can_show(p, comp, item).then_some(item)
    }

    pub(super) fn can_replace(&self) -> bool {
        let layers = self.free_selection();
        self.new_source().is_some() && layers.iter().any(|(_, l)| nesting::is_replaceable(l))
    }

    /// The selected layers show what is selected in the Project panel.
    pub(super) fn replace_source(&mut self) {
        let layers = self
            .free_selection()
            .into_iter()
            .map(|(id, _)| id)
            .collect();
        let (Some(item), Some(comp)) = (self.new_source(), self.active_comp) else {
            return;
        };
        let Some(s) = &mut self.session else { return };
        let commands = nesting::replace_source(s.doc.project(), comp, &layers, item);
        if !commands.is_empty() {
            let label = "cmd-replace-source".into();
            s.apply_in(Command::Batch { label, commands }, None);
        }
    }

    /// A footage item or a composition as a layer of the open composition, from the
    /// current frame.
    pub(super) fn add_to_comp(&mut self, item: Id) {
        let (Some(s), Some(comp)) = (&self.session, self.active_comp) else {
            return;
        };
        let p = s.doc.project();
        let Some(mut layer) = layer_of(p, comp, item) else {
            return;
        };
        let Some(c) = p.comp(comp) else { return };
        let frame = self.times.get(&comp).copied().unwrap_or(0);
        let from = c.settings.frame_rate.frame_to_time(frame);
        let len = layer.out_point.0 - layer.in_point.0;
        layer.start_time = from;
        layer.in_point = from;
        layer.out_point = mish_core::Time(from.0.saturating_add(len)).min(c.settings.duration);
        self.insert_layer(comp, layer);
    }

    /// Put a new layer above the selected ones and select it.
    pub(super) fn insert_layer(&mut self, comp: Id, layer: Layer) {
        let index = self.above_selection(comp);
        let Some(s) = &mut self.session else { return };
        let id = s.doc.project().peek_id();
        let add = Command::AddLayer {
            comp,
            id,
            index,
            layer: Box::new(layer),
        };
        if s.apply_in(add, None) {
            self.timelines.entry(comp).or_default().choose([id]);
        }
    }

    /// A name for a new layer that no layer of the composition has.
    pub(super) fn layer_name(&self, comp: Id, key: &str) -> String {
        let c = self
            .session
            .as_ref()
            .and_then(|s| s.doc.project().comp(comp));
        let taken = |n: &str| c.is_some_and(|c| c.layers.values().any(|l| l.name == n));
        (1i64..)
            .map(|n| trf(key, &[("n", n.into())]))
            .find(|n| !taken(n))
            .unwrap_or_else(|| tr(key).to_owned())
    }
}

/// A layer that shows `item`, from the start of the composition.
fn layer_of(p: &Project, comp: Id, item: Id) -> Option<Layer> {
    let into = &p.comp(comp)?.settings;
    let it = p.items.get(&item)?;
    match &it.kind {
        ItemKind::Footage(f) => {
            let m = f.meta.as_ref()?;
            Some(mish_media::source::footage_layer(&it.name, item, m, into))
        }
        ItemKind::Comp(c) if nesting::can_show(p, comp, item) => {
            Some(nesting::comp_layer(&it.name, item, &c.settings, into))
        }
        _ => None,
    }
}
