// SPDX-License-Identifier: GPL-3.0-only
//! Tint: how light a pixel is decides where between two colours it lies.

use crate::{Category, Description, Param, ParamKind, Pass, same};

pub static TINT: Description = Description {
    id: "tint",
    category: Category::Color,
    params: &[
        Param::new(
            "black",
            ParamKind::Color {
                default: [0.0, 0.0, 0.0, 1.0],
            },
        ),
        Param::new("white", ParamKind::Color { default: [1.0; 4] }),
        Param::percent("amount", 100.0),
    ],
    shader: include_str!("shaders/tint.wgsl"),
    covers: same,
    reads: same,
    passes: |v, _| {
        if v.number("amount") == 0.0 {
            return Vec::new();
        }
        vec![Pass::new("fs_tint")]
    },
};
