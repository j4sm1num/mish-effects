// SPDX-License-Identifier: GPL-3.0-only
//! Effects on the colours of a layer, each pixel for itself.

use crate::{Category, Description, Input, Param, ParamKind, Pass, Unit, same};

/// Percent from 0 to 100 on the slider, and beyond by typing.
const fn level(id: &'static str, default: f64) -> Param {
    Param::new(
        id,
        ParamKind::Number {
            default,
            range: [-400.0, 400.0],
            slider: [0.0, 100.0],
            unit: Unit::Percent,
        },
    )
}

const GAMMA: Param = Param::number("gamma", 1.0, [0.01, 100.0], [0.1, 4.0]);

/// Shifts the colours of the dark, the middle and the light parts.
pub static COLOR_BALANCE: Description = Description {
    id: "color_balance",
    category: Category::Color,
    params: &[
        Param::signed("shadow_red"),
        Param::signed("shadow_green"),
        Param::signed("shadow_blue"),
        Param::signed("middle_red"),
        Param::signed("middle_green"),
        Param::signed("middle_blue"),
        Param::signed("light_red"),
        Param::signed("light_green"),
        Param::signed("light_blue"),
        Param::new("keep_light", ParamKind::Switch { default: true }),
    ],
    shader: include_str!("shaders/color_balance.wgsl"),
    covers: same,
    reads: same,
    passes: |v, _| {
        let shifts = COLOR_BALANCE.params.iter().take(9);
        if shifts.into_iter().all(|p| v.number(p.id) == 0.0) {
            return Vec::new();
        }
        vec![Pass::new("fs_color_balance")]
    },
};

/// A curve for all colours, one for each and one for alpha.
pub static CURVES: Description = Description {
    id: "curves",
    category: Category::Color,
    params: &[
        Param::new("all", ParamKind::Curve),
        Param::new("red", ParamKind::Curve),
        Param::new("green", ParamKind::Curve),
        Param::new("blue", ParamKind::Curve),
        Param::new("alpha", ParamKind::Curve),
    ],
    shader: include_str!("shaders/curves.wgsl"),
    covers: same,
    reads: same,
    passes: |v, _| {
        if CURVES.params.iter().all(|p| v.is_straight(p.id)) {
            return Vec::new();
        }
        vec![Pass {
            work: 3.0,
            ..Pass::new("fs_curves")
        }]
    },
};

/// More or less light, in stops.
pub static EXPOSURE: Description = Description {
    id: "exposure",
    category: Category::Color,
    params: &[
        Param::number("stops", 0.0, [-20.0, 20.0], [-5.0, 5.0]),
        Param::number("offset", 0.0, [-10.0, 10.0], [-0.5, 0.5]),
        GAMMA,
    ],
    shader: include_str!("shaders/exposure.wgsl"),
    covers: same,
    reads: same,
    passes: |v, _| {
        if v.number("stops") == 0.0 && v.number("offset") == 0.0 && v.number("gamma") == 1.0 {
            return Vec::new();
        }
        vec![Pass::new("fs_exposure")]
    },
};

/// Turns the hues, and makes colours stronger or lighter, all or those of one hue.
pub static HUE_SATURATION: Description = Description {
    id: "hue_saturation",
    category: Category::Color,
    params: &[
        Param::new(
            "range",
            ParamKind::Menu {
                default: 0,
                items: &[
                    "all", "reds", "yellows", "greens", "cyans", "blues", "magentas",
                ],
            },
        ),
        Param::new(
            "hue",
            ParamKind::Number {
                default: 0.0,
                range: [-36_000.0, 36_000.0],
                slider: [-180.0, 180.0],
                unit: Unit::Degrees,
            },
        ),
        Param::new(
            "saturation",
            ParamKind::Number {
                default: 0.0,
                range: [-100.0, 1000.0],
                slider: [-100.0, 100.0],
                unit: Unit::Percent,
            },
        ),
        Param::signed("lightness"),
        Param::new("colorize", ParamKind::Switch { default: false }),
    ],
    shader: include_str!("shaders/hue_saturation.wgsl"),
    covers: same,
    reads: same,
    passes: |v, _| {
        if ["hue", "saturation", "lightness"]
            .iter()
            .all(|p| v.number(p) == 0.0)
            && !v.is_on("colorize")
        {
            return Vec::new();
        }
        vec![Pass::new("fs_hue_saturation")]
    },
};

