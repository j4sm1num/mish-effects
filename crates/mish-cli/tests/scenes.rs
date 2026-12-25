// SPDX-License-Identifier: GPL-3.0-only
//! The ten scenes of `cargo xtask bench` (benches/scenes), and what makes them.
//!
//! The files are what is measured. They are made here once; `MISH_WRITE_SCENES=1` makes
//! them anew, after which older measurements say nothing about them.

use mish_core::drawing::{FillRule, LineCap, LineJoin, Mask, PaintKind, Shape, ShapeKind};
use mish_core::layer::{BlendMode, Layer, LayerKind, MatteMode, Switch, TrackMatte, props};
use mish_core::project::{BitDepth, CompSettings, Footage, FootageMeta, MotionBlur};
use mish_core::property::{PropGroup, PropNode, Property, path};
use mish_core::time::FLICKS_PER_SECOND;
use mish_core::value::BezierPath;
use mish_core::{Command, Doc, FrameRate, Id, Interp, Keyframe, LayerRef, Project, Time, Value};
use std::path::{Path, PathBuf};

const END: Time = Time(4 * FLICKS_PER_SECOND);
const HD: [u32; 2] = [1920, 1080];

fn folder() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../benches/scenes")
}

/// Builds a project with commands, as the window does.
struct Scene(Doc);

impl Scene {
    fn new() -> Scene {
        Scene(Doc::new(Project::new()))
    }

    fn run(&mut self, c: Command) {
        self.0.apply(c).expect("command applies");
    }

    fn next(&self) -> Id {
        self.0.project().peek_id()
    }

    fn comp(&mut self, name: &str, [width, height]: [u32; 2]) -> Id {
        let id = self.next();
        self.run(Command::AddComp {
            id,
            name: name.into(),
            parent: None,
            settings: CompSettings {
                width,
                height,
                pixel_aspect: [1, 1],
                frame_rate: FrameRate::FPS_30,
                duration: END,
                start_time: Time::ZERO,
                background: [0.05, 0.07, 0.09],
                motion_blur: MotionBlur::default(),
            },
        });
        id
    }

    /// On top of the others.
    fn add(&mut self, comp: Id, layer: Layer) -> LayerRef {
        let id = self.next();
        self.run(Command::AddLayer {
            comp,
            id,
            index: 0,
            layer: Box::new(layer),
        });
        LayerRef { comp, layer: id }
    }

    fn solid(&mut self, comp: Id, name: &str, color: [f64; 3], size: [u32; 2]) -> LayerRef {
        let [r, g, b] = color;
        let kind = LayerKind::Solid {
            color: [r, g, b, 1.0],
            width: size[0],
            height: size[1],
        };
        let at = self.add(comp, Layer::new(name, kind, Time::ZERO, END));
        let middle = size.map(|v| f64::from(v) / 2.0);
        self.set(at, props::ANCHOR, Value::Vec3([middle[0], middle[1], 0.0]));
        let c = &self.0.project().comp(comp).expect("comp").settings;
        let [x, y] = [c.width, c.height].map(|v| f64::from(v) / 2.0);
        self.place(at, x, y);
        at
    }

    fn text(&mut self, comp: Id, name: &str, text: &str, size: f64) -> LayerRef {
        let font = "IBM Plex Sans SemiBold";
        self.add(comp, Layer::text(name, text, font, size, Time::ZERO, END))
    }

    fn nest(&mut self, comp: Id, name: &str, item: Id) -> LayerRef {
        self.add(
            comp,
            Layer::new(name, LayerKind::Comp { item }, Time::ZERO, END),
        )
    }

    fn set(&mut self, at: LayerRef, prop: &str, value: Value) {
        self.run(Command::SetValue {
            at,
            path: path(&[props::TRANSFORM, prop]),
            value,
        });
    }

    fn place(&mut self, at: LayerRef, x: f64, y: f64) {
        self.set(at, props::POSITION, Value::Vec3([x, y, 0.0]));
    }

    /// From one value at the start to another at the end.
    fn go(&mut self, at: LayerRef, prop: &str, from: Value, to: Value) {
        self.go_at(at, &path(&[props::TRANSFORM, prop]), from, to);
    }

    fn go_at(&mut self, at: LayerRef, path: &[String], from: Value, to: Value) {
        for (t, v) in [(Time::ZERO, from), (END, to)] {
            let dims = mish_core::property::temporal_dims(v.kind(), false);
            self.run(Command::SetKey {
                at,
                path: path.to_vec(),
                key: Keyframe::linear(t, v, dims).with_interp(Interp::Linear),
            });
        }
    }

