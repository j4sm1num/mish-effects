// SPDX-License-Identifier: GPL-3.0-only
//! The fonts: the ones the program ships and the ones of the system.
//!
//! A project names a font by its family and style in one string, "IBM Plex Sans Medium". The
//! styles have the same names everywhere, made from the weight, width and slant, because
//! what the font files call them differs between systems and languages.

use fontique::{
    Attributes, Blob, Collection, CollectionOptions, FamilyInfo, FontInfo, FontInfoOverride,
    FontStyle, FontWeight, FontWidth, SourceCache, SourceKind,
};
use parley::{FontContext, LayoutContext};
use std::collections::{BTreeSet, HashMap, HashSet};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

/// The font used when a project names one that is not there, and for letters that the
/// chosen one lacks. The program ships it.
pub const DEFAULT_FONT: &str = "IBM Plex Sans";

/// The fonts in the program: family, weight and file. They come before those of the system,
/// so a project that uses them looks the same everywhere.
pub(crate) const SHIPPED: &[(&str, f32, &[u8])] = &[
    (
        DEFAULT_FONT,
        400.0,
        include_bytes!("../../../assets/fonts/IBMPlexSans-Regular.ttf"),
    ),
    (
        DEFAULT_FONT,
        500.0,
        include_bytes!("../../../assets/fonts/IBMPlexSans-Medium.ttf"),
    ),
    (
        DEFAULT_FONT,
        600.0,
        include_bytes!("../../../assets/fonts/IBMPlexSans-SemiBold.ttf"),
    ),
    (
        "IBM Plex Mono",
        400.0,
        include_bytes!("../../../assets/fonts/IBMPlexMono-Regular.ttf"),
    ),
];

const WEIGHTS: &[(f32, &str)] = &[
    (100.0, "Thin"),
    (200.0, "ExtraLight"),
    (300.0, "Light"),
    (400.0, "Regular"),
    (500.0, "Medium"),
    (600.0, "SemiBold"),
    (700.0, "Bold"),
    (800.0, "ExtraBold"),
    (900.0, "Black"),
];

const WIDTHS: &[(f32, &str)] = &[
    (50.0, "UltraCondensed"),
    (62.5, "ExtraCondensed"),
    (75.0, "Condensed"),
    (87.5, "SemiCondensed"),
    (112.5, "SemiExpanded"),
    (125.0, "Expanded"),
    (150.0, "ExtraExpanded"),
    (200.0, "UltraExpanded"),
];

/// Other names people and font files use for the same weights and widths.
const WEIGHTS_TOO: &[(f32, &str)] = &[
    (100.0, "Hairline"),
    (200.0, "UltraLight"),
    (350.0, "SemiLight"),
    (400.0, "Normal"),
    (400.0, "Roman"),
    (400.0, "Book"),
    (600.0, "DemiBold"),
    (600.0, "Demi"),
    (800.0, "UltraBold"),
    (900.0, "Heavy"),
    (950.0, "ExtraBlack"),
    (950.0, "UltraBlack"),
];

/// A style by its name in a project: "SemiBold Italic", "Condensed Light", "450".
pub(crate) fn style_name(a: &Attributes) -> String {
    let mut words = Vec::new();
    let width = a.width.percentage();
    if (width - 100.0).abs() > 1.0
        && let Some((_, name)) = WIDTHS
            .iter()
            .min_by(|(a, _), (b, _)| (a - width).abs().total_cmp(&(b - width).abs()))
    {
        words.push((*name).to_owned());
    }
    let weight = a.weight.value();
    match WEIGHTS.iter().find(|(w, _)| (w - weight).abs() < 1.0) {
        Some((w, name)) if *w != 400.0 => words.push((*name).to_owned()),
        Some(_) => {}
        None => words.push(format!("{}", weight.round())),
    }
    match a.style {
        FontStyle::Normal => {}
        FontStyle::Italic => words.push("Italic".to_owned()),
        FontStyle::Oblique(_) => words.push("Oblique".to_owned()),
    }
    if words.is_empty() {
        words.push("Regular".to_owned());
    }
    words.join(" ")
}

