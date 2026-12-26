// SPDX-License-Identifier: GPL-3.0-only
//! Colour schemes that people know from editors and terminals, on our panels. The colours are
//! those their authors published (all under the MIT licence):
//!
//! - Catppuccin, <https://github.com/catppuccin/catppuccin>
//! - Tokyo Night, <https://github.com/folke/tokyonight.nvim>
//! - Dracula, <https://github.com/dracula/dracula-theme>
//! - Nord, <https://github.com/nordtheme/nord>
//! - One Dark, <https://github.com/atom/atom/tree/master/packages/one-dark-ui>
//! - Gruvbox, <https://github.com/morhetz/gruvbox>
//! - Rosé Pine, <https://github.com/rose-pine/rose-pine-theme>
//! - Kanagawa, <https://github.com/rebelot/kanagawa.nvim>
//!
//! Editors have one ground and large text; here small text lies on five. Where a colour of
//! theirs cannot be read on all of them, it is made lighter or darker until the test of
//! contrast in `theme.rs` passes: mostly secondary text, and the light schemes.

use super::{DARK, Palette};
use egui::Color32;

pub(super) const fn rgb(hex: u32) -> Color32 {
    Color32::from_rgb((hex >> 16) as u8, (hex >> 8) as u8, hex as u8)
}

/// The accent at 14 %, for the ground of a selected row.
pub(super) const fn faint(hex: u32) -> Color32 {
    const A: u32 = 36;
    const fn part(v: u32) -> u8 {
        ((v & 0xFF) * A / 255) as u8
    }
    Color32::from_rgba_premultiplied(part(hex >> 16), part(hex >> 8), part(hex), A as u8)
}

pub(super) const CATPPUCCIN_MOCHA: Palette = Palette {
    base: rgb(0x11111B),
    panel: rgb(0x1E1E2E),
    raised: rgb(0x292A3D),
    hover: rgb(0x313244),
    pressed: rgb(0x3C3E53),
    line: rgb(0x2A2B3C),
    text: rgb(0xCDD6F4),
    text_dim: rgb(0xA6ADC8),
    text_faint: rgb(0x7F849C),
    row_alt: rgb(0x232434),
    accent: rgb(0xCBA6F7),
    selected: faint(0xCBA6F7),
    warn: rgb(0xF9E2AF),
    error: rgb(0xF38BA8),
    main: rgb(0xCBA6F7),
    ..DARK
};

pub(super) const CATPPUCCIN_MACCHIATO: Palette = Palette {
    base: rgb(0x181926),
    panel: rgb(0x24273A),
    raised: rgb(0x2E3248),
    hover: rgb(0x363A4F),
    pressed: rgb(0x43475E),
    line: rgb(0x303449),
    text: rgb(0xCAD3F5),
    text_dim: rgb(0xB0B8D8),
    text_faint: rgb(0x8087A2),
    row_alt: rgb(0x292C41),
    accent: rgb(0xC6A0F6),
    selected: faint(0xC6A0F6),
    warn: rgb(0xEED49F),
    error: rgb(0xED8796),
    main: rgb(0xC6A0F6),
    ..DARK
};

pub(super) const CATPPUCCIN_LATTE: Palette = Palette {
    light: true,
    base: rgb(0xDCE0E8),
    panel: rgb(0xEFF1F5),
    raised: rgb(0xE2E5EC),
    hover: rgb(0xD6DAE3),
    pressed: rgb(0xC6CAD6),
    line: rgb(0xCCD0DA),
    text: rgb(0x303348),
    text_dim: rgb(0x505369),
    text_faint: rgb(0x7C7F93),
    row_alt: rgb(0xE8EBF1),
    accent: rgb(0x7326D3),
    selected: faint(0x7326D3),
    warn: rgb(0x7F4A00),
    error: rgb(0xB80C33),
    main: rgb(0xB7A0F5),
};

pub(super) const TOKYO_NIGHT: Palette = Palette {
    base: rgb(0x16161E),
    panel: rgb(0x1A1B26),
    raised: rgb(0x24283B),
    hover: rgb(0x292E42),
    pressed: rgb(0x363C58),
    line: rgb(0x24273A),
    text: rgb(0xC0CAF5),
    text_dim: rgb(0xA9B1D6),
    text_faint: rgb(0x6F789F),
    row_alt: rgb(0x1E202E),
    accent: rgb(0x7AA2F7),
    selected: faint(0x7AA2F7),
    warn: rgb(0xE0AF68),
    error: rgb(0xF7768E),
    main: rgb(0x7AA2F7),
    ..DARK
};

pub(super) const TOKYO_NIGHT_STORM: Palette = Palette {
    base: rgb(0x1F2335),
    panel: rgb(0x24283B),
    raised: rgb(0x2C3148),
    hover: rgb(0x323851),
    pressed: rgb(0x3F4668),
    line: rgb(0x2E334B),
    text: rgb(0xC8D1F8),
    text_dim: rgb(0xAEB6DC),
    text_faint: rgb(0x7B84AC),
    row_alt: rgb(0x282D42),
    accent: rgb(0x7DCFFF),
    selected: faint(0x7DCFFF),
    warn: rgb(0xE0AF68),
    error: rgb(0xF98A9F),
    main: rgb(0x7DCFFF),
    ..DARK
};

