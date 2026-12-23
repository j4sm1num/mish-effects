// SPDX-License-Identifier: GPL-3.0-only
//! How much finished frames may take, on the graphics card, in memory and on disk: the
//! part of the settings about it.

use crate::i18n::{tr, trf};
use crate::keeper::Disk;
use crate::widgets;
use egui::Ui;
use mish_render::frames::Usage;
use serde::{Deserialize, Serialize};

/// Limits in megabytes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Limits {
    pub video: u32,
    pub memory: u32,
    pub disk: u32,
}

const VIDEO: [u32; 5] = [512, 1024, 2048, 4096, 8192];
const MEMORY: [u32; 7] = [0, 1024, 2048, 4096, 8192, 16384, 32768];
const DISK: [u32; 7] = [0, 5120, 10240, 20480, 51200, 102_400, 204_800];

impl Default for Limits {
    fn default() -> Limits {
        Limits {
            video: 1024,
            memory: 2048,
            disk: 10240,
        }
    }
}

impl Limits {
    /// The same with what cannot be chosen replaced by the default.
    pub fn checked(self) -> Limits {
        let or = |v: u32, all: &[u32], d: u32| if all.contains(&v) { v } else { d };
        let d = Limits::default();
        Limits {
            video: or(self.video, &VIDEO, d.video),
            memory: or(self.memory, &MEMORY, d.memory),
            disk: or(self.disk, &DISK, d.disk),
        }
    }

    pub fn video_bytes(&self) -> u64 {
        u64::from(self.video) << 20
    }

    pub fn memory_bytes(&self) -> u64 {
        u64::from(self.memory) << 20
    }

    pub fn disk_bytes(&self) -> u64 {
        u64::from(self.disk) << 20
    }
}

/// What the cache takes now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Now {
    pub usage: Usage,
    pub disk: Disk,
}

fn amount(mb: u32) -> String {
    match mb {
        0 => tr("cache-off").to_owned(),
        m if m < 1024 => trf("size-mb", &[("n", i64::from(m).into())]),
        m => trf("size-gb", &[("n", i64::from(m / 1024).into())]),
    }
}

/// True if the cache is to be emptied.
pub fn show(ui: &mut Ui, l: &mut Limits, now: &Now) -> bool {
    let mut clear = false;
    let p = widgets::palette(ui);
    egui::Grid::new("cache_limits")
        .num_columns(3)
        .spacing([12.0, 4.0])
        .show(ui, |ui| {
            let taken = |b: u64| trf("cache-taken", &[("size", crate::app::size(b).into())]);
            let disk = match &now.disk {
                Disk::Busy => tr("cache-disk-busy").to_owned(),
                Disk::Failed(why) => trf("cache-disk-failed", &[("why", why.clone().into())]),
                Disk::None | Disk::Ready => taken(now.usage.disk),
            };
            for (name, value, all, note) in [
                ("cache-video", &mut l.video, &VIDEO[..], String::new()),
                (
                    "cache-memory",
                    &mut l.memory,
                    &MEMORY[..],
                    taken(now.usage.memory),
                ),
                ("cache-disk", &mut l.disk, &DISK[..], disk),
            ] {
                ui.label(tr(name));
                let combo = egui::ComboBox::from_id_salt(name)
                    .width(96.0)
                    .selected_text(amount(*value))
                    .show_ui(ui, |ui| {
                        for v in all {
                            ui.selectable_value(value, *v, amount(*v));
                        }
                    });
                crate::focus::name(&combo.response, tr(name));
                let note = egui::RichText::new(note).size(11.0).color(p.text_faint);
                ui.add(egui::Label::new(note).truncate());
                ui.end_row();
            }
        });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        clear = ui.button(tr("action-clear-cache")).clicked();
    });
    ui.label(
        egui::RichText::new(tr("cache-hint"))
            .size(11.0)
            .color(p.text_faint),
    );
    clear
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_limits_that_can_be_chosen_are_taken() {
        let l = Limits {
            video: 0,
            memory: 0,
            disk: 7,
        };
        let want = Limits {
            memory: 0,
            ..Limits::default()
        };
        assert_eq!(l.checked(), want);
        assert_eq!(Limits::default().checked(), Limits::default());
        assert_eq!(want.disk_bytes(), 10 << 30);
    }
}
