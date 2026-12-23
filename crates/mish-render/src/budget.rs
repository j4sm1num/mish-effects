// SPDX-License-Identifier: GPL-3.0-only
//! What a cache keeps when it is full. Every picture has a size and the work it takes to
//! draw it again; the one whose bytes save the least work goes first, and among equals
//! the one not used for longest. What was dear once and is not used any more goes too: the
//! worth of new and used pictures rises with every picture dropped.

use std::collections::{BTreeSet, HashMap};

#[derive(Clone, Copy, Debug)]
struct Item {
    bytes: u64,
    /// Work per byte.
    worth: f64,
    rank: Rank,
}

/// Smaller goes first: worth (as ordered bits), then when it was used.
type Rank = (u64, u64);

/// The accounts of a cache; the pictures themselves are kept by the caller.
#[derive(Debug, Default)]
pub struct Budget {
    limit: u64,
    bytes: u64,
    items: HashMap<u64, Item>,
    order: BTreeSet<(Rank, u64)>,
    /// The worth of the last picture dropped.
    floor: f64,
    clock: u64,
}

impl Budget {
    pub fn new(limit: u64) -> Budget {
        Budget {
            limit,
            ..Budget::default()
        }
    }

    pub fn limit(&self) -> u64 {
        self.limit
    }

    /// Bytes taken; never more than the limit.
    pub fn bytes(&self) -> u64 {
        self.bytes
    }

    pub fn contains(&self, key: u64) -> bool {
        self.items.contains_key(&key)
    }

    pub fn keys(&self) -> impl Iterator<Item = u64> + '_ {
        self.items.keys().copied()
    }

    fn rank(&mut self, worth: f64) -> Rank {
        self.clock += 1;
        // Not negative, so the bits are in the order of the numbers.
        ((self.floor + worth).max(0.0).to_bits(), self.clock)
    }

    /// Count a picture in. What has to go for it is given back; `None` if it can never
    /// fit, and then nothing changes.
    pub fn insert(&mut self, key: u64, bytes: u64, work: f64) -> Option<Vec<u64>> {
        if bytes > self.limit {
            return None;
        }
        self.remove(key);
        let worth = if work.is_finite() {
            work.max(0.0) / bytes.max(1) as f64
        } else {
            0.0
        };
        // Room first: the new one is what is needed now.
        let gone = self.shrink(self.limit - bytes);
        let rank = self.rank(worth);
        self.items.insert(key, Item { bytes, worth, rank });
        self.order.insert((rank, key));
        self.bytes += bytes;
        Some(gone)
    }

    /// The picture was used.
    pub fn touch(&mut self, key: u64) {
        let Some(old) = self.items.get(&key).copied() else {
            return;
        };
        let rank = self.rank(old.worth);
        self.order.remove(&(old.rank, key));
        self.order.insert((rank, key));
        self.items.insert(key, Item { rank, ..old });
    }

    pub fn remove(&mut self, key: u64) -> bool {
        let Some(old) = self.items.remove(&key) else {
            return false;
        };
        self.order.remove(&(old.rank, key));
        self.bytes -= old.bytes;
        true
    }

    /// Change the limit; what no longer fits is given back.
    pub fn set_limit(&mut self, limit: u64) -> Vec<u64> {
        self.limit = limit;
        self.shrink(limit)
    }

    fn shrink(&mut self, to: u64) -> Vec<u64> {
        let mut gone = Vec::new();
        while self.bytes > to {
            let Some(&((worth, _), key)) = self.order.first() else {
                break;
            };
            self.floor = f64::from_bits(worth);
            self.remove(key);
            gone.push(key);
        }
        gone
    }

    pub fn clear(&mut self) {
        *self = Budget::new(self.limit);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn cheap_pictures_go_before_dear_ones() {
        let mut b = Budget::new(30);
        assert_eq!(b.insert(1, 10, 500.0), Some(vec![]));
        assert_eq!(b.insert(2, 10, 10.0), Some(vec![]));
        assert_eq!(b.insert(3, 10, 500.0), Some(vec![]));
        // The second is newer than the first, but quick to draw again.
        assert_eq!(b.insert(4, 10, 500.0), Some(vec![2]));
        assert_eq!(b.bytes(), 30);
    }

    #[test]
    fn a_dear_picture_nobody_uses_goes_in_the_end() {
        let mut b = Budget::new(20);
        b.insert(1, 10, 100.0);
        let gone = (2..100).find(|k| b.insert(*k, 10, 10.0).is_some_and(|g| g.contains(&1)));
        assert!(gone.is_some_and(|k| (5..20).contains(&k)), "{gone:?}");
    }

    #[test]
    fn equals_go_in_the_order_they_were_used() {
        let mut b = Budget::new(30);
        for k in 1..=3 {
            b.insert(k, 10, 7.0);
        }
        b.touch(1);
        assert_eq!(b.insert(4, 10, 7.0), Some(vec![2]));
        assert_eq!(b.set_limit(10), vec![3, 1]);
        assert_eq!(b.insert(5, 11, 7.0), None);
        assert!(b.contains(4));
    }

    proptest! {
        /// Whatever happens, the limit holds and the accounts agree with what is kept.
        #[test]
        fn the_limit_always_holds(
            steps in proptest::collection::vec((0u8..5, 0u64..40, 0u64..120, 0.0f64..1e6), 1..400)
        ) {
            let mut b = Budget::new(300);
            let mut kept: HashMap<u64, u64> = HashMap::new();
            for (what, key, bytes, work) in steps {
                match what {
                    0 | 1 => if let Some(gone) = b.insert(key, bytes, work) {
                        kept.remove(&key);
                        for g in gone {
                            prop_assert!(kept.remove(&g).is_some());
                        }
                        kept.insert(key, bytes);
                    },
                    2 => b.touch(key),
                    3 => prop_assert_eq!(b.remove(key), kept.remove(&key).is_some()),
                    _ => for g in b.set_limit(100 + bytes * 3) {
                        prop_assert!(kept.remove(&g).is_some());
                    },
                }
                prop_assert!(b.bytes() <= b.limit());
                prop_assert_eq!(b.bytes(), kept.values().sum::<u64>());
                prop_assert_eq!(b.items.len(), kept.len());
                prop_assert_eq!(b.order.len(), kept.len());
            }
        }
    }
}
