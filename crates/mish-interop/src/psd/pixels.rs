// SPDX-License-Identifier: GPL-3.0-only
//! The pixels of channels, and pictures made of them.

use super::bytes::Bytes;
use super::file::Header;
use flate2::read::ZlibDecoder;
use std::io::{Cursor, Read};

/// A picture with more pixels than this is not read: its channels would not fit into memory.
pub(super) const MAX_PIXELS: usize = 1 << 27;

/// Samples from 0 to 65535, whatever the file has.
pub(super) type Plane = Vec<u16>;

/// How samples become numbers from 0 to 65535.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum As {
    Is,
    /// Files of 32 bits keep colours as light. Here they are as on a screen.
    Color,
}

/// The rows of some channels of `w` by `h` samples of `depth` bits, one channel after the
/// other, as bytes. What is missing at the end is zero. None if there cannot be that many.
fn rows(data: &[u8], [w, h]: [usize; 2], channels: usize, head: &Header) -> Option<Vec<u8>> {
    let depth = head.depth;
    let row = w.checked_mul(depth)?.div_ceil(8);
    let all = h.checked_mul(channels)?;
    let size = row.checked_mul(all)?;
    let mut b = Bytes(data);
    let how = b.u16()?;
    // No coding makes more of a byte than this, so a small file cannot ask for much memory.
    let most = match how {
        0 => 1,
        1 => 128,
        2 | 3 => 1100,
        _ => return None,
    };
    if size > MAX_PIXELS * 8 || size / most > data.len() {
        return None;
    }
    let mut out = vec![0; size];
    match how {
        0 => {
            let there = b.upto(size);
            out[..there.len()].copy_from_slice(there);
        }
        1 => {
            let lengths: Vec<usize> = (0..all)
                .map(|_| match head.wide {
                    true => b.u32().map(|n| n as usize),
                    false => b.u16().map(usize::from),
                })
                .collect::<Option<_>>()?;
            for (to, n) in out.chunks_exact_mut(row).zip(lengths) {
                unpack(b.upto(n), to);
            }
        }
        _ => {
            let mut from = ZlibDecoder::new(b.0);
            let mut at = 0;
            // A broken end leaves what came before.
            while let Ok(n @ 1..) = from.read(&mut out[at..]) {
                at += n;
            }
            if how == 3 {
                let mut spare = vec![0; row];
                for r in out.chunks_exact_mut(row) {
                    summed(r, depth, &mut spare);
                }
            }
        }
    }
    Some(out)
}

/// A row of PackBits.
fn unpack(data: &[u8], to: &mut [u8]) {
    let mut b = Bytes(data);
    let mut at = 0;
    while at < to.len() {
        let Some(n) = b.u8() else { break };
        let left = to.len() - at;
        match n {
            0..=127 => {
                let some = b.upto((usize::from(n) + 1).min(left));
                to[at..at + some.len()].copy_from_slice(some);
                at += some.len();
                if some.is_empty() {
                    break;
                }
            }
            128 => {}
            129.. => {
                let Some(v) = b.u8() else { break };
                let n = (257 - usize::from(n)).min(left);
                to[at..at + n].fill(v);
                at += n;
            }
        }
    }
}

/// A row of differences becomes the samples.
fn summed(row: &mut [u8], depth: usize, spare: &mut [u8]) {
    match depth {
        16 => {
            let mut last = 0u16;
            for s in row.chunks_exact_mut(2) {
                last = last.wrapping_add(u16::from_be_bytes([s[0], s[1]]));
                s.copy_from_slice(&last.to_be_bytes());
            }
        }
        _ => {
            let mut last = 0u8;
            for s in row.iter_mut() {
                last = last.wrapping_add(*s);
                *s = last;
            }
            if depth == 32 {
                // All first bytes of the numbers, then all second ones, and so on.
                spare.copy_from_slice(row);
                let n = row.len() / 4;
                for (i, s) in row.chunks_exact_mut(4).enumerate() {
                    for (k, b) in s.iter_mut().enumerate() {
                        *b = spare[i + k * n];
                    }
                }
            }
        }
    }
}

fn samples(raw: &[u8], [w, _]: [usize; 2], depth: usize, how: As) -> Plane {
    match depth {
        1 => raw
            .chunks_exact(w.div_ceil(8).max(1))
            // A bit that is set is black.
            .flat_map(|r| (0..w).map(|x| (r[x / 8] >> (7 - x % 8)) & 1))
            .map(|bit| if bit == 1 { 0 } else { u16::MAX })
            .collect(),
        8 => raw.iter().map(|v| u16::from(*v) * 257).collect(),
        16 => raw
            .chunks_exact(2)
            .map(|b| u16::from_be_bytes([b[0], b[1]]))
            .collect(),
        _ => raw
            .chunks_exact(4)
            .map(|b| {
                let v = f32::from_be_bytes([b[0], b[1], b[2], b[3]]).clamp(0.0, 1.0);
                let v = match how {
                    As::Is => v,
                    As::Color if v <= 0.003_130_8 => 12.92 * v,
                    As::Color => 1.055 * v.powf(1.0 / 2.4) - 0.055,
                };
                // Something that is no number becomes zero.
                (v * 65535.0).round() as u16
            })
            .collect(),
    }
}

/// One channel of a layer.
pub(super) fn channel(data: &[u8], size: [usize; 2], head: &Header, how: As) -> Option<Plane> {
    if size[0].checked_mul(size[1])? > MAX_PIXELS {
        return None;
    }
    let raw = rows(data, size, 1, head)?;
    Some(samples(&raw, size, head.depth, how))
}

