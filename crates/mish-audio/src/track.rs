// SPDX-License-Identifier: GPL-3.0-only
//! What is played one after another: a composition from some sample on, going back to the
//! start of its range every time it comes to the end.
//!
//! The device only counts the samples it has played. They never go back, so a loop has no
//! gap in it, and [`Track`] knows which sample of the composition each of them was.

use std::collections::VecDeque;
use std::sync::Mutex;

/// Samples `[from, to)` of the composition to go round in.
pub type Turn = [i64; 2];

#[derive(Clone, Copy, Debug)]
struct Piece {
    /// The first played sample of the piece, counted from the start of playback.
    played: i64,
    /// The sample of the composition it is.
    comp: i64,
}

#[derive(Debug)]
pub struct Track {
    /// Pieces still to be heard, and the one being heard.
    pieces: Mutex<VecDeque<Piece>>,
    /// Played samples a piece is remembered for after its end.
    keep: i64,
}

impl Track {
    /// A track that starts with composition sample `from`. At least the last `keep` samples
    /// written can be asked about.
    pub fn new(from: i64, keep: i64) -> Track {
        let first = Piece {
            played: 0,
            comp: from,
        };
        Track {
            pieces: Mutex::new(VecDeque::from([first])),
            keep,
        }
    }

    /// Fill `out` (interleaved stereo), whose first sample is played sample `played`, going
    /// round in `turn` if there is one. `mix` fills a part from a composition sample on.
    pub fn fill(
        &self,
        played: i64,
        turn: Option<Turn>,
        out: &mut [f32],
        mut mix: impl FnMut(i64, &mut [f32]),
    ) {
        let n = out.len() / 2;
        let mut done = 0;
        while done < n {
            let at = played + done as i64;
            let mut pos = self.comp_at(at as f64) as i64;
            let mut len = n - done;
            if let Some([from, to]) = turn.filter(|[from, to]| from < to) {
                if pos >= to {
                    pos = from;
                    self.jump(at, from);
                }
                len = len.min(usize::try_from(to - pos).unwrap_or(len));
            }
            mix(pos, &mut out[2 * done..2 * (done + len)]);
            done += len;
        }
    }

    fn jump(&self, played: i64, comp: i64) {
        let Ok(mut p) = self.pieces.lock() else {
            return;
        };
        p.push_back(Piece { played, comp });
        while p
            .get(1)
            .is_some_and(|next| next.played < played - self.keep)
        {
            p.pop_front();
        }
    }

    /// The composition sample that played sample `s` is, in fractions of one.
    pub fn comp_at(&self, s: f64) -> f64 {
        let s = s.max(0.0);
        let Ok(p) = self.pieces.lock() else {
            return s;
        };
        let piece = p.iter().rev().find(|p| p.played as f64 <= s);
        let piece = piece.or(p.front());
        piece.map_or(s, |p| p.comp as f64 + s - p.played as f64)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The composition samples played, in blocks of `block`.
    fn play(t: &Track, blocks: &[Option<Turn>], block: usize) -> Vec<i64> {
        let mut all = Vec::new();
        for (i, turn) in blocks.iter().enumerate() {
            let mut out = vec![0.0; 2 * block];
            t.fill((i * block) as i64, *turn, &mut out, |from, part| {
                for (k, s) in part.chunks_exact_mut(2).enumerate() {
                    s.fill((from + k as i64) as f32);
                }
            });
            all.extend(out.chunks_exact(2).map(|s| s[0] as i64));
        }
        all
    }

    #[test]
    fn a_loop_goes_from_its_last_sample_to_its_first() {
        let t = Track::new(103, 1000);
        let got = play(&t, &[Some([100, 107]); 5], 5);
        let want: Vec<i64> = (0..25).map(|i| 100 + (3 + i) % 7).collect();
        assert_eq!(got, want);
        // And what is heard is known for each of them.
        for (i, w) in want.iter().enumerate() {
            assert_eq!(t.comp_at(i as f64 + 0.25), *w as f64 + 0.25);
        }
        assert_eq!(t.comp_at(-3.0), 103.0, "not before the start");
    }

    #[test]
    fn a_loop_can_be_turned_on_and_off_while_it_plays() {
        let t = Track::new(0, 1000);
        let turn = Some([0, 6]);
        let got = play(&t, &[turn, turn, None, None, turn], 4);
        let want = [0, 1, 2, 3, 4, 5, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0, 1, 2, 3];
        assert_eq!(got, want);
    }

    #[test]
    fn a_long_night_of_a_short_loop_takes_no_memory() {
        let t = Track::new(0, 100);
        for i in 0..10_000 {
            t.fill(i * 10, Some([0, 7]), &mut [0.0; 20], |_, _| {});
        }
        assert!(t.pieces.lock().expect("lock").len() < 40);
        assert_eq!(t.comp_at(99_950.0), (99_950 % 7) as f64);
        // A range with nothing in it is none.
        t.fill(100_000, Some([5, 5]), &mut [0.0; 20], |_, _| {});
    }
}
