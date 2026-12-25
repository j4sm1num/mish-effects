// SPDX-License-Identifier: GPL-3.0-only
//! The Align panel: lines up the selected layers with the composition or with each other,
//! and spaces them evenly. Layers go by the boxes they show in the composition, turned and
//! scaled as they are; locked layers and layers that draw nothing are left alone.

use crate::handles;
use crate::i18n::tr;
use crate::icons::Icon;
use crate::timeline::Edit;
use crate::widgets;
use crate::widgets::Marks as _;
use egui::Ui;
use mish_core::command::Command;
use mish_core::project::Comp;
use mish_core::{Id, Project, Time};
use std::collections::BTreeMap;

/// Which part of a layer's box is lined up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edge {
    Start,
    Middle,
    End,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum To {
    #[default]
    Comp,
    Selection,
}

/// Left, top, right, bottom in composition pixels.
type Rect = [f64; 4];

fn place(r: &Rect, axis: usize, edge: Edge) -> f64 {
    match edge {
        Edge::Start => r[axis],
        Edge::Middle => (r[axis] + r[axis + 2]) * 0.5,
        Edge::End => r[axis + 2],
    }
}

/// How far each box moves along `axis` to put its `edge` on that of `target`.
fn align(boxes: &[Rect], target: &Rect, axis: usize, edge: Edge) -> Vec<f64> {
    let to = place(target, axis, edge);
    boxes.iter().map(|r| to - place(r, axis, edge)).collect()
}

/// How far each box moves along `axis` for even steps between their `edge`s. The outermost
/// two stay.
fn distribute(boxes: &[Rect], axis: usize, edge: Edge) -> Vec<f64> {
    let at: Vec<f64> = boxes.iter().map(|r| place(r, axis, edge)).collect();
    let mut order: Vec<usize> = (0..at.len()).collect();
    order.sort_by(|a, b| at[*a].total_cmp(&at[*b]));
    let mut out = vec![0.0; at.len()];
    let (Some(first), Some(last)) = (order.first(), order.last()) else {
        return out;
    };
    let step = (at[*last] - at[*first]) / (at.len().max(2) - 1) as f64;
    for (n, i) in order.iter().enumerate() {
        out[*i] = at[*first] + step * n as f64 - at[*i];
    }
    out
}

/// The composition at the current time.
pub struct Scene<'a> {
    pub project: &'a Project,
    pub comp_id: Id,
    pub comp: &'a Comp,
    /// The same with what its expressions give, see [`crate::expressions::drawn`].
    pub drawn: &'a Comp,
    pub t: Time,
}

impl Scene<'_> {
    /// The layers that can be moved, top first, with their boxes.
    pub fn layers(&self, wanted: impl Fn(Id) -> bool) -> Vec<(Id, Rect)> {
        self.comp
            .layers_in_order()
            .filter(|(id, l)| wanted(*id) && !l.switches.lock)
            .filter_map(|(id, _)| {
                Some((id, handles::bounds(self.project, self.drawn, self.t, id)?))
            })
            .collect()
    }

    /// Commands that move the layers by `by` along `axis`. A layer whose parent moves too
    /// is carried along, so it only gets the difference.
    fn moves(&self, layers: &[(Id, Rect)], by: &[f64], axis: usize) -> Vec<Command> {
        let by: BTreeMap<Id, f64> = layers.iter().map(|(id, _)| *id).zip(by.to_vec()).collect();
        let mut out = Vec::new();
        for (id, d) in &by {
            let Some(l) = self.comp.layers.get(id) else {
                continue;
            };
            let mut up = l.parent;
            let mut carried = 0.0;
            while let Some(p) = up {
                if let Some(d) = by.get(&p) {
                    carried = *d;
                    break;
                }
                up = self.comp.layers.get(&p).and_then(|l| l.parent);
            }
            let own = d - carried;
            if own.abs() < 1e-9 {
                continue;
            }
            let mut v = [0.0; 2];
            v[axis] = own;
            out.extend(handles::move_by(
                self.comp_id,
                self.drawn,
                self.t,
                *id,
                l,
                v,
            ));
        }
        out
    }

    pub fn align(&self, layers: &[(Id, Rect)], to: To, axis: usize, edge: Edge) -> Vec<Command> {
        let boxes: Vec<Rect> = layers.iter().map(|(_, r)| *r).collect();
        let s = &self.comp.settings;
        let target = match to {
            To::Comp => [0.0, 0.0, f64::from(s.width), f64::from(s.height)],
            To::Selection => {
                let Some(all) = boxes.iter().copied().reduce(|a, b| {
                    [
                        a[0].min(b[0]),
                        a[1].min(b[1]),
                        a[2].max(b[2]),
                        a[3].max(b[3]),
                    ]
                }) else {
                    return Vec::new();
                };
                all
            }
        };
        self.moves(layers, &align(&boxes, &target, axis, edge), axis)
    }

    pub fn distribute(&self, layers: &[(Id, Rect)], axis: usize, edge: Edge) -> Vec<Command> {
        let boxes: Vec<Rect> = layers.iter().map(|(_, r)| *r).collect();
        self.moves(layers, &distribute(&boxes, axis, edge), axis)
    }
}

