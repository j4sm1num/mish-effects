// SPDX-License-Identifier: GPL-3.0-only
//! A PDF file, or an Illustrator file with a PDF in it, as layers.
//!
//! `hayro-interpret` goes through what the first page draws: paths, letters, pictures, clips,
//! groups and masks. Here that is written down as an SVG drawing and given to [`crate::svg`],
//! so that both kinds of files become layers in one way. Letters come as outlines: a PDF says
//! where each of them stands, and not what the lines of a text are.
//!
//! Such files come from anywhere. The page is read on a thread of its own, which has a time to
//! be ready in, and a fault of the library ends that thread and not the program.

mod page;
mod paint;
#[cfg(test)]
mod tests;
mod tree;

use crate::svg::{Drawing, Error, LeftOut, MAX_BYTES, Names, What};
use hayro_interpret::hayro_syntax::{DecryptionError, LoadPdfError, Pdf};
use hayro_interpret::{
    Context, InterpreterCache, InterpreterSettings, InterpreterWarning, TransformExt,
    interpret_page,
};
use mish_vector::kurbo::Rect;
use page::Page;
use std::collections::BTreeMap;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

/// A page that takes longer than this is not carried over.
const TIME: Duration = Duration::from_secs(60);
/// How much longer the thread is waited for: it looks at the time with everything it draws.
const GRACE: Duration = Duration::from_secs(5);
/// Forms, groups and masks lie in each other, and each takes some of the stack.
const STACK: usize = 64 << 20;

/// What was left out so far: how often, and the name of the first.
type Left = BTreeMap<What, (usize, String)>;

/// A page written down as a drawing.
struct Written {
    svg: String,
    pictures: Vec<Arc<Vec<u8>>>,
    left: Left,
}

/// Why going through a page was given up, thrown through the library that goes through it.
struct Stop(Error);

fn note(left: &mut Left, what: What, at: &str) {
    let known = left.entry(what).or_insert_with(|| (0, at.to_owned()));
    known.0 += 1;
}

/// Whether a file is a PDF, or has one in it from its beginning as those of Illustrator do.
pub fn is_pdf(data: &[u8]) -> bool {
    let start = &data[..data.len().min(1024)];
    start.windows(5).any(|w| w == b"%PDF-")
}

/// Whether a file is PostScript: what Illustrator wrote before it wrote PDF.
pub fn is_postscript(data: &[u8]) -> bool {
    data.starts_with(b"%!PS") || data.starts_with(&[0xc5, 0xd0, 0xd3, 0xc6])
}

/// Read the first page of a PDF file.
pub fn read(data: &[u8], names: &Names<'_>) -> Result<Drawing, Error> {
    if data.len() > MAX_BYTES {
        return Err(Error::TooLarge(MAX_BYTES));
    }
    let data = data.to_vec();
    let (send, receive) = mpsc::channel();
    std::thread::Builder::new()
        .name("pdf".to_owned())
        .stack_size(STACK)
        .spawn(move || {
            let all = catch_unwind(AssertUnwindSafe(|| written(data, Instant::now() + TIME)));
            let all = all.unwrap_or_else(|why| match why.downcast::<Stop>() {
                Ok(stop) => Err(stop.0),
                Err(_) => Err(broken()),
            });
            // Nobody listens any more if it took too long.
            let _ = send.send(all);
        })
        .map_err(|e| Error::NotPdf(e.to_string()))?;
    let page = match receive.recv_timeout(TIME + GRACE) {
        Ok(page) => page?,
        Err(mpsc::RecvTimeoutError::Timeout) => return Err(Error::TooLong),
        Err(mpsc::RecvTimeoutError::Disconnected) => return Err(broken()),
    };
    let drawing = crate::svg::read_with(page.svg.as_bytes(), names, &page.pictures);
    let mut drawing = drawing.map_err(|e| match e {
        Error::NotSvg(why) => Error::NotPdf(why),
        e => e,
    })?;
    let mut left = page.left;
    for l in std::mem::take(&mut drawing.left_out) {
        let known = left.entry(l.what).or_insert((0, l.at));
        known.0 += l.times;
    }
    let left = left.into_iter();
    drawing.left_out = left
        .map(|(what, (times, at))| LeftOut { what, times, at })
        .collect();
    Ok(drawing)
}

fn broken() -> Error {
    Error::NotPdf("its content is broken".to_owned())
}

// NOTE: the library unpacks a stream to its end, however large that is, and no limit can be set
// from here. A small file made for it can take all the memory.
fn written(data: Vec<u8>, until: Instant) -> Result<Written, Error> {
    let pdf = Pdf::new(data).map_err(|e| match e {
        LoadPdfError::Decryption(DecryptionError::PasswordProtected) => Error::Locked,
        e => Error::NotPdf(e.to_string()),
    })?;
    let pages = pdf.pages();
    let first = pages
        .first()
        .ok_or_else(|| Error::NotPdf("it has no pages".to_owned()))?;
    let (width, height) = first.render_dimensions();
    let (width, height) = (f64::from(width), f64::from(height));
    if !(width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0) {
        return Err(Error::NoSize);
    }
    // What the library says while it goes through the page.
    let said = Arc::new(Mutex::new(Left::new()));
    let mut settings = InterpreterSettings::default();
    let (inside, here) = (settings.font_resolver.clone(), said.clone());
    settings.font_resolver = Arc::new(move |query| {
        if let Ok(mut left) = here.lock() {
            note(&mut left, What::Font, "");
        }
        inside(query)
    });
    let here = said.clone();
    settings.warning_sink = Arc::new(move |w| {
        let what = match w {
            InterpreterWarning::UnsupportedFont => What::Font,
            InterpreterWarning::ImageDecodeFailure => What::Picture,
            _ => return,
        };
        if let Ok(mut left) = here.lock() {
            note(&mut left, what, "");
        }
    });
    let canvas = Rect::new(0.0, 0.0, width, height);
    let cache = InterpreterCache::new();
    let to = first.initial_transform(true).to_kurbo();
    let mut context = Context::new(to, canvas, &cache, pdf.xref(), settings);
    let mut page = Page::new(canvas, until);
    interpret_page(first, &mut context, &mut page);
    let (svg, pictures, mut left) = page.finish();
    if pages.len() > 1 {
        left.insert(What::Pages, (pages.len() - 1, String::new()));
    }
    if let Ok(said) = said.lock() {
        for (what, (times, at)) in said.iter() {
            left.entry(*what).or_insert_with(|| (0, at.clone())).0 += times;
        }
    }
    Ok(Written {
        svg,
        pictures,
        left,
    })
}
