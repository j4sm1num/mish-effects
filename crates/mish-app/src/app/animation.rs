// SPDX-License-Identifier: GPL-3.0-only
//! The active composition written as a Lottie animation, in the background.

use super::MishApp;
use crate::drawings::Lost;
use crate::files::{self, Animation, Done};
use crate::i18n::{tr, trf};
use crate::why::why;
use std::path::PathBuf;

impl MishApp {
    /// Ask for a file, and write the composition there.
    pub(super) fn export_lottie(&mut self) {
        let (Some(s), Some(comp)) = (&self.session, self.active_comp) else {
            return;
        };
        let Some(item) = s.doc.project().items.get(&comp) else {
            return;
        };
        if let Some(to) = files::pick_animation(&item.name) {
            self.write_lottie(to);
        }
    }

    pub(super) fn write_lottie(&mut self, to: PathBuf) {
        let (Some(s), Some(comp)) = (&self.session, self.active_comp) else {
            return;
        };
        let project = s.doc.project().clone();
        self.notice = Some(tr("status-lottie").to_owned());
        self.jobs.spawn(move || {
            let name = to.file_name().unwrap_or(to.as_os_str());
            let name = name.to_string_lossy().into_owned();
            let written = match mish_export::lottie(&project, comp) {
                Some(saved) => mish_export::write_lottie(&saved, &to)
                    .map(|()| (saved.json.len(), saved.lost))
                    .map_err(|e| why(&e)),
                None => Err(why(&mish_export::ExportError::NoComp)),
            };
            Done::Animation(Animation { name, written })
        });
    }

    pub(super) fn animation_written(&mut self, a: Animation) {
        self.notice = Some(match a.written {
            Ok((size, list)) => {
                let size = (size.div_ceil(1024) as i64).into();
                let said = [("name", a.name.as_str().into()), ("size", size)];
                let said = trf("status-lottie-done", &said);
                if !list.is_empty() {
                    self.lost = Some(Lost { name: a.name, list });
                }
                said
            }
            Err(why) => trf("status-lottie-failed", &[("why", why.into())]),
        });
    }
}
