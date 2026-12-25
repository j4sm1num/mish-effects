// SPDX-License-Identifier: GPL-3.0-only
//! Font files for others that draw text themselves, as the interface does.

use crate::fonts::{SHIPPED, fonts};
use crate::{DEFAULT_FONT, Style, layout};
use fontique::Blob;
use parley::FontData;
use skrifa::MetadataProvider;

/// A font: a file and which of the fonts in it. Its bytes are read from the disk when they
/// are needed.
#[derive(Clone)]
pub struct FontFile(FontData);

impl FontFile {
    pub(crate) fn new(bytes: Blob<u8>, index: u32) -> FontFile {
        FontFile(FontData::new(bytes, index))
    }

    /// Which of the fonts in the file it is.
    pub fn index(&self) -> u32 {
        self.0.index
    }

    /// Tells it from other fonts while the program runs.
    pub fn name(&self) -> String {
        format!("system-{}-{}", self.0.data.id(), self.0.index)
    }
}

impl std::fmt::Debug for FontFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_tuple("FontFile").field(&self.name()).finish()
    }
}

impl AsRef<[u8]> for FontFile {
    fn as_ref(&self) -> &[u8] {
        self.0.data.as_ref()
    }
}

/// The font that `letters` are written with: the first of `wanted` whose family is here, or
/// the one that the system has for them. None if there is no font for all of them.
pub fn file_for(letters: &str, wanted: &[&str]) -> Option<FontFile> {
    let here = |name: &&&str| {
        let family = crate::split(name).0;
        let known = fonts().fonts.collection.family_by_name(&family);
        known.is_some()
    };
    let font = wanted.iter().find(here).copied().unwrap_or(DEFAULT_FONT);
    let style = Style {
        font: font.to_owned(),
        ..Style::default()
    };
    let laid = layout(letters, &style);
    if laid.glyphs.iter().any(|g| g.glyph == 0) {
        return None;
    }
    let first = laid.glyphs.first()?;
    laid.faces.get(first.face).map(|f| FontFile(f.data.clone()))
}

/// If this computer has a font for every letter.
pub fn can_write(letters: &str) -> bool {
    file_for(letters, &[]).is_some()
}

/// If the program's own font has the letter.
pub fn ships(letter: char) -> bool {
    SHIPPED
        .iter()
        .find(|(family, ..)| *family == DEFAULT_FONT)
        .and_then(|(.., data)| skrifa::FontRef::new(data).ok())
        .is_some_and(|f| f.charmap().map(letter).is_some())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_have_a_font_file() {
        assert!(ships('Ж') && ships('é') && !ships('字'));
        let plex = file_for("Aя", &[]).expect("the shipped font");
        let bytes = SHIPPED[0].2;
        assert_eq!(plex.as_ref(), bytes);
        let mono = file_for("A", &["No Such Font", "IBM Plex Mono"]).expect("a font");
        assert_ne!(mono.as_ref(), bytes);
        assert_ne!(mono.name(), plex.name());
        // Nobody has letters for what is not assigned.
        assert!(!can_write("\u{0378}"));
    }
}
