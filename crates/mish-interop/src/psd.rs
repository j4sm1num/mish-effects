// SPDX-License-Identifier: GPL-3.0-only
//! A Photoshop file, PSD or PSB, as layers.
//!
//! The file is taken apart in [`file`], which knows nothing of projects; [`layers`] makes of it
//! what a composition holds. Every layer of the file has its pixels in it, also texts and
//! shapes, so what has no counterpart here still looks right as a picture.

mod bytes;
mod color;
mod file;
mod layers;
mod pixels;
#[cfg(test)]
mod tests;
mod texts;
mod values;

use crate::svg::{Drawing, Error, Names, clean};
use file::Broken;
use mish_core::project::MAX_COMP_SIDE;
use std::panic::{AssertUnwindSafe, catch_unwind};

/// A file larger than this is not read.
pub const MAX_BYTES: usize = 1 << 30;
/// A file with more layers than this is not read: no timeline could show them.
pub const MAX_LAYERS: usize = 2000;

pub fn is_psd(data: &[u8]) -> bool {
    data.starts_with(b"8BPS")
}

pub fn read(data: &[u8], names: &Names<'_>) -> Result<Drawing, Error> {
    if data.len() > MAX_BYTES {
        return Err(Error::TooLarge(MAX_BYTES));
    }
    // Colour profiles in it are read by a library: a damaged one must not end the program.
    catch_unwind(AssertUnwindSafe(|| opened(data, names)))
        .unwrap_or_else(|_| Err(Error::NotPsd("something in it cannot be read".to_owned())))
}

fn opened(data: &[u8], names: &Names<'_>) -> Result<Drawing, Error> {
    let file = file::read(data).map_err(|e| {
        Error::NotPsd(match e {
            Broken::Not => "it does not begin as one".to_owned(),
            Broken::Ends(part) => format!("its {part} are cut off or damaged"),
            Broken::Kind => "a version or a kind of picture that is not known".to_owned(),
        })
    })?;
    let size = file.header.size;
    if size.contains(&0) {
        return Err(Error::NoSize);
    }
    if size.iter().any(|s| *s > MAX_COMP_SIDE as usize) {
        return Err(Error::TooWide);
    }
    let mut r = layers::Reader::new(&file, names);
    let mut all = r.all()?;
    if all.is_empty() {
        all.extend(r.whole());
    }
    if all.is_empty() {
        return Err(Error::Empty);
    }
    let sheets = r.sheets.iter().flat_map(|s| &s.layers);
    let props = all.iter().chain(sheets).flat_map(|l| l.props.walk());
    if props.into_iter().any(|(_, p)| !p.value.is_valid()) {
        return Err(Error::NotPsd("a number in it is too large".to_owned()));
    }
    let folder = (!r.sheets.is_empty() || !r.pictures.is_empty()).then(|| {
        let name = format!("{} – {}", names.layer, names.parts);
        (r.id(), clean(&name))
    });
    Ok(Drawing {
        size: size.map(|s| s as f64),
        layers: all,
        left_out: r.left_out(),
        folder,
        film: None,
        ids: r.next,
        sheets: r.sheets,
        pictures: r.pictures,
    })
}

/// The whole picture as the file has it, a PNG file: what its layers should look like.
pub fn flattened(data: &[u8]) -> Option<std::sync::Arc<Vec<u8>>> {
    let file = file::read(data).ok()?;
    if !file.whole {
        return None;
    }
    let names = Names::default();
    let mut r = layers::Reader::new(&file, &names);
    r.whole()?;
    r.pictures.pop().map(|p| p.data)
}
