// SPDX-License-Identifier: GPL-3.0-only
//! What a font can do beyond its letters: the features that can be switched on and off, the
//! axes of a variable font, and the letters it has small capitals for.

use crate::fonts::{Fonts, Resolved, fonts};
use skrifa::raw::TableProvider;
use skrifa::raw::tables::gsub::{AlternateSubst, Gsub, SingleSubst, SubstitutionSubtables};
use skrifa::raw::tables::layout::{FeatureList, FeatureParams};
use skrifa::string::StringId;
use skrifa::{FontRef, MetadataProvider, Tag};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError};

/// A feature that is a matter of taste. Those that writing needs are always on and not here.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Feature {
    pub tag: String,
    /// What the font calls it, if it says.
    pub name: Option<String>,
}

/// An axis of a variable font.
#[derive(Clone, Debug, PartialEq)]
pub struct Axis {
    pub tag: String,
    /// What the font calls it.
    pub name: String,
    pub least: f64,
    pub most: f64,
    /// Where the style that was asked for is on it.
    pub own: f64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Abilities {
    pub features: Vec<Feature>,
    pub axes: Vec<Axis>,
}

/// The features to choose from, next to the numbered ones, in the order they are shown.
/// Capitals and letters above the line have controls of their own.
pub const FEATURES: [&str; 23] = [
    "liga", "clig", "dlig", "hlig", "calt", "kern", "swsh", "cswh", "salt", "titl", "hist", "lnum",
    "onum", "pnum", "tnum", "frac", "afrc", "zero", "ordn", "sups", "subs", "sinf", "case",
];

/// If it is one of the sets "ss01" to "ss20", or of the variants "cv01" to "cv99".
fn is_numbered(tag: &str) -> bool {
    let number = |start: &str| tag.strip_prefix(start)?.parse::<u8>().ok();
    let of = |start, most| number(start).is_some_and(|n| (1..=most).contains(&n));
    tag.len() == 4 && (of("ss", 20) || of("cv", 99))
}

fn text_of(font: &FontRef<'_>, id: StringId) -> Option<String> {
    let name = font.localized_strings(id).english_or_first()?;
    let name: String = name.chars().collect();
    let name = name.trim();
    (!name.is_empty()).then(|| name.to_owned())
}

fn add_features(font: &FontRef<'_>, list: &FeatureList<'_>, to: &mut BTreeMap<String, Feature>) {
    for record in list.feature_records() {
        let tag = record.feature_tag().to_string();
        if !is_numbered(&tag) && !FEATURES.contains(&tag.as_str()) {
            continue;
        }
        let named = || {
            let feature = record.feature(list.offset_data()).ok()?;
            let id = match feature.feature_params()?.ok()? {
                FeatureParams::StylisticSet(p) => p.ui_name_id(),
                FeatureParams::CharacterVariant(p) => p.feat_ui_label_name_id(),
                FeatureParams::Size(_) => return None,
            };
            text_of(font, id)
        };
        let known = to.entry(tag.clone()).or_insert(Feature { tag, name: None });
        if known.name.is_none() {
            known.name = named();
        }
    }
}

fn features_of(font: &FontRef<'_>) -> Vec<Feature> {
    let mut all = BTreeMap::new();
    if let Ok(list) = font.gsub().and_then(|t| t.feature_list()) {
        add_features(font, &list, &mut all);
    }
    if let Ok(list) = font.gpos().and_then(|t| t.feature_list()) {
        add_features(font, &list, &mut all);
    }
    // Kerning is older than features.
    if font.kern().is_ok() {
        let tag = "kern".to_owned();
        let kern = Feature { tag, name: None };
        all.entry(kern.tag.clone()).or_insert(kern);
    }
    let mut out: Vec<Feature> = FEATURES.iter().filter_map(|t| all.remove(*t)).collect();
    out.extend(all.into_values());
    out
}

/// The letters that a feature puts others in the place of, one for one.
fn changed_by(font: &FontRef<'_>, tag: &[u8; 4]) -> HashSet<char> {
    fn glyphs(gsub: &Gsub<'_>, tag: Tag) -> Option<HashSet<u32>> {
        let features = gsub.feature_list().ok()?;
        let lookups = gsub.lookup_list().ok()?.lookups();
        let mut out = HashSet::new();
        let records = features.feature_records().iter();
        for record in records.filter(|r| r.feature_tag() == tag) {
            let Ok(feature) = record.feature(features.offset_data()) else {
                continue;
            };
            for i in feature.lookup_list_indices() {
                let Ok(lookup) = lookups.get(i.get().into()) else {
                    continue;
                };
                let mut add = |c: skrifa::raw::tables::layout::CoverageTable<'_>| {
                    out.extend(c.iter().map(|g| g.to_u32()));
                };
                match lookup.subtables() {
                    Ok(SubstitutionSubtables::Single(all)) => {
                        let covered = all.iter().flatten().filter_map(|t| match t {
                            SingleSubst::Format1(t) => t.coverage().ok(),
                            SingleSubst::Format2(t) => t.coverage().ok(),
                            SingleSubst::Format3(t) => t.coverage().ok(),
                            SingleSubst::Format4(t) => t.coverage().ok(),
                        });
                        covered.for_each(&mut add);
                    }
                    Ok(SubstitutionSubtables::Alternate(all)) => {
                        let covered = all.iter().flatten().filter_map(|t| match t {
                            AlternateSubst::Format1(t) => t.coverage().ok(),
                            AlternateSubst::Format2(t) => t.coverage().ok(),
                        });
                        covered.for_each(&mut add);
                    }
                    _ => {}
                }
            }
        }
        Some(out)
    }
    let found = font.gsub().ok().and_then(|t| glyphs(&t, Tag::new(tag)));
    let Some(found) = found.filter(|f| !f.is_empty()) else {
        return HashSet::new();
    };
    let map = font.charmap().mappings();
    let there = map.filter(|(_, glyph)| found.contains(&glyph.to_u32()));
    there.filter_map(|(c, _)| char::from_u32(c)).collect()
}

