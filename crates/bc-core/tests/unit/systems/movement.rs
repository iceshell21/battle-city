use super::*;
use crate::physics::geometry::{between, test_collide};
use crate::physics::rect::Rect;
use crate::types::{Direction, SoundName, TankSide};

const DELTA: f64 = 100.0;

#[derive(Default)]
struct FakeWorld {
    bricks: Vec<Rect>,
    snow: Vec<Rect>,
}

impl CollisionSource for FakeWorld {
    fn collides_brick(&self, rect: Rect, threshold: f64) -> bool {
        self.bricks
            .iter()
            .any(|brick| test_collide(*brick, rect, threshold))
    }

    fn collides_steel(&self, _rect: Rect, _threshold: f64) -> bool {
        false
    }

    fn collides_river(&self, _rect: Rect, _threshold: f64) -> bool {
        false
    }

    fn is_snow_at(&self, x: f64, y: f64) -> bool {
        self.snow.iter().any(|cell| {
            between(cell.x, x, cell.x + cell.width, 0.0)
                && between(cell.y, y, cell.y + cell.height, 0.0)
        })
    }
}

#[derive(Default)]
struct RecordingAudio {
    sounds: Vec<SoundName>,
}

impl AudioPort for RecordingAudio {
    fn play(&mut self, name: SoundName) {
        self.sounds.push(name);
    }
}

fn tank(x: f64, y: f64, direction: Direction) -> Tank {
    let mut tank = Tank::new(1, TankSide::Player, x, y);
    tank.direction = direction;
    tank
}

#[test]
fn test_blocked_floor_selects_ceil() {
    let world = FakeWorld {
        bricks: vec![Rect::new(8.0, 64.0, 4.0, 4.0)],
        ..FakeWorld::default()
    };
    let mut tank = tank(12.0, 64.0, Direction::Right);
    update_reserved(&world, &mut tank);
    assert_eq!(tank.rx, 16.0);
}

#[test]
fn test_blocked_ceil_selects_floor() {
    let world = FakeWorld {
        bricks: vec![Rect::new(24.0, 64.0, 4.0, 4.0)],
        ..FakeWorld::default()
    };
    let mut tank = tank(12.0, 64.0, Direction::Right);
    update_reserved(&world, &mut tank);
    assert_eq!(tank.rx, 8.0);
}

#[test]
fn test_both_blocked_keeps_rounding() {
    let world = FakeWorld {
        bricks: vec![
            Rect::new(8.0, 64.0, 4.0, 4.0),
            Rect::new(24.0, 64.0, 4.0, 4.0),
        ],
        ..FakeWorld::default()
    };
    let mut tank = tank(12.0, 64.0, Direction::Right);
    update_reserved(&world, &mut tank);
    assert_eq!(tank.rx, 16.0);
}

#[test]
fn test_reserved_follows_movement_axis() {
    let world = FakeWorld::default();
    let mut horizontal = tank(12.0, 64.0, Direction::Right);
    update_reserved(&world, &mut horizontal);
    assert_eq!((horizontal.rx, horizontal.ry), (16.0, 64.0));

    let mut vertical = tank(64.0, 12.0, Direction::Down);
    update_reserved(&world, &mut vertical);
    assert_eq!((vertical.rx, vertical.ry), (64.0, 16.0));
}

#[test]
fn test_perpendicular_turn_snaps_to_reserved() {
    let world = FakeWorld::default();
    let mut tank = tank(66.0, 70.0, Direction::Up);
    tank.rx = 64.0;
    tank.ry = 64.0;
    apply_input(
        &world,
        &mut tank,
        Some(Input::Turn {
            direction: Direction::Left,
        }),
        DELTA,
    );
    assert_eq!((tank.x, tank.y), (64.0, 64.0));
    assert_eq!(tank.direction, Direction::Left);
}

#[test]
fn test_parallel_turn_keeps_position() {
    let world = FakeWorld::default();
    let mut tank = tank(66.0, 70.0, Direction::Up);
    tank.rx = 64.0;
    tank.ry = 64.0;
    apply_input(
        &world,
        &mut tank,
        Some(Input::Turn {
            direction: Direction::Down,
        }),
        DELTA,
    );
    assert_eq!((tank.x, tank.y), (66.0, 70.0));
    assert_eq!(tank.direction, Direction::Down);
}

#[test]
fn test_frozen_tank_does_not_move() {
    let world = FakeWorld::default();
    let mut tank = tank(64.0, 64.0, Direction::Right);
    tank.frozen_timeout = 100.0;
    apply_input(
        &world,
        &mut tank,
        Some(Input::Forward { max_distance: None }),
        DELTA,
    );
    assert_eq!(tank.x, 64.0);
    assert!(!tank.moving);
}

#[test]
fn test_frozen_tank_still_turns() {
    let world = FakeWorld::default();
    let mut tank = tank(64.0, 64.0, Direction::Right);
    tank.frozen_timeout = 100.0;
    apply_input(
        &world,
        &mut tank,
        Some(Input::Turn {
            direction: Direction::Up,
        }),
        DELTA,
    );
    assert_eq!(tank.direction, Direction::Up);
}

