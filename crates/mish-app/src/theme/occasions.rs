// SPDX-License-Identifier: GPL-3.0-only
//! Themes of our own that are not neutral: for holidays, for pride and feminism, and loud ones with hard corners, thick
//! lines and tabs like printed labels. Their drawings are in `decor.rs`. Around the image they
//! are grey like all others, and their text passes the same test of contrast.

use super::schemes::{faint, rgb};
use super::{DARK, Palette};

/// Fir green and candlelight.
pub(super) const NEW_YEAR: Palette = Palette {
    base: rgb(0x0B1A14),
    panel: rgb(0x10241C),
    raised: rgb(0x183127),
    hover: rgb(0x1F3C30),
    pressed: rgb(0x2A4E3F),
    line: rgb(0x1D382D),
    text: rgb(0xF3EFE0),
    text_dim: rgb(0xB9C7B4),
    text_faint: rgb(0x7C917F),
    row_alt: rgb(0x132A21),
    accent: rgb(0xE8B84A),
    selected: faint(0xE8B84A),
    warn: rgb(0xF2D27A),
    error: rgb(0xFF8A7A),
    main: rgb(0xE8B84A),
    ..DARK
};

/// Rose paper and wine.
pub(super) const VALENTINE: Palette = Palette {
    light: true,
    base: rgb(0xF3D3DA),
    panel: rgb(0xFCEBEE),
    raised: rgb(0xF7DEE3),
    hover: rgb(0xF0CDD6),
    pressed: rgb(0xE4B6C2),
    line: rgb(0xEBC6CF),
    text: rgb(0x3B0D1C),
    text_dim: rgb(0x6E2F43),
    text_faint: rgb(0xA06678),
    row_alt: rgb(0xF8E3E8),
    accent: rgb(0xA80F3C),
    selected: faint(0xA80F3C),
    warn: rgb(0x7A4300),
    error: rgb(0xA5160B),
    main: rgb(0xFF7F9E),
};

/// The flowers of the 8th of March.
pub(super) const MIMOSA: Palette = Palette {
    light: true,
    base: rgb(0xE4E6C4),
    panel: rgb(0xF6F6E2),
    raised: rgb(0xECEDD1),
    hover: rgb(0xE0E3BD),
    pressed: rgb(0xCED3A2),
    line: rgb(0xD6DAB0),
    text: rgb(0x23290F),
    text_dim: rgb(0x4A5229),
    text_faint: rgb(0x777F52),
    row_alt: rgb(0xF0F1D8),
    accent: rgb(0x3D6212),
    selected: faint(0x3D6212),
    warn: rgb(0x7A4600),
    error: rgb(0xA3221A),
    main: rgb(0xFFD23B),
};

/// A violet night and a pumpkin.
pub(super) const HALLOWEEN: Palette = Palette {
    base: rgb(0x0D0812),
    panel: rgb(0x17101F),
    raised: rgb(0x22182D),
    hover: rgb(0x2C1F3A),
    pressed: rgb(0x3B2B4D),
    line: rgb(0x271C33),
    text: rgb(0xF6E9DA),
    text_dim: rgb(0xBCA9C9),
    text_faint: rgb(0x86759A),
    row_alt: rgb(0x1B1325),
    accent: rgb(0xFF8A1F),
    selected: faint(0xFF8A1F),
    warn: rgb(0xF5D04A),
    error: rgb(0xFF7A6E),
    main: rgb(0xFF8A1F),
    ..DARK
};

/// Red lacquer and gold.
pub(super) const LUNAR_NEW_YEAR: Palette = Palette {
    base: rgb(0x2A0608),
    panel: rgb(0x3A0A0D),
    raised: rgb(0x4A1014),
    hover: rgb(0x56161A),
    pressed: rgb(0x6C2024),
    line: rgb(0x561519),
    text: rgb(0xFFF0D2),
    text_dim: rgb(0xE0BE9C),
    text_faint: rgb(0xB08070),
    row_alt: rgb(0x420D10),
    accent: rgb(0xF7C548),
    selected: faint(0xF7C548),
    warn: rgb(0xFFD98A),
    error: rgb(0xFFA596),
    main: rgb(0xF7C548),
    ..DARK
};

