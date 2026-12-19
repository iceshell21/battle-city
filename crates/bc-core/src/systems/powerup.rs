//! Power-up blinking, valid spawn positions and quadrant occupancy.

use crate::ai::fire_estimate::{calculate_fire_estimate_map, get_fire_resist};
use crate::ai::spots::{around, get_tank_spot};
use crate::constants::{frame, BLOCK_SIZE, FIELD_BLOCK_SIZE, HELMET_POWERUP_DURATION};
use crate::entities::{PowerUp, Tank};
use crate::map::TerrainMap;
use crate::physics::geometry::test_collide;
use crate::physics::movement::CollisionSource;
use crate::physics::rect::Rect;
use crate::rng::SeededRng;
use crate::types::{Point, PowerUpName, TankLevel};

/// Blink period of a power-up in milliseconds (8 ticks).
pub const BLINK_PERIOD: f64 = frame(8);

/// Advances blinking and stably removes dead power-ups.
///
/// A single subtraction per update is used, so a delta larger than one
/// period loses the extra phase instead of toggling several times.
pub fn update_power_ups(power_ups: &mut Vec<PowerUp>, delta: f64) {
    for power_up in power_ups.iter_mut() {
        power_up.blink_timer += delta;
        if power_up.blink_timer >= BLINK_PERIOD {
            power_up.blink_timer -= BLINK_PERIOD;
            power_up.visible = !power_up.visible;
        }
    }
    let mut write = 0;
    for read in 0..power_ups.len() {
        if !power_ups[read].dead {
            if read != write {
                power_ups.swap(read, write);
            }
            write += 1;
        }
    }
    power_ups.truncate(write);
}

/// Number of blocked 4x4 quadrants of a power-up's centered 8x8 area.
///
/// A quadrant is blocked by any brick or steel index in its range, by river
/// collision at threshold 0, or by the eagle rectangle at threshold 0.
pub fn quadrant_collisions(terrain: &TerrainMap, x: f64, y: f64) -> usize {
    let quadrants = [
        Rect::new(x + 4.0, y + 4.0, 4.0, 4.0),
        Rect::new(x + 8.0, y + 4.0, 4.0, 4.0),
        Rect::new(x + 4.0, y + 8.0, 4.0, 4.0),
        Rect::new(x + 8.0, y + 8.0, 4.0, 4.0),
    ];
    let eagle = terrain.eagle_rect();
    quadrants
        .iter()
        .filter(|&&quadrant| {
            !terrain.brick_indices_in(quadrant).is_empty()
                || !terrain.steel_indices_in(quadrant).is_empty()
                || terrain.collide_river(quadrant, 0.0)
                || eagle.is_some_and(|eagle_rect| test_collide(eagle_rect, quadrant, 0.0))
        })
        .count()
}

/// All 8 px-aligned positions where a power-up would touch 1..=3 blocked
/// quadrants, in row-major order.
pub fn valid_power_up_positions(terrain: &TerrainMap) -> Vec<Point> {
    let max = (FIELD_BLOCK_SIZE - 1) as f64 * BLOCK_SIZE;
    let step = BLOCK_SIZE / 2.0;
    let mut positions = Vec::new();
    let mut y = 0.0;
    while y < max {
        let mut x = 0.0;
        while x < max {
            let blocked = quadrant_collisions(terrain, x, y);
            if (1..=3).contains(&blocked) {
                positions.push(Point { x, y });
            }
            x += step;
        }
        y += step;
    }
    tracing::debug!(
        count = positions.len(),
        "valid power-up positions collected"
    );
    positions
}

/// Grants the helmet power-up to a tank.
pub fn apply_helmet(tank: &mut Tank) {
    tank.helmet_duration = HELMET_POWERUP_DURATION;
    tracing::debug!(
        tank_id = tank.id,
        duration = HELMET_POWERUP_DURATION,
        "helmet applied"
    );
}

/// Decrements a tank's timed effects, clamped at zero.
///
/// The helmet time always decays. While frozen, the time decays and the tank
/// blinks with a 300 ms period derived from the pre-tick scene time; it turns
/// visible again the moment the freeze reaches zero. Otherwise it is visible.
pub fn decay_tank_timers(tank: &mut Tank, time: f64, delta: f64) {
    if tank.helmet_duration > 0.0 {
        tank.helmet_duration = (tank.helmet_duration - delta).max(0.0);
    }
    if tank.frozen_timeout > 0.0 {
        tank.frozen_timeout = (tank.frozen_timeout - delta).max(0.0);
        tank.visible = (time / 150.0).floor() % 2.0 == 0.0;
        if tank.frozen_timeout == 0.0 {
            tank.visible = true;
        }
    } else {
        tank.visible = true;
    }
}

/// Chooses the kind of a spawned power-up.
///
/// An exposed eagle favours the shovel, a player still at basic level
/// favours the star, otherwise the name is uniform over the six kinds in
/// their fixed order. The number of random draws depends on the branch,
/// which matters for replay determinism.
pub fn determine_power_up_name(
    terrain: &TerrainMap,
    player_tanks: &[&Tank],
    random: &mut SeededRng,
) -> PowerUpName {
    if let Some(eagle) = terrain.eagle() {
        let eagle_spot = get_tank_spot(eagle);
        let estimate = calculate_fire_estimate_map(&around(eagle_spot), terrain);
        let exposed = estimate
            .iter()
            .any(|(spot, value)| spot != eagle_spot && get_fire_resist(value) == 0);
        if exposed && random.next_f64() < 0.5 {
            tracing::trace!("power-up: shovel for the exposed eagle");
            return PowerUpName::Shovel;
        }
    }
    if player_tanks
        .iter()
        .any(|tank| tank.level == TankLevel::Basic)
        && random.next_f64() < 0.4
    {
        tracing::trace!("power-up: star for a basic player");
        return PowerUpName::Star;
    }
    const NAMES: [PowerUpName; 6] = [
        PowerUpName::Tank,
        PowerUpName::Star,
        PowerUpName::Grenade,
        PowerUpName::Timer,
        PowerUpName::Helmet,
        PowerUpName::Shovel,
    ];
    let name = NAMES[(random.next_f64() * NAMES.len() as f64).floor() as usize];
    tracing::trace!(?name, "power-up: uniform choice");
    name
}

#[cfg(test)]
#[path = "../../tests/unit/systems/powerup.rs"]
mod tests;
