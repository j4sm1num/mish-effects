// SPDX-License-Identifier: GPL-3.0-only
//! Putting effects and presets on layers, and keeping presets.

use super::MishApp;
use crate::dialogs::{Dialog, PresetForm};
use crate::effects::{self, Target, What};
use crate::i18n::{tr, trf};
use crate::panels::Panel;
use crate::why::why;
use mish_anim::drawing::{self, DrawClip, Item};
use mish_anim::layer_time;
use mish_core::{Command, Id, LayerRef};
use mish_project::preset::Preset;

impl MishApp {
    /// The selected layers that can have effects, from the top.
    fn effect_places(&self) -> Option<(Id, Vec<Id>)> {
        let comp = self.active_comp?;
        let p = self.session.as_ref()?.doc.project();
        let (c, st) = (p.comp(comp)?, self.timelines.get(&comp)?);
        let fits = c.layers_in_order().filter(|(id, l)| {
            st.selected.contains(id) && !l.switches.lock && effects::fits(p, l, None)
        });
        let all: Vec<Id> = fits.map(|(id, _)| id).collect();
        (!all.is_empty()).then_some((comp, all))
    }

    pub(super) fn can_have_effects(&self) -> bool {
        self.effect_places().is_some()
    }

    /// Put an effect or a preset where it was dropped, or on all selected layers after the
    /// effects that are selected there. The keyframes of a preset begin at the current time.
    pub(super) fn apply_effect(&mut self, what: What, to: Option<Target>) {
        let places = match to {
            Some(to) => self.active_comp.map(|comp| (comp, vec![to.layer])),
            None => self.effect_places(),
        };
        let (Some((comp, layers)), Some(s)) = (places, &mut self.session) else {
            self.notice = Some(tr("effects-pick-layer").to_owned());
            return;
        };
        let mut p = s.doc.project().clone();
        let frame = self.times.get(&comp).copied().unwrap_or(0);
        let st = self.timelines.entry(comp).or_default();
        let (mut commands, mut new) = (Vec::new(), Vec::new());
        for layer in layers {
            let Some(c) = p.comp(comp) else { return };
            let Some(l) = c.layers.get(&layer) else {
                continue;
            };
            if l.switches.lock || !effects::fits(&p, l, Some(what)) {
                continue;
            }
            let tau = layer_time(l, c.settings.frame_rate.frame_to_time(frame));
            let clip = match what {
                What::Effect(kind) => {
                    let Some(n) = effects::find(kind) else {
                        return;
                    };
                    let drawn = self.expressions.watch.seen(comp).map(|s| s.drawn(c));
                    let c = drawn.as_ref().unwrap_or(c);
                    let now = c.layers.get(&layer).unwrap_or(l);
                    let rect = crate::handles::source_rect(&p, c, now, tau);
                    effects::fresh(n.of, rect.unwrap_or_default())
                }
                What::Preset(i) => {
                    let Some(preset) = self.browser.presets.get(i) else {
                        return;
                    };
                    DrawClip::of_effects(preset.at(tau))
                }
            };
            let at = LayerRef { comp, layer };
            let (mut add, items) = drawing::paste(&p, at, l, &clip, &st.items_of(layer, l));
            if let Some(first) = to.and_then(|to| to.index) {
                for (n, c) in add.iter_mut().enumerate() {
                    if let Command::AddEffect { index, .. } = c {
                        *index = first.min(l.effects.len()) + n;
                    }
                }
            }
            // One layer after the other, so that each gets ids of its own.
            let label = "cmd-new-effect".into();
            let commands_of = Command::Batch {
                label,
                commands: add,
            };
            if commands_of.apply(&mut p).is_ok() {
                new.extend(items.into_iter().map(|i| (layer, i)));
            }
            // One that does not fit is refused as a whole below, with the reason.
            commands.push(commands_of);
        }
        let label = match what {
            What::Effect(_) => "cmd-new-effect",
            What::Preset(_) => "cmd-apply-preset",
        };
        let label = label.into();
        if commands.is_empty() {
            self.notice = Some(tr("effects-pick-layer").to_owned());
            return;
        }
        if !s.apply_in(Command::Batch { label, commands }, None) {
            return;
        }
        self.notice = None;
        st.clear_parts();
        st.selected = new.iter().map(|(layer, _)| *layer).collect();
        st.items = new.into_iter().collect();
        // Its parameters are what is looked for next.
        if let Some(tab) = self.dock.find_tab(&Panel::EffectControls) {
            let _ = self.dock.set_active_tab(tab);
        }
    }

    /// Go to the search of the Effects & Presets panel.
    pub(super) fn find_effect(&mut self) {
        self.show_panel(Panel::Effects, true);
        self.browser.find = true;
    }

    /// The effects that a preset would have: the selected ones, or else all of the first
    /// selected layer that has any.
    fn preset_effects(&self) -> Option<DrawClip> {
        let comp = self.active_comp?;
        let c = self.session.as_ref()?.doc.project().comp(comp)?;
        let st = self.timelines.get(&comp)?;
        let mut layers = c.layers_in_order();
        let (id, l) = layers.find(|(id, l)| st.selected.contains(id) && !l.effects.is_empty())?;
        let is_effect = |i: &Item| matches!(i, Item::Effect(_));
        let mut chosen: std::collections::BTreeSet<Item> = st.items_of(id, l);
        chosen.retain(is_effect);
        if chosen.is_empty() {
            chosen = l.effects.iter().map(|e| Item::Effect(e.id)).collect();
        }
        Some(drawing::copy(l, &chosen))
    }

    pub(super) fn can_save_preset(&self) -> bool {
        self.browser.folder.is_some() && self.preset_effects().is_some()
    }

    pub(super) fn save_preset_dialog(&mut self) {
        let Some(clip) = self.preset_effects() else {
            return;
        };
        let name = match clip.effects() {
            [(one, _)] => effects::name(one).to_owned(),
            _ => String::new(),
        };
        self.dialog = Dialog::Preset(PresetForm { name, clip });
    }

    pub(super) fn save_preset(&mut self, form: &PresetForm) {
        let Some(folder) = &self.browser.folder else {
            return;
        };
        let name = form.name.trim();
        // A layer of this project is none of another.
        let clip = form.clip.clone().naming(|_| false);
        match folder.save(&Preset::new(name, clip.effects().to_vec())) {
            Ok(()) => {
                self.notice = Some(trf("effects-preset-saved", &[("name", name.into())]));
            }
            Err(e) => self.preset_failed(&why(&e)),
        }
        self.browser.reload();
    }

    pub(super) fn delete_preset(&mut self, i: usize) {
        let name = self.browser.presets.get(i).map(|p| p.name.clone());
        let (Some(name), Some(folder)) = (name, &self.browser.folder) else {
            return;
        };
        if let Err(e) = folder.remove(&name) {
            self.preset_failed(&why(&e));
        }
        self.browser.reload();
    }

    fn preset_failed(&mut self, why: &str) {
        self.notice = Some(trf("effects-preset-failed", &[("why", why.into())]));
    }
}
