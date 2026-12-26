// SPDX-License-Identifier: GPL-3.0-only
//! Seventeen scenes, the same pixels on every backend.
//!
//! `examples/compositing.mish` uses every feature of the compositor: blending modes, a
//! track matte from a lower layer, a collapsed and a minified nested composition, an
//! adjustment layer and motion blur. Its frame 20 at quarter size in 16 bit mode is stored
//! in `tests/golden/` as a 16-bit PNG of the working values (premultiplied). CI renders it
//! on Metal (macOS), Vulkan (Linux, lavapipe) and DX12 (Windows, WARP) and compares with
//! the same 1/1024 tolerance as the blending modes, so the backends agree within it.
//!
//! `examples/shapes.mish` has every kind of shape, fills, strokes, dashes, both gradients,
//! groups, a path that changes and a mask with a soft edge. `examples/operations.mish` has
//! every operation on paths, each in a place of its own, and a composition of lines: with
//! changing width, and wider than their path is bent. `examples/masks.mish` has masks that are
//! soft by their vertices. `examples/effects.mish` has effects on layers of several kinds, on an
//! adjustment layer and with keyframes. `examples/colours.mish` has every effect on colours, on
//! the same card with bars and a ramp of greys. `examples/light.mish` has glow, shadows, fills
//! and gradients, and a composition with motion blur: a fast layer, and one that turns in a
//! composition that moves. `examples/blurs.mish` has every blur and the sharpening on the same
//! card. `examples/motion.mish` has the wipes on their way, and what shows a picture elsewhere:
//! mirror, offset, tiles and transform; and fractal noise. `examples/letters.mish` has capitals,
//! letters off the line and features of the shipped font. `examples/animators.mish` has texts
//! whose letters are on their way, `examples/paths.mish` texts along curves. The last one is made
//! here: the same sentence in twelve writing systems and in columns, with small fonts of its own
//! (`tools/testfonts/scripts.py`), as those of the systems differ.
//!
//! A reference changes only in its own commit that says why. To write one:
//! `MISH_UPDATE_GOLDEN=1 cargo test -p mish-render --test golden -- <name of the test>`.

mod common;

use mish_core::Command;
use mish_core::project::BitDepth;
use mish_render::RenderSettings;
use std::path::PathBuf;

const TOL: f32 = 1.0 / 1024.0;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
}

#[test]
fn compositing_example_matches_the_reference_on_this_backend() {
    matches("compositing", "Main", "compositing");
}

#[test]
fn shapes_example_matches_the_reference_on_this_backend() {
    matches("shapes", "Shapes", "shapes");
}

#[test]
fn operations_example_matches_the_reference_on_this_backend() {
    matches("operations", "Operations", "operations");
}

#[test]
fn lines_example_matches_the_reference_on_this_backend() {
    matches("operations", "Lines", "lines");
}

#[test]
fn masks_example_matches_the_reference_on_this_backend() {
    matches("masks", "Masks", "masks");
}

#[test]
fn effects_example_matches_the_reference_on_this_backend() {
    matches("effects", "Effects", "effects");
}

#[test]
fn colours_example_matches_the_reference_on_this_backend() {
    matches("colours", "Colours", "colours");
}

#[test]
fn light_example_matches_the_reference_on_this_backend() {
    matches("light", "Light", "light");
}

#[test]
fn text_example_matches_the_reference_on_this_backend() {
    matches("text", "Text", "text");
}

#[test]
fn letters_example_matches_the_reference_on_this_backend() {
    matches("letters", "Letters", "letters");
}

#[test]
fn animators_example_matches_the_reference_on_this_backend() {
    matches("animators", "Animators", "animators");
}

#[test]
fn paths_example_matches_the_reference_on_this_backend() {
    matches("paths", "Paths", "paths");
}

/// All human beings are born free and equal in dignity and rights.
const FREE_AND_EQUAL: [(&str, &str); 12] = [
    (
        "IBM Plex Sans",
        "All human beings are born free and equal in dignity and rights.",
    ),
    (
        "IBM Plex Sans",
        "Все люди рождаются свободными и равными в своём достоинстве и правах.",
    ),
    (
        "IBM Plex Sans",
        "Όλοι οι άνθρωποι γεννιούνται ελεύθεροι και ίσοι στην αξιοπρέπεια.",
    ),
    (
        "arabic",
        "يولد جميع الناس أحرارًا متساوين في الكرامة والحقوق.",
    ),
    (
        "hebrew",
        "כל בני האדם נולדו בני חורין ושווים בערכם ובזכויותיהם.",
    ),
    (
        "devanagari",
        "सभी मनुष्यों को गौरव और अधिकारों के मामले में जन्मजात स्वतन्त्रता और समानता प्राप्त है।",
    ),
    (
        "bengali",
        "সমস্ত মানুষ স্বাধীনভাবে সমান মর্যাদা এবং অধিকার নিয়ে জন্মগ্রহণ করে।",
    ),
    ("tamil", "மனிதப் பிறிவியினர் சகலரும் சுதந்திரமாகவே பிறக்கின்றனர்."),
    ("thai", "มนุษย์ทั้งหลายเกิดมามีอิสระและเสมอภาคกันในเกียรติศักดิ์และสิทธิ"),
    (
        "japanese",
        "すべての人間は、生まれながらにして自由であり、「尊厳と権利」とについて平等である。",
    ),
    ("chinese", "人人生而自由，在尊严和权利上一律平等。"),
    (
        "korean",
        "모든 인간은 태어날 때부터 자유로우며 그 존엄과 권리에 있어 동등하다.",
    ),
];

