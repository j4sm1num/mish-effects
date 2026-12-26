// SPDX-License-Identifier: GPL-3.0-only
//! The interface theme (docs/adr/010-interface-design.md).
//!
//! The program's own themes are neutral grey, never tinted: a tinted or pure black frame
//! around the image shifts how its colour and contrast are judged. Themes from elsewhere
//! (`schemes.rs`) and those for holidays (`occasions.rs`) have tinted panels, but around the
//! image they are grey as well. The accent
//! marks selection, focus and the active state, nothing else; in our themes it is the brand
//! lemon. Spacing sits on a 4 px grid. Type is IBM Plex Sans for the interface and IBM Plex
//! Mono for numbers and timecode.

use egui::epaint::Shadow;
use egui::{Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Stroke};
use egui::{TextStyle, Vec2};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use crate::i18n::Lang;
use crate::settings::{Letters, Settings, Surround};

mod decor;
mod occasions;
mod schemes;

/// The brand accent (assets/brand/BRAND.md): on the image, and as the fill of the main
/// button. Everywhere else the accent is the palette's, which can be read on its theme.
pub const LEMON: Color32 = Color32::from_rgb(0xE6, 0xFF, 0x5C);

/// Font family of the semibold face, for panel titles and names that lead a row.
pub const SEMIBOLD: &str = "semibold";
/// Font family of the medium face, for menu bar entries and buttons.
pub const MEDIUM: &str = "medium";

#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Theme {
    /// Neutral dark grey, the default.
    Graphite,
    /// Near-black panels for OLED screens and dark rooms.
    Black,
    /// Neutral light grey for bright rooms.
    Light,
    CatppuccinMocha,
    CatppuccinMacchiato,
    CatppuccinLatte,
    TokyoNight,
    TokyoNightStorm,
    Dracula,
    Nord,
    OneDark,
    GruvboxDark,
    GruvboxLight,
    RosePine,
    Kanagawa,
    NewYear,
    LunarNewYear,
    Valentine,
    Mimosa,
    Halloween,
    Serbia,
    Pakistan,
    India,
    Ukraine,
    Pride,
    Lesbian,
    Gay,
    Bisexual,
    Transgender,
    Pansexual,
    Nonbinary,
    Asexual,
    Feminism,
    Zine,
    SafetyPin,
    Acid,
}

impl Theme {
    /// The program's own themes.
    pub const OWN: [Theme; 3] = [Theme::Graphite, Theme::Black, Theme::Light];

    /// Colour schemes that people know from editors and terminals.
    pub const KNOWN: [Theme; 12] = [
        Theme::CatppuccinMocha,
        Theme::CatppuccinMacchiato,
        Theme::CatppuccinLatte,
        Theme::TokyoNight,
        Theme::TokyoNightStorm,
        Theme::Dracula,
        Theme::Nord,
        Theme::OneDark,
        Theme::GruvboxDark,
        Theme::GruvboxLight,
        Theme::RosePine,
        Theme::Kanagawa,
    ];

    /// For holidays, in the order of the year. Those of a country are for its national day: the
    /// 15th of February in Serbia, the 14th of August in Pakistan, the 15th in India and the
    /// 24th in Ukraine.
    pub const FESTIVE: [Theme; 9] = [
        Theme::NewYear,
        Theme::LunarNewYear,
        Theme::Valentine,
        Theme::Serbia,
        Theme::Mimosa,
        Theme::Pakistan,
        Theme::India,
        Theme::Ukraine,
        Theme::Halloween,
    ];

    /// The colours of pride flags, and feminism.
    pub const PROUD: [Theme; 9] = [
        Theme::Pride,
        Theme::Lesbian,
        Theme::Gay,
        Theme::Bisexual,
        Theme::Transgender,
        Theme::Pansexual,
        Theme::Nonbinary,
        Theme::Asexual,
        Theme::Feminism,
    ];

    /// Punk, with hard corners and thick lines.
    pub const LOUD: [Theme; 3] = [Theme::Zine, Theme::SafetyPin, Theme::Acid];

    pub fn all() -> impl Iterator<Item = Theme> {
        let known = Theme::OWN.into_iter().chain(Theme::KNOWN);
        let ours = Theme::FESTIVE.into_iter().chain(Theme::PROUD);
        known.chain(ours).chain(Theme::LOUD)
    }

