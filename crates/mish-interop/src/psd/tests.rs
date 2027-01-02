// SPDX-License-Identifier: GPL-3.0-only

use super::*;
use crate::svg::{Drawn, Kind, What};
use file::Header;
use mish_core::layer::{BlendMode, MatteMode, props};
use mish_core::value::Value;
use std::path::PathBuf;

fn files() -> Vec<(String, Vec<u8>)> {
    let dir = match std::env::var_os("MISH_PSD_FILES") {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/psd")),
    };
    let (mut dirs, mut out) = (vec![dir], Vec::new());
    while let Some(dir) = dirs.pop() {
        for e in std::fs::read_dir(dir).expect("a folder").flatten() {
            let path = e.path();
            if path.is_dir() {
                dirs.push(path);
            } else if path.extension().is_some_and(|x| x == "psd" || x == "psb") {
                let data = std::fs::read(&path).expect("the file");
                out.push((path.display().to_string(), data));
            }
        }
    }
    assert!(out.len() > 20, "the files are there");
    out
}

fn drawing(name: &str) -> Drawing {
    let dir = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/psd"));
    let data = std::fs::read(dir.join(name)).expect("the file");
    read(&data, &Names::default()).expect("reads")
}

fn names(layers: &[Drawn]) -> Vec<&str> {
    layers.iter().map(|l| l.name.as_str()).collect()
}

/// The layers of the composition that a layer shows.
fn inside<'a>(d: &'a Drawing, l: &Drawn) -> &'a [Drawn] {
    let Kind::Sheet(id) = l.kind else {
        panic!("{} shows no composition", l.name)
    };
    let sheet = d.sheets.iter().find(|s| s.id == id);
    &sheet.expect("it is there").layers
}

/// Whatever is in a file, reading it ends, and not with a panic.
#[test]
fn a_damaged_file_is_an_error_or_a_drawing() {
    let files = files();
    let parts = std::thread::available_parallelism().map_or(2, |n| n.get().min(8));
    let some = files.len().div_ceil(parts);
    std::thread::scope(|s| {
        for part in files.chunks(some) {
            s.spawn(move || {
                let mut seed = 7u32;
                let mut any = |n: usize| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (seed >> 8) as usize % n
                };
                for (name, data) in part {
                    println!("{name}");
                    for i in 0..24 {
                        let _ = opened(&data[..data.len() * i / 24], &Names::default());
                    }
                    for i in 0..60 {
                        let mut bad = data.clone();
                        // The sizes and kinds are mostly where the file begins.
                        let most = if i % 2 == 0 { 2000 } else { bad.len() };
                        for _ in 0..=any(4) {
                            let at = 26 + any(most.min(bad.len()) - 26);
                            bad[at] = [0, 1, 127, 128, 255][any(5)];
                        }
                        let _ = opened(&bad, &Names::default());
                    }
                }
            });
        }
    });
}

#[test]
fn what_is_no_such_file_is_said() {
    let none = Names::default();
    assert!(matches!(read(b"8BPS", &none), Err(Error::NotPsd(_))));
    let mut wide = b"8BPS\0\x01\0\0\0\0\0\0\0\x03".to_vec();
    wide.extend([0, 0, 0, 1, 0, 1, 0, 0, 0, 8, 0, 3]);
    wide.extend([0; 12]);
    assert!(matches!(read(&wide, &none), Err(Error::TooWide)));
    assert_eq!(crate::most(b"8BPS\0\x01"), MAX_BYTES);
}

#[test]
fn groups_are_compositions() {
    let d = drawing("hidden-groups.psd");
    let hidden: Vec<_> = d.layers.iter().filter(|l| !l.seen).collect();
    assert!(!hidden.is_empty() && hidden.iter().all(|l| matches!(l.kind, Kind::Sheet(_))));
    assert!(d.left_out.is_empty());
    for l in hidden {
        assert!(!inside(&d, l).is_empty(), "what is hidden is there too");
    }
}

/// A group of its own kind lets its layers be blended with what is under it.
#[test]
fn a_group_may_be_open() {
    let d = drawing("passthrough_blendmodes3.psd");
    let all = d
        .layers
        .iter()
        .chain(d.sheets.iter().flat_map(|s| &s.layers));
    assert!(all.into_iter().any(|l| l.open));
}

#[test]
fn a_clipped_layer_lies_in_a_composition_with_the_one_below() {
    let d = drawing("clipping-grouped-multiply-base.psd");
    let both = &d.layers[0];
    let [over, base] = inside(&d, both) else {
        panic!("two layers")
    };
    assert_eq!(both.name, base.name);
    assert!(over.kept_in && !base.kept_in);
    // The whole is blended as the lower one is in the file.
    assert_eq!(both.blend, BlendMode::Multiply);
    assert_eq!(base.blend, BlendMode::Normal);
}

