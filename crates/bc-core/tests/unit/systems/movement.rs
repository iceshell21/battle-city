use super::*;
use crate::physics::geometry::{between, test_collide};
use crate::physics::rect::Rect;
use crate::types::{Direction, SoundName, TankSide};

const DELTA: f64 = 100.0;
const STEP_MS: f64 = 1000.0 / 60.0;
const STEP_PX: f64 = 0.045 * STEP_MS;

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

#[test]
fn test_moves_forward_by_speed_delta_and_snaps_reserved() {
    let world = FakeWorld::default();
    let mut tank = tank(64.0, 100.0, Direction::Up);
    apply_input(
        &world,
        &mut tank,
        Some(Input::Forward { max_distance: None }),
        STEP_MS,
    );
    assert!((tank.y - (100.0 - STEP_PX)).abs() < 1e-9);
    assert_eq!(tank.x, 64.0);
    assert_eq!(tank.ry % 8.0, 0.0);
}

#[test]
fn test_blocks_border_and_turns_in_place() {
    let world = FakeWorld::default();
    let mut border = tank(0.0, 64.0, Direction::Left);
    apply_input(
        &world,
        &mut border,
        Some(Input::Forward { max_distance: None }),
        STEP_MS,
    );
    assert_eq!((border.x, border.y), (0.0, 64.0));
    assert!(!border.moving);

    let mut turner = tank(64.0, 64.0, Direction::Up);
    apply_input(
        &world,
        &mut turner,
        Some(Input::Turn {
            direction: Direction::Right,
        }),
        STEP_MS,
    );
    assert_eq!((turner.x, turner.y), (64.0, 64.0));
    assert_eq!(turner.direction, Direction::Right);
}

#[test]
fn test_decides_snow_from_tank_center_cell() {
    let world = FakeWorld {
        snow: vec![Rect::new(0.0, 80.0, 208.0, 16.0)],
        ..FakeWorld::default()
    };
    let mut audio = RecordingAudio::default();

    let mut off_ice = tank(64.0, 89.0, Direction::Right);
    apply_player_move(
        &world,
        &mut off_ice,
        Some(Input::Forward { max_distance: None }),
        STEP_MS,
        &mut audio,
    );
    assert_eq!(off_ice.slide, 0.0);

    let mut on_ice = tank(64.0, 87.0, Direction::Right);
    apply_player_move(
        &world,
        &mut on_ice,
        Some(Input::Forward { max_distance: None }),
        STEP_MS,
        &mut audio,
    );
    assert_eq!(on_ice.slide, SNOW_SLIDE_START);
}

#[test]
fn test_starts_slide_with_sound_and_normal_move() {
    let world = snow_world();
    let mut tank = tank(64.0, 128.0, Direction::Up);
    let mut audio = RecordingAudio::default();
    apply_player_move(
        &world,
        &mut tank,
        Some(Input::Forward { max_distance: None }),
        STEP_MS,
        &mut audio,
    );
    assert_eq!(tank.slide, SNOW_SLIDE_START);
    assert_eq!(audio.sounds, vec![SoundName::SnowSlide]);
    assert!((tank.y - (128.0 - STEP_PX)).abs() < 1e-9);
}

#[test]
fn test_locks_slide_direction_for_lock_ticks() {
    let world = snow_world();
    let mut tank = tank(64.0, 128.0, Direction::Up);
    let mut audio = RecordingAudio::default();
    apply_player_move(
        &world,
        &mut tank,
        Some(Input::Forward { max_distance: None }),
        STEP_MS,
        &mut audio,
    );
    let lock_ticks = ((SNOW_SLIDE_START - SNOW_SLIDE_LOCK) / STEP_PX).ceil() as usize;
    assert_eq!(lock_ticks, 11);
    for _ in 0..lock_ticks {
        let before_y = tank.y;
        apply_player_move(
            &world,
            &mut tank,
            Some(Input::Turn {
                direction: Direction::Right,
            }),
            STEP_MS,
            &mut audio,
        );
        assert_eq!(tank.direction, Direction::Up);
        assert!(tank.y < before_y);
    }
    assert!(tank.slide <= SNOW_SLIDE_LOCK);
    apply_player_move(
        &world,
        &mut tank,
        Some(Input::Turn {
            direction: Direction::Right,
        }),
        STEP_MS,
        &mut audio,
    );
    assert_eq!(tank.direction, Direction::Right);
}