    /// The theme's name; those of the known ones are the same in every language.
    pub fn name(self) -> &'static str {
        match self {
            Theme::Graphite => crate::i18n::tr("theme-graphite"),
            Theme::Black => crate::i18n::tr("theme-black"),
            Theme::Light => crate::i18n::tr("theme-light"),
            Theme::CatppuccinMocha => "Catppuccin Mocha",
            Theme::CatppuccinMacchiato => "Catppuccin Macchiato",
            Theme::CatppuccinLatte => "Catppuccin Latte",
            Theme::TokyoNight => "Tokyo Night",
            Theme::TokyoNightStorm => "Tokyo Night Storm",
            Theme::Dracula => "Dracula",
            Theme::Nord => "Nord",
            Theme::OneDark => "One Dark",
            Theme::GruvboxDark => "Gruvbox Dark",
            Theme::GruvboxLight => "Gruvbox Light",
            Theme::RosePine => "Rosé Pine",
            Theme::Kanagawa => "Kanagawa",
            Theme::NewYear => crate::i18n::tr("theme-new-year"),
            Theme::LunarNewYear => crate::i18n::tr("theme-lunar-new-year"),
            Theme::Valentine => crate::i18n::tr("theme-valentine"),
            Theme::Mimosa => crate::i18n::tr("theme-mimosa"),
            Theme::Halloween => crate::i18n::tr("theme-halloween"),
            Theme::Serbia => crate::i18n::tr("theme-serbia"),
            Theme::Pakistan => crate::i18n::tr("theme-pakistan"),
            Theme::India => crate::i18n::tr("theme-india"),
            Theme::Ukraine => crate::i18n::tr("theme-ukraine"),
            Theme::Pride => crate::i18n::tr("theme-pride"),
            Theme::Lesbian => crate::i18n::tr("theme-lesbian"),
            Theme::Gay => crate::i18n::tr("theme-gay"),
            Theme::Bisexual => crate::i18n::tr("theme-bisexual"),
            Theme::Transgender => crate::i18n::tr("theme-transgender"),
            Theme::Pansexual => crate::i18n::tr("theme-pansexual"),
            Theme::Nonbinary => crate::i18n::tr("theme-nonbinary"),
            Theme::Asexual => crate::i18n::tr("theme-asexual"),
            Theme::Feminism => crate::i18n::tr("theme-feminism"),
            Theme::Zine => crate::i18n::tr("theme-zine"),
            Theme::SafetyPin => crate::i18n::tr("theme-safety-pin"),
            Theme::Acid => crate::i18n::tr("theme-acid"),
        }
    }

    /// Stable key for the settings file and the `--theme` flag.
    pub fn key(self) -> &'static str {
        match self {
            Theme::Graphite => "graphite",
            Theme::Black => "black",
            Theme::Light => "light",
            Theme::CatppuccinMocha => "catppuccin-mocha",
            Theme::CatppuccinMacchiato => "catppuccin-macchiato",
            Theme::CatppuccinLatte => "catppuccin-latte",
            Theme::TokyoNight => "tokyo-night",
            Theme::TokyoNightStorm => "tokyo-night-storm",
            Theme::Dracula => "dracula",
            Theme::Nord => "nord",
            Theme::OneDark => "one-dark",
            Theme::GruvboxDark => "gruvbox-dark",
            Theme::GruvboxLight => "gruvbox-light",
            Theme::RosePine => "rose-pine",
            Theme::Kanagawa => "kanagawa",
            Theme::NewYear => "new-year",
            Theme::LunarNewYear => "lunar-new-year",
            Theme::Valentine => "valentine",
            Theme::Mimosa => "mimosa",
            Theme::Halloween => "halloween",
            Theme::Serbia => "serbia",
            Theme::Pakistan => "pakistan",
            Theme::India => "india",
            Theme::Ukraine => "ukraine",
            Theme::Pride => "pride",
            Theme::Lesbian => "lesbian",
            Theme::Gay => "gay",
            Theme::Bisexual => "bisexual",
            Theme::Transgender => "transgender",
            Theme::Pansexual => "pansexual",
            Theme::Nonbinary => "nonbinary",
            Theme::Asexual => "asexual",
            Theme::Feminism => "feminism",
            Theme::Zine => "zine",
            Theme::SafetyPin => "safety-pin",
            Theme::Acid => "acid",
        }
    }

    pub fn from_key(key: &str) -> Option<Theme> {
        Theme::all().find(|t| t.key() == key)
    }

    pub fn palette(self) -> Palette {
        match self {
            Theme::Graphite => ON_IMAGE,
            Theme::Black => Palette {
                base: gray(0x00),
                panel: gray(0x0A),
                raised: gray(0x16),
                hover: gray(0x1D),
                pressed: gray(0x26),
                line: gray(0x1A),
                text: gray(0xE0),
                text_dim: gray(0x94),
                text_faint: gray(0x62),
                row_alt: gray(0x0E),
                ..DARK
            },
            Theme::Light => Palette {
                light: true,
                base: gray(0xD6),
                panel: gray(0xEC),
                raised: gray(0xDF),
                hover: gray(0xD4),
                pressed: gray(0xC6),
                line: gray(0xC9),
                text: gray(0x1A),
                text_dim: gray(0x50),
                text_faint: gray(0x7C),
                row_alt: gray(0xE6),
                // The lemon turned dark enough to read, and light enough to read on.
                accent: Color32::from_rgb(0x4C, 0x5C, 0x00),
                selected: Color32::from_rgb(0xDF, 0xEA, 0xA2),
                warn: Color32::from_rgb(0x80, 0x50, 0x00),
                error: Color32::from_rgb(0xAE, 0x24, 0x1B),
                main: LEMON,
            },
            Theme::CatppuccinMocha => schemes::CATPPUCCIN_MOCHA,
            Theme::CatppuccinMacchiato => schemes::CATPPUCCIN_MACCHIATO,
            Theme::CatppuccinLatte => schemes::CATPPUCCIN_LATTE,
            Theme::TokyoNight => schemes::TOKYO_NIGHT,
            Theme::TokyoNightStorm => schemes::TOKYO_NIGHT_STORM,
            Theme::Dracula => schemes::DRACULA,
            Theme::Nord => schemes::NORD,
            Theme::OneDark => schemes::ONE_DARK,
            Theme::GruvboxDark => schemes::GRUVBOX_DARK,
            Theme::GruvboxLight => schemes::GRUVBOX_LIGHT,
            Theme::RosePine => schemes::ROSE_PINE,
            Theme::Kanagawa => schemes::KANAGAWA,
            Theme::NewYear => occasions::NEW_YEAR,
            Theme::LunarNewYear => occasions::LUNAR_NEW_YEAR,
            Theme::Valentine => occasions::VALENTINE,
            Theme::Mimosa => occasions::MIMOSA,
            Theme::Halloween => occasions::HALLOWEEN,
            Theme::Serbia => occasions::SERBIA,
            Theme::Pakistan => occasions::PAKISTAN,
            Theme::India => occasions::INDIA,
            Theme::Ukraine => occasions::UKRAINE,
            Theme::Pride => occasions::PRIDE,
            Theme::Lesbian => occasions::LESBIAN,
            Theme::Gay => occasions::GAY,
            Theme::Bisexual => occasions::BISEXUAL,
            Theme::Transgender => occasions::TRANSGENDER,
            Theme::Pansexual => occasions::PANSEXUAL,
            Theme::Nonbinary => occasions::NONBINARY,
            Theme::Asexual => occasions::ASEXUAL,
            Theme::Feminism => occasions::FEMINISM,
            Theme::Zine => occasions::ZINE,
            Theme::SafetyPin => occasions::SAFETY_PIN,
            Theme::Acid => occasions::ACID,
        }
    }

    fn is_loud(self) -> bool {
        Theme::LOUD.contains(&self)
    }
}

