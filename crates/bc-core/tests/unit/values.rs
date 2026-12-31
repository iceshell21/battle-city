use super::*;

#[test]
fn test_moves_players_faster_than_bots() {
    for level in TankLevel::ALL {
        let player = TankStats::new(TankSide::Player, level);
        let bot = TankStats::new(TankSide::Bot, level);
        assert_eq!(move_speed(player), 0.045);
        assert!(move_speed(bot) <= 0.06);
    }
    assert_eq!(
        move_speed(TankStats::new(TankSide::Bot, TankLevel::Fast)),
        0.06
    );
    assert_eq!(
        move_speed(TankStats::new(TankSide::Bot, TankLevel::Basic)),
        0.03
    );
}

#[test]
fn test_moves_player_speed_per_60hz_tick() {
    let step_ms = 1000.0 / 60.0;
    let speed = move_speed(TankStats::new(TankSide::Player, TankLevel::Basic));
    assert_eq!(speed, 0.045);
    assert!((speed * step_ms - 0.75).abs() < 1e-9);
}

#[test]
fn test_scales_bullet_power_limit_and_interval() {
    assert_eq!(
        bullet_power(TankStats::new(TankSide::Player, TankLevel::Armor)),
        3
    );
    assert_eq!(
        bullet_power(TankStats::new(TankSide::Bot, TankLevel::Power)),
        2
    );
    assert_eq!(
        bullet_power(TankStats::new(TankSide::Player, TankLevel::Basic)),
        1
    );
    assert_eq!(
        bullet_limit(TankStats::new(TankSide::Player, TankLevel::Power)),
        2
    );
    assert_eq!(
        bullet_limit(TankStats::new(TankSide::Bot, TankLevel::Power)),
        1
    );
    assert_eq!(
        bullet_interval(TankStats::new(TankSide::Player, TankLevel::Basic)),
        300.0
    );
    assert_eq!(
        bullet_interval(TankStats::new(TankSide::Player, TankLevel::Fast)),
        200.0
    );
}

#[test]
fn test_scales_bullet_speed_by_side_and_level() {
    let speed = |side, level| bullet_speed(TankStats::new(side, level));
    assert_eq!(speed(TankSide::Player, TankLevel::Basic), 0.12);
    assert_eq!(speed(TankSide::Player, TankLevel::Fast), 0.18);
    assert_eq!(speed(TankSide::Player, TankLevel::Armor), 0.18);
    assert_eq!(speed(TankSide::Bot, TankLevel::Basic), 0.12);
    assert_eq!(speed(TankSide::Bot, TankLevel::Power), 0.24);
    assert_eq!(speed(TankSide::Bot, TankLevel::Fast), 0.18);
    assert_eq!(speed(TankSide::Bot, TankLevel::Armor), 0.18);
}

#[test]
fn test_awards_armor_piercing_power() {
    assert_eq!(
        bullet_power(TankStats::new(TankSide::Player, TankLevel::Armor)),
        3
    );
    assert_eq!(
        bullet_power(TankStats::new(TankSide::Bot, TankLevel::Power)),
        2
    );
    assert_eq!(
        bullet_power(TankStats::new(TankSide::Player, TankLevel::Basic)),
        1
    );
    assert_eq!(
        bullet_power(TankStats::new(TankSide::Bot, TankLevel::Armor)),
        1
    );
}

#[test]
fn test_shortens_interval_for_upgraded_tanks() {
    assert_eq!(
        bullet_interval(TankStats::new(TankSide::Player, TankLevel::Basic)),
        300.0
    );
    assert_eq!(
        bullet_interval(TankStats::new(TankSide::Player, TankLevel::Power)),
        200.0
    );
    assert_eq!(
        bullet_interval(TankStats::new(TankSide::Bot, TankLevel::Basic)),
        300.0
    );
    assert_eq!(
        bullet_interval(TankStats::new(TankSide::Bot, TankLevel::Armor)),
        200.0
    );
}

#[test]
fn test_limits_upgraded_player_bullets() {
    assert_eq!(
        bullet_limit(TankStats::new(TankSide::Player, TankLevel::Basic)),
        1
    );
    assert_eq!(
        bullet_limit(TankStats::new(TankSide::Player, TankLevel::Fast)),
        1
    );
    assert_eq!(
        bullet_limit(TankStats::new(TankSide::Player, TankLevel::Power)),
        2
    );
    assert_eq!(
        bullet_limit(TankStats::new(TankSide::Player, TankLevel::Armor)),
        2
    );
    assert_eq!(
        bullet_limit(TankStats::new(TankSide::Bot, TankLevel::Armor)),
        1
    );
}