    fn drift(&mut self, at: LayerRef, from: [f64; 2], to: [f64; 2]) {
        let v = |[x, y]: [f64; 2]| Value::Vec3([x, y, 0.0]);
        for (t, p) in [(Time::ZERO, from), (END, to)] {
            self.run(Command::SetKey {
                at,
                path: path(&[props::TRANSFORM, props::POSITION]),
                key: Keyframe::linear(t, v(p), 1),
            });
        }
    }

    fn turn(&mut self, at: LayerRef, degrees: f64) {
        self.go(
            at,
            props::ROTATION_Z,
            Value::Scalar(0.0),
            Value::Scalar(degrees),
        );
    }

    fn switch(&mut self, at: LayerRef, switch: Switch, on: bool) {
        self.run(Command::SetSwitch { at, switch, on });
    }

    fn blend(&mut self, at: LayerRef, mode: BlendMode) {
        self.run(Command::SetBlendMode { at, mode });
    }

    fn matte(&mut self, at: LayerRef, by: LayerRef, mode: MatteMode) {
        self.switch(by, Switch::Visible, false);
        self.run(Command::SetTrackMatte {
            at,
            matte: Some(TrackMatte {
                layer: by.layer,
                mode,
            }),
        });
    }

    fn mask(&mut self, at: LayerRef, path: BezierPath, feather: f64) -> Id {
        let id = self.next();
        let mut own = Mask::props(path);
        own.insert(
            &[props::FEATHER.to_owned()],
            Property::new(Value::Vec2([feather; 2])),
        );
        self.run(Command::AddMask {
            at,
            index: 0,
            mask: Mask::new(id, "Mask"),
            props: own,
        });
        id
    }

    fn shape(&mut self, at: LayerRef, index: usize, kind: ShapeKind, set: &[(&str, Value)]) -> Id {
        let id = self.next();
        let mut own = kind.props();
        for (name, v) in set {
            let p = own.get_mut(&[(*name).to_owned()]).expect("a property");
            p.value = v.clone();
        }
        let mut all = PropGroup::default();
        all.0.insert(id.0.to_string(), PropNode::Group(own));
        self.run(Command::AddShape {
            at,
            parent: None,
            index,
            shape: Shape::new(id, "Shape", kind),
            props: all,
        });
        id
    }

    /// A film that `cargo xtask bench` makes, filling the composition.
    fn film(&mut self, comp: Id, file: &str, [width, height]: [u32; 2]) -> LayerRef {
        let mut f = Footage::file(folder().join("media").join(file).to_string_lossy());
        f.meta = Some(FootageMeta {
            width,
            height,
            frame_rate: FrameRate::FPS_30,
            duration: END,
            frames: 120,
            has_video: true,
            has_audio: false,
            still: false,
        });
        let item = self.next();
        self.run(Command::AddFootage {
            id: item,
            name: file.into(),
            parent: None,
            footage: f,
        });
        let kind = LayerKind::Footage { item };
        self.add(comp, Layer::new("Film", kind, Time::ZERO, END))
    }
}

fn hue(i: usize) -> [f64; 3] {
    const C: [[f64; 3]; 5] = [
        [0.93, 0.33, 0.19],
        [0.96, 0.77, 0.26],
        [0.24, 0.61, 0.55],
        [0.28, 0.39, 0.71],
        [0.88, 0.89, 0.84],
    ];
    C[i % C.len()]
}

/// A soft closed curve around a point.
fn blob([x, y]: [f64; 2], r: f64, dent: f64) -> BezierPath {
    let n = 12;
    let k = r * 0.17;
    let at = |i: usize| std::f64::consts::TAU * i as f64 / n as f64;
    let round = |v: f64| (v * 100.0).round() / 100.0;
    let mut p = BezierPath {
        closed: true,
        ..Default::default()
    };
    for i in 0..n {
        let r = if i % 2 == 0 { r } else { r * dent };
        let (s, c) = at(i).sin_cos();
        p.vertices.push([round(x + r * c), round(y + r * s)]);
        p.in_tangents.push([round(k * s), round(-k * c)]);
        p.out_tangents.push([round(-k * s), round(k * c)]);
    }
    p
}

