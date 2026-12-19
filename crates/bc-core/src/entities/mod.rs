//! Mutable entities of the battle simulation.

pub mod bullet;
pub mod explosion;
pub mod flicker;
pub mod powerup;
pub mod score_popup;
pub mod tank;

pub use bullet::{Bullet, BulletInit};
pub use explosion::{Explosion, ExplosionKind};
pub use flicker::{Flicker, FlickerShape};
pub use powerup::PowerUp;
pub use score_popup::ScorePopup;
pub use tank::Tank;

/// Deterministic monotonic identifier source.
///
/// Every battle world owns its own allocators, so identifiers never depend on
/// global state and are reproducible from the world's construction.
#[derive(Debug, Clone)]
pub struct IdAllocator {
    next: u64,
}

impl Default for IdAllocator {
    fn default() -> Self {
        Self::new()
    }
}

impl IdAllocator {
    /// Creates an allocator whose first identifier is 1.
    pub const fn new() -> Self {
        Self { next: 1 }
    }

    /// Returns the next identifier and advances the source.
    pub fn next_id(&mut self) -> u64 {
        let id = self.next;
        self.next += 1;
        id
    }
}

#[cfg(test)]
#[path = "../../tests/unit/entities/mod.rs"]
mod tests;