#[test]
fn test_finishes_single_tap_slide_without_more_input() {
    let world = snow_world();
    let mut tank = tank(64.0, 128.0, Direction::Right);
    let mut audio = RecordingAudio::default();
    apply_player_move(
        &world,
        &mut tank,
        Some(Input::Forward { max_distance: None }),
        STEP_MS,
        &mut audio,
    );
    for _ in 0..60 {
        apply_player_move(&world, &mut tank, None, STEP_MS, &mut audio);
    }
    assert!((tank.x - (64.0 + STEP_PX + SNOW_SLIDE_START)).abs() < 1e-9);
    assert_eq!(tank.slide, 0.0);
}

#[test]
fn test_holds_forward_after_slide_lock_without_changing_slide() {
    let world = snow_world();
    let mut tank = tank(64.0, 128.0, Direction::Up);
    tank.slide = 5.0;
    let mut audio = RecordingAudio::default();
    apply_player_move(
        &world,
        &mut tank,
        Some(Input::Forward { max_distance: None }),
        STEP_MS,
        &mut audio,
    );
    assert!((tank.y - (128.0 - STEP_PX)).abs() < 1e-9);
    assert_eq!(tank.slide, 5.0);
    assert!(tank.moving);
    assert!(audio.sounds.is_empty());
}

#[test]
fn test_snaps_turn_and_slides_after_lock() {
    let world = snow_world();
    let mut tank = tank(64.0, 100.0, Direction::Up);
    tank.slide = 5.0;
    let mut audio = RecordingAudio::default();
    apply_player_move(
        &world,
        &mut tank,
        Some(Input::Forward { max_distance: None }),
        STEP_MS,
        &mut audio,
    );
    apply_player_move(
        &world,
        &mut tank,
        Some(Input::Turn {
            direction: Direction::Right,
        }),
        STEP_MS,
        &mut audio,
    );
    assert_eq!(tank.direction, Direction::Right);
    assert_eq!(tank.y % 8.0, 0.0);
    assert_eq!(tank.slide, 5.0);
    let x_after_turn = tank.x;
    apply_player_move(&world, &mut tank, None, STEP_MS, &mut audio);
    assert!((tank.x - (x_after_turn + STEP_PX)).abs() < 1e-9);
    assert!(!tank.moving);
}

#[test]
fn test_decays_slide_while_blocked_by_wall() {
    let world = FakeWorld {
        bricks: vec![Rect::new(80.0, 64.0, 4.0, 4.0)],
        snow: vec![Rect::new(0.0, 0.0, 208.0, 208.0)],
    };
    let mut tank = tank(64.0, 64.0, Direction::Right);
    tank.slide = SNOW_SLIDE_START;
    let mut audio = RecordingAudio::default();
    let ticks = (SNOW_SLIDE_START / STEP_PX).ceil() as usize;
    assert_eq!(ticks, 22);
    for _ in 0..ticks {
        apply_player_move(&world, &mut tank, None, STEP_MS, &mut audio);
        assert_eq!(tank.x, 64.0);
    }
    assert_eq!(tank.slide, 0.0);
}

#[test]
fn test_preserves_slide_when_leaving_and_relocks_on_reentry() {
    let world = FakeWorld {
        snow: vec![Rect::new(0.0, 0.0, 75.0, 208.0)],
        ..FakeWorld::default()
    };
    let mut tank = tank(64.0, 64.0, Direction::Right);
    tank.slide = SNOW_SLIDE_START;
    let mut audio = RecordingAudio::default();
    for _ in 0..5 {
        apply_player_move(
            &world,
            &mut tank,
            Some(Input::Turn {
                direction: Direction::Up,
            }),
            STEP_MS,
            &mut audio,
        );
        assert_eq!(tank.direction, Direction::Right);
    }
    assert!(tank.slide > SNOW_SLIDE_LOCK);
    assert!(tank.x + 8.0 > 75.0);
    let remaining = tank.slide;
    apply_player_move(
        &world,
        &mut tank,
        Some(Input::Turn {
            direction: Direction::Up,
        }),
        STEP_MS,
        &mut audio,
    );
    assert_eq!(tank.direction, Direction::Up);
    assert_eq!(tank.slide, remaining);
    assert!(audio.sounds.is_empty());

    tank.x = 64.0;
    tank.y = 64.0;
    tank.rx = 64.0;
    tank.ry = 64.0;
    tank.direction = Direction::Up;
    let y_before = tank.y;
    apply_player_move(
        &world,
        &mut tank,
        Some(Input::Turn {
            direction: Direction::Right,
        }),
        STEP_MS,
        &mut audio,
    );
    assert_eq!(tank.direction, Direction::Up);
    assert!(tank.y < y_before);
    assert_eq!(tank.slide, remaining - STEP_PX);
}