/// A title over moving cards.
fn opener() -> Scene {
    let mut s = Scene::new();
    let c = s.comp("Main", HD);
    s.solid(c, "Background", [0.06, 0.16, 0.17], HD);
    for i in 0..4 {
        let card = s.solid(c, &format!("Card {}", i + 1), hue(i), [560, 420]);
        let x = 300.0 + 440.0 * i as f64;
        s.drift(card, [x, 1300.0], [x + 80.0, 300.0 + 120.0 * i as f64]);
        s.turn(card, 40.0 - 25.0 * i as f64);
    }
    let line = s.solid(c, "Line", hue(1), [700, 8]);
    s.place(line, 960.0, 440.0);
    let title = s.text(c, "Title", "Make it move", 180.0);
    s.place(title, 440.0, 600.0);
    s.go(
        title,
        props::OPACITY,
        Value::Scalar(0.0),
        Value::Scalar(100.0),
    );
    let sub = s.text(c, "Subtitle", "layers  ·  keyframes  ·  curves", 48.0);
    s.place(sub, 640.0, 700.0);
    s
}

/// Two thousand characters that roll upwards, and a caption.
fn titles() -> Scene {
    let mut s = Scene::new();
    let c = s.comp("Main", HD);
    let names = [
        "Directed by",
        "Written by",
        "Edited by",
        "Music by",
        "Camera",
        "Sound",
        "Colour",
    ];
    let mut text = String::new();
    let mut i = 0;
    while text.len() < 2000 {
        text += &format!("{}   Someone Nobody {:02}\n", names[i % names.len()], i);
        i += 1;
    }
    let roll = s.text(c, "Credits", text.trim_end(), 44.0);
    s.drift(roll, [560.0, 900.0], [560.0, -2200.0]);
    let bar = s.solid(c, "Bar", [0.9, 0.3, 0.2], [900, 140]);
    s.drift(bar, [-450.0, 940.0], [560.0, 940.0]);
    let caption = s.text(c, "Caption", "A caption in its place", 64.0);
    s.drift(caption, [-800.0, 960.0], [150.0, 960.0]);
    s
}

/// `n` large layers that move, turn and shine through each other.
fn stack(n: usize) -> Scene {
    let mut s = Scene::new();
    let c = s.comp("Main", HD);
    s.solid(c, "Background", [0.1, 0.1, 0.12], HD);
    for i in 1..n {
        let l = s.solid(c, &format!("Layer {i}"), hue(i), [900, 620]);
        // Each on an arc of its own, so that they never all meet.
        let at = |a: f64| {
            [
                (960.0 + 600.0 * a.cos()).round(),
                (540.0 + 320.0 * a.sin()).round(),
            ]
        };
        let a = i as f64 * 2.4;
        s.drift(l, at(a), at(a + 1.2));
        s.turn(l, 90.0 - 20.0 * (i % 9) as f64);
        s.set(l, props::OPACITY, Value::Scalar(60.0));
        if i % 4 == 0 {
            s.blend(l, BlendMode::Screen);
        }
    }
    s
}

/// A film with a grade and a title.
fn film(file: &str, size: [u32; 2]) -> Scene {
    let mut s = Scene::new();
    let c = s.comp("Main", size);
    let k = f64::from(size[1]) / 1080.0;
    let at = |x: f64, y: f64| [x * k, y * k];
    s.film(c, file, size);
    let grade = s.solid(c, "Grade", [0.98, 0.72, 0.46], size);
    let [x, y] = at(960.0, 540.0);
    s.place(grade, x, y);
    s.blend(grade, BlendMode::SoftLight);
    s.set(grade, props::OPACITY, Value::Scalar(45.0));
    let edge = s.solid(c, "Vignette", [0.0; 3], size);
    s.place(edge, x, y);
    let mask = s.mask(edge, blob([x, y], 900.0 * k, 1.1), 260.0 * k);
    s.run(Command::SetMask {
        at: edge,
        mask: Mask {
            inverted: true,
            ..Mask::new(mask, "Mask")
        },
    });
    let keys = [blob([x, y], 900.0 * k, 1.1), blob([x, y], 760.0 * k, 1.25)].map(Value::Path);
    let [from, to] = keys;
    s.go_at(edge, &Mask::prop(mask, props::PATH), from, to);
    let title = s.text(c, "Title", "Somewhere in the north", 96.0 * k);
    s.drift(title, at(140.0, 900.0), at(220.0, 900.0));
    s
}

