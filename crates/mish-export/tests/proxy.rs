// SPDX-License-Identifier: GPL-3.0-only
//! Proxies of films and of pictures beside the files they stand for, frame by frame. Needs ffmpeg
//! and the media helper; skipped without them unless MISH_REQUIRE_FFMPEG=1.

use mish_core::project::{AlphaMode, FieldMode, Footage};
use mish_core::{Command as Change, Id, Project};
use mish_export::ExportError;
use mish_export::proxy::{Made, make};
use mish_media::client::{HelperCommand, MediaClient, OpenOptions};
use mish_media::frame::to_rgba;
use mish_media::source::{opened_sequence, pick};
use mish_render::{FootageMedia, Media};
use std::path::{Path, PathBuf};
use std::process::Command;

fn ready() -> bool {
    let ff = Command::new("ffmpeg").arg("-version").output();
    let ok = ff.is_ok_and(|o| o.status.success()) && HelperCommand::locate().is_ok();
    let needed = std::env::var("MISH_REQUIRE_FFMPEG").as_deref() == Ok("1");
    assert!(ok || !needed, "ffmpeg or the media helper is missing");
    ok
}

/// An empty folder for a test.
fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(format!("proxy-{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    dir
}

fn ffmpeg(args: &[&str], file: &Path) {
    let mut c = Command::new("ffmpeg");
    c.args(["-y", "-v", "error"]).args(args).arg(file);
    let o = c.output().expect("ffmpeg");
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
}

fn imported(file: &Path, sequence: Option<[u32; 2]>) -> Footage {
    let mut c = MediaClient::new().expect("client");
    let opts = OpenOptions {
        sequence,
        hardware: false,
    };
    let (_, info) = c.open(file, opts).expect("open");
    mish_media::source::footage_for(&file.to_string_lossy(), sequence, &info, false)
}

fn on(f: &Footage, made: &Made) -> Footage {
    Footage {
        proxy: Some(made.path.to_string_lossy().into_owned()),
        use_proxy: true,
        ..f.clone()
    }
}

struct Shown {
    size: [usize; 2],
    px: Vec<f32>,
}

impl Shown {
    /// Colour and alpha at a place, in parts of the picture.
    fn at(&self, x: f64, y: f64) -> [f32; 4] {
        let [w, h] = self.size;
        let i = ((y * h as f64) as usize * w + (x * w as f64) as usize) * 4;
        self.px[i..i + 4].try_into().expect("four")
    }
}

/// The frame that is shown at `seconds`, before fields are taken apart.
fn shown(f: &Footage, seconds: f64) -> Shown {
    let mut c = MediaClient::new().expect("client");
    let file = f.proxy.as_ref().filter(|_| f.use_proxy).unwrap_or(&f.path);
    let opts = OpenOptions {
        sequence: opened_sequence(f),
        hardware: false,
    };
    let (h, info) = c.open(Path::new(file), opts).expect("open");
    let v = info.video.expect("video");
    let frame = pick(&v, f, seconds).frame;
    let read = c.video(h, frame, |d, bytes| {
        let size = [d.width as usize, d.height as usize];
        let mut px = vec![0.0; size[0] * size[1] * 4];
        to_rgba(d, bytes, &mut px).expect("pixels");
        Shown { size, px }
    });
    read.expect("frame")
}

fn close(a: [f32; 4], b: [f32; 4], far: f32, what: &str) {
    let d = a.iter().zip(&b).map(|(a, b)| (a - b).abs());
    assert!(d.fold(0.0, f32::max) <= far, "{what}: {a:?} {b:?}");
}

/// A grey that is another one in every frame.
const STEPS: &str = "geq=lum='16+mod(N*37,200)':cb=128:cr=128";

#[test]
fn every_frame_of_a_film_has_its_own_in_the_proxy() {
    if !ready() {
        return;
    }
    let dir = folder("film");
    let film = dir.join("clip.mp4");
    let from = format!("color=s=640x362:r=30000/1001:d=1,{STEPS}");
    ffmpeg(
        &[
            "-f", "lavfi", "-i", &from, "-c:v", "libx264", "-qp", "4", "-pix_fmt", "yuv420p",
        ],
        &film,
    );
    let f = imported(&film, None);
    let mut heard = Vec::new();
    let made = make(&f, &dir, &mut |done, all| {
        heard.push((done, all));
        true
    });
    let made = made.expect("made");
    assert_eq!(
        made,
        Made {
            path: dir.join("clip.mov"),
            lost: 0
        }
    );
    let n = f.meta.as_ref().expect("meta").frames;
    assert!(n >= 29, "{n}");
    assert_eq!(heard.first(), Some(&(0, n)));
    assert_eq!(heard.last(), Some(&(n, n)));
    let small = on(&f, &made);
    for i in 0..n {
        let t = (i as f64 + 0.5) * 1001.0 / 30_000.0;
        let (a, b) = (shown(&f, t), shown(&small, t));
        assert_eq!(b.size, [320, 182]);
        close(a.at(0.5, 0.5), b.at(0.5, 0.5), 0.02, &format!("frame {i}"));
    }
    // Another one does not take its place, and nothing unfinished is left.
    let again = make(&f, &dir, &mut |_, _| true).expect("made");
    assert_eq!(again.path, dir.join("clip 2.mov"));
    let stopped = make(&f, &dir, &mut |done, _| done < 5);
    assert!(matches!(stopped, Err(ExportError::Stopped)), "{stopped:?}");
    assert_eq!(std::fs::read_dir(&dir).expect("read").count(), 3);
}

#[test]
fn transparency_and_the_colour_of_edges_are_kept() {
    if !ready() {
        return;
    }
    let dir = folder("alpha");
    let film = dir.join("clip.mov");
    // Red on the left, clear blue on the right; the middle is half red.
    let px = "format=rgba,geq=r='if(lt(X,101),255,0)':g=0:b='if(lt(X,101),0,255)':a='if(lt(X,101),255,0)'";
    let from = format!("color=s=200x100:r=25:d=0.2,{px}");
    ffmpeg(
        &[
            "-f", "lavfi", "-i", &from, "-c:v", "qtrle", "-pix_fmt", "argb",
        ],
        &film,
    );
    let f = imported(&film, None);
    assert_eq!(f.alpha, AlphaMode::Straight);
    let small = on(&f, &make(&f, &dir, &mut |_, _| true).expect("made"));
    let s = shown(&small, 0.1);
    assert_eq!(s.size, [100, 50]);
    close(s.at(0.2, 0.5), [1.0, 0.0, 0.0, 1.0], 0.02, "opaque");
    assert!(s.at(0.8, 0.5)[3] < 0.01);
    let edge = s.at(0.505, 0.5);
    assert!((edge[3] - 0.5).abs() < 0.05, "{edge:?}");
    assert!(edge[0] > 0.8 && edge[2] < 0.2, "{edge:?}");
}

#[test]
fn fields_of_a_proxy_are_those_of_the_film() {
    if !ready() {
        return;
    }
    let dir = folder("fields");
    let film = dir.join("clip.mov");
    // The upper field is bright, the lower one dark.
    let from = "color=s=320x240:r=25:d=0.2,geq=lum='if(mod(Y,2),40,200)':cb=128:cr=128";
    ffmpeg(
        &[
            "-f", "lavfi", "-i", from, "-c:v", "ffv1", "-pix_fmt", "yuv422p",
        ],
        &film,
    );
    let mut f = imported(&film, None);
    f.fields = FieldMode::UpperFirst;
    let small = on(&f, &make(&f, &dir, &mut |_, _| true).expect("made"));
    let (a, b) = (shown(&f, 0.1), shown(&small, 0.1));
    assert_eq!(b.size, [160, 120]);
    for y in [40, 41] {
        let of = |s: &Shown| s.px[(y * s.size[0] + 50) * 4];
        assert!(
            (of(&a) - of(&b)).abs() < 0.03,
            "line {y}: {} {}",
            of(&a),
            of(&b)
        );
    }
}

#[test]
fn frames_of_uneven_length_keep_their_time() {
    if !ready() {
        return;
    }
    let dir = folder("uneven");
    let film = dir.join("clip.mkv");
    // Thirty a second, with a pause of half a second in the middle.
    let from = format!("color=s=320x240:r=30:d=1,{STEPS},setpts='N/30/TB+gte(N,15)*0.5/TB'");
    ffmpeg(
        &[
            "-f",
            "lavfi",
            "-i",
            &from,
            "-fps_mode",
            "vfr",
            "-c:v",
            "ffv1",
            "-pix_fmt",
            "yuv420p",
        ],
        &film,
    );
    let f = imported(&film, None);
    let small = on(&f, &make(&f, &dir, &mut |_, _| true).expect("made"));
    for t in [0.05, 0.25, 0.49, 0.7, 0.95, 1.05, 1.25, 1.45] {
        let (a, b) = (shown(&f, t), shown(&small, t));
        close(a.at(0.5, 0.5), b.at(0.5, 0.5), 0.02, &format!("at {t}"));
    }
}

#[test]
fn a_film_that_is_turned_comes_out_upright() {
    if !ready() {
        return;
    }
    let dir = folder("turned");
    let (flat, film) = (dir.join("flat.mp4"), dir.join("clip.mp4"));
    let from = "color=s=320x240:r=25:d=0.2,geq=lum='if(lt(X,160),200,40)':cb=128:cr=128";
    ffmpeg(
        &[
            "-f", "lavfi", "-i", from, "-c:v", "libx264", "-pix_fmt", "yuv420p",
        ],
        &flat,
    );
    let flat = flat.to_string_lossy().into_owned();
    ffmpeg(
        &["-display_rotation", "90", "-i", &flat, "-c", "copy"],
        &film,
    );
    let f = imported(&film, None);
    let m = f.meta.as_ref().expect("meta");
    assert_eq!([m.width, m.height], [240, 320]);
    let small = on(&f, &make(&f, &dir, &mut |_, _| true).expect("made"));
    // As the renderer shows both.
    let id = Id(1);
    let frame = |f: &Footage| {
        let mut p = Project::new();
        let c = Change::AddFootage {
            id,
            name: "a".into(),
            parent: None,
            footage: f.clone(),
        };
        c.apply(&mut p).expect("added");
        let media = FootageMedia::new(MediaClient::new().expect("client"));
        media.sync(&p);
        assert!(media.frame(id, 0.1).is_some(), "{:?}", media.error(id));
        media.info(id).and_then(|i| i.video).expect("video")
    };
    let (own, copy) = (frame(&f), frame(&small));
    assert_eq!(copy.rotation, 0);
    assert_eq!([copy.width, copy.height], [120, 160]);
    // Which end is bright depends on the turn: both have to say the same.
    let a = shown(&f, 0.1);
    let turned = mish_media::source::rotate(&a.px, 320, 240, own.rotation);
    let a = Shown {
        size: [turned.1 as usize, turned.2 as usize],
        px: turned.0,
    };
    let b = shown(&small, 0.1);
    for y in [0.2, 0.8] {
        close(a.at(0.5, y), b.at(0.5, y), 0.02, &format!("at {y}"));
    }
}

#[test]
fn pictures_brighter_than_white_stay_pictures() {
    if !ready() {
        return;
    }
    let dir = folder("bright");
    let name = |n: u32| dir.join(format!("shot_{n:04}.exr"));
    // One is missing, as it may be in a render that is not finished.
    for n in [7, 8, 10] {
        let v = n as f32;
        let px = image::Rgba([v, 0.25, -0.5, 1.0]);
        image::Rgba32FImage::from_pixel(64, 32, px)
            .save(name(n))
            .expect("write");
    }
    let f = imported(&name(7), Some([7, 10]));
    let made = make(&f, &dir, &mut |_, _| true).expect("made");
    assert_eq!(
        made,
        Made {
            path: dir.join("shot").join("shot_0007.exr"),
            lost: 1,
        }
    );
    let mut small = on(&f, &made);
    small.frame_rate = Some(mish_core::FrameRate::FPS_25);
    for (i, v) in [(0, 7.0), (1, 8.0), (3, 10.0)] {
        let s = shown(&small, (f64::from(i) + 0.5) / 25.0);
        assert_eq!(s.size, [32, 16]);
        close(s.at(0.5, 0.5), [v, 0.25, -0.5, 1.0], 0.001, &format!("{i}"));
    }
}

#[test]
fn the_sound_of_the_file_is_heard_with_its_proxy() {
    use mish_audio::{FootageAudio, Pcm};
    if !ready() {
        return;
    }
    let dir = folder("sound");
    let film = dir.join("clip.mov");
    ffmpeg(
        &[
            "-f",
            "lavfi",
            "-i",
            "color=s=64x64:r=25:d=1",
            "-f",
            "lavfi",
            "-i",
            "sine=440:d=1",
            "-c:v",
            "ffv1",
            "-c:a",
            "pcm_s16le",
        ],
        &film,
    );
    let f = imported(&film, None);
    let small = on(&f, &make(&f, &dir, &mut |_, _| true).expect("made"));
    let read = |f: &Footage| {
        let mut p = Project::new();
        let c = Change::AddFootage {
            id: Id(1),
            name: "a".into(),
            parent: None,
            footage: f.clone(),
        };
        c.apply(&mut p).expect("added");
        let (mut mixed, mut drawn) = (vec![0.0; 9600], vec![0.0; 9600]);
        let audio = FootageAudio::new(MediaClient::new().expect("client"), 48_000);
        audio.sync(&p);
        assert!(audio.read(Id(1), 12_000, &mut mixed));
        let media = FootageMedia::new(MediaClient::new().expect("client"));
        media.sync(&p);
        assert!(media.sound(Id(1), 12_000, &mut drawn));
        (mixed, drawn)
    };
    let own = read(&f);
    assert!(own.0.iter().any(|v| v.abs() > 0.05));
    assert!(own.1.iter().any(|v| v.abs() > 0.05));
    assert_eq!(read(&small), own);
}

#[test]
fn what_does_not_move_has_no_proxy() {
    if !ready() {
        return;
    }
    let dir = folder("still");
    let file = dir.join("a.png");
    image::RgbaImage::new(8, 8).save(&file).expect("write");
    let f = imported(&file, None);
    assert!(make(&f, &dir, &mut |_, _| true).is_err());
}