/// What the dark themes share.
const DARK: Palette = Palette {
    light: false,
    base: Color32::BLACK,
    panel: Color32::BLACK,
    raised: Color32::BLACK,
    hover: Color32::BLACK,
    pressed: Color32::BLACK,
    line: Color32::BLACK,
    text: Color32::WHITE,
    text_dim: Color32::WHITE,
    text_faint: Color32::WHITE,
    row_alt: Color32::BLACK,
    accent: LEMON,
    // The accent at 16 %, faint enough to read text on.
    selected: Color32::from_rgba_premultiplied(0x25, 0x29, 0x0F, 0x29),
    warn: Color32::from_rgb(0xF0, 0xB4, 0x4C),
    error: Color32::from_rgb(0xF0, 0x6A, 0x5E),
    main: LEMON,
};

/// For controls drawn over the image: the same in every theme, as the image does not change
/// with it.
pub const ON_IMAGE: Palette = Palette {
    base: gray(0x17),
    panel: gray(0x1E),
    raised: gray(0x27),
    hover: gray(0x2F),
    pressed: gray(0x38),
    line: gray(0x2B),
    text: gray(0xE4),
    text_dim: gray(0x9C),
    text_faint: gray(0x6A),
    row_alt: gray(0x21),
    ..DARK
};

