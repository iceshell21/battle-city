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
mod tests {
    use super::*;
    use std::cell::RefCell;
    use std::rc::Rc;

    /// Test animation that logs its identifier when advanced.
    struct MockAnimation {
        id: u32,
        elapsed: f64,
        duration: f64,
        log: Rc<RefCell<Vec<u32>>>,
    }

    impl Animation for MockAnimation {
        fn advance(&mut self, delta: f64) {
            self.log.borrow_mut().push(self.id);
            self.elapsed += delta;
        }

        fn done(&self) -> bool {
            self.elapsed >= self.duration
        }
    }

    fn mock(id: u32, duration: f64, log: &Rc<RefCell<Vec<u32>>>) -> MockAnimation {
        MockAnimation {
            id,
            elapsed: 0.0,
            duration,
            log: Rc::clone(log),
        }
    }

    #[test]
    fn test_advances_in_array_order() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut items = vec![mock(1, 100.0, &log), mock(2, 100.0, &log)];
        update_animations(&mut items, 10.0);
        assert_eq!(*log.borrow(), vec![1, 2]);
    }

    #[test]
    fn test_removes_finished_in_same_tick() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut items = vec![mock(1, 5.0, &log), mock(2, 100.0, &log)];
        update_animations(&mut items, 10.0);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].id, 2);
    }

    #[test]
    fn test_survivors_keep_order() {
        let log = Rc::new(RefCell::new(Vec::new()));
        let mut items = vec![
            mock(1, 5.0, &log),
            mock(2, 100.0, &log),
            mock(3, 5.0, &log),
            mock(4, 100.0, &log),
        ];
        update_animations(&mut items, 10.0);
        let ids: Vec<u32> = items.iter().map(|item| item.id).collect();
        assert_eq!(ids, vec![2, 4]);
    }

    #[test]
    fn test_advances_explosion_through_trait() {
        let mut items = vec![Explosion::new(
            1,
            crate::types::Point { x: 0.0, y: 0.0 },
            crate::entities::ExplosionKind::Small,
        )];
        update_animations(&mut items, crate::constants::frame(9));
        assert!(items.is_empty());
    }

    #[test]
    fn test_removes_finished_score_popup() {
        let mut items = vec![ScorePopup::new(1, 100, 0.0, 0.0, 0.0)];
        update_animations(&mut items, crate::constants::SCORE_POPUP_DURATION + 1.0);
        assert!(items.is_empty());
    }
}
