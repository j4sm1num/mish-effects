// SPDX-License-Identifier: GPL-3.0-only
//! Names of the files of an image sequence. Only the names: nothing here looks at a disk.

use std::path::{Path, PathBuf};

/// File types that hold one picture.
const PICTURES: [&str; 9] = [
    "png", "jpg", "jpeg", "tif", "tiff", "dpx", "exr", "webp", "bmp",
];

/// Whether a file is a single picture, by its type.
pub fn is_picture(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| PICTURES.iter().any(|p| e.eq_ignore_ascii_case(p)))
}

/// The file for frame `number` of an image sequence whose frames are named like `path`:
/// the last run of digits in the file name is replaced, keeping its width.
pub fn sequence_frame_path(path: &Path, number: u32) -> Option<PathBuf> {
    let (before, digits, after) = frame_number(path)?;
    let width = digits.len();
    Some(path.with_file_name(format!("{before}{number:0width$}{after}")))
}

/// The number in a file name that tells the frames of a sequence apart, the last run of
/// digits, with what is before and after it.
pub fn frame_number(path: &Path) -> Option<(&str, &str, &str)> {
    let name = path.file_name()?.to_str()?;
    let stem_end = name.rfind('.').unwrap_or(name.len());
    let stem = &name[..stem_end];
    let end = stem.rfind(|c: char| c.is_ascii_digit())? + 1;
    // Digits are one byte each, so counting them back from `end` stays on character
    // boundaries whatever the letters before them are.
    let digits = stem[..end]
        .bytes()
        .rev()
        .take_while(u8::is_ascii_digit)
        .count();
    let start = end - digits;
    Some((&name[..start], &name[start..end], &name[end..]))
}
