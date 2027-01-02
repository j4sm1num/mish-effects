// SPDX-License-Identifier: GPL-3.0-only
//! Drawings among what is imported, SVG, PDF, PSD and Lottie files: reading one, and the list of
//! what layers cannot hold; also that of what an animation does not hold.

use crate::dialogs::{self, Outcome};
use crate::i18n::{tr, trf};
use crate::{why::why, widgets};
use egui::{Color32, RichText};
use mish_core::project::MAX_COMP_SIDE;
use mish_interop::lottie::save::Lost as Kind;
use mish_interop::svg::{self, Drawing, LeftOut, Names, What};
pub use mish_interop::{KINDS, is_drawing};
use std::io::Read;
use std::path::Path;

/// Names for what has none in a file, in the language of the window.
pub fn names() -> Names<'static> {
    Names {
        layer: "",
        group: tr("shape-group"),
        shape: tr("drawing-shape"),
        path: tr("shape-path"),
        fill: tr("shape-fill"),
        stroke: tr("shape-stroke"),
        clip: tr("drawing-clip"),
        text: tr("layer-text"),
        picture: tr("drawing-picture"),
        mask: tr("mask-name"),
        pattern: tr("drawing-pattern"),
        shadow: tr("effect-drop_shadow"),
        parts: tr("drawing-parts"),
    }
}

/// Whether a file in a folder is a drawing. Much else is written as JSON, and only what may be an
/// animation is taken without being asked for by its name.
pub fn is_found(file: &Path) -> bool {
    let json = file
        .extension()
        .is_some_and(|x| x.eq_ignore_ascii_case("json"));
    if !json {
        return is_drawing(file);
    }
    let small = std::fs::metadata(file).is_ok_and(|m| m.len() <= svg::MAX_BYTES as u64);
    let data = small.then(|| std::fs::read(file).ok()).flatten();
    data.is_some_and(|d| {
        let has = |word: &[u8]| d.windows(word.len()).any(|w| w == word);
        mish_interop::lottie::is_lottie(&d) && has(b"\"layers\"") && has(b"\"fr\"")
    })
}

/// Read a drawing. Gives the name of its composition as well: that of the file.
pub fn read(file: &Path, names: &Names<'_>) -> Result<(String, Drawing), String> {
    let name = file
        .file_stem()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut data = Vec::new();
    // One byte more than is read says that there are too many.
    let mut all = || {
        let mut f = std::fs::File::open(file)?;
        f.by_ref().take(64).read_to_end(&mut data)?;
        let rest = mish_interop::most(&data) + 1 - data.len();
        f.take(rest as u64).read_to_end(&mut data)
    };
    all().map_err(|e| why(&e))?;
    let names = Names {
        layer: &name,
        ..*names
    };
    let drawing = mish_interop::read(&data, &names).map_err(|e| why(&e))?;
    Ok((name, drawing))
}

/// Why a file is not read, in the language of the window.
pub fn refusal(e: &svg::Error) -> String {
    let limit = |key: &str, n: usize| trf(key, &[("n", (n as i64).into())]);
    match e {
        svg::Error::TooLarge(most) => limit("why-drawing-large", most >> 20),
        svg::Error::Packed => tr("why-drawing-packed").to_owned(),
        svg::Error::NotSvg(e) => trf("why-drawing-damaged", &[("why", e.as_str().into())]),
        svg::Error::NoSize => tr("why-drawing-no-size").to_owned(),
        svg::Error::TooWide => limit("why-drawing-wide", MAX_COMP_SIDE as usize),
        svg::Error::TooManyShapes => limit("why-drawing-shapes", svg::MAX_SHAPES),
        svg::Error::TooManyLayers => limit("why-drawing-layers", mish_interop::psd::MAX_LAYERS),
        svg::Error::NotPsd(e) => trf("why-drawing-psd", &[("why", e.as_str().into())]),
        svg::Error::NotLottie(e) => trf("why-drawing-lottie", &[("why", e.as_str().into())]),
        svg::Error::Empty => tr("why-drawing-empty").to_owned(),
        svg::Error::NotPdf(e) => trf("why-drawing-pdf", &[("why", e.as_str().into())]),
        svg::Error::Locked => tr("why-drawing-locked").to_owned(),
        svg::Error::PostScript => tr("why-drawing-postscript").to_owned(),
        svg::Error::TooLong => tr("why-drawing-slow").to_owned(),
    }
}

/// What did not come over, by the names of the files.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Missed(pub Vec<(String, Vec<LeftOut>)>);