pub(super) const DRACULA: Palette = Palette {
    base: rgb(0x21222C),
    panel: rgb(0x282A36),
    raised: rgb(0x323442),
    hover: rgb(0x383A4A),
    pressed: rgb(0x484B60),
    line: rgb(0x343746),
    text: rgb(0xF8F8F2),
    text_dim: rgb(0xBDC3DC),
    text_faint: rgb(0x7F8BB5),
    row_alt: rgb(0x2D2F3D),
    accent: rgb(0xBD93F9),
    selected: faint(0xBD93F9),
    warn: rgb(0xF1FA8C),
    error: rgb(0xFF7777),
    main: rgb(0xBD93F9),
    ..DARK
};

pub(super) const NORD: Palette = Palette {
    base: rgb(0x272C36),
    panel: rgb(0x2E3440),
    raised: rgb(0x373E4C),
    hover: rgb(0x3B4252),
    pressed: rgb(0x4C566A),
    line: rgb(0x3B4252),
    text: rgb(0xECEFF4),
    text_dim: rgb(0xC3CBD9),
    text_faint: rgb(0x8792A8),
    row_alt: rgb(0x323947),
    accent: rgb(0x88C0D0),
    selected: faint(0x88C0D0),
    warn: rgb(0xEBCB8B),
    error: rgb(0xE8949B),
    main: rgb(0x88C0D0),
    ..DARK
};

pub(super) const ONE_DARK: Palette = Palette {
    base: rgb(0x21252B),
    panel: rgb(0x282C34),
    raised: rgb(0x31363F),
    hover: rgb(0x383E49),
    pressed: rgb(0x464D5B),
    line: rgb(0x333842),
    text: rgb(0xDCDFE4),
    text_dim: rgb(0xABB2BF),
    text_faint: rgb(0x7F8794),
    row_alt: rgb(0x2D313A),
    accent: rgb(0x61AFEF),
    selected: faint(0x61AFEF),
    warn: rgb(0xE5C07B),
    error: rgb(0xEB8088),
    main: rgb(0x61AFEF),
    ..DARK
};

pub(super) const GRUVBOX_DARK: Palette = Palette {
    base: rgb(0x1D2021),
    panel: rgb(0x282828),
    raised: rgb(0x32302F),
    hover: rgb(0x3C3836),
    pressed: rgb(0x504945),
    line: rgb(0x3C3836),
    text: rgb(0xEBDBB2),
    text_dim: rgb(0xBDAE93),
    text_faint: rgb(0x928374),
    row_alt: rgb(0x2D2C2B),
    accent: rgb(0xFABD2F),
    selected: faint(0xFABD2F),
    warn: rgb(0xFE9A3C),
    error: rgb(0xFB7A6B),
    main: rgb(0xFABD2F),
    ..DARK
};

pub(super) const GRUVBOX_LIGHT: Palette = Palette {
    light: true,
    base: rgb(0xEBDBB2),
    panel: rgb(0xFBF1C7),
    raised: rgb(0xF2E5BC),
    hover: rgb(0xE6D6AE),
    pressed: rgb(0xD5C4A1),
    line: rgb(0xDDCCA5),
    text: rgb(0x282828),
    text_dim: rgb(0x504945),
    text_faint: rgb(0x7C6F64),
    row_alt: rgb(0xF6EBC0),
    accent: rgb(0x005A6C),
    selected: faint(0x005A6C),
    warn: rgb(0x8A3A02),
    error: rgb(0x9D0006),
    main: rgb(0xD9A63A),
};

pub(super) const ROSE_PINE: Palette = Palette {
    base: rgb(0x191724),
    panel: rgb(0x1F1D2E),
    raised: rgb(0x26233A),
    hover: rgb(0x312E47),
    pressed: rgb(0x403D52),
    line: rgb(0x2A273F),
    text: rgb(0xE0DEF4),
    text_dim: rgb(0xAEA9C8),
    text_faint: rgb(0x7E7A9A),
    row_alt: rgb(0x232135),
    accent: rgb(0xC4A7E7),
    selected: faint(0xC4A7E7),
    warn: rgb(0xF6C177),
    error: rgb(0xEB6F92),
    main: rgb(0xC4A7E7),
    ..DARK
};

pub(super) const KANAGAWA: Palette = Palette {
    base: rgb(0x16161D),
    panel: rgb(0x1F1F28),
    raised: rgb(0x2A2A37),
    hover: rgb(0x32323F),
    pressed: rgb(0x45455A),
    line: rgb(0x2A2A37),
    text: rgb(0xDCD7BA),
    text_dim: rgb(0xB5B09A),
    text_faint: rgb(0x7F7C75),
    row_alt: rgb(0x242430),
    accent: rgb(0x7FB4CA),
    selected: faint(0x7FB4CA),
    warn: rgb(0xE6C384),
    error: rgb(0xFF6B70),
    main: rgb(0x7FB4CA),
    ..DARK
};
