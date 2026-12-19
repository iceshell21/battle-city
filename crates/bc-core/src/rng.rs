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
#[path = "../tests/unit/rng.rs"]
mod tests;