fn said(what: What) -> &'static str {
    tr(match what {
        What::Text => "drawing-left-text",
        What::Font => "drawing-left-font",
        What::Picture => "drawing-left-picture",
        What::Pattern => "drawing-left-pattern",
        What::Mask => "drawing-left-mask",
        What::Filter => "drawing-left-filter",
        What::Light => "drawing-left-light",
        What::GroupOpacity => "drawing-left-group-opacity",
        What::GroupBlend => "drawing-left-group-blend",
        What::Isolation => "drawing-left-isolation",
        What::FocalPoint => "drawing-left-focal-point",
        What::Spread => "drawing-left-spread",
        What::StretchedLine => "drawing-left-stretched-line",
        What::Dashes => "drawing-left-dashes",
        What::Clip => "drawing-left-clip",
        What::Pages => "drawing-left-pages",
        What::Shading => "drawing-left-shading",
        What::Knockout => "drawing-left-knockout",
        What::Adjustment => "drawing-left-adjustment",
        What::Style => "drawing-left-style",
        What::Range => "drawing-left-range",
        What::Through => "drawing-left-through",
        What::Inside => "drawing-left-inside",
        What::Lettering => "drawing-left-lettering",
        What::Typeface => "drawing-left-typeface",
        What::Painted => "drawing-left-painted",
        What::Unpainted => "drawing-left-unpainted",
        What::Unknown => "drawing-left-unknown",
        What::Expression => "drawing-left-expression",
        What::Animator => "drawing-left-animator",
        What::Depth => "drawing-left-depth",
        What::Skew => "drawing-left-skew",
        What::PaintBlend => "drawing-left-paint-blend",
        What::OtherFont => "drawing-left-other-font",
    })
}

/// What an animation does not hold: each with how often, and the layer where it was first.
#[derive(Clone, Debug, PartialEq)]
pub struct Lost {
    /// Of the file.
    pub name: String,
    pub list: Vec<(Kind, usize, String)>,
}

fn told(what: Kind) -> &'static str {
    tr(match what {
        Kind::Expression => "lottie-lost-expression",
        Kind::Space => "lottie-lost-space",
        Kind::Film => "lottie-lost-film",
        Kind::Picture => "lottie-lost-picture",
        Kind::Sound => "lottie-lost-sound",
        Kind::Effect => "lottie-lost-effect",
        Kind::Adjustment => "lottie-lost-adjustment",
        Kind::Blending => "lottie-lost-blending",
        Kind::Feather => "lottie-lost-feather",
        Kind::MaskMode => "lottie-lost-mask-mode",
        Kind::MotionBlur => "lottie-lost-motion-blur",
        Kind::Emoji => "lottie-lost-emoji",
        Kind::Forms => "lottie-lost-forms",
    })
}

/// A line of such a list: what it is, how often, and where first.
type Line<'a> = (&'static str, usize, &'a str);

/// The list of what did not come over, file by file.
pub fn missed(ctx: &egui::Context, m: &Missed) -> Outcome {
    let all = m.0.iter().map(|(file, list)| {
        let lines = list.iter().map(|l| (said(l.what), l.times, l.at.as_str()));
        (file.as_str(), lines.collect())
    });
    let words = ["drawing-missed-title", "drawing-missed-body"];
    listed(ctx, "drawing-missed", words, &all.collect::<Vec<_>>())
}

/// The list of what an animation does not hold.
pub fn lost(ctx: &egui::Context, l: &Lost) -> Outcome {
    let lines = l.list.iter().map(|(k, n, at)| (told(*k), *n, at.as_str()));
    let words = ["lottie-lost-title", "lottie-lost-body"];
    let all = [(l.name.as_str(), lines.collect())];
    listed(ctx, "lottie-lost", words, &all)
}