#[test]
fn test_does_not_restart_slide_below_lock_line() {
    let world = snow_world();
    let mut tank = tank(64.0, 128.0, Direction::Up);
    tank.slide = 5.0;
    let mut audio = RecordingAudio::default();
    apply_player_move(
        &world,
        &mut tank,
        Some(Input::Forward { max_distance: None }),
        STEP_MS,
        &mut audio,
    );
    assert_eq!(tank.slide, 5.0);
    assert!(audio.sounds.is_empty());
    for _ in 0..20 {
        apply_player_move(&world, &mut tank, None, STEP_MS, &mut audio);
    }
    assert!((tank.y - (128.0 - STEP_PX - 5.0)).abs() < 1e-9);
    assert_eq!(tank.slide, 0.0);
    assert!(audio.sounds.is_empty());
}

#[test]
fn test_freezes_movement_on_ice_but_completes_existing_slide() {
    let world = snow_world();
    let mut audio = RecordingAudio::default();

    let mut frozen = tank(64.0, 128.0, Direction::Right);
    frozen.frozen_timeout = 100.0;
    apply_player_move(
        &world,
        &mut frozen,
        Some(Input::Forward { max_distance: None }),
        STEP_MS,
        &mut audio,
    );
    assert_eq!((frozen.x, frozen.y), (64.0, 128.0));
    assert_eq!(frozen.slide, 0.0);
    assert!(audio.sounds.is_empty());

    let mut sliding = tank(64.0, 128.0, Direction::Right);
    sliding.frozen_timeout = 100.0;
    sliding.slide = SNOW_SLIDE_START;
    apply_player_move(
        &world,
        &mut sliding,
        Some(Input::Forward { max_distance: None }),
        STEP_MS,
        &mut audio,
    );
    assert!((sliding.x - (64.0 + STEP_PX)).abs() < 1e-9);
    assert!(!sliding.moving);
    assert_eq!(sliding.slide, SNOW_SLIDE_START - STEP_PX);

    let off_ice = FakeWorld::default();
    let mut frozen_turner = tank(64.0, 128.0, Direction::Right);
    frozen_turner.frozen_timeout = 100.0;
    apply_player_move(
        &off_ice,
        &mut frozen_turner,
        Some(Input::Turn {
            direction: Direction::Up,
        }),
        STEP_MS,
        &mut audio,
    );
    assert_eq!(frozen_turner.direction, Direction::Up);
}

#[test]
fn test_matches_plain_ground_input_without_sound() {
    let world = FakeWorld::default();
    let mut expected = tank(64.0, 128.0, Direction::Up);
    let mut actual = tank(64.0, 128.0, Direction::Up);
    let inputs = [
        Some(Input::Forward { max_distance: None }),
        Some(Input::Forward { max_distance: None }),
        Some(Input::Turn {
            direction: Direction::Left,
        }),
        Some(Input::Forward { max_distance: None }),
        None,
    ];
    let mut audio = RecordingAudio::default();
    for input in inputs {
        apply_input(&world, &mut expected, input, STEP_MS);
        apply_player_move(&world, &mut actual, input, STEP_MS, &mut audio);
        assert_eq!(actual.x, expected.x);
        assert_eq!(actual.y, expected.y);
        assert_eq!(actual.direction, expected.direction);
    }
    assert!(audio.sounds.is_empty());
    assert_eq!(actual.slide, 0.0);
}
