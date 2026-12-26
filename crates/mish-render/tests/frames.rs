// SPDX-License-Identifier: GPL-3.0-only
//! Finished frames kept in memory and on disk: the limits, what survives a restart, when a
//! kept frame is the right one, and what an edit leaves to be drawn again.

mod common;

use common::B;
use mish_color::Ocio;
use mish_core::layer::{LayerKind, props};
use mish_core::project::Footage;
use mish_core::testgen::{Rng, command};
use mish_core::{Command, Id, Project, Time, Value};
use mish_render::{
    CancelToken, Engine, Frames, LARGEST, Look, NoMedia, Output, Picture, Place, RenderSettings,
    Stamps, frame_key, plan,
};
use std::path::PathBuf;

const MB: u64 = 1 << 20;

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("mish-frames-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).expect("folder");
        Dir(d)
    }

    /// The files under it, except the lock.
    fn files(&self) -> Vec<(PathBuf, u64)> {
        let mut all = Vec::new();
        for sub in std::fs::read_dir(&self.0).expect("folder").flatten() {
            if sub.path().is_dir() {
                for f in std::fs::read_dir(sub.path()).expect("folder").flatten() {
                    all.push((f.path(), f.metadata().expect("file").len()));
                }
            }
        }
        all
    }

    fn bytes(&self) -> u64 {
        self.files().iter().map(|(_, n)| n).sum()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// 256 KB that do not pack.
fn noise(seed: u64) -> Picture {
    let mut r = Rng::new(seed + 1);
    Picture {
        width: 256,
        height: 256,
        pixels: (0..256 * 256 * 4).map(|_| r.below(256) as u8).collect(),
    }
}

#[test]
fn memory_gives_back_what_it_was_given_and_keeps_its_limit() {
    let f = Frames::new(MB);
    for k in 0..20 {
        f.keep(k, &noise(k), 1.0);
        assert!(f.usage().memory <= MB, "{:?}", f.usage());
        assert_eq!(f.get(k), Some(noise(k)));
    }
    let places = f.places(&(0..20).map(Some).collect::<Vec<_>>());
    assert_eq!(places.iter().flatten().count(), 3, "{places:?}");
    // A plain frame takes next to nothing.
    let plain = Picture {
        width: 1920,
        height: 1080,
        pixels: [20, 40, 60, 255].repeat(1920 * 1080),
    };
    let f = Frames::new(MB);
    f.keep(1, &plain, 1.0);
    assert!(f.usage().memory < 64 * 1024, "{:?}", f.usage());
    assert_eq!(f.get(1), Some(plain));
    f.set_memory_limit(0);
    assert_eq!((f.usage().memory, f.get(1)), (0, None));
}

#[test]
fn frames_on_disk_are_there_after_a_restart() {
    let dir = Dir::new("restart");
    let f = Frames::new(8 * MB);
    assert!(f.open_disk(&dir.0, 8 * MB).expect("open"));
    for k in 0..4 {
        f.keep(k, &noise(k), 1.0);
        f.save(k).expect("save");
    }
    assert_eq!(f.usage().disk, dir.bytes());
    // Another window at the same time does without.
    let other = Frames::new(MB);
    assert!(!other.open_disk(&dir.0, 8 * MB).expect("open"));
    drop(f);

    let f = Frames::new(8 * MB);
    assert!(f.open_disk(&dir.0, 8 * MB).expect("open"));
    assert_eq!(
        f.places(&[Some(2), Some(9), None]),
        [Some(Place::Disk), None, None]
    );
    assert_eq!(f.get(2), Some(noise(2)));
    // Read once, it is in memory.
    assert_eq!(f.places(&[Some(2)]), [Some(Place::Memory)]);
    f.clear();
    assert_eq!(
        (dir.files().len(), f.usage().disk, f.usage().memory),
        (0, 0, 0)
    );
}

#[test]
fn the_disk_keeps_its_limit_and_drops_what_was_not_used_longest() {
    let dir = Dir::new("limit");
    let f = Frames::new(8 * MB);
    assert!(f.open_disk(&dir.0, MB).expect("open"));
    for k in 0..12 {
        f.keep(k, &noise(k), 1.0);
        f.save(k).expect("save");
        assert!(dir.bytes() <= MB);
        assert_eq!(f.usage().disk, dir.bytes());
    }
    drop(f);
    // The use of a frame is remembered from one run to the next.
    std::thread::sleep(std::time::Duration::from_millis(30));
    let f = Frames::new(8 * MB);
    assert!(f.open_disk(&dir.0, MB).expect("open"));
    assert_eq!(f.get(9), Some(noise(9)));
    drop(f);
    let f = Frames::new(8 * MB);
    assert!(f.open_disk(&dir.0, MB / 2).expect("open"));
    assert_eq!(
        f.places(&[Some(9), Some(10), Some(11)]),
        [Some(Place::Disk), None, None]
    );
    assert_eq!(dir.files().len(), 1);
    f.set_disk_limit(0);
    assert_eq!(dir.files().len(), 0);
}

#[test]
fn a_damaged_file_is_not_shown() {
    let dir = Dir::new("damaged");
    let f = Frames::new(8 * MB);
    assert!(f.open_disk(&dir.0, 8 * MB).expect("open"));
    for k in 0..3 {
        f.keep(k, &noise(k), 1.0);
        f.save(k).expect("save");
    }
    drop(f);
    let path = |k: u64| dir.0.join("00").join(format!("{k:016x}-1.frame"));
    let mut bytes = std::fs::read(path(0)).expect("file");
    let last = bytes.len() - 1;
    bytes[last] ^= 1;
    std::fs::write(path(0), &bytes).expect("write");
    std::fs::write(path(1), &bytes[..40]).expect("write");
    std::fs::write(dir.0.join("00").join("half.part"), b"x").expect("write");
    let f = Frames::new(8 * MB);
    assert!(f.open_disk(&dir.0, 8 * MB).expect("open"));
    assert_eq!((f.get(0), f.get(1)), (None, None));
    assert_eq!(f.get(2), Some(noise(2)));
    assert_eq!(dir.files().len(), 1);
}

fn key_of(p: &Project, c: Id, look: Look, stamps: &Stamps) -> Option<u64> {
    let plan = plan(p, c, Time::ZERO, &RenderSettings::default()).expect("plan");
    let mut out = Output::png(p, &Ocio::new()).expect("output");
    out.look = look;
    frame_key(p, &plan, &out, stamps)
}

#[test]
fn a_kept_frame_is_found_only_while_it_is_right() {
    let dir = Dir::new("key");
    let file = dir.0.join("clip.mov");
    let mut b = B::new();
    let c = b.comp(32, 32, [0.2, 0.3, 0.4]);
    let top = b.solid(c, [1.0; 4], 16, 16, [0.0, 0.0]);
    let look = Look::default();
    let key = |b: &B| key_of(b.p(), c, look, &Stamps::new());
    let first = key(&b).expect("no footage");
    b.set(top, props::OPACITY, Value::Scalar(50.0));
    assert_ne!(key(&b), Some(first));
    b.set(top, props::OPACITY, Value::Scalar(100.0));
    assert_eq!(key(&b), Some(first), "as it was before");
    let brighter = Look {
        exposure: 1.0,
        ..look
    };
    assert_ne!(key_of(b.p(), c, brighter, &Stamps::new()), Some(first));

    // Footage inside another composition.
    let item = b.p().peek_id();
    b.ap(Command::AddFootage {
        id: item,
        name: "clip".into(),
        parent: None,
        footage: Footage::file(file.to_str().expect("path")),
    });
    let inner = b.comp(32, 32, [0.0; 3]);
    b.layer(inner, LayerKind::Footage { item }, [16.0, 16.0]);
    b.layer(c, LayerKind::Comp { item: inner }, [16.0, 16.0]);
    assert_eq!(key(&b), None, "the file is not there");
    std::fs::write(&file, b"one").expect("write");
    let with = key(&b);
    assert!(with.is_some());
    assert_eq!(key(&b), with);
    std::fs::write(&file, b"another").expect("write");
    assert_ne!(key(&b), with, "the file has changed");
}

#[test]
fn a_change_to_the_top_layer_leaves_the_lower_ones_alone() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let mut b = B::new();
    let c = b.comp(64, 64, [0.0; 3]);
    let mut top = None;
    for i in 0..10 {
        let k = f64::from(i) / 10.0;
        top = Some(b.solid(c, [k, 0.5, 1.0 - k, 1.0], 32, 32, [k * 30.0, 4.0]));
    }
    let top = top.expect("layers");
    let mut go = |b: &B| {
        let before = e.stats.layer_passes;
        let s = RenderSettings::default();
        e.render(b.p(), c, Time::ZERO, &s, &NoMedia, &CancelToken::new())
            .expect("render");
        e.stats.layer_passes - before
    };
    assert_eq!(go(&b), 10);
    for v in [10.0, 20.0, 30.0] {
        b.set(top, props::OPACITY, Value::Scalar(v));
        assert_eq!(go(&b), 1, "only the top one");
    }
    assert_eq!(go(&b), 0);
}

