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
#[path = "../../tests/unit/systems/movement.rs"]
mod tests;
