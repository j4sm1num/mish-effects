// SPDX-License-Identifier: GPL-3.0-only
use super::*;
use crate::svg::Kind;
use mish_core::layer::BlendMode;
use std::path::Path;

/// A file with one page of 200 by 100. Its objects count from 5.
fn file(content: &str, resources: &str, catalog: &str, objects: &[&str]) -> Vec<u8> {
    let content = format!("<</Length {}>>stream\n{content}\nendstream", content.len());
    let mut all = vec![
        format!("<</Type/Catalog/Pages 2 0 R{catalog}>>"),
        "<</Type/Pages/Kids[3 0 R]/Count 1>>".to_owned(),
        format!(
            "<</Type/Page/Parent 2 0 R/MediaBox[0 0 200 100]/Contents 4 0 R/Resources<<{resources}>>>>"
        ),
        content,
    ];
    all.extend(objects.iter().map(|o| (*o).to_owned()));
    let mut out = "%PDF-1.7\n".to_owned();
    let mut places = String::new();
    for (i, o) in all.iter().enumerate() {
        places.push_str(&format!("{:010} 00000 n \n", out.len()));
        out.push_str(&format!("{} 0 obj\n{o}\nendobj\n", i + 1));
    }
    let (at, n) = (out.len(), all.len() + 1);
    out.push_str(&format!(
        "xref\n0 {n}\n0000000000 65535 f \n{places}trailer<</Size {n}/Root 1 0 R>>\nstartxref\n{at}\n%%EOF\n"
    ));
    out.into_bytes()
}

fn stream(dict: &str, data: &str) -> String {
    format!("<<{dict}/Length {}>>stream\n{data}\nendstream", data.len())
}

fn drawn(data: &[u8]) -> Drawing {
    crate::read(data, &Names::default()).expect("reads")
}

fn said(d: &Drawing) -> Vec<(What, usize)> {
    d.left_out.iter().map(|l| (l.what, l.times)).collect()
}

/// The page as it is written down.
fn written_down(data: Vec<u8>) -> String {
    let page = written(data, Instant::now() + TIME);
    page.unwrap_or_else(|e| panic!("{e}")).svg
}

#[test]
fn layers_keep_their_names_and_hidden_ones_stay_away() {
    let d = drawn(&file(
        "/OC /A BDC q 1 0 0 rg 10 10 30 30 re f EMC 0 1 0 rg 50 10 30 30 re f Q
        /OC /B BDC 0 0 1 rg 90 10 30 30 re f EMC
        /OC /C BDC 0 g 0 0 200 100 re f EMC",
        "/Properties<</A 5 0 R/B 6 0 R/C 7 0 R>>",
        "/OCProperties<</OCGs[5 0 R 6 0 R 7 0 R]/D<</OFF[7 0 R]>>>>",
        &[
            "<</Type/OCG/Name(Sun & <moon>)>>",
            "<</Type/OCG/Name<FEFF0424043E043D>>>",
            "<</Type/OCG/Name(Hidden)>>",
        ],
    ));
    assert_eq!(said(&d), []);
    assert_eq!(d.size, [200.0, 100.0]);
    let [l] = d.layers.as_slice() else {
        panic!("{} layers", d.layers.len());
    };
    let names: Vec<&str> = l.shapes.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Фон", "Shape 1", "Sun & <moon>"]);
}