#[test]
fn test_blocked_forward_reverts() {
    let world = FakeWorld {
        bricks: vec![Rect::new(80.0, 64.0, 4.0, 4.0)],
        ..FakeWorld::default()
    };
    let mut tank = tank(64.0, 64.0, Direction::Right);
    apply_input(
        &world,
        &mut tank,
        Some(Input::Forward { max_distance: None }),
        DELTA,
    );
    assert_eq!(tank.x, 64.0);
    assert!(!tank.moving);
}

#[test]
fn test_moving_flag_continuity() {
    let world = FakeWorld::default();
    let mut tank = tank(64.0, 64.0, Direction::Right);

    apply_input(&world, &mut tank, None, DELTA);
    assert!(!tank.moving);

    tank.moving = true;
    apply_input(
        &world,
        &mut tank,
        Some(Input::Turn {
            direction: Direction::Up,
        }),
        DELTA,
    );
    assert!(tank.moving);

    tank.moving = false;
    apply_input(
        &world,
        &mut tank,
        Some(Input::Forward { max_distance: None }),
        DELTA,
    );
    assert!(tank.moving);
}

#[test]
fn test_max_distance_caps_the_step() {
    let world = FakeWorld::default();
    let mut tank = tank(64.0, 64.0, Direction::Right);
    apply_input(
        &world,
        &mut tank,
        Some(Input::Forward {
            max_distance: Some(2.0),
        }),
        DELTA,
    );
    assert_eq!(tank.x, 66.0);
}

fn snow_world() -> FakeWorld {
    FakeWorld {
        snow: vec![Rect::new(0.0, 0.0, 208.0, 208.0)],
        ..FakeWorld::default()
    }
}

#[test]
fn test_starts_slide_on_snow() {
    let world = snow_world();
    let mut tank = tank(64.0, 64.0, Direction::Right);
    let mut audio = RecordingAudio::default();
    apply_player_move(
        &world,
        &mut tank,
        Some(Input::Forward { max_distance: None }),
        DELTA,
        &mut audio,
    );
    assert_eq!(tank.slide, SNOW_SLIDE_START);
    assert_eq!(audio.sounds, vec![SoundName::SnowSlide]);
}

#[test]
fn test_lock_ignores_direction_keys() {
    let world = snow_world();
    let mut tank = tank(64.0, 64.0, Direction::Right);
    tank.slide = 10.0;
    let mut audio = RecordingAudio::default();
    apply_player_move(
        &world,
        &mut tank,
        Some(Input::Turn {
            direction: Direction::Up,
        }),
        DELTA,
        &mut audio,
    );
    assert_eq!(tank.direction, Direction::Right);
    assert!(tank.x > 64.0);
}

#[test]
fn test_budget_consumed_on_release() {
    let world = snow_world();
    let mut tank = tank(64.0, 64.0, Direction::Right);
    tank.slide = 16.0;
    let mut audio = RecordingAudio::default();
    apply_player_move(&world, &mut tank, None, DELTA, &mut audio);
    let step = DELTA * 0.045;
    assert_eq!(tank.x, 64.0 + step);
    assert_eq!(tank.slide, 16.0 - step);
    assert!(!tank.moving);
}

#[test]
fn test_budget_consumed_even_when_blocked() {
    let world = FakeWorld {
        bricks: vec![Rect::new(80.0, 64.0, 4.0, 4.0)],
        snow: vec![Rect::new(0.0, 0.0, 208.0, 208.0)],
    };
    let mut tank = tank(64.0, 64.0, Direction::Right);
    tank.slide = 16.0;
    let mut audio = RecordingAudio::default();
    apply_player_move(&world, &mut tank, None, DELTA, &mut audio);
    assert_eq!(tank.x, 64.0);
    assert_eq!(tank.slide, 16.0 - DELTA * 0.045);
}

#[test]
fn test_budget_retained_after_leaving_snow() {
    let world = FakeWorld::default();
    let mut tank = tank(64.0, 64.0, Direction::Right);
    tank.slide = 5.0;
    let mut audio = RecordingAudio::default();
    apply_player_move(&world, &mut tank, None, DELTA, &mut audio);
    assert_eq!(tank.slide, 5.0);
    assert_eq!(tank.x, 64.0);
}

#[test]
fn test_frozen_tank_on_snow_slides() {
    let world = snow_world();
    let mut tank = tank(64.0, 64.0, Direction::Right);
    tank.slide = 16.0;
    tank.frozen_timeout = 100.0;
    let mut audio = RecordingAudio::default();
    apply_player_move(
        &world,
        &mut tank,
        Some(Input::Forward { max_distance: None }),
        DELTA,
        &mut audio,
    );
    assert!(tank.x > 64.0);
    assert!(!tank.moving);
    assert!(tank.slide < 16.0);
}
