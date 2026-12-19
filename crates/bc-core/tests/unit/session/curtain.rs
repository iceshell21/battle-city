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
