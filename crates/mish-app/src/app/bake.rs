// SPDX-License-Identifier: GPL-3.0-only
//! The expressions of the selected layers become keyframes. They are worked out in the
//! background, for the window waits for no expression.

use super::MishApp;
use crate::files::{Baked, Done};
use crate::i18n::{tr, trf};
use mish_core::{Command, Id, LayerRef};

impl MishApp {
    /// The properties with expressions that run, in the selected layers that can be changed.
    fn to_bake(&self) -> Vec<(LayerRef, Vec<String>)> {
        let (Some(id), Some(s)) = (self.active_comp, &self.session) else {
            return Vec::new();
        };
        let p = s.doc.project();
        let (Some(c), Some(st)) = (p.comp(id), self.timelines.get(&id)) else {
            return Vec::new();
        };
        let free = |l: &&Id| c.layers.get(*l).is_some_and(|l| !l.switches.lock);
        let layers = st.selected.iter().filter(free);
        layers
            .flat_map(|l| mish_expr::with_expressions(p, id, *l))
            .collect()
    }

    pub(super) fn can_bake(&self) -> bool {
        !self.jobs.busy() && !self.to_bake().is_empty()
    }

    pub(super) fn bake_expressions(&mut self) {
        let all = self.to_bake();
        let Some(s) = self.session.as_ref().filter(|_| !all.is_empty()) else {
            return;
        };
        let project = s.doc.project().clone();
        self.notice = Some(tr("status-baking").to_owned());
        self.jobs.spawn(move || {
            let made = mish_expr::bake(&project, mish_render::plan::host(), &all);
            Done::Baked(Box::new(Baked { project, made }))
        });
    }

    pub(super) fn baked(&mut self, b: Baked) {
        let Some(s) = &mut self.session else {
            return;
        };
        self.notice = match b.made {
            // What was worked out may not be right any more.
            _ if !s.doc.project().items.ptr_eq(&b.project.items) => {
                Some(tr("status-bake-changed").to_owned())
            }
            Ok(commands) => {
                let label = "cmd-bake-expressions".into();
                s.apply_in(Command::Batch { label, commands }, None);
                None
            }
            Err(why) => {
                let first = why.into_iter().next().unwrap_or_default();
                Some(trf("status-bake-failed", &[("why", first.into())]))
            }
        };
    }
}
