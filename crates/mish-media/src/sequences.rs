// SPDX-License-Identifier: GPL-3.0-only
//! Finding image sequences: pictures whose names differ only in a number that goes up by
//! one, such as `shot_0001.png`, `shot_0002.png`.

use crate::source::{frame_number, sequence_frame_path};
use std::collections::{BTreeMap, HashMap};
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// File types that hold one picture.
const PICTURES: [&str; 9] = [
    "png", "jpg", "jpeg", "tif", "tiff", "dpx", "exr", "webp", "bmp",
];

/// Fewer pictures in a row are not taken for a sequence: photos have such names too.
pub const MIN_FRAMES: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Found {
    File(PathBuf),
    Sequence {
        /// The file of the first frame.
        first: PathBuf,
        /// First and last frame number.
        range: [u32; 2],
    },
}

fn is_picture(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| PICTURES.iter().any(|p| e.eq_ignore_ascii_case(p)))
}

/// Digits in the number of the next frame: `09` is followed by `10`, and `9` too.
fn next(number: u32, width: usize) -> Option<(u32, usize)> {
    let n = number.checked_add(1)?;
    Some((n, width.max(n.to_string().len())))
}

/// Put files that make a sequence together. Everything stays in the order given; a
/// sequence takes the place of the file of it that came first.
pub fn group(files: &[PathBuf]) -> Vec<Found> {
    type Frames = BTreeMap<(u32, usize), usize>;
    let mut alike: HashMap<(Option<&Path>, &str, &str), Frames> = HashMap::new();
    for (i, f) in files.iter().enumerate() {
        if is_picture(f)
            && let Some((before, digits, after)) = frame_number(f)
            && let Ok(n) = digits.parse::<u32>()
        {
            let key = (f.parent(), before, after);
            let frames = alike.entry(key).or_default();
            frames.insert((n, digits.len()), i);
        }
    }
    // For each file, the sequence it is in.
    let mut member: Vec<Option<usize>> = vec![None; files.len()];
    let mut found = Vec::new();
    for mut frames in alike.into_values() {
        while let Some((&(first, width), &start)) = frames.first_key_value() {
            let (mut run, mut at) = (vec![start], (first, width));
            while let Some(n) = next(at.0, at.1)
                && let Some(i) = frames.get(&n)
            {
                run.push(*i);
                at = n;
            }
            let mut gone = Some((first, width));
            for _ in 0..run.len() {
                if let Some(k) = gone {
                    frames.remove(&k);
                    gone = next(k.0, k.1);
                }
            }
            if run.len() >= MIN_FRAMES {
                run.iter().for_each(|i| member[*i] = Some(found.len()));
                found.push(Some(Found::Sequence {
                    first: files[start].clone(),
                    range: [first, at.0],
                }));
            }
        }
    }
    let each = files.iter().zip(member);
    each.filter_map(|(f, m)| match m {
        Some(s) => found[s].take(),
        None => Some(Found::File(f.clone())),
    })
    .collect()
}

/// The sequence in its folder that one picture is a frame of.
pub fn around(file: &Path) -> Option<Found> {
    if !is_picture(file) {
        return None;
    }
    let (before, digits, after) = frame_number(file)?;
    let number: u32 = digits.parse().ok()?;
    let dir = file.parent()?;
    let of_this = |name: &OsString| {
        let path = Path::new(name);
        frame_number(path).is_some_and(|(b, _, a)| b == before && a == after)
    };
    let names = std::fs::read_dir(dir).ok()?.flatten();
    let files: Vec<PathBuf> = names
        .map(|e| e.file_name())
        .filter(of_this)
        .map(|n| dir.join(n))
        .collect();
    group(&files).into_iter().find(|f| match f {
        Found::Sequence { first, range } => {
            (range[0]..=range[1]).contains(&number)
                && sequence_frame_path(first, number).as_deref() == Some(file)
        }
        Found::File(_) => false,
    })
}

/// A name for a sequence: `shot_[0001-0120].png`.
pub fn name(first: &Path, range: [u32; 2]) -> String {
    let last = sequence_frame_path(first, range[1]);
    match (frame_number(first), last.as_deref().and_then(frame_number)) {
        (Some((before, a, after)), Some((_, b, _))) => format!("{before}[{a}-{b}]{after}"),
        _ => first
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names(list: &[&str]) -> Vec<PathBuf> {
        list.iter().map(PathBuf::from).collect()
    }

    fn seq(first: &str, a: u32, b: u32) -> Found {
        Found::Sequence {
            first: first.into(),
            range: [a, b],
        }
    }

    fn file(name: &str) -> Found {
        Found::File(name.into())
    }

    #[test]
    fn pictures_in_a_row_are_one_sequence() {
        let files = names(&[
            "a.mov",
            "s_0003.png",
            "s_0001.png",
            "s_0002.png",
            "кадр_1.exr",
            "logo.png",
            "кадр_2.exr",
            "кадр_3.exr",
        ]);
        let want = [
            file("a.mov"),
            seq("s_0001.png", 1, 3),
            seq("кадр_1.exr", 1, 3),
            file("logo.png"),
        ];
        assert_eq!(group(&files), want);
        assert_eq!(name(Path::new("s_0001.png"), [1, 3]), "s_[0001-0003].png");
        assert_eq!(name(Path::new("f8.png"), [8, 11]), "f[8-11].png");
    }

    #[test]
    fn a_gap_ends_a_sequence_and_a_few_photos_are_not_one() {
        let files = names(&["f8.png", "f9.png", "f10.png", "f12.png", "f13.png"]);
        let want = [seq("f8.png", 8, 10), file("f12.png"), file("f13.png")];
        assert_eq!(group(&files), want);
    }

    #[test]
    fn only_the_same_kind_of_name_goes_together() {
        // Other widths, extensions and folders; sound and movies are never frames.
        let files = names(&[
            "a/1.png", "a/02.png", "a/3.jpg", "b/2.png", "b/3.png", "1.wav", "2.wav", "3.wav",
        ]);
        let want: Vec<Found> = files.iter().cloned().map(Found::File).collect();
        assert_eq!(group(&files), want);
        // Numbers that do not fit are only names.
        let long = names(&["99999999999.png", "4294967295.png"]);
        assert_eq!(group(&long).len(), 2);
    }

    #[test]
    fn one_frame_finds_the_others() {
        let dir = std::env::temp_dir().join(format!("mish-seq-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("dir");
        for n in [1, 2, 3, 4, 7] {
            std::fs::write(dir.join(format!("p_{n:03}.png")), b"").expect("write");
        }
        let whole = around(&dir.join("p_003.png"));
        let alone = around(&dir.join("p_007.png"));
        std::fs::remove_dir_all(&dir).expect("remove");
        let first = dir.join("p_001.png");
        assert_eq!(
            whole,
            Some(Found::Sequence {
                first,
                range: [1, 4]
            })
        );
        assert_eq!(alone, None);
    }
}
