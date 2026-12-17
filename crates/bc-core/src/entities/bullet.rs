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
mod tests {
    use super::*;

    fn init(direction: Direction, x: f64, y: f64) -> BulletInit {
        BulletInit {
            side: TankSide::Player,
            tank_id: 5,
            direction,
            speed: 0.12,
            power: 1,
            x,
            y,
        }
    }

    #[test]
    fn test_initializes_last_position_to_spawn() {
        let bullet = Bullet::new(1, init(Direction::Right, 30.0, 40.0));
        assert_eq!((bullet.last_x, bullet.last_y), (30.0, 40.0));
        assert!(!bullet.dead);
    }

    #[test]
    fn test_rects_are_three_square() {
        let mut bullet = Bullet::new(1, init(Direction::Up, 10.0, 20.0));
        bullet.last_x = 10.0;
        bullet.last_y = 25.0;
        assert_eq!(bullet.rect(), Rect::new(10.0, 20.0, 3.0, 3.0));
        assert_eq!(bullet.last_rect(), Rect::new(10.0, 25.0, 3.0, 3.0));
    }

    #[test]
    fn test_motion_mirrors_position_and_speed() {
        let bullet = Bullet::new(3, init(Direction::Left, 50.0, 60.0));
        let motion = bullet.motion();
        assert_eq!(motion.x, 50.0);
        assert_eq!(motion.y, 60.0);
        assert_eq!(motion.direction, Direction::Left);
        assert_eq!(motion.speed, 0.12);
    }
}