const fn gray(v: u8) -> Color32 {
    Color32::from_rgb(v, v, v)
}

/// Every colour the interface uses. Panels draw only from here.
#[derive(Clone, Copy, Debug)]
pub struct Palette {
    /// Dark text on light panels.
    pub light: bool,
    /// Behind the panels: menu bar, status bar, tab strip, gaps.
    pub base: Color32,
    /// Panel bodies.
    pub panel: Color32,
    /// Fields and idle buttons.
    pub raised: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    /// Hairlines between areas.
    pub line: Color32,
    pub text: Color32,
    /// Secondary text: kinds, sizes, hints.
    pub text_dim: Color32,
    /// Disabled text and placeholder icons.
    pub text_faint: Color32,
    /// Every other row in lists.
    pub row_alt: Color32,
    /// Selection, focus and the active state, as lines, icons and text.
    pub accent: Color32,
    /// Background of a selected row.
    pub selected: Color32,
    pub warn: Color32,
    pub error: Color32,
    /// The button that a window is there for; its text is black.
    pub main: Color32,
}

/// How much light a colour gives, from 0 to 1, as WCAG has it.
fn light(c: Color32) -> f64 {
    let ch = |v: u8| {
        let v = f64::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * ch(c.r()) + 0.7152 * ch(c.g()) + 0.0722 * ch(c.b())
}

/// How well two colours can be told from each other: 1 for the same, 21 for black and white.
pub fn contrast(a: Color32, b: Color32) -> f64 {
    let (x, y) = (light(a), light(b));
    (x.max(y) + 0.05) / (x.min(y) + 0.05)
}

impl Palette {
    /// The outline of check marks and choices, and the rails of sliders: from the colour of a
    /// panel towards that of text, as far as it takes to be seen on everything they are on.
    pub fn mark(&self) -> Color32 {
        let seen = |c: &Color32| {
            let on = [self.base, self.panel, self.raised];
            on.into_iter().all(|bg| contrast(*c, bg) >= 3.1)
        };
        let mut steps = (0..=50).map(|i| self.panel.lerp_to_gamma(self.text, i as f32 / 50.0));
        steps.find(seen).unwrap_or(self.text_dim)
    }

    /// What the image lies on, never tinted: by itself as light as the ground of the theme.
    pub fn around_image(&self, wanted: Surround) -> Color32 {
        match wanted {
            Surround::Theme => {
                let [r, g, b] = [self.base.r(), self.base.g(), self.base.b()].map(f32::from);
                gray((0.2126 * r + 0.7152 * g + 0.0722 * b).round() as u8)
            }
            Surround::Black => Color32::BLACK,
            Surround::Grey => gray(0x77),
            Surround::White => Color32::WHITE,
        }
    }

    /// A colour chosen for thin lines on dark panels, made dark enough for light ones.
    pub fn line_colour(&self, c: Color32) -> Color32 {
        if !self.light {
            return c;
        }
        let f = |v: u8| (f32::from(v) * 0.6).round() as u8;
        Color32::from_rgb(f(c.r()), f(c.g()), f(c.b()))
    }
}

/// False in tests with `MISH_NO_SYSTEM_FONTS`: they run as on a computer that has none, as the
/// Linux runner is. `MISH_NO_SYSTEM_FONTS=1 cargo test -p mish-app`.
pub fn has_system_fonts() -> bool {
    !(cfg!(test) && std::env::var_os("MISH_NO_SYSTEM_FONTS").is_some())
}

/// The fonts for the languages that Plex has no letters for, those of macOS, Windows and Linux
/// that go best with it: the first that is there is used. Without one the system chooses.
pub fn fonts_of(lang: Lang) -> &'static [&'static str] {
    match lang {
        Lang::Zh => &[
            "PingFang SC",
            "Microsoft YaHei UI",
            "Microsoft YaHei",
            "Noto Sans CJK SC",
            "Noto Sans SC",
            "Source Han Sans SC",
            "WenQuanYi Micro Hei",
        ],
        Lang::Ja => &[
            "Hiragino Sans",
            "Yu Gothic UI",
            "Meiryo UI",
            "Noto Sans CJK JP",
            "Noto Sans JP",
            "Source Han Sans JP",
        ],
        Lang::Ko => &[
            "Apple SD Gothic Neo",
            "Malgun Gothic",
            "Noto Sans CJK KR",
            "Noto Sans KR",
            "NanumGothic",
        ],
        Lang::Hi => &[
            "Kohinoor Devanagari",
            "Nirmala UI",
            "Noto Sans Devanagari",
            "Lohit Devanagari",
        ],
        Lang::Ar => &[
            "Geeza Pro",
            "Segoe UI",
            "Noto Sans Arabic",
            "Noto Kufi Arabic",
            "DejaVu Sans",
        ],
        _ => &[],
    }
}

