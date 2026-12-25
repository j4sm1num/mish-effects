// SPDX-License-Identifier: GPL-3.0-only
//! The selected vertices by numbers: where they are, how large the box around them is, and
//! turning them. The same as the box in the viewer, without the pointer.

use super::{format_of, row, section};
use crate::drawing::frame::{self, around, bounds, moved, onto, picked, turned};
use crate::drawing::soft;
use crate::fields::{self, Format};
use crate::i18n::tr;
use crate::timeline::{Edit, TimelineState};
use egui::{Id as EguiId, Ui};
use mish_core::{Command, Gesture, Layer, LayerRef, Time};
use mish_vector::kurbo::{Affine, Rect};

pub(super) fn show(
    ui: &mut Ui,
    st: &TimelineState,
    edits: &mut Vec<Edit>,
    at: LayerRef,
    l: &Layer,
    tau: Time,
) {
    let all: Vec<frame::Picked> = picked(at.layer, l, l, tau, &st.vertices);
    let Some(now) = around(all.iter().map(|p| (p, Affine::IDENTITY))) else {
        return;
    };
    section(ui, "prop-vertices");
    let id = |what: &str| EguiId::unique(("props-vertices", at.comp, at.layer, what));
    let mut change = None;
    let field = |ui: &mut Ui, what: &'static str, value: f64, fmt: Format| {
        let got = fields::number(ui, id(what), value, fmt, 72.0, false, tr(what))?;
        Some((got.value, got.gesture))
    };
    let middle = now.center();
    let size = Format::plain(0.5).suffix(" px").range(0.1, 100_000.0);
    let mut to = |new: Rect, g: Option<Gesture>| change = Some((onto(now, new), g));
    row(ui, "prop-position", |ui| {
        let fmt = format_of("prop-position");
        if let Some((x, g)) = field(ui, "vertices-x", middle.x, fmt) {
            to(now + mish_vector::kurbo::Vec2::new(x - middle.x, 0.0), g);
        }
        if let Some((y, g)) = field(ui, "vertices-y", middle.y, fmt) {
            to(now + mish_vector::kurbo::Vec2::new(0.0, y - middle.y), g);
        }
    });
    // One vertex has no size and no angle.
    let several = bounds(all.iter().map(|p| (p, Affine::IDENTITY))).is_some();
    if several {
        let sized = |w: f64, h: f64| Rect::from_center_size(middle, (w, h));
        row(ui, "prop-size", |ui| {
            if let Some((w, g)) = field(ui, "vertices-width", now.width(), size) {
                to(sized(w, now.height()), g);
            }
            if let Some((h, g)) = field(ui, "vertices-height", now.height(), size) {
                to(sized(now.width(), h), g);
            }
        });
        row(ui, "prop-rotation", |ui| {
            // It says how much further to turn, and is at nothing again afterwards.
            if let Some((all_the_way, g)) =
                field(ui, "vertices-turn", 0.0, format_of("prop-rotation"))
            {
                let key = id("so far");
                let before: Option<(Gesture, f64)> = ui.data(|d| d.get_temp(key));
                let before = before.filter(|(old, _)| Some(*old) == g);
                let by = all_the_way - before.map_or(0.0, |(_, v)| v);
                if let Some(g) = g {
                    ui.data_mut(|d| d.insert_temp(key, (g, all_the_way)));
                }
                change = Some((turned(middle, by), g));
            }
        });
    }
    if let Some((by, gesture)) = change {
        let commands = moved(at, l, tau, &all, &by);
        if !commands.is_empty() {
            let label = "cmd-path".into();
            edits.push((Command::Batch { label, commands }, gesture));
        }
    }
    if let Some((now, set)) = soft::of_selected(at, l, tau, &st.vertices) {
        row(ui, "prop-feather", |ui| {
            let fmt = Format::plain(0.5).suffix(" px").range(-10_000.0, 10_000.0);
            if let Some((to, gesture)) = field(ui, "vertices-feather", now, fmt) {
                let label = "cmd-mask-soft".into();
                let commands = set(to);
                edits.push((Command::Batch { label, commands }, gesture));
            }
        });
    }
}
