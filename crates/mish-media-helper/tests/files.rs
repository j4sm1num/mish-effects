// SPDX-License-Identifier: GPL-3.0-only
//! What the helper is given to read: files that the main process opened.

mod common;

use common::*;
use mish_media::client::{HelperCommand, MediaClient, MediaError, OpenOptions};
use mish_media::proto::{EncodeSettings, ErrorKind, VideoCodec, VideoEncode, WRITES};
use std::path::{Path, PathBuf};

/// One picture of `size` in a folder of this test.
fn picture(name: &str, colour: &str, size: &str, more: &[&str]) -> PathBuf {
    let out = dir("media-files").join(name);
    let mut a = s(&["-f", "lavfi", "-i"]);
    a.push(format!("color={colour}:s={size}:r=1:d=1"));
    a.extend(s(&["-frames:v", "1"]));
    a.extend(s(more));
    a.push(out.to_string_lossy().into_owned());
    ffmpeg(&a);
    out
}

/// The files are what is tested here. Without a graphics card some drivers take the helper
/// down, which `robust.rs` is about.
fn software() -> OpenOptions {
    OpenOptions {
        sequence: None,
        hardware: false,
    }
}

fn kind(e: MediaError) -> (ErrorKind, String) {
    match e {
        MediaError::Helper { kind, message } => (kind, message),
        e => panic!("{e:?}"),
    }
}

#[test]
fn every_kind_of_picture_is_one_still() {
    if !have_ffmpeg() {
        return;
    }
    let mut c = client();
    for ext in ["png", "jpg", "jpeg", "tif", "tiff", "dpx", "exr", "bmp"] {
        let more: &[&str] = match ext {
            "exr" => &["-pix_fmt", "gbrpf32le"],
            _ => &[],
        };
        let file = picture(&format!("kind.{ext}"), "red", "64x48", more);
        let (h, info) = c.open(&file, software()).expect(ext);
        let v = info.video.expect(ext);
        assert_eq!((v.width, v.height, v.frames), (64, 48, 1), "{ext}");
        assert!(v.still && v.times.is_none(), "{ext}");
        c.video(h, 0, |d, _| assert_eq!(d.width, 64)).expect(ext);
        assert!(c.video(h, 1, |_, _| ()).is_err(), "{ext}");
    }
    assert_eq!(c.restarts(), 0);
}

/// Phones write a second picture behind the photo, for depth or a brighter screen.
#[test]
fn a_photo_with_a_picture_behind_it_is_the_photo() {
    if !have_ffmpeg() {
        return;
    }
    let mut c = client();
    // FFmpeg tells a small file and a large one by different means.
    for size in ["64x48", "3000x2000"] {
        let noise: &[&str] = &["-vf", "noise=alls=40:all_seed=1", "-q:v", "2"];
        let photo = picture(&format!("photo-{size}.jpg"), "red", size, noise);
        let small = picture("small.jpg", "blue", "32x24", &[]);
        let mut both = std::fs::read(&photo).expect("photo");
        both.extend(std::fs::read(small).expect("small"));
        let two = photo.with_file_name(format!("two-{size}.jpg"));
        std::fs::write(&two, both).expect("two");
        let (one, _) = c.open(&photo, software()).expect("one");
        let (h, info) = c.open(&two, software()).expect("two");
        println!("{size}: {}", info.container);
        let v = info.video.expect("a picture");
        assert_eq!(format!("{}x{}", v.width, v.height), size);
        assert_eq!((v.frames, v.still), (1, true), "{size}");
        let alone = c.video(one, 0, pack).expect("one");
        assert!(c.video(h, 0, pack).expect("two") == alone, "{size}");
    }
}

