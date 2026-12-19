use super::*;
use crate::types::{PowerUpName, TankSide};

fn tank() -> Tank {
    Tank::new(1, TankSide::Player, 0.0, 0.0)
}

#[test]
fn test_applies_helmet_duration() {
    let mut tank = tank();
    apply_helmet(&mut tank);
    assert_eq!(tank.helmet_duration, HELMET_POWERUP_DURATION);
    assert_eq!(HELMET_POWERUP_DURATION, frame(630));
}

#[test]
fn test_decays_timers_to_zero() {
    let mut tank = tank();
    tank.helmet_duration = 10.0;
    tank.frozen_timeout = 20.0;
    decay_tank_timers(&mut tank, 0.0, 15.0);
    assert_eq!(tank.helmet_duration, 0.0);
    assert_eq!(tank.frozen_timeout, 5.0);
    decay_tank_timers(&mut tank, 0.0, 100.0);
    assert_eq!(tank.frozen_timeout, 0.0);
}

#[test]
fn test_determine_name_uniform() {
    let terrain = TerrainMap::new();
    let mut rng = SeededRng::new(1);
    assert_eq!(
        determine_power_up_name(&terrain, &[], &mut rng),
        PowerUpName::Timer
    );
}

#[test]
fn test_determine_name_basic_player_draws_again() {
    let terrain = TerrainMap::new();
    let basic = Tank::new(1, TankSide::Player, 0.0, 0.0);
    let mut rng = SeededRng::new(1);
    let mut manual = SeededRng::new(1);
    let first = manual.next_f64();
    assert!(first > 0.4);
    let second = manual.next_f64();
    let expected = [
        PowerUpName::Tank,
        PowerUpName::Star,
        PowerUpName::Grenade,
        PowerUpName::Timer,
        PowerUpName::Helmet,
        PowerUpName::Shovel,
    ][(second * 6.0).floor() as usize];
    assert_eq!(
        determine_power_up_name(&terrain, &[&basic], &mut rng),
        expected
    );
    assert_eq!(rng.next_f64(), manual.next_f64());
}

#[test]
fn test_determine_name_exposed_eagle() {
    let mut terrain = TerrainMap::new();
    terrain.set_eagle(Some(Point { x: 96.0, y: 192.0 }));
    let mut rng = SeededRng::new(1);
    let mut manual = SeededRng::new(1);
    let first = manual.next_f64();
    assert!(first >= 0.5);
    let second = manual.next_f64();
    let expected = [
        PowerUpName::Tank,
        PowerUpName::Star,
        PowerUpName::Grenade,
        PowerUpName::Timer,
        PowerUpName::Helmet,
        PowerUpName::Shovel,
    ][(second * 6.0).floor() as usize];
    assert_eq!(determine_power_up_name(&terrain, &[], &mut rng), expected);
    assert_eq!(rng.next_f64(), manual.next_f64());
}

#[test]
fn test_freeze_blinks_by_scene_time() {
    let mut tank = tank();
    tank.frozen_timeout = 1000.0;
    decay_tank_timers(&mut tank, 0.0, 1.0);
    assert!(tank.visible);
    decay_tank_timers(&mut tank, 150.0, 1.0);
    assert!(!tank.visible);
    decay_tank_timers(&mut tank, 300.0, 1.0);
    assert!(tank.visible);
}

#[test]
fn test_visible_when_freeze_ends_or_absent() {
    let mut frozen = tank();
    frozen.frozen_timeout = 5.0;
    decay_tank_timers(&mut frozen, 150.0, 10.0);
    assert_eq!(frozen.frozen_timeout, 0.0);
    assert!(frozen.visible);

    let mut idle = tank();
    idle.visible = false;
    decay_tank_timers(&mut idle, 150.0, 10.0);
    assert!(idle.visible);
}

fn power_up(id: u64, dead: bool) -> PowerUp {
    let mut power_up = PowerUp::new(id, PowerUpName::Star, 32.0, 32.0);
    power_up.dead = dead;
    power_up
}

#[test]
fn test_blinks_once_per_period() {
    let mut power_ups = vec![power_up(1, false)];
    update_power_ups(&mut power_ups, BLINK_PERIOD - 1.0);
    assert!(power_ups[0].visible);
    update_power_ups(&mut power_ups, 1.0);
    assert!(!power_ups[0].visible);
    assert_eq!(power_ups[0].blink_timer, 0.0);
}

#[test]
fn test_large_delta_loses_phase() {
    let mut power_ups = vec![power_up(1, false)];
    update_power_ups(&mut power_ups, BLINK_PERIOD * 2.0);
    assert!(!power_ups[0].visible);
    assert_eq!(power_ups[0].blink_timer, BLINK_PERIOD);
}

#[test]
fn test_removes_dead_powerups() {
    let mut power_ups = vec![power_up(1, false), power_up(2, true), power_up(3, false)];
    update_power_ups(&mut power_ups, 0.0);
    let ids: Vec<u64> = power_ups.iter().map(|power_up| power_up.id).collect();
    assert_eq!(ids, vec![1, 3]);
}

#[test]
fn test_quadrant_counts() {
    let mut terrain = TerrainMap::new();
    assert_eq!(quadrant_collisions(&terrain, 0.0, 0.0), 0);

    terrain.set_brick(1, 1, true);
    assert_eq!(quadrant_collisions(&terrain, 0.0, 0.0), 1);

    let mut full = TerrainMap::new();
    for row in 0..4 {
        for col in 0..4 {
            full.set_brick(row, col, true);
        }
    }
    assert_eq!(quadrant_collisions(&full, 0.0, 0.0), 4);
}

#[test]
fn test_quadrants_count_river_and_eagle() {
    let mut terrain = TerrainMap::new();
    terrain.set_river(0, 0, true);
    assert_eq!(quadrant_collisions(&terrain, 0.0, 0.0), 4);

    let mut terrain = TerrainMap::new();
    terrain.set_eagle(Some(Point { x: 0.0, y: 0.0 }));
    assert_eq!(quadrant_collisions(&terrain, 0.0, 0.0), 4);
}

#[test]
fn test_valid_positions_are_aligned_and_in_range() {
    let mut terrain = TerrainMap::new();
    terrain.set_brick(1, 1, true);
    let positions = valid_power_up_positions(&terrain);
    assert!(!positions.is_empty());
    for position in &positions {
        assert_eq!(position.x % 8.0, 0.0);
        assert_eq!(position.y % 8.0, 0.0);
        assert!(position.x < 192.0);
        assert!(position.y < 192.0);
    }
}

#[test]
fn test_valid_positions_are_row_major() {
    let mut terrain = TerrainMap::new();
    terrain.set_brick(1, 1, true);
    let positions = valid_power_up_positions(&terrain);
    let sorted: Vec<(f64, f64)> = {
        let mut keys: Vec<(f64, f64)> = positions.iter().map(|p| (p.y, p.x)).collect();
        keys.sort_by(|a, b| a.partial_cmp(b).expect("finite coordinates"));
        keys
    };
    let actual: Vec<(f64, f64)> = positions.iter().map(|p| (p.y, p.x)).collect();
    assert_eq!(actual, sorted);
}