/// The night blue of the flag with the red and white of Pirot carpets.
pub(super) const SERBIA: Palette = Palette {
    base: rgb(0x10152A),
    panel: rgb(0x171E38),
    raised: rgb(0x212A4A),
    hover: rgb(0x2A3558),
    pressed: rgb(0x394672),
    line: rgb(0x263054),
    text: rgb(0xF7F1E4),
    text_dim: rgb(0xBCC3DC),
    text_faint: rgb(0x838DB4),
    row_alt: rgb(0x1B2341),
    accent: rgb(0xFF8A8F),
    selected: faint(0xFF8A8F),
    warn: rgb(0xF0C05A),
    error: rgb(0xFFA45C),
    main: rgb(0xFF7C82),
    ..DARK
};

/// Green and white, like the flag.
pub(super) const PAKISTAN: Palette = Palette {
    light: true,
    base: rgb(0xD9E8DD),
    panel: rgb(0xF3F9F4),
    raised: rgb(0xE6F0E8),
    hover: rgb(0xD6E6DA),
    pressed: rgb(0xBFD6C6),
    line: rgb(0xC9DDCF),
    text: rgb(0x06281A),
    text_dim: rgb(0x335A46),
    text_faint: rgb(0x64866F),
    row_alt: rgb(0xEBF4ED),
    accent: rgb(0x01592B),
    selected: faint(0x01592B),
    warn: rgb(0x6F4700),
    error: rgb(0xA3221A),
    main: rgb(0x6FCF97),
};

/// Sandalwood paper, navy ink and saffron.
pub(super) const INDIA: Palette = Palette {
    light: true,
    base: rgb(0xF5E2C6),
    panel: rgb(0xFFF8EE),
    raised: rgb(0xFAECD7),
    hover: rgb(0xF2DFC2),
    pressed: rgb(0xE5CBA2),
    line: rgb(0xEBD6B4),
    text: rgb(0x2B1A0A),
    text_dim: rgb(0x5F452B),
    text_faint: rgb(0x937555),
    row_alt: rgb(0xFDF1E0),
    accent: rgb(0x1B2F8A),
    selected: faint(0x1B2F8A),
    warn: rgb(0x7A4200),
    error: rgb(0xA5160B),
    main: rgb(0xFF9933),
};

/// Blue and yellow, like the flag.
pub(super) const UKRAINE: Palette = Palette {
    base: rgb(0x0F2C4D),
    panel: rgb(0x0E3468),
    raised: rgb(0x144079),
    hover: rgb(0x194A89),
    pressed: rgb(0x235CA5),
    line: rgb(0x1B4B86),
    text: rgb(0xF7FAFF),
    text_dim: rgb(0xC9DAF2),
    text_faint: rgb(0x8FB0DC),
    row_alt: rgb(0x113A71),
    accent: rgb(0xFFD500),
    selected: faint(0xFFD500),
    warn: rgb(0xFFC46B),
    error: rgb(0xFFB3A8),
    main: rgb(0xFFD500),
    ..DARK
};

/// Quiet, so that the rainbow is the only thing that is loud.
pub(super) const PRIDE: Palette = Palette {
    base: rgb(0x17151D),
    panel: rgb(0x201D29),
    raised: rgb(0x2B2737),
    hover: rgb(0x352F44),
    pressed: rgb(0x443D57),
    line: rgb(0x2E2A3B),
    text: rgb(0xF6F3FA),
    text_dim: rgb(0xBDB6CC),
    text_faint: rgb(0x857D98),
    row_alt: rgb(0x24212E),
    accent: rgb(0xFFC83D),
    selected: faint(0xFFC83D),
    warn: rgb(0xFF9F5A),
    error: rgb(0xFF8597),
    main: rgb(0xFFC83D),
    ..DARK
};

