// SPDX-License-Identifier: GPL-3.0-only
//! Fonts as they are: their names in their own letters for lists of fonts, and the files of a
//! family for an interface that is set in it.

use crate::fonts::fonts;
use crate::raster::rasterize;
use crate::{FontFile, Raster, Style};
use fontique::{FontStyle, FontWeight, FontWidth};
use skrifa::raw::TableProvider;
use skrifa::{FontRef, MetadataProvider, instance::LocationRef, instance::Size};

/// One weight of a family.
#[derive(Clone, Debug)]
pub struct Weighted {
    pub file: FontFile,
    /// The weight to set on the axis of a font that has them all in one file.
    pub axis: Option<f32>,
    /// How far apart its lines are, in parts of the size.
    pub line: f32,
}

/// The upright font of the family that is nearest to this weight, 400 being the regular one.
pub fn weighted(family: &str, weight: f32) -> Option<Weighted> {
    let mut all = fonts();
    let all = &mut *all;
    let family = all.fonts.collection.family_by_name(family)?;
    let want = FontWeight::new(weight);
    let font = family.match_font(FontWidth::NORMAL, FontStyle::Normal, want, false)?;
    let data = font.load(Some(&mut all.fonts.source_cache))?;
    let m = {
        let font = FontRef::from_index(data.as_ref(), font.index()).ok()?;
        font.metrics(Size::new(1.0), LocationRef::default())
    };
    Some(Weighted {
        axis: font.has_weight_axis().then_some(weight),
        line: m.ascent - m.descent + m.leading,
        file: FontFile::new(data, font.index()),
    })
}

/// If the family has all these letters itself, and as letters: a font of symbols has pictures
/// in their places.
pub fn writes(family: &str, letters: &str) -> bool {
    let Some(w) = weighted(family, 400.0) else {
        return false;
    };
    let Ok(font) = FontRef::from_index(w.file.as_ref(), w.file.index()) else {
        return false;
    };
    // The kind of a family in PANOSE: 5 are symbols. Bodoni Ornaments of macOS says there and
    // everywhere else that it has letters, so its name has to tell.
    let pictures = font.os2().is_ok_and(|t| t.panose_10().first() == Some(&5))
        || ["Ornaments", "Dingbats"]
            .iter()
            .any(|n| family.ends_with(n));
    let map = font.charmap();
    let has = |c: char| map.map(c).is_some_and(|g| g.to_u32() != 0);
    !pictures && !map.is_symbol() && letters.chars().filter(|c| !c.is_whitespace()).all(has)
}

/// If all digits are as wide, so that a number that changes does not move.
pub fn digits_are_even(family: &str) -> bool {
    let Some(w) = weighted(family, 400.0) else {
        return false;
    };
    let Ok(font) = FontRef::from_index(w.file.as_ref(), w.file.index()) else {
        return false;
    };
    let map = font.charmap();
    let wide = font.glyph_metrics(Size::new(1000.0), LocationRef::default());
    let of = |c: char| wide.advance_width(map.map(c)?);
    let zero = of('0');
    zero.is_some_and(|z| ('1'..='9').all(|c| of(c).is_some_and(|w| (w - z).abs() < 1.0)))
}

/// The name of a family in its own letters, not higher than `height` pixels and about as large
/// as text of `size` pixels beside it. None if the family cannot write its name.
pub fn specimen(family: &str, size: f64, height: f64) -> Option<Raster> {
    if !writes(family, family) {
        return None;
    }
    let at = |size: f64| {
        let style = Style {
            font: family.to_owned(),
            size,
            ..Style::default()
        };
        rasterize(family, &style, 1.0)
    };
    let mut r = at(size);
    if f64::from(r.height) > height {
        r = at(size * height / f64::from(r.height));
    }
    (r.width > 0).then_some(r)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::families;

    #[test]
    fn a_family_shows_its_name_in_its_own_letters() {
        let sans = specimen("IBM Plex Sans", 26.0, 40.0).expect("the shipped font");
        let mono = specimen("IBM Plex Mono", 26.0, 40.0).expect("the shipped font");
        assert_ne!((sans.width, sans.alpha), (mono.width, mono.alpha));
        let low = specimen("IBM Plex Sans", 26.0, 10.0).expect("smaller");
        assert!(low.height <= 12, "{}", low.height);
        assert!(specimen("No Such Font", 26.0, 40.0).is_none());
    }

    #[test]
    fn letters_that_are_missing_are_not_written() {
        assert!(writes("IBM Plex Sans", "Aя é"));
        assert!(!writes("IBM Plex Sans", "字"));
        let light = weighted("IBM Plex Sans", 400.0).expect("regular");
        let bold = weighted("IBM Plex Sans", 600.0).expect("semibold");
        assert_ne!(light.file.name(), bold.file.name());
        assert!((1.0..1.6).contains(&light.line), "{}", light.line);
        assert!(digits_are_even("IBM Plex Mono") && !digits_are_even("No Such Font"));
    }

    /// Whatever is installed: nothing fails, and pictures are not taken for letters.
    #[test]
    fn every_font_of_this_computer_can_be_shown() {
        for f in families() {
            if let Some(r) = specimen(f, 26.0, 40.0) {
                assert!(r.width > 0 && r.height <= 42, "{f}: {}", r.height);
            }
            let symbols = ["Wingdings", "Webdings", "Zapf Dingbats", "Bodoni Ornaments"];
            assert!(!(symbols.contains(&f.as_str()) && writes(f, "Aa")), "{f}");
        }
    }
}