/// A font of the system for the interface.
fn system_font(file: mish_text::FontFile) -> FontData {
    let index = file.index();
    FontData::from_blob(Arc::new(file), index)
}

/// Lines farther apart than this, in parts of the size, do not fit the rows: a font that has
/// them is made smaller.
const HIGHEST: f32 = 1.4;

/// A family that was chosen for the interface, in one weight. None if it is not here.
fn chosen_font(family: &str, weight: f32, size: f32) -> Option<(String, FontData)> {
    let w = mish_text::weighted(family, weight)?;
    let name = format!("chosen-{}-{weight}", w.file.name());
    let mut font = system_font(w.file);
    font.tweak.scale = size * (HIGHEST / w.line.max(0.1)).min(1.0);
    if let Some(weight) = w.axis {
        font.tweak.coords.push(b"wght", weight);
    }
    Some((name, font))
}

/// If the interface can be set in the family: it has the letters of the language, and they are
/// letters. Others are taken from the program's own font.
pub fn can_be_read(family: &str, lang: Lang) -> bool {
    let own = if fonts_of(lang).is_empty() {
        lang.native_name()
    } else {
        ""
    };
    mish_text::writes(family, "Aaz09") && mish_text::writes(family, own)
}

/// How large the text is, for the fonts of the system that are looked for later.
fn text_size(ctx: &egui::Context) -> Arc<AtomicU32> {
    ctx.data_mut(|d| {
        d.get_temp_mut_or_insert_with(egui::Id::unique("mish-text-size"), || {
            Arc::new(AtomicU32::new(1f32.to_bits()))
        })
        .clone()
    })
}

/// Letters that none of the interface fonts has, in the name of a file or of a layer, come
/// from the fonts of the system. Once for each window.
pub fn add_system_fonts(ctx: &egui::Context) {
    if !has_system_fonts() {
        return;
    }
    let size = text_size(ctx);
    let find = move |r: &egui::FallbackRequest<'_>| {
        let file = mish_text::file_for(r.cluster, &[])?;
        let family = egui::epaint::text::InsertFontFamily {
            family: r.family.clone(),
            priority: egui::FontPriority::Lowest,
        };
        let name = file.name();
        let mut font = system_font(file);
        font.tweak.scale = f32::from_bits(size.load(Ordering::Relaxed));
        Some(egui::FontInsert::new(&name, font, vec![family]))
    };
    ctx.add_font_provider(Arc::new(find));
}