const ALIGN: [(Icon, &str, usize, Edge); 6] = [
    (Icon::LayersLeft, "align-left", 0, Edge::Start),
    (Icon::LayersCenter, "align-center", 0, Edge::Middle),
    (Icon::LayersRight, "align-right", 0, Edge::End),
    (Icon::LayersTop, "align-top", 1, Edge::Start),
    (Icon::LayersMiddle, "align-middle", 1, Edge::Middle),
    (Icon::LayersBottom, "align-bottom", 1, Edge::End),
];
const SPREAD: [(Icon, &str, usize, Edge); 6] = [
    (Icon::SpreadLeft, "spread-left", 0, Edge::Start),
    (Icon::SpreadCenter, "spread-center", 0, Edge::Middle),
    (Icon::SpreadRight, "spread-right", 0, Edge::End),
    (Icon::SpreadTop, "spread-top", 1, Edge::Start),
    (Icon::SpreadMiddle, "spread-middle", 1, Edge::Middle),
    (Icon::SpreadBottom, "spread-bottom", 1, Edge::End),
];

/// A row of buttons; the one clicked.
fn buttons(
    ui: &mut Ui,
    set: &[(Icon, &str, usize, Edge); 6],
    enabled: bool,
) -> Option<(usize, Edge)> {
    let mut hit = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for (icon, key, axis, edge) in set {
            let name = tr(key);
            let r = widgets::icon_button_with(ui, *icon, name, enabled, |ui| {
                ui.label(name);
            });
            if r.clicked() {
                hit = Some((*axis, *edge));
            }
        }
    });
    hit
}

/// The panel for the selected `layers`.
pub fn show(ui: &mut Ui, scene: &Scene<'_>, layers: &[(Id, Rect)], edits: &mut Vec<Edit>) {
    let key = egui::Id::unique("align-to");
    let mut to: To = ui.data(|d| d.get_temp(key)).unwrap_or_default();
    let p = widgets::palette(ui);
    let mut done: Option<(&str, Vec<Command>)> = None;
    egui::ScrollArea::vertical()
        .auto_shrink([false, false])
        .show(ui, |ui| {
            egui::Frame::new().inner_margin(8).show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.colored_label(p.text_dim, tr("align-to"));
                    ui.choice_of(&mut to, To::Comp, tr("align-to-comp"));
                    ui.choice_of(&mut to, To::Selection, tr("align-to-selection"));
                });
                ui.add_space(4.0);
                // One layer lines up with the composition, but not with itself.
                let least = if to == To::Comp { 1 } else { 2 };
                if let Some((axis, edge)) = buttons(ui, &ALIGN, layers.len() >= least) {
                    done = Some(("cmd-align-layers", scene.align(layers, to, axis, edge)));
                }
                ui.add_space(8.0);
                ui.colored_label(p.text_dim, tr("align-distribute"));
                ui.add_space(4.0);
                if let Some((axis, edge)) = buttons(ui, &SPREAD, layers.len() >= 3) {
                    done = Some((
                        "cmd-distribute-layers",
                        scene.distribute(layers, axis, edge),
                    ));
                }
            });
            crate::focus::follow(ui);
        });
    ui.data_mut(|d| d.insert_temp(key, to));
    if let Some((label, commands)) = done
        && !commands.is_empty()
    {
        edits.push((
            Command::Batch {
                label: label.into(),
                commands,
            },
            None,
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxes_line_up_on_every_edge() {
        let b = [[10.0, 0.0, 30.0, 10.0], [50.0, 20.0, 60.0, 60.0]];
        let to = [0.0, 0.0, 100.0, 100.0];
        assert_eq!(align(&b, &to, 0, Edge::Start), [-10.0, -50.0]);
        assert_eq!(align(&b, &to, 0, Edge::Middle), [30.0, -5.0]);
        assert_eq!(align(&b, &to, 1, Edge::End), [90.0, 40.0]);
    }

    #[test]
    fn steps_become_even_and_the_ends_stay() {
        // Out of order, with different sizes.
        let b = [
            [90.0, 0.0, 100.0, 1.0],
            [0.0, 0.0, 10.0, 1.0],
            [10.0, 0.0, 40.0, 1.0],
        ];
        assert_eq!(distribute(&b, 0, Edge::Start), [0.0, 0.0, 35.0]);
        assert_eq!(distribute(&b, 0, Edge::Middle), [0.0, 0.0, 25.0]);
        assert!(distribute(&[], 0, Edge::Start).is_empty());
        assert_eq!(distribute(&b[..1], 0, Edge::Start), [0.0]);
    }
}