/// Hours of editing in short: thousands of random changes, a frame after each few. No
/// level ever passes its limit, on the graphics card, in memory or in files.
#[test]
fn random_editing_never_passes_the_limits() {
    let Some(mut e) = common::engine() else {
        return;
    };
    let f = Frames::new(MB);
    let dir = Dir::new("random");
    assert!(f.open_disk(&dir.0, MB / 2).expect("open"));
    let (drawn, full) = edit_at_random(&mut e, &f, &dir, 7, LARGEST, |step| step < 4000);
    assert!(drawn > 100, "{drawn}");
    assert!(full, "the limit was never near");
}

/// The same for as long as it is told to, and what the process takes meanwhile: `--ignored
/// --nocapture` in a release build, `MISH_EDIT_MINUTES=120`. A new project now and then, as
/// one that only grows says nothing about what is left behind; the engine stays.
#[test]
#[ignore = "takes as long as MISH_EDIT_MINUTES says"]
fn hours_of_random_editing_leave_nothing_behind() {
    let minutes = std::env::var("MISH_EDIT_MINUTES").ok();
    let minutes: f64 = minutes.and_then(|v| v.parse().ok()).unwrap_or(1.0);
    let Some(mut e) = common::engine() else {
        return;
    };
    let f = Frames::new(MB);
    let dir = Dir::new("hours");
    assert!(f.open_disk(&dir.0, MB / 2).expect("open"));
    let start = std::time::Instant::now();
    let left = || start.elapsed().as_secs_f64() < minutes * 60.0;
    let mut seed = 0;
    while left() {
        seed += 1;
        // Every other one with compositions drawn in parts.
        let largest = if seed % 2 == 0 { 128 } else { LARGEST };
        let (drawn, _) = edit_at_random(&mut e, &f, &dir, seed, largest, |s| s < 4000 && left());
        let min = start.elapsed().as_secs_f64() / 60.0;
        println!("{min:.1} min, project {seed}: {drawn} frames");
    }
}

