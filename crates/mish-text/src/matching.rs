// SPDX-License-Identifier: GPL-3.0-only
//! Fonts asked for the way web pages and SVG files do: a family, a weight, a width and a slant,
//! each by itself.

use crate::fonts::{attributes_of, fonts, style_name};
use crate::{FontFile, families, is_available, join};
use fontique::{Attributes, FontStyle, FontWeight, FontWidth, GenericFamily};
use skrifa::MetadataProvider;
use skrifa::string::StringId;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Slant {
    #[default]
    Upright,
    Italic,
    Oblique,
}

/// A kind of font where no family is named: the system says which one it is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Serif,
    SansSerif,
    Monospace,
    Cursive,
    Fantasy,
}

/// The font of a family that is nearest to what was asked for.
#[derive(Clone, Debug)]
pub struct Matched {
    /// As projects store it.
    pub name: String,
    pub file: FontFile,
    /// The family has just this style, and not only one like it.
    pub exact: bool,
}

/// The font of `family` with this weight, 400 being the regular one, this width in percent and
/// this slant. None if the family is not here.
pub fn matching(family: &str, weight: f32, width: f32, slant: Slant) -> Option<Matched> {
    let want = Attributes::new(
        FontWidth::from_percentage(width),
        match slant {
            Slant::Upright => FontStyle::Normal,
            Slant::Italic => FontStyle::Italic,
            Slant::Oblique => FontStyle::Oblique(None),
        },
        FontWeight::new(weight),
    );
    let (family, file) = {
        let mut all = fonts();
        let all = &mut *all;
        let family = all.fonts.collection.family_by_name(family)?;
        let font = family.match_font(want.width, want.style, want.weight, false)?;
        let data = font.load(Some(&mut all.fonts.source_cache))?;
        let file = FontFile::new(data, font.index());
        (family.name().to_owned(), file)
    };
    let name = join(&family, &style_name(&want));
    Some(Matched {
        exact: is_available(&name),
        name,
        file,
    })
}

/// The font whose file calls itself `name`, "TimesNewRomanPS-BoldMT": its PostScript name, which
/// other programs store. As projects store it, and None if it is not here.
pub fn by_postscript(name: &str) -> Option<String> {
    let bare = |s: &str| -> String {
        let kept = s.chars().filter(|c| c.is_alphanumeric());
        kept.flat_map(char::to_lowercase).collect()
    };
    let wanted = bare(name);
    // Such a name begins with that of the family. Only those are opened.
    let near = families()
        .iter()
        .filter(|f| Some(bare(f)).is_some_and(|f| !f.is_empty() && wanted.starts_with(&f)));
    for family in near {
        let found = {
            let mut all = fonts();
            let all = &mut *all;
            let family = all.fonts.collection.family_by_name(family)?;
            family.fonts().iter().find_map(|f| {
                let data = f.load(Some(&mut all.fonts.source_cache))?;
                let font = skrifa::FontRef::from_index(data.as_ref(), f.index()).ok()?;
                let own = font
                    .localized_strings(StringId::POSTSCRIPT_NAME)
                    .english_or_first()?;
                (own.to_string() == name).then(|| style_name(&attributes_of(f)))
            })
        };
        if let Some(style) = found {
            return Some(join(family, &style));
        }
    }
    None
}

/// The family that the system has for a kind of font.
pub fn family_of(kind: Kind) -> Option<String> {
    let kind = match kind {
        Kind::Serif => GenericFamily::Serif,
        Kind::SansSerif => GenericFamily::SansSerif,
        Kind::Monospace => GenericFamily::Monospace,
        Kind::Cursive => GenericFamily::Cursive,
        Kind::Fantasy => GenericFamily::Fantasy,
    };
    let mut all = fonts();
    let collection = &mut all.fonts.collection;
    let id = collection.generic_families(kind).next()?;
    collection.family_name(id).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_font_is_found_by_the_name_in_its_file() {
        let of = |name| by_postscript(name);
        assert_eq!(of("IBMPlexSans").as_deref(), Some("IBM Plex Sans"));
        // What a file calls its style need not be what it is called here.
        let medium = of("IBMPlexSans-Medm");
        assert_eq!(medium.as_deref(), Some("IBM Plex Sans Medium"));
        assert_eq!(of("NoSuchFont-Bold"), None);
    }

    #[test]
    fn a_font_is_found_by_its_weight_and_slant() {
        let of = |weight, slant| matching("IBM Plex Sans", weight, 100.0, slant);
        let plain = of(400.0, Slant::Upright).expect("shipped");
        assert_eq!((plain.name.as_str(), plain.exact), ("IBM Plex Sans", true));
        let medium = of(500.0, Slant::Upright).expect("shipped");
        assert_eq!(medium.name, "IBM Plex Sans Medium");
        assert!(medium.exact && medium.file.name() != plain.file.name());
        let black = of(900.0, Slant::Upright).expect("the nearest one");
        assert!(!black.exact, "there is no such weight");
        assert!(matching("No Such Font", 400.0, 100.0, Slant::Upright).is_none());
    }
}
