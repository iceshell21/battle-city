//! Bullet-vs-bullet collision query and explosion placement.

use crate::physics::collision::{calculate_hit_time, move_from_last};
use crate::physics::geometry::test_collide;
use crate::physics::rect::{bullet_mbr, BulletMotion, Rect};
use crate::types::{Direction, Point};

/// Contact points of two colliding bullets within `delta` milliseconds.
///
/// The broad phase rejects bullets whose swept rectangles do not overlap.
/// The hit time must be finite and inside `0..=delta`.
pub fn get_bullet_collision(
    first: &BulletMotion,
    second: &BulletMotion,
    delta: f64,
) -> Option<[Point; 2]> {
    if !test_collide(bullet_mbr(first), bullet_mbr(second), 0.0) {
        return None;
    }
    let hit_time = calculate_hit_time(first, second);
    if hit_time < 0.0 || hit_time > delta || !hit_time.is_finite() {
        return None;
    }
    Some([
        move_from_last(first, hit_time),
        move_from_last(second, hit_time),
    ])
}

/// Bullet position flush against the nearest obstacle rects.
///
/// The perpendicular coordinate stays the bullet's current coordinate.
pub fn explosion_pos_from_rects(bullet: &BulletMotion, rects: &[Rect]) -> Point {
    let mut x = bullet.x;
    let mut y = bullet.y;
    match bullet.direction {
        Direction::Right => {
            x = rects
                .iter()
                .map(|rect| rect.x)
                .fold(f64::INFINITY, f64::min)
                - 3.0;
        }
        Direction::Left => {
            x = rects
                .iter()
                .map(|rect| rect.x + rect.width)
                .fold(f64::NEG_INFINITY, f64::max);
        }
        Direction::Up => {
            y = rects
                .iter()
                .map(|rect| rect.y + rect.height)
                .fold(f64::NEG_INFINITY, f64::max);
        }
        Direction::Down => {
            y = rects
                .iter()
                .map(|rect| rect.y)
                .fold(f64::INFINITY, f64::min)
                - 3.0;
        }
    }
    Point { x, y }
}

/// Degenerate rectangle whose extents make explosion placement flush with the border.
pub fn border_collision_rect(field_size: f64) -> Rect {
    Rect::new(field_size, field_size, -field_size, -field_size)
}

#[cfg(test)]
#[path = "../../tests/unit/physics/bullet_collision.rs"]
mod tests;
