use super::*;

#[test]
fn test_advances_multiple_steps_for_large_delta() {
    let mut game_loop = FixedStepLoop::new(10.0);
    game_loop.start(0.0);
    assert_eq!(game_loop.advance(25.0), 2);
    assert_eq!(game_loop.advance(30.0), 1);
}

#[test]
fn test_clamps_huge_delta() {
    let mut game_loop = FixedStepLoop::new(10.0);
    game_loop.start(0.0);
    assert_eq!(game_loop.advance(10_000.0), 25);
}

#[test]
fn test_pause_keeps_accumulator_without_steps() {
    let mut game_loop = FixedStepLoop::new(10.0);
    game_loop.start(0.0);
    assert_eq!(game_loop.advance(5.0), 0);
    assert!(!game_loop.set_paused(true, 5.0));
    assert_eq!(game_loop.advance(500.0), 0);
    assert!(game_loop.is_paused());
}

#[test]
fn test_resume_resets_accumulator() {
    let mut game_loop = FixedStepLoop::new(10.0);
    game_loop.start(0.0);
    assert_eq!(game_loop.advance(5.0), 0);
    game_loop.set_paused(true, 5.0);
    game_loop.advance(500.0);
    assert!(game_loop.set_paused(false, 500.0));
    assert_eq!(game_loop.advance(505.0), 0);
    assert_eq!(game_loop.advance(510.0), 1);
}

#[test]
fn test_resume_without_pause_returns_false() {
    let mut game_loop = FixedStepLoop::new(10.0);
    game_loop.start(0.0);
    assert!(!game_loop.set_paused(false, 0.0));
}

#[test]
fn test_start_is_idempotent() {
    let mut game_loop = FixedStepLoop::new(10.0);
    game_loop.start(0.0);
    assert_eq!(game_loop.advance(10.0), 1);
    game_loop.start(100.0);
    assert_eq!(game_loop.advance(110.0), 10);
}

#[test]
fn test_stop_blocks_advance() {
    let mut game_loop = FixedStepLoop::new(10.0);
    game_loop.start(0.0);
    game_loop.stop();
    assert!(!game_loop.is_running());
    assert_eq!(game_loop.advance(100.0), 0);
}

#[test]
fn test_advance_without_start_does_nothing() {
    let mut game_loop = FixedStepLoop::new(10.0);
    assert_eq!(game_loop.advance(100.0), 0);
}