#[test]
fn a_mask_is_a_picture_that_is_not_seen() {
    let d = drawing("mask-feather-4.psd");
    let cut = d.layers.iter().find(|l| l.matte.is_some()).expect("one");
    let m = cut.matte.expect("it has one");
    assert!(matches!(
        m.mode,
        MatteMode::Alpha | MatteMode::AlphaInverted
    ));
    let mask = d.layers.iter().find(|l| l.id == m.layer).expect("there");
    assert!(!mask.seen && matches!(mask.kind, Kind::Picture(_)));
}

#[test]
fn what_layers_cannot_hold_is_listed() {
    let of = |name: &str| -> Vec<What> {
        let d = drawing(name);
        d.left_out.iter().map(|l| l.what).collect()
    };
    assert_eq!(of("curves.psd"), [What::Adjustment]);
    assert_eq!(of("clipping-color-overlay-half.psd"), [What::Style]);
    assert_eq!(of("2layers.psd"), []);
    assert_eq!(names(&drawing("2layers.psd").layers), ["Слой", "Фон"]);
}

/// A text as the engine of the program that wrote the file notes it.
const TEXT: &str = r#"
<< /EngineDict <<
  /Editor << /Text (One two|) >>
  /ParagraphRun << /RunArray [ << /ParagraphSheet << /DefaultStyleSheet 0
    /Properties << /Justification 2 /SpaceAfter 4.0 >> >> >> ] /RunLengthArray [ 8 ] >>
  /StyleRun << /RunArray [
    << /StyleSheet << /StyleSheetData << /Font 1 /FontSize 40.0 /AutoLeading false /Leading 50.0
      /FillColor << /Type 1 /Values [ 1.0 1.0 0.0 0.0 ] >> >> >> >>
    << /StyleSheet << /StyleSheetData << /Font 0 /FontSize 20.0 /AutoLeading false /Leading 50.0
      /Tracking 100 /FontCaps 2 /FillColor << /Type 1 /Values [ 0.5 0.0 0.0 1.0 ] >> >> >> >>
  ] /RunLengthArray [ 4 4 ] >>
>> /ResourceDict << /FontSet [ << /Name (IBMPlexSans) >> << /Name (IBMPlexSans-Medm) >> ] >> >>
"#;

#[test]
fn a_text_keeps_its_letters() {
    let header = Header {
        wide: false,
        channels: 3,
        size: [100, 100],
        depth: 8,
        mode: file::Mode::Rgb,
    };
    let none = file::File {
        header,
        palette: &[],
        profile: None,
        whole: false,
        records: Vec::new(),
        open: false,
        merged: &[],
    };
    let colors = color::Colors::of(&none);
    let text = TEXT.replace('|', "\r");
    let notes = values::engine(text.as_bytes()).expect("reads");
    let Ok((w, style)) = texts::words(&notes, &colors) else {
        panic!("it can be a text")
    };
    assert_eq!(w.text, "One two");
    let value = |k: &str| w.values.iter().find(|(n, _)| *n == k).map(|(_, v)| v);
    let font = Value::Text("IBM Plex Sans Medium".to_owned());
    assert_eq!(value(props::FONT), Some(&font));
    assert_eq!(value(props::FONT_SIZE), Some(&Value::Scalar(40.0)));
    assert_eq!(value(props::LEADING), Some(&Value::Scalar(50.0)));
    assert_eq!(value(props::SPACE_AFTER), Some(&Value::Scalar(4.0)));
    assert_eq!(value(props::JUSTIFY), Some(&Value::Enum(1)));
    let red = Value::Color([1.0, 0.0, 0.0, 1.0]);
    assert_eq!(value(props::FILL_COLOR), Some(&red));
    // Four letters are as the layer says, and the rest has its own.
    assert_eq!(style.parts.len(), 1);
    assert_eq!(style.parts[0].text, 4..7);
    assert_eq!(
        (style.parts[0].size, style.parts[0].tracking),
        (20.0, 100.0)
    );
    assert!(mish_text::bounds(&w.text, &style).is_some());

    // A font that is not here is named.
    let other = text.replace("IBMPlexSans-Medm", "NoSuchFont-Bold");
    let notes = values::engine(other.as_bytes()).expect("reads");
    let gone = texts::words(&notes, &colors).err();
    assert!(matches!(gone, Some(texts::No::Font(f)) if f == "NoSuchFont-Bold"));
}