/// What a style's name says, however it is spaced; None if some of it says nothing.
fn parse_style(name: &str) -> Option<Attributes> {
    let name: String = name
        .chars()
        .filter(|c| !c.is_whitespace() && !matches!(c, '-' | '_'))
        .flat_map(char::to_lowercase)
        .collect();
    let mut rest = name.as_str();
    let mut a = Attributes::default();
    while !rest.is_empty() {
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        if digits > 0 {
            let weight: f32 = rest[..digits].parse().ok()?;
            if !(1.0..=1000.0).contains(&weight) {
                return None;
            }
            a.weight = FontWeight::new(weight);
            rest = &rest[digits..];
            continue;
        }
        // The longest name that fits, so that "Extra" stays with "Bold".
        let named = |list: &[(f32, &str)]| {
            list.iter()
                .filter(|(_, n)| rest.starts_with(&n.to_lowercase()))
                .map(|(v, n)| (*v, n.len()))
                .max_by_key(|(_, len)| *len)
        };
        let weight = [WEIGHTS, WEIGHTS_TOO]
            .into_iter()
            .filter_map(named)
            .max_by_key(|(_, len)| *len);
        let len = if let Some((w, len)) = weight {
            a.weight = FontWeight::new(w);
            len
        } else if let Some((w, len)) = named(WIDTHS) {
            a.width = FontWidth::from_percentage(w);
            len
        } else if rest.starts_with("italic") {
            a.style = FontStyle::Italic;
            "italic".len()
        } else if rest.starts_with("oblique") {
            a.style = FontStyle::Oblique(None);
            "oblique".len()
        } else {
            return None;
        };
        rest = &rest[len..];
    }
    Some(a)
}

pub(crate) fn attributes_of(font: &FontInfo) -> Attributes {
    Attributes::new(font.width(), font.style(), font.weight())
}

/// The range of weights of a font that has them all in one file.
fn weight_axis(font: &FontInfo) -> Option<(f32, f32)> {
    font.axes()
        .iter()
        // Fonts older than OpenType's own axes count weights around 1, and are used as they are.
        .find(|a| a.tag == skrifa::Tag::new(b"wght") && a.max >= 100.0)
        .map(|a| (a.min, a.max))
}

/// If the family has the style itself, and not only one like it.
fn has_style(family: &FamilyInfo, want: &Attributes) -> bool {
    family.fonts().iter().any(|f| {
        let weight = match weight_axis(f) {
            Some((min, max)) => (min..=max).contains(&want.weight.value()),
            None => (f.weight().value() - want.weight.value()).abs() < 1.0,
        };
        let slanted = |s: FontStyle| s != FontStyle::Normal;
        let slant = slanted(f.style()) == slanted(want.style)
            || (slanted(want.style) && (f.has_italic_axis() || f.has_slant_axis()));
        let width =
            f.has_width_axis() || (f.width().percentage() - want.width.percentage()).abs() < 5.0;
        weight && slant && width
    })
}

/// What a project's font name comes to on this computer.
#[derive(Clone, Debug)]
pub(crate) struct Resolved {
    pub family: Arc<str>,
    pub attributes: Attributes,
    /// The family and the style are there; otherwise this is the nearest there is.
    pub found: bool,
}

pub(crate) struct Fonts {
    pub fonts: FontContext,
    /// What is laid out is marked with the part of the text it is in.
    pub layouts: LayoutContext<usize>,
    names: HashMap<String, Resolved>,
    /// How far they reach above and below the baseline, as `layout` finds it.
    pub reaches: HashMap<String, (f64, f64)>,
    /// The letters that fonts have small capitals for.
    pub small: HashMap<String, Arc<HashSet<char>>>,
}

impl Fonts {
    fn new() -> Fonts {
        let mut collection = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: true,
        });
        for (family, weight, data) in SHIPPED {
            let data: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(*data);
            collection.register_fonts(
                Blob::new(data),
                Some(FontInfoOverride {
                    family_name: Some(family),
                    weight: Some(FontWeight::new(*weight)),
                    ..FontInfoOverride::default()
                }),
            );
        }
        Fonts {
            fonts: FontContext {
                collection,
                source_cache: SourceCache::default(),
            },
            layouts: LayoutContext::new(),
            names: HashMap::new(),
            reaches: HashMap::new(),
            small: HashMap::new(),
        }
    }

    /// The font a project means by `name`.
    pub fn resolve(&mut self, name: &str) -> Resolved {
        if let Some(r) = self.names.get(name) {
            return r.clone();
        }
        let r = self.look_up(name);
        self.names.insert(name.to_owned(), r.clone());
        r
    }

    fn look_up(&mut self, name: &str) -> Resolved {
        // A family may have the name of a style in its own, as "Arial Black" does: the
        // longest family that is there wins.
        let ends = std::iter::once(name.len())
            .chain(name.rmatch_indices(' ').map(|(i, _)| i))
            .collect::<Vec<_>>();
        for &end in &ends {
            let Some(style) = parse_style(&name[end..]) else {
                continue;
            };
            let Some(family) = self.fonts.collection.family_by_name(name[..end].trim()) else {
                continue;
            };
            // Without a style it is the one the family itself starts with.
            let plain = name[end..].trim().is_empty();
            let attributes = match family.default_font() {
                Some(f) if plain && !has_style(&family, &style) => attributes_of(f),
                _ => style,
            };
            return Resolved {
                family: family.name().into(),
                attributes,
                found: has_style(&family, &attributes),
            };
        }
        // Not here: the shipped font, in the style that can be told from the name.
        let style = ends
            .iter()
            .rev()
            .find_map(|&end| parse_style(&name[end..]).filter(|_| end > 0));
        Resolved {
            family: DEFAULT_FONT.into(),
            attributes: style.unwrap_or_default(),
            found: false,
        }
    }
}