/// Compositions in compositions, some of them several times.
fn nested() -> Scene {
    let mut s = Scene::new();
    let tile = s.comp("Tile", [640, 360]);
    for i in 0..4 {
        let l = s.solid(tile, &format!("Part {}", i + 1), hue(i), [120, 160]);
        let x = 100.0 + 145.0 * i as f64;
        s.drift(l, [x, 90.0], [x + 40.0, 270.0]);
        s.turn(l, 120.0);
    }
    let wall = s.comp("Wall", HD);
    for i in 0..9 {
        let l = s.nest(wall, &format!("Tile {}", i + 1), tile);
        s.place(
            l,
            320.0 + 640.0 * (i % 3) as f64,
            180.0 + 360.0 * (i / 3) as f64,
        );
        s.set(l, props::ANCHOR, Value::Vec3([320.0, 180.0, 0.0]));
    }
    let c = s.comp("Main", HD);
    for (i, size) in [100.0, 60.0, 30.0].into_iter().enumerate() {
        let l = s.nest(c, &format!("Wall {}", i + 1), wall);
        s.set(l, props::ANCHOR, Value::Vec3([960.0, 540.0, 0.0]));
        s.place(l, 960.0, 540.0);
        s.set(l, props::SCALE, Value::Vec3([size, size, 100.0]));
        s.turn(l, 30.0 * i as f64 - 15.0);
    }
    s
}

/// Ten fast layers with motion blur.
fn motion_blur() -> Scene {
    let mut s = stack(11);
    let c = Id(1);
    let mut settings = s.0.project().comp(c).expect("comp").settings.clone();
    settings.motion_blur = MotionBlur {
        enabled: true,
        ..MotionBlur::default()
    };
    s.run(Command::SetCompSettings { comp: c, settings });
    let comp = s.0.project().comp(c).expect("comp").clone();
    for (id, l) in comp.layers_in_order() {
        if l.name != "Background" {
            let at = LayerRef { comp: c, layer: id };
            s.switch(at, Switch::MotionBlur, true);
        }
    }
    s
}

/// Shapes that change all the time: repeated, trimmed, dashed, with gradients.
fn shapes() -> Scene {
    let mut s = Scene::new();
    let c = s.comp("Main", HD);
    let two = |x: f64, y: f64| Value::Vec2([x, y]);
    let fill = |paint| ShapeKind::Fill {
        paint,
        rule: FillRule::NonZero,
    };
    let stroke = ShapeKind::Stroke {
        paint: PaintKind::Color,
        cap: LineCap::Round,
        join: LineJoin::Round,
        width: Default::default(),
    };
    let color = |i: usize| {
        let [r, g, b] = hue(i);
        (props::COLOR, Value::Color([r, g, b, 1.0]))
    };
    let layer = |s: &mut Scene, name: &str, x: f64, y: f64| {
        let l = s.add(c, Layer::new(name, LayerKind::Shape, Time::ZERO, END));
        s.place(l, x, y);
        l
    };
    let sky = layer(&mut s, "Sky", 960.0, 540.0);
    s.shape(
        sky,
        0,
        ShapeKind::Rectangle,
        &[(props::SIZE, two(1920.0, 1080.0))],
    );
    let ends = [
        (props::START, two(0.0, -540.0)),
        (props::END, two(0.0, 540.0)),
    ];
    s.shape(sky, 1, fill(PaintKind::Linear), &ends);

    let star = ShapeKind::Polygon { star: true };
    let wheel = layer(&mut s, "Wheel", 960.0, 540.0);
    let small = [
        (props::OUTER_RADIUS, Value::Scalar(60.0)),
        (props::INNER_RADIUS, Value::Scalar(28.0)),
        (props::POSITION, two(0.0, -380.0)),
    ];
    s.shape(wheel, 0, star, &small);
    s.shape(wheel, 1, fill(PaintKind::Color), &[color(1)]);
    let around = [
        (props::COPIES, Value::Scalar(24.0)),
        (props::POSITION, two(0.0, 0.0)),
        (props::ROTATION_Z, Value::Scalar(15.0)),
    ];
    s.shape(wheel, 2, ShapeKind::Repeat { above: true }, &around);
    s.turn(wheel, 180.0);

    for i in 0..3 {
        let ring = layer(&mut s, &format!("Ring {}", i + 1), 960.0, 540.0);
        let d = 420.0 + 200.0 * i as f64;
        s.shape(ring, 0, ShapeKind::Ellipse, &[(props::SIZE, two(d, d))]);
        let trim = s.shape(ring, 1, ShapeKind::Trim { in_a_row: false }, &[]);
        let dashes = [
            color(i),
            (props::STROKE_WIDTH, Value::Scalar(18.0)),
            (props::DASH, Value::Scalar(40.0)),
            (props::GAP, Value::Scalar(26.0)),
        ];
        s.shape(ring, 2, stroke.clone(), &dashes);
        let end = Shape::prop(trim, props::TRIM_END);
        s.go_at(ring, &end, Value::Scalar(5.0), Value::Scalar(100.0));
        s.turn(ring, 90.0);
    }
    let blot = layer(&mut s, "Blot", 960.0, 540.0);
    let p = s.shape(blot, 0, ShapeKind::Path, &[]);
    s.shape(blot, 1, fill(PaintKind::Color), &[color(0)]);
    let [from, to] = [0.6, 1.3].map(|d| Value::Path(blob([0.0; 2], 170.0, d)));
    s.go_at(blot, &Shape::prop(p, props::PATH), from, to);
    s
}

