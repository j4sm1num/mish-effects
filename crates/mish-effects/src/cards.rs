// SPDX-License-Identifier: GPL-3.0-only
//! A transition: the layer is cut into cards that turn round, one after the other.

use crate::wipes::{COMPLETION, begun};
use crate::{Area, Category, Description, Input, PLACE, Param, ParamKind, Pass, Picture, Values};
use crate::{Unit, grown};

const WAYS: &[&str] = &["right", "left", "down", "up", "random"];

const fn cards(id: &'static str, default: f64) -> Param {
    Param::number(id, default, [1.0, 200.0], [1.0, 40.0])
}

/// A card is this much of the layer, across and down in the picture.
fn card(v: &Values) -> [f64; 2] {
    let [_, across, down] = v.layer();
    let many = ["columns", "rows"].map(|id| v.number(id).round().max(1.0));
    [0, 1].map(|i| (across[i] / many[0]).abs() + (down[i] / many[1]).abs())
}

/// On their back is nothing, or another layer.
pub static CARDS: Description = Description {
    id: "cards",
    category: Category::Transition,
    params: &[
        COMPLETION,
        cards("columns", 8.0),
        cards("rows", 5.0),
        Param::new(
            "turn",
            ParamKind::Menu {
                default: 0,
                items: WAYS,
            },
        ),
        Param::new(
            "order",
            ParamKind::Menu {
                default: 0,
                items: WAYS,
            },
        ),
        // How much of the time each of them takes.
        Param::of("together", Unit::Percent, 50.0, [1.0, 100.0], [1.0, 100.0]),
        Param::percent("perspective", 50.0),
        Param::percent("shade", 40.0),
        Param::new("back", ParamKind::Layer),
        PLACE,
        Param::number("seed", 0.0, [0.0, 100_000.0], [0.0, 1000.0]),
    ],
    shader: concat!(
        include_str!("shaders/smooth_noise.wgsl"),
        include_str!("shaders/turns.wgsl"),
        include_str!("shaders/cards.wgsl")
    ),
    // The edge that comes to the front gets twice as long at most.
    covers: |v, area: Area| grown(area, card(v).map(|n| 0.5 * n * v.number("perspective"))),
    reads: |v, area| grown(area, card(v)),
    passes: |v, _: &Picture| {
        begun(v, |_| {
            let (inputs, back) = match v.other() {
                Some(_) => (vec![Input::Source, Input::Layer], 1.0),
                None => (vec![Input::Source], 0.0),
            };
            Pass {
                inputs,
                numbers: [back, 0.0, 0.0, 0.0],
                work: 4.0,
                ..Pass::new("fs_cards")
            }
        })
    },
};
