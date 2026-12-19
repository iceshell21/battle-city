//! Advancement and in-place removal of time-based animations.

use crate::entities::{Explosion, Flicker, ScorePopup};

/// Anything that plays over time and finishes.
pub trait Animation {
    /// Advances the animation by `delta` milliseconds.
    fn advance(&mut self, delta: f64);
    /// Whether the animation has finished and can be removed.
    fn done(&self) -> bool;
}

/// Advances every animation in array order, then stably removes finished
/// ones in place.
///
/// The advance pass runs over the old length, including items that were
/// already done (there should be none: finished items are removed in the same
/// call that finishes them). The compaction pass keeps the relative order of
/// survivors.
pub fn update_animations<T: Animation>(items: &mut Vec<T>, delta: f64) {
    for item in items.iter_mut() {
        item.advance(delta);
    }
    let mut write = 0;
    for read in 0..items.len() {
        if !items[read].done() {
            if read != write {
                items.swap(read, write);
            }
            write += 1;
        }
    }
    items.truncate(write);
}

impl Animation for Explosion {
    fn advance(&mut self, delta: f64) {
        Explosion::advance(self, delta);
    }

    fn done(&self) -> bool {
        self.done
    }
}

impl Animation for Flicker {
    fn advance(&mut self, delta: f64) {
        Flicker::advance(self, delta);
    }

    fn done(&self) -> bool {
        self.done
    }
}

impl Animation for ScorePopup {
    fn advance(&mut self, delta: f64) {
        ScorePopup::advance(self, delta);
    }

    fn done(&self) -> bool {
        self.done
    }
}

#[cfg(test)]
#[path = "../../tests/unit/systems/animation.rs"]
mod tests;
