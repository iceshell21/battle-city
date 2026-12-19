//! Curtain timeline of the stage enter phase.

use crate::constants::frame;
use crate::session::SessionPhase;

/// Time the curtain takes to close, in milliseconds.
pub const CURTAIN_CLOSE: f64 = frame(30);
/// Time at which the stage map is loaded, while fully covered.
pub const MAP_LOAD_AT: f64 = CURTAIN_CLOSE + frame(20);
/// Time at which the curtain starts opening.
pub const CURTAIN_OPEN_AT: f64 = MAP_LOAD_AT + frame(20);
/// End of the enter phase.
pub const ENTER_END: f64 = CURTAIN_OPEN_AT + frame(30);
/// Delay after a won stage before the statistics screen, in milliseconds.
pub const WON_DELAY: f64 = 4000.0;
/// Delay after a lost stage before the statistics screen, in milliseconds.
pub const DEAD_DELAY: f64 = 3000.0;
/// Duration of the rising GAME OVER text, in milliseconds.
pub const GAMEOVER_RISE_DURATION: f64 = 2000.0;
/// End of the game over phase, in milliseconds.
pub const GAMEOVER_END: f64 = GAMEOVER_RISE_DURATION + 3000.0;

/// How much of the screen the curtain covers, from 0 to 1.
///
/// Only the enter phase has a curtain: it closes linearly during the first
/// 30 frames, stays fully closed until the opening starts at frame 70 and
/// opens linearly until frame 100. Every other phase returns 0.
pub fn curtain_progress(phase: SessionPhase, phase_time: f64) -> f64 {
    if phase != SessionPhase::Enter {
        return 0.0;
    }
    if phase_time < CURTAIN_CLOSE {
        phase_time / CURTAIN_CLOSE
    } else if phase_time < CURTAIN_OPEN_AT {
        1.0
    } else {
        let opened = (phase_time - CURTAIN_OPEN_AT) / (ENTER_END - CURTAIN_OPEN_AT);
        1.0 - opened.min(1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPSILON: f64 = 1e-12;

    fn close_to(actual: f64, expected: f64) -> bool {
        (actual - expected).abs() < EPSILON
    }

    #[test]
    fn test_timeline_constants() {
        assert_eq!(CURTAIN_CLOSE, frame(30));
        assert_eq!(MAP_LOAD_AT, CURTAIN_CLOSE + frame(20));
        assert_eq!(CURTAIN_OPEN_AT, MAP_LOAD_AT + frame(20));
        assert_eq!(ENTER_END, CURTAIN_OPEN_AT + frame(30));
        assert!((MAP_LOAD_AT - frame(50)).abs() < 1e-9);
        assert!((CURTAIN_OPEN_AT - frame(70)).abs() < 1e-9);
        assert!((ENTER_END - frame(100)).abs() < 1e-9);
        assert_eq!(WON_DELAY, 4000.0);
        assert_eq!(DEAD_DELAY, 3000.0);
        assert_eq!(GAMEOVER_RISE_DURATION, 2000.0);
        assert_eq!(GAMEOVER_END, GAMEOVER_RISE_DURATION + 3000.0);
        assert_eq!(GAMEOVER_END, 5000.0);
    }

    #[test]
    fn test_closes_linearly() {
        assert_eq!(curtain_progress(SessionPhase::Enter, 0.0), 0.0);
        assert!(close_to(
            curtain_progress(SessionPhase::Enter, frame(15)),
            0.5
        ));
        assert!(close_to(
            curtain_progress(SessionPhase::Enter, frame(30)),
            1.0
        ));
    }

    #[test]
    fn test_fully_covered_between_close_and_open() {
        assert_eq!(curtain_progress(SessionPhase::Enter, frame(30)), 1.0);
        assert_eq!(curtain_progress(SessionPhase::Enter, frame(50)), 1.0);
        assert_eq!(curtain_progress(SessionPhase::Enter, frame(69)), 1.0);
    }

    #[test]
    fn test_opens_linearly() {
        assert_eq!(curtain_progress(SessionPhase::Enter, frame(70)), 1.0);
        assert!(close_to(
            curtain_progress(SessionPhase::Enter, frame(85)),
            0.5
        ));
        assert!(close_to(
            curtain_progress(SessionPhase::Enter, frame(100)),
            0.0
        ));
        assert_eq!(curtain_progress(SessionPhase::Enter, frame(200)), 0.0);
    }

    #[test]
    fn test_zero_outside_enter() {
        for phase in [
            SessionPhase::Playing,
            SessionPhase::Statistics,
            SessionPhase::Gameover,
            SessionPhase::Ended,
        ] {
            assert_eq!(curtain_progress(phase, frame(15)), 0.0);
        }
    }
}
