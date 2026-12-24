// SPDX-License-Identifier: GPL-3.0-only
//! Damaged input for everything that reads files or messages. The tests that use this are
//! `fuzz.rs` in several crates (`#[path]`), so a short run is part of `cargo test`.
//!
//! A round starts from good examples, damages them, and goes on from what was still
//! accepted. It is made from its number alone, so a failure can be had again:
//!
//! ```text
//! MISH_FUZZ_MINUTES=60 cargo test -p mish-project --test fuzz -- --nocapture projects
//! MISH_FUZZ_ROUND=123  cargo test -p mish-project --test fuzz -- --nocapture projects
//! ```
//!
//! The input that made a test fail is kept in `target/tmp`. If the whole program ended (no
//! stack left), the number of the round is there, and an input that never ends is kept too; with `MISH_FUZZ_ROUND` every input is
//! written before it is tried.
#![allow(dead_code)]

use mish_core::testgen::Rng;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{RecvTimeoutError, Sender, channel};
use std::time::{Duration, Instant};

/// Inputs of one round.
pub const STEPS: usize = 400;
/// Accepted inputs a round goes on from.
const POOL: usize = 48;
const MAX_INPUT: usize = 1 << 20;
/// One input that takes longer hangs the program, as far as its user can tell. Generous, as
/// the machines of the CI are slow and tests run side by side.
const TOO_LONG: Duration = Duration::from_secs(60);

fn number(name: &str) -> Option<u64> {
    std::env::var(name).ok()?.parse().ok()
}

/// Tells which input it was when a check panics.
struct Trying<'a> {
    dir: &'a Path,
    name: &'a str,
    round: u64,
    step: usize,
    input: &'a [u8],
}

impl Drop for Trying<'_> {
    fn drop(&mut self) {
        if std::thread::panicking() {
            let (name, round, step) = (self.name, self.round, self.step);
            let file = self.dir.join(format!("fuzz-{name}-{round}-{step}"));
            let _ = std::fs::write(&file, self.input);
            eprintln!("{name}: round {round}, step {step}: {}", file.display());
        }
    }
}

/// Ends the program when an input takes for ever, and keeps it.
fn watch(name: &str, dir: &Path) -> Sender<Option<Vec<u8>>> {
    let (tx, rx) = channel::<Option<Vec<u8>>>();
    let file = dir.join(format!("fuzz-{name}-hangs"));
    let name = name.to_owned();
    std::thread::spawn(move || {
        while let Ok(input) = rx.recv() {
            let Some(input) = input else { continue };
            if rx.recv_timeout(2 * TOO_LONG) == Err(RecvTimeoutError::Timeout) {
                let _ = std::fs::write(&file, input);
                eprintln!("{name}: does not end: {}", file.display());
                std::process::abort();
            }
        }
    });
    tx
}

/// Try damaged input. `check` says whether it was accepted, and panics if something is wrong.
/// `rounds`: how many are part of the usual tests, and of how many inputs.
pub fn run(
    name: &str,
    (rounds, steps): (u64, usize),
    good: impl Fn(&mut Rng) -> Vec<Vec<u8>>,
    mut check: impl FnMut(&[u8], &mut Rng) -> bool,
) {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let only = number("MISH_FUZZ_ROUND");
    let minutes = number("MISH_FUZZ_MINUTES");
    let started = Instant::now();
    let watched = watch(name, &dir);
    let (mut tried, mut accepted, mut slowest) = (0u64, 0u64, Duration::ZERO);
    let mut round = only.unwrap_or(0);
    loop {
        let _ = std::fs::write(dir.join(format!("fuzz-{name}-round")), round.to_string());
        let mut rng = Rng::new(round.wrapping_mul(0x5851_F42D_4C95_7F2D));
        let mut pool = good(&mut rng);
        for (step, input) in pool.iter().enumerate() {
            let _trying = Trying {
                dir: &dir,
                name,
                round,
                step,
                input,
            };
            assert!(check(input, &mut rng), "a good example is refused");
        }
        for step in 0..steps {
            let mut input = pool[rng.below(pool.len())].clone();
            for _ in 0..=rng.below(3) {
                let other = &pool[rng.below(pool.len())];
                input = damage(&input, other, &mut rng);
            }
            input.truncate(MAX_INPUT);
            if only.is_some() {
                let _ = std::fs::write(dir.join(format!("fuzz-{name}-last")), &input);
            }
            let trying = Trying {
                dir: &dir,
                name,
                round,
                step,
                input: &input,
            };
            let _ = watched.send(Some(input.clone()));
            let begun = Instant::now();
            let fine = check(&input, &mut rng);
            let took = begun.elapsed();
            let _ = watched.send(None);
            assert!(took < TOO_LONG, "took {took:?}");
            drop(trying);
            if took > slowest {
                slowest = took;
                if took > Duration::from_secs(2) {
                    let _ = std::fs::write(dir.join(format!("fuzz-{name}-slow")), &input);
                }
            }
            tried += 1;
            if fine {
                accepted += 1;
                if pool.len() < POOL {
                    pool.push(input);
                } else {
                    let at = rng.below(POOL);
                    pool[at] = input;
                }
            }
        }
        round += 1;
        let done = match (only, minutes) {
            (Some(_), _) => true,
            (None, Some(m)) => started.elapsed() >= Duration::from_secs(60 * m),
            (None, None) => round >= rounds,
        };
        if done {
            break;
        }
    }
    println!(
        "{name}: {round} rounds, {tried} inputs, {accepted} accepted, slowest {slowest:?}, {:.1} min",
        started.elapsed().as_secs_f64() / 60.0
    );
}