#[test]
fn a_fill_and_its_line_are_one_shape() {
    let svg = written_down(file(
        "q 2 0 0 2 0 0 cm 1 0 0 rg 0 0 1 RG 3 w 10 10 20 20 re B Q
        q 1 0 0 3 0 0 cm 5 w 100 10 m 150 10 l S Q",
        "",
        "",
        &[],
    ));
    assert_eq!(svg.matches("<path").count(), 2, "{svg}");
    assert!(
        svg.contains(r##"stroke="#0000ff" stroke-width="6""##),
        "{svg}"
    );
    // That pen is flat on the page, so the line keeps the space in which it is round.
    assert!(svg.contains(r#"stroke-width="5""#), "{svg}");
}

#[test]
fn a_line_of_text_is_one_shape_with_its_words_as_the_name() {
    let d = drawn(&file(
        "BT /F 20 Tf 10 60 Td (One ) Tj (line) Tj 0 -30 Td [(Ano) -20 (ther)] TJ ET
        BT 3 Tr 10 10 Td (Not seen) Tj ET",
        "/Font<</F<</Type/Font/Subtype/Type1/BaseFont/Helvetica>>>>",
        "",
        &[],
    ));
    let names: Vec<&str> = d.layers[0].shapes.iter().map(|s| s.name.as_str()).collect();
    assert_eq!(names, ["Another", "One line"]);
    // Outlines, and those of another font: the file has none in it.
    assert_eq!(said(&d), [(What::Text, 2), (What::Font, 1)]);
    assert_eq!(d.left_out[0].at, "One line");
}

#[test]
fn a_clip_is_kept_only_where_it_cuts() {
    let cut = |rect: &str| {
        written_down(file(
            &format!("q {rect} re W n 0 g 20 20 30 30 re f Q"),
            "",
            "",
            &[],
        ))
        .contains("<g clip-path")
    };
    assert!(!cut("0 0 200 100"), "all of the page");
    assert!(!cut("10 10 60 60"), "all of the figure");
    assert!(cut("10 10 20 60"));
    // Twice the same one is one.
    let svg = written_down(file(
        "q 0 0 30 90 re W n 0 g 20 20 30 30 re f Q q 0 0 30 90 re W n 1 g 20 60 30 30 re f Q",
        "",
        "",
        &[],
    ));
    assert_eq!(svg.matches("<g clip-path").count(), 1, "{svg}");
}

#[test]
fn a_mask_that_is_turned_round_has_its_colours_turned() {
    let form = |color: &str| {
        stream(
            "/Type/XObject/Subtype/Form/BBox[0 0 200 100]/Group<</S/Transparency/CS/DeviceGray>>",
            &format!("{color} g 0 0 100 100 re f"),
        )
    };
    let back = stream("/FunctionType 4/Domain[0 1]/Range[0 1]", "{1 exch sub}");
    let half = stream("/FunctionType 4/Domain[0 1]/Range[0 1]", "{0.5 mul}");
    let with = |kind: &str, by: &str| {
        let gs = format!("<</SMask<</S/{kind}/G 6 0 R/TR 7 0 R>>>>");
        file(
            "/M gs 1 0 0 rg 0 0 200 100 re f",
            "/ExtGState<</M 5 0 R>>",
            "",
            &[&gs, &form("0.2"), by],
        )
    };
    let bright = written_down(with("Luminosity", &back));
    assert!(
        bright.contains(r##"height="100" fill="#ffffff""##),
        "{bright}"
    );
    assert!(bright.contains(r##"<path fill="#cccccc""##), "{bright}");
    let clear = written_down(with("Alpha", &back));
    assert!(clear.contains(r##"<path fill="#000000""##), "{clear}");
    assert!(clear.contains("mask-type:luminance"), "{clear}");
    // Any other change has no counterpart, and is said.
    let d = drawn(&with("Alpha", &half));
    assert_eq!(said(&d), [(What::Mask, 1)]);
}

#[test]
fn a_ring_of_colours_begins_where_it_should() {
    // From red at 10 to blue at 40 around one middle.
    let svg = written_down(file(
        "/S sh",
        "/Shading<</S<</ShadingType 3/ColorSpace/DeviceRGB/Coords[100 50 10 100 50 40]
        /Function<</FunctionType 2/Domain[0 1]/N 1/C0[1 0 0]/C1[0 0 1]>>/Extend[true true]>>>>",
        "",
        &[],
    ));
    assert!(svg.contains(r#"fr="0""#), "{svg}");
    assert!(
        svg.contains(r##"<stop offset="0.25" stop-color="#ff0000""##),
        "{svg}"
    );
}

#[test]
fn colours_of_a_formula_are_a_picture_of_them() {
    // Red grows to the right and green upwards, over a square of 50.
    let f = stream(
        "/FunctionType 4/Domain[0 1 0 1]/Range[0 1 0 1 0 1]",
        "{ 0 }",
    );
    let d = drawn(&file(
        "q 20 20 50 50 re W n /S sh Q",
        "/Shading<</S<</ShadingType 1/ColorSpace/DeviceRGB/Domain[0 1 0 1]/Matrix[50 0 0 50 20 20]/Function 5 0 R>>>>",
        "",
        &[&f],
    ));
    assert_eq!(said(&d), [(What::Shading, 1)]);
    let [p] = d.pictures.as_slice() else {
        panic!("{} pictures", d.pictures.len());
    };
    let p = image::load_from_memory(&p.data)
        .expect("a picture")
        .to_rgba8();
    assert_eq!(
        p.dimensions(),
        (100, 100),
        "two pixels for each of the page"
    );
    for (x, y) in [(10, 10), (80, 30), (50, 90)] {
        let want = [(x * 255 / 100) as u8, ((99 - y) * 255 / 100) as u8, 0];
        let is = p.get_pixel(x, y).0;
        let near = is.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 3);
        assert!(near && is[3] == 255, "{is:?} and not {want:?} at {x} {y}");
    }
}

#[test]
fn a_picture_of_one_row_is_made_as_high_as_it_is_drawn() {
    let image = "<</Type/XObject/Subtype/Image/Width 2/Height 1/ColorSpace/DeviceRGB/BitsPerComponent 8/Filter/ASCIIHexDecode/Length 13>>stream\nFF00000000FF>\nendstream";
    let d = drawn(&file(
        "q 80 0 0 60 10 10 cm /I Do Q q 80 0 0 60 110 10 cm /I Do Q",
        "/XObject<</I 5 0 R>>",
        "",
        &[image],
    ));
    assert_eq!(said(&d), []);
    assert_eq!(d.pictures.len(), 1, "the same picture is one file");
    let size = imagesize::blob_size(&d.pictures[0].data).expect("a picture");
    assert_eq!((size.width, size.height), (80, 60));
    let shown = d
        .layers
        .iter()
        .filter(|l| matches!(l.kind, Kind::Picture(_)));
    assert_eq!(shown.count(), 2);
}

#[test]
fn blending_and_transparency_of_a_group_are_kept() {
    let form = stream(
        "/Type/XObject/Subtype/Form/BBox[0 0 200 100]/Group<</S/Transparency/K true>>",
        "1 0 0 rg 10 10 50 50 re f 0 1 0 rg 30 30 50 50 re f",
    );
    let d = drawn(&file(
        "0.5 g 0 0 200 100 re f /G gs /F Do",
        "/ExtGState<</G<</ca 0.5/BM/Multiply>>>>/XObject<</F 5 0 R>>",
        "",
        &[&form],
    ));
    assert_eq!(said(&d), [(What::Knockout, 1)]);
    let group = d.layers.iter().find(|l| l.blend == BlendMode::Multiply);
    assert_eq!(group.expect("a layer of its own").opacity, 0.5);
}

#[test]
fn what_is_no_such_file_says_so() {
    let read = |d: &[u8]| crate::read(d, &Names::default()).expect_err("no drawing");
    assert_eq!(read(b"%!PS-Adobe-3.0\n%%Creator: x\n"), Error::PostScript);
    assert!(matches!(read(b"%PDF-1.7\nnothing"), Error::NotPdf(_)));
    assert_eq!(read(&file("", "", "", &[])), Error::Empty);
    assert!(matches!(read(b"<svg"), Error::NotSvg(_)));
    // Encrypted with a password that is not the empty one.
    let locked = String::from_utf8(file("0 g 0 0 9 9 re f", "", "", &[])).expect("a text");
    let zeros = "00".repeat(32);
    let locked = locked.replace(
        "/Root 1 0 R",
        &format!("/Root 1 0 R/ID[<00><00>]/Encrypt<</Filter/Standard/V 2/R 3/Length 128/P -4/O<{zeros}>/U<{zeros}>>>"),
    );
    assert_eq!(read(locked.as_bytes()), Error::Locked);
}

#[test]
fn what_draws_itself_ends() {
    let form = stream(
        "/Type/XObject/Subtype/Form/BBox[0 0 200 100]/Group<</S/Transparency>>/Resources<</XObject<</F 5 0 R>>/Pattern<</P 6 0 R>>/ExtGState<</M 7 0 R>>>>",
        "/M gs /Pattern cs /P scn 0 0 50 50 re f /F Do /F Do",
    );
    let tile = stream(
        "/PatternType 1/PaintType 1/TilingType 1/BBox[0 0 9 9]/XStep 9/YStep 9/Resources<</XObject<</F 5 0 R>>/Pattern<</P 6 0 R>>>>",
        "/Pattern cs /P scn 0 0 5 5 re f /F Do 0 g 1 1 3 3 re f",
    );
    let started = Instant::now();
    let all = written(
        file(
            "0 g 0 0 9 9 re f /F Do",
            "/XObject<</F 5 0 R>>",
            "",
            &[&form, &tile, "<</SMask<</S/Alpha/G 5 0 R>>>>"],
        ),
        Instant::now() + TIME,
    );
    assert!(all.is_ok() && started.elapsed() < Duration::from_secs(20));
}

#[test]
fn a_page_without_an_end_is_given_up() {
    // Each form draws the next one twenty times.
    let forms: Vec<String> = (0..12)
        .map(|i| {
            stream(
                &format!(
                    "/Type/XObject/Subtype/Form/BBox[0 0 200 100]/Resources<</XObject<</F {} 0 R>>>>",
                    6 + i.min(10)
                ),
                &"0 g 0 0 5 5 re f /F Do ".repeat(20),
            )
        })
        .collect();
    let forms: Vec<&str> = forms.iter().map(String::as_str).collect();
    let bomb = file("/F Do", "/XObject<</F 5 0 R>>", "", &forms);
    let why = read(&bomb, &Names::default()).expect_err("too much");
    assert!(
        matches!(
            why,
            Error::TooManyShapes | Error::TooLong | Error::TooLarge(_) | Error::NotPdf(_)
        ),
        "{why}"
    );
}

/// Every test file with pieces of it changed, cut out and cut off. What it becomes does not
/// matter, as long as there is an answer.
#[test]
fn damaged_files_end_in_an_answer() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/pdf");
    let mut files = Vec::new();
    for from in ["hand", "skia", "windows"] {
        for e in std::fs::read_dir(dir.join(from)).expect("the folder") {
            let p = e.expect("a file").path();
            if p.extension().is_some_and(|x| x == "pdf") {
                files.push(std::fs::read(p).expect("the file"));
            }
        }
    }
    files.sort();
    assert!(files.len() > 15);
    let rounds = std::env::var("MISH_FUZZ_STEPS").ok();
    let rounds: u64 = rounds.and_then(|n| n.parse().ok()).unwrap_or(6);
    let (mut fine, mut refused) = (0, 0);
    let mut state = 0x9e37_79b9_7f4a_7c15u64;
    let mut next = |below: usize| {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        (state % below.max(1) as u64) as usize
    };
    for round in 0..rounds {
        for good in &files {
            let mut bad = good.clone();
            match round % 3 {
                0 => {
                    for _ in 0..1 + next(12) {
                        let at = next(bad.len());
                        bad[at] = next(256) as u8;
                    }
                }
                1 => {
                    // A number is another one.
                    for _ in 0..40 {
                        let at = next(bad.len());
                        if bad[at].is_ascii_digit() {
                            bad[at] = b'0' + next(10) as u8;
                        }
                    }
                }
                _ => {
                    let from = next(bad.len());
                    let to = (from + next(400)).min(bad.len());
                    bad.drain(from..to);
                    bad.truncate(bad.len() - next(bad.len() / 4));
                }
            }
            let started = Instant::now();
            match read(&bad, &Names::default()) {
                Ok(_) => fine += 1,
                Err(Error::TooLong) => panic!("no end to it, round {round}"),
                Err(_) => refused += 1,
            }
            assert!(started.elapsed() < Duration::from_secs(30), "round {round}");
        }
    }
    assert!(fine > 0 && refused > 0, "{fine} read and {refused} refused");
}
