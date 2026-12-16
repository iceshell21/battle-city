//! Seeded pseudo-random source (mulberry32).
//!
//! The stream is deterministic: the same seed always yields the same
//! sequence, in the range `[0, 1)` like `Math.random`.

/// Deterministic 32-bit pseudo-random generator.
#[derive(Debug, Clone)]
pub struct SeededRng {
    state: u32,
}

impl SeededRng {
    /// Creates a generator from a seed.
    pub fn new(seed: u32) -> Self {
        tracing::debug!(seed, "creating seeded rng");
        Self { state: seed }
    }

    /// Returns the next value in `[0, 1)` and advances the state.
    pub fn next_f64(&mut self) -> f64 {
        self.state = self.state.wrapping_add(0x6d2b_79f5);
        let mut t = self.state;
        t = (t ^ (t >> 15)).wrapping_mul(t | 1);
        t ^= t.wrapping_add((t ^ (t >> 7)).wrapping_mul(t | 61));
        f64::from(t ^ (t >> 14)) / 4_294_967_296.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn first_values(seed: u32, count: usize) -> Vec<f64> {
        let mut rng = SeededRng::new(seed);
        (0..count).map(|_| rng.next_f64()).collect()
    }

    #[test]
    fn test_matches_reference_sequence() {
        assert_eq!(
            first_values(1, 5),
            vec![
                0.6270739405881613,
                0.002735721180215478,
                0.5274470399599522,
                0.9810509674716741,
                0.9683778982143849,
            ]
        );
        assert_eq!(
            first_values(42, 5),
            vec![
                0.6011037519201636,
                0.44829055899754167,
                0.8524657934904099,
                0.6697340414393693,
                0.17481389874592423,
            ]
        );
        assert_eq!(
            first_values(12345, 5),
            vec![
                0.9797282677609473,
                0.3067522644996643,
                0.484205421525985,
                0.817934412509203,
                0.5094283693470061,
            ]
        );
    }

    #[test]
    fn test_repeats_for_same_seed() {
        assert_eq!(first_values(7, 20), first_values(7, 20));
    }

    #[test]
    fn test_differs_for_different_seeds() {
        assert_ne!(first_values(7, 1), first_values(8, 1));
    }

    #[test]
    fn test_stays_within_unit_range() {
        let mut rng = SeededRng::new(99);
        for _ in 0..1000 {
            let value = rng.next_f64();
            assert!((0.0..1.0).contains(&value));
        }
    }
}
