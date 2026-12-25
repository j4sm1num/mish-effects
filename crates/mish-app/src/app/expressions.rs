// SPDX-License-Identifier: GPL-3.0-only
//! What the panels ask about expressions, carried out: the editor opens, two properties are
//! linked, a draft is put away before anything else happens.

use super::MishApp;
use crate::expressions::{self, Place, whip};
use crate::panels::Panel;
use mish_core::LayerRef;

impl MishApp {
    /// Before the panels.
    pub(super) fn expressions_begin(&mut self, ctx: &egui::Context) {
        let comp = self.active_comp;
        let open = self.session.as_ref().zip(comp).and_then(|(s, id)| {
            let p = s.doc.project();
            let rate = p.comp(id)?.settings.frame_rate;
            let frame = self.times.get(&id).copied().unwrap_or(0);
            Some((p, id, rate.frame_to_time(frame)))
        });
        self.expressions.of_project(self.generation);
        if let Some((p, id, _)) = open {
            let st = self.timelines.get(&id);
            let mut chosen = st.into_iter().flat_map(|st| &st.props);
            let one = match (chosen.next(), chosen.next()) {
                (Some((layer, path)), None) => {
                    let at = LayerRef {
                        comp: id,
                        layer: *layer,
                    };
                    Some(Place::new(at, path))
                }
                _ => None,
            };
            self.expressions.editor.follow(one, p);
        }
        let playing = self.playback.is_some();
        self.expressions.begin(ctx, open, playing);
    }

    /// After the panels and their commands.
    pub(super) fn expressions_end(&mut self, ctx: &egui::Context) {
        if let Some((whip, text)) = whip::finish(ctx) {
            if whip.into_editor {
                self.expressions.editor.insert(text);
            } else if let Some(s) = &mut self.session {
                s.apply_in(whip::command(&whip.from, text), None);
            }
        }
        if let Some(place) = expressions::opened(ctx) {
            self.put_expression();
            let Some(s) = &self.session else {
                return;
            };
            self.expressions.editor.open(place, s.doc.project(), true);
            match self.dock.find_tab(&Panel::Expression) {
                Some(tab) => {
                    let _ = self.dock.set_active_tab(tab);
                }
                None => self.show_panel(Panel::Expression, true),
            }
            ctx.request_repaint();
        }
    }

    /// `--show expression`: the first one of the selected layer, or else of the composition.
    pub(super) fn first_expression(&mut self) {
        let (Some(comp), Some(s)) = (self.active_comp, &self.session) else {
            return;
        };
        let p = s.doc.project();
        let st = self.timelines.get(&comp);
        let chosen = st.into_iter().flat_map(|st| st.selected.iter().copied());
        let all = p
            .comp(comp)
            .into_iter()
            .flat_map(|c| c.order.iter().copied());
        let mut own = chosen.chain(all);
        let first = own.find_map(|l| mish_expr::with_expressions(p, comp, l).into_iter().next());
        if let Some((at, path)) = first {
            self.expressions.editor.open(Place { at, path }, p, false);
        }
    }

    /// What was typed becomes the expression: something else is about to happen to the
    /// project.
    pub(super) fn put_expression(&mut self) {
        let Some(s) = &mut self.session else {
            return;
        };
        if let Some((command, gesture)) = self.expressions.editor.commit(s.doc.project()) {
            s.apply_in(command, gesture);
        }
    }
}