#[test]
fn twelve_writing_systems_match_the_reference_on_this_backend() {
    use mish_core::layer::props;
    use mish_core::property::path;
    use mish_core::{Layer, Property, Time, Value};
    for script in FREE_AND_EQUAL.iter().skip(3) {
        let file = root().join(format!("tests/scripts/{}.ttf", script.0));
        let data = std::fs::read(file).expect("a font");
        assert!(mish_text::add_font(data, &format!("Script {}", script.0)));
    }
    let mut b = common::B::new();
    let comp = b.comp(1920, 1080, [0.055, 0.094, 0.11]);
    let mut put = |font: &str, text: &str, at: [f64; 2], size: f64, more: &[(&str, Value)]| {
        let font = match font {
            "IBM Plex Sans" => font.to_owned(),
            own => format!("Script {own}"),
        };
        // Every letter has to come from this font, or the reference would depend on the system.
        let faces = |t: &str| {
            let style = mish_text::Style {
                font: font.clone(),
                ..mish_text::Style::default()
            };
            let laid = mish_text::layout(t, &style);
            assert!(laid.glyphs.iter().all(|g| g.glyph != 0), "{font}");
            laid.faces.len()
        };
        assert_eq!(faces(text), 1, "{font}");
        let id = b.p().peek_id();
        let mut l = Layer::text(text, text, &font, size, Time::ZERO, Time(9 * common::S));
        let place = l.props.get_mut(&path(&[props::TRANSFORM, props::POSITION]));
        place.expect("a position").value = Value::Vec3([at[0], at[1], 0.0]);
        for (name, v) in more {
            let to = path(&[props::TEXT, name]);
            l.props.insert(&to, Property::new(v.clone()));
        }
        b.ap(Command::AddLayer {
            comp,
            id,
            index: 0,
            layer: Box::new(l),
        });
    };
    for (i, (font, text)) in FREE_AND_EQUAL.into_iter().enumerate() {
        put(font, text, [70.0, 90.0 + 84.0 * i as f64], 38.0, &[]);
    }
    // In a box whose lines go down, with letters that lie on their side among them.
    let columns = [
        (props::WRITING, Value::Enum(1)),
        (props::BOX_POSITION, Value::Vec2([0.0; 2])),
        (props::BOX_SIZE, Value::Vec2([300.0, 900.0])),
    ];
    put(
        "japanese",
        FREE_AND_EQUAL[9].1,
        [1560.0, 90.0],
        64.0,
        &columns,
    );
    let project = b.p().clone();
    compare(project, comp, "scripts");
}

#[test]
fn motion_example_matches_the_reference_on_this_backend() {
    matches("light", "Motion", "motion");
}

#[test]
fn expressions_example_matches_the_reference_on_this_backend() {
    matches("expressions", "Expressions", "expressions");
}

#[test]
fn blurs_example_matches_the_reference_on_this_backend() {
    matches("blurs", "Blurs", "blurs");
}

#[test]
fn moves_example_matches_the_reference_on_this_backend() {
    matches("motion", "Motion", "moves");
}

fn matches(example: &str, comp: &str, name: &str) {
    let path = root().join(format!("../../examples/{example}.mish"));
    let mut project = mish_project::load(&path).expect("example loads");
    let mut settings = project.settings.clone();
    settings.bit_depth = BitDepth::Sixteen;
    Command::SetProjectSettings { settings }
        .apply(&mut project)
        .expect("settings");
    let (id, _, _) = project.find_comp(comp).expect("the composition");
    compare(project, id, name);
}

/// Frame 20 of a composition against its reference.
fn compare(project: mish_core::Project, id: mish_core::Id, name: &str) {
    let Some(mut e) = common::engine() else {
        return;
    };
    let quarter = RenderSettings {
        downsample: 4,
        ..RenderSettings::default()
    };
    let (w, px) = common::render_with(&mut e, &project, id, 20, &quarter);
    let h = px.len() as u32 / 4 / w;
    let golden = root().join(format!("tests/golden/{name}-f20-quarter.png"));

    if std::env::var_os("MISH_UPDATE_GOLDEN").is_some() {
        let data: Vec<u16> = px
            .iter()
            .map(|v| (v.clamp(0.0, 1.0) * 65535.0).round() as u16)
            .collect();
        let img = image::ImageBuffer::<image::Rgba<u16>, _>::from_raw(w, h, data).expect("buffer");
        std::fs::create_dir_all(root().join("tests/golden")).expect("directory");
        img.save(&golden).expect("write golden");
        eprintln!("wrote {} on {}", golden.display(), e.gpu().describe());
        return;
    }

    let reference = image::open(&golden).expect("golden image").into_rgba16();
    assert_eq!((reference.width(), reference.height()), (w, h));
    let mut worst = (0.0f32, 0usize);
    let mut over = 0;
    for (i, (r, g)) in reference.as_raw().iter().zip(&px).enumerate() {
        let err = (f32::from(*r) / 65535.0 - g).abs();
        if err > worst.0 {
            worst = (err, i);
        }
        if err > TOL {
            over += 1;
        }
    }
    let p = worst.1 / 4;
    eprintln!(
        "{}: worst difference {:.5} (tolerance {TOL:.5}) at ({}, {}), {over} values over",
        e.gpu().describe(),
        worst.0,
        p as u32 % w,
        p as u32 / w
    );
    assert_eq!(
        over, 0,
        "{over} values differ from the reference by more than 1/1024"
    );
}
