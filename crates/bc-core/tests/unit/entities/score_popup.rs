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
fn test_plays_score_popup_after_delay_for_48_frames() {
    let mut popup = ScorePopup::new(1, 100, 0.0, 0.0, frame(36));
    popup.advance(frame(35));
    assert!(!popup.visible());
    popup.advance(frame(2));
    assert!(popup.visible());
    popup.advance(frame(46));
    assert!(!popup.done);
    popup.advance(frame(2));
    assert!(popup.done);
}

#[test]
fn test_large_delta_skips_delay_remaining_untouched() {
    let mut popup = ScorePopup::new(1, 100, 0.0, 0.0, frame(36));
    popup.advance(frame(36) + 5.0);
    assert_eq!(popup.delay(), -5.0);
    assert!(popup.visible());
    assert_eq!(popup.remaining(), SCORE_POPUP_DURATION);
}