/// Numbers at the edges of what the types hold.
const NUMBERS: [&str; 26] = [
    "0",
    "-0.0",
    "1",
    "-1",
    "2",
    "7",
    "255",
    "256",
    "65535",
    "65536",
    "2147483647",
    "-2147483648",
    "4294967295",
    "4294967296",
    "1152921504606846976",
    "-1152921504606846976",
    "9223372036854775807",
    "-9223372036854775808",
    "18446744073709551615",
    "1e-320",
    "1e18",
    "1e38",
    "1e39",
    "-1e300",
    "1.7976931348623157e308",
    "1e999",
];

const VALUES: [&str; 9] = [
    "null",
    "true",
    "false",
    "[]",
    "{}",
    "\"\"",
    "\"\\u0000\"",
    "[0,0]",
    "\"\\ud83d\\ude00\"",
];

/// Where the JSON values of `b` are, whatever else is in it.
fn values(b: &[u8]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    let mut open = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let from = i;
        i += 1;
        match b[from] {
            b'{' | b'[' => open.push(from),
            b'}' | b']' => out.extend(open.pop().map(|o| (o, i))),
            b'"' => {
                while i < b.len() && b[i] != b'"' {
                    i += if b[i] == b'\\' { 2 } else { 1 };
                }
                i = (i + 1).min(b.len());
                out.push((from, i));
            }
            c if c.is_ascii_alphanumeric() || c == b'-' => {
                while i < b.len() && (b[i].is_ascii_alphanumeric() || b"+-.".contains(&b[i])) {
                    i += 1;
                }
                out.push((from, i));
            }
            _ => {}
        }
    }
    out
}

fn put(b: &[u8], (from, to): (usize, usize), new: &[u8]) -> Vec<u8> {
    [&b[..from], new, &b[to..]].concat()
}

/// `b` with one thing wrong: in its bytes, its values, its order or its size. Parts of
/// `other` may come in.
pub fn damage(b: &[u8], other: &[u8], rng: &mut Rng) -> Vec<u8> {
    if b.is_empty() {
        return other.to_vec();
    }
    // Damaged bytes are mostly refused by the JSON reader; damaged values get further.
    if rng.chance(15) {
        let at = rng.below(b.len());
        let to = (at + 1 + rng.below(16)).min(b.len());
        return match rng.below(5) {
            0 => {
                let mut b = b.to_vec();
                b[at] ^= 1 << rng.below(8);
                b
            }
            1 => put(b, (at, to), b""),
            2 => put(b, (at, at), &b[at..to]),
            3 => b[..at].to_vec(),
            _ => put(b, (at, to), &rng.next_u64().to_le_bytes()),
        };
    }
    let all = values(b);
    if all.is_empty() {
        return b.to_vec();
    }
    let one = all[rng.below(all.len())];
    let text = |s: (usize, usize)| &b[s.0..s.1];
    match rng.below(12) {
        0..=2 => {
            let is_number = |s: &&(usize, usize)| b[s.0].is_ascii_digit() || b[s.0] == b'-';
            let numbers: Vec<_> = all.iter().filter(is_number).collect();
            let place = numbers.get(rng.below(numbers.len())).map_or(one, |n| **n);
            let new = match rng.below(NUMBERS.len() + 10) {
                n if n < NUMBERS.len() => NUMBERS[n].to_owned(),
                n if n % 2 == 0 => rng.below(1000).to_string(),
                _ => rng.num().to_string(),
            };
            put(b, place, new.as_bytes())
        }
        3 => put(b, one, VALUES[rng.below(VALUES.len())].as_bytes()),
        // Another value of the same sort, from here: ids, names, kinds and times trade places.
        4..=6 => {
            let same: Vec<_> = all.iter().filter(|s| b[s.0] == b[one.0]).collect();
            put(b, one, text(*same[rng.below(same.len())]))
        }
        7 => {
            let theirs = values(other);
            match theirs.get(rng.below(theirs.len())) {
                Some(s) => put(b, one, &other[s.0..s.1]),
                None => b.to_vec(),
            }
        }
        // An element of a list many times over.
        8 => {
            let most = if rng.chance(30) { 5000 } else { 4 };
            let times = 1 + rng.below(most);
            // Fields repeated are refused: rather one that a list starts with.
            let starts = |s: &&(usize, usize)| b[..s.0].trim_ascii_end().ends_with(b"[");
            let starts: Vec<_> = all.iter().filter(starts).collect();
            let one = match starts.get(rng.below(starts.len())) {
                Some(s) if rng.chance(80) => **s,
                _ => one,
            };
            let mut new = text(one).to_vec();
            for _ in 0..times.min(MAX_INPUT / new.len().max(1)) {
                new.push(b',');
                new.extend_from_slice(text(one));
            }
            put(b, one, &new)
        }
        // An element or a field gone.
        9 => {
            let to = one.1 + usize::from(b.get(one.1) == Some(&b','));
            put(b, (one.0, to), b"")
        }
        // Values inside each other.
        10 => {
            let most = if rng.chance(20) { 20_000 } else { 200 };
            let deep = 1 + rng.below(most);
            let (open, close): (&[u8], &[u8]) = if rng.chance(50) {
                (b"[", b"]")
            } else {
                (b"{\"group\":", b"}")
            };
            put(
                b,
                one,
                &[&open.repeat(deep), text(one), &close.repeat(deep)].concat(),
            )
        }
        // Whole lines, as a journal has them.
        _ => {
            let mut lines: Vec<&[u8]> = b.split_inclusive(|c| *c == b'\n').collect();
            let (i, j) = (rng.below(lines.len()), rng.below(lines.len()));
            match rng.below(3) {
                0 => lines.swap(i, j),
                1 => lines.insert(i, lines[j]),
                _ => drop(lines.remove(i)),
            }
            lines.concat()
        }
    }
}
