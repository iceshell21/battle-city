//! Tank movement: grid reservation, input application and ice sliding.

use crate::constants::{SNOW_SLIDE_LOCK, SNOW_SLIDE_START, TANK_SIZE};
use crate::entities::Tank;
use crate::physics::geometry::{ceil8, floor8, get_direction_info, is_perpendicular, round8, Axis};
use crate::physics::movement::{can_tank_move, CollisionSource, MOVE_THRESHOLD};
use crate::types::{AudioPort, Input, SoundName};
use crate::values::move_speed;

/// Recomputes the grid-aligned reserved coordinate of a tank.
///
/// The coordinate along the movement axis is snapped to a multiple of 8.
/// Both the floored and the ceiled candidates are collision-tested so the
/// reserved point prefers a free position instead of blindly rounding.
pub fn update_reserved(world: &dyn CollisionSource, tank: &mut Tank) {
    let (axis, _) = get_direction_info(tank.direction);
    let coord = axis_coord(tank, axis);
    let floor = floor8(coord);
    let ceil = ceil8(coord);
    let previous = (tank.rx, tank.ry);

    set_axis_coord(tank, axis, floor);
    let can_floor = can_tank_move(world, &tank.occupancy(), MOVE_THRESHOLD);
    set_axis_coord(tank, axis, ceil);
    let can_ceil = can_tank_move(world, &tank.occupancy(), MOVE_THRESHOLD);
    set_axis_coord(tank, axis, coord);

    let aligned = if !can_floor {
        ceil
    } else if !can_ceil {
        floor
    } else {
        round8(coord)
    };

    match axis {
        Axis::X => {
            tank.rx = aligned;
            tank.ry = tank.y;
        }
        Axis::Y => {
            tank.rx = tank.x;
            tank.ry = aligned;
        }
    }

    if (tank.rx, tank.ry) != previous {
        tracing::trace!(
            tank_id = tank.id,
            rx = tank.rx,
            ry = tank.ry,
            "reserved coordinate updated"
        );
    }
}

/// Applies one tick of movement intent to a tank.
///
/// `None` stops the tank. A turn snaps a perpendicular turn to the reserved
/// coordinate first, then changes the facing without moving. Forward is
/// blocked while frozen and otherwise attempts a whole speed step that is
/// reverted on collision. The `moving` flag only turns true on a successful
/// move and false when there is no input.
pub fn apply_input(world: &dyn CollisionSource, tank: &mut Tank, input: Option<Input>, delta: f64) {
    match input {
        None => {
            tank.moving = false;
            tracing::trace!(tank_id = tank.id, "no input, stopping");
        }
        Some(Input::Turn { direction }) => {
            if is_perpendicular(direction, tank.direction) {
                tank.x = tank.rx;
                tank.y = tank.ry;
            }
            tank.direction = direction;
            tracing::trace!(tank_id = tank.id, ?direction, "turn applied");
        }
        Some(Input::Forward { max_distance }) => {
            if tank.frozen_timeout > 0.0 {
                tracing::trace!(tank_id = tank.id, "forward blocked by freeze");
                return;
            }
            let distance =
                (delta * move_speed(tank.stats())).min(max_distance.unwrap_or(f64::INFINITY));
            let moved = move_forward(world, tank, distance);
            if moved {
                tank.moving = true;
            }
            tracing::trace!(tank_id = tank.id, distance, moved, "forward applied");
        }
    }
}

/// Attempts to move a tank forward by `distance`, reverting on collision.
fn move_forward(world: &dyn CollisionSource, tank: &mut Tank, distance: f64) -> bool {
    let (axis, sign) = get_direction_info(tank.direction);
    let previous = axis_coord(tank, axis);
    set_axis_coord(tank, axis, previous + f64::from(sign) * distance);
    if can_tank_move(world, &tank.occupancy(), MOVE_THRESHOLD) {
        update_reserved(world, tank);
        true
    } else {
        set_axis_coord(tank, axis, previous);
        false
    }
}

/// Player movement: [`apply_input`] plus ice sliding.
///
/// On snow the tank keeps a slide budget. While the budget is above the lock
/// threshold or the tank is frozen, direction keys are ignored and the tank
/// slides. The budget is consumed only while there is no input, even when a
/// wall blocks the slide itself; leaving the snow stops sliding but keeps the
/// remaining budget.
pub fn apply_player_move(
    world: &dyn CollisionSource,
    tank: &mut Tank,
    input: Option<Input>,
    delta: f64,
    audio: &mut dyn AudioPort,
) {
    let on_snow = world.is_snow_at(tank.x + TANK_SIZE / 2.0, tank.y + TANK_SIZE / 2.0);
    let mut intent = input;

    if on_snow && (tank.slide > SNOW_SLIDE_LOCK || tank.frozen_timeout > 0.0) {
        intent = None;
    } else if on_snow && intent.is_some() && tank.slide == 0.0 {
        tank.slide = SNOW_SLIDE_START;
        tracing::debug!(tank_id = tank.id, "snow slide started");
        audio.play(SoundName::SnowSlide);
    }

    if intent.is_none() && on_snow && tank.slide > 0.0 {
        let step = delta * move_speed(tank.stats());
        move_forward(world, tank, step.min(tank.slide));
        tank.slide = (tank.slide - step).max(0.0);
        tank.moving = false;
        if tank.slide == 0.0 {
            tracing::debug!(tank_id = tank.id, "snow slide ended");
        }
        return;
    }

    apply_input(world, tank, intent, delta);
}

/// Reads the coordinate along an axis.
fn axis_coord(tank: &Tank, axis: Axis) -> f64 {
    match axis {
        Axis::X => tank.x,
        Axis::Y => tank.y,
    }
}

/// Writes the coordinate along an axis.
fn set_axis_coord(tank: &mut Tank, axis: Axis, value: f64) {
    match axis {
        Axis::X => tank.x = value,
        Axis::Y => tank.y = value,
    }
}

#[cfg(test)]
mod tests {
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
}
