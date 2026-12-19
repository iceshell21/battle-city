//! Firing: muzzle position, cooldown and bullet limit.

use crate::entities::{Bullet, BulletInit, IdAllocator, Tank};
use crate::types::{AudioPort, Direction, Point, SoundName, TankSide};
use crate::values::{bullet_interval, bullet_limit, bullet_power, bullet_speed};

/// Top-left position of a new bullet at the tank's muzzle.
///
/// The bullet is 3x3 inside the 16x16 tank: 6 px along the perpendicular
/// axis and flush with the facing edge along the movement axis.
pub fn bullet_start_position(tank: &Tank) -> Point {
    match tank.direction {
        Direction::Up => Point {
            x: tank.x + 6.0,
            y: tank.y,
        },
        Direction::Down => Point {
            x: tank.x + 6.0,
            y: tank.y + 13.0,
        },
        Direction::Left => Point {
            x: tank.x,
            y: tank.y + 6.0,
        },
        Direction::Right => Point {
            x: tank.x + 13.0,
            y: tank.y + 6.0,
        },
    }
}

/// Runs one firing attempt for a tank.
///
/// The cooldown is decremented first. A shot is possible only when the
/// cooldown was already at or below zero before this call, the request is
/// set, and the tank has fewer active bullets than its limit. A blocked
/// request leaves the cooldown at zero so the tank fires as soon as a slot
/// frees.
pub fn fire_tank(
    tank: &mut Tank,
    should_fire: bool,
    delta: f64,
    bullets: &mut Vec<Bullet>,
    ids: &mut IdAllocator,
    audio: &mut dyn AudioPort,
) {
    let ready = tank.cooldown <= 0.0;
    let mut next = if ready { 0.0 } else { tank.cooldown - delta };

    if ready && should_fire {
        let active = bullets
            .iter()
            .filter(|bullet| bullet.tank_id == tank.id && !bullet.dead)
            .count();
        let limit = bullet_limit(tank.stats()) as usize;
        if active < limit {
            let position = bullet_start_position(tank);
            if tank.side == TankSide::Player {
                audio.play(SoundName::BulletShot);
            }
            let id = ids.next_id();
            bullets.push(Bullet::new(
                id,
                BulletInit {
                    side: tank.side,
                    tank_id: tank.id,
                    direction: tank.direction,
                    speed: bullet_speed(tank.stats()),
                    power: bullet_power(tank.stats()),
                    x: position.x,
                    y: position.y,
                },
            ));
            next = bullet_interval(tank.stats());
            tracing::trace!(tank_id = tank.id, active, "bullet fired");
        } else {
            tracing::trace!(
                tank_id = tank.id,
                active,
                limit,
                "fire request blocked by bullet limit"
            );
        }
    }

    tank.cooldown = next;
}

#[cfg(test)]
#[path = "../../tests/unit/systems/fire.rs"]
mod tests;