/// The first `wanted` channels of the whole picture.
pub(super) fn merged(data: &[u8], head: &Header, wanted: usize) -> Option<Vec<Plane>> {
    let [w, h] = head.size;
    if w.checked_mul(h)? > MAX_PIXELS || w == 0 || h == 0 {
        return None;
    }
    // Raw rows and packed ones of the channels that are not wanted need not be there.
    let raw = rows(data, head.size, head.channels, head)?;
    let one = raw.len() / head.channels;
    let colors = head.mode.colors();
    let each = raw.chunks_exact(one).take(wanted).enumerate();
    Some(
        each.map(|(i, c)| {
            let how = if i < colors { As::Color } else { As::Is };
            samples(c, head.size, head.depth, how)
        })
        .collect(),
    )
}

/// A PNG file of colours, three for each pixel, and how opaque the pixels are.
pub(super) fn png(
    rgb: &[u16],
    alpha: Option<&[u16]>,
    [w, h]: [usize; 2],
    deep: bool,
) -> Option<Vec<u8>> {
    let one = [u16::MAX];
    let all = match alpha {
        Some(a) => a,
        None => &one,
    };
    let pixels = rgb.chunks_exact(3).zip(all.iter().cycle());
    let mixed = pixels.flat_map(|(c, a)| [c[0], c[1], c[2], *a]);
    let [w, h] = [u32::try_from(w).ok()?, u32::try_from(h).ok()?];
    let mut out = Cursor::new(Vec::new());
    let png = image::ImageFormat::Png;
    if deep {
        let all: Vec<u16> = mixed.collect();
        let p = image::ImageBuffer::<image::Rgba<u16>, _>::from_raw(w, h, all)?;
        p.write_to(&mut out, png).ok()?;
    } else {
        let all: Vec<u8> = mixed.map(|v| ((u32::from(v) + 128) / 257) as u8).collect();
        let p = image::ImageBuffer::<image::Rgba<u8>, _>::from_raw(w, h, all)?;
        p.write_to(&mut out, png).ok()?;
    }
    Some(out.into_inner())
}

/// Softer than this, the weights of every pixel around take too long. Four means in a row look
/// the same there.
const BOXES: f64 = 24.0;

fn boxes(from: &[f32], to: &mut [f32], sigma: f64) {
    // Each has a quarter of the variance: that of a mean of n pixels is (n² - 1) / 12.
    let half = (((3.0 * sigma * sigma + 1.0).sqrt() - 1.0) / 2.0).round() as isize;
    let last = from.len() as isize - 1;
    let mut own = from.to_vec();
    for _ in 0..4 {
        let at = |i: isize| f64::from(own[i.clamp(0, last) as usize]);
        let mut sum: f64 = (-half..=half).map(at).sum();
        for (x, to) in to.iter_mut().enumerate() {
            *to = (sum / (2 * half + 1) as f64) as f32;
            let x = x as isize;
            sum += at(x + half + 1) - at(x - half);
        }
        own.copy_from_slice(to);
    }
}

/// Made soft by this many pixels.
pub(super) fn soften(p: &mut Plane, [w, h]: [usize; 2], sigma: f64) {
    if sigma < 0.05 || w == 0 || h == 0 {
        return;
    }
    let far = (sigma * 3.0).ceil() as usize;
    let weight = |i: usize| (-0.5 * (i as f64 / sigma).powi(2)).exp() as f32;
    let weights: Vec<f32> = (0..=far).map(weight).collect();
    let sum = weights[0] + 2.0 * weights[1..].iter().sum::<f32>();
    let line = |from: &[f32], to: &mut [f32]| {
        if sigma > BOXES {
            return boxes(from, to, sigma);
        }
        for (x, to) in to.iter_mut().enumerate() {
            let at = |i: isize| from[(x as isize + i).clamp(0, from.len() as isize - 1) as usize];
            let side = (1..=far).map(|i| weights[i] * (at(i as isize) + at(-(i as isize))));
            *to = (weights[0] * at(0) + side.sum::<f32>()) / sum;
        }
    };
    let mut all: Vec<f32> = p.iter().map(|v| f32::from(*v)).collect();
    let mut row = vec![0.0; w];
    for r in all.chunks_exact_mut(w) {
        line(r, &mut row);
        r.copy_from_slice(&row);
    }
    let (mut from, mut to) = (vec![0.0; h], vec![0.0; h]);
    for x in 0..w {
        for y in 0..h {
            from[y] = all[y * w + x];
        }
        line(&from, &mut to);
        for y in 0..h {
            all[y * w + x] = to[y];
        }
    }
    for (to, v) in p.iter_mut().zip(all) {
        *to = v.round() as u16;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An edge as the formula has it, also where it is made in the quick way.
    #[test]
    fn an_edge_is_as_soft_as_it_is_told() {
        for sigma in [3.0, 23.9, 24.1, 60.0] {
            let size = [401, 3];
            let mut p: Plane = (0..401 * 3)
                .map(|i| if i % 401 < 200 { 0 } else { u16::MAX })
                .collect();
            soften(&mut p, size, sigma);
            // At so many deviations from the edge, which lies between two pixels.
            for (away, want) in [(0.0, 0.5), (1.0, 0.8413), (-2.0, 0.0228)] {
                let x = 199.5 + away * sigma;
                let [a, b] = [x.floor(), x.ceil()].map(|x| f64::from(p[401 + x as usize]));
                let part = x - x.floor();
                let got = (a + (b - a) * part) / f64::from(u16::MAX);
                assert!((got - want).abs() < 0.012, "{sigma} {away}: {got}");
            }
        }
    }
}