/// A sunset, from orange to rose.
pub(super) const LESBIAN: Palette = Palette {
    light: true,
    base: rgb(0xF7D9CB),
    panel: rgb(0xFFF4EF),
    raised: rgb(0xFBE6DC),
    hover: rgb(0xF4D5C6),
    pressed: rgb(0xE8BFAC),
    line: rgb(0xEDCDBD),
    text: rgb(0x35101F),
    text_dim: rgb(0x6A3347),
    text_faint: rgb(0x9F6B78),
    row_alt: rgb(0xFDEDE6),
    accent: rgb(0xA30262),
    selected: faint(0xA30262),
    warn: rgb(0x7A4000),
    error: rgb(0xA5200B),
    main: rgb(0xFF9A56),
};

/// Sea green and indigo.
pub(super) const GAY: Palette = Palette {
    base: rgb(0x0A2422),
    panel: rgb(0x0E302D),
    raised: rgb(0x173F3B),
    hover: rgb(0x1D4B46),
    pressed: rgb(0x28605A),
    line: rgb(0x1A4641),
    text: rgb(0xEAFBF6),
    text_dim: rgb(0xAED0C8),
    text_faint: rgb(0x76A299),
    row_alt: rgb(0x12372F),
    accent: rgb(0x4FE3C1),
    selected: faint(0x4FE3C1),
    warn: rgb(0xF2D07A),
    error: rgb(0xFF9C92),
    main: rgb(0x4FE3C1),
    ..DARK
};

/// Pink and blue, and the violet where they meet.
pub(super) const BISEXUAL: Palette = Palette {
    base: rgb(0x17102C),
    panel: rgb(0x20173C),
    raised: rgb(0x2C204F),
    hover: rgb(0x36285F),
    pressed: rgb(0x473579),
    line: rgb(0x30245A),
    text: rgb(0xF6EFFF),
    text_dim: rgb(0xC3B4E2),
    text_faint: rgb(0x8E7DB8),
    row_alt: rgb(0x251B45),
    accent: rgb(0xFF7ABF),
    selected: faint(0xFF7ABF),
    warn: rgb(0xF5CC6A),
    error: rgb(0xFF9B7D),
    main: rgb(0xFF7ABF),
    ..DARK
};

/// Light blue, pink and white.
pub(super) const TRANSGENDER: Palette = Palette {
    light: true,
    base: rgb(0xCFE8F5),
    panel: rgb(0xF4FBFF),
    raised: rgb(0xE2F2FA),
    hover: rgb(0xD0E7F3),
    pressed: rgb(0xB3D6E8),
    line: rgb(0xC2DFED),
    text: rgb(0x0D2B3A),
    text_dim: rgb(0x34586B),
    text_faint: rgb(0x64889B),
    row_alt: rgb(0xEAF6FC),
    accent: rgb(0x9C2A55),
    selected: faint(0x9C2A55),
    warn: rgb(0x704300),
    error: rgb(0xA31F12),
    main: rgb(0xF5A9B8),
};

/// Pink, yellow and cyan on warm paper.
pub(super) const PANSEXUAL: Palette = Palette {
    light: true,
    base: rgb(0xFCEDB4),
    panel: rgb(0xFFFBE8),
    raised: rgb(0xFDF3CC),
    hover: rgb(0xF7E6A6),
    pressed: rgb(0xEAD37F),
    line: rgb(0xF0DD96),
    text: rgb(0x2E1524),
    text_dim: rgb(0x633E50),
    text_faint: rgb(0x967078),
    row_alt: rgb(0xFEF6D8),
    accent: rgb(0xA80058),
    selected: faint(0xA80058),
    warn: rgb(0x744300),
    error: rgb(0xA5200B),
    main: rgb(0x4CC2FF),
};

/// Yellow, white and violet on black.
pub(super) const NONBINARY: Palette = Palette {
    base: rgb(0x1A171F),
    panel: rgb(0x25212C),
    raised: rgb(0x312C3A),
    hover: rgb(0x3B3547),
    pressed: rgb(0x4C445B),
    line: rgb(0x353041),
    text: rgb(0xF8F6FB),
    text_dim: rgb(0xC4BCD1),
    text_faint: rgb(0x8D839E),
    row_alt: rgb(0x2A2632),
    accent: rgb(0xFCF434),
    selected: faint(0xFCF434),
    warn: rgb(0xFFB25E),
    error: rgb(0xFF9097),
    main: rgb(0xFCF434),
    ..DARK
};