/// All fonts, for one thread at a time.
pub(crate) fn fonts() -> MutexGuard<'static, Fonts> {
    static FONTS: OnceLock<Mutex<Fonts>> = OnceLock::new();
    FONTS
        .get_or_init(|| Mutex::new(Fonts::new()))
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
}

/// Adds a font that is not installed, under the name `family`, for as long as the program runs.
/// It has to come before anything is asked about that name. False if it is no font.
pub fn add_font(data: Vec<u8>, family: &str) -> bool {
    let named = FontInfoOverride {
        family_name: Some(family),
        ..FontInfoOverride::default()
    };
    let mut all = fonts();
    let data: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(data);
    let added = all
        .fonts
        .collection
        .register_fonts(Blob::new(data), Some(named));
    let there = !added.is_empty();
    // What was found under a name may be another font now.
    all.names.clear();
    all.reaches.clear();
    all.small.clear();
    there
}

/// The font families there are, by name. They are looked up once: a font that is installed
/// while the program runs is there the next time.
pub fn families() -> &'static [String] {
    static ALL: OnceLock<Vec<String>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: Vec<String> = fonts()
            .fonts
            .collection
            .family_names()
            // Those that begin with a dot are for the system itself.
            .filter(|n| !n.starts_with('.') && !n.trim().is_empty())
            .map(str::to_owned)
            .collect();
        all.sort_by_cached_key(|n| (n.to_lowercase(), n.clone()));
        all.dedup();
        all
    })
}

/// Tells one set of installed fonts from another: a picture of a text that is kept until the
/// program runs again is right only while the fonts are the same. Any font counts, since any
/// may lend a letter that the chosen one lacks. The first call takes a while, as it looks at
/// every font file.
pub fn stamp() -> u64 {
    static STAMP: OnceLock<u64> = OnceLock::new();
    *STAMP.get_or_init(|| {
        let names: BTreeSet<String> = fonts()
            .fonts
            .collection
            .family_names()
            .map(str::to_owned)
            .collect();
        let mut files = BTreeSet::new();
        let mut h = DefaultHasher::new();
        for name in names {
            name.hash(&mut h);
            // All fonts are let go in between: somebody may be waiting to draw a text.
            let Some(family) = fonts().fonts.collection.family_by_name(&name) else {
                continue;
            };
            for font in family.fonts() {
                if let SourceKind::Path(path) = font.source().kind() {
                    files.insert(path.to_path_buf());
                }
            }
        }
        for file in files {
            file.hash(&mut h);
            if let Ok(meta) = std::fs::metadata(&file) {
                meta.len().hash(&mut h);
                meta.modified().ok().hash(&mut h);
            }
        }
        h.finish()
    })
}

