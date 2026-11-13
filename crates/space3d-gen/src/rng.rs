//! The explicit, portable random source of every generator.
//!
//! A [`GenRng`] is a PCG-64 stream seeded from a `u64`. Generators never touch thread RNGs or
//! hash-map iteration order, and they should draw from **named sub-streams** ([`GenRng::fork`]):
//! a sub-stream depends only on the seed and its label, not on how many numbers were drawn
//! elsewhere, so adding a part to a generator does not reshuffle every other part.
//!
//! Floats and ranges are derived here from raw `u64` outputs (not from `rand` distributions,
//! whose algorithms may change between releases), so a seed gives the same shape on every OS.

use rand_core::{Rng, SeedableRng};
use rand_pcg::Pcg64Mcg;

/// SplitMix64 finaliser: a cheap, well-mixed 64-bit hash step.
pub(crate) fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// FNV-1a over bytes (stable text fingerprint, used for sub-stream labels).
pub(crate) fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xCBF2_9CE4_8422_2325, |h, &b| {
        (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01B3)
    })
}

/// A seeded random stream.
#[derive(Debug, Clone)]
pub struct GenRng {
    seed: u64,
    inner: Pcg64Mcg,
}

impl GenRng {
    /// The stream of `seed`.
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            inner: Pcg64Mcg::seed_from_u64(seed),
        }
    }

    /// The seed this stream started from.
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// An independent sub-stream named by `label` and `index` (e.g. `("tier", 3)`). It depends
    /// only on this stream's **seed**, never on what has been drawn from it.
    pub fn fork(&self, label: &str, index: u64) -> GenRng {
        GenRng::new(mix(self.seed
            ^ mix(fnv1a(label.as_bytes()))
            ^ mix(index.wrapping_add(1))))
    }

    /// The next raw 64 random bits.
    pub fn next_u64(&mut self) -> u64 {
        self.inner.next_u64()
    }

    /// A float in `[0, 1)` with 53 random bits.
    pub fn unit(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 * (1.0 / (1u64 << 53) as f64)
    }

    /// A float in `[lo, hi)` (`lo` when the range is empty).
    pub fn range(&mut self, lo: f64, hi: f64) -> f64 {
        lo + (hi - lo).max(0.0) * self.unit()
    }

    /// An integer in `lo..=hi` (`lo` when `hi < lo`).
    pub fn int_range(&mut self, lo: i64, hi: i64) -> i64 {
        if hi <= lo {
            return lo;
        }
        let span = (i128::from(hi) - i128::from(lo) + 1) as u128;
        // Multiply-shift: no division, and a bias below 2^-64 per value.
        let offset = ((u128::from(self.next_u64()) * span) >> 64) as i128;
        (i128::from(lo) + offset) as i64
    }

    /// `true` with probability `p`.
    pub fn chance(&mut self, p: f64) -> bool {
        self.unit() < p
    }

    /// An index in `0..len` (`0` when `len == 0`).
    pub fn index(&mut self, len: usize) -> usize {
        self.int_range(0, len.saturating_sub(1) as i64) as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_stream_is_pinned_so_a_dependency_bump_cannot_change_shapes() {
        // If this fails, every seed in every saved project now means something else.
        let mut rng = GenRng::new(12345);
        let got: Vec<u64> = (0..3).map(|_| rng.next_u64()).collect();
        assert_eq!(got, PINNED, "PCG stream changed: {got:?}");
    }

    // Recorded on Linux x86-64 from the implementation itself (no external reference vector); CI re-checks it on Windows.
    const PINNED: [u64; 3] = [
        7_295_389_505_526_873_861,
        598_681_583_012_779_491,
        18_394_690_673_534_831_022,
    ];

    #[test]
    fn forks_ignore_what_was_drawn_and_differ_by_label_and_index() {
        let mut a = GenRng::new(7);
        let b = GenRng::new(7);
        for _ in 0..10 {
            a.next_u64();
        }
        assert_eq!(a.fork("x", 1).next_u64(), b.fork("x", 1).next_u64());
        assert_ne!(a.fork("x", 1).next_u64(), a.fork("x", 2).next_u64());
        assert_ne!(a.fork("x", 1).next_u64(), a.fork("y", 1).next_u64());
        assert_ne!(
            GenRng::new(7).fork("x", 1).next_u64(),
            GenRng::new(8).fork("x", 1).next_u64()
        );
    }

    #[test]
    fn ranges_stay_inside_their_bounds() {
        let mut rng = GenRng::new(1);
        for _ in 0..10_000 {
            let u = rng.unit();
            assert!((0.0..1.0).contains(&u));
            let f = rng.range(-2.0, 3.0);
            assert!((-2.0..3.0).contains(&f));
            let i = rng.int_range(-3, 4);
            assert!((-3..=4).contains(&i));
            assert!(rng.index(5) < 5);
        }
        assert_eq!(rng.int_range(5, 5), 5);
        assert_eq!(rng.int_range(5, 1), 5);
        assert_eq!(rng.index(0), 0);
        // The widest range must not overflow.
        rng.int_range(i64::MIN, i64::MAX);
    }

    #[test]
    fn every_value_of_a_small_range_comes_up() {
        let mut rng = GenRng::new(99);
        let mut seen = [false; 6];
        for _ in 0..1000 {
            seen[rng.int_range(0, 5) as usize] = true;
        }
        assert!(seen.iter().all(|&s| s));
    }
}