fn listed(
    ctx: &egui::Context,
    id: &'static str,
    [title, body]: [&str; 2],
    all: &[(&str, Vec<Line<'_>>)],
) -> Outcome {
    let mut out = Outcome::Stay;
    let resp = crate::movable::Window::new(egui::Id::unique(id))
        .frame(dialogs::frame(ctx))
        .show(ctx, |ui| {
            ui.set_width(480.0);
            let dim = widgets::palette(ui).text_dim;
            dialogs::title(ui, tr(title));
            ui.add_space(4.0);
            ui.label(RichText::new(tr(body)).color(dim));
            ui.add_space(8.0);
            let most = (ui.ctx().content_rect().height() - 260.0).clamp(80.0, 360.0);
            dialogs::scrolled(ui).max_height(most).show(ui, |ui| {
                ui.set_width(ui.available_width());
                for (file, list) in all {
                    ui.add(egui::Label::new(RichText::new(*file).strong()).truncate());
                    for (said, times, at) in list {
                        let times = [("n", (*times as i64).into())];
                        let mut more = trf("drawing-missed-times", &times);
                        if !at.is_empty() {
                            let at = [("name", (*at).into())];
                            more = format!("{more} {}", trf("drawing-missed-at", &at));
                        }
                        ui.label(*said);
                        ui.add(egui::Label::new(RichText::new(more).color(dim)).truncate());
                        ui.add_space(4.0);
                    }
                    ui.add_space(6.0);
                }
            });
            ui.add_space(12.0);
            dialogs::last_row(ui, |ui| {
                let text = RichText::new(tr("button-ok")).color(Color32::BLACK);
                let ok = egui::Button::new(text).fill(widgets::palette(ui).main);
                if ui.add(ok).clicked() {
                    out = Outcome::Close;
                }
            });
        });
    if out == Outcome::Stay && resp.should_close() {
        out = Outcome::Close;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use mish_core::effect::Effect;
    use std::collections::BTreeSet;

    /// The import cannot see the effects it names: here both are known.
    #[test]
    fn a_drawing_has_effects_as_they_are() {
        let file = br##"<svg xmlns="http://www.w3.org/2000/svg" width="200" height="100">
            <filter id="s" x="-1" y="-1" width="3" height="3"><feDropShadow dx="3" dy="4" stdDeviation="2"/></filter>
            <filter id="g" color-interpolation-filters="sRGB"><feColorMatrix type="saturate" values="0.3"/></filter>
            <filter id="b" x="-1" y="-1" width="3" height="3"><feGaussianBlur stdDeviation="6 2"/></filter>
            <filter id="f" x="-1" y="-1" width="3" height="3"><feFlood flood-color="#f00"/><feComposite in2="SourceAlpha" operator="in"/><feOffset dx="5"/></filter>
            <pattern id="p" width="10" height="10" patternUnits="userSpaceOnUse"><circle cy="5" r="3"/></pattern>
            <g filter="url(#s)"><rect width="20" height="20"/></g>
            <rect x="30" width="20" height="20" fill="red" filter="url(#g)"/>
            <rect x="60" width="20" height="20" filter="url(#b)"/>
            <rect x="90" width="20" height="20" filter="url(#f)"/>
            <rect x="120" width="50" height="50" fill="url(#p)"/>
        </svg>"##;
        let d = svg::read(file, &Names::default()).expect("reads");
        assert!(d.left_out.is_empty(), "{:?}", d.left_out);
        let mut seen = BTreeSet::new();
        let sheets = d.sheets.iter().flat_map(|s| &s.layers);
        for l in d.layers.iter().chain(sheets) {
            for e in &l.effects {
                let known = mish_effects::find(&e.kind).expect("an effect of the program");
                seen.insert(known.id);
                for p in known.params {
                    let own = l.props.get(&Effect::prop(e.id, p.id));
                    let own = own.unwrap_or_else(|| panic!("{} has no {}", known.id, p.id));
                    assert_eq!(own.value.kind(), p.value_kind(), "{} {}", known.id, p.id);
                }
                let prefix = format!("effects.{}.", e.id.0);
                let all = l.props.walk();
                let own = all
                    .iter()
                    .filter(|(path, _)| path.join(".").starts_with(&prefix));
                assert_eq!(
                    own.count(),
                    known.params.len(),
                    "{}: nothing more",
                    known.id
                );
            }
        }
        let want = [
            "channel_mixer",
            "drop_shadow",
            "fill",
            "gaussian_blur",
            "motion_tile",
        ];
        assert_eq!(seen.into_iter().collect::<Vec<_>>(), want);
    }

    #[test]
    fn only_animations_are_found_among_data() {
        let dir = std::env::temp_dir().join(format!("mish-found-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let found = |name: &str, data: &[u8]| {
            let file = dir.join(name);
            std::fs::write(&file, data).expect("writes");
            is_found(&file)
        };
        let moving = include_bytes!("../../mish-interop/tests/lottie/ellipse.json");
        assert!(found("moving.JSON", moving));
        assert!(!found("package.json", br#"{"name": "site", "layers": 3}"#));
        assert!(found("logo.svg", b"<svg/>"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A file says itself what it is, and why it is not read is said in words.
    #[test]
    fn a_page_is_read_by_what_is_in_it() {
        let dir = std::env::temp_dir().join(format!("mish-page-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let page = include_bytes!("../../mish-interop/tests/pdf/hand/turned.pdf");
        let file = dir.join("Logo.AI");
        std::fs::write(&file, page).expect("writes");
        assert!(is_drawing(&file));
        let (name, d) = read(&file, &names()).expect("reads");
        assert_eq!((name.as_str(), d.size), ("Logo", [160.0, 200.0]));
        assert_eq!(d.left_out.len(), 1);
        assert_eq!(said(d.left_out[0].what), tr("drawing-left-pages"));
        std::fs::write(&file, b"%!PS-Adobe-3.0").expect("writes");
        let why = read(&file, &names()).expect_err("no page in it");
        assert_eq!(why, tr("why-drawing-postscript"));
        let layers = include_bytes!("../../mish-interop/tests/psd/curves.psd");
        std::fs::write(&file, layers).expect("writes");
        let (_, d) = read(&file, &names()).expect("reads");
        assert_eq!(said(d.left_out[0].what), tr("drawing-left-adjustment"));
        std::fs::write(&file, &layers[..40]).expect("writes");
        let why = read(&file, &names()).expect_err("it is cut off");
        assert!(why.contains("PSD"), "{why}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