/// The names of a family's styles, light to heavy, upright before slanted.
pub fn styles(family: &str) -> Vec<String> {
    let Some(family) = fonts().fonts.collection.family_by_name(family) else {
        return Vec::new();
    };
    let mut all: Vec<Attributes> = Vec::new();
    for f in family.fonts() {
        let a = attributes_of(f);
        match weight_axis(f) {
            Some((min, max)) => all.extend(
                WEIGHTS
                    .iter()
                    .filter(|(w, _)| (min..=max).contains(w))
                    .map(|(w, _)| Attributes::new(a.width, a.style, FontWeight::new(*w))),
            ),
            None => all.push(a),
        }
    }
    all.sort_by(|a, b| {
        let key = |a: &Attributes| {
            [
                (a.width.percentage() - 100.0).abs(),
                a.width.percentage(),
                f32::from(u8::from(a.style != FontStyle::Normal)),
                a.weight.value(),
            ]
        };
        key(a)
            .iter()
            .zip(&key(b))
            .map(|(a, b)| a.total_cmp(b))
            .find(|o| o.is_ne())
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut names: Vec<String> = all.iter().map(style_name).collect();
    names.dedup();
    names
}

/// The family and the style in a font's name, as [`families`] and [`styles`] have them. For a
/// font that is not here, what the name says.
pub fn split(name: &str) -> (String, String) {
    let r = fonts().resolve(name);
    if r.found {
        return (r.family.to_string(), style_name(&r.attributes));
    }
    let end = name
        .match_indices(' ')
        .map(|(i, _)| i)
        .find(|&i| i > 0 && parse_style(&name[i..]).is_some())
        .unwrap_or(name.len());
    let style = parse_style(&name[end..]).unwrap_or_default();
    (name[..end].to_owned(), style_name(&style))
}

/// The name of a family's style, the way projects store it: without the style if it is the one
/// the family starts with.
pub fn join(family: &str, style: &str) -> String {
    let plain = fonts().resolve(family);
    if &*plain.family == family && style_name(&plain.attributes) == style {
        return family.to_owned();
    }
    format!("{family} {style}").trim_end().to_owned()
}

/// If the font is here, in its family and style. The text is drawn either way.
pub fn is_available(name: &str) -> bool {
    fonts().resolve(name).found
}

/// The family that a text in this font is drawn with, which is another one if it is not here.
pub fn family_shown(name: &str) -> String {
    fonts().resolve(name).family.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn styles_are_read_as_they_are_written() {
        for (w, _) in WEIGHTS {
            for (p, _) in WIDTHS.iter().chain(&[(100.0, "")]) {
                for s in [
                    FontStyle::Normal,
                    FontStyle::Italic,
                    FontStyle::Oblique(None),
                ] {
                    let a = Attributes::new(FontWidth::from_percentage(*p), s, FontWeight::new(*w));
                    assert_eq!(parse_style(&style_name(&a)), Some(a), "{}", style_name(&a));
                }
            }
        }
        let weight = |s: &str| parse_style(s).map(|a| a.weight.value());
        assert_eq!(weight("450"), Some(450.0));
        assert_eq!(weight("Semi Bold"), Some(600.0));
        assert_eq!(weight("demi-bold italic"), Some(600.0));
        assert_eq!(weight(""), Some(400.0));
        assert_eq!(weight("Rounded"), None);
        assert_eq!(weight("Bold Rounded"), None);
        assert_eq!(weight("5000"), None);
    }

    #[test]
    fn the_shipped_fonts_are_there_under_their_old_names() {
        for (name, family, weight) in [
            ("IBM Plex Sans", "IBM Plex Sans", 400.0),
            ("IBM Plex Sans Medium", "IBM Plex Sans", 500.0),
            ("IBM Plex Sans SemiBold", "IBM Plex Sans", 600.0),
            ("IBM Plex Mono", "IBM Plex Mono", 400.0),
        ] {
            let r = fonts().resolve(name);
            assert!(r.found, "{name}");
            assert_eq!(&*r.family, family);
            assert_eq!(r.attributes.weight.value(), weight);
            let (f, s) = split(name);
            assert_eq!(join(&f, &s), name, "written as before");
            assert!(families().contains(&f));
            assert!(styles(&f).contains(&s), "{:?}", styles(&f));
        }
        assert_eq!(
            styles("IBM Plex Sans")[..],
            ["Regular", "Medium", "SemiBold"]
        );
    }

    #[test]
    fn a_missing_font_is_told_and_replaced() {
        assert!(is_available(DEFAULT_FONT));
        for (name, family, style, weight) in [
            ("No Such Font", "No Such Font", "Regular", 400.0),
            ("No Such Font Bold", "No Such Font", "Bold", 700.0),
            (
                "Nothing Extra Light Italic",
                "Nothing",
                "ExtraLight Italic",
                200.0,
            ),
            // The family is here, the style is not.
            ("IBM Plex Mono Black", "IBM Plex Mono", "Black", 900.0),
        ] {
            assert!(!is_available(name), "{name}");
            assert_eq!(split(name), (family.to_owned(), style.to_owned()));
            let r = fonts().resolve(name);
            assert_eq!(r.attributes.weight.value(), weight, "{name}");
        }
        assert_eq!(&*fonts().resolve("No Such Font").family, DEFAULT_FONT);
        assert_eq!(
            &*fonts().resolve("IBM Plex Mono Black").family,
            "IBM Plex Mono"
        );
        assert!(styles("No Such Font").is_empty());
        assert_eq!(family_shown("No Such Font Bold"), DEFAULT_FONT);
        assert_eq!(family_shown("IBM Plex Mono Black"), "IBM Plex Mono");
    }

    #[test]
    fn every_family_of_this_computer_has_a_style_that_is_found() {
        for f in families() {
            let all = styles(f);
            assert!(!all.is_empty(), "{f}");
            for s in all {
                let name = join(f, &s);
                let r = fonts().resolve(&name);
                assert!(r.found, "{name}");
            }
        }
    }
}