/// 32 bits in ACEScg: mattes, blending modes and an adjustment layer.
fn mattes() -> Scene {
    let mut s = Scene::new();
    let mut settings = s.0.project().settings.clone();
    settings.bit_depth = BitDepth::ThirtyTwo;
    settings.working_space = Some("ACEScg".into());
    s.run(Command::SetProjectSettings { settings });
    let c = s.comp("Main", HD);
    s.solid(c, "Background", [0.12, 0.1, 0.16], HD);
    let modes = [BlendMode::Add, BlendMode::Overlay, BlendMode::Multiply];
    for (i, mode) in modes.into_iter().enumerate() {
        let x = 480.0 * (i + 1) as f64;
        let l = s.solid(c, &format!("Colour {}", i + 1), hue(i), [800, 800]);
        s.drift(l, [x, 400.0], [x, 680.0]);
        let m = s.solid(c, &format!("Matte {}", i + 1), [1.0; 3], [560, 560]);
        s.place(m, x, 540.0);
        s.turn(m, 90.0);
        s.matte(
            l,
            m,
            [MatteMode::Alpha, MatteMode::Luma, MatteMode::AlphaInverted][i],
        );
        s.blend(l, mode);
    }
    let words = s.text(c, "Words", "IN LIGHT", 380.0);
    s.place(words, 60.0, 680.0);
    let shine = s.solid(c, "Shine", hue(1), [2200, 300]);
    s.drift(shine, [960.0, 100.0], [960.0, 980.0]);
    s.matte(shine, words, MatteMode::Alpha);
    let grade = s.solid(c, "Grade", [1.0, 0.9, 0.8], HD);
    s.place(grade, 960.0, 540.0);
    s.switch(grade, Switch::Adjustment, true);
    s.blend(grade, BlendMode::Screen);
    s.set(grade, props::OPACITY, Value::Scalar(30.0));
    s
}

fn scenes() -> Vec<(&'static str, Scene)> {
    vec![
        ("01-opener", opener()),
        ("02-titles", titles()),
        ("03-ten-layers", stack(10)),
        ("04-twenty-layers", stack(20)),
        ("05-film-1080p", film("film-1080p.mp4", HD)),
        ("06-film-4k", film("film-4k.mp4", [3840, 2160])),
        ("07-nested", nested()),
        ("08-motion-blur", motion_blur()),
        ("09-shapes", shapes()),
        ("10-mattes-aces", mattes()),
    ]
}

#[test]
fn ten_scenes_open_and_have_something_to_draw() {
    let write = std::env::var_os("MISH_WRITE_SCENES").is_some();
    for (name, s) in scenes() {
        let file = folder().join(format!("{name}.mish"));
        if write {
            mish_project::save(s.0.project(), &file).expect("save");
        }
        let p = mish_project::load(&file).unwrap_or_else(|e| panic!("{name}: {e}"));
        let (id, _, comp) = p.find_comp("Main").expect("Main");
        let last = comp.settings.duration_frames() - 1;
        for frame in [0, last / 2, last] {
            let t = comp.settings.frame_rate.frame_to_time(frame);
            let plan = mish_render::plan(&p, id, t, &Default::default());
            let ops = plan.expect("plan").ops.len();
            // What is out of sight is not drawn: some layers come in from the side at first.
            let least = if frame == last / 2 { 3 } else { 2 };
            assert!(ops >= least, "{name}, frame {frame}: {ops} layers");
        }
    }
    let files = std::fs::read_dir(folder()).expect("folder").flatten();
    let all = files.filter(|f| f.path().extension().is_some_and(|e| e == "mish"));
    assert_eq!(all.count(), 10);
}