/// Something about the font that a name comes to. None if it cannot be read.
fn with_font<T>(
    all: &mut Fonts,
    font: &Resolved,
    f: impl FnOnce(&FontRef<'_>, &fontique::FontInfo) -> T,
) -> Option<T> {
    let family = all.fonts.collection.family_by_name(&font.family)?;
    let a = &font.attributes;
    let info = family.match_font(a.width, a.style, a.weight, true)?;
    let data = info.load(Some(&mut all.fonts.source_cache))?;
    let read = FontRef::from_index(data.as_ref(), info.index()).ok()?;
    Some(f(&read, info))
}

/// The letters that a font has small capitals for.
pub(crate) fn small_capitals(all: &mut Fonts, name: &str) -> Arc<HashSet<char>> {
    if let Some(known) = all.small.get(name) {
        return known.clone();
    }
    let font = all.resolve(name);
    let found = with_font(all, &font, |f, _| changed_by(f, b"smcp"));
    let found = Arc::new(found.unwrap_or_default());
    all.small.insert(name.to_owned(), found.clone());
    found
}

/// What the font that a project names can do.
pub fn abilities(name: &str) -> Arc<Abilities> {
    static KNOWN: Mutex<Option<HashMap<String, Arc<Abilities>>>> = Mutex::new(None);
    let known = || KNOWN.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(a) = known().get_or_insert_default().get(name) {
        return a.clone();
    }
    let found = {
        let mut all = fonts();
        let font = all.resolve(name);
        with_font(&mut all, &font, |f, info| {
            let a = &font.attributes;
            let style = info.synthesis(a.width, a.style, a.weight);
            let axis = |axis: skrifa::Axis| {
                let tag = axis.tag().to_string();
                let set = style.variation_settings();
                let own = set.filter(|(t, _)| t.to_bytes() == tag.as_bytes());
                let own = own.map(|(_, v)| v).last();
                let own = own.unwrap_or(axis.default_value());
                let [least, most] = [axis.min_value(), axis.max_value()];
                Axis {
                    name: text_of(f, axis.name_id()).unwrap_or_else(|| tag.clone()),
                    tag,
                    least: least.into(),
                    most: most.into(),
                    own: own.clamp(least, most.max(least)).into(),
                }
            };
            let axes = f.axes();
            let shown = axes
                .iter()
                .filter(|a| !a.is_hidden() && a.max_value() > a.min_value());
            Abilities {
                features: features_of(f),
                axes: shown.map(axis).collect(),
            }
        })
    };
    let found = Arc::new(found.unwrap_or_default());
    let mut known = known();
    let known = known.get_or_insert_default();
    // Every weight that was tried has a name of its own.
    if known.len() > 512 {
        known.clear();
    }
    known.insert(name.to_owned(), found.clone());
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{families, join, styles};

    #[test]
    fn the_shipped_fonts_say_what_they_can_do() {
        let sans = abilities("IBM Plex Sans");
        let tags: Vec<&str> = sans.features.iter().map(|f| f.tag.as_str()).collect();
        let want = [
            "liga", "kern", "salt", "lnum", "onum", "frac", "zero", "ordn", "sups", "subs", "sinf",
            "ss01", "ss02", "ss03", "ss04", "ss05", "ss06",
        ];
        assert_eq!(tags, want);
        assert!(sans.axes.is_empty());
        assert!(!is_numbered("ss21") && !is_numbered("ss00") && !is_numbered("ssty"));
        assert!(is_numbered("cv99") && !is_numbered("cv1"));
        // One that is not here does what the font in its place can.
        assert_eq!(abilities("No Such Font"), sans);
    }

    #[test]
    fn letters_that_a_feature_changes_are_found() {
        let mut all = fonts();
        let font = all.resolve("IBM Plex Sans");
        let zero = with_font(&mut all, &font, |f, _| changed_by(f, b"zero"));
        assert!(zero.is_some_and(|z| z.contains(&'0') && !z.contains(&'1')));
        assert!(small_capitals(&mut all, "IBM Plex Sans").is_empty());
    }

    /// Whatever is installed: nothing fails, and a style is within the axes of its font.
    #[test]
    fn every_font_of_this_computer_can_be_asked() {
        for f in families() {
            for s in styles(f) {
                let a = abilities(&join(f, &s));
                for x in &a.axes {
                    assert!(x.least < x.most && !x.name.is_empty(), "{f} {s}: {x:?}");
                    assert!((x.least..=x.most).contains(&x.own), "{f} {s}: {x:?}");
                }
            }
            small_capitals(&mut fonts(), f);
        }
    }
}