/// Load the interface fonts for a language: first the ones that were chosen. Plex covers Latin,
/// Cyrillic and Greek; behind it comes the font for the language, if that needs another one,
/// then the default fonts of egui.
///
/// The size of the text is a property of the fonts here, so everything that is written follows
/// it, in whatever size it asks for, and nothing else does.
pub fn install_fonts(ctx: &egui::Context, lang: Lang, letters: &Letters) {
    text_size(ctx).store(letters.size.to_bits(), Ordering::Relaxed);
    let mut fonts = FontDefinitions::default();
    let face = |bytes: &'static [u8]| Arc::new(FontData::from_static(bytes));
    fonts.font_data.insert(
        "plex-sans".into(),
        face(include_bytes!(
            "../../../assets/fonts/IBMPlexSans-Regular.ttf"
        )),
    );
    fonts.font_data.insert(
        "plex-sans-medium".into(),
        face(include_bytes!(
            "../../../assets/fonts/IBMPlexSans-Medium.ttf"
        )),
    );
    fonts.font_data.insert(
        "plex-sans-semibold".into(),
        face(include_bytes!(
            "../../../assets/fonts/IBMPlexSans-SemiBold.ttf"
        )),
    );
    fonts.font_data.insert(
        "plex-mono".into(),
        face(include_bytes!(
            "../../../assets/fonts/IBMPlexMono-Regular.ttf"
        )),
    );
    let fallback: Vec<String> = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let mut own = HashMap::new();
    for (face, style) in [
        ("plex-sans", ""),
        ("plex-mono", ""),
        ("plex-sans-medium", " Medium"),
        ("plex-sans-semibold", " SemiBold"),
    ] {
        let names: Vec<String> = fonts_of(lang)
            .iter()
            .filter(|_| has_system_fonts())
            .map(|f| format!("{f}{style}"))
            .collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        if !names.is_empty()
            && let Some(file) = mish_text::file_for(lang.native_name(), &names)
        {
            let name = file.name();
            own.insert(face, name.clone());
            fonts.font_data.insert(name, Arc::new(system_font(file)));
        }
    }
    for font in fonts.font_data.values_mut() {
        Arc::make_mut(font).tweak.scale *= letters.size;
    }
    let mut chosen = HashMap::new();
    for (face, family, weight) in [
        ("plex-sans", &letters.font, 400.0),
        ("plex-sans-medium", &letters.font, 500.0),
        ("plex-sans-semibold", &letters.font, 600.0),
        ("plex-mono", &letters.numbers, 400.0),
    ] {
        let font = family
            .as_ref()
            .and_then(|f| chosen_font(f, weight, letters.size));
        if let Some((name, font)) = font {
            chosen.insert(face, name.clone());
            fonts.font_data.insert(name, Arc::new(font));
        }
    }
    // Hack (egui's monospace face) carries the key symbols ⌘ ⇧ ⌥ that Plex lacks.
    let family = |first: &str| {
        let mut v: Vec<String> = chosen.get(first).cloned().into_iter().collect();
        v.push(first.to_owned());
        v.extend(own.get(first).cloned());
        v.extend(fallback.iter().cloned());
        v.push("Hack".to_owned());
        v
    };
    fonts
        .families
        .insert(FontFamily::Proportional, family("plex-sans"));
    fonts
        .families
        .insert(FontFamily::Monospace, family("plex-mono"));
    fonts
        .families
        .insert(FontFamily::Name(MEDIUM.into()), family("plex-sans-medium"));
    fonts.families.insert(
        FontFamily::Name(SEMIBOLD.into()),
        family("plex-sans-semibold"),
    );
    ctx.set_fonts(fonts);
}

