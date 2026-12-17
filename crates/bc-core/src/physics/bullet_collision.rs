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
mod tests {
    use super::*;

    #[test]
    fn test_rejects_far_bullets() {
        let b1 = BulletMotion::new(10.0, 40.0, 10.0, 41.0, Direction::Up, 0.12);
        let b2 = BulletMotion::new(100.0, 40.0, 100.0, 41.0, Direction::Down, 0.12);
        assert_eq!(get_bullet_collision(&b1, &b2, 100.0), None);
    }

    #[test]
    fn test_returns_contact_points_for_closing_bullets() {
        let b1 = BulletMotion::new(10.0, 40.0, 10.0, 50.0, Direction::Up, 0.12);
        let b2 = BulletMotion::new(10.0, 45.0, 10.0, 35.0, Direction::Down, 0.12);
        let points = get_bullet_collision(&b1, &b2, 100.0).expect("bullets collide");
        assert!(points[0].y <= points[1].y + 3.0);
    }

    #[test]
    fn test_places_explosion_flush_with_border() {
        let border = border_collision_rect(208.0);
        let right = BulletMotion::new(200.0, 50.0, 199.0, 50.0, Direction::Right, 0.12);
        assert_eq!(
            explosion_pos_from_rects(&right, &[border]),
            Point { x: 205.0, y: 50.0 }
        );
        let left = BulletMotion::new(3.0, 50.0, 4.0, 50.0, Direction::Left, 0.12);
        assert_eq!(
            explosion_pos_from_rects(&left, &[border]),
            Point { x: 0.0, y: 50.0 }
        );
        let up = BulletMotion::new(50.0, 3.0, 50.0, 4.0, Direction::Up, 0.12);
        assert_eq!(
            explosion_pos_from_rects(&up, &[border]),
            Point { x: 50.0, y: 0.0 }
        );
        let down = BulletMotion::new(50.0, 200.0, 50.0, 199.0, Direction::Down, 0.12);
        assert_eq!(
            explosion_pos_from_rects(&down, &[border]),
            Point { x: 50.0, y: 205.0 }
        );
    }
}
