// SPDX-License-Identifier: GPL-3.0-only
//! ADR 001 experiment: how to move a 4K `rgba16float` frame (66 MB) from a helper
//! process (the future `mish-media`) to the main process.
//!
//! A: the child writes the frame into a pipe, the parent reads it.
//! B: both map the same file; the child writes the frame in place and sends one byte.
//!
//! In both cases the child writes every byte and the parent reads every byte
//! (a checksum), because the real parent must upload the whole frame to the GPU.
//!
//! Run: `cargo run -p exp-shm --release`

use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::Instant;

const W: usize = 3840;
const H: usize = 2160;
const FRAME: usize = W * H * 8; // rgba16float
const FRAMES: usize = 60;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(String::as_str) {
        Some("child-pipe") => child_pipe(),
        Some("child-shm") => child_shm(&args[2]),
        _ => parent(),
    }
}

fn fill(buf: &mut [u8], frame: usize) {
    let v = (frame as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    for chunk in buf.chunks_exact_mut(8) {
        chunk.copy_from_slice(&v.to_le_bytes());
    }
}

fn checksum(buf: &[u8]) -> u64 {
    buf.chunks_exact(8).fold(0u64, |acc, c| {
        acc.wrapping_add(u64::from_le_bytes(c.try_into().unwrap_or([0; 8])))
    })
}

fn expected(frame: usize) -> u64 {
    let v = (frame as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    v.wrapping_mul((FRAME / 8) as u64)
}

fn child_pipe() {
    let mut buf = vec![0u8; FRAME];
    let mut out = std::io::stdout().lock();
    for f in 0..FRAMES {
        fill(&mut buf, f);
        out.write_all(&buf).expect("pipe write");
    }
    out.flush().expect("flush");
}

fn child_shm(path: &str) {
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(path)
        .expect("open shm file");
    // SAFETY: the parent created the file at this size and does not truncate it while we run.
    // Concurrent access is ordered by the one-byte handshake over the pipes.
    #[allow(unsafe_code)]
    let mut map = unsafe { memmap2::MmapMut::map_mut(&file) }.expect("map");
    let mut out = std::io::stdout().lock();
    let mut inp = std::io::stdin().lock();
    let mut ack = [0u8; 1];
    for f in 0..FRAMES {
        let slot = f % 2;
        fill(&mut map[slot * FRAME..(slot + 1) * FRAME], f);
        out.write_all(&[slot as u8]).expect("signal");
        out.flush().expect("flush");
        // Wait until the parent has consumed the slot before reusing it two frames later.
        if f >= 1 {
            inp.read_exact(&mut ack).expect("ack");
        }
    }
}

fn report(name: &str, secs: f64) {
    let fps = FRAMES as f64 / secs;
    let gbs = (FRAMES * FRAME) as f64 / secs / 1e9;
    println!(
        "{name:<28} {fps:>7.1} frames/s  {gbs:>6.2} GB/s  ({:.2} ms/frame)",
        1000.0 * secs / FRAMES as f64
    );
}

fn parent() {
    let exe = std::env::current_exe().expect("exe");
    println!(
        "frame: {W}x{H} rgba16float = {:.1} MB, {FRAMES} frames",
        FRAME as f64 / 1e6
    );

    // In-process baseline: write + checksum with no IPC at all.
    let mut buf = vec![0u8; FRAME];
    let t = Instant::now();
    for f in 0..FRAMES {
        fill(&mut buf, f);
        assert_eq!(checksum(&buf), expected(f));
    }
    report("baseline (no IPC)", t.elapsed().as_secs_f64());

    // A: pipe
    let t = Instant::now();
    let mut child = Command::new(&exe)
        .arg("child-pipe")
        .stdout(Stdio::piped())
        .spawn()
        .expect("spawn");
    let mut out = child.stdout.take().expect("stdout");
    for f in 0..FRAMES {
        out.read_exact(&mut buf).expect("read frame");
        assert_eq!(checksum(&buf), expected(f), "pipe frame {f} corrupted");
    }
    child.wait().expect("wait");
    report("A: pipe", t.elapsed().as_secs_f64());

    // B: shared memory-mapped file, double buffered
    let dir = std::env::temp_dir();
    let path = dir.join(format!("mish-shm-{}", std::process::id()));
    let file = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)
        .expect("create");
    file.set_len((2 * FRAME) as u64).expect("size");
    // SAFETY: we own the file, it is not truncated while mapped, and slot access is
    // ordered by the handshake (child writes slot, signals; we read, then ack).
    #[allow(unsafe_code)]
    let map = unsafe { memmap2::Mmap::map(&file) }.expect("map");
    let t = Instant::now();
    let mut child = Command::new(&exe)
        .args(["child-shm", path.to_str().expect("utf8 temp path")])
        .stdout(Stdio::piped())
        .stdin(Stdio::piped())
        .spawn()
        .expect("spawn");
    let mut sig = child.stdout.take().expect("stdout");
    let mut ack = child.stdin.take().expect("stdin");
    let mut b = [0u8; 1];
    let mut handshake_ns = 0u128;
    for f in 0..FRAMES {
        let h = Instant::now();
        sig.read_exact(&mut b).expect("signal");
        handshake_ns += h.elapsed().as_nanos();
        let slot = b[0] as usize;
        assert_eq!(
            checksum(&map[slot * FRAME..(slot + 1) * FRAME]),
            expected(f),
            "shm frame {f} corrupted"
        );
        if f + 1 < FRAMES {
            let _ = ack.write_all(&[1]);
            let _ = ack.flush();
        }
    }
    drop(ack);
    child.wait().expect("wait");
    report("B: shared mmap + 1-byte sync", t.elapsed().as_secs_f64());
    println!(
        "   (parent time spent waiting for the child: {:.2} ms/frame)",
        handshake_ns as f64 / 1e6 / FRAMES as f64
    );
    drop(map);
    let _ = std::fs::remove_file(&path);
}