pub fn apply(ctx: &egui::Context, theme: Theme, settings: &Settings) {
    let p = theme.palette();
    let (slot, mut v) = if p.light {
        (egui::Theme::Light, egui::Visuals::light())
    } else {
        (egui::Theme::Dark, egui::Visuals::dark())
    };
    v.panel_fill = p.panel;
    v.window_fill = p.raised;
    let loud = theme.is_loud();
    // The loud ones are cut out of paper: no round corners, a thick edge, a shadow like a
    // second sheet.
    let (edge, round) = match loud {
        true => (Stroke::new(2.0, p.text), CornerRadius::ZERO),
        false => (Stroke::new(1.0, p.line), CornerRadius::same(6)),
    };
    v.window_stroke = edge;
    v.window_corner_radius = round;
    v.menu_corner_radius = round;
    let shadow = match loud {
        true => Shadow {
            offset: [6, 6],
            blur: 0,
            spread: 0,
            color: if p.light { p.text } else { p.main },
        },
        false => Shadow {
            offset: [0, 4],
            blur: 16,
            spread: 0,
            color: Color32::from_black_alpha(if p.light { 60 } else { 110 }),
        },
    };
    v.window_shadow = shadow;
    v.popup_shadow = shadow;
    v.extreme_bg_color = p.base;
    v.faint_bg_color = p.row_alt;
    v.text_edit_bg_color = Some(p.base);
    v.override_text_color = None;
    v.weak_text_color = Some(p.text_dim);
    v.hyperlink_color = p.accent;
    v.warn_fg_color = p.warn;
    v.error_fg_color = p.error;
    v.selection.bg_fill = p.selected;
    v.selection.stroke = Stroke::new(1.0, p.accent);
    v.indent_has_left_vline = false;
    v.collapsing_header_frame = false;
    v.button_frame = true;
    v.resize_corner_size = 10.0;

    let radius = CornerRadius::same(if loud { 0 } else { 4 });
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = p.panel;
    w.noninteractive.weak_bg_fill = p.panel;
    w.noninteractive.bg_stroke = Stroke::new(1.0, p.line);
    w.noninteractive.fg_stroke = Stroke::new(1.0, p.text);
    w.noninteractive.corner_radius = radius;
    // The rails of sliders. Check marks and choices have an outline, see `widgets::Marks`.
    w.inactive.bg_fill = p.mark();
    w.inactive.weak_bg_fill = p.raised;
    w.inactive.bg_stroke = Stroke::NONE;
    w.inactive.fg_stroke = Stroke::new(1.0, p.text);
    w.inactive.corner_radius = radius;
    w.hovered.bg_fill = p.hover;
    w.hovered.weak_bg_fill = p.hover;
    w.hovered.bg_stroke = Stroke::NONE;
    w.hovered.fg_stroke = Stroke::new(1.5, p.text);
    w.hovered.corner_radius = radius;
    w.hovered.expansion = 0.0;
    w.active.bg_fill = p.pressed;
    w.active.weak_bg_fill = p.pressed;
    w.active.bg_stroke = Stroke::new(1.0, p.accent);
    w.active.fg_stroke = Stroke::new(1.5, p.text);
    w.active.corner_radius = radius;
    w.active.expansion = 0.0;
    w.open.bg_fill = p.pressed;
    w.open.weak_bg_fill = p.pressed;
    w.open.bg_stroke = Stroke::NONE;
    w.open.fg_stroke = Stroke::new(1.0, p.text);
    w.open.corner_radius = radius;

    ctx.data_mut(|d| d.insert_temp(egui::Id::unique(crate::widgets::PALETTE), p));
    ctx.set_visuals_of(slot, v);
    ctx.style_mut_of(slot, |s| {
        s.text_styles = [
            (TextStyle::Small, FontId::proportional(11.0)),
            (TextStyle::Body, FontId::proportional(13.0)),
            (TextStyle::Button, FontId::proportional(13.0)),
            (
                TextStyle::Heading,
                FontId::new(15.0, FontFamily::Name(SEMIBOLD.into())),
            ),
            (TextStyle::Monospace, FontId::monospace(12.0)),
        ]
        .into();
        let sp = &mut s.spacing;
        sp.item_spacing = Vec2::new(8.0, 4.0);
        sp.button_padding = Vec2::new(8.0, 4.0);
        sp.interact_size = Vec2::new(24.0, 24.0);
        sp.indent = 16.0;
        sp.icon_width = 14.0;
        sp.icon_width_inner = 8.0;
        sp.icon_spacing = 6.0;
        // Thin, as it has to stand out.
        sp.slider_rail_height = 4.0;
        sp.menu_margin = Margin::same(4);
        sp.window_margin = Margin::same(8);
        sp.menu_spacing = 2.0;
        sp.scroll.bar_width = 6.0;
        sp.scroll.floating = true;
        // They lie over the content either way, so nothing moves when this is changed.
        let usual = egui::style::ScrollStyle::floating();
        if settings.scroll_bars {
            sp.scroll.floating_width = sp.scroll.bar_width;
            sp.scroll.dormant_handle_opacity = usual.active_handle_opacity;
        } else {
            sp.scroll.floating_width = usual.floating_width;
            sp.scroll.dormant_handle_opacity = usual.dormant_handle_opacity;
        }
        s.interaction.tooltip_delay = settings.tips.seconds();
    });
    ctx.set_theme(slot);
}

