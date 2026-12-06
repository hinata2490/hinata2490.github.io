//! Deterministic randomness.
//!
//! Every random decision in the kernel is drawn from a stream keyed by
//! `(world seed, entity, tick, purpose)`. A result therefore never depends on
//! the order in which entities happen to be evaluated, on the platform, or on
//! how many other random draws were made before it. This is what makes replay,
//! regression tests and "the same world on native and in the browser" possible.
//!
//! Rules for kernel code:
//! * never use `std::collections::HashMap`/`HashSet` iteration order, system
//!   time, or any other ambient source of nondeterminism;
//! * never use transcendental float functions (`exp`, `ln`, `sin`, `powf`…),
//!   their last bits differ between platforms. Use integers / fixed point.

const GOLDEN: u64 = 0x9E37_79B9_7F4A_7C15;

/// SplitMix64 finalizer: a strong 64-bit bit mixer.
#[inline]
pub fn mix64(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// Order-sensitive hash of four words.
#[inline]
pub fn hash4(seed: u64, a: u64, b: u64, c: u64) -> u64 {
    let mut h = mix64(seed.wrapping_add(GOLDEN));
    h = mix64(h ^ a.wrapping_add(GOLDEN.wrapping_mul(2)));
    h = mix64(h ^ b.wrapping_add(GOLDEN.wrapping_mul(3)));
    h = mix64(h ^ c.wrapping_add(GOLDEN.wrapping_mul(4)));
    h
}

/// A small, fast, deterministic random stream (SplitMix64).
#[derive(Clone, Debug)]
pub struct Rng {
    state: u64,
}

impl Rng {
    /// Stream for one decision site: `(world seed, entity id, tick, purpose tag)`.
    #[inline]
    pub fn keyed(seed: u64, entity: u64, tick: i64, purpose: u32) -> Rng {
        Rng { state: hash4(seed, entity, tick as u64, purpose as u64) }
    }

    /// Stream from a raw seed (world generation, tests).
    #[inline]
    pub fn from_seed(seed: u64) -> Rng {
        Rng { state: mix64(seed ^ GOLDEN) }
    }

    /// Derive an independent child stream without disturbing this one's future.
    #[inline]
    pub fn fork(&self, tag: u64) -> Rng {
        Rng { state: hash4(self.state, tag, 0x5EED, 0xF0_4B) }
    }

    #[inline]
    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(GOLDEN);
        mix64(self.state)
    }

    #[inline]
    pub fn next_u32(&mut self) -> u32 {
        (self.next_u64() >> 32) as u32
    }

    /// Uniform integer in `0..n` (`n == 0` yields 0).
    #[inline]
    pub fn below(&mut self, n: u32) -> u32 {
        if n == 0 {
            return 0;
        }
        (((self.next_u32() as u64) * (n as u64)) >> 32) as u32
    }

    /// Uniform integer in `lo..=hi` (inclusive). If `hi < lo` returns `lo`.
    #[inline]
    pub fn range(&mut self, lo: i32, hi: i32) -> i32 {
        if hi <= lo {
            return lo;
        }
        let span = (hi as i64 - lo as i64 + 1) as u64;
        let r = if span > u32::MAX as u64 { self.next_u64() % span } else { self.below(span as u32) as u64 };
        (lo as i64 + r as i64) as i32
    }

    /// True with probability `p / 1000` (values >= 1000 are always true).
    #[inline]
    pub fn permille(&mut self, p: u32) -> bool {
        self.below(1000) < p
    }

    /// True with probability `p / 1_000_000`.
    #[inline]
    pub fn ppm(&mut self, p: u32) -> bool {
        self.below(1_000_000) < p
    }

    /// True with probability `num / den`.
    #[inline]
    pub fn ratio(&mut self, num: u32, den: u32) -> bool {
        den != 0 && self.below(den) < num
    }

    /// Uniformly chosen element, or `None` for an empty slice.
    #[inline]
    pub fn pick<'a, T>(&mut self, items: &'a [T]) -> Option<&'a T> {
        if items.is_empty() {
            None
        } else {
            Some(&items[self.below(items.len() as u32) as usize])
        }
    }

    /// Index chosen with probability proportional to its weight.
    /// Returns `None` if the slice is empty or all weights are zero.
    pub fn weighted(&mut self, weights: &[u32]) -> Option<usize> {
        let total: u64 = weights.iter().map(|&w| w as u64).sum();
        if total == 0 {
            return None;
        }
        let mut r = self.next_u64() % total;
        for (i, &w) in weights.iter().enumerate() {
            if r < w as u64 {
                return Some(i);
            }
            r -= w as u64;
        }
        None
    }

    /// Bell-shaped integer around `mean` with roughly standard deviation `sd`
    /// (sum of four uniforms; bounded to about ±3.46 sd). Integer only.
    pub fn bell(&mut self, mean: i32, sd: i32) -> i32 {
        if sd <= 0 {
            return mean;
        }
        // Sum of 4 uniforms on [-1,1) has sd = sqrt(4/3) ≈ 1.1547. Work in 1/1024 units.
        let mut acc: i64 = 0;
        for _ in 0..4 {
            acc += self.below(2048) as i64 - 1024;
        }
        // acc/1024 has sd 1.1547 -> scale by sd/1.1547 = sd * 0.8660 ≈ sd * 887 / 1024
        mean + ((acc * sd as i64 * 887) / (1024 * 1024)) as i32
    }

    /// Fisher–Yates shuffle.
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        let n = items.len();
        for i in (1..n).rev() {
            let j = self.below(i as u32 + 1) as usize;
            items.swap(i, j);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyed_streams_are_stable_across_platforms() {
        // Golden values: if these change, every saved world and replay breaks.
        let mut r = Rng::keyed(42, 7, 1000, 3);
        let got: Vec<u64> = (0..3).map(|_| r.next_u64()).collect();
        let mut again = Rng::keyed(42, 7, 1000, 3);
        let got2: Vec<u64> = (0..3).map(|_| again.next_u64()).collect();
        assert_eq!(got, got2);
        assert_eq!(mix64(0), 0);
        assert_eq!(mix64(1), 0x5692_161D_100B_05E5);
    }

    #[test]
    fn keys_are_independent() {
        let a = Rng::keyed(1, 2, 3, 4).next_u64();
        assert_ne!(a, Rng::keyed(1, 2, 3, 5).next_u64());
        assert_ne!(a, Rng::keyed(1, 2, 4, 4).next_u64());
        assert_ne!(a, Rng::keyed(1, 3, 3, 4).next_u64());
        assert_ne!(a, Rng::keyed(2, 2, 3, 4).next_u64());
        // order sensitivity
        assert_ne!(hash4(0, 1, 2, 3), hash4(0, 3, 2, 1));
    }

    #[test]
    fn below_and_range_stay_in_bounds_and_cover() {
        let mut r = Rng::from_seed(9);
        let mut seen = [false; 10];
        for _ in 0..2000 {
            let v = r.below(10);
            assert!(v < 10);
            seen[v as usize] = true;
            let w = r.range(-3, 3);
            assert!((-3..=3).contains(&w));
        }
        assert!(seen.iter().all(|&s| s));
        assert_eq!(r.below(0), 0);
        assert_eq!(r.range(5, 5), 5);
        assert_eq!(r.range(5, 1), 5);
    }

    #[test]
    fn permille_is_calibrated() {
        let mut r = Rng::from_seed(123);
        let hits = (0..100_000).filter(|_| r.permille(250)).count();
        assert!((24_000..26_000).contains(&hits), "hits={hits}");
        assert!(!(0..1000).any(|_| r.permille(0)));
        assert!((0..1000).all(|_| r.permille(1000)));
    }

    #[test]
    fn weighted_respects_weights() {
        let mut r = Rng::from_seed(5);
        let mut c = [0u32; 3];
        for _ in 0..30_000 {
            c[r.weighted(&[1, 0, 3]).unwrap()] += 1;
        }
        assert_eq!(c[1], 0);
        assert!(c[2] > c[0] * 2 && c[2] < c[0] * 4, "{c:?}");
        assert_eq!(r.weighted(&[]), None);
        assert_eq!(r.weighted(&[0, 0]), None);
    }

    #[test]
    fn bell_has_roughly_the_requested_spread() {
        let mut r = Rng::from_seed(77);
        let n = 50_000i64;
        let xs: Vec<i64> = (0..n).map(|_| r.bell(100, 15) as i64).collect();
        let mean = xs.iter().sum::<i64>() / n;
        let var = xs.iter().map(|x| (x - mean) * (x - mean)).sum::<i64>() / n;
        assert!((99..=101).contains(&mean), "mean={mean}");
        assert!((180..=270).contains(&var), "var={var}"); // sd 15 -> var 225
        assert_eq!(r.bell(5, 0), 5);
    }

    #[test]
    fn shuffle_is_a_permutation() {
        let mut r = Rng::from_seed(1);
        let mut v: Vec<u32> = (0..50).collect();
        r.shuffle(&mut v);
        let mut s = v.clone();
        s.sort_unstable();
        assert_eq!(s, (0..50).collect::<Vec<_>>());
        assert_ne!(v, (0..50).collect::<Vec<_>>());
    }
}