/// Where black and white are, and what they become.
pub static LEVELS: Description = Description {
    id: "levels",
    category: Category::Color,
    params: &[
        Param::new(
            "channel",
            ParamKind::Menu {
                default: 0,
                items: &["all", "red", "green", "blue", "alpha"],
            },
        ),
        level("black", 0.0),
        level("white", 100.0),
        GAMMA,
        level("out_black", 0.0),
        level("out_white", 100.0),
        Param::new("clip_black", ParamKind::Switch { default: true }),
        Param::new("clip_white", ParamKind::Switch { default: false }),
    ],
    shader: include_str!("shaders/levels.wgsl"),
    covers: same,
    reads: same,
    passes: |v, _| {
        let usual = [("black", 0.0), ("white", 1.0), ("gamma", 1.0)];
        let out = [("out_black", 0.0), ("out_white", 1.0)];
        let same = |(p, n): &(&str, f64)| v.number(p) == *n;
        // Clipping white is something by itself, below black there is hardly ever anything.
        if usual.iter().chain(&out).all(same) && !v.is_on("clip_white") {
            return Vec::new();
        }
        vec![Pass::new("fs_levels")]
    },
};

/// The colour table of a file.
pub static LUT: Description = Description {
    id: "lut",
    category: Category::Color,
    params: &[
        Param::new("file", ParamKind::File),
        Param::percent("amount", 100.0),
    ],
    shader: include_str!("shaders/lut.wgsl"),
    covers: same,
    reads: same,
    passes: |v, _| {
        if v.file().is_none() || v.number("amount") == 0.0 {
            return Vec::new();
        }
        vec![
            Pass::new("fs_before"),
            Pass {
                inputs: vec![Input::Pass(0)],
                work: 2.0,
                table: true,
                ..Pass::new("table")
            },
            Pass {
                inputs: vec![Input::Source, Input::Pass(1)],
                ..Pass::new("fs_after")
            },
        ]
    },
};

/// A coloured glass in front of the lens.
pub static PHOTO_FILTER: Description = Description {
    id: "photo_filter",
    category: Category::Color,
    params: &[
        Param::new(
            "color",
            ParamKind::Color {
                default: [0.95, 0.6, 0.2, 1.0],
            },
        ),
        Param::percent("density", 25.0),
        Param::new("keep_light", ParamKind::Switch { default: true }),
    ],
    shader: include_str!("shaders/photo_filter.wgsl"),
    covers: same,
    reads: same,
    passes: |v, _| {
        if v.number("density") == 0.0 {
            return Vec::new();
        }
        vec![Pass::new("fs_photo_filter")]
    },
};

/// How light a pixel is decides where between three colours it lies.
pub static TRITONE: Description = Description {
    id: "tritone",
    category: Category::Color,
    params: &[
        Param::new(
            "shadows",
            ParamKind::Color {
                default: [0.0, 0.0, 0.0, 1.0],
            },
        ),
        Param::new(
            "middle",
            ParamKind::Color {
                default: [0.5, 0.38, 0.27, 1.0],
            },
        ),
        Param::new(
            "highlights",
            ParamKind::Color {
                default: [1.0, 1.0, 1.0, 1.0],
            },
        ),
        Param::percent("amount", 100.0),
    ],
    shader: include_str!("shaders/tritone.wgsl"),
    covers: same,
    reads: same,
    passes: |v, _| {
        if v.number("amount") == 0.0 {
            return Vec::new();
        }
        vec![Pass::new("fs_tritone")]
    },
};