/// Tab strip and splitters around the panels.
pub fn dock_style(ctx: &egui::Context, theme: Theme) -> egui_dock::Style {
    let p = theme.palette();
    let mut s = egui_dock::Style::from_egui(&ctx.global_style());
    s.dock_area_padding = Some(Margin::same(0));
    s.main_surface_border_stroke = Stroke::NONE;
    s.main_surface_border_rounding = CornerRadius::ZERO;
    s.separator.width = 1.0;
    s.separator.extra_interact_width = 4.0;
    // The least a panel can be made; the dock moves dividers that leave less.
    s.separator.extra = 100.0;
    s.separator.color_idle = p.base;
    s.separator.color_hovered = p.accent.gamma_multiply(0.5);
    s.separator.color_dragged = p.accent;

    s.tab_bar.bg_fill = p.base;
    s.tab_bar.height = 30.0;
    s.tab_bar.hline_color = p.base;
    s.tab_bar.corner_radius = CornerRadius::ZERO;
    s.tab_bar.inner_margin = Margin::symmetric(crate::tabs::ROW_ENDS, 0);

    let round = if theme.is_loud() { 0 } else { 4 };
    let tab = |bg: Color32, text: Color32| egui_dock::TabInteractionStyle {
        outline_color: Color32::TRANSPARENT,
        corner_radius: CornerRadius {
            nw: round,
            ne: round,
            sw: 0,
            se: 0,
        },
        bg_fill: bg,
        text_color: text,
    };
    let shown = match (theme.is_loud(), p.light) {
        (false, _) => tab(p.panel, p.text),
        // Like a label from a label printer.
        (true, true) => tab(p.text, p.panel),
        (true, false) => tab(p.main, Color32::BLACK),
    };
    s.tab.active = shown.clone();
    s.tab.focused = shown;
    s.tab.hovered = tab(p.raised, p.text);
    s.tab.inactive = tab(p.base, p.text_dim);
    s.tab.active_with_kb_focus = tab(p.panel, p.accent);
    s.tab.focused_with_kb_focus = tab(p.panel, p.accent);
    s.tab.inactive_with_kb_focus = tab(p.base, p.accent);
    s.tab.tab_body.bg_fill = p.panel;
    s.tab.tab_body.stroke = Stroke::NONE;
    s.tab.tab_body.corner_radius = CornerRadius::ZERO;
    s.tab.tab_body.inner_margin = Margin::symmetric(8, 8);
    s.tab.hline_below_active_tab_name = true;
    s.tab.minimum_width = Some(crate::tabs::USUAL);
    s.overlay.selection_color = p.accent.gamma_multiply(0.25);
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_keys_round_trip() {
        for t in Theme::all() {
            assert_eq!(Theme::from_key(t.key()), Some(t));
        }
        assert_eq!(Theme::from_key("petrol"), None);
        assert_eq!(Theme::all().count(), 36);
    }

    /// Text must stay readable on every surface it is drawn on (WCAG AA: 4.5 for text,
    /// 3 for secondary text and icons).
    #[test]
    fn text_contrast() {
        let ratio = contrast;
        for t in Theme::all() {
            let p = t.palette();
            for bg in [p.base, p.panel, p.raised, p.hover, p.row_alt] {
                assert!(ratio(p.text, bg) >= 7.0, "{t:?} text on {bg:?}");
                assert!(ratio(p.text_dim, bg) >= 4.5, "{t:?} dim text on {bg:?}");
                assert!(ratio(p.accent, bg) >= 4.5, "{t:?} accent on {bg:?}");
                assert!(ratio(p.warn, bg) >= 4.5, "{t:?} warning on {bg:?}");
            }
            // Errors are written in fields and on panels.
            for bg in [p.base, p.panel] {
                assert!(ratio(p.error, bg) >= 4.5, "{t:?} error on {bg:?}");
            }
            let row = p.panel.blend(p.selected);
            assert!(ratio(p.text, row) >= 7.0, "{t:?} text on a selected row");
            assert!(
                ratio(p.accent, row) >= 4.5,
                "{t:?} accent on a selected row"
            );
            assert!(ratio(p.text_faint, p.panel) >= 3.0, "{t:?} faint");
            assert!(ratio(Color32::BLACK, p.main) >= 7.0, "{t:?} main button");
            let ground = p.around_image(Surround::Theme);
            assert!(ground.r() == ground.g() && ground.g() == ground.b());
            assert!(ratio(ground, p.base) < 1.05, "{t:?} around the image");
        }
    }
}
