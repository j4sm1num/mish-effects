// SPDX-License-Identifier: GPL-3.0-only
//! Files of other programs as what a project here is made of.
//!
//! So far: SVG, PDF and Illustrator files as shape layers, PSD files with theirs, Lottie
//! animations, and projects of After Effects that a script has written there. See
//! docs/ARCHITECTURE.md; what is read and how far is tracked in docs/PARITY.md.
#![forbid(unsafe_code)]

pub mod lottie;
pub mod mishx;
pub mod pdf;
pub mod psd;
pub mod svg;
#[cfg(test)]
mod testing;

/// Files that are read as drawings, by extension.
pub const KINDS: &[&str] = &["svg", "pdf", "ai", "psd", "psb", "json"];

pub fn is_drawing(file: &std::path::Path) -> bool {
    let kind = file.extension().and_then(|x| x.to_str());
    kind.is_some_and(|x| KINDS.iter().any(|k| x.eq_ignore_ascii_case(k)))
}

/// How many bytes a file that begins with these may have to be read.
pub fn most(start: &[u8]) -> usize {
    if psd::is_psd(start) {
        psd::MAX_BYTES
    } else {
        svg::MAX_BYTES
    }
}

/// Read a drawing of any kind that is known here. What kind it is the file says itself: its
/// name may say something else.
pub fn read(data: &[u8], names: &svg::Names<'_>) -> Result<svg::Drawing, svg::Error> {
    if pdf::is_pdf(data) {
        pdf::read(data, names)
    } else if psd::is_psd(data) {
        psd::read(data, names)
    } else if pdf::is_postscript(data) {
        Err(svg::Error::PostScript)
    } else if lottie::is_lottie(data) {
        lottie::read(data, names)
    } else {
        svg::read(data, names)
    }
}
