// SPDX-License-Identifier: GPL-3.0-only
//! Values that expressions read: a slider, a check mark, a colour and so on. They change
//! nothing in the picture, so they never run.

use crate::{Category, Description, Param, ParamKind, Unit, same};

const fn control(id: &'static str, params: &'static [Param]) -> Description {
    Description {
        id,
        category: Category::Control,
        params,
        shader: "",
        covers: same,
        reads: same,
        passes: |_, _| Vec::new(),
    }
}

pub static ANGLE: Description = control(
    "angle_control",
    &[Param::new("angle", ParamKind::Angle { default: 0.0 })],
);

pub static CHECKBOX: Description = control(
    "checkbox_control",
    &[Param::new("checkbox", ParamKind::Switch { default: false })],
);

pub static COLOR: Description = control(
    "color_control",
    &[Param::new(
        "color",
        ParamKind::Color {
            default: [1.0, 0.0, 0.0, 1.0],
        },
    )],
);

pub static MENU: Description = control(
    "dropdown_menu_control",
    &[
        Param::new(
            "menu",
            ParamKind::Choice {
                default: 0,
                names: "items",
            },
        ),
        Param::new("items", ParamKind::Names { default: "1\n2\n3" }),
    ],
);

pub static LAYER: Description = control("layer_control", &[Param::new("layer", ParamKind::Layer)]);

pub static POINT: Description = control(
    "point_control",
    &[Param::new(
        "point",
        ParamKind::Point {
            default: [0.5, 0.5],
        },
    )],
);

pub static SLIDER: Description = control(
    "slider_control",
    &[Param::new(
        "slider",
        ParamKind::Number {
            default: 0.0,
            range: [-1e6, 1e6],
            slider: [0.0, 100.0],
            unit: Unit::None,
        },
    )],
);