#[test]
fn what_is_not_there_is_said_and_the_rest_goes_on() {
    if !have_ffmpeg() {
        return;
    }
    let mut c = client();
    let missing = dir("media-files").join("missing.mp4");
    let e = c.open(&missing, software());
    let (k, message) = kind(e.expect_err("nothing there"));
    assert_eq!(k, ErrorKind::NotFound);
    assert!(message.contains("missing.mp4"), "{message}");
    let e = c.open(&dir("media-files"), software());
    assert_eq!(kind(e.expect_err("a folder")).0, ErrorKind::NotFound);

    let first = picture("gap_01.png", "red", "64x48", &[]);
    picture("gap_03.png", "blue", "64x48", &[]);
    let sequence = Some([1, 3]);
    let options = OpenOptions {
        sequence,
        hardware: false,
    };
    let (h, info) = c.open(&first, options).expect("a sequence");
    assert_eq!(info.video.expect("video").frames, 3);
    let (k, message) = kind(c.video(h, 1, |_, _| ()).expect_err("no second frame"));
    assert_eq!(k, ErrorKind::NotFound);
    assert!(message.contains("gap_02.png"), "{message}");
    let index = c.video(h, 2, |d, _| d.index).expect("the third");
    assert_eq!(index, 2);
    assert_eq!(c.restarts(), 0, "none of it is a crash");
}

/// The helper has the file and not its name.
#[cfg(unix)]
#[test]
fn a_file_that_is_deleted_goes_on_playing() {
    if !have_ffmpeg() {
        return;
    }
    let out = dir("media-files").join("deleted.mp4");
    let mut a = s(&["-f", "lavfi", "-i", "testsrc2=s=64x48:r=30:d=2"]);
    a.extend(s(&["-c:v", "libx264", "-pix_fmt", "yuv420p"]));
    a.push(out.to_string_lossy().into_owned());
    ffmpeg(&a);
    let mut c = client();
    let (h, _) = c.open(&out, software()).expect("open");
    std::fs::remove_file(&out).expect("delete");
    for n in [59, 0, 30] {
        assert_eq!(c.video(h, n, |d, _| d.index).expect("frame"), n);
    }
    assert_eq!(c.restarts(), 0);
}

/// A name that is not text is a name still.
#[cfg(target_os = "linux")]
#[test]
fn a_name_that_is_not_utf_8_opens() {
    use std::os::unix::ffi::OsStringExt;
    if !have_ffmpeg() {
        return;
    }
    let file = picture("bytes.png", "red", "64x48", &[]);
    let odd = std::ffi::OsString::from_vec(b"b\xffytes.png".to_vec());
    let odd = file.with_file_name(odd);
    std::fs::rename(&file, &odd).expect("rename");
    let mut c = client();
    assert!(c.open(&odd, software()).is_ok());
}

fn settings() -> EncodeSettings {
    EncodeSettings {
        video: Some(VideoEncode {
            codec: VideoCodec::ProRes422,
            width: 64,
            height: 48,
            rate: [25, 1],
            pixel_aspect: [1, 1],
            bit_rate: None,
            hardware: false,
        }),
        audio: None,
    }
}

#[test]
fn a_helper_reads_or_writes_but_not_both() {
    if !have_ffmpeg() {
        return;
    }
    let photo = picture("apart.png", "red", "64x48", &[]);
    let out = dir("media-files").join("apart.mov");
    let _ = std::fs::remove_file(&out);

    let mut reads = client();
    reads.open(&photo, software()).expect("reads");
    let e = reads.encode_start(&out, settings());
    assert_eq!(kind(e.expect_err("it writes")).0, ErrorKind::BadRequest);
    assert!(!Path::new(&out).exists());

    let mut cmd = HelperCommand::new(env!("CARGO_BIN_EXE_mish-media-helper"));
    cmd.args.push(WRITES.into());
    let mut writes = MediaClient::with_command(cmd);
    let e = writes.open(&photo, software());
    assert_eq!(kind(e.expect_err("it reads")).0, ErrorKind::BadRequest);
    let movie = writes.encode_start(&out, settings()).expect("writes");
    let grey = vec![0x8000; 64 * 48 * 4];
    for _ in 0..5 {
        writes.encode_video(&movie, 64, 48, &grey).expect("frame");
    }
    writes.encode_finish(movie).expect("finish");
    let (_, info) = reads.open(&out, software()).expect("the movie");
    assert_eq!(info.video.expect("video").frames, 5);
}
