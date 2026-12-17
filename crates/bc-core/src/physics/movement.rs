//! Tank movement legality against the world.

use crate::physics::geometry::{is_in_field, test_collide};
use crate::physics::rect::Rect;
use crate::types::Direction;

/// Default movement tolerance in pixels: a small overlap is allowed.
pub const MOVE_THRESHOLD: f64 = -0.01;

/// Occupancy of one tank for collision queries.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TankOccupancy {
    /// Stable tank identifier.
    pub id: u64,
    /// Direction the tank faces.
    pub direction: Direction,
    /// Actual 16x16 rectangle.
    pub rect: Rect,
    /// Reserved grid-aligned rectangle.
    pub reserved: Rect,
    /// Whether the tank is alive.
    pub alive: bool,
}

/// Minimal world view needed to decide tank movement.
pub trait CollisionSource {
    /// Eagle rectangle, when the stage has an eagle.
    fn eagle_rect(&self) -> Option<Rect> {
        None
    }
    /// Whether the rectangle hits bricks.
    fn collides_brick(&self, rect: Rect, threshold: f64) -> bool;
    /// Whether the rectangle hits steel.
    fn collides_steel(&self, rect: Rect, threshold: f64) -> bool;
    /// Whether the rectangle hits river.
    fn collides_river(&self, rect: Rect, threshold: f64) -> bool;
    /// Whether the pixel lies on ice; used only by player sliding.
    fn is_snow_at(&self, _x: f64, _y: f64) -> bool {
        false
    }
    /// Restricted areas occupied by spawning tanks.
    fn restricted_rects(&self) -> Vec<Rect> {
        Vec::new()
    }
    /// All tanks in the world.
    fn tanks(&self) -> Vec<TankOccupancy> {
        Vec::new()
    }
}

/// Whether the tank may occupy its current rectangle.
///
/// Checks, in order: field bounds, eagle, brick, steel, river, restricted
/// areas, other tanks. Snow and forest never block.
pub fn can_tank_move(world: &dyn CollisionSource, tank: &TankOccupancy, threshold: f64) -> bool {
    let rect = tank.rect;
    if !is_in_field(rect) {
        return false;
    }
    if let Some(eagle) = world.eagle_rect() {
        if test_collide(eagle, rect, threshold) {
            return false;
        }
    }
    if world.collides_brick(rect, threshold) {
        return false;
    }
    if world.collides_steel(rect, threshold) {
        return false;
    }
    if world.collides_river(rect, threshold) {
        return false;
    }
    if world
        .restricted_rects()
        .iter()
        .any(|area| test_collide(*area, rect, threshold))
    {
        return false;
    }
    for other in world.tanks() {
        if other.id == tank.id || !other.alive {
            continue;
        }
        if is_in_front(other.reserved, tank) && test_collide(other.reserved, rect, threshold) {
            return false;
        }
    }
    true
}

/// Whether the other rectangle is strictly in front of the tank.
fn is_in_front(other: Rect, tank: &TankOccupancy) -> bool {
    match tank.direction {
        Direction::Left => other.x < tank.rect.x,
        Direction::Right => other.x > tank.rect.x,
        Direction::Up => other.y < tank.rect.y,
        Direction::Down => other.y > tank.rect.y,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Default)]
    struct FakeWorld {
        bricks: Vec<Rect>,
        eagle: Option<Rect>,
        tanks: Vec<TankOccupancy>,
    }

    impl CollisionSource for FakeWorld {
        fn eagle_rect(&self) -> Option<Rect> {
            self.eagle
        }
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
        fn tanks(&self) -> Vec<TankOccupancy> {
            self.tanks.clone()
        }
    }

    fn tank(id: u64, x: f64, y: f64, direction: Direction) -> TankOccupancy {
        TankOccupancy {
            id,
            direction,
            rect: Rect::new(x, y, 16.0, 16.0),
            reserved: Rect::new(x, y, 16.0, 16.0),
            alive: true,
        }
    }

    #[test]
    fn test_allows_open_ground() {
        let world = FakeWorld::default();
        assert!(can_tank_move(
            &world,
            &tank(1, 64.0, 64.0, Direction::Up),
            MOVE_THRESHOLD
        ));
    }

    #[test]
    fn test_blocks_out_of_field() {
        let world = FakeWorld::default();
        assert!(!can_tank_move(
            &world,
            &tank(1, 200.0, 64.0, Direction::Up),
            MOVE_THRESHOLD
        ));
    }

    #[test]
    fn test_blocks_brick_and_eagle() {
        let world = FakeWorld {
            bricks: vec![Rect::new(70.0, 64.0, 4.0, 4.0)],
            ..FakeWorld::default()
        };
        assert!(!can_tank_move(
            &world,
            &tank(1, 64.0, 64.0, Direction::Up),
            MOVE_THRESHOLD
        ));
        let world = FakeWorld {
            eagle: Some(Rect::new(64.0, 60.0, 16.0, 16.0)),
            ..FakeWorld::default()
        };
        assert!(!can_tank_move(
            &world,
            &tank(1, 64.0, 64.0, Direction::Up),
            MOVE_THRESHOLD
        ));
    }

    #[test]
    fn test_blocks_only_tanks_in_front() {
        let world = FakeWorld {
            tanks: vec![tank(2, 64.0, 50.0, Direction::Up)],
            ..FakeWorld::default()
        };
        let mover = tank(1, 64.0, 64.0, Direction::Up);
        assert!(!can_tank_move(&world, &mover, MOVE_THRESHOLD));

        let world = FakeWorld {
            tanks: vec![tank(2, 64.0, 80.0, Direction::Up)],
            ..FakeWorld::default()
        };
        assert!(can_tank_move(&world, &mover, MOVE_THRESHOLD));
    }

    #[test]
    fn test_stacked_tanks_do_not_block() {
        let world = FakeWorld {
            tanks: vec![tank(2, 64.0, 64.0, Direction::Up)],
            ..FakeWorld::default()
        };
        assert!(can_tank_move(
            &world,
            &tank(1, 64.0, 64.0, Direction::Up),
            MOVE_THRESHOLD
        ));
    }
}
