use super::*;

fn kill_info(basic: i32, fast: i32, power: i32, armor: i32) -> LevelCounts {
    LevelCounts {
        basic,
        fast,
        power,
        armor,
    }
}

fn scheduled(animation: &StatisticsAnimation) -> Vec<(f64, Option<TankLevel>)> {
    animation
        .frames
        .iter()
        .map(|frame| (frame.at, frame.level))
        .collect()
}

#[test]
fn test_empty_counts_fills_every_level() {
    let counts = empty_counts(3);
    for level in TankLevel::ALL {
        assert_eq!(counts.get(level), 3);
    }
}

#[test]
fn test_level_counts_set_and_get() {
    let mut counts = empty_counts(0);
    counts.set(TankLevel::Power, 7);
    assert_eq!(counts.power, 7);
    assert_eq!(counts.get(TankLevel::Power), 7);
    assert_eq!(counts.get(TankLevel::Basic), 0);
}

#[test]
fn test_initial_view_is_unrevealed() {
    let animation = StatisticsAnimation::new(
        String::from("Stage 1"),
        &[kill_info(2, 0, 0, 0)],
        vec![true],
    );
    let view = animation.view();
    assert_eq!(view.stage_name, "Stage 1");
    assert_eq!(view.counts, vec![empty_counts(-1)]);
    assert!(!view.show_total);
    assert_eq!(view.autopilot, vec![true]);
    assert!(!animation.done());
}

#[test]
fn test_frame_schedule_matches_reference() {
    let animation = StatisticsAnimation::new(
        String::from("Stage 1"),
        &[kill_info(2, 0, 0, 0)],
        vec![false],
    );
    assert_eq!(
        scheduled(&animation),
        vec![
            (750.0, Some(TankLevel::Basic)),
            (910.0, Some(TankLevel::Basic)),
            (1520.0, Some(TankLevel::Fast)),
            (1970.0, Some(TankLevel::Power)),
            (2420.0, Some(TankLevel::Armor)),
            (2820.0, None),
        ]
    );
}

#[test]
fn test_zero_kill_level_schedules_one_frame() {
    let animation =
        StatisticsAnimation::new(String::from("S"), &[kill_info(0, 0, 0, 0)], vec![false]);
    assert_eq!(
        scheduled(&animation),
        vec![
            (750.0, Some(TankLevel::Basic)),
            (1200.0, Some(TankLevel::Fast)),
            (1650.0, Some(TankLevel::Power)),
            (2100.0, Some(TankLevel::Armor)),
            (2500.0, None),
        ]
    );
}

#[test]
fn test_no_players_schedules_no_level_frame() {
    let animation = StatisticsAnimation::new(String::from("S"), &[], vec![]);
    assert_eq!(scheduled(&animation), vec![(2500.0, None)]);
    assert_eq!(animation.end, 3500.0);
}

#[test]
fn test_one_callback_per_consumed_frame() {
    let mut animation =
        StatisticsAnimation::new(String::from("S"), &[kill_info(1, 1, 1, 1)], vec![false]);
    let mut ticks = 0;
    animation.advance(10_000.0, || ticks += 1);
    assert_eq!(ticks, 5);
    assert!(animation.done());
    assert!(animation.view().show_total);
}

#[test]
fn test_large_delta_consumes_several_frames() {
    let mut animation =
        StatisticsAnimation::new(String::from("S"), &[kill_info(2, 0, 0, 0)], vec![false]);
    let mut ticks = 0;
    animation.advance(1000.0, || ticks += 1);
    assert_eq!(ticks, 2);
    assert_eq!(animation.view().counts[0].basic, 2);
    assert!(!animation.view().show_total);
}

#[test]
fn test_done_at_end() {
    let mut animation =
        StatisticsAnimation::new(String::from("S"), &[kill_info(1, 0, 0, 0)], vec![false]);
    animation.advance(animation.end - 1.0, || {});
    assert!(!animation.done());
    animation.advance(2.0, || {});
    assert!(animation.done());
}

#[test]
fn test_counts_clamp_to_player_kills() {
    let mut animation = StatisticsAnimation::new(
        String::from("S"),
        &[kill_info(2, 0, 0, 0), kill_info(1, 0, 0, 0)],
        vec![false, false],
    );
    animation.advance(920.0, || {});
    assert_eq!(animation.view().counts[0].basic, 2);
    assert_eq!(animation.view().counts[1].basic, 1);
}