/// How many frames were drawn, and whether the graphics card's limit was near.
fn edit_at_random(
    e: &mut Engine,
    f: &Frames,
    dir: &Dir,
    seed: u64,
    largest: u32,
    go_on: impl Fn(usize) -> bool,
) -> (u32, bool) {
    let vram = 4 * MB;
    e.set_cache_budget(vram);
    let (stamps, ocio) = (Stamps::new(), Ocio::new());
    let mut rng = Rng::new(seed);
    let mut p = Project::new();
    let (mut drawn, mut full) = (0, false);
    for step in (0..).take_while(|s| go_on(*s)) {
        let _ = command(&p, &mut rng).apply(&mut p);
        if step % 8 != 0 {
            continue;
        }
        let comps: Vec<(Id, [u32; 2])> = p
            .comps()
            .map(|(id, _, c)| (id, [c.settings.width, c.settings.height]))
            .collect();
        let Some((c, size)) = comps.get(rng.below(comps.len().max(1))).copied() else {
            continue;
        };
        let s = RenderSettings {
            downsample: size[0].max(size[1]).div_ceil(256).max(1),
            largest,
            ..RenderSettings::default()
        };
        let Ok(plan) = plan(&p, c, Time::ZERO, &s) else {
            continue;
        };
        let Ok(frame) = e.render_plan(&plan, &NoMedia, &CancelToken::new()) else {
            continue;
        };
        drawn += 1;
        let out = Output::png(&p, &ocio).expect("output");
        if let Some(k) = frame_key(&p, &plan, &out, &stamps).filter(|_| frame.complete) {
            let t = e.output(&frame, &out).expect("output");
            let pixels = e.gpu().read_texture_rgba8(&t).expect("read");
            let picture = Picture {
                width: frame.width,
                height: frame.height,
                pixels,
            };
            f.keep(k, &picture, plan.work());
            f.save(k).expect("save");
            assert_eq!(f.get(k), Some(picture));
        }
        assert!(e.cache_bytes() <= vram);
        let frame = u64::from(plan.width) * u64::from(plan.height) * 8;
        assert!(e.spare_bytes() <= (1024 * MB).max(8 * frame));
        full |= e.cache_bytes() > vram / 2;
        assert!(f.usage().memory <= MB && f.usage().disk <= MB / 2);
        assert_eq!(f.usage().disk, dir.bytes());
    }
    (drawn, full)
}

/// Not a check of speed, which depends on the machine: `--ignored --nocapture` prints how
/// long a 4K frame takes on its way back.
#[test]
#[ignore = "prints times"]
fn time_of_a_4k_frame() {
    let dir = Dir::new("time");
    let (w, h) = (3840u32, 2160u32);
    let mut r = Rng::new(3);
    // Soft shades with a little noise, as film has.
    let pixels: Vec<u8> = (0..w * h)
        .flat_map(|i| {
            let (x, y) = (i % w, i / w);
            let n = r.below(3) as u32;
            [
                (x / 16 + n) as u8,
                (y / 9 + n) as u8,
                ((x + y) / 24) as u8,
                255,
            ]
        })
        .collect();
    let p = Picture {
        width: w,
        height: h,
        pixels,
    };
    let f = Frames::new(1024 * MB);
    assert!(f.open_disk(&dir.0, 1024 * MB).expect("open"));
    let time = |name: &str, go: &mut dyn FnMut()| {
        let t = std::time::Instant::now();
        for _ in 0..20 {
            go();
        }
        println!("{name}: {:.1} ms", t.elapsed().as_secs_f64() * 50.0);
    };
    let mut k = 0;
    time("pack", &mut || {
        k += 1;
        f.keep(k, &p, 1.0);
    });
    println!("packed to {:.1} MB of 33.2", f.usage().memory as f64 / 20e6);
    let mut k = 0;
    time("write", &mut || {
        k += 1;
        f.save(k).expect("save");
    });
    time("from memory", &mut || assert!(f.get(1).is_some()));
    f.set_memory_limit(0);
    time("from disk", &mut || assert!(f.get(1).is_some()));
}
