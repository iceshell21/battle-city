//! Timed score popup shown where a score was earned.

use crate::constants::SCORE_POPUP_DURATION;

/// A floating score number with an optional delay.
///
/// Kill popups wait for the big explosion to finish before appearing;
/// power-up popups have no delay.
#[derive(Debug, Clone, PartialEq)]
pub struct ScorePopup {
    /// Stable identity, unique within its battle world and never reused.
    pub id: u64,
    /// Score value to display.
    pub score: u32,
    /// Horizontal anchor in pixels.
    pub x: f64,
    /// Vertical anchor in pixels.
    pub y: f64,
    delay: f64,
    remaining: f64,
    /// Whether the popup has finished and can be removed.
    pub done: bool,
}

impl ScorePopup {
    /// Creates a popup that appears after `delay` milliseconds.
    pub fn new(id: u64, score: u32, x: f64, y: f64, delay: f64) -> Self {
        tracing::trace!(id, score, x, y, delay, "score popup constructed");
        Self {
            id,
            score,
            x,
            y,
            delay,
            remaining: SCORE_POPUP_DURATION,
            done: false,
        }
    }

    /// Whether the popup is currently drawn; false while the delay lasts.
    pub fn visible(&self) -> bool {
        self.delay <= 0.0
    }

    /// Milliseconds left of the delay.
    pub fn delay(&self) -> f64 {
        self.delay
    }

    /// Milliseconds left of the visible lifetime; never clamped.
    pub fn remaining(&self) -> f64 {
        self.remaining
    }

    /// Consumes the delay first, then the visible lifetime.
    ///
    /// The delay is consumed with a single subtraction per step, not in a
    /// loop, so a delta larger than the delay simply removes it.
    pub fn advance(&mut self, delta: f64) {
        if self.delay > 0.0 {
            self.delay -= delta;
            return;
        }
        self.remaining -= delta;
        if self.remaining <= 0.0 {
            self.done = true;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::constants::frame;

    #[test]
    fn test_delay_hides_then_consumes() {
        let mut popup = ScorePopup::new(1, 500, 10.0, 20.0, 600.0);
        assert!(!popup.visible());
        popup.advance(100.0);
        assert_eq!(popup.delay(), 500.0);
        assert_eq!(popup.remaining(), SCORE_POPUP_DURATION);
        assert!(!popup.done);
    }

    #[test]
    fn test_lifetime_starts_after_delay() {
        let mut popup = ScorePopup::new(1, 100, 0.0, 0.0, 100.0);
        popup.advance(100.0);
        assert!(popup.visible());
        popup.advance(SCORE_POPUP_DURATION - 1.0);
        assert!(!popup.done);
        popup.advance(2.0);
        assert!(popup.done);
        assert!(popup.remaining() < 0.0);
    }

    #[test]
    fn test_zero_delay_is_visible_immediately() {
        let popup = ScorePopup::new(1, 500, 0.0, 0.0, 0.0);
        assert!(popup.visible());
        assert_eq!(popup.remaining(), SCORE_POPUP_DURATION);
        assert_eq!(SCORE_POPUP_DURATION, frame(48));
    }

    #[test]
    fn test_large_delta_skips_delay_remaining_untouched() {
        let mut popup = ScorePopup::new(1, 100, 0.0, 0.0, frame(36));
        popup.advance(frame(36) + 5.0);
        assert_eq!(popup.delay(), -5.0);
        assert!(popup.visible());
        assert_eq!(popup.remaining(), SCORE_POPUP_DURATION);
    }
}