/// Black, grey and violet.
pub(super) const ASEXUAL: Palette = Palette {
    base: rgb(0x111113),
    panel: rgb(0x1B1B1E),
    raised: rgb(0x27272B),
    hover: rgb(0x313136),
    pressed: rgb(0x414148),
    line: rgb(0x2C2C31),
    text: rgb(0xF2F0F4),
    text_dim: rgb(0xB6B2BB),
    text_faint: rgb(0x807C86),
    row_alt: rgb(0x202024),
    accent: rgb(0xD9A0E6),
    selected: faint(0xD9A0E6),
    warn: rgb(0xEBC46A),
    error: rgb(0xFF8A84),
    main: rgb(0xD9A0E6),
    ..DARK
};

/// The violet, white and green of the suffragettes.
pub(super) const FEMINISM: Palette = Palette {
    light: true,
    base: rgb(0xE4DAF0),
    panel: rgb(0xF9F6FD),
    raised: rgb(0xEEE7F6),
    hover: rgb(0xE2D7EF),
    pressed: rgb(0xCDBEE0),
    line: rgb(0xD7CAE7),
    text: rgb(0x24103A),
    text_dim: rgb(0x523D6B),
    text_faint: rgb(0x826E9A),
    row_alt: rgb(0xF3EEFA),
    accent: rgb(0x5B2A86),
    selected: faint(0x5B2A86),
    warn: rgb(0x6F4500),
    error: rgb(0xA3221A),
    main: rgb(0x7CCB98),
};

/// A photocopied fanzine: newsprint, black toner and one pink ink.
pub(super) const ZINE: Palette = Palette {
    light: true,
    base: rgb(0xCFCBC0),
    panel: rgb(0xEDEAE0),
    raised: rgb(0xDEDACE),
    hover: rgb(0xD3CEC0),
    pressed: rgb(0xBDB7A7),
    line: rgb(0x1A1A1A),
    text: rgb(0x0A0A0A),
    text_dim: rgb(0x3A3A38),
    text_faint: rgb(0x77746A),
    row_alt: rgb(0xE4E0D5),
    accent: rgb(0x9B0050),
    selected: faint(0x9B0050),
    warn: rgb(0x6B4300),
    error: rgb(0x9A1212),
    main: rgb(0xFF5CAB),
};

/// Black leather, red tartan and yellow plastic.
pub(super) const SAFETY_PIN: Palette = Palette {
    base: rgb(0x000000),
    panel: rgb(0x120A0A),
    raised: rgb(0x211212),
    hover: rgb(0x2C1717),
    pressed: rgb(0x3E2020),
    line: rgb(0x5A1414),
    text: rgb(0xF7F1E3),
    text_dim: rgb(0xC4B3A6),
    text_faint: rgb(0x8F7C73),
    row_alt: rgb(0x190D0D),
    accent: rgb(0xFFD400),
    selected: faint(0xFFD400),
    warn: rgb(0xFF9F43),
    error: rgb(0xFF7468),
    main: rgb(0xFFD400),
    ..DARK
};

/// Slime green and hot pink on a violet night.
pub(super) const ACID: Palette = Palette {
    base: rgb(0x08060F),
    panel: rgb(0x130D20),
    raised: rgb(0x1F1633),
    hover: rgb(0x291D43),
    pressed: rgb(0x3A2A5C),
    line: rgb(0x3A1F5E),
    text: rgb(0xF1FFE0),
    text_dim: rgb(0xB9B2D6),
    text_faint: rgb(0x857BA8),
    row_alt: rgb(0x181129),
    accent: rgb(0xA6FF00),
    selected: faint(0xA6FF00),
    warn: rgb(0xFFE14D),
    error: rgb(0xFF7AB8),
    main: rgb(0xFF5FC4),
    ..DARK
};
