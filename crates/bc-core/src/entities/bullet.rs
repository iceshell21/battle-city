//! Mutable bullet entity.

use crate::constants::BULLET_SIZE;
use crate::physics::rect::{BulletMotion, Rect};
use crate::types::{Direction, TankSide};

/// A bullet in flight.
///
/// `last_x`/`last_y` keep the position before the latest move so collisions
/// can sweep the whole travelled segment.
#[derive(Debug, Clone, PartialEq)]
pub struct Bullet {
    /// Stable identity, unique within its battle world and never reused.
    pub id: u64,
    /// Side that fired the bullet.
    pub side: TankSide,
    /// Identity of the firing tank.
    pub tank_id: u64,
    /// Travel direction.
    pub direction: Direction,
    /// Speed in pixels per millisecond.
    pub speed: f64,
    /// Terrain-breaking power.
    pub power: u8,
    /// Left edge in pixels.
    pub x: f64,
    /// Top edge in pixels.
    pub y: f64,
    /// Left edge before the latest move.
    pub last_x: f64,
    /// Top edge before the latest move.
    pub last_y: f64,
    /// Whether the bullet is marked for removal.
    pub dead: bool,
}

/// Construction data of a bullet.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BulletInit {
    /// Side that fired the bullet.
    pub side: TankSide,
    /// Identity of the firing tank.
    pub tank_id: u64,
    /// Travel direction.
    pub direction: Direction,
    /// Speed in pixels per millisecond.
    pub speed: f64,
    /// Terrain-breaking power.
    pub power: u8,
    /// Spawn left edge in pixels.
    pub x: f64,
    /// Spawn top edge in pixels.
    pub y: f64,
}

impl Bullet {
    /// Creates a bullet whose previous position equals its spawn position.
    pub fn new(id: u64, init: BulletInit) -> Self {
        let BulletInit {
            side,
            tank_id,
            direction,
            speed,
            power,
            x,
            y,
        } = init;
        tracing::trace!(id, ?side, tank_id, ?direction, x, y, "bullet constructed");
        Self {
            id,
            side,
            tank_id,
            direction,
            speed,
            power,
            x,
            y,
            last_x: x,
            last_y: y,
            dead: false,
        }
    }

    /// The 3x3 rectangle at the current position.
    pub fn rect(&self) -> Rect {
        Rect::new(self.x, self.y, BULLET_SIZE, BULLET_SIZE)
    }

    /// The 3x3 rectangle at the previous position.
    pub fn last_rect(&self) -> Rect {
        Rect::new(self.last_x, self.last_y, BULLET_SIZE, BULLET_SIZE)
    }

    /// Geometry view used by the continuous collision helpers.
    pub fn motion(&self) -> BulletMotion {
        BulletMotion::new(
            self.x,
            self.y,
            self.last_x,
            self.last_y,
            self.direction,
            self.speed,
        )
    }
}

#[cfg(test)]
#[path = "../../tests/unit/entities/bullet.rs"]
mod tests;
